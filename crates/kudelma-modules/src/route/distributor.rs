//! `core.route.distributor` (MT-ROUTE-02): sends one input to one of up to
//! eight outputs, picked as Selector picks. Spec: `docs/design/routing.md`,
//! Distributor.

use super::DISTRIBUTOR_STREAMS;
use super::picker::{PLACES, Picker, PickerBlock, PickerParams};
use crate::rand::seed_param;
use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, input_index, output_index, param_index,
};

/// One output of the Distributor.
const fn output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Audio,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// The Distributor's lamp column, beside its eight outputs: Selector's
/// turned around (routing.md, Distributor).
const DISTRIBUTOR_FACE: kudelma_core::FaceSpec = super::picker::face(true, 0, "outputs", "gets the input");

/// The Distributor's display values, for its lamp column.
const DISTRIBUTOR_DISPLAYS: [kudelma_core::DisplaySpec; 3] = super::picker::displays(
    "The output in use, counted from 1.",
    "The output a fade leaves, counted from 1; 0 when no fade runs.",
);

/// `core.route.distributor` (MT-ROUTE-02): sends one input to one of up to
/// eight outputs.
pub static DISTRIBUTOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.route.distributor",
    version: 1,
    name: "Distributor",
    category: "Route",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Sends one input to one of up to eight outputs: the next on a trigger, the one a value points at, or one at random.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Audio,
            description: "The signal to send.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        // These three downmix, so both sides of a stereo signal go to the
        // same output (ADR-0036).
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge moves to the next output, in Step mode, or picks one, in Random mode.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "select",
            label: "Select",
            signal: SignalType::Modulation,
            description: "In Select mode, picks the output. 0 is the first. With N outputs, 1 / N is the second, and so on.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge goes to output 1 and restarts the random picks from the seed. With no cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        output("out1", "Out 1", "The input while this output is picked, faded in and out; 0 otherwise."),
        output("out2", "Out 2", "The input while this output is picked, faded in and out; 0 otherwise."),
        output("out3", "Out 3", "The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 3 or more."),
        output("out4", "Out 4", "The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 4 or more."),
        output("out5", "Out 5", "The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 5 or more."),
        output("out6", "Out 6", "The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 6 or more."),
        output("out7", "Out 7", "The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 7 or more."),
        output("out8", "Out 8", "The input while this output is picked, faded in and out; 0 otherwise. In use while Count is 8."),
    ],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Step: each trigger moves to the next output. Select: a value picks it. Random: each trigger picks one.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Step", "Select", "Random"]),
        ParamSpec {
            name: "count",
            label: "Count",
            description: "How many outputs are in use.",
            min: 2.0,
            max: 8.0,
            default: 4.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        // 0 means an instant switch, so the time mapping keeps it on the knob
        // (modulation.md, Parameter mapping).
        ParamSpec {
            name: "fade",
            label: "Fade",
            description: "The time a switch takes, as a linear ramp. At 0 it is instant, which clicks on audio.",
            min: 0.0,
            max: 1.0,
            default: 0.005,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
        ParamSpec {
            name: "repeats",
            label: "Repeats",
            description: "Avoid: a random pick is never the current output. Allow: it can be.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Avoid", "Allow"]),
        seed_param("Picks the sequence of random picks. The same seed gives the same picks."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Distributor::new(config))),
    panel: Panel::new(6, 6, &[
            Widget::face(0, 0, 0, 0, &DISTRIBUTOR_FACE),
            Widget::select(0, 0, "mode"),
            Widget::number(0, 3, "count").wide(3),
            Widget::knob(3, 3, "fade"),
        ])
        .beside_ports(),
    displays: &DISTRIBUTOR_DISPLAYS,
    data: &[],
    roles: &[],
};

/// State for `core.route.distributor`: the shared picker, whose places are
/// the outputs.
#[derive(Clone)]
pub(super) struct Distributor {
    picker: Picker,
}

impl Distributor {
    pub(super) const MODE: usize = param_index!(DISTRIBUTOR, "mode");
    pub(super) const COUNT: usize = param_index!(DISTRIBUTOR, "count");
    pub(super) const FADE: usize = param_index!(DISTRIBUTOR, "fade");
    pub(super) const REPEATS: usize = param_index!(DISTRIBUTOR, "repeats");
    pub(super) const SEED: usize = param_index!(DISTRIBUTOR, "seed");
    const PARAMS: PickerParams = PickerParams {
        mode: Self::MODE,
        count: Self::COUNT,
        fade: Self::FADE,
        repeats: Self::REPEATS,
        seed: Self::SEED,
    };

    /// A module with every parameter at its default, on output 1.
    pub(super) fn new(config: &ModuleConfig) -> Self {
        Self {
            picker: Picker::new(Self::PARAMS, &DISTRIBUTOR_STREAMS, config.sample_rate),
        }
    }
}

// The outputs are read by position below, so they must stay in order.
const _: () = {
    assert!(output_index!(DISTRIBUTOR, "out1") == 0);
    assert!(output_index!(DISTRIBUTOR, "out2") == 1);
    assert!(output_index!(DISTRIBUTOR, "out3") == 2);
    assert!(output_index!(DISTRIBUTOR, "out4") == 3);
    assert!(output_index!(DISTRIBUTOR, "out5") == 4);
    assert!(output_index!(DISTRIBUTOR, "out6") == 5);
    assert!(output_index!(DISTRIBUTOR, "out7") == 6);
    assert!(output_index!(DISTRIBUTOR, "out8") == 7);
    assert!(input_index!(DISTRIBUTOR, "in") == 0);
    assert!(input_index!(DISTRIBUTOR, "trigger") == 1);
    assert!(input_index!(DISTRIBUTOR, "select") == 2);
    assert!(input_index!(DISTRIBUTOR, "reset") == 3);
};

impl Module for Distributor {
    /// Takes the running state of another instance, with its random stream, so a
    /// new right side carries on making the left side's picks (ADR-0036).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.picker.set_voice(ctx.voice() - 1);
        let block = PickerBlock {
            mode: io.param(Self::MODE),
            count: io.param(Self::COUNT),
            fade: io.param(Self::FADE),
            repeats: io.param(Self::REPEATS),
            seed: io.param(Self::SEED),
        };
        let ([input, trigger, select, reset], mut outputs) = io.split::<4, PLACES>();
        for i in 0..input.len() {
            self.picker.frame(&block, i, trigger[i], select[i], reset[i]);
            let total = self.picker.total;
            let value = input[i];
            for (gain, out) in self.picker.gains.iter().zip(outputs.iter_mut()) {
                // An output at gain 0 is exactly 0, so an infinite input does
                // not reach it as NaN. A share can round just above 1, so a
                // finite input is held at the largest finite value.
                out[i] = if *gain > 0.0 {
                    let share = value * (gain / total);
                    if value.is_finite() { hold_finite(share) } else { share }
                } else {
                    0.0
                };
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        self.picker.set_param(index, value);
    }

    fn displays(&self, values: &mut [f32]) {
        self.picker.displays(values);
    }

    /// Back to output 1 and the start of the picks.
    fn reset(&mut self) {
        self.picker.reset();
    }
}
