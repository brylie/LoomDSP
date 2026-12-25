//! `core.logic.to-bits` and `core.logic.from-bits` (MT-LOGIC-09): a number
//! as one gate per bit, and back. Spec: `docs/design/control-modules.md`,
//! Number to Bits and Bits to Number.

use kudelma_core::signal::{GateReader, trigger};
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, LampCells, LampLit,
    LampWords, LampsDraw, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, param_index,
};

/// The most bits either module uses.
const MOST_BITS: usize = 8;

/// The `bits` parameter both modules have, with its description.
const fn bits_param(description: &'static str) -> ParamSpec {
    ParamSpec {
        name: "bits",
        label: "Bits",
        description,
        min: 1.0,
        max: MOST_BITS as f32,
        default: MOST_BITS as f32,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
}

/// A bit count from a value of the `bits` parameter.
fn bits_from(value: f32) -> u32 {
    value.round().clamp(1.0, MOST_BITS as f32) as u32
}

/// One bit port: a gate output of Number to Bits, or a gate input of Bits to
/// Number, whose stereo sides downmix.
const fn bit_port(name: &'static str, label: &'static str, channels: Channels) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description: "One bit: bit 1 is the lowest.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels,
    }
}

/// The `code` display both modules have: the code now, whose bits are the
/// lamps' mask.
const CODE: [DisplaySpec; 1] = [DisplaySpec {
    name: "code",
    label: "Code",
    description: "The code now, from 0 to 2 to the power of the bits, less 1: bit 1 adds 1, bit 2 adds 2, and so on.",
    kind: DisplayKind::Level,
    range: DisplayRange {
        min: 0.0,
        max: ((1u32 << MOST_BITS) - 1) as f32,
        unit: "",
        format: DisplayFormat::Number { decimals: 0 },
    },
    text: None,
}];

/// The lamp column beside the bit ports, the `outputs` or the inputs: a
/// cell lit for each bit that is high (module-faces.md, The lamp column).
/// Its place comes from the ports, so it declares no size on the panel.
const fn bits_face(outputs: bool) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Lamps,
        handles: &[],
        reads: &["code"],
        mode: None,
        draws: FaceDraw::Lamps(LampsDraw {
            outputs,
            first: 0,
            cells: LampCells::Count("bits"),
            lit: LampLit::Mask("code"),
            fade: None,
            noun: "bits",
            words: LampWords::Code,
            off: None,
            names: false,
        }),
    }
}

/// Number to Bits' lamps, beside its outputs.
static TO_BITS_FACE: FaceSpec = bits_face(true);

/// Bits to Number's lamps, beside its inputs.
static FROM_BITS_FACE: FaceSpec = bits_face(false);

/// The eight bit ports, in order.
macro_rules! bit_ports {
    ($channels:expr) => {
        &[
            bit_port("bit1", "Bit 1", $channels),
            bit_port("bit2", "Bit 2", $channels),
            bit_port("bit3", "Bit 3", $channels),
            bit_port("bit4", "Bit 4", $channels),
            bit_port("bit5", "Bit 5", $channels),
            bit_port("bit6", "Bit 6", $channels),
            bit_port("bit7", "Bit 7", $channels),
            bit_port("bit8", "Bit 8", $channels),
        ]
    };
}

/// `core.logic.to-bits`: a number from 0 to 1 as one gate per bit.
pub static TO_BITS: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.to-bits",
    version: 1,
    name: "Number to Bits",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "Turns a number from 0 to 1 into one gate per bit: the code is the number times 2 to the power of the bits, rounded down.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The number, 0 to 1. A Counter's phase or any \"which one of N\" value counts in binary here.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::Downmix,
    }],
    outputs: bit_ports!(Channels::PerChannel),
    params: &[bits_param(
        "How many bits are in use, from 1 to 8. Bits past this stay low.",
    )],
    role: ModuleRole::Dsp(|_| Box::new(ToBits::new())),
    // The lamps stand beside the bits, and the code reads under the number
    // of bits, below the In jack.
    panel: Panel::new(
        3,
        6,
        &[
            Widget::face(0, 0, 0, 0, &TO_BITS_FACE),
            Widget::number(0, 0, "bits").wide(3),
            Widget::readout(0, 3, 3, "code"),
        ],
    )
    .beside_ports(),
    displays: &CODE,
    data: &[],
    roles: &[],
};

/// State for `core.logic.to-bits`: the last finite input, clamped, held
/// through an input that is not finite and quantised at the current `bits`.
#[derive(Clone)]
pub(crate) struct ToBits {
    bits: u32,
    value: f32,
    /// The last frame's code, for the `code` display.
    code: u32,
}

impl ToBits {
    pub(crate) const BITS: usize = param_index!(TO_BITS, "bits");

    /// Eight bits, all low.
    fn new() -> Self {
        Self {
            bits: MOST_BITS as u32,
            value: 0.0,
            code: 0,
        }
    }
}

impl Module for ToBits {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let bits_mod = io.param(Self::BITS);
        let ([input], mut outputs) = io.split::<1, MOST_BITS>();
        for i in 0..input.len() {
            let bits = bits_mod.map_or(i, self.bits, bits_from);
            // A value that is not finite holds the last one, which is
            // quantised again at the bits in use now.
            if input[i].is_finite() {
                self.value = input[i].clamp(0.0, 1.0);
            }
            let top = (1u32 << bits) - 1;
            let code = ((self.value * (1u32 << bits) as f32).floor() as u32).min(top);
            for (bit, output) in outputs.iter_mut().enumerate() {
                output[i] = trigger(code >> bit & 1 == 1);
            }
            self.code = code;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.code as f32;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::BITS {
            self.bits = bits_from(value);
        }
    }

    /// All bits low.
    fn reset(&mut self) {
        self.value = 0.0;
        self.code = 0;
    }
}

/// `core.logic.from-bits`: one gate per bit as a number from 0 to 1.
pub static FROM_BITS: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.from-bits",
    version: 1,
    name: "Bits to Number",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "Turns one gate per bit into a number from 0 to 1: the code of the high bits, divided by 2 to the power of the bits.",
    inputs: bit_ports!(Channels::Downmix),
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The number, 0 to 1. With every bit high it reads 1 minus one step, never 1.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }],
    params: &[bits_param(
        "How many bits are in use, from 1 to 8. Bits past this are ignored.",
    )],
    role: ModuleRole::Dsp(|_| Box::new(FromBits::new())),
    // The lamps stand beside the bits, inside their jacks.
    panel: Panel::new(
        3,
        6,
        &[
            Widget::face(0, 0, 0, 0, &FROM_BITS_FACE),
            Widget::number(0, 0, "bits").wide(3),
            Widget::readout(0, 3, 3, "code"),
        ],
    ),
    displays: &CODE,
    data: &[],
    roles: &[],
};

/// State for `core.logic.from-bits`: each bit input's gate, read with
/// hysteresis (ADR-0068).
#[derive(Clone)]
pub(crate) struct FromBits {
    bits: u32,
    gates: [GateReader; MOST_BITS],
    /// The last frame's code, for the `code` display.
    code: u32,
}

impl FromBits {
    pub(crate) const BITS: usize = param_index!(FROM_BITS, "bits");

    /// Eight bits, all low.
    fn new() -> Self {
        Self {
            bits: MOST_BITS as u32,
            gates: [GateReader::new(); MOST_BITS],
            code: 0,
        }
    }
}

impl Module for FromBits {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let bits_mod = io.param(Self::BITS);
        let (inputs, [out]) = io.split::<MOST_BITS, 1>();
        for i in 0..out.len() {
            let bits = bits_mod.map_or(i, self.bits, bits_from);
            let mut code = 0u32;
            // Every gate reads every frame, so a change of `bits` never looks
            // like an edge.
            for (bit, (gate, input)) in self.gates.iter_mut().zip(&inputs).enumerate() {
                if gate.read(input[i]) && (bit as u32) < bits {
                    code |= 1 << bit;
                }
            }
            out[i] = code as f32 / (1u32 << bits) as f32;
            self.code = code;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.code as f32;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::BITS {
            self.bits = bits_from(value);
        }
    }

    /// All bits low.
    fn reset(&mut self) {
        self.gates = [GateReader::new(); MOST_BITS];
        self.code = 0;
    }
}
