//! Display modules: modules whose job is to show a signal on their panel
//! (FR-LIB-17, ADR-0013).

mod note_monitor;
mod number;
pub use note_monitor::{NO_CONTROLLERS, NO_NOTES, NONE_YET, NOTE_MONITOR};
pub use number::NUMBER;

use kudelma_core::{
    Channels, FaceDraw, FaceKind, FaceSpec, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamRange,
    ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};

/// `core.display.meter`: a mono level meter. Passes its input through, so it
/// can sit inline or hang off an output, and shows the level of that output
/// on its panel.
pub static METER: ModuleDescriptor = ModuleDescriptor {
    id: "core.display.meter",
    version: 1,
    name: "Level Meter",
    category: "Display",
    family: kudelma_core::Family::Interface,
    description: "Shows the peak and RMS level of its input. Passes the input through unchanged.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The signal to measure.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The input, unchanged.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "view",
            label: "View",
            description: "Shows the meter alone, or with its level over the last seconds beside it.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Meter", "Meter and history"]),
        ParamSpec {
            name: "window",
            label: "Window",
            description: "How much time the level history shows.",
            min: 0.0,
            max: 2.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["1 s", "5 s", "30 s"]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Meter)),
    panel: Panel::new(
        12,
        6,
        &[
            Widget::meter(0, 0, "out").captioned(""),
            Widget::level_history(3, 0, "out")
                .captioned("")
                .shown_when("view", &[1]),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Copies the input to the output. The meter and the scope share it: both
/// only pass the signal through for a probe to read.
struct Meter;

impl Module for Meter {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([input], [out]) = io.split::<1, 1>();
        out.copy_from_slice(input);
    }
}

/// `core.display.xy`: one signal against another (MT-VIEW-01, XY mode). Passes
/// each input through, so the app reads both from one paired probe on `x`
/// and `y`. The parameters only tell the app how to draw. Spec:
/// `docs/design/panel-widgets.md`, XY scope.
pub static XY: ModuleDescriptor = ModuleDescriptor {
    id: "core.display.xy",
    version: 1,
    name: "XY Scope",
    category: "Display",
    family: kudelma_core::Family::Interface,
    description: "Shows one signal against another. Passes both inputs through unchanged.",
    inputs: &[
        PortSpec {
            name: "x",
            label: "X",
            signal: SignalType::Audio,
            description: "The signal that moves the trace left and right.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "y",
            label: "Y",
            signal: SignalType::Audio,
            description: "The signal that moves the trace up and down.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[
        PortSpec {
            name: "x",
            label: "X",
            signal: SignalType::Audio,
            description: "The X input, unchanged.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "y",
            label: "Y",
            signal: SignalType::Audio,
            description: "The Y input, unchanged.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "range",
            label: "Range",
            description: "The value at each edge of the frame. A point beyond it stays at the edge.",
            min: 0.0,
            max: 2.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["±0.1", "±1", "±10"]),
        ParamSpec {
            name: "window",
            label: "Window",
            description: "How much history the trace shows.",
            min: 0.001,
            max: 0.1,
            default: 0.02,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "rotate",
            label: "Rotate",
            description: "Turns the trace by 45 degrees, so a mono signal is a vertical line.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(PassTwo)),
    panel: Panel::new(
        11,
        11,
        &[
            Widget::xy_scope(0, 0, "x", "y").captioned("").wide(11).high(8),
            Widget::select(0, 8, "range").wide(5),
            Widget::knob(5, 8, "window"),
            Widget::toggle(8, 8, "rotate"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Copies each input to its output, for a probe to read.
struct PassTwo;

impl Module for PassTwo {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let ([x, y], [x_out, y_out]) = io.split::<2, 2>();
        x_out.copy_from_slice(x);
        y_out.copy_from_slice(y);
    }
}

/// Spectrum's face: the spectrum of its output, measured from the same probe
/// and analysis as the Spectrum widget, on the response curve's axis. It
/// takes the widget's place, so the module draws its spectrum once
/// (module-faces.md, Spectrum's face).
static SPECTRUM_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[],
    reads: &[],
    mode: None,
    draws: FaceDraw::Measured { output: "out" },
};

/// `core.display.spectrum`: the frequency content of a signal (MT-VIEW-03).
/// Passes its input through, as the level meter does, so the app reads the
/// signal from a scope probe on `out`. The FFT runs in the app, never here,
/// and the parameters only change the drawing. Spec:
/// `docs/design/p2-modules.md`, Spectrum.
pub static SPECTRUM: ModuleDescriptor = ModuleDescriptor {
    id: "core.display.spectrum",
    version: 1,
    name: "Spectrum",
    category: "Display",
    family: kudelma_core::Family::Interface,
    description: "Shows the frequency content of its input. Passes the input through unchanged.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The signal to show.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The input, unchanged.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "tilt",
            label: "Tilt",
            description: "Lifts the high frequencies on the display, so a full mix reads closer to level.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Flat", "+4.5 dB per octave"]),
        ParamSpec {
            name: "peak_hold",
            label: "Peak hold",
            description: "Keeps a line at each recent peak for two seconds.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Meter)),
    panel: Panel::new(11, 5, &[Widget::face(0, 0, 11, 5, &SPECTRUM_FACE)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// `core.display.scope`: a mono oscilloscope (MT-VIEW-01, scope mode).
/// Passes its input through, as the level meter does, so the app reads the
/// signal from a scope probe on `out`. The parameters only tell the app how
/// to draw the trace; they never change the audio. Spec:
/// `docs/design/panels.md`, Scope module.
pub static SCOPE: ModuleDescriptor = ModuleDescriptor {
    id: "core.display.scope",
    version: 1,
    name: "Scope",
    category: "Display",
    family: kudelma_core::Family::Interface,
    description: "Shows its input over time. Passes the input through unchanged.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The signal to show.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The input, unchanged.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "window",
            label: "Window",
            description: "The time shown across the display.",
            min: 0.001,
            max: 1.0,
            default: 0.02,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "auto",
            label: "Auto",
            description: "Triggers halfway between the signal's lowest and highest values.",
            min: 0.0,
            max: 1.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Off", "On"]),
        ParamSpec {
            name: "threshold",
            label: "Threshold",
            description: "The level that starts the trace while Auto is Off.",
            min: -10.0,
            max: 10.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .arc_from_minimum()
        .ranges(
            &[ParamRange::new(-1.0, 1.0), ParamRange::new(-10.0, 10.0)],
            ParamRange::new(-1.0, 1.0),
        )
        .shown_when("auto", &[0]),
        ParamSpec {
            name: "edge",
            label: "Edge",
            description: "Which edge starts the trace.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Rising", "Falling"]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Meter)),
    panel: Panel::new(
        11,
        8,
        &[
            Widget::scope(0, 0, "out").wide(11),
            Widget::knob(0, 5, "window"),
            Widget::toggle(4, 5, "auto"),
            Widget::knob(8, 5, "threshold"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &METER,
    &NUMBER,
    &NOTE_MONITOR,
    &SCOPE,
    &SPECTRUM,
    &XY,
];
