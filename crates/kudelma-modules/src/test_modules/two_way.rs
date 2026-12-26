//! `test.two-way`: three two-way boxes, one of them narrow, and a select
//! list beside one, so a test and the module sheet can see the two-way box
//! before any built-in panel has one (panel-widgets.md, Two-way box).

use super::*;

/// A pass-through with three two-way boxes and one select list.
pub static TWO_WAY: ModuleDescriptor = ModuleDescriptor {
    id: "test.two-way",
    version: 1,
    name: "Test two-way",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Passes its input through. Its panel shows three two-way boxes and a select list.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        description: "Passed through to the output.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        description: "The input.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        // The longest pair of names a built-in two-name list has, so the
        // sheet shows whether its text and the pips fit.
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Continuous follows the input all the time; On trigger holds it until the next trigger.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Continuous", "On trigger"]),
        ParamSpec {
            name: "time_mode",
            label: "Time mode",
            description: "Seconds sets the time in seconds; Notes sets it in note values of the tempo.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Seconds", "Notes"]),
        ParamSpec {
            name: "shape",
            label: "Shape",
            description: "A list of three, beside a two-way box, so the two line up, with the same long first name.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Continuous", "Stepped", "Held"]),
        // A short pair in a narrow box, the least width a two-way box may have.
        ParamSpec {
            name: "detect",
            label: "Detect",
            description: "Peak follows the highest point; RMS follows the average power.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Peak", "RMS"]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(TwoWay)),
    panel: Panel::new(
        12,
        6,
        &[
            Widget::two_way(0, 0, "mode"),
            Widget::select(6, 0, "shape"),
            Widget::two_way(0, 3, "time_mode"),
            Widget::two_way(6, 3, "detect").wide(5),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for [`TWO_WAY`]: none, it passes its input through.
#[derive(Debug, Clone, Default)]
struct TwoWay;

impl Module for TwoWay {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [out]) = io.split::<1, 1>();
        out.copy_from_slice(&input[..out.len()]);
    }

    fn set_param(&mut self, _index: usize, _value: f32) {}

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }
}
