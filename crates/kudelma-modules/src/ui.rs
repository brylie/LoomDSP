//! Panel controls that put a performer's gesture on a cable (FR-LIB-27).
//!
//! The button's mode decides which parameter the gesture writes: the saved
//! latch `on` in Toggle mode, the transient `hold` in Momentary mode. The
//! module sends the one its mode says. Spec: `docs/design/clock.md`, Button
//! details, and `docs/design/transient-params.md`.

use crate::math::{LINE_COLUMNS, LINE_ROWS, line_face};
use kudelma_core::{
    ButtonMode, Channels, FaceSpec, Handle, LineForm, Module, ModuleDescriptor, ModuleRole, Panel, PanelRead,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_rt::Smoothed;

mod keyboard;
pub use keyboard::{KEYBOARD, KEYS, TAP_SECONDS, range_words};

/// `core.control.button`: a gate from a large button.
///
/// Toggle keeps the gate where the last press left it. Momentary is high
/// only while the button is held. The canvas reports the gesture; the editor
/// writes `on` or `hold` from `mode`, and the module sends the one `mode`
/// chooses.
pub static BUTTON: ModuleDescriptor = ModuleDescriptor {
    id: "core.control.button",
    version: 1,
    name: "Button",
    category: "Control",
    family: kudelma_core::Family::Interface,
    description: "Sends a gate from a large button. Toggle keeps it on; Momentary is high only while held.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "gate",
        label: "Gate",
        signal: SignalType::Gate,
        description: "High while the button is on.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Toggle keeps the gate. Momentary is high only while the button is held.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Toggle", "Momentary"]),
        ParamSpec {
            name: "on",
            label: "On",
            description: "The gate the button keeps in Toggle mode.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "hold",
            label: "Hold",
            description: "High while the button is held in Momentary mode. Never saved.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .transient(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Button::default())),
    panel: Panel::new(6, 3, &[Widget::button(0, 0, "on", "hold", "mode").captioned("Gate")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Index of `mode`.
const MODE: usize = param_index!(BUTTON, "mode");
/// Index of `on`, the toggle latch.
const ON: usize = param_index!(BUTTON, "on");
/// Index of `hold`, the momentary hold.
const HOLD: usize = param_index!(BUTTON, "hold");

/// The latest value of each parameter. The gate is `on` or `hold`.
#[derive(Default)]
struct Button {
    mode: f32,
    on: f32,
    hold: f32,
}

impl Module for Button {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // Whole-number parameters arrive already rounded (modulation rule 5),
        // so the gate is 0 or 1. There is no second threshold here.
        let momentary = ButtonMode::from_value(self.mode) == ButtonMode::Momentary;
        let (index, base) = if momentary { (HOLD, self.hold) } else { (ON, self.on) };
        let modulated = io.param(index);
        let ([], [out]) = io.split::<0, 1>();
        for (i, sample) in out.iter_mut().enumerate() {
            *sample = modulated.at_or(i, base);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            MODE => self.mode = value,
            ON => self.on = value,
            HOLD => self.hold = value,
            _ => {}
        }
    }
}

/// `core.control.macro` (MT-UI-02): one knob whose value is a signal. Assign its
/// output to many parameters with different depths, so one knob shapes a whole
/// sound. Its Range sets the span of the knob and the output, 0 to 1 or -1 to 1
/// (ADR-0095).
pub static MACRO: ModuleDescriptor = ModuleDescriptor {
    id: "core.control.macro",
    version: 1,
    name: "Macro",
    category: "Control",
    family: kudelma_core::Family::Interface,
    description: "One knob whose value is a signal. Assign it to many parameters, so one knob shapes a whole sound.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Modulation,
        description: "The knob's value, in the span Range sets, smoothed so it never steps.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::PerChoice {
            param: "range",
            spans: MACRO_SPANS,
        },
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "value",
            label: "Value",
            description: "The value on the output.",
            min: -1.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .bounds_per("range", MACRO_SPANS)
        .smooth(0.005),
        ParamSpec {
            name: "range",
            label: "Range",
            description: "The span of the knob and the output. On -1 to 1, the output is bipolar.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shapes_graph()
        .choices(&["0 to 1", "-1 to 1"]),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(Macro {
            value: Smoothed::new(
                0.0,
                config.sample_rate,
                MACRO.params[Macro::VALUE].options.smooth_seconds,
            ),
        })
    }),
    panel: Panel::new(
        LINE_COLUMNS,
        LINE_ROWS + 3,
        &[
            Widget::face(0, 0, LINE_COLUMNS, LINE_ROWS, &MACRO_FACE),
            Widget::knob(1, LINE_ROWS, "value"),
            Widget::select(5, LINE_ROWS, "range").wide(6),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Macro's spans, one for each Range choice: of the Value knob and of
/// the output (ADR-0095).
const MACRO_SPANS: &[(f32, f32)] = &[(0.0, 1.0), (-1.0, 1.0)];

/// Macro's face: its output's dot, which is the handle on its Value.
static MACRO_FACE: FaceSpec = line_face(
    &[Handle::along("value")],
    LineForm::Constant {
        output: "out",
        value: |params, _| params.first().copied().unwrap_or(0.0),
    },
);

/// State for `core.control.macro`: only the knob's glide.
#[derive(Clone)]
struct Macro {
    value: Smoothed,
}

impl Macro {
    const VALUE: usize = param_index!(MACRO, "value");
}

impl Module for Macro {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let modulated = io.param(Self::VALUE);
        let ([], [out]) = io.split::<0, 1>();
        for (i, sample) in out.iter_mut().enumerate() {
            *sample = modulated.at_or(i, self.value.tick());
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::VALUE {
            self.value.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::VALUE {
            self.value.gliding()
        } else {
            None
        }
    }

    fn reset(&mut self) {
        self.value.reset(self.value.target());
    }
}

/// One output of the XY pad: a share from 0 to 1.
const fn pad_out(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Modulation,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Span(0.0, 1.0),
        channels: Channels::PerChannel,
    }
}

/// One axis of the XY pad: 0 to 1, default the middle, smoothed.
const fn pad_axis(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 1.0,
        default: 0.5,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .smooth(0.005)
}

/// `core.control.xy-pad` (MT-UI-03): a point on a square, as its X and Y and
/// four corner levels that blend at a steady power. Spec:
/// `docs/design/note-effects.md`, XY pad.
pub static XY_PAD: ModuleDescriptor = ModuleDescriptor {
    id: "core.control.xy-pad",
    version: 1,
    name: "XY Pad",
    category: "Control",
    family: kudelma_core::Family::Interface,
    description: "A point on a square: its X and Y, and four corner levels that blend at a steady loudness.",
    inputs: &[],
    outputs: &[
        pad_out("x", "X", "The point's place from left to right, from 0 to 1."),
        pad_out("y", "Y", "The point's place from bottom to top, from 0 to 1."),
        pad_out(
            "top_left",
            "Top left",
            "Loudest with the point in the top left corner. The four corners always blend to the same power.",
        ),
        pad_out(
            "top_right",
            "Top right",
            "Loudest with the point in the top right corner. The four corners always blend to the same power.",
        ),
        pad_out(
            "bottom_left",
            "Bottom left",
            "Loudest with the point in the bottom left corner. The four corners always blend to the same power.",
        ),
        pad_out(
            "bottom_right",
            "Bottom right",
            "Loudest with the point in the bottom right corner. The four corners always blend to the same power.",
        ),
    ],
    params: &[
        pad_axis("x", "X", "The point's place from left to right."),
        pad_axis("y", "Y", "The point's place from bottom to top."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(XyPad::new(config.sample_rate))),
    // The pad is as wide as the tile and square, so it is large enough to
    // play on stage (note-effects.md, XY pad).
    panel: Panel::new(
        10,
        10,
        &[Widget::xy_pad(0, 0, "x", "y", "Point")
            .corners(["top_left", "top_right", "bottom_left", "bottom_right"])
            .wide(10)],
    )
    .spoken(xy_spoken),
    displays: &[],
    data: &[],
    roles: &[],
};

/// "XY Pad, Point, X 0.50, Y 0.50".
fn xy_spoken(read: &PanelRead<'_>) -> String {
    let x = read.params.get(XyPad::X).copied().unwrap_or(0.5);
    let y = read.params.get(XyPad::Y).copied().unwrap_or(0.5);
    format!("XY Pad, Point, X {x:.2}, Y {y:.2}")
}

/// The four corner levels at a point, in the order top left, top right,
/// bottom left, bottom right: the square roots of the bilinear weights, so
/// their squares sum to 1 (the equal-power law in each axis).
pub(crate) fn corner_levels(x: f32, y: f32) -> [f32; 4] {
    let x = if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.5 };
    let y = if y.is_finite() { y.clamp(0.0, 1.0) } else { 0.5 };
    [
        ((1.0 - x) * y).sqrt(),
        (x * y).sqrt(),
        ((1.0 - x) * (1.0 - y)).sqrt(),
        (x * (1.0 - y)).sqrt(),
    ]
}

/// State for `core.control.xy-pad`: the glide of each axis.
#[derive(Clone)]
struct XyPad {
    x: Smoothed,
    y: Smoothed,
}

impl XyPad {
    const X: usize = param_index!(XY_PAD, "x");
    const Y: usize = param_index!(XY_PAD, "y");

    /// A pad with its point in the middle.
    fn new(sample_rate: f32) -> Self {
        let axis = |index: usize| {
            let spec = &XY_PAD.params[index];
            Smoothed::new(spec.default, sample_rate, spec.options.smooth_seconds)
        };
        Self {
            x: axis(Self::X),
            y: axis(Self::Y),
        }
    }
}

impl Module for XyPad {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let modulated_x = io.param(Self::X);
        let modulated_y = io.param(Self::Y);
        let ([], [x_out, y_out, top_left, top_right, bottom_left, bottom_right]) = io.split::<0, 6>();
        for i in 0..x_out.len() {
            let x = modulated_x.at_or(i, self.x.tick()).clamp(0.0, 1.0);
            let y = modulated_y.at_or(i, self.y.tick()).clamp(0.0, 1.0);
            let [tl, tr, bl, br] = corner_levels(x, y);
            x_out[i] = x;
            y_out[i] = y;
            top_left[i] = tl;
            top_right[i] = tr;
            bottom_left[i] = bl;
            bottom_right[i] = br;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::X => self.x.set_target(value),
            Self::Y => self.y.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::X => self.x.gliding(),
            Self::Y => self.y.gliding(),
            _ => None,
        }
    }

    fn reset(&mut self) {
        self.x.reset(self.x.target());
        self.y.reset(self.y.target());
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &BUTTON,
    &MACRO,
    &XY_PAD,
    &KEYBOARD,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod macro_tests;
