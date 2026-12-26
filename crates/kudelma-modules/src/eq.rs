//! EQ (MT-EQ-01): a low cut, a low shelf, a mid band, a high shelf, and a high
//! cut, in that order. Spec: `docs/design/dynamics-eq-crossover.md`. The
//! algorithms are in [`kudelma_dsp::filter::eq`].

use crate::cached::Cached;
use kudelma_core::signal::pitch;
use kudelma_core::{
    Channels, FaceDraw, FaceKind, FaceSpec, Handle, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, ResponseAxis, SignalType, Widget,
    param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::filter::eq::{BUTTERWORTH_Q, Coefficients, Cut, CutCoefficients, CutSide, CutSlope, Section, Shape};
use kudelma_rt::Smoothed;

/// A frequency parameter, logarithmic and smoothed.
const fn frequency(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    min: f32,
    max: f32,
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min,
        max,
        default,
        unit: "Hz",
        options: ParamOptions::DEFAULT,
    }
    .logarithmic()
    .smooth(0.005)
}

/// A gain parameter, from -24 to 24 dB and smoothed.
const fn gain(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: -24.0,
        max: 24.0,
        default: 0.0,
        unit: "dB",
        options: ParamOptions::DEFAULT,
    }
    .signed()
    .smooth(0.005)
}

/// A cut's slope parameter.
const fn slope(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 2.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Off", "12", "24"])
    .off_is_a_choice(
        "A cut's two slopes are amounts, so this is to be a switch and a two-way box. \
         One list keeps the five sections in one row until then.",
    )
}

/// `core.filter.eq`: five sections that shape the balance of frequencies.
pub static EQ: ModuleDescriptor = ModuleDescriptor {
    id: "core.filter.eq",
    version: 1,
    name: "EQ",
    category: "Filter",
    family: kudelma_core::Family::FiltersAndEffects,
    description: "Shapes the balance of frequencies with two cuts, two shelves, and a mid band.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        signal: SignalType::Audio,
        description: "The signal to shape.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "The shaped signal.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        frequency(
            "low_cut",
            "Low cut",
            "Removes what is below this frequency.",
            10.0,
            1_000.0,
            40.0,
        ),
        slope("low_slope", "Low slope", "How steep the low cut is, or Off."),
        frequency(
            "low_freq",
            "Low freq",
            "The low shelf changes what is below this frequency.",
            20.0,
            2_000.0,
            120.0,
        ),
        gain("low_gain", "Low gain", "How much the low shelf raises or lowers."),
        frequency(
            "mid_freq",
            "Mid freq",
            "The centre of the mid band.",
            40.0,
            16_000.0,
            1_000.0,
        ),
        gain(
            "mid_gain",
            "Mid gain",
            "How much the mid band raises or lowers at its centre.",
        ),
        ParamSpec {
            name: "mid_q",
            label: "Mid Q",
            description: "How narrow the mid band is.",
            min: 0.1,
            max: 10.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .logarithmic()
        .smooth(0.005),
        frequency(
            "high_freq",
            "High freq",
            "The high shelf changes what is above this frequency.",
            1_000.0,
            20_000.0,
            8_000.0,
        ),
        gain("high_gain", "High gain", "How much the high shelf raises or lowers."),
        frequency(
            "high_cut",
            "High cut",
            "Removes what is above this frequency.",
            1_000.0,
            20_000.0,
            16_000.0,
        ),
        slope("high_slope", "High slope", "How steep the high cut is, or Off."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Eq::new(config))),
    panel: Panel::new(
        17,
        15,
        &[
            Widget::face(0, 0, 17, 6, &EQ_FACE),
            Widget::symbol(0, 6, "low_cut", crate::symbols::SYMBOL_LOWCUT).wide(4),
            Widget::symbol(4, 6, "low_freq", crate::symbols::SYMBOL_LOWSHELF),
            Widget::symbol(7, 6, "mid_freq", crate::symbols::SYMBOL_BELL),
            Widget::symbol(10, 6, "high_freq", crate::symbols::SYMBOL_HIGHSHELF),
            Widget::symbol(13, 6, "high_cut", crate::symbols::SYMBOL_HIGHCUT).wide(4),
            Widget::select(0, 9, "low_slope").wide(4),
            Widget::knob(4, 9, "low_gain").captioned("Gain"),
            Widget::knob(7, 9, "mid_gain").captioned("Gain"),
            Widget::knob(10, 9, "high_gain").captioned("Gain"),
            Widget::select(13, 9, "high_slope").wide(4),
            Widget::knob(7, 12, "mid_q"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::EFFECT)],
};

/// The slope for a parameter value, or `None` for Off.
#[inline]
fn slope_of(value: f32) -> Option<CutSlope> {
    match value as u32 {
        0 => None,
        1 => Some(CutSlope::Db12),
        _ => Some(CutSlope::Db24),
    }
}

/// The highest corner frequency, as a share of the sample rate.
const TOP_OF_RATE: f32 = 0.49;

/// EQ's face: its one response, with a handle for each section, in section
/// order. The cuts have no gain, so their handles move along the frequency
/// only (module-faces.md, The response curve's handle).
static EQ_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[
        Handle::along("low_cut"),
        Handle::both("low_freq", "low_gain"),
        Handle::both("mid_freq", "mid_gain"),
        Handle::both("high_freq", "high_gain"),
        Handle::along("high_cut"),
    ],
    reads: &[],
    mode: None,
    draws: FaceDraw::ResponseCurve {
        responses: &["out"],
        magnitude: response_db,
        axis: ResponseAxis::Level([-24.0, 24.0]),
        every_response: false,
        peaks: None,
        turns: None,
        whole: None,
        follows_scale: false,
        stand: None,
        line: None,
    },
};

/// The gain at `at_hz`, in dB, for the face. It adds up the digital response
/// of the same five sections at this sample rate, so it shows what the
/// filters do near the top of the range
/// (`docs/learn/filters-near-half-the-sample-rate.md`).
fn response_db(params: &[f32], response: usize, at_hz: f32, sample_rate: f32) -> f32 {
    if response != 0 || params.len() != EQ.params.len() {
        return f32::NAN;
    }
    // The same limit as the audio.
    // `max` takes a NaN to its floor, which `clamp` would pass on.
    let corner = |index: usize| params[index].max(1.0).min(sample_rate * TOP_OF_RATE);
    let cut = |side: CutSide, index: usize, slope: usize| {
        slope_of(params[slope]).map_or(0.0, |slope| side.gain_db(corner(index), slope, at_hz, sample_rate))
    };
    let shape = |shape: Shape| shape.gain_db(at_hz, sample_rate);
    cut(CutSide::Low, Eq::LOW_CUT, Eq::LOW_SLOPE)
        + shape(low_shelf(corner(Eq::LOW_FREQ), params[Eq::LOW_GAIN]))
        + shape(Shape::Bell {
            hz: corner(Eq::MID_FREQ),
            gain_db: params[Eq::MID_GAIN],
            q: params[Eq::MID_Q],
        })
        + shape(high_shelf(corner(Eq::HIGH_FREQ), params[Eq::HIGH_GAIN]))
        + cut(CutSide::High, Eq::HIGH_CUT, Eq::HIGH_SLOPE)
}

/// One cut's state: its filters, how far each slope is blended in, and the
/// cutoff in pitch units.
#[derive(Clone, Copy)]
struct CutState {
    side: CutSide,
    filter: Cut,
    corner: Smoothed,
    slope: f32,
    /// How much of each slope is heard. The rest is the input.
    db12: Smoothed,
    db24: Smoothed,
    coefficients: Cached<f32, CutCoefficients>,
}

/// A smoothed frequency in pitch units, so a sweep sounds even.
fn pitch_smoother(index: usize, rate: f32) -> Smoothed {
    let param = &EQ.params[index];
    Smoothed::new(pitch::from_hz(param.default), rate, param.options.smooth_seconds)
}

impl CutState {
    /// A cut with the defaults of its parameters.
    fn new(side: CutSide, corner: usize, rate: f32) -> Self {
        let hz = EQ.params[corner].default;
        Self {
            side,
            filter: Cut::new(),
            corner: pitch_smoother(corner, rate),
            slope: 0.0,
            db12: Smoothed::new(0.0, rate, 0.005),
            db24: Smoothed::new(0.0, rate, 0.005),
            coefficients: Cached::new(hz, |hz| CutCoefficients::new(side, hz, rate)),
        }
    }

    /// Aims the blend at a slope value.
    #[inline]
    fn aim(&mut self, value: f32) {
        let slope = slope_of(value);
        self.db12
            .set_target(if slope == Some(CutSlope::Db12) { 1.0 } else { 0.0 });
        self.db24
            .set_target(if slope == Some(CutSlope::Db24) { 1.0 } else { 0.0 });
    }

    /// One frame.
    #[inline]
    fn tick(&mut self, x: f32, hz: f32, rate: f32) -> f32 {
        let side = self.side;
        let coefficients = self.coefficients.get(hz, |hz| CutCoefficients::new(side, hz, rate));
        let outputs = self.filter.tick(x, coefficients);
        let (db12, db24) = (self.db12.tick(), self.db24.tick());
        x * (1.0 - db12 - db24) + outputs.db12 * db12 + outputs.db24 * db24
    }

    /// Clears the filters and snaps the blend and the cutoff to their targets.
    fn reset(&mut self) {
        self.filter.reset();
        self.corner.reset(self.corner.target());
        self.db12.reset(self.db12.target());
        self.db24.reset(self.db24.target());
    }
}

/// State for `core.filter.eq`.
#[derive(Clone)]
struct Eq {
    sample_rate: f32,
    low_cut: CutState,
    high_cut: CutState,
    low: Section,
    mid: Section,
    high: Section,
    low_freq: Smoothed,
    mid_freq: Smoothed,
    high_freq: Smoothed,
    low_gain: Smoothed,
    mid_gain: Smoothed,
    high_gain: Smoothed,
    /// Mid Q as `log2`, so a glide spends equal time per octave of Q, as the
    /// engine's does when Q is modulated (modulation spec, rule 7).
    mid_q: Smoothed,
    /// The knob's exact Q. A settled band uses this, not a value that went
    /// through `log2` and back, so depth 0 adds nothing (rule 9).
    q: f32,
    low_coefficients: Cached<Shape, Coefficients>,
    mid_coefficients: Cached<Shape, Coefficients>,
    high_coefficients: Cached<Shape, Coefficients>,
}

/// A low shelf.
const fn low_shelf(hz: f32, gain_db: f32) -> Shape {
    Shape::LowShelf {
        hz,
        gain_db,
        q: BUTTERWORTH_Q,
    }
}

/// A high shelf.
const fn high_shelf(hz: f32, gain_db: f32) -> Shape {
    Shape::HighShelf {
        hz,
        gain_db,
        q: BUTTERWORTH_Q,
    }
}

impl Eq {
    const LOW_CUT: usize = param_index!(EQ, "low_cut");
    const LOW_SLOPE: usize = param_index!(EQ, "low_slope");
    const LOW_FREQ: usize = param_index!(EQ, "low_freq");
    const LOW_GAIN: usize = param_index!(EQ, "low_gain");
    const MID_FREQ: usize = param_index!(EQ, "mid_freq");
    const MID_GAIN: usize = param_index!(EQ, "mid_gain");
    const MID_Q: usize = param_index!(EQ, "mid_q");
    const HIGH_FREQ: usize = param_index!(EQ, "high_freq");
    const HIGH_GAIN: usize = param_index!(EQ, "high_gain");
    const HIGH_CUT: usize = param_index!(EQ, "high_cut");
    const HIGH_SLOPE: usize = param_index!(EQ, "high_slope");

    fn new(config: &ModuleConfig) -> Self {
        let rate = config.sample_rate;
        let params = EQ.params;
        let plain = |index: usize| Smoothed::new(params[index].default, rate, params[index].options.smooth_seconds);
        let default = |index: usize| params[index].default;
        let compute = move |shape| Coefficients::new(shape, rate);
        Self {
            sample_rate: rate,
            low_cut: CutState::new(CutSide::Low, Self::LOW_CUT, rate),
            high_cut: CutState::new(CutSide::High, Self::HIGH_CUT, rate),
            low: Section::new(),
            mid: Section::new(),
            high: Section::new(),
            low_freq: pitch_smoother(Self::LOW_FREQ, rate),
            mid_freq: pitch_smoother(Self::MID_FREQ, rate),
            high_freq: pitch_smoother(Self::HIGH_FREQ, rate),
            low_gain: plain(Self::LOW_GAIN),
            mid_gain: plain(Self::MID_GAIN),
            high_gain: plain(Self::HIGH_GAIN),
            mid_q: Smoothed::new(
                default(Self::MID_Q).log2(),
                rate,
                params[Self::MID_Q].options.smooth_seconds,
            ),
            q: default(Self::MID_Q),
            low_coefficients: Cached::new(low_shelf(default(Self::LOW_FREQ), default(Self::LOW_GAIN)), compute),
            mid_coefficients: Cached::new(
                Shape::Bell {
                    hz: default(Self::MID_FREQ),
                    gain_db: default(Self::MID_GAIN),
                    q: default(Self::MID_Q),
                },
                compute,
            ),
            high_coefficients: Cached::new(high_shelf(default(Self::HIGH_FREQ), default(Self::HIGH_GAIN)), compute),
        }
    }
}

impl Module for Eq {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let params = [
            io.param(Self::LOW_CUT),
            io.param(Self::LOW_SLOPE),
            io.param(Self::LOW_FREQ),
            io.param(Self::LOW_GAIN),
            io.param(Self::MID_FREQ),
            io.param(Self::MID_GAIN),
            io.param(Self::MID_Q),
            io.param(Self::HIGH_FREQ),
            io.param(Self::HIGH_GAIN),
            io.param(Self::HIGH_CUT),
            io.param(Self::HIGH_SLOPE),
        ];
        let rate = self.sample_rate;
        let top = rate * TOP_OF_RATE;
        // Hertz for a frame: the modulated value, or the glide. A bad value uses
        // the parameter's default for that frame, as NaN would stay in a filter.
        let hz_of = |index: usize, value: f32| {
            let hz = pitch::to_hz(value);
            let hz = if hz.is_nan() { EQ.params[index].default } else { hz };
            hz.clamp(1.0, top)
        };
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input).enumerate() {
            let x = kudelma_dsp::guard(x);
            let glide = |param: &kudelma_core::Param<'_>, smoothed: &mut Smoothed, index: usize| {
                hz_of(index, param.map_or(i, smoothed.tick(), pitch::from_hz))
            };
            self.low_cut.aim(params[1].at_or(i, self.low_cut.slope));
            let low_cut = glide(&params[0], &mut self.low_cut.corner, Self::LOW_CUT);
            let low_freq = glide(&params[2], &mut self.low_freq, Self::LOW_FREQ);
            let low_gain = params[3].at_or(i, self.low_gain.tick());
            let mid_freq = glide(&params[4], &mut self.mid_freq, Self::MID_FREQ);
            let mid_gain = params[5].at_or(i, self.mid_gain.tick());
            let gliding_q = self.mid_q.tick();
            let base_q = if self.mid_q.current() == self.mid_q.target() {
                self.q
            } else {
                gliding_q.exp2()
            };
            let mid_q = params[6].at_or(i, base_q);
            let high_freq = glide(&params[7], &mut self.high_freq, Self::HIGH_FREQ);
            let high_gain = params[8].at_or(i, self.high_gain.tick());
            let high_cut = glide(&params[9], &mut self.high_cut.corner, Self::HIGH_CUT);
            self.high_cut.aim(params[10].at_or(i, self.high_cut.slope));

            let compute = |shape| Coefficients::new(shape, rate);
            let y = self.low_cut.tick(x, low_cut, rate);
            let y = self
                .low
                .tick(y, self.low_coefficients.get(low_shelf(low_freq, low_gain), compute));
            let bell = Shape::Bell {
                hz: mid_freq,
                gain_db: mid_gain,
                q: mid_q,
            };
            let y = self.mid.tick(y, self.mid_coefficients.get(bell, compute));
            let y = self
                .high
                .tick(y, self.high_coefficients.get(high_shelf(high_freq, high_gain), compute));
            *out = self.high_cut.tick(y, high_cut, rate);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::LOW_CUT => self.low_cut.corner.set_target(pitch::from_hz(value)),
            Self::LOW_SLOPE => self.low_cut.slope = value,
            Self::LOW_FREQ => self.low_freq.set_target(pitch::from_hz(value)),
            Self::LOW_GAIN => self.low_gain.set_target(value),
            Self::MID_FREQ => self.mid_freq.set_target(pitch::from_hz(value)),
            Self::MID_GAIN => self.mid_gain.set_target(value),
            Self::MID_Q => {
                self.mid_q.set_target(value.log2());
                self.q = value;
            }
            Self::HIGH_FREQ => self.high_freq.set_target(pitch::from_hz(value)),
            Self::HIGH_GAIN => self.high_gain.set_target(value),
            Self::HIGH_CUT => self.high_cut.corner.set_target(pitch::from_hz(value)),
            Self::HIGH_SLOPE => self.high_cut.slope = value,
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            // The frequencies glide in pitch. The engine glides in the knob's
            // position, which is also logarithmic, so the paths match.
            Self::LOW_CUT => self.low_cut.corner.gliding().map(pitch::to_hz),
            Self::LOW_FREQ => self.low_freq.gliding().map(pitch::to_hz),
            Self::LOW_GAIN => self.low_gain.gliding(),
            Self::MID_FREQ => self.mid_freq.gliding().map(pitch::to_hz),
            Self::MID_GAIN => self.mid_gain.gliding(),
            Self::MID_Q => self.mid_q.gliding().map(f32::exp2),
            Self::HIGH_FREQ => self.high_freq.gliding().map(pitch::to_hz),
            Self::HIGH_GAIN => self.high_gain.gliding(),
            Self::HIGH_CUT => self.high_cut.corner.gliding().map(pitch::to_hz),
            _ => None,
        }
    }

    fn reset(&mut self) {
        // The cuts aim from their slopes first, so the blends snap to them.
        let (low, high) = (self.low_cut.slope, self.high_cut.slope);
        self.low_cut.aim(low);
        self.high_cut.aim(high);
        self.low_cut.reset();
        self.high_cut.reset();
        self.low.reset();
        self.mid.reset();
        self.high.reset();
        for smoothed in [
            &mut self.low_freq,
            &mut self.mid_freq,
            &mut self.high_freq,
            &mut self.low_gain,
            &mut self.mid_gain,
            &mut self.high_gain,
            &mut self.mid_q,
        ] {
            smoothed.reset(smoothed.target());
        }
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &EQ,
];
