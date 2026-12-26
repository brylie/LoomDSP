//! The Segment envelope (MT-ENV-02): a drawn curve that a gate reads over a
//! length of time, with a hold point or a loop. Spec:
//! `docs/design/modulation-sources.md`, Segment envelope.

use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use kudelma_core::signal::GateReader;
use kudelma_core::{
    Channels, Curve, CurveMarker, CurvePoint, CurveSpec, CurveWidget, DataDefault, DataKind, DataSlotSpec, DisplayKind,
    DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, data_index, param_index,
};

/// The `time_mode` choices, as `shown_when` lists them.
const SECONDS: u32 = 0;
const NOTES: u32 = 1;

/// The index of "1 bar" in [`NOTE_LENGTHS`], the default of `length_note`.
const ONE_BAR: f32 = 6.0;

/// The curve a new module holds: a rise, a fall to a level it holds while
/// the gate is high, and a fall to 0, so it plays a familiar attack, decay,
/// sustain, and release with nothing drawn (rule "Data slot").
static DEFAULT_SHAPE: [CurvePoint; 4] = [
    CurvePoint::new(0.0, 0.0),
    CurvePoint::new(0.1, 1.0),
    CurvePoint::new(0.3, 0.6),
    CurvePoint::new(1.0, 0.0),
];

/// `hold` on the third point of [`DEFAULT_SHAPE`], counted from 0.
static DEFAULT_MARKERS: [(&str, usize); 1] = [(HOLD, 2)];

/// The markers the module reads.
const HOLD: &str = "hold";
const LOOP_START: &str = "loop_start";
const LOOP_END: &str = "loop_end";

/// The curve on the panel, read over time, with the reading's place on it.
static SHAPE_CURVE: CurveWidget = CurveWidget::new(15, 7, "time", "level")
    .position("position")
    .signal_of("out");

/// `core.mod.drawn-envelope`: a drawn curve that a gate plays over a
/// length of time, holding at a point or looping between two while the gate
/// is high.
pub static SEGMENT_ENVELOPE: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.drawn-envelope",
    version: 1,
    name: "Drawn Envelope",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "An envelope you draw, segment by segment, that a gate plays over a set length, holding at a point or looping between two while the gate is high.",
    inputs: &[PortSpec {
        name: "gate",
        label: "Gate",
        signal: SignalType::Gate,
        description: "Going high starts the curve from the present level; going low moves on past the hold point or the loop.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Modulation,
            description: "The curve's level, from 0 to 1 as drawn.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "end",
            label: "End",
            signal: SignalType::Gate,
            description: "One short pulse when the reading reaches the end of the curve.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "length",
            label: "Length",
            description: "The time the whole curve takes, from its first point to its last.",
            min: 0.001,
            max: 60.0,
            default: 1.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .shown_when("time_mode", &[SECONDS]),
        ParamSpec {
            name: "length_note",
            label: "Length note",
            description: "The time the whole curve takes, as a note at the tempo.",
            min: 0.0,
            max: (NOTE_LENGTHS.len() - 1) as f32,
            default: ONE_BAR,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(NOTE_LENGTHS)
        .shown_when("time_mode", &[NOTES]),
        ParamSpec {
            name: "time_mode",
            label: "Time mode",
            description: "Whether the length is set in seconds or as a note at the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes"]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(SegmentEnvelope::new(config))),
    panel: Panel::new(
        15,
        10,
        &[
            Widget::curve(0, 0, "shape", &SHAPE_CURVE),
            Widget::two_way(0, 7, "time_mode").wide(7),
            // In Notes the note list takes the knob's place (ADR-0030).
            Widget::number(8, 7, "length").wide(7),
            Widget::select(8, 7, "length_note").wide(7),
        ],
    )
    .spoken(spoken_line),
    displays: &[
        DisplaySpec {
            name: "position",
            label: "Position",
            description: "Where on the curve the envelope reads now, from 0 at the first point to 1 at the last.",
            kind: DisplayKind::Level,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "stage",
            label: "Stage",
            description: "What the envelope is doing: at rest, running, holding, looping, or releasing.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 4.0,
                unit: "",
                format: kudelma_core::DisplayFormat::Choices(&STAGES),
            },
            text: None,
        },
    ],
    data: &[DataSlotSpec {
        name: "shape",
        label: "Shape",
        description: "The curve the envelope plays. A hold marker holds it there while the gate is high; loop start and loop end loop between them.",
        kind: DataKind::Curve(CurveSpec {
            wrap: false,
            odd: false,
            pins: Some([0.0, 0.0]),
            markers: &[
                CurveMarker::new(HOLD, "Hold"),
                CurveMarker::new(LOOP_START, "Loop start").starts(),
                CurveMarker::new(LOOP_END, "Loop end").ends(),
            ],
        }),
        saved: true,
        default: DataDefault::MarkedCurve(&DEFAULT_SHAPE, &DEFAULT_MARKERS),
        shown_when: None,
    }],
    roles: &[],
};

/// The `stage` display's names, by value.
const STAGES: [&str; 5] = ["At rest", "Running", "Holding", "Looping", "Releasing"];

/// "Segment envelope. Length 1.0 s. Running." In Notes the length is a
/// note name. The curve's own text names its points and markers.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let length = if params[SegmentEnvelope::TIME_MODE] >= 0.5 {
        SEGMENT_ENVELOPE.params[SegmentEnvelope::LENGTH_NOTE]
            .choice_name(params[SegmentEnvelope::LENGTH_NOTE])
            .unwrap_or("")
            .to_string()
    } else {
        kudelma_core::seconds_text(f64::from(params[SegmentEnvelope::LENGTH]), None)
    };
    let stage = read.displays[SegmentEnvelope::STAGE_DISPLAY];
    let stage = STAGES[if stage.is_finite() {
        stage.round().clamp(0.0, 4.0) as usize
    } else {
        0
    }];
    format!("Segment envelope. Length {length}. {stage}.")
}

/// What the envelope is doing, as the `stage` display gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// At the end of the curve, or before the first gate.
    Rest = 0,
    Running = 1,
    /// Stopped at the hold point while the gate is high.
    Holding = 2,
    /// Gone back to the loop start at least once while the gate is high.
    Looping = 3,
    /// The gate fell and the reading moved on past the hold point or loop.
    Releasing = 4,
}

/// The places on a curve the envelope stops or turns at, from its markers
/// (rules 4 and 5).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turns {
    /// Where a held gate stops the reading, when there is a hold and no loop.
    hold: Option<f64>,
    /// Where a held gate goes back to and from, when both markers are set
    /// and in order.
    looped: Option<(f64, f64)>,
}

impl Turns {
    /// The turns of `curve`. It takes no memory, so the audio thread may
    /// call it.
    fn of(curve: &Curve) -> Self {
        let points = curve.points();
        let at = |name: &str| curve.marker(name).and_then(|i| points.get(i)).map(|p| f64::from(p.x));
        let looped = match (at(LOOP_START), at(LOOP_END)) {
            (Some(start), Some(end)) if start < end => Some((start, end)),
            _ => None,
        };
        let hold = if looped.is_some() { None } else { at(HOLD) };
        Self { hold, looped }
    }

    /// Where the release starts when the gate falls: the hold point, or the
    /// loop's end.
    fn release(self) -> Option<f64> {
        self.looped.map(|(_, end)| end).or(self.hold)
    }
}

/// The running state of one envelope: where it reads, and the fade that
/// starts a segment from the present level (rule 3).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Reading {
    /// Where on the curve, 0 to 1. `f64`, so the result is the same at any
    /// block size.
    x: f64,
    stage: Stage,
    /// The level the output had on the last frame.
    level: f32,
    /// The difference from the curve at the fade's start, which fades out
    /// linearly from `fade_from` to `fade_to`.
    fade: f32,
    fade_from: f64,
    fade_to: f64,
    /// The segment the curve was last read in, for `Curve::value_from`.
    hint: usize,
}

impl Reading {
    /// At rest at the end of the curve, as before the first gate (rule 7).
    fn at_rest() -> Self {
        Self {
            x: 1.0,
            stage: Stage::Rest,
            level: 0.0,
            fade: 0.0,
            fade_from: 0.0,
            fade_to: 0.0,
            hint: 0,
        }
    }

    /// Starts reading at `x`, from the present level: the difference fades
    /// out over the segment that starts at `x` (rules 3 and 6).
    fn start_at(&mut self, curve: &Curve, x: f64, stage: Stage) {
        let points = curve.points();
        let next = points.iter().map(|p| f64::from(p.x)).find(|&px| px > x).unwrap_or(1.0);
        self.x = x;
        self.stage = stage;
        self.fade = self.level - curve.value_from(x as f32, &mut self.hint);
        self.fade_from = x;
        self.fade_to = next;
    }

    /// One frame. `high` is the gate, `fell` its falling edge, and `step` how
    /// far `x` moves in a frame. Returns the level and whether `end` fires.
    fn tick(&mut self, curve: &Curve, rose: bool, fell: bool, high: bool, step: f64) -> (f32, bool) {
        let turns = Turns::of(curve);
        if rose {
            // Rule 2: an edge starts the curve at its first point.
            self.start_at(curve, 0.0, Stage::Running);
        } else if fell && matches!(self.stage, Stage::Running | Stage::Holding | Stage::Looping) {
            // Rule 6: a release from before or at the hold point or in the
            // loop moves to that point and plays on from the present level.
            if let Some(release) = turns.release() {
                if release >= 1.0 {
                    // A loop or hold on the last point leaves nothing to
                    // release into: the present pass plays on, unlooped.
                    self.stage = Stage::Releasing;
                } else if self.x <= release {
                    self.start_at(curve, release, Stage::Releasing);
                } else {
                    self.stage = Stage::Releasing;
                }
            }
        }
        let mut ended = false;
        let held = high && matches!(self.stage, Stage::Running | Stage::Holding | Stage::Looping);
        match self.stage {
            Stage::Rest => self.x = 1.0,
            _ => {
                let next = self.x + step;
                match (held, turns.hold, turns.looped) {
                    // Rule 5: a loop sends the reading back to its start.
                    (true, _, Some((start, end))) if self.x <= end && next >= end => {
                        self.x = (start + (next - end)).min(end);
                        self.stage = Stage::Looping;
                    }
                    // Rule 4: a hold stops the reading at its point.
                    (true, Some(hold), None) if self.x <= hold && next >= hold => {
                        self.x = hold;
                        self.stage = Stage::Holding;
                        // Held, the level is the point's: a fade that has
                        // not run out, as from a hold on the first point,
                        // ends here.
                        self.fade = 0.0;
                    }
                    _ => self.x = next.min(1.0),
                }
                if self.x >= 1.0 {
                    // Rule 7: the end holds the last point's value.
                    self.stage = Stage::Rest;
                    ended = true;
                }
            }
        }
        let mut level = curve.value_from(self.x as f32, &mut self.hint);
        if self.fade != 0.0 {
            if self.x >= self.fade_to || self.x < self.fade_from {
                self.fade = 0.0;
            } else {
                let through = (self.x - self.fade_from) / (self.fade_to - self.fade_from);
                level += self.fade * (1.0 - through as f32);
            }
        }
        self.level = level;
        (level, ended)
    }
}

/// State for `core.mod.drawn-envelope`.
#[derive(Clone)]
struct SegmentEnvelope {
    sample_rate: f64,
    gate: GateReader,
    /// Whether the gate read high on the last frame, for its edges.
    was_high: bool,
    reading: Reading,
    length: f32,
    length_note: f32,
    notes: bool,
    /// The last good length in seconds, which a non-finite or non-positive
    /// one keeps (spec rule 1).
    seconds: f64,
}

impl SegmentEnvelope {
    const LENGTH: usize = param_index!(SEGMENT_ENVELOPE, "length");
    const LENGTH_NOTE: usize = param_index!(SEGMENT_ENVELOPE, "length_note");
    const TIME_MODE: usize = param_index!(SEGMENT_ENVELOPE, "time_mode");
    const SHAPE: usize = data_index!(SEGMENT_ENVELOPE, "shape");
    /// The `stage` display's place among the display values.
    const STAGE_DISPLAY: usize = 1;

    /// An envelope at rest with the default parameters.
    fn new(config: &ModuleConfig) -> Self {
        let params = SEGMENT_ENVELOPE.params;
        Self {
            sample_rate: f64::from(config.sample_rate),
            gate: GateReader::new(),
            was_high: false,
            reading: Reading::at_rest(),
            length: params[Self::LENGTH].default,
            length_note: params[Self::LENGTH_NOTE].default,
            notes: false,
            seconds: f64::from(params[Self::LENGTH].default),
        }
    }
}

impl Module for SegmentEnvelope {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (length, length_note, time_mode) = (
            io.param(Self::LENGTH),
            io.param(Self::LENGTH_NOTE),
            io.param(Self::TIME_MODE),
        );
        let curve = io.curve(Self::SHAPE);
        let transport = ctx.transport();
        let (tempo, quarters) = (transport.tempo(), transport.quarters_per_bar());
        // In descriptor order: the names match the ports (CONTRIBUTING.md,
        // Adding a module, step 6).
        let ([gate], [out, end_out]) = io.split::<1, 2>();
        for i in 0..out.len() {
            // Rule 1: the length is read on every frame, and one that is not
            // a finite time above zero keeps the last good one.
            let seconds = if time_mode.map_or(i, self.notes, |v| v >= 0.5) {
                rate_seconds(rate_index(length_note.at_or(i, self.length_note)), tempo, quarters)
            } else {
                f64::from(length.at_or(i, self.length))
            };
            if seconds.is_finite() && seconds > 0.0 {
                self.seconds = seconds;
            }
            let frames = (self.seconds * self.sample_rate).max(1.0);
            let high = self.gate.read(gate[i]);
            let (rose, fell) = (high && !self.was_high, !high && self.was_high);
            self.was_high = high;
            let (level, ended) = self.reading.tick(curve, rose, fell, high, 1.0 / frames);
            out[i] = level;
            end_out[i] = f32::from(u8::from(ended));
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::LENGTH => self.length = value,
            Self::LENGTH_NOTE => self.length_note = value,
            Self::TIME_MODE => self.notes = value >= 0.5,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.gate.reset();
        self.was_high = false;
        self.reading = Reading::at_rest();
        let length = f64::from(self.length);
        if length.is_finite() && length > 0.0 {
            self.seconds = length;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.reading.x as f32;
        values[Self::STAGE_DISPLAY] = self.reading.stage as u8 as f32;
    }
}

#[cfg(test)]
mod tests;
