//! One string fixed at both ends, for a pluck to set in motion.
//!
//! A delay line one period long holds the wave that runs up and down the
//! string (K. Karplus and A. Strong, and D. A. Jaffe and J. O. Smith, *Computer
//! Music Journal* 7(2), 1983). Once round it passes:
//!
//! - **a loss filter**, two poles, set so that the first partial, a middle one,
//!   and a high one each die in the time asked for (V. Välimäki, J. Huopaniemi,
//!   M. Karjalainen, and Z. Jánosy, *J. Audio Eng. Soc.* 44(5), 1996, fit one
//!   pole to measured decays). One pole falls at once and then levels off. A
//!   real string's losses stay level and then rise, which two can follow;
//! - **all-pass filters** that let high partials go round a little faster, as a
//!   stiff string does (D. A. Jaffe and J. O. Smith, 1983; a chain of equal
//!   ones: S. A. Van Duyne and J. O. Smith, *Proc. ICMC*, 1994).
//!
//! The line is shortened by what the filters delay at the string's pitch, so
//! it plays in tune.

use crate::exact::{exp, exp_m1, ln};
use crate::filter::flushed;
use crate::interpolate::lagrange6;
use crate::ring::LN_1000;
use crate::share::{angle, far, sin_cos};
use core::f32::consts::{PI, TAU};

/// The fit of the losses reaches at least this partial, so that a high note is
/// fitted where it is bright.
pub const FEWEST: f32 = 4.0;

/// The time constant of the way to a new setting, in seconds.
const GLIDE: f32 = 0.004;

/// How many all-pass filters make the stiffness.
const STAGES: usize = 4;

/// What a string is like at one pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Make {
    /// The pitch of its first partial, in hertz.
    pub hz: f32,
    /// How long the first partial takes to fall by 60 dB, in seconds.
    pub ring: f32,
    /// The same for a partial near `middle_hz`.
    pub middle_ring: f32,
    /// The same for a partial near `high_hz`.
    pub high_ring: f32,
    /// The pitches of those partials, in hertz.
    pub middle_hz: f32,
    /// See `middle_hz`.
    pub high_hz: f32,
    /// How stiff it is: partial `n` is at `n hz sqrt((1 + B n²) / (1 + B))`.
    pub stiffness: f32,
}

/// The filters of one string.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Loop {
    /// Samples the delay line holds.
    delay: f32,
    /// The loss filter's gain.
    keep: f32,
    loss: Loss,
    /// The all-pass filters' coefficient.
    bend: f32,
}

/// How far a first-order all-pass filter delays a sine that turns `turn`
/// radians in each sample, in samples.
fn all_pass_delay(bend: f32, turn: f32) -> f32 {
    let (sin, cos) = sin_cos(turn);
    // The phase of (c + z⁻¹) / (1 + c z⁻¹).
    let above = angle(-sin, bend + cos);
    let below = angle(-bend * sin, 1.0 + bend * cos);
    (below - above) / turn
}

/// A filter of two poles, `1 / (p + q z⁻¹ + r z⁻²)`, which keeps the whole of a
/// steady value.
///
/// Its size is `|H|² = 1 / (1 + a x + b x²)`, where `x` is `4 sin²(w / 2)`. With
/// `a` and `b` of 0 or more it only ever falls, so a loop through a filter that
/// stands still never grows. A filter half of the way between two such ones can make a
/// wave larger, if the way is through `p`, `q`, and `r`. So a glide goes through
/// `top` and `second` instead: every filter on that way has an `a` and a `b` of 0 or
/// more too, because `top` is at least the root of `1 + 16 second²` at both ends, which
/// is a convex curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loss {
    /// One over its size at half the sample rate, the root of `1 + 4 a + 16 b`.
    top: f32,
    /// The root of `b`.
    second: f32,
    /// One over `p`, as a product is cheaper than a division at every sample.
    share: f32,
    q: f32,
    r: f32,
}

impl Default for Loss {
    #[inline]
    fn default() -> Self {
        Self::of(1.0, 0.0)
    }
}

/// `x` of a sine that turns `turn` radians in each sample.
fn bend_of(turn: f32) -> f32 {
    4.0 * sin_cos(0.5 * turn).0.powi(2)
}

impl Loss {
    /// The filter whose size falls by a factor of `exp(-drop)` from the sine
    /// `first` to each of two more, given as `(turn, drop)`. Where no filter
    /// that only falls meets both, one pole comes as near to the one as to the
    /// other, or the last is met alone.
    fn through(first: f32, middle: (f32, f32), high: (f32, f32)) -> Self {
        let near = bend_of(first);
        // a (x - k near) + b (x² - k near²) = k - 1, with k = exp(2 drop).
        let line = |(turn, drop): (f32, f32)| {
            let (x, over) = (bend_of(turn), exp_m1(2.0 * drop));
            let k = 1.0 + over;
            [x - k * near, x * x - k * near * near, over]
        };
        let [a1, b1, c1] = line(middle);
        let [a2, b2, c2] = line(high);
        let alone = |part: f32, over: f32| if part > 0.0 { (over / part).max(0.0) } else { 0.0 };
        let det = a1 * b2 - a2 * b1;
        let (a, b) = if middle.0 <= 1.01 * first || middle.0 >= 0.99 * high.0 || det.abs() < 1e-12 {
            (alone(a2, c2), 0.0)
        } else {
            let (a, b) = ((c1 * b2 - c2 * b1) / det, (a1 * c2 - a2 * c1) / det);
            if b < 0.0 {
                ((alone(a1, c1) * alone(a2, c2)).sqrt(), 0.0)
            } else if a < 0.0 {
                (0.0, alone(b2, c2))
            } else {
                (a, b)
            }
        };
        Self::of((1.0 + 4.0 * a + 16.0 * b).sqrt(), b.sqrt())
    }

    /// The filter of this `top` and `second`.
    #[inline]
    fn of(top: f32, second: f32) -> Self {
        // From the size at half the rate, p + r and q, and from b, p r.
        let b = second * second;
        let sum = 0.5 * (1.0 + top);
        let share = 2.0 / (sum + (sum * sum - 4.0 * b).max(0.0).sqrt());
        Self {
            top,
            second,
            share,
            q: 0.5 * (1.0 - top),
            r: b * share,
        }
    }

    /// The filter a `share` of the way from this one to `to`.
    #[inline]
    fn toward(&self, to: &Self, share: f32) -> Self {
        Self::of(
            self.top + share * (to.top - self.top),
            self.second + share * (to.second - self.second),
        )
    }

    /// The next sample of `wave`. `last` is what the filter gave last, and before
    /// that.
    #[inline]
    pub fn tick(&self, wave: f32, last: &mut [f32; 2]) -> f32 {
        let wave = flushed((wave - self.q * last[0] - self.r * last[1]) * self.share);
        *last = [wave, last[0]];
        wave
    }

    /// The size of a sine that turns `turn` radians in each sample, and how far
    /// it is delayed, in samples.
    #[inline]
    pub fn does(&self, turn: f32) -> (f32, f32) {
        let (sin, cos) = sin_cos(turn);
        let (sin2, cos2) = (2.0 * sin * cos, 1.0 - 2.0 * sin * sin);
        let across = self.share.recip() + self.q * cos + self.r * cos2;
        let up = -(self.q * sin + self.r * sin2);
        (1.0 / far(across, up), angle(up, across) / turn)
    }
}

/// The polynomial through six samples ([`lagrange6`]), as
/// the weight of each, for a place `part` of the way from the third to the
/// fourth.
#[inline]
pub fn weights(part: f32) -> [f32; 6] {
    core::array::from_fn(|i| {
        let mut one = [0.0; 6];
        one[i] = 1.0;
        lagrange6(&one, part)
    })
}

/// What reading between samples with `weights` takes off a sine that turns
/// `turn` radians in each sample, as a power of e. It grows steeply near the
/// top, so without this a high note was duller at a low sample rate.
#[inline]
pub fn reading_loss(weights: &[f32; 6], turn: f32) -> f32 {
    let (sin, cos) = sin_cos(turn);
    // Horner's rule: from the last weight to the first, with one turn at each step.
    let (across, up) = weights.iter().rev().fold((0.0, 0.0), |(across, up), weight| {
        (across * cos - up * sin + weight, across * sin + up * cos)
    });
    -ln(f64::from(far(across, up).max(1e-3))) as f32
}

impl Make {
    /// The number of the high partial of the fit, where every rate can hold it. It
    /// is a whole number on a stiff string, whose partials the fit tunes. Without
    /// stiffness it need not be, and then nothing steps as the pitch moves.
    /// The highest notes have fewer than `FEWEST`.
    fn high_number(&self) -> f32 {
        let most = (16_000.0 / self.hz).max(2.0);
        let wanted = self.whole(self.high_hz / self.hz);
        let fewest = if self.stiffness > 0.0 { most.floor() } else { most };
        wanted.min(most).max(FEWEST.min(fewest))
    }

    /// `number` as a partial of this string: a whole one on a stiff string.
    fn whole(&self, number: f32) -> f32 {
        if self.stiffness > 0.0 { number.round() } else { number }
    }

    /// The loss filter and its gain at `rate`. `read` says what reading the
    /// line already takes off a sine, as a power of e.
    #[inline]
    pub fn losses(&self, rate: f32, read: &dyn Fn(f32) -> f32) -> (Loss, f32) {
        let turn = TAU * self.hz / rate;
        let number = self.high_number();
        let high = (turn * number).min(0.8 * PI);
        let between = self.whole(self.middle_hz / self.hz).clamp(2.0, number);
        // How much less than the first a partial keeps in one turn round the
        // string, as a power of e.
        let lost = |seconds: f32| LN_1000 / (seconds.max(0.01) * self.hz);
        let drop = |seconds: f32| lost(seconds.min(self.ring)) - lost(self.ring);
        let first = read(turn);
        // The filter keeps at least half of the loss. If it left all of it to
        // the reading, the partials below would ring too long.
        let left = |turn: f32, drop: f32| (turn, (drop - read(turn) + first).max(0.5 * drop));
        let loss = Loss::through(
            turn,
            left(turn * between, drop(self.middle_ring)),
            left(high, drop(self.high_ring)),
        );
        let keep = (exp(first - lost(self.ring)) / loss.does(turn).0).min(0.999_99);
        (loss, keep)
    }
}

impl Loop {
    /// The filters for `make` at `rate`.
    #[inline]
    pub fn new(make: Make, rate: f32) -> Self {
        Self::bent(make, rate, None)
    }

    /// The same string as `make` says now, at another pitch or with another
    /// loss, for a note that rings. The stiffness stays, as working it out
    /// costs most.
    #[inline]
    pub fn moved(&self, make: Make, rate: f32) -> Self {
        Self::bent(make, rate, Some(self.bend))
    }

    /// The filters for `make`, with the all-pass filters' coefficient when it
    /// is known.
    fn bent(make: Make, rate: f32, known: Option<f32>) -> Self {
        let hz = make.hz;
        let turn = TAU * hz / rate;
        let number = make.high_number();
        let (loss, _) = make.losses(rate, &|_| 0.0);
        let period = rate / hz;
        let bend = known.unwrap_or_else(|| {
            // The all-pass chain delays the first partial more than the high
            // one, by what the stiffness takes off the high one's round trip.
            let stretch = ((1.0 + make.stiffness * number * number) / (1.0 + make.stiffness)).sqrt();
            let high = (turn * number * stretch).min(0.9 * PI);
            let wanted = period * (1.0 - 1.0 / stretch) - (loss.does(turn).1 - loss.does(high).1);
            if wanted <= 0.0 {
                return 0.0;
            }
            // A coefficient nearer -1 bends more. Halving finds the one that
            // bends as asked, or the most there is room for.
            let (mut most, mut least) = (-0.96f32, 0.0f32);
            for _ in 0..16 {
                let bend = 0.5 * (most + least);
                let gives = all_pass_delay(bend, turn) - all_pass_delay(bend, high);
                let all = STAGES as f32 * all_pass_delay(bend, turn);
                if STAGES as f32 * gives > wanted || all > 0.5 * period {
                    most = bend;
                } else {
                    least = bend;
                }
            }
            least
        });
        let delay = |loss: Loss| {
            let filters = loss.does(turn).1 + STAGES as f32 * all_pass_delay(bend, turn);
            (period - filters).max(4.0)
        };
        let weights = weights(delay(loss).fract());
        let (loss, keep) = make.losses(rate, &|turn| reading_loss(&weights, turn));
        Self {
            delay: delay(loss),
            keep,
            loss,
            bend,
        }
    }
}

/// One string.
///
/// ```
/// use kudelma_dsp::string::{Loop, Make, Wire};
///
/// let make = Make {
///     hz: 220.0,
///     ring: 4.0,
///     middle_ring: 2.0,
///     high_ring: 0.5,
///     middle_hz: 900.0,
///     high_hz: 2500.0,
///     stiffness: 1.0e-4,
/// };
/// let mut wire = Wire::new(40.0, 48_000.0);
/// wire.set(Loop::new(make, 48_000.0), true);
/// let mut heard = wire.tick(1.0, 1.0);
/// for _ in 0..480 {
///     heard = heard.max(wire.tick(0.0, 1.0));
/// }
/// assert!(heard > 0.1);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Wire {
    /// The wave on the string, in a ring of a power of two of samples, so that
    /// going round costs one mask.
    line: Box<[f32]>,
    write: usize,
    /// The whole samples of the delay, and the weights of the six around it
    /// for the part that is left. They stay while the delay does.
    whole: usize,
    weights: [f32; 6],
    now: Loop,
    to: Loop,
    /// The share of the way to a new setting in each sample.
    glide: f32,
    /// Samples until the new setting is reached.
    left: u32,
    /// What the loss filter gave last, and before that.
    lost: [f32; 2],
    /// The all-pass filters' states.
    last: [f32; STAGES],
}

impl Wire {
    /// A still string that can play down to `lowest` hertz.
    #[inline]
    pub fn new(lowest: f32, rate: f32) -> Self {
        Self {
            line: vec![0.0; ((1.05 / lowest * rate) as usize + 8).next_power_of_two()].into(),
            write: 0,
            whole: 4,
            weights: [0.0; 6],
            now: Loop::default(),
            to: Loop::default(),
            glide: 1.0 - exp(-1.0 / (GLIDE * rate)),
            left: 0,
            lost: [0.0; 2],
            last: [0.0; STAGES],
        }
    }

    /// Back to the state of [`new`](Self::new).
    #[inline]
    pub fn reset(&mut self) {
        self.line.fill(0.0);
        self.write = 0;
        self.whole = 4;
        self.weights = [0.0; 6];
        self.now = Loop::default();
        self.to = Loop::default();
        self.left = 0;
        self.lost = [0.0; 2];
        self.last = [0.0; STAGES];
    }

    /// Takes over `other`'s state, with no allocation. False, with nothing
    /// changed, when the two were made for other rates or lowest notes.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        if self.line.len() != other.line.len() || self.glide != other.glide {
            return false;
        }
        self.line.copy_from_slice(&other.line);
        self.write = other.write;
        self.whole = other.whole;
        self.weights = other.weights;
        self.now = other.now;
        self.to = other.to;
        self.left = other.left;
        self.lost = other.lost;
        self.last = other.last;
        true
    }

    /// Makes the string like `to`. A `new` one is like it at once and lies
    /// still. One that rings gets there in a few milliseconds.
    #[inline]
    pub fn set(&mut self, to: Loop, new: bool) {
        self.to = to;
        if new {
            self.now = to;
            self.left = 0;
            self.line.fill(0.0);
            self.lost = [0.0; 2];
            self.last = [0.0; STAGES];
            self.aim();
        } else {
            // Ten time constants, after which nothing moves.
            self.left = (10.0 / self.glide) as u32;
        }
    }

    /// Points the reading at the delay: the polynomial through six samples
    /// around it ([`lagrange6`]), as the weight of each.
    #[inline]
    fn aim(&mut self) {
        let delay = self.now.delay.clamp(3.0, self.line.len() as f32 - 4.0);
        self.whole = delay as usize;
        let part = delay - self.whole as f32;
        self.weights = weights(part);
    }

    /// The wave that arrives at the bridge in this sample. The string keeps
    /// `keep` of it: 1, or less while a finger touches it. `push` is what the
    /// pluck adds.
    #[inline]
    pub fn tick(&mut self, push: f32, keep: f32) -> f32 {
        let now = &mut self.now;
        if self.left > 0 {
            self.left -= 1;
            let to = &self.to;
            now.delay += self.glide * (to.delay - now.delay);
            now.keep += self.glide * (to.keep - now.keep);
            now.loss = now.loss.toward(&to.loss, self.glide);
            self.aim();
        }
        let now = &self.now;
        let mask = self.line.len() - 1;
        let from = self.write.wrapping_sub(self.whole).wrapping_add(2);
        let wave: f32 = (0..6)
            .map(|i| self.weights[i] * self.line[from.wrapping_sub(i) & mask])
            .sum();
        let mut wave = now.loss.tick(wave * now.keep, &mut self.lost);
        for last in &mut self.last {
            // One multiplier: y = c x + s, s = x - c y.
            let y = now.bend * wave + *last;
            *last = wave - now.bend * y;
            wave = y;
        }
        if self.write & 31 == 0 {
            self.last = self.last.map(flushed);
        }
        let wave = flushed(wave * keep + push);
        self.line[self.write] = wave;
        self.write = (self.write + 1) & mask;
        wave
    }

    /// The bytes of the wave.
    #[inline]
    pub fn heap_bytes(&self) -> usize {
        size_of_val(&*self.line)
    }
}

#[cfg(test)]
mod tests;
