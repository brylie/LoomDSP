//! Shift Register (MT-LOGIC-06): gates or values passed down a chain of
//! stages on each trigger, looped with a chance of change or fed from an input
//! (docs/design/logic-and-gate-tools.md, Shift Register).

use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::signal::{EdgeDetector, GateReader, trigger};
use kudelma_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, output_index, param_index,
};
use kudelma_dsp::random::Rng;

/// How many stages the chain holds: the longest loop.
pub(crate) const STAGES: usize = 16;

/// How many stages have an output and a bit in `stepped`.
pub(crate) const OUTPUTS: usize = 8;

/// A gate input of Shift Register.
const fn gate_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }
}

/// One stage's output port.
const fn stage_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Modulation,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// The first eight stages as one readout: the bits in Gates mode, stage 1
/// first, and the stepped value in Values mode.
fn stages_text(read: &kudelma_core::PanelRead<'_>) -> String {
    let stepped = read.displays.first().copied().unwrap_or(0.0);
    let values = read.params.get(ShiftRegister::MODE).is_some_and(|&mode| mode >= 0.5);
    if values {
        return format!("{stepped:.3}");
    }
    let bits = (stepped * 256.0).round().clamp(0.0, 255.0) as u32;
    let bit = |k: u32| if bits & (0x80 >> k) != 0 { '1' } else { '0' };
    let (high, low): (String, String) = ((0..4).map(bit).collect(), (4..8).map(bit).collect());
    format!("{high} {low}")
}

/// `core.logic.shift-register`: a chain of 16 stages, shifted on each trigger.
pub static SHIFT_REGISTER: ModuleDescriptor = ModuleDescriptor {
    id: "core.logic.shift-register",
    version: 1,
    name: "Shift Register",
    category: "Logic",
    family: kudelma_core::Family::LogicAndMath,
    description: "Passes gates or values down a chain of stages on each trigger, and adds the first eight into a stepped value. In a loop the last stage feeds the first, and Change sets the chance that it changes on the way round.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Modulation,
            description: "When Source is Input, the value stage 1 takes on each trigger: read as a gate in Gates mode. Not used when Source is Loop.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        gate_input("trigger", "Trigger", "Each rising edge moves every stage one step down the chain."),
        gate_input(
            "reset",
            "Reset",
            "A rising edge fills the stages again, from the seed, or with the input in Input mode, and restarts the random sequence. With no cable, the transport's return to bar 1 resets it.",
        )
        .with_default(PortDefault::TransportReset),
    ],
    outputs: &[
        stage_output("out1", "Out 1", "Stage 1, the newest."),
        stage_output("out2", "Out 2", "Stage 2."),
        stage_output("out3", "Out 3", "Stage 3."),
        stage_output("out4", "Out 4", "Stage 4."),
        stage_output("out5", "Out 5", "Stage 5."),
        stage_output("out6", "Out 6", "Stage 6."),
        stage_output("out7", "Out 7", "Stage 7."),
        stage_output("out8", "Out 8", "Stage 8."),
        stage_output(
            "stepped",
            "Stepped",
            "Stages 1 to 8 as one value, stage 1 the largest part: in Gates mode, the eight stages read as a binary number from 0 to 255/256.",
        ),
    ],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Gates: each stage is high or low. Values: each stage holds a value.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Gates", "Values"]),
        ParamSpec {
            name: "source",
            label: "Source",
            description: "Loop: stage 1 takes the last stage of the loop, which may change on the way. Input: stage 1 takes the input.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Loop", "Input"]),
        ParamSpec {
            name: "length",
            label: "Length",
            description: "How many stages the loop has. Its last stage feeds stage 1 when Source is Loop.",
            min: 1.0,
            max: STAGES as f32,
            default: 8.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "change",
            label: "Change",
            description: "The chance that the stage coming round the loop changes: it flips in Gates mode, and takes a new random value in Values mode. 0 gives a fixed loop.",
            min: 0.0,
            max: 1.0,
            // 10%, so a new loop changes slowly, which is what it is for.
            default: 0.1,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .shown_when("source", &[0]),
        seed_param("Picks the starting stages and the changes. The same seed gives the same pattern."),
    ],
    role: ModuleRole::Dsp(|_| Box::new(ShiftRegister::new())),
    panel: Panel::new(17, 7, &[
            Widget::readout_text(0, 0, 14, "stages", stages_text).high(3),
            // Beside the readout and not in Source's row, so Source stays
            // under the pointer when a click on it hides Change
            // (logic-and-gate-tools.md, Shift Register).
            Widget::knob(14, 0, "change"),
            Widget::two_way(0, 4, "mode"),
            Widget::two_way(7, 4, "source"),
            Widget::number(14, 4, "length").wide(3),
        ]).beside_ports(),
    displays: &[DisplaySpec {
        name: "stages",
        label: "Stages",
        description: "Stages 1 to 8: as bits, stage 1 first, in Gates mode, and as the stepped value in Values mode.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: Some(stages_text),
    }],
    data: &[],
    roles: &[],
};

/// Shift Register's streams: one lane, its draws.
pub(crate) const SHIFT_REGISTER_STREAMS: Streams = Streams::of(&SHIFT_REGISTER, 1);

/// State for `core.logic.shift-register`. A stage holds a value; in Gates
/// mode it is 1 or 0, and a value from Values mode reads as high from 0.5.
#[derive(Clone)]
struct ShiftRegister {
    stages: [f32; STAGES],
    values: bool,
    input: bool,
    length: f32,
    change: f32,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the stream last started from: the modulated seed while an
    /// assignment is active, otherwise the base.
    active: u32,
    /// The stereo channel the stream last started for. `None` after a
    /// state copy, until the copy runs and learns its own channel.
    channel: Option<usize>,
    rng: Rng,
    /// The stages were just filled from the seed: at the start, on a reset,
    /// or for a new seed. In Input mode the next frame fills them with the
    /// input's value instead.
    refilled: bool,
    trigger: EdgeDetector,
    reset_in: EdgeDetector,
    /// Reads `in` as a gate in Gates mode (ADR-0068).
    gate: GateReader,
}

impl ShiftRegister {
    const MODE: usize = param_index!(SHIFT_REGISTER, "mode");
    const SOURCE: usize = param_index!(SHIFT_REGISTER, "source");
    const LENGTH: usize = param_index!(SHIFT_REGISTER, "length");
    const CHANGE: usize = param_index!(SHIFT_REGISTER, "change");
    const SEED: usize = param_index!(SHIFT_REGISTER, "seed");
    const STEPPED: usize = output_index!(SHIFT_REGISTER, "stepped");

    /// At the default settings, with the stages filled from seed 1.
    fn new() -> Self {
        let params = SHIFT_REGISTER.params;
        let mut register = Self {
            stages: [0.0; STAGES],
            values: false,
            input: false,
            length: params[Self::LENGTH].default,
            change: params[Self::CHANGE].default,
            seed: 1,
            active: 1,
            channel: Some(0),
            rng: SHIFT_REGISTER_STREAMS.rng(1, 0, 0),
            refilled: false,
            trigger: EdgeDetector::new(),
            reset_in: EdgeDetector::new(),
            gate: GateReader::new(),
        };
        register.restart(false);
        register
    }

    /// Starts the stream again from the active seed and fills every stage
    /// from it: high or low with even odds in Gates mode, a value from 0 to
    /// 1 in Values mode.
    fn restart(&mut self, values: bool) {
        // A copy that refills before it runs (a reset, or a new seed) is no
        // longer a copy: it refills again for its own channel when it runs,
        // as a fresh module does.
        let channel = *self.channel.get_or_insert(0);
        self.rng = SHIFT_REGISTER_STREAMS.rng(self.active, channel, 0);
        for stage in &mut self.stages {
            let draw = self.rng.draw();
            *stage = if values { draw } else { gate_value(draw >= 0.5) };
        }
        self.refilled = true;
    }

    /// The loop's length as a whole number of stages, 1 to [`STAGES`].
    fn length(value: f32) -> usize {
        // A cast from a float holds at the ends, and NaN gives 0.
        (value.round() as usize).clamp(1, STAGES)
    }

    /// Moves every stage one step down the chain, with `first` into stage 1.
    fn shift(&mut self, first: f32) {
        self.stages.copy_within(0..STAGES - 1, 1);
        self.stages[0] = first;
    }

    /// The value stage 1 takes from the loop: the loop's last stage, changed
    /// with a chance of `change`. One draw decides every trigger, so the
    /// stream moves with the triggers and not with the knob.
    fn round_the_loop(&mut self, values: bool, length: usize, change: f32) -> f32 {
        let last = self.stages[length - 1];
        if self.rng.draw() >= change {
            return last;
        }
        if values {
            self.rng.draw()
        } else {
            gate_value(!is_high(last))
        }
    }

    /// What a stage outputs in the mode: 1 or 0 in Gates mode, its value in
    /// Values mode.
    fn output(&self, stage: usize, values: bool) -> f32 {
        let value = self.stages[stage];
        if values { value } else { gate_value(is_high(value)) }
    }
}

/// 1 for high, 0 for low.
fn gate_value(high: bool) -> f32 {
    trigger(high)
}

/// A stage's value read as a gate: high from 0.5.
fn is_high(value: f32) -> bool {
    value >= 0.5
}

impl Module for ShiftRegister {
    /// Takes the running state of another instance, stages included. Its
    /// stream starts again from the seed for its own channel when it first
    /// runs and learns that channel (stereo spec, rule 27).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        self.channel = None;
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode, source) = (io.param(Self::MODE), io.param(Self::SOURCE));
        let (length, change, seed) = (io.param(Self::LENGTH), io.param(Self::CHANGE), io.param(Self::SEED));
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != Some(channel) {
            // A copy keeps its stages and only starts its stream for its
            // channel. A fresh module on another channel fills its stages
            // from that channel's stream.
            let copied = self.channel.is_none();
            self.channel = Some(channel);
            if copied {
                self.rng = SHIFT_REGISTER_STREAMS.rng(self.active, channel, 0);
            } else {
                self.restart(mode.map_or(0, self.values, |v| v >= 0.5));
            }
        }
        let ([input, trigger, reset], mut outs) = io.split::<3, { OUTPUTS + 1 }>();
        for i in 0..trigger.len() {
            let values = mode.map_or(i, self.values, |v| v >= 0.5);
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.active = next;
                self.restart(values);
            }
            // The gate reader keeps up with the input on every frame, so
            // its thresholds hold across a change of mode.
            let gate = self.gate.read(input[i]);
            // A reset comes before a trigger on the same frame, so the trigger
            // shifts the new stages.
            if self.reset_in.rising(reset[i]) {
                self.restart(values);
            }
            let from_input = source.map_or(i, self.input, |v| v >= 0.5);
            if std::mem::take(&mut self.refilled) && from_input {
                // In Input mode the stages are a delay line of the input,
                // so they start with what the input gives, not seeded values.
                let fill = if values { input[i] } else { gate_value(gate) };
                self.stages = [fill; STAGES];
            }
            if self.trigger.rising(trigger[i]) {
                let first = if from_input {
                    if values { input[i] } else { gate_value(gate) }
                } else {
                    let length = Self::length(length.at_or(i, self.length));
                    let change = change.at_or(i, self.change).clamp(0.0, 1.0);
                    self.round_the_loop(values, length, change)
                };
                self.shift(first);
            }
            let mut stepped = 0.0;
            let mut weight = 0.5;
            for (stage, out) in outs.iter_mut().take(OUTPUTS).enumerate() {
                let value = self.output(stage, values);
                out[i] = value;
                stepped += weight * value;
                weight *= 0.5;
            }
            outs[Self::STEPPED][i] = stepped;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = (0..OUTPUTS)
            .map(|stage| self.output(stage, self.values) * 0.5_f32.powi(stage as i32 + 1))
            .sum();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.values = value >= 0.5,
            Self::SOURCE => self.input = value >= 0.5,
            Self::LENGTH => self.length = value,
            Self::CHANGE => self.change = value,
            // The stages refill on the next frame, where `process` reads
            // the mode in use, which an assignment may move.
            Self::SEED => self.seed = seed_from(value),
            _ => {}
        }
    }

    /// The stages filled again from the seed, and the inputs' edges forgotten
    /// (live patching spec, rule 7).
    fn reset(&mut self) {
        self.trigger.reset();
        self.reset_in.reset();
        self.gate.reset();
        self.restart(self.values);
    }
}

#[cfg(test)]
mod tests;
