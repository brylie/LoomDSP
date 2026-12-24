//! `test.rings`: a step grid in the ring layout, for the canvas's and the
//! app's tests (panel-widgets.md, Step grid, Layouts).

use super::*;
use kudelma_core::{GridLane, GridSpec, LaneKind, PatternSpec};

/// Steps in [`RINGS`]'s pattern slot, all of which its rings draw.
const STEPS: usize = 16;

/// `test.rings`: three gate lanes of 16 steps, drawn as three rings.
///
/// `position`, from 0 to 1, picks a step. `out` is the gates there as one
/// number: 1 for the first lane, 2 for the second, and 4 for the third.
/// The second lane plays `length` steps, so the rest of its ring is
/// thin. The display value `first` is the step the first lane plays,
/// and `second` the second lane's, each counted from 1, so the two rings
/// mark different steps once the second lane has wrapped.
pub static RINGS: ModuleDescriptor = ModuleDescriptor {
    id: "test.rings",
    version: 1,
    name: "Test Rings",
    category: "Test",
    family: kudelma_core::Family::Sources,
    description: "Reads its pattern, drawn as rings, for tests.",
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
        description: "The gates at the position, as one number.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "length",
        label: "Length",
        description: "How many steps of the second lane play.",
        min: 1.0,
        max: STEPS as f32,
        default: 12.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| {
        Box::new(Rings {
            length: 12,
            steps: None,
        })
    }),
    panel: Panel::new(24, 27, &WIDGETS),
    displays: &DISPLAYS,
    data: &[DataSlotSpec {
        name: "pattern",
        label: "Rings",
        description: "Three gate lanes, drawn as rings.",
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Gates; 3],
            steps: STEPS,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Empty,
        shown_when: None,
    }],
    roles: &[],
};

/// The panel of [`RINGS`]: the rings, a unit in from the tile's edges so
/// the grid's focus ring stays on the tile, and the knob for `length`
/// under them.
static WIDGETS: [Widget; 2] = [
    Widget::grid(1, 1, "pattern", &RING_GRID),
    Widget::knob(10, 24, "length"),
];

/// The rings of `pattern`: the first lane outermost.
static RING_GRID: GridSpec = GridSpec::new(
    &[
        GridLane::new("Kick").playing("first"),
        GridLane::new("Snare").length("length").playing("second"),
        GridLane::new("Hat"),
    ],
    STEPS as u8,
)
.ring();

/// The display values of [`RINGS`]: the step each of the first two lanes
/// plays, counted from 1, with 0 before the first frame.
static DISPLAYS: [DisplaySpec; 2] = [
    DisplaySpec {
        name: "first",
        label: "Kick step",
        description: "The step the first lane plays, counted from 1; 0 before the first.",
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
        name: "second",
        label: "Snare step",
        description: "The step the second lane plays, counted from 1; 0 before the first.",
        kind: DisplayKind::Level,
        range: DisplayRange {
            min: 0.0,
            max: STEPS as f32,
            unit: "",
            format: DisplayFormat::Number { decimals: 0 },
        },
        text: None,
    },
];

/// The module behind [`RINGS`].
#[derive(Debug)]
struct Rings {
    /// How many steps of the second lane play.
    length: usize,
    /// The step the last frame read, and the second lane's step there:
    /// `None` before the first frame.
    steps: Option<(usize, usize)>,
}

impl Rings {
    const POSITION_IN: usize = input_index!(RINGS, "position");
    const OUT: usize = output_index!(RINGS, "out");
    const LENGTH: usize = param_index!(RINGS, "length");
    const PATTERN: usize = data_index!(RINGS, "pattern");
}

impl Module for Rings {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let length = self.length;
        let pattern = io.pattern(Self::PATTERN);
        for frame in 0..io.frames() {
            let position = io.input(Self::POSITION_IN)[frame].clamp(0.0, 1.0);
            let step = ((position * STEPS as f32) as usize).min(STEPS - 1);
            let second = step % length;
            let on = |lane: usize, step: usize| f32::from(u8::from(pattern.step(lane, step).on));
            io.output(Self::OUT)[frame] = on(0, step) + on(1, second) * 2.0 + on(2, step) * 4.0;
            self.steps = Some((step, second));
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::LENGTH {
            self.length = (value.round() as usize).clamp(1, STEPS);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        // Counted from 1, so 0 says nothing plays yet (panel-widgets.md,
        // Step grid, Playing step).
        let (first, second) = self.steps.map_or((0.0, 0.0), |(a, b)| ((a + 1) as f32, (b + 1) as f32));
        values[0] = first;
        values[1] = second;
    }

    fn reset(&mut self) {
        self.steps = None;
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.steps = other.steps;
        self.length = other.length;
        true
    }
}
