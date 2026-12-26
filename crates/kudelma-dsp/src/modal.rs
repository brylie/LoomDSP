//! A bank of modes that rings like a body (sound-sources.md, Modal
//! resonator).
//!
//! A body that vibrates rings as a sum of modes, each a sine at its own
//! frequency that dies away at its own rate (J. O. Smith, *Physical Audio
//! Signal Processing*, 2010, modal synthesis). Each mode here is a two-pole
//! resonator, `y[n] = 2r cos θ · y[n−1] − r² · y[n−2] + sin θ · e[n]`, whose
//! answer to an impulse is `rⁿ sin((n+1)θ)`: a sine of height 1 that falls
//! away. A [`Body`] sets the modes' frequency ratios and their shapes, how
//! loud each rings where the body is struck (N. H. Fletcher and T. D.
//! Rossing, *The Physics of Musical Instruments*, 2nd ed., 1998; P. M. Morse,
//! *Vibration and Sound*, 1948).

use core::f64::consts::PI;

/// The most modes a [`Bank`] rings.
pub const MOST_MODES: usize = 32;

/// The highest a mode may ring, as a share of the sample rate: the filters'
/// own limit (filters.md, rule 2). A mode at or above it is silent.
pub const HIGHEST_SHARE: f64 = 0.45;

/// A mode's state smaller than this is set to 0, so a ring ends in exact
/// silence and never runs on subnormal numbers (filters.md, rule 6).
pub const FLUSH: f64 = 1e-20;

/// `ln(1000)`: a decay rate of `LN_1000 / T` falls 60 dB in `T` seconds.
const LN_1000: f64 = 6.907_755_278_982_137;

/// The roots `β` of `cos β cosh β = 1`, the free-free bar's modes (Morse).
/// Found to 50 digits by bisection, then rounded.
const BAR_BETA: [f64; MOST_MODES] = [
    4.730040744862704,
    7.853204624095838,
    10.995607838001671,
    14.137165491257464,
    17.27875965739948,
    20.42035224562606,
    23.561944902040455,
    26.703537555508188,
    29.845130209103253,
    32.98672286269282,
    36.128315516282626,
    39.269908169872416,
    42.411500823462205,
    45.553093477052,
    48.6946861306418,
    51.83627878423159,
    54.977871437821385,
    58.119464091411174,
    61.26105674500097,
    64.40264939859077,
    67.54424205218055,
    70.68583470577035,
    73.82742735936014,
    76.96902001294994,
    80.11061266653972,
    83.25220532012952,
    86.39379797371932,
    89.53539062730911,
    92.6769832808989,
    95.81857593448869,
    98.96016858807849,
    102.10176124166829,
];

/// The zeros `j_mn` of the Bessel functions `J_m`, the circular membrane's
/// modes (Morse), the 32 lowest in order, each with its `m`.
/// Found to 50 digits by bisection on the power series, then rounded.
const MEMBRANE: [(f64, u32); MOST_MODES] = [
    (2.404825557695773, 0),
    (3.8317059702075125, 1),
    (5.135622301840683, 2),
    (5.520078110286311, 0),
    (6.380161895923983, 3),
    (7.015586669815619, 1),
    (7.588342434503804, 4),
    (8.417244140399864, 2),
    (8.653727912911013, 0),
    (8.771483815959954, 5),
    (9.76102312998167, 3),
    (9.936109524217684, 6),
    (10.173468135062722, 1),
    (11.064709488501185, 4),
    (11.086370019245084, 7),
    (11.619841172149059, 2),
    (11.791534439014281, 0),
    (12.225092264004655, 8),
    (12.338604197466944, 5),
    (13.015200721698434, 3),
    (13.323691936314223, 1),
    (13.35430047743533, 9),
    (13.589290170541217, 6),
    (14.37253667161759, 4),
    (14.475500686554541, 10),
    (14.795951782351262, 2),
    (14.821268727013171, 7),
    (14.930917708487787, 0),
    (15.589847884455486, 11),
    (15.70017407971167, 5),
    (16.03777419088771, 8),
    (16.223466160318768, 3),
];

/// The 32 lowest values of `m² + n²` with `m` and `n` from 1, the square
/// simply supported plate's modes, each counted once.
const PLATE_SUM: [u32; MOST_MODES] = [
    2,
    5,
    8,
    10,
    13,
    17,
    18,
    20,
    25,
    26,
    29,
    32,
    34,
    37,
    40,
    41,
    45,
    50,
    52,
    53,
    58,
    61,
    65,
    68,
    72,
    73,
    74,
    80,
    82,
    85,
    89,
    90,
];

/// The kind of body the modes ring like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// A string fixed at both ends: whole-number ratios.
    String,
    /// A bar free at both ends.
    Bar,
    /// A square plate, simply supported at its edges.
    Plate,
    /// A circular membrane, fixed at its rim.
    Membrane,
    /// A tube closed at one end: odd ratios.
    Tube,
}

impl Body {
    /// Every body, in the order of the module's select list.
    pub const ALL: [Self; 5] = [Self::String, Self::Bar, Self::Plate, Self::Membrane, Self::Tube];

    /// The frequency of mode `k` (from 0) as a ratio to mode 0's. The ratios
    /// rise with `k`.
    #[inline]
    pub fn ratio(self, k: usize) -> f64 {
        let k = k.min(MOST_MODES - 1);
        match self {
            Self::String => (k + 1) as f64,
            Self::Tube => (2 * k + 1) as f64,
            Self::Bar => {
                let r = BAR_BETA[k] / BAR_BETA[0];
                r * r
            }
            Self::Plate => f64::from(PLATE_SUM[k]) / 2.0,
            Self::Membrane => MEMBRANE[k].0 / MEMBRANE[0].0,
        }
    }

    /// Mode `k`'s shape at position `p`, from 0 at the edge to 0.5 in the
    /// middle: how loud it rings when struck there, from −1 to 1 or so.
    #[inline]
    pub fn shape(self, k: usize, p: f64) -> f64 {
        let k = k.min(MOST_MODES - 1);
        match self {
            Self::String => ((k + 1) as f64 * PI * p).sin(),
            Self::Tube => ((2 * k + 1) as f64 * PI * p / 2.0).sin(),
            Self::Bar => beam(BAR_BETA[k], p) / 2.0,
            Self::Plate => plate(PLATE_SUM[k], p),
            Self::Membrane => {
                let (zero, m) = MEMBRANE[k];
                bessel(m, zero * (1.0 - 2.0 * p))
            }
        }
    }
}

/// The free-free beam's shape for root `β` at `x` from 0 to 1, which is 2 at
/// the ends: `cos βx − σ sin βx + cosh βx − σ sinh βx`, with
/// `σ = (cosh β − cos β) / (sinh β − sin β)`. The hyperbolic part is written
/// with `1 − σ`, found without subtracting two huge numbers, so it stays
/// exact for the high modes too.
#[inline]
pub fn beam(beta: f64, x: f64) -> f64 {
    let below = beta.sinh() - beta.sin();
    let one_less = (beta.cos() - beta.sin() - (-beta).exp()) / below;
    let sigma = 1.0 - one_less;
    let bx = beta * x;
    bx.cos() - sigma * bx.sin() + (one_less * bx.exp() + (1.0 + sigma) * (-bx).exp()) / 2.0
}

/// The square plate's shape on its diagonal at `p`, summed over every
/// `(m, n)` with `m² + n² = sum`, which ring at one frequency.
#[inline]
fn plate(sum: u32, p: f64) -> f64 {
    let mut total = 0.0;
    for m in 1..=9u32 {
        for n in 1..=9u32 {
            if m * m + n * n == sum {
                total += (f64::from(m) * PI * p).sin() * (f64::from(n) * PI * p).sin();
            }
        }
    }
    total
}

/// The Bessel function `J_m(x)` from its power series,
/// `Σ (−1)^k (x/2)^(2k+m) / (k! (k+m)!)` (Morse). Exact to about
/// 10⁻¹¹ for the `x` the membrane uses, below 17.
#[inline]
pub fn bessel(m: u32, x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = 1.0;
    for i in 1..=m {
        term *= half / f64::from(i);
    }
    let mut sum = term;
    for k in 1..=80u32 {
        term *= -half * half / (f64::from(k) * f64::from(k + m));
        sum += term;
        if f64::from(k) > half && term.abs() < 1e-18 {
            break;
        }
    }
    sum
}

/// Mode `ratio`'s decay rate in nepers a second, for a first mode that falls
/// 60 dB in `decay` seconds: `σ₁ (1 − d + d · ratio²)`. At damping 0 every
/// mode falls alike; at 1 the rate grows with the square of the frequency,
/// the form of real losses (J. Bensa et al., *JASA* 114(2), 2003).
#[inline]
pub fn decay_rate(decay: f64, damping: f64, ratio: f64) -> f64 {
    LN_1000 / decay * (1.0 - damping + damping * ratio * ratio)
}

/// How long mode `ratio` takes to fall 60 dB, in seconds, for a first mode
/// that takes `decay`: what [`decay_rate`] means for the ear.
#[inline]
pub fn ring_seconds(decay: f64, damping: f64, ratio: f64) -> f64 {
    LN_1000 / decay_rate(decay, damping, ratio)
}

/// What a [`Bank`] rings like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The body.
    pub body: Body,
    /// How many modes ring, from 1 to [`MOST_MODES`].
    pub modes: usize,
    /// The first mode's frequency, in hertz.
    pub hz: f64,
    /// The first mode's time to fall 60 dB, in seconds.
    pub decay: f64,
    /// How much faster higher modes die, from 0 to 1.
    pub damping: f64,
    /// Where the body is struck, from 0 at its edge to 0.5 in its middle.
    pub position: f64,
}

/// A bank of up to [`MOST_MODES`] two-pole resonators.
#[derive(Debug, Clone, Copy)]
pub struct Bank {
    y1: [f64; MOST_MODES],
    y2: [f64; MOST_MODES],
    a1: [f64; MOST_MODES],
    a2: [f64; MOST_MODES],
    /// `sin θ`: an impulse of 1 rings at height 1.
    b: [f64; MOST_MODES],
    /// `(1 − r) · |1 − r e^(−2jθ)| / sin θ`, the inverse of the gain at the mode's frequency:
    /// a sine at the mode's frequency comes out at its own level.
    input: [f64; MOST_MODES],
    /// Each mode's shape at the position.
    gain: [f64; MOST_MODES],
    /// `1 / Σ |gain|` over the modes that ring, or 0.
    scale: f64,
    /// How many modes ring: the first `live`, as the ratios rise.
    live: usize,
    settings: Option<Settings>,
    rate: f64,
}

impl Default for Bank {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl Bank {
    /// A silent bank with no settings yet.
    #[inline]
    pub fn new() -> Self {
        Self {
            y1: [0.0; MOST_MODES],
            y2: [0.0; MOST_MODES],
            a1: [0.0; MOST_MODES],
            a2: [0.0; MOST_MODES],
            b: [0.0; MOST_MODES],
            input: [0.0; MOST_MODES],
            gain: [0.0; MOST_MODES],
            scale: 0.0,
            live: 0,
            settings: None,
            rate: 0.0,
        }
    }

    /// How many modes ring now.
    #[inline]
    pub fn live(&self) -> usize {
        self.live
    }

    /// How loud the loudest mode of a strike rings, before the scale.
    #[inline]
    fn loudest(&self) -> f64 {
        self.gain.iter().fold(0.0_f64, |most, gain| most.max(gain.abs()))
    }

    /// How loud a strike makes each mode ring into `out`, the first mode
    /// first, where 1 is the loudest. A mode that cannot ring is 0.
    #[inline]
    pub fn strike_levels(&self, out: &mut [f32]) {
        out.fill(0.0);
        let loudest = self.loudest();
        if loudest <= 0.0 {
            return;
        }
        for (out, gain) in out.iter_mut().zip(&self.gain).take(self.live) {
            *out = (gain.abs() / loudest) as f32;
        }
    }

    /// How loud each mode rings now into `out`, the first mode first, where 1
    /// is the loudest mode of one strike. A mode that does not ring is 0.
    ///
    /// Between strikes a mode is `A rⁿ sin(θn + φ)`. Its last two frames give
    /// the sine part and the cosine part of that turn, and so its height,
    /// wherever in the turn it is. So the level falls smoothly and never
    /// swings with the wave.
    #[inline]
    pub fn levels(&self, out: &mut [f32]) {
        out.fill(0.0);
        let loudest = self.loudest();
        if loudest <= 0.0 {
            return;
        }
        for (k, out) in out.iter_mut().enumerate().take(self.live) {
            let r = self.a2[k].sqrt();
            let sine = self.y1[k];
            let cosine = (sine * self.a1[k] / (2.0 * r) - r * self.y2[k]) / self.b[k];
            let level = sine.hypot(cosine) * self.gain[k].abs() / loudest;
            *out = if level.is_finite() { level as f32 } else { 0.0 };
        }
    }

    /// Stops every mode.
    #[inline]
    pub fn clear(&mut self) {
        self.y1 = [0.0; MOST_MODES];
        self.y2 = [0.0; MOST_MODES];
    }

    /// Sets what the bank rings like, at `rate` frames a second. It
    /// computes again only what changed. A change of body stops every mode;
    /// a mode that falls silent, by a smaller `modes` or by reaching
    /// [`HIGHEST_SHARE`] of the rate, is stopped too. Settings that are not
    /// finite, or out of range, are refused and the last good ones stay.
    #[inline]
    pub fn set(&mut self, settings: Settings, rate: f64) {
        let good = settings.hz.is_finite()
            && settings.hz > 0.0
            && settings.decay.is_finite()
            && settings.decay > 0.0
            && (0.0..=1.0).contains(&settings.damping)
            && (0.0..=0.5).contains(&settings.position)
            && (1..=MOST_MODES).contains(&settings.modes)
            && rate.is_finite()
            && rate > 0.0;
        if !good || (self.settings == Some(settings) && self.rate == rate) {
            return;
        }
        let last = self.settings;
        if last.is_some_and(|last| last.body != settings.body) {
            self.clear();
        }
        let body = settings.body;
        let live = (0..settings.modes)
            .take_while(|&k| settings.hz * body.ratio(k) < HIGHEST_SHARE * rate)
            .count();
        for k in live..MOST_MODES {
            self.y1[k] = 0.0;
            self.y2[k] = 0.0;
        }
        let shapes_changed = last
            .is_none_or(|last| last.body != body || last.modes != settings.modes || last.position != settings.position)
            || live != self.live;
        if shapes_changed {
            let mut total = 0.0;
            for (k, gain) in self.gain.iter_mut().enumerate() {
                *gain = if k < live {
                    body.shape(k, settings.position)
                } else {
                    0.0
                };
                total += gain.abs();
            }
            self.scale = if total > 0.0 { 1.0 / total } else { 0.0 };
        }
        for k in 0..live {
            let ratio = body.ratio(k);
            let r = (-decay_rate(settings.decay, settings.damping, ratio) / rate).exp();
            let theta = 2.0 * PI * settings.hz * ratio / rate;
            self.a1[k] = 2.0 * r * theta.cos();
            self.a2[k] = r * r;
            self.b[k] = theta.sin();
            // The resonator's gain at θ is sin θ / ((1 − r) |1 − r e^(−2jθ)|),
            // so `input` is its inverse. At a high mode and a long decay
            // it is close to 2(1 − r); at a low mode with a short decay
            // the exact form keeps the gain at 1.
            self.input[k] = (1.0 - r) * (1.0 - 2.0 * r * (2.0 * theta).cos() + r * r).sqrt() / theta.sin();
        }
        self.live = live;
        self.settings = Some(settings);
        self.rate = rate;
    }

    /// One frame: `input` excites every mode, and `strike` adds an impulse
    /// of 1. Returns the modes' sum, scaled so a strike peaks near 1. A
    /// state that leaves the finite numbers stops every mode.
    #[inline]
    pub fn tick(&mut self, input: f64, strike: bool) -> f64 {
        let hit = if strike { 1.0 } else { 0.0 };
        let mut out = 0.0;
        for k in 0..self.live {
            let e = self.input[k] * input + hit;
            let mut y = self.a1[k] * self.y1[k] - self.a2[k] * self.y2[k] + self.b[k] * e;
            if y.abs() < FLUSH {
                y = 0.0;
            }
            self.y2[k] = self.y1[k];
            self.y1[k] = y;
            out += self.gain[k] * y;
        }
        if out.is_finite() {
            out * self.scale
        } else {
            self.clear();
            0.0
        }
    }
}

#[cfg(test)]
mod tests;
