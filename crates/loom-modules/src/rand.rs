//! Random and stepped sources (FR-LIB-01).

use crate::math::{DEFAULT_RANGE, WIDE_RANGES};
use loom_core::signal::EdgeDetector;
use loom_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget,
};
use loom_dsp::random::Rng;
use loom_rt::Smoothed;

mod fractal_noise;

pub use fractal_noise::FRACTAL_NOISE;

/// The stream for a seed, canonical voice/side `channel`, and stream number.
/// Seed uses bits 0 to 15, side 16, stream 17 to 23, and voice 24 to 27.
/// Voice 1 retains its existing sequences; voices cannot collide with lanes.
pub(crate) fn stream(seed: u32, channel: usize, number: u32) -> Rng {
    Rng::new(stream_word(seed, channel, number))
}

/// The word [`stream`] starts from, for an algorithm that takes a seed word
/// rather than a stream, such as Fractal Noise's slopes.
pub(crate) fn stream_word(seed: u32, channel: usize, number: u32) -> u32 {
    debug_assert!(channel < 32 && number < 128);
    seed | ((channel as u32 & 1) << 16) | number << 17 | (channel as u32 >> 1) << 24
}

/// The stream number Voice spread draws its Random offsets from
/// (`docs/design/polyphony.md`, Voice spread). The numbers already taken all
/// start at 0: Random's two outputs use 0 and 1, Chance's four lanes use 0 to
/// 3, Selector uses 0, and Shift Register uses 8. Voice spread's own number keeps its offsets apart
/// from those streams at the same seed, so its first values do not repeat
/// theirs. A new user of `stream` picks a number not listed here and adds
/// it to this list.
pub(crate) const VOICE_SPREAD_STREAM: u32 = 64;

/// The stream number Brownian draws its pushes from (`phys.rs`), listed
/// here with the others so no two users share one.
pub(crate) const BROWNIAN_STREAM: u32 = 65;

/// The stream number Fractal Noise takes its slopes from.
pub(crate) const FRACTAL_NOISE_STREAM: u32 = 66;

/// The first of the four stream numbers Coupled Phases draws its rate offsets
/// and starts from: phase `i` uses `COUPLED_STREAM + i`, so 67 to 70.
pub(crate) const COUPLED_STREAM: u32 = 67;

/// The first of the four stream numbers Note variation draws from, 71 to
/// 74: chance, delay, velocity, and pitch (`docs/design/note-effects.md`,
/// Note variation).
pub(crate) const VARIATION_STREAMS: u32 = 71;

/// The stream number Strum's Random direction draws from
/// (`docs/design/note-effects.md`, Strum).
pub(crate) const STRUM_STREAM: u32 = 75;

/// The stream number the Arpeggiator's Random pattern draws from
/// (`docs/design/note-effects.md`, Arpeggiator).
pub(crate) const ARPEGGIATOR_STREAM: u32 = 76;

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

/// `loom.mod.random` (MT-RAND-01): a new random value on each trigger, within
/// a range, or a random walk.
pub static RANDOM: ModuleDescriptor = ModuleDescriptor {
    id: "loom.mod.random",
    version: 1,
    name: "Random",
    category: "Modulation source",
    family: loom_core::Family::Modulation,
    description: "A new random value on each trigger, within a range, or a random walk. The seed makes it repeatable.",
    inputs: &[
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge makes a new value on both outputs.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge restarts the values from the seed. A walk also goes back to the middle.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "A random value. It starts in the middle of the range.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "out2",
            label: "Out 2",
            signal: SignalType::Modulation,
            description: "A second random value, independent of the first.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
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
    panel: Panel::new(
        12,
        5,
        &[
            Widget::select(0, 0, "mode"),
            Widget::select(6, 0, "distribution"),
            Widget::range(0, 2, "low", "high", "Range"),
            Widget::knob(6, 2, "walk_size"),
            Widget::knob(9, 2, "glide"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// One output of Random. `position` is where the output is going, from 0 to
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

/// State for `loom.mod.random`.
#[derive(Clone)]
struct Random {
    voices: [Voice; 2],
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
    const MODE: usize = RANDOM.param_index("mode").unwrap();
    const LOW: usize = RANDOM.param_index("low").unwrap();
    const HIGH: usize = RANDOM.param_index("high").unwrap();
    const SHAPE: usize = RANDOM.param_index("distribution").unwrap();
    const STEP: usize = RANDOM.param_index("walk_size").unwrap();
    const GLIDE: usize = RANDOM.param_index("glide").unwrap();
    const SEED: usize = RANDOM.param_index("seed").unwrap();

    /// A module with every parameter at its default, its outputs in the
    /// middle of the range, and its streams started from seed 1.
    fn new(config: &ModuleConfig) -> Self {
        let smoothed = |index: usize, value: f32| {
            Smoothed::new(value, config.sample_rate, RANDOM.params[index].options.smooth_seconds)
        };
        let mut random = Self {
            voices: std::array::from_fn(|_| Voice {
                rng: stream(1, 0, 0),
                position: 0.5,
                from: 0.5,
                glide_frames: 0,
                glide_done: 0,
            }),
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

    /// Starts each output's stream again from `seed`. Positions stay.
    fn restart(&mut self, seed: u32) {
        for (number, voice) in self.voices.iter_mut().enumerate() {
            voice.rng = stream(seed, self.channel, number as u32);
        }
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
        let ([trigger, reset], [out, out2]) = io.split::<2, 2>();
        let mut outs = [out, out2];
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
                    self.voices.iter_mut().for_each(Voice::centre);
                }
            }
            if self.trigger.rising(trigger[i]) {
                let centred = shape.map_or(i, self.centred, |v| v >= 0.5);
                let step = step.at_or(i, self.step);
                let frames = (glide.at_or(i, self.glide) * self.sample_rate).round() as u32;
                for voice in &mut self.voices {
                    voice.trigger(walk, centred, step, frames);
                }
            }
            let low = low.at_or(i, self.low.tick());
            let high = high.at_or(i, self.high.tick());
            let (bottom, span) = (low.min(high), (high - low).abs());
            for (voice, out) in self.voices.iter_mut().zip(&mut outs) {
                out[i] = bottom + voice.current() * span;
                voice.glide_done = voice.glide_done.saturating_add(1);
            }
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
        self.voices.iter_mut().for_each(Voice::centre);
        let (low, high) = (self.low.target(), self.high.target());
        self.low.reset(low);
        self.high.reset(high);
        self.restart(self.active);
    }
}

/// One trigger input of Chance.
const fn chance_trigger(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// One output of Chance.
const fn chance_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// One lane's chance parameter.
const fn chance_param(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 1.0,
        default: 0.5,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
}

/// `loom.gate.chance` (MT-RAND-03): sends each trigger or gate to A or B by
/// chance, in four lanes.
pub static CHANCE: ModuleDescriptor = ModuleDescriptor {
    id: "loom.gate.chance",
    version: 1,
    name: "Chance",
    category: "Gate",
    family: loom_core::Family::TimeAndRhythm,
    description: "Four lanes that pass each trigger or gate to output A with a set chance, and to output B otherwise.",
    inputs: &[
        chance_trigger(
            "trigger1",
            "Trigger 1",
            "Lane 1's trigger or gate. Each rising edge makes a new choice.",
        ),
        chance_trigger(
            "trigger2",
            "Trigger 2",
            "Lane 2's trigger or gate. With no cable, it follows the lane above.",
        ),
        chance_trigger(
            "trigger3",
            "Trigger 3",
            "Lane 3's trigger or gate. With no cable, it follows the lane above.",
        ),
        chance_trigger(
            "trigger4",
            "Trigger 4",
            "Lane 4's trigger or gate. With no cable, it follows the lane above.",
        ),
        chance_trigger(
            "reset",
            "Reset",
            "A rising edge restarts every lane's choices from the seed.",
        ),
    ],
    outputs: &[
        chance_output("a1", "A 1", "Carries lane 1's input when the choice was A."),
        chance_output("a2", "A 2", "Carries lane 2's input when the choice was A."),
        chance_output("a3", "A 3", "Carries lane 3's input when the choice was A."),
        chance_output("a4", "A 4", "Carries lane 4's input when the choice was A."),
        chance_output("b1", "B 1", "Carries lane 1's input when the choice was B."),
        chance_output("b2", "B 2", "Carries lane 2's input when the choice was B."),
        chance_output("b3", "B 3", "Carries lane 3's input when the choice was B."),
        chance_output("b4", "B 4", "Carries lane 4's input when the choice was B."),
    ],
    params: &[
        chance_param(
            "chance1",
            "Chance 1",
            "How likely lane 1 is to pick A. At 0 it never does; at 1 it always does.",
        ),
        chance_param(
            "chance2",
            "Chance 2",
            "How likely lane 2 is to pick A. At 0 it never does; at 1 it always does.",
        ),
        chance_param(
            "chance3",
            "Chance 3",
            "How likely lane 3 is to pick A. At 0 it never does; at 1 it always does.",
        ),
        chance_param(
            "chance4",
            "Chance 4",
            "How likely lane 4 is to pick A. At 0 it never does; at 1 it always does.",
        ),
        seed_param("Picks the sequence of choices. The same seed gives the same choices."),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Chance::new())),
    panel: Panel::new(
        12,
        3,
        &[
            // Each lane is labelled once, by its number (principle 10).
            Widget::knob(0, 0, "chance1").captioned("1"),
            Widget::knob(3, 0, "chance2").captioned("2"),
            Widget::knob(6, 0, "chance3").captioned("3"),
            Widget::knob(9, 0, "chance4").captioned("4"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Where a lane's input is going.
#[derive(Clone, Copy, PartialEq)]
enum Route {
    /// The input is low, so both outputs are 0.
    Off,
    /// The last rising edge picked A.
    A,
    /// The last rising edge picked B.
    B,
}

/// One lane of Chance. Its stream moves only on its own rising edges, so
/// patching another lane never changes its choices.
#[derive(Clone)]
struct Lane {
    edge: EdgeDetector,
    rng: Rng,
    route: Route,
}

/// State for `loom.gate.chance`.
#[derive(Clone)]
struct Chance {
    chances: [f32; CHANCE_LANES],
    lanes: [Lane; CHANCE_LANES],
    reset: EdgeDetector,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the streams last started from: the modulated seed while an
    /// assignment is active, otherwise the base.
    active: u32,
    /// The stereo channel the streams last started for.
    channel: usize,
}

/// The number of lanes in Chance.
const CHANCE_LANES: usize = 4;

// The lanes read their parameters and inputs by offset, so a reorder that
// breaks a run must fail the build.
const _: () = {
    assert!(CHANCE.param_index("chance4").unwrap() == Chance::CHANCE1 + 3);
    assert!(CHANCE.input_index("trigger4").unwrap() == Chance::TRIGGER1_IN + 3);
};

impl Chance {
    const CHANCE1: usize = CHANCE.param_index("chance1").unwrap();
    const SEED: usize = CHANCE.param_index("seed").unwrap();
    const TRIGGER1_IN: usize = CHANCE.input_index("trigger1").unwrap();

    /// A module with every parameter at its default, every lane low, and its
    /// streams started from seed 1.
    fn new() -> Self {
        let mut chance = Self {
            chances: [0.5; CHANCE_LANES],
            lanes: std::array::from_fn(|_| Lane {
                edge: EdgeDetector::new(),
                rng: stream(1, 0, 0),
                route: Route::Off,
            }),
            reset: EdgeDetector::new(),
            seed: 1,
            active: 1,
            channel: 0,
        };
        chance.restart(1);
        chance
    }

    /// Starts every lane's stream again from `seed`.
    fn restart(&mut self, seed: u32) {
        for (number, lane) in self.lanes.iter_mut().enumerate() {
            lane.rng = stream(seed, self.channel, number as u32);
        }
    }
}

impl Module for Chance {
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
        let seed = io.param(Self::SEED);
        let chances: [_; CHANCE_LANES] = std::array::from_fn(|n| io.param(Self::CHANCE1 + n));
        let connected: [bool; CHANCE_LANES] = std::array::from_fn(|n| !io.uses_default(Self::TRIGGER1_IN + n));
        let ([trigger1, trigger2, trigger3, trigger4, reset], [a1, a2, a3, a4, b1, b2, b3, b4]) = io.split::<5, 8>();
        // A lane with no cable reads the lane above.
        let mut inputs = [trigger1, trigger2, trigger3, trigger4];
        for n in 1..CHANCE_LANES {
            if !connected[n] {
                inputs[n] = inputs[n - 1];
            }
        }
        let (a, b) = ([a1, a2, a3, a4], [b1, b2, b3, b4]);
        for i in 0..reset.len() {
            let next = seed.map_or(i, self.seed, seed_from);
            let restart = self.reset.rising(reset[i]);
            if next != self.active || restart {
                self.active = next;
                self.restart(next);
            }
            for n in 0..CHANCE_LANES {
                let lane = &mut self.lanes[n];
                let input = inputs[n][i];
                if lane.edge.rising(input) {
                    let chance = chances[n].at_or(i, self.chances[n]);
                    lane.route = if lane.rng.draw() < chance { Route::A } else { Route::B };
                } else if !lane.edge.is_high() {
                    lane.route = Route::Off;
                }
                a[n][i] = if lane.route == Route::A { input } else { 0.0 };
                b[n][i] = if lane.route == Route::B { input } else { 0.0 };
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::SEED {
            self.seed = seed_from(value);
            self.active = self.seed;
            self.restart(self.seed);
        } else if let Some(n) = index.checked_sub(Self::CHANCE1).filter(|&n| n < CHANCE_LANES) {
            self.chances[n] = value;
        }
    }

    fn reset(&mut self) {
        self.reset.reset();
        for lane in &mut self.lanes {
            lane.edge.reset();
            lane.route = Route::Off;
        }
        self.restart(self.active);
    }
}

/// `loom.mod.sample-hold` (MT-RAND-02): takes a value and holds it.
pub static SAMPLE_HOLD: ModuleDescriptor = ModuleDescriptor {
    id: "loom.mod.sample-hold",
    version: 1,
    name: "Sample and Hold",
    category: "Modulation source",
    family: loom_core::Family::Modulation,
    description: "Takes the input's value on a trigger and holds it. With noise on the input, it makes stepped random values.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Modulation,
            description: "The signal to sample.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge takes a new value (Sample), or lets the input through while high (Track).",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The held value. It starts at 0.",
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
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
    panel: Panel::new(6, 2, &[Widget::select(0, 0, "mode")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `loom.mod.sample-hold`: `track` is the mode, `edge` finds the
/// trigger edges, and `held` is the value on the output.
#[derive(Clone)]
struct SampleHold {
    track: bool,
    edge: EdgeDetector,
    held: f32,
}

impl SampleHold {
    const MODE: usize = SAMPLE_HOLD.param_index("mode").unwrap();
}

impl Module for SampleHold {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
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

#[cfg(test)]
mod tests;

#[cfg(test)]
mod chance_tests;

#[cfg(test)]
mod random_tests;
