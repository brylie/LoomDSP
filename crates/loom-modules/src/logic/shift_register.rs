//! Shift Register (MT-LOGIC-06): gates or values passed down a chain of
//! stages on each clock, looped with a chance of change or fed from an input
//! (docs/design/logic-and-gate-tools.md, Shift Register).

use crate::rand::{seed_from, seed_param, stream};
use loom_core::signal::{EdgeDetector, GateReader, trigger};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_dsp::random::Rng;

/// How many stages the chain holds: the longest loop.
pub(crate) const STAGES: usize = 16;

/// How many stages have an output, a light, and a bit in `stepped`.
pub(crate) const OUTPUTS: usize = 8;

/// The stream number of Shift Register's draws. Numbers 0 to 3 are Random's,
/// Chance's, and Selector's, and 64 Voice spread's (`rand.rs`, stream list).
const STREAM: u32 = 8;

/// A gate input of Shift Register.
const fn gate_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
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
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// One stage's light.
const fn stage_light(name: &'static str, label: &'static str) -> DisplaySpec {
    DisplaySpec {
        name,
        label,
        description: "Lit while this stage is high, and as bright as its value in Values mode.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }
}

/// `loom.logic.shift-register`: a chain of 16 stages, shifted on each clock.
pub static SHIFT_REGISTER: ModuleDescriptor = ModuleDescriptor {
    id: "loom.logic.shift-register",
    version: 1,
    name: "Shift Register",
    category: "Logic",
    family: loom_core::Family::TimeAndRhythm,
    description: "Passes gates or values down a chain of stages on each clock. In a loop, the last stage feeds the first, and Change sets the chance that it changes on the way round. The first eight stages also make a stepped value.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Modulation,
            description: "In Input mode, the value stage 1 takes on each clock: read as a gate in Gates mode. Not used in Loop mode.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        gate_input("clock", "Clock", "Each rising edge moves every stage one step down the chain."),
        gate_input(
            "reset",
            "Reset",
            "A rising edge fills the stages again from the seed and restarts the random sequence.",
        ),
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
            description: "How many stages the loop has. Its last stage feeds stage 1 in Loop mode.",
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
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .shown_when("source", &[0]),
        seed_param("Picks the starting stages and the changes. The same seed gives the same pattern."),
    ],
    role: ModuleRole::Dsp(|_| Box::new(ShiftRegister::new())),
    panel: Panel::new(
        12,
        9,
        &[
            Widget::select(0, 0, "mode"),
            Widget::select(6, 0, "source"),
            Widget::number(0, 2, "length"),
            Widget::knob(6, 2, "change"),
            Widget::light(0, 5, "stage1"),
            Widget::light(3, 5, "stage2"),
            Widget::light(6, 5, "stage3"),
            Widget::light(9, 5, "stage4"),
            Widget::light(0, 7, "stage5"),
            Widget::light(3, 7, "stage6"),
            Widget::light(6, 7, "stage7"),
            Widget::light(9, 7, "stage8"),
        ],
    ),
    displays: &[
        stage_light("stage1", "Stage 1"),
        stage_light("stage2", "Stage 2"),
        stage_light("stage3", "Stage 3"),
        stage_light("stage4", "Stage 4"),
        stage_light("stage5", "Stage 5"),
        stage_light("stage6", "Stage 6"),
        stage_light("stage7", "Stage 7"),
        stage_light("stage8", "Stage 8"),
    ],
    data: &[],
    roles: &[],
};

/// State for `loom.logic.shift-register`. A stage holds a value; in Gates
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
    /// The stereo channel the stream last started for.
    channel: usize,
    rng: Rng,
    clock: EdgeDetector,
    reset_in: EdgeDetector,
    /// Reads `in` as a gate in Gates mode (ADR-0068).
    gate: GateReader,
}

impl ShiftRegister {
    const MODE: usize = SHIFT_REGISTER.param_index("mode").unwrap();
    const SOURCE: usize = SHIFT_REGISTER.param_index("source").unwrap();
    const LENGTH: usize = SHIFT_REGISTER.param_index("length").unwrap();
    const CHANGE: usize = SHIFT_REGISTER.param_index("change").unwrap();
    const SEED: usize = SHIFT_REGISTER.param_index("seed").unwrap();
    const STEPPED: usize = SHIFT_REGISTER.output_index("stepped").unwrap();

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
            channel: 0,
            rng: stream(1, 0, STREAM),
            clock: EdgeDetector::new(),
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
        self.rng = stream(self.active, self.channel, STREAM);
        for stage in &mut self.stages {
            let draw = self.rng.draw();
            *stage = if values { draw } else { gate_value(draw >= 0.5) };
        }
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
    /// with a chance of `change`. One draw decides every clock, so the
    /// stream moves with the clocks and not with the knob.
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
    /// Takes the running state of another instance, then starts its stream
    /// again from the seed for its own channel (stereo spec, rule 27).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        self.rng = stream(self.active, self.channel, STREAM);
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (mode, source) = (io.param(Self::MODE), io.param(Self::SOURCE));
        let (length, change, seed) = (io.param(Self::LENGTH), io.param(Self::CHANGE), io.param(Self::SEED));
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != channel {
            self.channel = channel;
            self.restart(mode.map_or(0, self.values, |v| v >= 0.5));
        }
        let ([input, clock, reset], mut outs) = io.split::<3, { OUTPUTS + 1 }>();
        for i in 0..clock.len() {
            let values = mode.map_or(i, self.values, |v| v >= 0.5);
            let next = seed.map_or(i, self.seed, seed_from);
            if next != self.active {
                self.active = next;
                self.restart(values);
            }
            // The gate reader keeps up with the input on every frame, so
            // its thresholds hold across a change of mode.
            let gate = self.gate.read(input[i]);
            // A reset comes before a clock on the same frame, so the clock
            // shifts the new stages.
            if self.reset_in.rising(reset[i]) {
                self.restart(values);
            }
            if self.clock.rising(clock[i]) {
                let first = if source.map_or(i, self.input, |v| v >= 0.5) {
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
        for (stage, light) in values.iter_mut().enumerate().take(OUTPUTS) {
            *light = self.output(stage, self.values).clamp(0.0, 1.0);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.values = value >= 0.5,
            Self::SOURCE => self.input = value >= 0.5,
            Self::LENGTH => self.length = value,
            Self::CHANGE => self.change = value,
            Self::SEED => {
                self.seed = seed_from(value);
                self.active = self.seed;
                self.restart(self.values);
            }
            _ => {}
        }
    }

    /// The stages filled again from the seed, and the inputs' edges forgotten
    /// (live patching spec, rule 7).
    fn reset(&mut self) {
        self.clock.reset();
        self.reset_in.reset();
        self.gate.reset();
        self.restart(self.values);
    }
}

#[cfg(test)]
mod tests;
