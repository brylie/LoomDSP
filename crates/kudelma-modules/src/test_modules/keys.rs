//! `test.keys`: a step grid in the keys layout, for the canvas's and the
//! app's tests (panel-widgets.md, Step grid, Layouts).

use super::*;
use kudelma_core::{GridLane, GridSpec, LaneKind, PatternSpec};

/// Notes [`KEYS`]'s set can hold: the steps of the longest tuning.
const NOTES: usize = kudelma_theory::MAX_CLASSES;

/// `test.keys`: a set of notes of the patch's tuning, drawn in the keys
/// layout, and at first C major.
///
/// `position`, from 0 to 1, picks a note of the tuning. `out` is 1 while that note is in
/// the set. The display value `note` is that note, counted from 1, so its
/// key has the playing mark. `root` marks a key, and changes no sound.
pub static KEYS: ModuleDescriptor = ModuleDescriptor {
    id: "test.keys",
    version: 1,
    name: "Test Keys",
    category: "Test",
    family: kudelma_core::Family::Sources,
    description: "Reads its set of notes, drawn as piano keys, for tests.",
    inputs: &[PortSpec {
        name: "position",
        label: "Position",
        description: "Where to read, from 0 to 1.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        description: "High while the note at the position is in the set.",
        signal: SignalType::Gate,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "root",
        label: "Root",
        description: "Which note is the root, counted from 0 at C.",
        min: 0.0,
        max: (NOTES - 1) as f32,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| Box::new(Keys { note: None })),
    panel: Panel::new(16, 13, &WIDGETS),
    displays: &[DisplaySpec {
        name: "note",
        label: "Note",
        description: "The note at the position, counted from 1 at C; 0 before the first frame.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: NOTES as f32,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    }],
    data: &[DataSlotSpec {
        name: "scale",
        label: "Scale notes",
        description: "The notes in the set, from C.",
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Gates],
            steps: NOTES,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Gates(&[&[0, 2, 4, 5, 7, 9, 11]]),
        shown_when: None,
    }],
    roles: &[],
};

/// The panel of [`KEYS`]: the keys, a unit in from the tile's edges so the
/// grid's focus ring stays on the tile, and the knob for `root` under them.
static WIDGETS: [Widget; 2] = [Widget::grid(1, 1, "scale", &KEYS_GRID), Widget::knob(6, 10, "root")];

/// The keys of `scale`.
static KEYS_GRID: GridSpec = GridSpec::keys(&[GridLane::new("Scale").playing("note").root("root")]);

/// The module behind [`KEYS`].
#[derive(Debug)]
struct Keys {
    /// The note the last frame read: `None` before the first frame.
    note: Option<usize>,
}

impl Keys {
    const POSITION_IN: usize = input_index!(KEYS, "position");
    const OUT: usize = output_index!(KEYS, "out");
    const SCALE: usize = data_index!(KEYS, "scale");
}

impl Module for Keys {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let pattern = io.pattern(Self::SCALE);
        let count = ctx.tuning().count();
        for frame in 0..io.frames() {
            let position = io.input(Self::POSITION_IN)[frame].clamp(0.0, 1.0);
            let note = ((position * count as f32) as usize).min(count - 1);
            io.output(Self::OUT)[frame] = f32::from(u8::from(pattern.step(0, note).on));
            self.note = Some(note);
        }
    }

    fn set_param(&mut self, _index: usize, _value: f32) {}

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.note.map_or(0.0, |note| (note + 1) as f32);
    }

    fn reset(&mut self) {
        self.note = None;
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.note = other.note;
        true
    }
}
