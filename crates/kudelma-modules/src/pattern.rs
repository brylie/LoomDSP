//! Pattern modules: patterns found in numbers, read as they unfold
//! (docs/design/living-systems.md). The algorithms are in
//! `kudelma_dsp::systems`; these modules add ports, parameters, and guards.

mod fractal_face;

use fractal_face::Trail;
use kudelma_core::signal::trigger;
use kudelma_core::{
    BlockFlag, Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole,
    Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, StateSink,
    Widget, param_index,
};
use kudelma_dsp::systems::escape_time::{EscapeTime as Orbit, Set};

/// One coordinate of the point in the view, from edge to edge.
const fn place_param(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: -1.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .signed()
}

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
            description: "Added to the X setting: moves the point left and right of Centre. -1 to 1 spans the view at Zoom.",
            default: PortDefault::Value(0.0),
            range: PortRange::Span(-1.0, 1.0),
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "y",
            label: "Y",
            signal: SignalType::Modulation,
            description: "Added to the Y setting: moves the point down and up from Centre. -1 to 1 spans the view at Zoom.",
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
            description: "The middle of the view, left and right, from the set's own middle: at 0 the view is centred \
                          on -0.5 for Mandelbrot, and on 0 for a Julia set.",
            min: -2.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed(),
        ParamSpec {
            name: "centre_y",
            label: "Centre Y",
            description: "The middle of the view, down and up. At 0 the view is centred on the set.",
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
        place_param(
            "x",
            "X",
            "Where the point is in the view, left and right. The X jack adds to it.",
        ),
        place_param(
            "y",
            "Y",
            "Where the point is in the view, down and up. The Y jack adds to it.",
        ),
    ],
    role: ModuleRole::Dsp(|config| Box::new(EscapeTimeFractal::new(config))),
    panel: Panel::new(
        12,
        18,
        &[
            Widget::face(0, 0, 12, 12, &fractal_face::FACE),
            Widget::select(0, 12, "set").wide(8),
            Widget::number(8, 12, "limit").wide(4),
            Widget::knob(0, 15, "zoom"),
            Widget::knob(3, 15, "rate"),
            Widget::knob(6, 15, "x"),
            Widget::knob(9, 15, "y"),
            Widget::light(0, 0, "escape").beside("escape"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "escape",
        label: "Escape",
        description: "Flashes each time an orbit escapes.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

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

/// State for `core.pattern.escape-time`.
#[derive(Clone)]
struct EscapeTimeFractal {
    orbit: Orbit,
    /// The parameters as set, in descriptor order.
    params: [f32; 10],
    sample_rate: f32,
    /// Whether an orbit escaped since the light last read it.
    escaped: BlockFlag,
    /// The orbit's last places and the last frame's point, for the face.
    trail: Trail,
    point: (f64, f64),
    /// Frames since the face was last given a picture.
    unshown: u32,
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
    const X: usize = param_index!(ESCAPE_TIME, "x");
    const Y: usize = param_index!(ESCAPE_TIME, "y");
    /// Pictures a second for the face: one for each frame of a usual screen.
    const PICTURES: f32 = 60.0;

    /// An orbit not yet started, with every parameter at its default.
    fn new(config: &ModuleConfig) -> Self {
        Self {
            orbit: Orbit::new(),
            params: core::array::from_fn(|i| ESCAPE_TIME.params[i].default),
            sample_rate: config.sample_rate,
            escaped: BlockFlag::default(),
            trail: Trail::default(),
            point: (0.0, 0.0),
            unshown: 0,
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

/// Parameter `k` at `value`, held to its range.
fn setting(k: usize, value: f32) -> f64 {
    let spec = &ESCAPE_TIME.params[k];
    guarded(value, spec.min, spec.max, spec.default)
}

/// One coordinate of the point in the view: the setting and the jack added,
/// held to the view. One that is not a finite number is left out.
fn probe(set: f32, jack: f32) -> f64 {
    let sum: f64 = [set, jack].into_iter().filter(|v| v.is_finite()).map(f64::from).sum();
    sum.clamp(-1.0, 1.0)
}

/// The middle of a set on the real line, where Centre X at 0 puts the view.
/// The Mandelbrot set reaches from -2 to 1/4 there, and at -0.5 the view at
/// Zoom 1, from -2.5 to 1.5, holds all of it. A Julia set of `z^2 + c` is
/// even in `z`, so it is centred on 0. Up and down both are centred on 0.
fn middle(set: Set) -> f64 {
    match set {
        Set::Mandelbrot => -0.5,
        Set::Julia(..) => 0.0,
    }
}

/// The set a choice names, with Julia X and Y for Own c.
fn chosen(choice: f64, own: (f64, f64)) -> Set {
    match choice.round() as u32 {
        0 => Set::Mandelbrot,
        OWN_C => Set::Julia(own.0, own.1),
        named => {
            let (x, y) = NAMED[(named as usize - 1).min(NAMED.len() - 1)];
            Set::Julia(x, y)
        }
    }
}

impl Module for EscapeTimeFractal {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let readers: [_; 10] = core::array::from_fn(|k| io.param(k));
        let ([x, y], [count, escape, orbit_x, orbit_y]) = io.split::<2, 4>();
        let rate = f64::from(self.sample_rate);
        for i in 0..x.len() {
            let at = |k: usize| readers[k].at_or(i, self.params[k]);
            let value = |k: usize| setting(k, at(k));
            let set = chosen(value(Self::SET), (value(Self::JULIA_X), value(Self::JULIA_Y)));
            let span = 2.0 / value(Self::ZOOM);
            let point = (
                middle(set) + value(Self::CENTRE_X) + probe(at(Self::X), x[i]) * span,
                value(Self::CENTRE_Y) + probe(at(Self::Y), y[i]) * span,
            );
            let limit = value(Self::LIMIT).round() as u32;
            let tick = self.orbit.tick(value(Self::RATE) / rate, set, point, limit);
            self.escaped.record(tick.escaped);
            self.trail.follow(tick.z, tick.started);
            self.point = point;
            count[i] = tick.count as f32;
            escape[i] = trigger(tick.escaped);
            orbit_x[i] = (tick.z.0 * 0.5).clamp(-1.0, 1.0) as f32;
            orbit_y[i] = (tick.z.1 * 0.5).clamp(-1.0, 1.0) as f32;
        }
        self.unshown = self.unshown.saturating_add(x.len() as u32);
    }

    /// Gives the face one whole picture about 60 times a second: the point,
    /// then the orbit's last places, oldest first, those it has not taken
    /// yet not a number. They are places in the view at its settings, as the
    /// image is, so a modulated Zoom moves them and not the image. It only
    /// reads, so the sound is the same without it.
    fn state_points(&mut self, sink: &mut StateSink<'_>) {
        if (self.unshown as f32) < self.sample_rate / Self::PICTURES {
            return;
        }
        self.unshown = 0;
        let view = fractal_face::view(&self.params);
        sink.point(fractal_face::seen(&view, self.point));
        for place in self.trail.places() {
            sink.point(place.map_or([f32::NAN; 2], |place| fractal_face::seen(&view, place)));
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.escaped.take();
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
        self.trail = Trail::default();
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
