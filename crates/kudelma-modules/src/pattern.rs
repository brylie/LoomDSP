//! Pattern modules: patterns found in numbers, read as they unfold
//! (docs/design/living-systems.md). The algorithms are in
//! `kudelma_dsp::systems`; these modules add ports, parameters, and guards.

use kudelma_core::signal::trigger;
use kudelma_core::{
    BlockFlag, Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext,
    SignalType, Widget, param_index,
};
use kudelma_dsp::systems::escape_time::{EscapeTime as Orbit, Set};

/// `core.pattern.escape-time` (MT-MOD-12): a point on the Mandelbrot set or
/// a Julia set, and how many steps its orbit takes to escape.
pub static ESCAPE_TIME: ModuleDescriptor = ModuleDescriptor {
    id: "core.pattern.escape-time",
    version: 1,
    name: "Escape-Time Fractal",
    category: "Pattern",
    family: kudelma_core::Family::Modulation,
    description: "Moves a point over the Mandelbrot set or a Julia set and steps its orbit. Gives how many steps \
                  the orbit takes to escape, a trigger when it does, and where the orbit is.",
    inputs: &[
        PortSpec {
            name: "x",
            label: "X",
            signal: SignalType::Modulation,
            description: "Moves the point left and right of Centre. -1 to 1 spans the view at Zoom.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(-1.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "y",
            label: "Y",
            signal: SignalType::Modulation,
            description: "Moves the point down and up from Centre. -1 to 1 spans the view at Zoom.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(-1.0, 1.0),
            channels: Channels::PerChannel,
        },
    ],
    outputs: &[
        PortSpec {
            name: "count",
            label: "Count",
            signal: SignalType::Modulation,
            description: "How many steps the last orbit stayed before it escaped, as a share of Limit: 0 far outside \
                          the set, near 1 close to its edge, and exactly 1 only inside it. Held until the next orbit \
                          ends.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(0.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "escape",
            label: "Escape",
            signal: SignalType::Gate,
            description: "Fires when an orbit escapes. A point inside the set never fires it.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "orbit_x",
            label: "Orbit X",
            signal: SignalType::Modulation,
            description: "Where the orbit is, left and right: 1 is 2 units right of 0, the escape circle's edge.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "orbit_y",
            label: "Orbit Y",
            signal: SignalType::Modulation,
            description: "Where the orbit is, down and up: 1 is 2 units above 0, the escape circle's edge.",
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "set",
            label: "Set",
            description: "Mandelbrot: the orbit starts at 0 and adds the point each step. The other choices are \
                          Julia sets: the orbit starts at the point and adds a fixed number each step. Rabbit, \
                          Dendrite, San Marco, and Siegel disk are named sets. Own c: set c with Julia X and Y in the \
                          inspector.",
            min: 0.0,
            max: OWN_C as f32,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Mandelbrot", "Rabbit", "Dendrite", "San Marco", "Siegel disk", "Own c"]),
        ParamSpec {
            name: "centre_x",
            label: "Centre X",
            description: "The middle of the view, left and right.",
            min: -2.0,
            max: 2.0,
            default: -0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed(),
        ParamSpec {
            name: "centre_y",
            label: "Centre Y",
            description: "The middle of the view, down and up.",
            min: -2.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed(),
        ParamSpec {
            name: "zoom",
            label: "Zoom",
            description: "How close the view is. At 1 the inputs span 4 units, the whole Mandelbrot set; at 100 \
                          they span 0.04.",
            min: 0.5,
            max: 10_000.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
        ParamSpec {
            name: "julia_x",
            label: "Julia X",
            description: "The number a Julia orbit adds each step, left and right. Each choice is a different set.",
            min: -2.0,
            max: 2.0,
            default: -0.8,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .shown_when("set", &[OWN_C]),
        ParamSpec {
            name: "julia_y",
            label: "Julia Y",
            description: "The number a Julia orbit adds each step, down and up.",
            min: -2.0,
            max: 2.0,
            default: 0.156,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .shown_when("set", &[OWN_C]),
        ParamSpec {
            name: "limit",
            label: "Limit",
            description: "The most steps an orbit takes. An orbit that has not escaped by then counts as inside the \
                          set, and a new one starts.",
            min: 8.0,
            max: 256.0,
            default: 64.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        ParamSpec {
            name: "rate",
            label: "Rate",
            description: "How many steps the orbit takes per second. At the default an orbit of 64 steps takes \
                          about a third of a second.",
            min: 1.0,
            max: 2_000.0,
            default: 200.0,
            unit: "Hz",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic(),
    ],
    role: ModuleRole::Dsp(|config| Box::new(EscapeTimeFractal::new(config))),
    panel: Panel::new(
        16,
        9,
        &[
            // An orbit's steps are points, not a path: dots.
            Widget::xy_scope(0, 0, "orbit_x", "orbit_y")
                .trail_cycles("rate", SCOPE_STEPS)
                .dots()
                .captioned("")
                .wide(9),
            Widget::select(9, 0, "set").wide(7),
            Widget::readout_text(9, 3, 7, "count", count_text),
            Widget::light(0, 0, "escape").beside("escape"),
            Widget::knob(2, 6, "zoom"),
            Widget::knob(6, 6, "rate"),
            Widget::number(10, 6, "limit").wide(4),
        ],
    ),
    displays: &[
        DisplaySpec {
            name: "escape",
            label: "Escape",
            description: "Flashes each time an orbit escapes.",
            kind: DisplayKind::Trigger,
            range: DisplayRange::UNIT,
            text: None,
        },
        DisplaySpec {
            name: "count",
            label: "Count",
            description: "The Count output: how many steps the last orbit stayed before it escaped, as a share of \
                          Limit, or exactly 1 when it stayed inside.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 1.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 2 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// How many steps of the orbit the scope shows: the highest Limit, so a whole
/// orbit always shows (living-systems.md, Escape-time fractal, rule 4).
const SCOPE_STEPS: u16 = 256;

/// The Set choice that adds Julia X and Y: the last.
const OWN_C: u32 = 5;

/// The fixed numbers of the named Julia sets, in Set's order after
/// Mandelbrot, as (real, imaginary). Each is worked out from first
/// principles (the tests check each):
///
/// - Rabbit: the centre of the period-3 bulb above the main cardioid, where
///   `0` comes back to itself in 3 steps: the root of
///   `c^3 + 2c^2 + c + 1 = 0` with a positive imaginary part.
/// - Dendrite: `i`, where the orbit of `0` lands on a cycle of 2 and never
///   escapes, though `0` is not on the cycle: `0, i, -1 + i, -i, -1 + i`.
/// - San Marco: `-3/4`, where the main cardioid meets the period-2 disc.
/// - Siegel disk: the main cardioid's edge at the golden-mean angle,
///   `c = e^(iθ)/2 - e^(2iθ)/4` with `θ = 2π (sqrt 5 - 1)/2`.
const NAMED: [(f64, f64); 4] = [
    (-0.122_561_166_876_653_62, 0.744_861_766_619_744_2),
    (0.0, 1.0),
    (-0.75, 0.0),
    (-0.390_540_870_218_4, -0.586_787_907_346_968_7),
];

/// The Count readout: "0.42", or "1.00, inside" when the last orbit
/// reached Limit without escaping.
fn count_text(read: &PanelRead<'_>) -> String {
    let count = read.displays[EscapeTimeFractal::COUNT_DISPLAY];
    if !count.is_finite() {
        "--".to_string()
    } else if count >= 1.0 {
        "1.00, inside".to_string()
    } else {
        format!("{count:.2}")
    }
}

/// State for `core.pattern.escape-time`.
#[derive(Clone)]
struct EscapeTimeFractal {
    orbit: Orbit,
    /// The parameters as set, in descriptor order.
    params: [f32; 8],
    sample_rate: f32,
    /// Whether an orbit escaped since the light last read it.
    escaped: BlockFlag,
    /// The last frame's Count, for the readout.
    count: f32,
}

impl EscapeTimeFractal {
    const SET: usize = param_index!(ESCAPE_TIME, "set");
    const CENTRE_X: usize = param_index!(ESCAPE_TIME, "centre_x");
    const CENTRE_Y: usize = param_index!(ESCAPE_TIME, "centre_y");
    const ZOOM: usize = param_index!(ESCAPE_TIME, "zoom");
    const JULIA_X: usize = param_index!(ESCAPE_TIME, "julia_x");
    const JULIA_Y: usize = param_index!(ESCAPE_TIME, "julia_y");
    const LIMIT: usize = param_index!(ESCAPE_TIME, "limit");
    const RATE: usize = param_index!(ESCAPE_TIME, "rate");
    /// The Count readout's display value.
    const COUNT_DISPLAY: usize = 1;

    /// An orbit not yet started, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            orbit: Orbit::new(),
            params: core::array::from_fn(|i| ESCAPE_TIME.params[i].default),
            sample_rate: config.sample_rate,
            escaped: BlockFlag::default(),
            count: 0.0,
        }
    }
}

/// `value` in `min..=max`, or `fallback` when it is not a finite number.
fn guarded(value: f32, min: f32, max: f32, fallback: f32) -> f64 {
    f64::from(if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    })
}

/// `value` in -1 to 1, or 0 when it is not a finite number.
fn probe(value: f32) -> f64 {
    guarded(value, -1.0, 1.0, 0.0)
}

impl Module for EscapeTimeFractal {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let readers: [_; 8] = core::array::from_fn(|k| io.param(k));
        let ([x, y], [count, escape, orbit_x, orbit_y]) = io.split::<2, 4>();
        let rate = f64::from(self.sample_rate);
        let spec = |k: usize| &ESCAPE_TIME.params[k];
        for i in 0..x.len() {
            let at = |k: usize| readers[k].at_or(i, self.params[k]);
            let value = |k: usize| guarded(at(k), spec(k).min, spec(k).max, spec(k).default);
            let set = match value(Self::SET).round() as u32 {
                0 => Set::Mandelbrot,
                OWN_C => Set::Julia(value(Self::JULIA_X), value(Self::JULIA_Y)),
                named => {
                    let (x, y) = NAMED[(named as usize - 1).min(NAMED.len() - 1)];
                    Set::Julia(x, y)
                }
            };
            let span = 2.0 / value(Self::ZOOM);
            let point = (
                value(Self::CENTRE_X) + probe(x[i]) * span,
                value(Self::CENTRE_Y) + probe(y[i]) * span,
            );
            let limit = value(Self::LIMIT).round() as u32;
            let tick = self.orbit.tick(value(Self::RATE) / rate, set, point, limit);
            self.escaped.record(tick.escaped);
            count[i] = tick.count as f32;
            self.count = count[i];
            escape[i] = trigger(tick.escaped);
            orbit_x[i] = (tick.z.0 * 0.5).clamp(-1.0, 1.0) as f32;
            orbit_y[i] = (tick.z.1 * 0.5).clamp(-1.0, 1.0) as f32;
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.escaped.take();
        values[Self::COUNT_DISPLAY] = self.count;
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if let Some(slot) = self.params.get_mut(index) {
            *slot = value;
        }
    }

    /// No orbit yet: the next frame starts one at the point (live patching
    /// spec, rule 7).
    fn reset(&mut self) {
        self.orbit.reset();
        self.escaped.clear();
        self.count = 0.0;
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &ESCAPE_TIME,
];

#[cfg(test)]
mod tests;
