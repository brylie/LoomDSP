//! `core.mod.slope` (MT-ENV-05): says whether a signal is rising, falling, or
//! still. Spec: `docs/design/control-modules.md`, Slope Detector.

use kudelma_core::signal::hold_finite;
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, output_index, param_index,
};

/// One gate output of the Slope Detector.
const fn gate_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// `core.mod.slope` (MT-ENV-05): opens a gate while its input rises, another
/// while it falls, and a third while it is still.
pub static SLOPE: ModuleDescriptor = ModuleDescriptor {
    id: "core.mod.slope",
    version: 1,
    name: "Slope Detector",
    category: "Modulation source",
    family: kudelma_core::Family::Modulation,
    description: "Says whether a signal is rising, falling, or still, with a gate for each, and how fast it moves.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Modulation,
        description: "The signal to watch.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        gate_output("rising", "Rising", "High while the input rises faster than the threshold."),
        gate_output("falling", "Falling", "High while the input falls faster than the threshold."),
        gate_output("still", "Still", "High while the input neither rises nor falls. Exactly one gate is high."),
        PortSpec {
            name: "slope",
            label: "Slope",
            signal: SignalType::Modulation,
            description: "How fast the input moves, in units per second, smoothed. Positive while it rises.",
            default: PortDefault::Value(0.0),
            range: kudelma_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "threshold",
            label: "Threshold",
            description: "The slowest change, in units per second, that counts as rising or falling. A signal that goes from 0 to 1 in one second has a slope of 1 /s.",
            min: 0.001,
            max: 100.0,
            default: 0.1,
            unit: "/s",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        // 0 means no smoothing, so the time mapping keeps it on the knob
        // (modulation.md, Parameter mapping).
        ParamSpec {
            name: "smoothing",
            label: "Smoothing",
            description: "How long a change must last to count. Longer ignores noise and ripple. At 0 every sample counts.",
            min: 0.0,
            max: 1.0,
            default: 0.01,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Slope::new(config))),
    // One column between the knobs keeps their captions apart.
    panel: Panel::new(7, 3, &[
            Widget::knob(0, 0, "threshold"),
            Widget::knob(4, 0, "smoothing"),
        ]).beside_ports(),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Which way the input moves, as the gates say it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Rising,
    Falling,
    Still,
}

/// State for `core.mod.slope`.
#[derive(Clone)]
pub(crate) struct Slope {
    threshold: f32,
    smoothing: f32,
    /// The last finite input, or `None` before the first.
    previous: Option<f32>,
    /// The smoothed slope, in units per second.
    slope: f32,
    way: Way,
    /// The smoothing time the coefficient was made for, and the coefficient.
    made_for: f32,
    coefficient: f32,
    sample_rate: f32,
}

impl Slope {
    pub(crate) const THRESHOLD: usize = param_index!(SLOPE, "threshold");
    pub(crate) const SMOOTHING: usize = param_index!(SLOPE, "smoothing");
    const RISING: usize = output_index!(SLOPE, "rising");
    const FALLING: usize = output_index!(SLOPE, "falling");
    const STILL: usize = output_index!(SLOPE, "still");
    const SLOPE_OUT: usize = output_index!(SLOPE, "slope");

    /// A module with every parameter at its default, still.
    fn new(config: &ModuleConfig) -> Self {
        let mut slope = Self {
            threshold: 0.1,
            smoothing: 0.01,
            previous: None,
            slope: 0.0,
            way: Way::Still,
            made_for: f32::NAN,
            coefficient: 0.0,
            sample_rate: config.sample_rate,
        };
        slope.coefficient_for(0.01);
        slope
    }

    /// The one-pole coefficient for a smoothing time: `exp(-1 / (t·fs))`, and
    /// 0, no smoothing, at 0. Made again only when the time changes.
    fn coefficient_for(&mut self, seconds: f32) -> f32 {
        if seconds.to_bits() != self.made_for.to_bits() {
            self.made_for = seconds;
            let frames = seconds * self.sample_rate;
            self.coefficient = if frames > 0.0 && frames.is_finite() {
                (-1.0 / frames).exp()
            } else {
                0.0
            };
        }
        self.coefficient
    }

    /// The way the slope says, from the way before: rising turns on above the
    /// threshold and off below half of it, and falling mirrors it (ADR-0068's
    /// hysteresis).
    fn next_way(&self, threshold: f32) -> Way {
        let (on, off) = (threshold, threshold * 0.5);
        match self.way {
            Way::Rising if self.slope >= off => Way::Rising,
            Way::Falling if self.slope <= -off => Way::Falling,
            _ if self.slope > on => Way::Rising,
            _ if self.slope < -on => Way::Falling,
            _ => Way::Still,
        }
    }
}

const _: () = assert!(Slope::RISING == 0 && Slope::FALLING == 1 && Slope::STILL == 2 && Slope::SLOPE_OUT == 3);

impl Module for Slope {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (threshold_param, smoothing_param) = (io.param(Self::THRESHOLD), io.param(Self::SMOOTHING));
        let ([input], [rising, falling, still, slope_out]) = io.split::<1, 4>();
        for i in 0..input.len() {
            let x = input[i];
            // An input that is not finite holds the slope and the gates.
            if x.is_finite() {
                if let Some(previous) = self.previous {
                    // A step that overflows holds at the largest finite slope
                    // (ADR-0037).
                    let raw = hold_finite((x - previous) * self.sample_rate);
                    let a = self.coefficient_for(smoothing_param.at_or(i, self.smoothing));
                    // At no smoothing, the slope is the step itself: `(slope −
                    // raw)` can overflow, and infinity times 0 is NaN.
                    let smoothed = if a == 0.0 { raw } else { raw + (self.slope - raw) * a };
                    self.slope = hold_finite(smoothed);
                    self.way = self.next_way(threshold_param.at_or(i, self.threshold));
                }
                self.previous = Some(x);
            }
            rising[i] = if self.way == Way::Rising { 1.0 } else { 0.0 };
            falling[i] = if self.way == Way::Falling { 1.0 } else { 0.0 };
            still[i] = if self.way == Way::Still { 1.0 } else { 0.0 };
            slope_out[i] = self.slope;
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::THRESHOLD => self.threshold = value,
            Self::SMOOTHING => self.smoothing = value,
            _ => {}
        }
    }

    /// Back to still, with no sample before the next.
    fn reset(&mut self) {
        self.previous = None;
        self.slope = 0.0;
        self.way = Way::Still;
    }
}
