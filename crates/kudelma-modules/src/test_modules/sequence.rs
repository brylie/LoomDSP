//! `test.sequence`: reads curves, patterns, and notes.

use kudelma_core::{
    Channels, ChordRoot, CurveMarker, CurvePoint, CurveSpec, CurveWidget, DataDefault, DataKind, DataSlotSpec,
    DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FillsRole, GridLane, GridSpec, LaneKind, Module,
    ModuleDescriptor, ModuleRole, NoteEvent, NotePlayer, Panel, ParamOptions, ParamSpec, PatternSpec, PortDefault,
    PortIo, PortSpec, ProcessContext, SignalType, Widget, data_index, input_index, output_index, roles,
};

/// Steps in each pattern slot of [`SEQUENCE`] but the Rows slot, and the
/// steps each of its grids draws across.
const STEPS: usize = 16;

/// Steps in the Rows slot, `length`: the most a slot holds, drawn
/// [`STEPS`] across, so its grid scrolls.
const ROWS_STEPS: usize = 64;

/// `test.sequence`: reads curves, patterns, and notes.
///
/// | Slot | Holds |
/// |---|---|
/// | `curve` | a curve with a `hold` marker and a `start` and `end` span |
/// | `shape` | a curve that wraps, and starts as a triangle |
/// | `pattern` | a lane of gates and values with attributes, a gate lane, a value lane, and a chord lane |
/// | `scale` | a gate lane with no attributes, and the first 3 steps on in a new module |
/// | `clip` | notes |
/// | `length` | "Rows": eight gate lanes of 64 steps, the most a slot holds, for measuring and scrolling; named as the `length` parameter is, so a name is shared |
///
/// `position`, from 0 to 1, is where the curves are read and picks a step.
/// `out` is the sum of the two curves' values there (`Curve::value_at`), and
/// of the `hold` point's. `steps` is the first
/// three lanes' step in `pattern` as one number, and the step in `scale`.
/// `chord` is the chord there as one number.
///
/// Its panel has a step grid on each pattern slot, and an attribute picker
/// above `pattern`'s, whose steps have attributes; the Rows grid is 8 lanes
/// by 16 steps, the largest a grid is drawn, on a slot of 64 steps, so it
/// scrolls. `length`, which nothing
/// else reads, says how many steps of `scale` its grid draws. The display
/// value `pattern` is the step `position` picks, as the first lane of
/// `pattern` plays it; it shares its name with the slot, as a display may.
///
/// `beat` goes through `clip`, in a loop of 4 beats. `notes` is the events on each
/// frame as one number, with 4 bits for each: a note's number and 1 for a start,
/// and 8 more for an end. The first event is the highest. This tells the first 7
/// notes of a clip apart, and the last 6 events on a frame, which is all that a
/// sample holds. A note whose chance is 0 does not play.
pub static SEQUENCE: ModuleDescriptor = ModuleDescriptor {
    id: "test.sequence",
    version: 1,
    name: "Test Sequence",
    category: "Test",
    family: kudelma_core::Family::Sources,
    description: "Reads its curves, patterns, and notes, for tests.",
    inputs: &[
        PortSpec {
            name: "position",
            label: "Position",
            description: "Where to read, from 0 to 1.",
            signal: SignalType::Modulation,
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "beat",
            label: "Beat",
            description: "Where the clip is, in beats.",
            signal: SignalType::Modulation,
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[output("out"), output("steps"), output("chord"), output("notes")],
    params: &[ParamSpec {
        name: "length",
        label: "Length",
        description: "How many steps of the scale the grid draws.",
        min: 1.0,
        max: STEPS as f32,
        default: 12.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| Box::new(Sequence::default())),
    panel: Panel::new(64, 46, &WIDGETS),
    displays: &DISPLAYS,
    data: &[
        // The curves' slots have labels apart from their IDs too, so a
        // test can tell a curve's name came from its label.
        DataSlotSpec {
            label: "Curve",
            ..slot(
                "curve",
                DataKind::Curve(CurveSpec {
                    wrap: false,
                    odd: false,
                    pins: None,
                    markers: &[
                        CurveMarker::new("hold", "Hold"),
                        CurveMarker::new("start", "Start").starts(),
                        CurveMarker::new("end", "End").ends(),
                    ],
                }),
                DataDefault::Empty,
            )
        },
        DataSlotSpec {
            label: "Shape",
            ..slot(
                "shape",
                DataKind::Curve(CurveSpec {
                    wrap: true,
                    odd: false,
                    pins: None,
                    markers: &[],
                }),
                DataDefault::Curve(&[
                    CurvePoint::new(0.0, 0.0),
                    CurvePoint::new(0.5, 1.0),
                    CurvePoint::new(1.0, 0.0),
                ]),
            )
        },
        // The step grids' slots have labels apart from their IDs, so a
        // test can tell which one a name came from.
        DataSlotSpec {
            label: "Steps",
            ..slot(
                "pattern",
                DataKind::Pattern(PatternSpec {
                    lanes: &[LaneKind::Both, LaneKind::Gates, LaneKind::Values, LaneKind::Chords],
                    steps: STEPS,
                    attributes: true,
                }),
                DataDefault::Empty,
            )
        },
        DataSlotSpec {
            label: "Scale notes",
            ..slot(
                "scale",
                DataKind::Pattern(PatternSpec {
                    lanes: &[LaneKind::Gates],
                    steps: STEPS,
                    attributes: false,
                }),
                DataDefault::Gates(&[&[0, 1, 2]]),
            )
        },
        slot("clip", DataKind::Notes, DataDefault::Empty),
        // The rows grid's slot shares its name with the `length`
        // parameter, so the control channel has a slot and a parameter of
        // one name to tell apart (`data:length`, control-channel.md, rule
        // 10).
        DataSlotSpec {
            label: "Rows",
            ..slot(
                "length",
                DataKind::Pattern(PatternSpec {
                    lanes: &[LaneKind::Gates; 8],
                    steps: ROWS_STEPS,
                    attributes: false,
                }),
                DataDefault::Empty,
            )
        },
    ],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// The step grids of [`SEQUENCE`]: `pattern`'s four lanes, named in a
/// column, under the attribute picker that says what they show, `scale`'s
/// one lane, as long as `length` says, with its knob, and the Rows slot's
/// eight lanes under them. A unit of room on each side keeps the cells and
/// names off the tile's edges, and a unit between a grid and what is above
/// or below it keeps the grid's focus ring off its neighbours. Under them,
/// the two curves side by side: `curve` read over time, and `shape`, a
/// cycle read by phase.
static WIDGETS: [Widget; 7] = [
    Widget::grid_show(1, 0, "pattern"),
    Widget::grid(1, 3, "pattern", &PATTERN_GRID),
    Widget::grid(1, 12, "scale", &SCALE_GRID),
    Widget::knob(60, 13, "length"),
    Widget::grid(1, 17, "length", &ROWS_GRID),
    Widget::curve(1, 37, "curve", &TIME_CURVE),
    Widget::curve(19, 37, "shape", &PHASE_CURVE),
];

/// The curve of `curve`, read over time, with its live position at the
/// display value `read`.
static TIME_CURVE: CurveWidget = CurveWidget::new(17, 8, "time", "level").position("read");

/// The curve of `shape`, a cycle read by phase.
static PHASE_CURVE: CurveWidget = CurveWidget::new(17, 8, "phase", "level");

/// The display values of [`SEQUENCE`]: the step `pattern` plays, and where
/// `read` reads the curves.
static DISPLAYS: [DisplaySpec; 2] = [
    DisplaySpec {
        name: "pattern",
        label: "Playing step",
        description: "The step the first lane of the pattern plays, counted from 1; 0 before the first.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: STEPS as f32,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    },
    DisplaySpec {
        name: "read",
        label: "Read at",
        description: "Where the curves are read, from 0 to 1.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    },
];

/// The grid of `pattern`. The first lane's name is longer than its column,
/// so it is cut, and it plays the step of the display value `pattern`.
static PATTERN_GRID: GridSpec = GridSpec::new(
    &[
        GridLane::new("Gate and value").playing("pattern"),
        GridLane::new("Gate"),
        GridLane::new("Value"),
        GridLane::new("Chord"),
    ],
    STEPS as u8,
);

/// The grid of `scale`.
static SCALE_GRID: GridSpec = GridSpec::new(&[GridLane::new("Scale").length("length")], STEPS as u8);

/// The grid of the Rows slot, `length`: eight gate lanes drawn 16 steps
/// across, the most a grid draws, so a test can measure the largest grid's
/// nodes. Its slot holds 64 steps, so it scrolls, with its bar in the two
/// rows under its lanes.
static ROWS_GRID: GridSpec = GridSpec::new(
    &[
        GridLane::new("Row 1"),
        GridLane::new("Row 2"),
        GridLane::new("Row 3"),
        GridLane::new("Row 4"),
        GridLane::new("Row 5"),
        GridLane::new("Row 6"),
        GridLane::new("Row 7"),
        GridLane::new("Row 8"),
    ],
    STEPS as u8,
);

/// An output of [`SEQUENCE`].
const fn output(name: &'static str) -> PortSpec {
    PortSpec {
        name,
        label: name,
        description: "What the module read.",
        signal: SignalType::Audio,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A data slot of [`SEQUENCE`].
const fn slot(name: &'static str, kind: DataKind, default: DataDefault) -> DataSlotSpec {
    DataSlotSpec {
        name,
        label: name,
        description: "Data for a test.",
        kind,
        saved: true,
        default,
        shown_when: None,
    }
}

/// Beats in the loop of [`SEQUENCE`]'s clip.
const LOOP: f64 = 4.0;

/// The module behind [`SEQUENCE`].
#[derive(Debug, Default)]
struct Sequence {
    player: NotePlayer,
    /// The step the last frame read, for the display value `pattern`:
    /// `None` before the first frame.
    step: Option<usize>,
    /// Where the last frame read the curves, for the display value `read`.
    read: f32,
}

impl Sequence {
    const POSITION_IN: usize = input_index!(SEQUENCE, "position");
    const BEAT_IN: usize = input_index!(SEQUENCE, "beat");
    const OUT: usize = output_index!(SEQUENCE, "out");
    const STEPS_OUT: usize = output_index!(SEQUENCE, "steps");
    const CHORD_OUT: usize = output_index!(SEQUENCE, "chord");
    const NOTES_OUT: usize = output_index!(SEQUENCE, "notes");
    const CURVE: usize = data_index!(SEQUENCE, "curve");
    const SHAPE: usize = data_index!(SEQUENCE, "shape");
    const PATTERN: usize = data_index!(SEQUENCE, "pattern");
    const SCALE: usize = data_index!(SEQUENCE, "scale");
    const CLIP: usize = data_index!(SEQUENCE, "clip");
}

impl Module for Sequence {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (curve, shape) = (io.curve(Self::CURVE), io.curve(Self::SHAPE));
        let (pattern, scale) = (io.pattern(Self::PATTERN), io.pattern(Self::SCALE));
        let hold = curve.marker("hold").map_or(0.0, |point| curve.points()[point].y);
        let mut playing = self.player.with(io.notes(Self::CLIP), LOOP);
        for frame in 0..io.frames() {
            let position = io.input(Self::POSITION_IN)[frame].clamp(0.0, 1.0);
            io.output(Self::OUT)[frame] = curve.value_at(position) + shape.value_at(position) + hold;
            self.read = position;

            let step = ((position * STEPS as f32) as usize).min(STEPS - 1);
            let one = |lane| {
                let step = pattern.step(lane, step);
                let gates = f32::from(u8::from(step.on)) + f32::from(u8::from(step.accent)) * 2.0;
                gates + step.value * 4.0 + (1.0 - step.chance) * 8.0 + f32::from(step.repeat - 1) * 16.0
            };
            let scale = f32::from(u8::from(scale.step(0, step).on));
            io.output(Self::STEPS_OUT)[frame] = one(0) + one(1) * 100.0 + one(2) * 10_000.0 + scale * 0.125;

            io.output(Self::CHORD_OUT)[frame] = pattern.chord(3, step).map_or(0.0, |entry| {
                // A Rest reads -1, apart from an empty step's 0.
                let Some(chord) = entry.chord() else { return -1.0 };
                let root = match chord.root {
                    ChordRoot::Name(name) => f32::from(name.class()),
                    ChordRoot::Degree(degree) => f32::from(degree) * 100.0,
                    // A chord this build does not know reads 0, as an empty
                    // step does: it plays as a Continue step.
                    ChordRoot::Unknown(_) => return 0.0,
                };
                let Some(notes) = chord.shape.notes() else { return 0.0 };
                let voicing = chord.inversion.map_or(0.0, |inversion| f32::from(inversion) + 1.0);
                root + notes as f32 * 1_000.0 + voicing * 10_000.0
            });

            let mut events = 0_u32;
            playing.go_to(f64::from(io.input(Self::BEAT_IN)[frame]), |event| {
                let (code, plays) = match event {
                    NoteEvent::Start { index, note } => (index + 1, note.chance > 0.0),
                    NoteEvent::End { index, .. } => (index + 1 + 8, true),
                };
                if plays {
                    // 6 of them: a sample has 24 bits to hold them with.
                    events = ((events << 4) | (code as u32 & 0xf)) & 0xff_ffff;
                }
                plays
            });
            io.output(Self::NOTES_OUT)[frame] = events as f32;
            self.step = Some(step);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        // Counted from 1, so 0 says nothing plays yet (panel-widgets.md,
        // Step grid, Playing step).
        values[0] = self.step.map_or(0.0, |step| (step + 1) as f32);
        values[1] = self.read;
    }

    fn reset(&mut self) {
        self.player.reset();
        self.step = None;
        self.read = 0.0;
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.player.clone_from(&other.player);
        self.step = other.step;
        self.read = other.read;
        true
    }
}
