//! Envelopes (FR-LIB-04, MT-ENV-01).
//!
//! Spec: `docs/design/envelope.md`.

use kudelma_core::signal::GateReader;
use kudelma_core::{
    Channels, Contour, ContourDraw, ContourPart, ContourStage, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec,
    FaceDraw, FaceKind, FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamRange, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::envelope::{self, Mode, Settings, power};

mod curve;
mod follower;
mod function;
mod segment;
mod slope;
pub use curve::CURVE;
pub use follower::ENVELOPE_FOLLOWER;
pub use function::FUNCTION_GENERATOR;
pub use segment::SEGMENT_ENVELOPE;
pub use slope::SLOPE;

/// `core.mod.envelope`: an envelope with an ADSR mode that follows a gate,
/// an AD mode that runs once from a gate or a trigger, and an AR mode that
/// holds 1 while the gate is high, with a delay, a hold, and a loop.
pub static ENVELOPE: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.envelope",
    version: 1,
    name: "Envelope",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "A level from 0 to 1 that a gate starts: ADSR and AR follow the gate and AD runs once, so a trigger also starts it, with an optional delay, hold, and loop.",
    inputs: &[PortSpec {
        name: "gate",
        label: "Gate",
        signal: SignalType::Gate,
        description: "Going high starts the envelope; in ADSR and AR, going low releases it.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "The envelope level, from 0 to 1.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "end",
            label: "End",
            signal: SignalType::Gate,
            description: "One short pulse when the envelope reaches 0 at the end of its release, or its decay in AD.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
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
            // A fast start with a slow tail, as a struck or plucked sound
            // fades, so a new envelope sounds natural at once.
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed(),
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
    panel: Panel::new(21, 12, &[
            // The face is the tile's one strong thing. The mode is its
            // title and Loop stands at its top right, in its title band;
            // the Tab order is the mode, the face, then Loop
            // (module-faces.md, The contour form).
            Widget::select(0, 0, "mode").wide(6).high(2),
            Widget::face(0, 0, 21, 9, &ENVELOPE_FACE),
            Widget::toggle(15, 0, "loop").wide(6).high(2),

            // The times in the order the stages run (envelope.md, Panel).
            Widget::symbol(0, 9, "delay", crate::symbols::SYMBOL_DELAY),
            Widget::symbol(3, 9, "attack", crate::symbols::SYMBOL_ATTACK),
            Widget::symbol(6, 9, "hold", crate::symbols::SYMBOL_HOLD),
            Widget::symbol(9, 9, "decay", crate::symbols::SYMBOL_DECAY),
            Widget::symbol(12, 9, "sustain", crate::symbols::SYMBOL_SUSTAIN),
            Widget::symbol(15, 9, "release", crate::symbols::SYMBOL_RELEASE),
            Widget::symbol(18, 9, "curve", crate::symbols::SYMBOL_CURVE),
        ]),
    displays: &[
        DisplaySpec {
            name: "level",
            label: "Level",
            description: "The envelope's level, from dark at 0 to full at 1.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "place",
            label: "Place",
            description: "Where the envelope is: 0 at idle, else its stage's number plus how far through it. Delay is 1, attack 2, hold 3, decay 4, sustain 5, and release 6.",
            // Each voice publishes its place, for one dot a voice
            // (telemetry.md, Voice values).
            kind: DisplayKind::Voices,
            range: PLACE_RANGE,
            text: None,
        },
    ],
    data: &[],
    roles: &[FillsRole::of(&roles::ENVELOPE)],
};

/// The range of the `place` display value: idle at 0 to the end of the
/// release just under 7.
const PLACE_RANGE: DisplayRange = DisplayRange {
    min: 0.0,
    max: 7.0,
    unit: "",
    format: DisplayFormat::Number { decimals: 2 },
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

/// The envelope's contour for its face, in the order the stages run:
/// delay, attack, hold, decay, the sustain's plateau, and release, each
/// only where the mode has it, at its true time (module-faces.md, The
/// contour form). A loop in ADSR draws one cycle of the repeat, a rise from
/// the sustain level to 1, the hold, and a fall back, in place of the
/// plateau; a loop in AD draws its one cycle.
fn envelope_contour(params: &[f32]) -> Contour {
    let value = |index: usize| params.get(index).copied().unwrap_or(0.0);
    let mode = Mode::from_index(value(Envelope::MODE));
    let mut contour = Contour::new(power(value(Envelope::CURVE)));
    let (ad, ar) = (mode == Mode::Ad, mode == Mode::Ar);
    let looped = !ar && value(Envelope::LOOP) >= 0.5;
    let top = if ar {
        1.0
    } else {
        value(Envelope::SUSTAIN).clamp(0.0, 1.0)
    };
    let end = if ad { 0.0 } else { top };
    let stage = ContourStage::new;
    contour.push(stage(ContourPart::Delay, value(Envelope::DELAY), 0.0, 0.0, false));
    contour.push(stage(ContourPart::Attack, value(Envelope::ATTACK), 0.0, 1.0, true));
    if !ar {
        // AR has no hold or decay, so their hidden boxes do not move it.
        contour.push(stage(ContourPart::Hold, value(Envelope::HOLD), 1.0, 1.0, false));
        contour.push(stage(ContourPart::Decay, value(Envelope::DECAY), 1.0, end, true));
    }
    if looped && !ad {
        // An ADSR loop never sits at the sustain level while the gate is
        // held: one cycle of the repeat stands in the plateau's place.
        let again = |mut s: ContourStage| {
            s.again = true;
            s
        };
        contour.push(again(stage(
            ContourPart::Attack,
            value(Envelope::ATTACK),
            end,
            1.0,
            true,
        )));
        contour.push(again(stage(ContourPart::Hold, value(Envelope::HOLD), 1.0, 1.0, false)));
        contour.push(again(stage(ContourPart::Decay, value(Envelope::DECAY), 1.0, end, true)));
    } else if !ad {
        contour.push(stage(ContourPart::Sustain, 0.0, top, top, false));
    }
    if !ad {
        // AD never releases, so its hidden Release box does not move it.
        contour.push(stage(ContourPart::Release, value(Envelope::RELEASE), top, 0.0, true));
    }
    contour
}

/// The Envelope's face: the contour, a handle on each corner, and a dot
/// where voice 1 is (module-faces.md, The contour form).
static ENVELOPE_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Contour,
    handles: &[
        Handle::along("delay"),
        Handle::along("attack"),
        Handle::along("hold"),
        Handle::along("decay"),
        Handle::level("sustain"),
        Handle::along("release"),
    ],
    reads: &["place"],
    mode: Some("mode"),
    draws: FaceDraw::Contour(ContourDraw {
        contour: envelope_contour,
        parts: &[
            ContourPart::Delay,
            ContourPart::Attack,
            ContourPart::Hold,
            ContourPart::Decay,
            ContourPart::Sustain,
            ContourPart::Release,
        ],
        place: "place",
        band: 2,
        level: Some("level"),
    }),
};

#[cfg(test)]
mod contour_tests;

/// State for `core.mod.envelope`.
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
    const ATTACK: usize = param_index!(ENVELOPE, "attack");
    const DECAY: usize = param_index!(ENVELOPE, "decay");
    const SUSTAIN: usize = param_index!(ENVELOPE, "sustain");
    const RELEASE: usize = param_index!(ENVELOPE, "release");
    const MODE: usize = param_index!(ENVELOPE, "mode");
    const CURVE: usize = param_index!(ENVELOPE, "curve");
    const DELAY: usize = param_index!(ENVELOPE, "delay");
    const HOLD: usize = param_index!(ENVELOPE, "hold");
    const LOOP: usize = param_index!(ENVELOPE, "loop");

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
        kudelma_core::copy_state(self, other)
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
        let ([gate], [out, end]) = io.split::<1, 2>();
        for (i, ((out, end), &g)) in out.iter_mut().zip(end).zip(gate).enumerate() {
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
            *end = f32::from(u8::from(self.envelope.ended()));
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
        // The set times count the delay and the hold, as the face draws
        // them: a modulated time moves the dot by the set one.
        values[1] = self.envelope.place(self.delay, self.hold);
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &ENVELOPE,
    &ENVELOPE_FOLLOWER,
    &FUNCTION_GENERATOR,
    &SEGMENT_ENVELOPE,
    &SLOPE,
    &CURVE,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod slope_tests;
