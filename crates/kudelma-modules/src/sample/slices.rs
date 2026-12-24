//! `core.math.slices`, the Slice Map (MT-SAMPLE-04): turns a choice of
//! slice into the start and end of that slice, for a Buffer Reader's
//! markers (`docs/design/sampling.md`, Slice Map).
//!
//! Its only partner is the Buffer Reader, so it waits in the test modules
//! beside the reader until each audio file can state its rights (rule 8).

use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel,
    PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
    display_index, param_index,
};

/// The most slices. It matches `Buffer::MAX_SLICES`, so slice points stored
/// with a recording fit the same range later.
pub const SLICES_MAX: usize = kudelma_core::Buffer::MAX_SLICES;

/// An output of the Slice Map: a share of the recording.
const fn edge_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Modulation,
        description,
        default: PortDefault::Value(0.0),
        range: PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }
}

/// `core.math.slices` (MT-SAMPLE-04). It turns a value into two values and
/// makes no sound, so it is in Math, beside Convert and the arithmetic, not
/// in Sample, whose family is the sound makers.
pub static SLICES: ModuleDescriptor = ModuleDescriptor {
    id: "core.math.slices",
    version: 1,
    name: "Slice Map",
    category: "Math",
    family: kudelma_core::Family::LogicAndMath,
    description: "Cuts a recording into equal slices: turns a choice of slice into where that slice starts and ends. Assign Start and End to a Buffer Reader's Start and End, at full depth with both knobs at 0, and a trigger plays one slice.",
    inputs: &[PortSpec {
        name: "slice",
        label: "Slice",
        signal: SignalType::Modulation,
        description: "Which slice, from 0 for the first to 1 for the last, in equal parts. Values below 0 give the first slice and values above 1 the last. With no cable, the first slice.",
        default: PortDefault::Value(0.0),
        range: PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    outputs: &[
        edge_output("start", "Start", "Where the slice starts, as a share of the recording."),
        edge_output("end", "End", "Where the slice ends, as a share of the recording."),
    ],
    params: &[ParamSpec {
        name: "count",
        label: "Slices",
        description: "How many equal slices the recording is cut into.",
        min: 1.0,
        max: SLICES_MAX as f32,
        default: 8.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| Box::new(SliceMap::new())),
    panel: Panel::new(
        11,
        3,
        &[
            Widget::number(0, 0, "count"),
            Widget::readout_text(5, 0, 6, "slice", slice_text),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "slice",
            label: "Slice",
            description: "The slice chosen now, counted from 1, of the slices there are.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: SLICES_MAX as f32,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: Some(slice_text),
        },
        DisplaySpec {
            name: "slices",
            label: "Slices in use",
            description: "How many slices the outputs are cut into now, with any modulation of Slices.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 1.0,
                max: SLICES_MAX as f32,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// The readout's words: "3 of 8".
fn slice_text(read: &PanelRead<'_>) -> String {
    let slice = read.displays[SliceMap::SLICE_DISPLAY];
    // The count in use, not the knob's: a modulated count moves it. Before
    // the engine has run a block, the display reads 0, and the knob's count
    // stands in.
    let in_use = read.displays[SliceMap::SLICES_DISPLAY];
    let count = if in_use >= 1.0 {
        SliceMap::count(in_use)
    } else {
        SliceMap::count(read.params[SliceMap::COUNT])
    };
    let slice = if slice.is_finite() {
        (slice.round().max(1.0) as usize).min(count)
    } else {
        1
    };
    format!("{slice} of {count}")
}

/// State for `core.math.slices`: the slice count, the slice the last good
/// input chose (rule 3), and the count the last frame used.
#[derive(Clone)]
pub(crate) struct SliceMap {
    count: usize,
    /// The slice the last good input chose, counted from 0.
    slice: usize,
    /// The count the last frame used, which a modulated count can move away
    /// from `count`. The readout shows the slice of this count, so it
    /// agrees with the outputs.
    used: usize,
}

impl SliceMap {
    /// The index of `count`.
    pub(crate) const COUNT: usize = param_index!(SLICES, "count");
    /// The index of the `slice` display value.
    const SLICE_DISPLAY: usize = display_index!(SLICES, "slice");
    /// The index of the `slices` display value: the count in use.
    const SLICES_DISPLAY: usize = display_index!(SLICES, "slices");

    /// A Slice Map at its defaults, on the first slice.
    pub(crate) fn new() -> Self {
        Self {
            count: 8,
            slice: 0,
            used: 8,
        }
    }

    /// A whole-number parameter's value as a number of slices.
    fn count(value: f32) -> usize {
        // `max` first, so NaN gives 1: `clamp` would keep it.
        (value.round().max(1.0) as usize).min(SLICES_MAX)
    }

    /// The slice a share chooses at `count` slices (rule 1): clamped to 0
    /// to 1, and a share of 1 is the last slice.
    pub(crate) fn choose(share: f32, count: usize) -> usize {
        // In f64, so a share just below a slice's edge does not round up to it.
        let slice = (f64::from(share.clamp(0.0, 1.0)) * count as f64) as usize;
        slice.min(count - 1)
    }
}

impl Module for SliceMap {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let count_mod = io.param(Self::COUNT);
        let ([slice], [start, end]) = io.split::<1, 2>();
        for i in 0..slice.len() {
            let count = count_mod.map_or(i, self.count, Self::count);
            if slice[i].is_finite() {
                self.slice = Self::choose(slice[i], count);
            }
            // A held slice can be past the end when the count has dropped.
            let k = self.slice.min(count - 1);
            self.used = count;
            start[i] = (k as f64 / count as f64) as f32;
            end[i] = ((k + 1) as f64 / count as f64) as f32;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[Self::SLICE_DISPLAY] = (self.slice.min(self.used - 1) + 1) as f32;
        values[Self::SLICES_DISPLAY] = self.used as f32;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::COUNT {
            self.count = Self::count(value);
            self.used = self.count;
        }
    }

    fn reset(&mut self) {
        self.slice = 0;
    }
}

#[cfg(test)]
mod tests;
