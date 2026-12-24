//! `test.bars`: a step grid in the bars layout, for the canvas's and the
//! app's tests (panel-widgets.md, Step grid, The bars layout).

use super::*;
use kudelma_core::{GridLane, GridSpec, LaneKind, PatternSpec};

/// How many levels [`BARS`]'s slot holds.
const LEVELS: usize = 32;

/// The levels a new [`BARS`] starts with: 1, 1/2, 1/3, and so on, which are
/// the partials of a saw.
static FALLING: [f32; LEVELS] = {
    let mut levels = [0.0; LEVELS];
    let mut step = 0;
    while step < LEVELS {
        levels[step] = 1.0 / (step + 1) as f32;
        step += 1;
    }
    levels
};

/// `test.bars`: a row of levels, drawn as bars, of which the first
/// `partials` are in use.
///
/// `position`, from 0 to 1, picks one of the levels in use, and `out` is
/// that level as it sounds: level k times k to the power of minus `tilt`.
/// So a tilt gives the bars sounding marks.
pub static BARS: ModuleDescriptor = ModuleDescriptor {
    id: "test.bars",
    version: 1,
    name: "Test Bars",
    category: "Test",
    family: kudelma_core::Family::Sources,
    description: "Reads its levels, drawn as bars, for tests.",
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
        description: "The level at the position, as it sounds.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "partials",
            label: "Partials",
            description: "How many of the levels are in use.",
            min: 1.0,
            max: LEVELS as f32,
            default: 16.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "tilt",
            label: "Tilt",
            description: "Turns the higher levels down, or up below 0.",
            min: -2.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Bars { params: [16.0, 0.0] })),
    panel: Panel::new(24, 14, &WIDGETS),
    displays: &[],
    data: &[DataSlotSpec {
        name: "levels",
        label: "Partial levels",
        description: "The level of each partial.",
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Values],
            steps: LEVELS,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Values(&[&FALLING]),
        shown_when: None,
    }],
    roles: &[],
};

/// The panel of [`BARS`]: the bars, a unit in from the tile's edges, and the
/// two knobs under them.
static WIDGETS: [Widget; 3] = [
    Widget::grid(1, 1, "levels", &BARS_GRID),
    Widget::knob(6, 10, "partials"),
    Widget::knob(14, 10, "tilt"),
];

/// The bars of `levels`.
static BARS_GRID: GridSpec = GridSpec::bars(&[GridLane::new("Level").length("partials")], LEVELS as u8, (22, 7))
    .partials()
    .sounding(sounding);

/// The gain the bar of step `step`, from 0, sounds at when it is drawn at
/// `gain`, with the module's parameters at `params`.
fn sounding(params: &[f32], step: usize, gain: f32) -> f32 {
    gain * ((step + 1) as f32).powf(-params[Bars::TILT])
}

/// The module behind [`BARS`].
#[derive(Debug)]
struct Bars {
    /// `partials` and `tilt`, in the descriptor's order.
    params: [f32; 2],
}

impl Bars {
    const POSITION_IN: usize = input_index!(BARS, "position");
    const OUT: usize = output_index!(BARS, "out");
    const PARTIALS: usize = param_index!(BARS, "partials");
    const TILT: usize = param_index!(BARS, "tilt");
    const LEVELS: usize = data_index!(BARS, "levels");
}

impl Module for Bars {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let pattern = io.pattern(Self::LEVELS);
        let count = self.params[Self::PARTIALS] as usize;
        for frame in 0..io.frames() {
            let position = io.input(Self::POSITION_IN)[frame].clamp(0.0, 1.0);
            let step = ((position * count as f32) as usize).min(count - 1);
            io.output(Self::OUT)[frame] = sounding(&self.params, step, pattern.step(0, step).value);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        self.params[index] = value;
    }

    fn reset(&mut self) {}

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        other.as_any().is::<Self>()
    }
}
