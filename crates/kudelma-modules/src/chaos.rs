//! Chaotic systems as modulation sources, a point on a strange attractor
//! and an iterated map (docs/design/living-systems.md), and as a sound
//! source, the Chaotic source (docs/design/oscillators.md, Chaotic source).
//! The algorithms are in `kudelma_dsp::systems`; these modules add ports,
//! parameters, and guards.

use crate::osc::stream_channel;
use crate::own_phase::{
    self, OWN_OCTAVE, OWN_TUNE, OwnPhasePorts, PHASE_PORT, PITCH_PORT, PM_PORT, PitchedPhase, SYNC_PORT,
};
use crate::rand::Streams;
use kudelma_core::signal::WrapDetector;
use kudelma_core::signal::{EdgeDetector, trigger};
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, StateRing,
    StateSink, Widget, input_index, param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::phase::Phasor;
use kudelma_dsp::systems::attractor::{Attractor as Systems, LORENZ_STEP, Point};
use kudelma_dsp::systems::chaotic_source::{ChaoticSource as Source, System};
use kudelma_dsp::systems::iterated_map::IteratedMap as Map;

/// Lorenz steps per cycle of the phase: 128 steps of 1/128 is one unit of
/// Lorenz's time, about one turn round a lobe.
const LORENZ_STEPS_PER_CYCLE: f64 = 1.0 / LORENZ_STEP;

/// How many cycles of the phase the scope shows: about 16 turns round
/// Lorenz's lobes, or 16 of Hénon's steps, enough for the shape to build
/// up (living-systems.md, Attractor, rule 5).
const TRAIL_CYCLES: u16 = 16;

/// How many steps Chaos Steps's return map shows: enough for a cycle of 8
/// to come round four times, and for chaos to trace the parabola.
const RETURN_MAP_CYCLES: u16 = 32;

/// The System choice for Hénon's map.
const HENON: u32 = 1;

/// Where a phase is and how far it moved since the last frame, from a
/// cable or from an own phase at a rate. Shared by the set's modules, so
/// they read a phase the same way (living-systems.md, Iterated map, rule 3).
#[derive(Clone)]
struct PhaseReader {
    own: Phasor,
    /// The phase last read, to measure how far it moved.
    last: f64,
}

/// How a phase moved in one frame.
struct Moved {
    /// How far it moved forward, from 0 to just under 1, counting a wrap.
    by: f64,
    /// Whether it passed 1 and started again.
    wrapped: bool,
}

impl PhaseReader {
    /// At phase 0.
    fn new() -> Self {
        Self {
            own: Phasor::new(),
            last: 0.0,
        }
    }

    /// Back at phase 0.
    fn reset(&mut self) {
        self.own.reset();
        self.last = 0.0;
    }

    /// Reads one frame: the cable's phase if there is one, otherwise the own
    /// phase advanced at `hz`. A fall of more than half a cycle is a wrap.
    /// A value that is not finite holds the phase where it was.
    fn read(&mut self, cable: Option<f32>, hz: f32, sample_rate: f32) -> Moved {
        let now = match cable {
            Some(p) => {
                let p = f64::from(p);
                if p.is_finite() { p - p.floor() } else { self.last }
            }
            None => {
                self.own.advance(Phasor::step_for(hz.clamp(0.01, 20.0), sample_rate));
                self.own.phase()
            }
        };
        let mut by = now - self.last;
        let wrapped = by < -0.5;
        if wrapped {
            by += 1.0;
        }
        self.last = now;
        Moved { by, wrapped }
    }
}

/// A coordinate port of Attractor's.
const fn coordinate(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Modulation,
        description,
        default: PortDefault::Value(0.0),
        range: PortRange::Span(-1.0, 1.0),
        channels: Channels::PerChannel,
    }
}

/// `core.pattern.attractor` (MT-MOD-06): a point that moves on a strange
/// attractor, Lorenz's or Hénon's. It never repeats and never leaves the
/// shape.
pub static ATTRACTOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.pattern.attractor",
    version: 1,
    name: "Attractor",
    category: "Pattern",
    family: kudelma_core::Family::Modulation,
    description: "A point that moves on a strange attractor, Lorenz's or Hénon's, and never repeats or leaves the \
                  shape. Chaos moves it from still, through cycles, into chaos.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "Drives the system: Lorenz moves on as the phase moves, and Hénon takes one step each \
                          time it wraps. With no cable, it runs its own phase at Rate. A cable replaces it.",
            default: PortDefault::OwnPhase,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge puts the point back at its start, so the same path plays again. With no \
                          cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        coordinate("x", "X", "The first coordinate: which lobe Lorenz is on, or Hénon's x."),
        coordinate("y", "Y", "The second coordinate: Lorenz's y, or Hénon's y."),
        coordinate(
            "z",
            "Z",
            "Lorenz's height, which peaks once per turn. Hénon's map has two coordinates, so Z is 0 for it.",
        ),
        PortSpec {
            name: "side",
            label: "Side",
            signal: SignalType::Gate,
            description: "High while X is above 0: which lobe Lorenz is on, or which half Hénon is in.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "step",
            label: "Step",
            signal: SignalType::Gate,
            description: "Fires at each peak of Lorenz's Z, the sequence Lorenz studied, or at each step of \
                          Hénon's map.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "system",
            label: "System",
            description: "Lorenz: a flow in three coordinates with two lobes. Hénon: a map in two coordinates that \
                          takes one step per cycle of the phase.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Lorenz", "Hénon"]),
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "The own phase's rate: about one turn round a Lorenz lobe, or one Hénon step, per cycle. \
                          Ignored while a phase cable is connected.",
            min: 0.01,
            max: 20.0,
            default: 0.5,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "chaos",
            label: "Chaos",
            description: "From a still point, through cycles, into chaos. Lorenz's ρ runs from 14 to 28 and \
                          Hénon's a from 0.2 to 1.4; 100% is the setting each paper used.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Attractor::new(config))),
    panel: Panel::new(
        18,
        6,
        &[
            Widget::xy_scope(0, 0, "x", "z")
                .trail_cycles("rate", TRAIL_CYCLES)
                .captioned("")
                .shown_when("system", &[0])
                .wide(9),
            // Hénon's map is a set of points, not a path: dots.
            Widget::xy_scope(0, 0, "x", "y")
                .trail_cycles("rate", TRAIL_CYCLES)
                .dots()
                .captioned("")
                .shown_when("system", &[HENON])
                .wide(9),
            Widget::select(9, 0, "system").wide(9),
            Widget::knob(10, 3, "rate"),
            Widget::knob(14, 3, "chaos"),
            Widget::light(0, 0, "step").beside("step"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "step",
        label: "Step",
        description: "Flashes at each step event: a peak of Lorenz's Z, or a step of Hénon's map.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// State for `core.pattern.attractor`.
#[derive(Clone)]
struct Attractor {
    systems: Systems,
    phase: PhaseReader,
    reset: EdgeDetector,
    system: f32,
    rate: f32,
    chaos: f32,
    sample_rate: f32,
    /// Whether a step event happened since the light last read it.
    stepped: BlockFlag,
}

impl Attractor {
    const PHASE: usize = input_index!(ATTRACTOR, "phase");
    const SYSTEM: usize = param_index!(ATTRACTOR, "system");
    const RATE: usize = param_index!(ATTRACTOR, "rate");
    const CHAOS: usize = param_index!(ATTRACTOR, "chaos");

    /// At the start, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            systems: Systems::new(),
            phase: PhaseReader::new(),
            reset: EdgeDetector::new(),
            system: ATTRACTOR.params[Self::SYSTEM].default,
            rate: ATTRACTOR.params[Self::RATE].default,
            chaos: ATTRACTOR.params[Self::CHAOS].default,
            sample_rate: config.sample_rate,
            stepped: BlockFlag::default(),
        }
    }

    /// The point in fixed spans of -1 to 1 (living-systems.md, rule 7).
    fn scaled(point: Point, henon: bool) -> [f32; 3] {
        let [x, y, z] = if henon {
            [point.x / 1.5, point.y / 0.5, 0.0]
        } else {
            [point.x / 20.0, point.y / 30.0, (point.z - 25.0) / 25.0]
        };
        [x, y, z].map(|v| v.clamp(-1.0, 1.0) as f32)
    }
}

impl Module for Attractor {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let cabled = io.is_connected(Self::PHASE);
        let (system, rate, chaos) = (io.param(Self::SYSTEM), io.param(Self::RATE), io.param(Self::CHAOS));
        let ([phase, reset], [x, y, z, side, step]) = io.split::<2, 5>();
        for i in 0..phase.len() {
            if self.reset.rising(reset[i]) {
                self.systems.reset();
                self.phase.reset();
            }
            let cable = cabled.then(|| phase[i]);
            let Moved { by: moved, wrapped } = self.phase.read(cable, rate.at_or(i, self.rate), self.sample_rate);
            let chaos = f64::from(chaos.at_or(i, self.chaos));
            let henon = system.at_or(i, self.system).round() as u32 == HENON;
            let point = if henon {
                if wrapped {
                    self.systems.henon(chaos)
                } else {
                    self.systems.henon_now()
                }
            } else if moved > 0.0 && moved < 0.5 {
                self.systems.lorenz(moved * LORENZ_STEPS_PER_CYCLE, chaos)
            } else {
                self.systems.lorenz_now()
            };
            let [px, py, pz] = Self::scaled(point, henon);
            self.stepped.record(point.step);
            x[i] = px;
            y[i] = py;
            z[i] = pz;
            side[i] = if point.x > 0.0 { 1.0 } else { 0.0 };
            step[i] = trigger(point.step);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.stepped.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SYSTEM => self.system = value,
            Self::RATE => self.rate = value,
            Self::CHAOS => self.chaos = value,
            _ => {}
        }
    }

    /// At the start (live patching spec, rule 7).
    fn reset(&mut self) {
        self.systems.reset();
        self.phase.reset();
        self.reset.reset();
        self.stepped.clear();
    }
}

/// `core.pattern.chaos-steps` (MT-MOD-11): the logistic map, one step per
/// cycle of its phase. Chaos moves it from one settled value, through
/// cycles of 2, 4, and 8, into chaos.
pub static ITERATED_MAP: ModuleDescriptor = ModuleDescriptor {
    id: "core.pattern.chaos-steps",
    version: 1,
    name: "Chaos Steps",
    category: "Pattern",
    family: kudelma_core::Family::Modulation,
    description: "Applies the logistic map, an iterated map, once per cycle of its phase and holds each new value. Chaos moves it \
                  from one settled value, through cycles of 2, 4, and 8, into chaos.",
    inputs: &[
        PortSpec {
            name: "phase",
            label: "Phase",
            signal: SignalType::Phase,
            description: "The map takes one step each time the phase wraps. With no cable, it runs its own phase \
                          at Rate. A cable replaces it.",
            default: PortDefault::OwnPhase,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge puts the value back at Start, so the same run plays again. With no cable, \
                          the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "The value after the last step, from 0 to 1. It holds between steps.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "previous",
            label: "Previous",
            signal: SignalType::Modulation,
            description: "The value before the last step. Against Out it draws the map's return map: the parabola, \
                          or the few points of a cycle.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "step",
            label: "Step",
            signal: SignalType::Gate,
            description: "Fires at each step of the map.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "The own phase's rate: one step per cycle. Ignored while a phase cable is connected.",
            min: 0.01,
            max: 20.0,
            default: 2.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "chaos",
            label: "Chaos",
            description: "The map's r, from 2.8 to 4. Below 17% the value settles; from there it cycles through 2, \
                          4, and 8 values; from about 64% it is chaotic.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "start",
            label: "Start",
            description: "Where Reset puts the value. Kept just off 0 and 1, where the map would stay for ever.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        },
    ],
    role: ModuleRole::Dsp(|config| Box::new(IteratedMap::new(config))),
    panel: Panel::new(
        15,
        6,
        &[
            // The return map, each value against the next (May 1976).
            Widget::xy_scope(0, 0, "previous", "out")
                .trail_cycles("rate", RETURN_MAP_CYCLES)
                .unipolar()
                .dots()
                .captioned("")
                .wide(9),
            Widget::knob(9, 0, "rate"),
            Widget::knob(12, 0, "chaos"),
            Widget::knob(9, 3, "start"),
            Widget::light(0, 0, "step").beside("step"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "step",
        label: "Step",
        description: "Flashes at each step of the map.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// State for `core.pattern.chaos-steps`.
#[derive(Clone)]
struct IteratedMap {
    map: Map,
    /// The value before the last step.
    previous: f64,
    phase: PhaseReader,
    reset: EdgeDetector,
    rate: f32,
    chaos: f32,
    start: f32,
    sample_rate: f32,
    /// Whether the map stepped since the light last read it.
    stepped: BlockFlag,
}

impl IteratedMap {
    const PHASE: usize = input_index!(ITERATED_MAP, "phase");
    const RATE: usize = param_index!(ITERATED_MAP, "rate");
    const CHAOS: usize = param_index!(ITERATED_MAP, "chaos");
    const START: usize = param_index!(ITERATED_MAP, "start");

    /// At Start, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let start = ITERATED_MAP.params[Self::START].default;
        Self {
            map: Map::new(f64::from(start)),
            previous: f64::from(start),
            phase: PhaseReader::new(),
            reset: EdgeDetector::new(),
            rate: ITERATED_MAP.params[Self::RATE].default,
            chaos: ITERATED_MAP.params[Self::CHAOS].default,
            start,
            sample_rate: config.sample_rate,
            stepped: BlockFlag::default(),
        }
    }
}

impl Module for IteratedMap {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let cabled = io.is_connected(Self::PHASE);
        let (rate, chaos, start) = (io.param(Self::RATE), io.param(Self::CHAOS), io.param(Self::START));
        let ([phase, reset], [out, previous, step]) = io.split::<2, 3>();
        for i in 0..phase.len() {
            if self.reset.rising(reset[i]) {
                self.map.reset(f64::from(start.at_or(i, self.start)));
                self.previous = self.map.value();
                self.phase.reset();
            }
            let cable = cabled.then(|| phase[i]);
            let moved = self.phase.read(cable, rate.at_or(i, self.rate), self.sample_rate);
            if moved.wrapped {
                self.previous = self.map.value();
                self.map.step(f64::from(chaos.at_or(i, self.chaos)));
            }
            self.stepped.record(moved.wrapped);
            out[i] = self.map.value() as f32;
            previous[i] = self.previous as f32;
            step[i] = trigger(moved.wrapped);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.stepped.take();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RATE => self.rate = value,
            Self::CHAOS => self.chaos = value,
            Self::START => self.start = value,
            _ => {}
        }
    }

    /// At Start (live patching spec, rule 7).
    fn reset(&mut self) {
        self.map.reset(f64::from(self.start));
        self.previous = self.map.value();
        self.phase.reset();
        self.reset.reset();
        self.stepped.clear();
    }
}

/// `core.osc.chaotic` (MT-SRC-04): a sound source from four chaotic
/// systems, played from a phase like any oscillator (oscillators.md,
/// Chaotic source).
pub static CHAOTIC_SOURCE: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.chaotic",
    version: 1,
    name: "Chaotic Source",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A tone at the pitch from a chaotic system: two maps, Lorenz's flow, or a wandering wave. \
                  Chaos takes it from steady, through lower octaves, into noise.",
    inputs: &[
        PITCH_PORT,
        PHASE_PORT,
        PM_PORT,
        PortSpec {
            description: "Hard sync. Patch another Phase here: each time it wraps, the phase and the system start \
                          again from the start, so the wave repeats at that phase's rate, even in chaos. Ignored \
                          while Phase has a cable.",
            ..SYNC_PORT
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Audio,
            description: "The system's first coordinate as audio, about -1 to 1, with its mean taken off.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "y",
            label: "Y",
            signal: SignalType::Audio,
            description: "The second coordinate: the map's last value, Hénon's or Lorenz's y, or the random wave \
                          a quarter of a cycle back. A partner for Out, for stereo or the scope.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        OWN_TUNE,
        OWN_OCTAVE,
        ParamSpec {
            name: "system",
            label: "System",
            description: "Logistic and Hénon: maps stepped twice a cycle. Lorenz: a flow with two lobes, near \
                          the pitch. Stochastic: a wave whose corners walk at random each cycle.",
            min: 0.0,
            max: 3.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Logistic", "Hénon", "Lorenz", "Stochastic"]),
        ParamSpec {
            name: "chaos",
            label: "Chaos",
            description: "From steady, through octaves below, into noise around the note. For Stochastic, how \
                          far the corners walk each cycle.",
            min: 0.0,
            max: 1.0,
            default: 0.2,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        ParamSpec {
            name: "seed",
            label: "Seed",
            description: "Picks Stochastic's wave and walk. The same seed gives the same sound.",
            min: 1.0,
            max: 65_535.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(ChaoticSource::new(config))),
    panel: Panel::new(
        10,
        12,
        &[
            // The system's own state, before the band limit and the DC
            // blocker shape the sound (panel-widgets.md, XY scope, A module's
            // state). A map's points are a set, not a path: dots.
            Widget::xy_state(0, 0)
                .dots()
                .captioned("")
                .shown_when("system", &[0, 1])
                .wide(10),
            Widget::xy_state(0, 0)
                .captioned("")
                .shown_when("system", &[2, 3])
                .wide(10),
            Widget::select(0, 6, "system").wide(10),
            Widget::knob(0, 9, "tune"),
            Widget::number(3, 9, "octave").wide(4),
            Widget::knob(7, 9, "chaos"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// The Chaotic source's streams: one lane, the stochastic wave's seed word.
pub(crate) const CHAOTIC_SOURCE_STREAMS: Streams = Streams::of(&CHAOTIC_SOURCE, 1);

/// State for `core.osc.chaotic`.
#[derive(Clone)]
struct ChaoticSource {
    source: Source,
    phase: PitchedPhase,
    /// Finds the wraps of the `sync` input.
    sync: WrapDetector,
    /// Whether `sync` was read last frame. The first frame after the cable
    /// comes in has nothing to wrap from, so a cable that never wraps
    /// changes nothing (oscillators.md, rule 19).
    sync_seen: bool,
    /// The phase read last frame, for the step that rounds the edges.
    last: Option<f64>,
    system: f32,
    chaos: f32,
    /// The knob's seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the stochastic wave was last started from.
    active: u32,
    /// The stream channel of this copy, so voices and sides differ.
    channel: usize,
    /// The system's state points not yet given to a state probe: one a map
    /// step, or one a frame, so 1,024 hold eight default blocks
    /// (telemetry.md, State probes).
    points: StateRing<1024>,
}

impl ChaoticSource {
    const PORTS: OwnPhasePorts = OwnPhasePorts::of(&CHAOTIC_SOURCE);
    const SYSTEM: usize = param_index!(CHAOTIC_SOURCE, "system");
    const CHAOS: usize = param_index!(CHAOTIC_SOURCE, "chaos");
    const SEED: usize = param_index!(CHAOTIC_SOURCE, "seed");

    /// At the start, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        let seed = CHAOTIC_SOURCE.params[Self::SEED].default as u32;
        Self {
            source: Source::new(CHAOTIC_SOURCE_STREAMS.word(seed, 0, 0), config.sample_rate),
            phase: PitchedPhase::new(config.sample_rate),
            sync: WrapDetector::new(),
            sync_seen: false,
            last: None,
            system: CHAOTIC_SOURCE.params[Self::SYSTEM].default,
            chaos: CHAOTIC_SOURCE.params[Self::CHAOS].default,
            seed,
            active: seed,
            channel: 0,
            points: StateRing::new(),
        }
    }

    /// Starts the stochastic wave from `seed` on this copy's channel.
    fn reseed(&mut self, seed: u32) {
        self.active = seed;
        self.source.reseed(CHAOTIC_SOURCE_STREAMS.word(seed, self.channel, 0));
    }
}

impl Module for ChaoticSource {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.reseed(self.active);
        }
        let (system, chaos, seed) = (io.param(Self::SYSTEM), io.param(Self::CHAOS), io.param(Self::SEED));
        let (phase_in, [out, y]) = own_phase::split_outputs::<2>(io, Self::PORTS);
        let syncing = phase_in.syncing();
        for i in 0..out.len() {
            let which = System::from_index(system.at_or(i, self.system).round().max(0.0) as u32);
            let chaos = f64::from(chaos.at_or(i, self.chaos));
            let next = seed.map_or(i, self.seed, |v| v.round().max(1.0) as u32);
            if next != self.active {
                self.reseed(next);
            }
            // Hard sync restarts the phase and the system, so the wave
            // repeats (oscillators.md, Chaotic source).
            let wrapped = syncing && self.sync.wrapped(phase_in.sync_at(i)) && self.sync_seen;
            self.sync_seen = syncing && phase_in.sync_at(i).is_finite();
            if wrapped {
                self.phase.reset();
                self.source.restart(which);
                self.last = None;
            }
            let t = f64::from(phase_in.at(i, &mut self.phase));
            // The step since the last frame, the shorter way round: the
            // same from the own phase or a cable (oscillators.md, rule 7).
            let dt = self.last.map_or(0.0, |last| {
                let d = t - last;
                (d - d.round()).abs()
            });
            self.last = Some(t);
            [out[i], y[i]] = self.source.tick(which, t, dt, chaos);
            if let Some(point) = self.source.point() {
                self.points.push(point);
            }
        }
    }

    /// Gives the system's state points to the scope (telemetry.md, State
    /// probes). It only drains them: the sound is the same without it.
    fn state_points(&mut self, sink: &mut StateSink<'_>) {
        self.points.drain_into(sink);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if Self::PORTS.set_param(&mut self.phase, index, value) {
            return;
        }
        match index {
            Self::SYSTEM => self.system = value,
            Self::CHAOS => self.chaos = value,
            Self::SEED => {
                self.seed = value.round().max(1.0) as u32;
                self.reseed(self.seed);
            }
            _ => {}
        }
    }

    /// At the start (live patching spec, rule 7).
    fn reset(&mut self) {
        self.phase.reset();
        self.sync.reset();
        self.sync_seen = false;
        self.last = None;
        self.source.reset();
        self.reseed(self.active);
        self.points.clear();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &ATTRACTOR,
    &ITERATED_MAP,
    &CHAOTIC_SOURCE,
];

#[cfg(test)]
mod tests;
