//! Picking between signals (FR-LIB-30). Specs: `docs/design/p2-modules.md`
//! (Selector) and `docs/design/routing.md` (Distributor, Mute).

use crate::rand::{Streams, seed_param};
use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use picker::{Picker, PickerBlock, PickerParams};

mod distributor;
mod link;
mod matrix;
mod mute;
mod picker;
mod ramp;

pub use distributor::DISTRIBUTOR;
pub use link::{RECEIVE, SEND};
pub use matrix::MATRIX;
pub use mute::MUTE;

/// One signal input of Selector.
const fn signal_input(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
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

/// Selector's lamp column, beside its eight signal inputs.
const SELECTOR_FACE: kudelma_core::FaceSpec = picker::face(false, 0, "inputs", "passes");

/// Selector's display values, for its lamp column.
const SELECTOR_DISPLAYS: [kudelma_core::DisplaySpec; 3] = picker::displays(
    "The input in use, counted from 1.",
    "The input a fade leaves, counted from 1; 0 when no fade runs.",
);

/// `core.route.selector` (MT-ROUTE-01): picks one of up to eight inputs.
pub static SELECTOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.route.selector",
    version: 1,
    name: "Selector",
    category: "Route",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Picks one of up to eight inputs: the next on a trigger, the one a value points at, or one at random.",
    inputs: &[
        signal_input("in1", "In 1", "A signal to pick."),
        signal_input("in2", "In 2", "A signal to pick."),
        signal_input("in3", "In 3", "A signal to pick. In use while Count is 3 or more."),
        signal_input("in4", "In 4", "A signal to pick. In use while Count is 4 or more."),
        signal_input("in5", "In 5", "A signal to pick. In use while Count is 5 or more."),
        signal_input("in6", "In 6", "A signal to pick. In use while Count is 6 or more."),
        signal_input("in7", "In 7", "A signal to pick. In use while Count is 7 or more."),
        signal_input("in8", "In 8", "A signal to pick. In use while Count is 8."),
        // These three downmix, so both sides of a stereo signal make the same
        // picks (ADR-0036).
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "A rising edge moves to the next input, in Step mode, or picks one, in Random mode.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "select",
            label: "Select",
            signal: SignalType::Modulation,
            description: "In Select mode, picks the input. 0 is the first. With N inputs, 1 / N is the second, and so on.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Span(0.0, 1.0),
            channels: Channels::Downmix,
        },
        PortSpec {
            name: "reset",
            label: "Reset",
            signal: SignalType::Gate,
            description: "A rising edge goes to input 1 and restarts the random picks from the seed. With no cable, the transport's return to bar 1 resets it.",
            default: PortDefault::TransportReset,
            range: kudelma_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The picked input, faded from the last one.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Step: each trigger moves to the next input. Select: a value picks it. Random: each trigger picks one.",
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
            description: "How many inputs are in use.",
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
            description: "Avoid: a random pick is never the current input. Allow: it can be.",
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
    role: ModuleRole::Dsp(|config| Box::new(Selector::new(config))),
    panel: Panel::new(12, 3, &[
            Widget::face(0, 0, 0, 0, &SELECTOR_FACE),
            Widget::select(0, 0, "mode"),
            Widget::number(6, 0, "count").wide(3),
            Widget::knob(9, 0, "fade"),
        ]),
    displays: &SELECTOR_DISPLAYS,
    data: &[],
    roles: &[],
};

/// Selector's streams: one lane, its picks.
pub(crate) const SELECTOR_STREAMS: Streams = Streams::of(&SELECTOR, 1);

/// The Distributor's streams: one lane, its picks. Its own key keeps its
/// picks apart from Selector's at the same seed (p2-modules.md, rule 1).
pub(crate) const DISTRIBUTOR_STREAMS: Streams = Streams::of(&DISTRIBUTOR, 1);

/// State for `core.route.selector`: the shared picker, whose places are the
/// inputs.
#[derive(Clone)]
struct Selector {
    picker: Picker,
}

impl Selector {
    const MODE: usize = param_index!(SELECTOR, "mode");
    const COUNT: usize = param_index!(SELECTOR, "count");
    const FADE: usize = param_index!(SELECTOR, "fade");
    const REPEATS: usize = param_index!(SELECTOR, "repeats");
    const SEED: usize = param_index!(SELECTOR, "seed");
    const PARAMS: PickerParams = PickerParams {
        mode: Self::MODE,
        count: Self::COUNT,
        fade: Self::FADE,
        repeats: Self::REPEATS,
        seed: Self::SEED,
    };

    /// A module with every parameter at its default, on input 1.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            picker: Picker::new(Self::PARAMS, &SELECTOR_STREAMS, config.sample_rate),
        }
    }
}

impl Module for Selector {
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
        let ([in1, in2, in3, in4, in5, in6, in7, in8, step, select, reset], [out]) = io.split::<11, 1>();
        let inputs = [in1, in2, in3, in4, in5, in6, in7, in8];
        for i in 0..out.len() {
            self.picker.frame(&block, i, step[i], select[i], reset[i]);
            let total = self.picker.total;
            // Sharing out each gain first keeps large inputs from overflowing
            // on the way, and an input at gain 0 is skipped, so an infinite one
            // not in use cannot make NaN. The shares can round to a sum just above
            // 1, so a sum of finite inputs is held at the largest finite value.
            let (mut sum, mut finite) = (0.0f32, true);
            for (gain, input) in self.picker.gains.iter().zip(&inputs) {
                if *gain > 0.0 {
                    sum += input[i] * (gain / total);
                    finite &= input[i].is_finite();
                }
            }
            out[i] = if finite { hold_finite(sum) } else { sum };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        self.picker.set_param(index, value);
    }

    fn displays(&self, values: &mut [f32]) {
        self.picker.displays(values);
    }

    /// Back to input 1 and the start of the picks.
    fn reset(&mut self) {
        self.picker.reset();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &SELECTOR,
    &DISTRIBUTOR,
    &MUTE,
    &MATRIX,
    &SEND,
    &RECEIVE,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod distributor_tests;

#[cfg(test)]
mod mute_tests;

#[cfg(test)]
mod matrix_tests;
