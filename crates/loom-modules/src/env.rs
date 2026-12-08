//! Envelopes (FR-LIB-04, MT-ENV-01).
//!
//! Spec: `docs/design/envelope.md`.

use loom_core::signal::GateReader;
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamRange, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_core::{FillsRole, roles};
use loom_dsp::envelope::{self, Mode, Settings, fall, power};

mod follower;
mod function;
pub use follower::ENVELOPE_FOLLOWER;
pub use function::FUNCTION_GENERATOR;

/// `loom.mod.envelope`: an envelope with an ADSR mode that follows a gate,
/// an AD mode that runs once from a gate or a trigger, and an AR mode that
/// holds 1 while the gate is high, with a delay, a hold, and a loop.
pub static ENVELOPE: ModuleDescriptor = ModuleDescriptor {
    id: "loom.mod.envelope",
    version: 1,
    name: "Envelope",
    category: "Modulation source",
    family: loom_core::Family::Modulation,
    description: "A level from 0 to 1 that a gate starts: ADSR and AR follow the gate and AD runs once, so a trigger also starts it, with an optional delay, hold, and loop.",
    inputs: &[PortSpec {
        name: "gate",
        label: "Gate",
        signal: SignalType::Gate,
        description: "Going high starts the envelope; in ADSR and AR, going low releases it.",
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The envelope level, from 0 to 1.",
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "attack",
            label: "Attack",
            description: "Time to rise to 1 after the gate goes high.",
            min: 0.0005,
            max: 10.0,
            default: 0.01,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "decay",
            label: "Decay",
            description: "Time to fall from 1 to the sustain level, or to 0 in AD mode.",
            min: 0.0005,
            max: 10.0,
            default: 0.2,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("mode", &[ADSR, AD]),
        ParamSpec {
            name: "sustain",
            label: "Sustain",
            description: "The level the decay falls to and holds while the gate stays high, in ADSR.",
            min: 0.0,
            max: 1.0,
            default: 0.7,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .shown_when("mode", &[ADSR]),
        ParamSpec {
            name: "release",
            label: "Release",
            description: "Time to fall to 0 after the gate goes low, in ADSR and AR.",
            min: 0.0005,
            max: 10.0,
            default: 0.3,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("mode", &[ADSR, AR]),
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "ADSR follows the gate; AD rises and falls once; AR rises while the gate is held and falls when it is released.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["ADSR", "AD", "AR"]),
        ParamSpec {
            name: "curve",
            label: "Curve",
            description: "Bends every stage. 0 is straight, above 0 starts fast with a slow tail, below 0 starts slow.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        },
        // Linear, so 0 is on the knob, with a range switch, so short times
        // get the knob's travel (envelope.md, Parameters).
        ParamSpec {
            name: "delay",
            label: "Delay",
            description: "Time to wait after the gate goes high before the attack starts.",
            min: 0.0,
            max: 5.0,
            default: 0.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .ranges(TIME_RANGES, ParamRange::new(0.0, 1.0)),
        ParamSpec {
            name: "hold",
            label: "Hold",
            description: "Time to stay at the top after the attack, before the decay.",
            min: 0.0,
            max: 5.0,
            default: 0.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .ranges(TIME_RANGES, ParamRange::new(0.0, 1.0))
        .shown_when("mode", &[ADSR, AD]),
        ParamSpec {
            name: "loop",
            label: "Loop",
            description: "In ADSR and AD, while the gate is held, the envelope repeats its attack, hold, and decay; turned on during the sustain, it starts with the next note.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"])
        .shown_when("mode", &[ADSR, AD]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Envelope::new(config))),
    panel: Panel::new(
        21,
        12,
        &[
            // The Level light sits beside the contour whose level it shows,
            // at the end of the shape's row, and the shape leaves it room;
            // above the Curve knob it read as one control with it
            // (panel-widgets.md, Read-only shape preview; panels.md, Panel
            // layout, rule 4).
            Widget::shape(0, 0, 18, "out", "Shape", |params, x, _| envelope_preview(params, x)),
            Widget::light(18, 0, "level"),
            Widget::select(0, 6, "mode"),
            // Loop at the right end of the Mode row, under the Level light,
            // clear of the Shape caption (D3b look review). The row starts a
            // grid row below the shape, so Mode's caption stays clear of the
            // Shape caption also in AR, where Loop hides and Mode is centred
            // alone. The knobs start a row lower than the select needs, so
            // the Loop caption under its switch keeps clear of the Curve
            // knob's focus ring.
            Widget::toggle(18, 6, "loop"),
            // The times in the order the stages run (envelope.md, Panel).
            Widget::knob(0, 9, "delay"),
            Widget::knob(3, 9, "attack"),
            Widget::knob(6, 9, "hold"),
            Widget::knob(9, 9, "decay"),
            Widget::knob(12, 9, "sustain"),
            Widget::knob(15, 9, "release"),
            Widget::knob(18, 9, "curve"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "level",
        label: "Level",
        description: "The envelope's level, from dark at 0 to full at 1.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[FillsRole::of(&roles::ENVELOPE)],
};

/// The mode choices, as `shown_when` lists them.
const ADSR: u32 = 0;
const AD: u32 = 1;
const AR: u32 = 2;

/// The ranges of Delay and Hold: 0 to 0.1 s for the short holds a drum
/// wants, 0 to 1 s, the default, and 0 to 5 s. 0 is on every one
/// (envelope.md, Parameters).
const TIME_RANGES: &[ParamRange] = &[
    ParamRange::new(0.0, 0.1),
    ParamRange::new(0.0, 1.0),
    ParamRange::new(0.0, 5.0),
];

/// The envelope's schematic result for the tile preview, in the order the
/// stages run: delay, attack, hold, decay, the sustain's plateau, and
/// release, each drawn only where the mode has it. Each timed stage has a
/// minimum schematic width so a short attack remains visible at tile size.
/// A loop is drawn as one cycle; in ADSR the plateau's place shows the
/// cycle the loop repeats instead, a rise from the sustain level to 1, the
/// hold, and a fall back.
fn envelope_preview(params: &[f32], x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return 0.0;
    }
    if params.len() != ENVELOPE.params.len() {
        return 0.0;
    }
    let value = |index: usize| params[index];
    let mode = Mode::from_index(value(Envelope::MODE));
    let (ad, ar) = (mode == Mode::Ad, mode == Mode::Ar);
    let (delay, attack) = (value(Envelope::DELAY), value(Envelope::ATTACK));
    // AR has no hold or decay, and AD never releases, so a hidden knob's
    // stored value does not change the view.
    let hold = if ar { 0.0 } else { value(Envelope::HOLD) };
    let decay = if ar { 0.0 } else { value(Envelope::DECAY) };
    let release = if ad { 0.0 } else { value(Envelope::RELEASE) };
    let top = if ar { 1.0 } else { value(Envelope::SUSTAIN) };
    let timed_total = delay + attack + hold + decay + release;
    // An ADSR loop never sits at the sustain level while the gate is held.
    let looped = mode == Mode::Adsr && value(Envelope::LOOP) >= 0.5;
    let plateau = if ad || looped { 0.0 } else { timed_total * 0.2 };
    let again = |time: f32| if looped { time } else { 0.0 };
    let end = if ad { 0.0 } else { top };
    // Each stage: its time, the level it starts and ends at, and whether
    // it is a timed stage that the curve bends.
    let stages = [
        (delay, 0.0, 0.0, false),
        (attack, 0.0, 1.0, true),
        (hold, 1.0, 1.0, false),
        (decay, 1.0, end, true),
        (plateau, end, end, false),
        (again(attack), end, 1.0, true),
        (again(hold), 1.0, 1.0, false),
        (again(decay), 1.0, end, true),
        (release, end, 0.0, true),
    ];
    let minimum = (timed_total * 0.12).max(0.03);
    let weights = stages.map(|(time, ..)| if time > 0.0 { time.max(minimum) } else { 0.0 });
    let total: f32 = weights.iter().sum();
    let mut at = x.clamp(0.0, 1.0) * total;
    let bend = power(value(Envelope::CURVE));
    for ((_, from, to, timed), weight) in stages.into_iter().zip(weights) {
        if weight > 0.0 && at <= weight {
            let progress = if timed { fall(at / weight, bend) } else { 1.0 };
            return to + (from - to) * progress;
        }
        at -= weight;
    }
    0.0
}

#[cfg(test)]
mod preview_tests;

/// State for `loom.mod.envelope`.
#[derive(Clone)]
struct Envelope {
    envelope: envelope::Envelope,
    /// Reads the gate input with the gate thresholds (ADR-0068).
    gate: GateReader,
    /// The knob values. Modulated values live only for one frame, so these
    /// keep the base and removing an assignment returns to it.
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    mode: Mode,
    curve: f32,
    delay: f32,
    hold: f32,
    looping: bool,
}

impl Envelope {
    const ATTACK: usize = ENVELOPE.param_index("attack").unwrap();
    const DECAY: usize = ENVELOPE.param_index("decay").unwrap();
    const SUSTAIN: usize = ENVELOPE.param_index("sustain").unwrap();
    const RELEASE: usize = ENVELOPE.param_index("release").unwrap();
    const MODE: usize = ENVELOPE.param_index("mode").unwrap();
    const CURVE: usize = ENVELOPE.param_index("curve").unwrap();
    const DELAY: usize = ENVELOPE.param_index("delay").unwrap();
    const HOLD: usize = ENVELOPE.param_index("hold").unwrap();
    const LOOP: usize = ENVELOPE.param_index("loop").unwrap();

    /// An idle envelope with the default parameters.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            envelope: envelope::Envelope::new(config.sample_rate),
            gate: GateReader::new(),
            attack: 0.01,
            decay: 0.2,
            sustain: 0.7,
            release: 0.3,
            mode: Mode::Adsr,
            curve: 0.0,
            delay: 0.0,
            hold: 0.0,
            looping: false,
        }
    }
}

impl Module for Envelope {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let attack = io.param(Self::ATTACK);
        let decay = io.param(Self::DECAY);
        let sustain = io.param(Self::SUSTAIN);
        let release = io.param(Self::RELEASE);
        let mode = io.param(Self::MODE);
        let curve = io.param(Self::CURVE);
        let delay = io.param(Self::DELAY);
        let hold = io.param(Self::HOLD);
        let looping = io.param(Self::LOOP);
        let ([gate], [out]) = io.split::<1, 1>();
        for (i, (out, &g)) in out.iter_mut().zip(gate).enumerate() {
            let attack = attack.at_or(i, self.attack);
            let decay = decay.at_or(i, self.decay);
            let sustain = sustain.at_or(i, self.sustain).clamp(0.0, 1.0);
            let release = release.at_or(i, self.release);
            // A modulated mode rounds to the nearest choice.
            let mode = mode.map_or(i, self.mode, Mode::from_index);
            let k = power(curve.at_or(i, self.curve));
            // A modulated time below 0 counts as 0.
            let delay = delay.at_or(i, self.delay).max(0.0);
            let hold = hold.at_or(i, self.hold).max(0.0);
            let looping = looping.map_or(i, self.looping, |v| v >= 0.5);

            *out = self.envelope.tick(
                self.gate.read(g),
                Settings {
                    delay,
                    attack,
                    hold,
                    decay,
                    sustain,
                    release,
                    mode,
                    looping,
                    power: k,
                },
            );
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::ATTACK => self.attack = value,
            Self::DECAY => self.decay = value,
            Self::SUSTAIN => self.sustain = value,
            Self::RELEASE => self.release = value,
            Self::MODE => self.mode = Mode::from_index(value),
            Self::CURVE => self.curve = value,
            Self::DELAY => self.delay = value,
            Self::HOLD => self.hold = value,
            Self::LOOP => self.looping = value >= 0.5,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.envelope.reset();
        self.gate.reset();
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.envelope.level();
    }
}

#[cfg(test)]
mod tests;
