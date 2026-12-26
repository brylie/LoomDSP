//! Random and stepped sources (FR-LIB-01).

use crate::math::{DEFAULT_RANGE, WIDE_RANGES};
use kudelma_core::signal::EdgeDetector;
use kudelma_core::{
    BlockFlag, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, ForkDraw, Module, ModuleConfig,
    ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext,
    SignalType, Widget, display_index, param_index,
};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, TraceDraw, TraceFrom, TraceLine, TraceMark};
use kudelma_dsp::random::Rng;
use kudelma_rt::Smoothed;

pub(crate) mod fractal_noise;

pub use fractal_noise::FRACTAL_NOISE;

/// A module's random streams (p2-modules.md, rule 1). Each module
/// that draws random numbers declares one, beside its descriptor, with the
/// number of lanes it uses, and takes every stream from it.
///
/// A stream starts from a 64-bit word: the module's key in the top half,
/// and in the bottom half the seed (bits 0 to 15), the side (bit 16), the
/// lane (17 to 23), and the voice (24 to 27). The word is folded to 32
/// bits ([`kudelma_dsp::random::fold_wide`]). At each module's default seed
/// no two streams of any modules, voices, sides, or lanes start alike; a
/// test checks it. A seed the user changes is mixed with the key, so two
/// streams then meet only by chance, about 1 in 2^32 for any pair, as with
/// any seeded generator.
pub(crate) struct Streams {
    /// The module the streams belong to.
    pub(crate) descriptor: &'static ModuleDescriptor,
    /// The module's key, from its ID ([`key_of`]).
    key: u32,
    /// How many lanes the module uses, numbered from 0.
    pub(crate) lanes: u32,
}

impl Streams {
    /// The streams of `descriptor`, which uses `lanes` lanes.
    pub(crate) const fn of(descriptor: &'static ModuleDescriptor, lanes: u32) -> Self {
        Self {
            descriptor,
            key: key_of(descriptor.id),
            lanes,
        }
    }

    /// The same streams with the key of the name `was`, an ID without
    /// `core.`: the one the module had when its streams were first drawn. A
    /// renamed module states it, so it keeps its random numbers (ADR-0104).
    pub(crate) const fn first_named(self, was: &str) -> Self {
        Self {
            key: key_of(was),
            ..self
        }
    }

    /// The stream for `seed`, canonical voice and side `channel`
    /// (`osc::stream_channel`), and `lane`.
    pub(crate) fn rng(&self, seed: u32, channel: usize, lane: u32) -> Rng {
        Rng::new(self.word(seed, channel, lane))
    }

    /// The 32-bit word [`Self::rng`] starts from, for an algorithm that
    /// takes a seed word rather than a stream, such as Fractal Noise's
    /// slopes or Noise's generator.
    pub(crate) fn word(&self, seed: u32, channel: usize, lane: u32) -> u32 {
        debug_assert!(
            lane < self.lanes,
            "{} uses {} lanes, not lane {lane}",
            self.descriptor.id,
            self.lanes
        );
        debug_assert!(seed < 1 << 16 && channel < 32 && lane < 128);
        let low = seed | ((channel as u32 & 1) << 16) | lane << 17 | (channel as u32 >> 1) << 24;
        kudelma_dsp::random::fold_wide(u64::from(self.key) << 32 | u64::from(low))
    }
}

/// The prefix of every built-in module ID (ADR-0100). It is not part of a
/// module's stream key.
const BUILT_IN: &[u8] = b"core.";

/// Where every stream key starts: the 32-bit FNV-1a state after the five
/// bytes `loom.`, the prefix that built-in module IDs had first. Keeping it
/// means that no random module changed its sound when the prefix changed to
/// `core.` (ADR-0100). It is a fixed number now, and never follows a prefix.
const KEY_START: u32 = 0x42CA_00D6;

/// A module's stream key: the 32-bit FNV-1a hash (Fowler, Noll, and Vo) of
/// its ID without the built-in prefix, from [`KEY_START`]. Renaming the rest
/// of a module's ID changes its key, so a renamed module states the name it
/// had ([`Streams::first_named`]).
const fn key_of(id: &str) -> u32 {
    let bytes = id.as_bytes();
    let mut i = if has_built_in_prefix(bytes) { BUILT_IN.len() } else { 0 };
    let mut hash = KEY_START;
    while i < bytes.len() {
        hash ^= bytes[i] as u32;
        hash = hash.wrapping_mul(0x0100_0193);
        i += 1;
    }
    hash
}

/// Whether an ID starts with [`BUILT_IN`], in a form a constant can use.
const fn has_built_in_prefix(id: &[u8]) -> bool {
    let mut i = 0;
    while i < BUILT_IN.len() {
        if i >= id.len() || id[i] != BUILT_IN[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Random's stream: one lane. A second value is a second Random with
/// another seed (ADR-0081).
pub(crate) const RANDOM_STREAMS: Streams = Streams::of(&RANDOM, 1);

/// Chance's stream: one lane.
pub(crate) const CHANCE_STREAMS: Streams = Streams::of(&CHANCE, 1);

/// The `seed` parameter of every random module (M2 modules, rule 1).
pub(crate) const fn seed_param(description: &'static str) -> ParamSpec {
    ParamSpec {
        name: "seed",
        label: "Seed",
        description,
        min: 1.0,
        max: 65535.0,
        default: 1.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
}

/// A seed value as the whole number the streams start from.
pub(crate) fn seed_from(value: f32) -> u32 {
    value.round().clamp(1.0, 65535.0) as u32
}

/// `core.mod.random` (MT-RAND-01): a new random value on each trigger, within
/// a range, or a random walk.
pub static RANDOM: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.random",
    version: 1,
    name: "Random",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "A new random value on each trigger, within a range, or a random walk. The seed makes it repeatable.",
    inputs: &[
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge makes a new value on both outputs.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge restarts the values from the seed. A walk also goes back to the middle. With no cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "A random value. It starts in the middle of the range.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Jump: each trigger picks a new value. Walk: each trigger moves a little from the last value.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Jump", "Walk"]),
        ParamSpec {
            name: "low",
            label: "Low",
            description: "One end of the range.",
            min: -10.0,
            max: 10.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .smooth(0.005)
        .ranges(WIDE_RANGES, DEFAULT_RANGE),
        ParamSpec {
            name: "high",
            label: "High",
            description: "The other end of the range.",
            min: -10.0,
            max: 10.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .smooth(0.005)
        .ranges(WIDE_RANGES, DEFAULT_RANGE),
        ParamSpec {
            name: "distribution",
            label: "Distribution",
            description: "Uniform: every value is equally likely. Centred: values near the middle are more likely.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Uniform", "Centred"]),
        ParamSpec {
            name: "walk_size",
            label: "Walk size",
            description: "The largest move of a walk, as a share of the range.",
            min: 0.0,
            max: 1.0,
            default: 0.1,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .shown_when("mode", &[1]),
        // 0 means no glide, so the time mapping keeps it on the knob
        // (modulation.md, Parameter mapping).
        ParamSpec {
            name: "glide",
            label: "Glide",
            description: "The time each output takes to reach a new value, as a linear ramp. At 0 it steps.",
            min: 0.0,
            max: 5.0,
            default: 0.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
        seed_param("Picks the sequence of values. The same seed gives the same values."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Random::new(config))),
    // The time trace across the tile, the controls under it
    // (module-faces.md, The time trace).
    panel: Panel::new(
        12,
        12,
        &[
            Widget::face(0, 0, 12, 6, &RANDOM_FACE),
            Widget::two_way(0, 6, "mode"),
            Widget::two_way(6, 6, "distribution"),
            Widget::range(0, 9, "low", "high", "Range"),
            Widget::knob(6, 9, "walk_size").captioned("Walk"),
            Widget::knob(9, 9, "glide"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The output of Random. `position` is where the output is going, from 0 to
/// 1 inside the range, so a moved range rescales the output at once and a
/// walk cannot leave it.
///
/// A glide is counted in frames and each value is computed from its start, so
/// rounding cannot build up and the glide ends exactly on its target.
#[derive(Clone)]
struct Voice {
    rng: Rng,
    position: f32,
    from: f32,
    glide_frames: u32,
    glide_done: u32,
}

impl Voice {
    /// The position the output is at now.
    fn current(&self) -> f32 {
        if self.glide_done >= self.glide_frames {
            self.position
        } else {
            self.from + (self.position - self.from) * (self.glide_done as f32 / self.glide_frames as f32)
        }
    }

    /// Goes to the middle at once, with no glide.
    fn centre(&mut self) {
        self.position = 0.5;
        self.from = 0.5;
        self.glide_frames = 0;
        self.glide_done = 0;
    }

    /// Takes a new position on a trigger. Always two draws, whatever the
    /// settings, so a change of mode or shape does not shift later numbers.
    fn trigger(&mut self, walk: bool, centred: bool, step: f32, glide_frames: u32) {
        let (first, second) = (self.rng.draw(), self.rng.draw());
        let draw = if centred { (first + second) * 0.5 } else { first };
        self.from = self.current();
        self.position = if walk {
            bounce(self.position + step * (2.0 * draw - 1.0))
        } else {
            draw
        };
        self.glide_frames = glide_frames;
        self.glide_done = 0;
    }
}

/// Reflects a position that moved past 0 or 1 back by the overshoot, so
/// values spread over the whole range and never stick to an edge. One
/// reflection is enough: a move is never larger than 1.
fn bounce(position: f32) -> f32 {
    let reflected = if position < 0.0 {
        -position
    } else if position > 1.0 {
        2.0 - position
    } else {
        position
    };
    reflected.clamp(0.0, 1.0)
}

/// State for `core.mod.random`.
#[derive(Clone)]
struct Random {
    voice: Voice,
    trigger: EdgeDetector,
    reset: EdgeDetector,
    walk: bool,
    centred: bool,
    low: Smoothed,
    high: Smoothed,
    step: f32,
    glide: f32,
    sample_rate: f32,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the streams last started from: the modulated seed while an
    /// assignment is active, otherwise the base.
    active: u32,
    /// The stereo channel the streams last started for.
    channel: usize,
}

impl Random {
    const MODE: usize = param_index!(RANDOM, "mode");
    const LOW: usize = param_index!(RANDOM, "low");
    const HIGH: usize = param_index!(RANDOM, "high");
    const SHAPE: usize = param_index!(RANDOM, "distribution");
    const STEP: usize = param_index!(RANDOM, "walk_size");
    const GLIDE: usize = param_index!(RANDOM, "glide");
    const SEED: usize = param_index!(RANDOM, "seed");

    /// A module with every parameter at its default, its output in the
    /// middle of the range, and its streams started from seed 1.
    fn new(config: &ModuleConfig) -> Self {
        let smoothed = |index: usize, value: f32| {
            Smoothed::new(value, config.sample_rate, RANDOM.params[index].options.smooth_seconds)
        };
        let mut random = Self {
            voice: Voice {
                rng: RANDOM_STREAMS.rng(1, 0, 0),
                position: 0.5,
                from: 0.5,
                glide_frames: 0,
                glide_done: 0,
            },
            trigger: EdgeDetector::new(),
            reset: EdgeDetector::new(),
            walk: false,
            centred: false,
            low: smoothed(Self::LOW, 0.0),
            high: smoothed(Self::HIGH, 1.0),
            step: 0.1,
            glide: 0.0,
            sample_rate: config.sample_rate,
            seed: 1,
            active: 1,
            channel: 0,
        };
        random.restart(1);
        random
    }

    /// Starts the stream again from `seed`. The position stays.
    fn restart(&mut self, seed: u32) {
        self.voice.rng = RANDOM_STREAMS.rng(seed, self.channel, 0);
    }
}

impl Module for Random {
    /// Takes the running state of another instance, then starts the streams
    /// again from the seed (stereo spec, rule 27).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        self.restart(self.active);
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != (ctx.voice() - 1) * 2 + ctx.channel() {
            self.channel = (ctx.voice() - 1) * 2 + ctx.channel();
            self.restart(self.active);
        }
        let (mode, low, high) = (io.param(Self::MODE), io.param(Self::LOW), io.param(Self::HIGH));
        let (shape, step, glide) = (io.param(Self::SHAPE), io.param(Self::STEP), io.param(Self::GLIDE));
        let seed = io.param(Self::SEED);
        let ([trigger, reset], [out]) = io.split::<2, 1>();
        for i in 0..trigger.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.active = next;
                self.restart(next);
            }
            let walk = mode.map_or(i, self.walk, |v| v >= 0.5);
            // A reset comes before a trigger on the same frame, so the
            // trigger gets the first value of the sequence.
            if self.reset.rising(reset[i]) {
                self.restart(self.active);
                if walk {
                    // The same walk must replay, so a glide in progress
                    // ends here. In step mode it finishes, and the output
                    // then holds until the next trigger.
                    self.voice.centre();
                }
            }
            if self.trigger.rising(trigger[i]) {
                let centred = shape.map_or(i, self.centred, |v| v >= 0.5);
                let step = step.at_or(i, self.step);
                let frames = (glide.at_or(i, self.glide) * self.sample_rate).round() as u32;
                self.voice.trigger(walk, centred, step, frames);
            }
            let low = low.at_or(i, self.low.tick());
            let high = high.at_or(i, self.high.tick());
            let (bottom, span) = (low.min(high), (high - low).abs());
            out[i] = bottom + self.voice.current() * span;
            self.voice.glide_done = self.voice.glide_done.saturating_add(1);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.walk = value >= 0.5,
            Self::LOW => self.low.set_target(value),
            Self::HIGH => self.high.set_target(value),
            Self::SHAPE => self.centred = value >= 0.5,
            Self::STEP => self.step = value,
            Self::GLIDE => self.glide = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.active = self.seed;
                self.restart(self.seed);
            }
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::LOW => self.low.gliding(),
            Self::HIGH => self.high.gliding(),
            _ => None,
        }
    }

    /// Back to the middle and the start of the sequence, with the range
    /// snapped to its targets (live patching spec, rule 7).
    fn reset(&mut self) {
        self.trigger.reset();
        self.reset.reset();
        self.voice.centre();
        let (low, high) = (self.low.target(), self.high.target());
        self.low.reset(low);
        self.high.reset(high);
        self.restart(self.active);
    }
}

/// One gate port of Chance.
const fn chance_gate(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    channels: Channels,
) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels,
    }
}

/// `core.gate.chance` (MT-RAND-03): sends each trigger or gate to A or B by
/// chance. More lanes are more Chance modules.
pub static CHANCE: ModuleDescriptor = ModuleDescriptor {
    id: "core.gate.chance",
    version: 1,
    name: "Chance",
    category: "Gate",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Passes each trigger or gate to output A with a set chance, and to output B otherwise.",
    inputs: &[
        chance_gate(
            "trigger",
            "Trigger",
            "A trigger or gate. Each rising edge makes a new choice.",
            Channels::Downmix,
        ),
        chance_gate(
            "reset",
            "Reset",
            "A rising edge restarts the choices from the seed. With no cable, the transport's return to bar 1 resets it.",
            Channels::Downmix,
        )
        .with_default(PortDefault::TransportReset),
    ],
    outputs: &[
        chance_gate(
            "a",
            "A",
            "Carries the input when the choice was A, or stays high with Latch on.",
            Channels::PerChannel,
        ),
        chance_gate(
            "b",
            "B",
            "Carries the input when the choice was B, or stays high with Latch on.",
            Channels::PerChannel,
        ),
    ],
    params: &[
        ParamSpec {
            name: "chance",
            label: "Chance",
            description: "How likely each choice is to be A. At 0% it never is; at 100% it always is.",
            min: 0.0,
            max: 1.0,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .share_of("A"),
        ParamSpec {
            name: "latch",
            label: "Latch",
            description: "On: the chosen output stays high until the next choice. Off: it carries the input.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        seed_param("Picks the sequence of choices. The same seed gives the same choices."),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Chance::new())),
    panel: Panel::new(
        9,
        3,
        &[
            Widget::face(0, 0, 0, 0, &CHANCE_FACE),
            Widget::toggle(1, 0, "latch"),
            Widget::knob(5, 0, "chance"),
            Widget::light(0, 0, "a").beside("a"),
            Widget::light(0, 0, "b").beside("b"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "a",
            label: "A",
            description: "High while output A is.",
            kind: DisplayKind::Gate,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "b",
            label: "B",
            description: "High while output B is.",
            kind: DisplayKind::Gate,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "choice",
            label: "Choice",
            description: "The last choice: 0 before any, 1 for A, 2 for B.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 2.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Chance's face: a path from Trigger that forks to A and B, with the way
/// taken lit (module-faces.md, The fork form).
static CHANCE_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Fork,
    handles: &[],
    reads: &["a", "b", "choice"],
    mode: Some("latch"),
    draws: FaceDraw::Fork(ForkDraw {
        from: "trigger",
        ways: ["a", "b"],
        lit: ["a", "b"],
        choice: "choice",
        odds: "chance",
    }),
};

/// Where the input is going.
#[derive(Clone, Copy, PartialEq)]
enum Route {
    /// The input is low with Latch off, or nothing is chosen yet with it
    /// on, so both outputs are 0.
    Off,
    /// The last rising edge picked A.
    A,
    /// The last rising edge picked B.
    B,
}

/// State for `core.gate.chance`.
#[derive(Clone)]
struct Chance {
    chance: f32,
    edge: EdgeDetector,
    rng: Rng,
    route: Route,
    reset: EdgeDetector,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the stream last started from: the modulated seed while an
    /// assignment is active, otherwise the base.
    active: u32,
    /// The stereo channel the stream last started for.
    channel: usize,
    /// Latch on: the chosen output stays high until the next rising edge.
    latch: bool,
    /// The last choice, for the face: 0 before any, 1 for A, 2 for B.
    last: u8,
    /// Set by a reset with Latch off during a held gate: the last choice
    /// goes to 0 when that gate ends, so the face never says "No choice yet"
    /// beside a lit way (module-faces.md, The fork form, A reset).
    forget: bool,
    /// Whether A and B were high at any frame since the last display read
    /// (telemetry.md, Gate values).
    lit: [BlockFlag; 2],
}

impl Chance {
    const CHANCE: usize = param_index!(CHANCE, "chance");
    const SEED: usize = param_index!(CHANCE, "seed");
    const LATCH: usize = param_index!(CHANCE, "latch");
    const A: usize = display_index!(CHANCE, "a");
    const B: usize = display_index!(CHANCE, "b");
    const CHOICE: usize = display_index!(CHANCE, "choice");

    /// A module with every parameter at its default, low, and its stream
    /// started from seed 1.
    fn new() -> Self {
        Self {
            chance: 0.5,
            edge: EdgeDetector::new(),
            rng: CHANCE_STREAMS.rng(1, 0, 0),
            route: Route::Off,
            reset: EdgeDetector::new(),
            seed: 1,
            active: 1,
            channel: 0,
            latch: false,
            last: 0,
            forget: false,
            lit: Default::default(),
        }
    }

    /// Starts the stream again from `seed`.
    fn restart(&mut self, seed: u32) {
        self.rng = CHANCE_STREAMS.rng(seed, self.channel, 0);
    }
}

impl Module for Chance {
    /// Takes the running state of another instance, then starts the stream
    /// again from the seed (stereo spec, rule 27).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        self.restart(self.active);
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != (ctx.voice() - 1) * 2 + ctx.channel() {
            self.channel = (ctx.voice() - 1) * 2 + ctx.channel();
            self.restart(self.active);
        }
        let seed = io.param(Self::SEED);
        let chance = io.param(Self::CHANCE);
        let latch = io.param(Self::LATCH);
        let ([trigger, reset], [a, b]) = io.split::<2, 2>();
        for i in 0..trigger.len() {
            let latch = latch.map_or(i, self.latch, |v| v >= 0.5);
            let next = seed.map_or(i, self.seed, seed_from);
            let restart = self.reset.rising(reset[i]);
            if next != self.active || restart {
                self.active = next;
                self.restart(next);
            }
            // With Latch on, a reset also drops both outputs until the next
            // choice. With it off it keeps a held gate, whose choice the
            // face forgets when the gate ends.
            if restart && latch {
                self.route = Route::Off;
                self.last = 0;
            } else if restart {
                self.forget = true;
            }
            let input = trigger[i];
            if self.edge.rising(input) {
                let chance = chance.at_or(i, self.chance);
                self.route = if self.rng.draw() < chance { Route::A } else { Route::B };
                self.last = if self.route == Route::A { 1 } else { 2 };
                self.forget = false;
            } else if !self.edge.is_high() && !latch {
                self.route = Route::Off;
            }
            if self.forget && self.route == Route::Off {
                self.last = 0;
                self.forget = false;
            }
            // Latch holds the chosen side high; without it the side carries the
            // input.
            let level = if latch { 1.0 } else { input };
            a[i] = if self.route == Route::A { level } else { 0.0 };
            b[i] = if self.route == Route::B { level } else { 0.0 };
            // A way is lit while its output carries the gate, or holds high.
            let high = latch || self.edge.is_high();
            self.lit[0].record(high && self.route == Route::A);
            self.lit[1].record(high && self.route == Route::B);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[Self::A] = self.lit[0].take();
        values[Self::B] = self.lit[1].take();
        values[Self::CHOICE] = f32::from(self.last);
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::LATCH => self.latch = value >= 0.5,
            Self::CHANCE => self.chance = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.active = self.seed;
                self.restart(self.seed);
            }
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.reset.reset();
        self.edge.reset();
        self.route = Route::Off;
        self.last = 0;
        self.forget = false;
        // Defensive: the engine takes the flags after each block
        // (telemetry.md, Gate values, rule 6).
        self.lit.iter().for_each(BlockFlag::clear);
        self.restart(self.active);
    }
}

/// Random's time trace: its values bright inside its range, which is
/// faintly filled with its two ends dashed, with Glide as slopes, and each trigger lit in the lane under
/// them (module-faces.md, The time trace).
static RANDOM_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::TimeTrace,
    handles: &[],
    reads: &[],
    mode: Some("mode"),
    draws: FaceDraw::TimeTrace(TraceDraw {
        lines: &[TraceLine::output("out"), TraceLine::lane(TraceFrom::Input("trigger"))],
        range: Some(random_range),
        marks: random_marks,
    }),
};

/// Random's range, low end first, whichever of Low and High is lower.
fn random_ends(params: &[f32]) -> [f32; 2] {
    let (low, high) = (params[Random::LOW], params[Random::HIGH]);
    [low.min(high), low.max(high)]
}

/// Random's plot: its range, fixed, as its output never leaves it, with a
/// tenth of it spare at each end so the dashed ends stand clear of the
/// well's edge; a range of no width gets half a unit each side.
fn random_range(params: &[f32]) -> [f32; 2] {
    let [low, high] = random_ends(params);
    let spare = if high > low { (high - low) / 10.0 } else { 0.5 };
    [low - spare, high + spare]
}

/// Random's range: the span between its ends faintly filled, and each end
/// dashed.
fn random_marks(params: &[f32]) -> Vec<TraceMark> {
    let [low, high] = random_ends(params);
    vec![TraceMark::span(low, high), TraceMark::at(low), TraceMark::at(high)]
}

/// Sample and Hold's time trace: the input faint, the held stairs bright,
/// and each trigger lit in the lane under them (module-faces.md, The time
/// trace).
static SAMPLE_HOLD_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::TimeTrace,
    handles: &[],
    reads: &[],
    mode: Some("mode"),
    draws: FaceDraw::TimeTrace(TraceDraw {
        lines: &[
            TraceLine::input("in"),
            TraceLine::output("out"),
            TraceLine::lane(TraceFrom::Input("trigger")),
        ],
        range: None,
        marks: kudelma_core::no_marks,
    }),
};

/// `core.mod.sample-hold` (MT-RAND-02): takes a value and holds it.
pub static SAMPLE_HOLD: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.sample-hold",
    version: 1,
    name: "Sample and Hold",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "Takes the input's value on a trigger and holds it. With noise on the input, it makes stepped random values.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Modulation,
            description: "The signal to sample.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge takes a new value (Sample), or lets the input through while high (Track).",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The held value. It starts at 0.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "mode",
        label: "Mode",
        description: "Sample: take the value on the rising edge. Track: follow the input while the trigger is high.",
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Sample", "Track"])],
    role: ModuleRole::Dsp(|_| {
        Box::new(SampleHold {
            track: false,
            edge: EdgeDetector::new(),
            held: 0.0,
        })
    }),
    // The time trace across the tile, the mode centred under it
    // (module-faces.md, The time trace).
    panel: Panel::new(
        11,
        9,
        &[
            Widget::face(0, 0, 11, 6, &SAMPLE_HOLD_FACE),
            Widget::two_way(2, 6, "mode").wide(7),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `core.mod.sample-hold`: `track` is the mode, `edge` finds the
/// trigger edges, and `held` is the value on the output.
#[derive(Clone)]
struct SampleHold {
    track: bool,
    edge: EdgeDetector,
    held: f32,
}

impl SampleHold {
    const MODE: usize = param_index!(SAMPLE_HOLD, "mode");
}

impl Module for SampleHold {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let mode_mod = io.param(Self::MODE);
        let ([input, trigger], [out]) = io.split::<2, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            let track = mode_mod.map_or(i, self.track, |v| v >= 0.5);
            // The detector sees every frame, so a mode change is no event.
            let rising = self.edge.rising(trigger[i]);
            let take = if track { self.edge.is_high() } else { rising };
            if take && input[i].is_finite() {
                self.held = input[i];
            }
            *out = self.held;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::MODE {
            self.track = value >= 0.5;
        }
    }

    fn reset(&mut self) {
        self.held = 0.0;
        self.edge.reset();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &SAMPLE_HOLD,
    &CHANCE,
    &RANDOM,
    &FRACTAL_NOISE,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod chance_tests;

#[cfg(test)]
mod random_tests;
