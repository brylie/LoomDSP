//! The Function generator (MT-ENV-03): a rise to 1 and a fall back to an
//! input, once from a trigger or looped, and a slew of the input between
//! them. Spec: `docs/design/modulation-sources.md`, Function generator.

use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use kudelma_core::signal::GateReader;
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_dsp::envelope::{fall, power};
use kudelma_dsp::slew::Slew;

/// The `time_mode` choices, as `shown_when` lists them.
const SECONDS: u32 = 0;
const NOTES: u32 = 1;

/// The index of 1/16 and 1/4 in [`NOTE_LENGTHS`], the defaults of the note
/// lengths.
const SIXTEENTH: f32 = 18.0;
const QUARTER: f32 = 12.0;

/// A stage time, in seconds.
const fn stage_time(name: &'static str, label: &'static str, description: &'static str, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0005,
        max: 10.0,
        default,
        unit: "s",
        options: ParamOptions::DEFAULT,
    }
    .logarithmic()
    .shown_when("time_mode", &[SECONDS])
}

/// A stage time as a note length at the tempo.
const fn stage_note(name: &'static str, label: &'static str, description: &'static str, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: (NOTE_LENGTHS.len() - 1) as f32,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(NOTE_LENGTHS)
    .shown_when("time_mode", &[NOTES])
}

/// `core.mod.function-generator`: a rise and a fall that a trigger starts,
/// that can loop, and a slew of its input while nothing runs.
pub static FUNCTION_GENERATOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.function-generator",
    version: 1,
    name: "Function Generator",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "A rise to 1 and a fall back to its input, started by a trigger or looped, that smooths its input while nothing runs.",
    inputs: &[
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "Going high starts a rise from the present level; held high, the level stays at the top.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Modulation,
            description: "Where a fall goes, and what the output follows, smoothed, while nothing runs.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "The level.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "rising",
            label: "Rising",
            signal: SignalType::Gate,
            description: "High during a rise and while the level holds the top.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "end",
            label: "End",
            signal: SignalType::Gate,
            description: "One short pulse when a fall reaches its target.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        stage_time("rise", "Rise", "Time to rise to 1 from where the level is.", 0.01),
        stage_time(
            "fall",
            "Fall",
            "Time to fall from 1 to the input; while nothing runs, the time the output takes to fall by 1.",
            0.2,
        ),
        stage_note(
            "rise_note",
            "Rise note",
            "The rise time as a note at the tempo.",
            SIXTEENTH,
        ),
        stage_note(
            "fall_note",
            "Fall note",
            "The fall time as a note at the tempo.",
            QUARTER,
        ),
        ParamSpec {
            name: "time_mode",
            label: "Time mode",
            description: "Whether the rise and fall are set in seconds or as notes at the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes"]),
        ParamSpec {
            name: "curve",
            label: "Curve",
            description: "Bends the rise and the fall. 0 is straight, above 0 starts fast with a slow tail, below 0 starts slow.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
.signed(),
        ParamSpec {
            name: "after",
            label: "After",
            description: "What follows the top: Fall goes back to the input; Hold stays at 1 while Hold is chosen.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Fall", "Hold"]),
        ParamSpec {
            name: "loop",
            label: "Loop",
            description: "Starts a new rise whenever nothing runs, so the level cycles between the input and 1. An assignment on Rise and Fall makes each cycle a different length.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(FunctionGenerator::new(config))),
    panel: Panel::new(17, 12, &[
            Widget::shape(0, 0, 17, "out", "Shape", |params, x, _| preview(params, x)),
            Widget::select(0, 6, "time_mode").wide(7),
            Widget::select(7, 6, "after").wide(7),
            Widget::toggle(14, 6, "loop"),

            // In Notes the two note lists take the place of the two knobs
            // (ADR-0030: a control a mode does not use is hidden).
            Widget::symbol(0, 9, "rise", crate::symbols::SYMBOL_RISE).wide(7),
            Widget::symbol(7, 9, "fall", crate::symbols::SYMBOL_FALL).wide(7),
            Widget::select(0, 9, "rise_note").wide(7),
            Widget::select(7, 9, "fall_note").wide(7),
            Widget::symbol(14, 9, "curve", crate::symbols::SYMBOL_CURVE),
        ])
    .spoken(spoken_line),
    displays: &[DisplaySpec {
        name: "stage",
        label: "Stage",
        description: "What the level is doing: at rest, rising or at the top, or falling.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: 2.0,
            unit: "",
            format: kudelma_core::DisplayFormat::Choices(&STAGES),
        },
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// The `stage` display's names, by value.
const STAGES: [&str; 3] = ["At rest", "Rising", "Falling"];

/// "Function generator. Rise 10.0 ms, fall 200 ms, falls after the rise.
/// Rising." In Notes the times are note names; Hold says it holds at the
/// top, and Loop adds "loops".
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let name = |index: usize| {
        FUNCTION_GENERATOR.params[index]
            .choice_name(params[index])
            .unwrap_or("")
    };
    let (rise, fall) = if params[FunctionGenerator::TIME_MODE] >= 0.5 {
        (
            name(FunctionGenerator::RISE_NOTE).to_string(),
            name(FunctionGenerator::FALL_NOTE).to_string(),
        )
    } else {
        let time = |index: usize| kudelma_core::seconds_text(f64::from(params[index]), None);
        (time(FunctionGenerator::RISE), time(FunctionGenerator::FALL))
    };
    let after = if params[FunctionGenerator::AFTER] >= 0.5 {
        "holds at the top"
    } else {
        "falls after the rise"
    };
    let looping = if params[FunctionGenerator::LOOP] >= 0.5 {
        ", loops"
    } else {
        ""
    };
    let stage = read.displays[0];
    let stage = STAGES[if stage.is_finite() {
        stage.round().clamp(0.0, 2.0) as usize
    } else {
        0
    }];
    format!("Function generator. Rise {rise}, fall {fall}, {after}{looping}. {stage}.")
}

/// The shape for the panel's preview: the rise, a short top, and the fall,
/// or the rise and a flat top in Hold. Each stage takes at least a fifth of
/// the width, so a short rise stays visible.
fn preview(params: &[f32], x: f32) -> f32 {
    if params.len() != FUNCTION_GENERATOR.params.len() || !(0.0..=1.0).contains(&x) {
        return 0.0;
    }
    let k = power(params[FunctionGenerator::CURVE]);
    let notes = params[FunctionGenerator::TIME_MODE] >= 0.5;
    let (rise, fall_time) = if notes {
        let at = |index: usize| rate_seconds(rate_index(params[index]), 120.0, 4.0) as f32;
        (at(FunctionGenerator::RISE_NOTE), at(FunctionGenerator::FALL_NOTE))
    } else {
        (params[FunctionGenerator::RISE], params[FunctionGenerator::FALL])
    };
    let rises = |x: f32| 1.0 - fall(x, k);
    if params[FunctionGenerator::AFTER] >= 0.5 {
        let rise_width = (rise / (rise + fall_time)).clamp(0.2, 0.8);
        return if x < rise_width { rises(x / rise_width) } else { 1.0 };
    }
    let top = 0.1;
    let rise_width = ((1.0 - top) * rise / (rise + fall_time)).clamp(0.2, 0.7);
    if x < rise_width {
        rises(x / rise_width)
    } else if x < rise_width + top {
        1.0
    } else {
        fall((x - rise_width - top) / (1.0 - rise_width - top), k)
    }
}

/// What the generator is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Nothing runs: the output slews to the input.
    Idle,
    Rise,
    /// At 1, held by the trigger or by Hold.
    Top,
    Fall,
}

/// State for `core.mod.function-generator`.
#[derive(Clone)]
struct FunctionGenerator {
    sample_rate: f64,
    gate: GateReader,
    /// Whether the trigger read high on the last frame, for its rising edge.
    was_high: bool,
    stage: Stage,
    level: f32,
    /// Where the running stage started.
    start: f32,
    /// How far the running stage has gone, 0 to 1.
    progress: f64,
    slew: Slew,
    rise: f32,
    fall: f32,
    rise_note: f32,
    fall_note: f32,
    notes: bool,
    curve: f32,
    hold: bool,
    looping: bool,
}

impl FunctionGenerator {
    const RISE: usize = param_index!(FUNCTION_GENERATOR, "rise");
    const FALL: usize = param_index!(FUNCTION_GENERATOR, "fall");
    const RISE_NOTE: usize = param_index!(FUNCTION_GENERATOR, "rise_note");
    const FALL_NOTE: usize = param_index!(FUNCTION_GENERATOR, "fall_note");
    const TIME_MODE: usize = param_index!(FUNCTION_GENERATOR, "time_mode");
    const CURVE: usize = param_index!(FUNCTION_GENERATOR, "curve");
    const AFTER: usize = param_index!(FUNCTION_GENERATOR, "after");
    const LOOP: usize = param_index!(FUNCTION_GENERATOR, "loop");

    /// An idle generator at 0 with the default parameters.
    fn new(config: &ModuleConfig) -> Self {
        let params = FUNCTION_GENERATOR.params;
        Self {
            sample_rate: f64::from(config.sample_rate),
            gate: GateReader::new(),
            was_high: false,
            stage: Stage::Idle,
            level: 0.0,
            start: 0.0,
            progress: 0.0,
            slew: Self::slew_at_zero(config.sample_rate),
            rise: params[Self::RISE].default,
            fall: params[Self::FALL].default,
            rise_note: params[Self::RISE_NOTE].default,
            fall_note: params[Self::FALL_NOTE].default,
            notes: false,
            curve: 0.0,
            hold: false,
            looping: false,
        }
    }

    /// A slew that starts at 0, as the level does, with no jump on the
    /// first frame.
    fn slew_at_zero(sample_rate: f32) -> Slew {
        let mut slew = Slew::new(sample_rate);
        slew.set(0.0);
        slew
    }

    /// Starts `stage` from the present level.
    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.start = self.level;
        self.progress = 0.0;
    }

    /// Moves the progress on by one frame of a stage that lasts `seconds`,
    /// and returns it, at most 1. A stage takes at least one frame.
    fn advance(&mut self, seconds: f32) -> f32 {
        let frames = (f64::from(seconds) * self.sample_rate).max(1.0);
        self.progress = (self.progress + 1.0 / frames).min(1.0);
        self.progress as f32
    }

    /// Nothing runs: the slew takes over from the present level (rule 7).
    fn idle(&mut self) {
        self.stage = Stage::Idle;
        self.slew.set(self.level);
    }
}

/// The settings one frame runs with.
#[derive(Clone, Copy)]
struct Frame {
    rise: f32,
    fall: f32,
    k: f32,
    hold: bool,
    looping: bool,
}

impl FunctionGenerator {
    /// One frame: returns the level, whether `rising` is high, and whether
    /// `end` fires.
    fn tick(&mut self, high: bool, target: f32, frame: Frame) -> (f32, bool, bool) {
        let rose = high && !self.was_high;
        self.was_high = high;
        if rose {
            // Rule 4: a retrigger rises from the present level.
            self.enter(Stage::Rise);
        }
        if self.stage == Stage::Idle && frame.looping {
            self.enter(Stage::Rise);
        }
        let mut ended = false;
        // A stage that ends passes to the next in the same frame, at most
        // once round, as Envelope's do.
        for _ in 0..4 {
            match self.stage {
                Stage::Rise => {
                    if self.start == 1.0 {
                        // Rule 1: a rise that starts at 1 ends at once. One
                        // that starts above 1 moves down to 1 over the rise
                        // time, as a jump would click.
                        self.level = 1.0;
                        self.stage = Stage::Top;
                        continue;
                    }
                    let x = self.advance(frame.rise);
                    self.level = self.start + (1.0 - self.start) * (1.0 - fall(x, frame.k));
                    if x >= 1.0 {
                        self.level = 1.0;
                        self.stage = Stage::Top;
                    }
                }
                Stage::Top => {
                    self.level = 1.0;
                    if !high && !frame.hold {
                        self.enter(Stage::Fall);
                        continue;
                    }
                }
                Stage::Fall => {
                    let x = self.advance(frame.fall);
                    self.level = target + (self.start - target) * fall(x, frame.k);
                    if x >= 1.0 {
                        self.level = target;
                        ended = true;
                        if frame.looping {
                            self.enter(Stage::Rise);
                        } else {
                            self.idle();
                        }
                    }
                }
                Stage::Idle => {
                    let rise = frame.rise.max(f32::MIN_POSITIVE);
                    let fall_time = frame.fall.max(f32::MIN_POSITIVE);
                    self.level = self.slew.tick(target, rise, fall_time);
                }
            }
            break;
        }
        let rising = matches!(self.stage, Stage::Rise | Stage::Top);
        (self.level, rising, ended)
    }
}

impl Module for FunctionGenerator {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (rise, fall_p, rise_note, fall_note) = (
            io.param(Self::RISE),
            io.param(Self::FALL),
            io.param(Self::RISE_NOTE),
            io.param(Self::FALL_NOTE),
        );
        let (time_mode, curve, after, looping) = (
            io.param(Self::TIME_MODE),
            io.param(Self::CURVE),
            io.param(Self::AFTER),
            io.param(Self::LOOP),
        );
        let transport = ctx.transport();
        let (tempo, quarters) = (transport.tempo(), transport.quarters_per_bar());
        let note_seconds = |value: f32| rate_seconds(rate_index(value), tempo, quarters) as f32;
        // In descriptor order: the names match the ports (CONTRIBUTING.md,
        // Adding a module, step 6).
        let ([trigger, input], [out, rising_out, end_out]) = io.split::<2, 3>();
        for i in 0..out.len() {
            let notes = time_mode.map_or(i, self.notes, |v| v >= 0.5);
            let (rise, fall_time) = if notes {
                (
                    note_seconds(rise_note.at_or(i, self.rise_note)),
                    note_seconds(fall_note.at_or(i, self.fall_note)),
                )
            } else {
                (rise.at_or(i, self.rise), fall_p.at_or(i, self.fall))
            };
            let frame = Frame {
                rise,
                fall: fall_time,
                k: power(curve.at_or(i, self.curve)),
                hold: after.map_or(i, self.hold, |v| v >= 0.5),
                looping: looping.map_or(i, self.looping, |v| v >= 0.5),
            };
            let high = self.gate.read(trigger[i]);
            // Rule 11: a bad input reads as 0.
            let target = kudelma_dsp::guard(input[i]);
            let (level, rising, ended) = self.tick(high, target, frame);
            out[i] = level;
            rising_out[i] = f32::from(u8::from(rising));
            end_out[i] = f32::from(u8::from(ended));
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::RISE => self.rise = value,
            Self::FALL => self.fall = value,
            Self::RISE_NOTE => self.rise_note = value,
            Self::FALL_NOTE => self.fall_note = value,
            Self::TIME_MODE => self.notes = value >= 0.5,
            Self::CURVE => self.curve = value,
            Self::AFTER => self.hold = value >= 0.5,
            Self::LOOP => self.looping = value >= 0.5,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.gate.reset();
        self.was_high = false;
        self.stage = Stage::Idle;
        self.level = 0.0;
        self.start = 0.0;
        self.progress = 0.0;
        self.slew.set(0.0);
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = match self.stage {
            Stage::Idle => 0.0,
            Stage::Rise | Stage::Top => 1.0,
            Stage::Fall => 2.0,
        };
    }
}

#[cfg(test)]
mod tests;
