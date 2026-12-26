//! Test-only modules that engine, app, and canvas tests share.
//!
//! The built-in modules do not cover every panel widget or parameter
//! mapping, so a test that needs one uses these instead of declaring its
//! own descriptor. Their IDs start with `test.`, so they never clash with a
//! real module, except the Buffer Reader, `core.sample.reader`, which waits
//! here until each audio file can state its rights (buffer-reader.md,
//! rule 18), the Slice Map, `core.math.slices`, which waits beside it
//! (sampling.md, rule 8). Add them to a registry with [`register`]. They build only
//! with the `test-modules` feature, so a plugin build does not carry them.
//!
//! - [`PANEL`] (`test.panel`) has every widget kind on its panel, every
//!   parameter mapping, and one output of each polarity.
//! - [`READOUT`] (`test.readout`) has a readout of each format, and a meter on
//!   a display value that runs below and above zero.
//! - [`LINEAR`], [`LOG`], [`STEPS`], and [`SMOOTH`] are mirrors: one
//!   parameter each, and one output that writes what the engine gave that
//!   parameter, so a test can read it.
//! - [`DATA`] (`test.data`) reads its data slots, so a test can hear what the
//!   engine lends a module.
//! - [`SEQUENCE`] (`test.sequence`) reads its curves and patterns.
//! - [`RINGS`] (`test.rings`) draws its pattern as rings.
//! - [`KEYS`] (`test.keys`) draws its set of notes as piano keys.
//! - [`BARS`] (`test.bars`) draws its levels as bars.
//! - [`FOLLOW`] (`test.follow`) follows the patch scale, or its own, and
//!   writes the root it reads: the pitch quantiser's stand-in.
//! - [`MODULATOR`] (`test.modulator`) fills the Modulator role, so slot
//!   tests have a second part beside the LFO.
//! - [`TWO_WAY`] (`test.two-way`) shows three two-way boxes, one narrow,
//!   and a select list beside one.

use kudelma_core::{
    BufferSpec, Channels, DataDefault, DataKind, DataSlotSpec, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec,
    FillsRole, KudelmaError, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec,
    Polarity, PortDefault, PortIo, PortSpec, ProcessContext, Registry, SignalType, Widget, data_index, input_index,
    output_index, param_index, roles,
};
use kudelma_rt::Smoothed;

mod bars;
mod follow;
mod keys;
mod modulator;
mod rings;
mod sequence;
mod two_way;
mod wavetable;
use crate::{math, sample};
pub use bars::BARS;
pub use follow::FOLLOW;
pub use keys::KEYS;
pub use modulator::MODULATOR;
pub use rings::RINGS;
pub use sequence::SEQUENCE;
pub use two_way::TWO_WAY;
pub use wavetable::WAVETABLE;

/// Every test module.
pub static ALL: &[&ModuleDescriptor] = &[
    &PANEL,
    &READOUT,
    &LINEAR,
    &LOG,
    &STEPS,
    &SMOOTH,
    &VOICES,
    &SHAPE,
    &DATA,
    &WAVETABLE,
    &SEQUENCE,
    &RINGS,
    &KEYS,
    &BARS,
    &FOLLOW,
    &MODULATOR,
    &TWO_WAY,
    &sample::READER,
    &sample::SLICES,
];

/// A bundle source and consumer for compiler, harness, and UI tests.
pub static VOICES: ModuleDescriptor = ModuleDescriptor {
    id: "test.voices",
    version: 1,
    name: "Test voices",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "A fixed value plus a different offset for each voice, added to the input.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        description: "Optional values added to each voice.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Voices,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        description: "Value plus 0.01 per voice after the first.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Voices,
    }],
    params: &[
        ParamSpec {
            name: "voices",
            label: "Voices",
            description: "Number of voices on the output.",
            min: 1.0,
            max: 16.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shapes_graph(),
        param("value", -1.0, 1.0, 0.01, "").signed(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(VoiceSource { value: 0.01 })),
    panel: Panel::new(5, 6, &[Widget::number(0, 0, "voices"), Widget::knob(0, 3, "value")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Fixed bundle values; capacity comes from the compiled output.
#[derive(Debug, Clone)]
struct VoiceSource {
    value: f32,
}

impl VoiceSource {
    const SIGNAL_IN: usize = input_index!(VOICES, "in");
    const SIGNAL_OUT: usize = output_index!(VOICES, "out");
    const VALUE: usize = param_index!(VOICES, "value");
}

impl Module for VoiceSource {
    fn process(&mut self, _: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let value = io.param(Self::VALUE);
        for voice in 0..io.output_width(Self::SIGNAL_OUT).voices {
            let width = io.input_width(Self::SIGNAL_IN);
            let input = if width.voices == 1 {
                Some(io.voice_input(Self::SIGNAL_IN, 0, 0))
            } else if voice < width.voices {
                Some(io.voice_input(Self::SIGNAL_IN, voice, 0))
            } else {
                None
            };
            for (i, output) in io.voice_output(Self::SIGNAL_OUT, voice, 0).iter_mut().enumerate() {
                *output = value.at_or(i, self.value) + voice as f32 * 0.01 + input.map_or(0.0, |input| input[i]);
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::VALUE {
            self.value = value;
        }
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}

// Every test port and parameter has a label and a description, like the
// built-ins, or this crate does not compile.
const _: () = kudelma_core::assert_documented(ALL);

/// Adds every test module to a registry. The registry checks their panels.
pub fn register(registry: &mut Registry) -> Result<(), KudelmaError> {
    for descriptor in ALL {
        registry.register(descriptor)?;
    }
    Ok(())
}

const fn param(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label: name,
        description: "A test parameter.",
        min,
        max,
        default,
        unit,
        options: ParamOptions::DEFAULT,
    }
}

const fn output(name: &'static str, polarity: Polarity) -> PortSpec {
    PortSpec {
        name,
        label: name,
        signal: SignalType::Modulation,
        description: "The parameter `level`, or its modulated value.",
        default: PortDefault::Value(0.0),
        range: match polarity {
            Polarity::Unipolar => kudelma_core::PortRange::Span(0.0, 1.0),
            Polarity::Bipolar => kudelma_core::PortRange::Signal,
        },
        channels: Channels::PerChannel,
    }
}

/// Index of `level` in [`PANEL`]: the parameter its outputs write.
const LEVEL: usize = 0;
/// Index of `on` in [`PANEL`]: the parameter its light shows.
const ON: usize = 4;
/// Index of `glide` in [`PANEL`]: its smoothed parameter.
const GLIDE: usize = param_index!(PANEL, "glide");

/// `test.panel`: one of every panel widget and parameter mapping.
///
/// | Parameter | Mapping | Widget |
/// |---|---|---|
/// | `level` | linear, 0 to 1 | knob |
/// | `cutoff` | logarithmic, 20 to 20 000 Hz | knob |
/// | `steps` | whole-number, 0 to 10 | knob |
/// | `glide` | linear, smoothed over 50 ms | knob |
/// | `on` | whole-number, 0 to 1 | toggle |
/// | `choice` | whole-number, 0 to 2, named `a`, `b`, `c` | select list |
/// | `gate` | whole-number, 0 to 1 | button |
/// | `mode` | whole-number, 0 to 1 | none (the button's mode) |
/// | `held` | whole-number, 0 to 1, transient | none (the button's hold) |
/// | `joined` | whole-number, 0 to 2, named `x`, `y`, `z` | none (inspector only) |
/// | `long` | whole-number, 0 to 15, named | select list that scrolls |
/// | `voices` | whole-number, 1 to 16, not named | select list of numbers |
/// | `tall` | logarithmic, 20 to 20 000 Hz | vertical fader |
/// | `wide` | linear, 0 to 1 | horizontal fader |
/// | `count` | whole-number, 0 to 1000 | number |
/// | `tempo` | linear, 20 to 300 BPM | number |
///
/// Outputs `uni` (unipolar) and `bi` (bipolar) both write `level`. The
/// light `lit` shows `on`, modulated, as of the last frame of the block.
/// The meter reads `uni`.
pub static PANEL: ModuleDescriptor = ModuleDescriptor {
    id: "test.panel",
    version: 1,
    name: "Test Panel",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Every panel widget and parameter mapping, for tests.",
    inputs: &[],
    outputs: &[output("uni", Polarity::Unipolar), output("bi", Polarity::Bipolar)],
    params: &[
        param("level", 0.0, 1.0, 0.0, ""),
        param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic(),
        param("steps", 0.0, 10.0, 0.0, "").integer(),
        param("glide", 0.0, 1.0, 0.0, "").smooth(0.05),
        param("on", 0.0, 1.0, 0.0, "").integer(),
        param("choice", 0.0, 2.0, 0.0, "").integer().choices(&["a", "b", "c"]),
        param("gate", 0.0, 1.0, 0.0, "").integer(),
        param("mode", 0.0, 1.0, 0.0, "").integer(),
        param("held", 0.0, 1.0, 0.0, "").integer().transient(),
        param("long", 0.0, 15.0, 0.0, "").integer().choices(&[
            "Alpha",
            "Bravo",
            "Charlie",
            "Delta",
            "Echo",
            "Foxtrot",
            "Golf",
            "Hotel",
            "India",
            "Juliet",
            "Kilo",
            "Lima",
            "Mike",
            "November",
            "Oscar",
            "Papa",
        ]),
        param("copies", 1.0, 16.0, 1.0, "voices").integer(),
        param("pad_x", 0.0, 1.0, 0.5, ""),
        param("pad_y", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic(),
        param("span_low", -10.0, 10.0, 0.0, "")
            .ranges(math::WIDE_RANGES, math::DEFAULT_RANGE)
            .signed(),
        param("span_high", -10.0, 10.0, 1.0, "")
            .ranges(math::WIDE_RANGES, math::DEFAULT_RANGE)
            .signed(),
        param("tall_low", 0.0, 1.0, 0.25, ""),
        param("tall_high", 0.0, 1.0, 0.75, ""),
        param("tall", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic(),
        param("wide", 0.0, 1.0, 0.5, ""),
        param("count", 0.0, 1000.0, 7.0, "").integer(),
        param("tempo", 20.0, 300.0, 120.0, "BPM"),
        param("joined", 0.0, 2.0, 0.0, "").integer().choices(&["x", "y", "z"]),
    ],
    role: ModuleRole::Dsp(|config| {
        let glide = &PANEL.params[GLIDE];
        Box::new(TestPanel {
            params: [0.0; 22],
            lit: 0.0,
            glide: Smoothed::new(glide.default, config.sample_rate, glide.options.smooth_seconds),
        })
    }),
    panel: Panel::new(
        27,
        25,
        &[
            Widget::knob(0, 0, "level"),
            Widget::knob(3, 0, "cutoff"),
            Widget::knob(6, 0, "steps"),
            Widget::knob(9, 0, "glide"),
            Widget::meter(15, 0, "uni"),
            Widget::toggle(0, 3, "on"),
            Widget::select(3, 3, "choice"),
            Widget::light(9, 3, "lit"),
            Widget::button(9, 11, "gate", "held", "mode"),
            Widget::scope(0, 10, "bi"),
            Widget::level_history(18, 0, "uni"),
            Widget::spectrum(18, 7, "bi"),
            Widget::xy_scope(18, 12, "bi", "uni"),
            Widget::select(9, 8, "long"),
            Widget::select(20, 18, "copies"),
            Widget::fader(15, 7, "tall"),
            Widget::fader_horizontal(9, 14, "wide"),
            Widget::number(0, 17, "count"),
            Widget::number(5, 17, "tempo"),
            Widget::xy_pad(13, 18, "pad_x", "pad_y", "Position"),
            Widget::range(0, 20, "span_low", "span_high", "Span"),
            Widget::range_vertical(10, 17, "tall_low", "tall_high", "Tall"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "lit",
        label: "Lit",
        description: "Shows `on`, modulated, as of the last frame of the block.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

struct TestPanel {
    params: [f32; 22],
    /// `on` at the last frame of the last block, for the light.
    lit: f32,
    /// The smoothed parameter, which no output shows.
    glide: Smoothed,
}

impl Module for TestPanel {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let level = io.modulated(LEVEL);
        self.lit = io
            .modulated(ON)
            .and_then(|samples| samples.last().copied())
            .unwrap_or(self.params[ON]);
        let ([], [uni, bi]) = io.split::<0, 2>();
        for (i, (u, b)) in uni.iter_mut().zip(bi.iter_mut()).enumerate() {
            self.glide.tick();
            let value = level.map_or(self.params[LEVEL], |samples| samples[i]);
            *u = value;
            *b = value;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if let Some(slot) = self.params.get_mut(index) {
            *slot = value;
        }
        if index == GLIDE {
            self.glide.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == GLIDE { self.glide.gliding() } else { None }
    }

    fn reset(&mut self) {
        self.glide.reset(self.glide.target());
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.lit;
    }
}

/// `test.readout`: one readout of each display format, and a meter on a value
/// with a range around zero. Each display value shows the parameter of its
/// name, so a test sets what it reads.
pub static READOUT: ModuleDescriptor = ModuleDescriptor {
    id: "test.readout",
    version: 1,
    name: "Test Readout",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "A readout of each format and a meter on a display value, for tests.",
    inputs: &[],
    outputs: &[],
    params: &[
        param("count", 0.0, 100.0, 7.0, "").integer(),
        param("pitch", -1.0, 1.0, 0.09, "").signed(),
        param("input", 0.0, 2.0, 1.0, "").integer(),
        param("cents", -50.0, 50.0, 12.5, "cents").signed(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(TestReadout { values: [0.0; 4] })),
    panel: Panel::new(
        12,
        9,
        &[
            Widget::readout(0, 0, 3, "count"),
            Widget::readout(3, 0, 6, "cents"),
            Widget::readout(0, 3, 6, "pitch"),
            Widget::readout(0, 6, 6, "input"),
            Widget::meter(9, 0, "cents"),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "count",
            label: "Count",
            description: "A plain number.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 100.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        DisplaySpec {
            name: "pitch",
            label: "Pitch",
            description: "A note name with cents.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: -1.0,
                max: 1.0,
                unit: "",
                format: DisplayFormat::Note,
            },
            text: None,
        },
        DisplaySpec {
            name: "input",
            label: "Input",
            description: "A choice name.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 2.0,
                unit: "",
                format: DisplayFormat::Choices(&["First", "Second", "Third"]),
            },
            text: None,
        },
        DisplaySpec {
            name: "cents",
            label: "Cents",
            description: "A value that runs below and above zero, with a unit.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: -50.0,
                max: 50.0,
                unit: "cents",
                format: DisplayFormat::Number { decimals: 1 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// Index of `cutoff` in [`SHAPE`].
const SHAPE_CUTOFF: usize = param_index!(SHAPE, "cutoff");
/// Index of `steps` in [`SHAPE`].
const SHAPE_STEPS: usize = param_index!(SHAPE, "steps");
/// Index of `choice` in [`SHAPE`].
const SHAPE_CHOICE: usize = param_index!(SHAPE, "choice");
/// Index of `level` in [`SHAPE`].
const SHAPE_LEVEL: usize = param_index!(SHAPE, "level");

/// `test.shape`: a read-only shape preview of one parameter of each mapping.
/// Each quarter of the shape, from the left, is flat at one of them:
/// `cutoff` over 20 000 Hz, `steps` over 10, `choice` over 2, and `level`.
/// So a test reads what value the shape was drawn from. `choice` has no
/// control on the tile. The output is silent.
pub static SHAPE: ModuleDescriptor = ModuleDescriptor {
    id: "test.shape",
    version: 1,
    name: "Test Shape",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "A shape preview of one parameter of each mapping, for tests.",
    inputs: &[],
    outputs: &[output("out", Polarity::Unipolar)],
    params: &[
        param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic(),
        param("steps", 0.0, 10.0, 2.0, "").integer(),
        param("choice", 0.0, 2.0, 0.0, "").integer().choices(&["a", "b", "c"]),
        param("level", 0.0, 1.0, 0.5, ""),
    ],
    role: ModuleRole::Dsp(|_| Box::new(TestShape)),
    panel: Panel::new(
        12,
        9,
        &[
            Widget::shape(0, 0, 12, "out", "Shape", shape_sample),
            Widget::knob(0, 6, "cutoff"),
            Widget::knob(3, 6, "steps"),
            Widget::knob(6, 6, "level"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The shape of [`SHAPE`].
fn shape_sample(params: &[f32], x: f32, _sample_rate: f32) -> f32 {
    match x {
        x if x < 0.25 => params[SHAPE_CUTOFF] / 20_000.0,
        x if x < 0.5 => params[SHAPE_STEPS] / 10.0,
        x if x < 0.75 => params[SHAPE_CHOICE] / 2.0,
        _ => params[SHAPE_LEVEL],
    }
}

/// [`SHAPE`]'s module: nothing to play.
struct TestShape;

impl Module for TestShape {
    fn process(&mut self, _ctx: &ProcessContext<'_>, _io: &mut PortIo<'_>) {}
}

struct TestReadout {
    values: [f32; 4],
}

impl Module for TestReadout {
    fn process(&mut self, _ctx: &ProcessContext<'_>, _io: &mut PortIo<'_>) {}

    fn set_param(&mut self, index: usize, value: f32) {
        if let Some(slot) = self.values.get_mut(index) {
            *slot = value;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values.copy_from_slice(&self.values);
    }
}

/// Writes its only parameter, or that parameter's modulated buffer, to `out`.
/// A parameter with a smooth time glides to a new value, as a built-in does.
struct Mirror {
    value: f32,
    glide: Option<Smoothed>,
}

impl Module for Mirror {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let samples = io.modulated(0);
        let ([], [out]) = io.split::<0, 1>();
        for (i, sample) in out.iter_mut().enumerate() {
            let base = self.glide.as_mut().map_or(self.value, Smoothed::tick);
            *sample = samples.map_or(base, |values| values[i]);
        }
    }

    fn set_param(&mut self, _index: usize, value: f32) {
        self.value = value;
        if let Some(glide) = self.glide.as_mut() {
            glide.set_target(value);
        }
    }

    fn param_glide(&self, _index: usize) -> Option<f32> {
        self.glide.as_ref().and_then(Smoothed::gliding)
    }

    fn reset(&mut self) {
        if let Some(glide) = self.glide.as_mut() {
            glide.reset(glide.target());
        }
    }
}

/// A mirror of the only parameter of `descriptor`.
fn mirror(descriptor: &ModuleDescriptor, config: &ModuleConfig) -> Box<dyn Module> {
    let spec = &descriptor.params[0];
    let seconds = spec.options.smooth_seconds;
    Box::new(Mirror {
        value: spec.default,
        glide: (seconds > 0.0).then(|| Smoothed::new(spec.default, config.sample_rate, seconds)),
    })
}

macro_rules! mirror_module {
    ($(#[$doc:meta])* $name:ident, $id:literal, $param:expr) => {
        $(#[$doc])*
        pub static $name: ModuleDescriptor = ModuleDescriptor {
            id: $id,
            version: 1,
            name: $id,
            category: "Test",
            family: kudelma_core::Family::Interface,
            description: "Writes its parameter, or the modulated buffer.",
            inputs: &[],
            outputs: &[PortSpec {
                name: "out",
                label: "Out",
                signal: SignalType::Modulation,
                description: "The parameter, or its modulated value.",
                default: PortDefault::Value(0.0),
                range: kudelma_core::PortRange::Signal,
                channels: Channels::PerChannel,
            }],
            params: &[$param],
            role: ModuleRole::Dsp(|config| mirror(&$name, config)),
            panel: Panel::EMPTY,
            displays: &[],
            data: &[],
            roles: &[],
        };
    };
}

mirror_module!(
    /// `test.linear`: mirrors `level`, linear from 0 to 1.
    LINEAR,
    "test.linear",
    param("level", 0.0, 1.0, 0.0, "")
);
mirror_module!(
    /// `test.log`: mirrors `cutoff`, logarithmic from 20 to 20 000 Hz.
    LOG,
    "test.log",
    param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic()
);
mirror_module!(
    /// `test.steps`: mirrors `steps`, whole-number from 0 to 10.
    STEPS,
    "test.steps",
    param("steps", 0.0, 10.0, 0.0, "").integer()
);
mirror_module!(
    /// `test.smooth`: mirrors `level`, linear from 0 to 1, smoothed over
    /// 50 ms.
    SMOOTH,
    "test.smooth",
    param("level", 0.0, 1.0, 0.0, "").smooth(0.05)
);

#[cfg(test)]
mod tests;

/// `test.data`: reads the audio in its data slots.
///
/// | Slot | Holds |
/// |---|---|
/// | `audio` | mono or stereo audio, up to 2 seconds |
/// | `table` | mono frames of 4 samples |
/// | `scratch` | mono audio, up to 1 second, never saved |
///
/// `position`, from 0 to 1, picks a frame, and `out` is the sum of that frame
/// in each slot. A copy on the right channel reads the audio's right channel.
/// A slot at its default adds silence. Its wavetable is [`WAVETABLE`].
pub static DATA: ModuleDescriptor = ModuleDescriptor {
    id: "test.data",
    version: 1,
    name: "Test Data",
    category: "Test",
    family: kudelma_core::Family::Sources,
    description: "Reads its data slots, for tests.",
    inputs: &[PortSpec {
        name: "position",
        label: "Position",
        description: "Where in the audio to read, from 0 to 1.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        description: "The audio at the position.",
        signal: SignalType::Audio,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(DataReader)),
    panel: Panel::EMPTY,
    displays: &[],
    data: &[
        buffer_slot("audio", 2, 2.0, None, true),
        buffer_slot("table", 1, 2.0, Some(4), true),
        buffer_slot("scratch", 1, 1.0, None, false),
    ],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// A buffer slot of [`DATA`].
const fn buffer_slot(
    name: &'static str,
    channels: usize,
    max_seconds: f32,
    frame_length: Option<u32>,
    saved: bool,
) -> DataSlotSpec {
    DataSlotSpec {
        name,
        label: name,
        description: "Audio for a test.",
        kind: DataKind::Buffer(BufferSpec {
            channels,
            max_seconds,
            frame_length,
            wavetable: false,
            files: true,
        }),
        saved,
        default: DataDefault::Empty,
        shown_when: None,
    }
}

/// The module behind [`DATA`]. It has no state, so every copy is alike.
#[derive(Debug, Clone)]
struct DataReader;

impl DataReader {
    const POSITION_IN: usize = input_index!(DATA, "position");
    const OUT: usize = output_index!(DATA, "out");
    const SLOTS: [usize; 3] = [
        data_index!(DATA, "audio"),
        data_index!(DATA, "table"),
        data_index!(DATA, "scratch"),
    ];
}

impl Module for DataReader {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        for frame in 0..io.frames() {
            let position = io.input(Self::POSITION_IN)[frame].clamp(0.0, 1.0);
            let mut sum = 0.0;
            for slot in Self::SLOTS {
                if let Some(buffer) = io.buffer(slot) {
                    let samples = buffer.channel(ctx.channel());
                    // The last sample is at position 1.
                    let last = samples.len() - 1;
                    sum += samples[(position * last as f32).round() as usize];
                }
            }
            io.output(Self::OUT)[frame] = sum;
        }
    }
}

/// One second of a 440 Hz tone at 0.5 plus seeded uniform noise with a peak
/// of 0.001, at `sample_rate`, with `channels` channels (1 or 2), each with
/// its own noise: the audio the shared module tests give a module with an
/// audio slot (buffer-reader.md, rule 22).
pub fn test_buffer(sample_rate: f32, channels: usize) -> kudelma_core::Buffer {
    let frames = sample_rate as usize;
    let channel = |seed: u32| {
        let mut rng = kudelma_dsp::random::Rng::new(seed);
        (0..frames)
            .map(|k| {
                let phase = 2.0 * std::f64::consts::PI * 440.0 * k as f64 / f64::from(sample_rate);
                (0.5 * phase.sin()) as f32 + 0.001 * (2.0 * rng.draw() - 1.0)
            })
            .collect::<Vec<f32>>()
    };
    let audio = (0..channels.clamp(1, 2)).map(|c| channel(7 + c as u32)).collect();
    kudelma_core::Buffer::new(audio, sample_rate)
}
