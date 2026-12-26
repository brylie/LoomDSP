//! A comb filter tuned to a frequency: a short delay whose echo is fed back
//! (peaks at a harmonic series) or added once (notches between the
//! harmonics). Spec: `docs/design/filters.md`, rules 15 to 19.
//!
//! - Peaks, the feedback comb: `y[n] = c x[n] + g D(y)[n - M]`, with
//!   `c = 1 - |g|`, so the highest peak is at 0 dB.
//! - Notches, the feedforward comb: `y[n] = c (x[n] + g D(x)[n - M])`, with
//!   `c = 1 / (1 + |g|)`.
//!
//! `D` is the damping filter, the one-pole `(1 - p) / (1 - p z⁻¹)`, which is
//! exactly the identity at `p = 0`. Its phase delay at the comb's lowest
//! peak (or notch) is taken off the line's delay, so the loop's whole delay
//! there is exactly `f_s / f`, and the comb stays in tune as it darkens. The
//! line reads between samples with [`Interpolation::Lagrange6`]. In Peaks,
//! what is written to the line passes a soft limit that is exact up to
//! [`LOOP_KNEE`] and never passes [`LOOP_CEILING`]; the output is not
//! limited.
//!
//! Sources: J. O. Smith III, *Physical Audio Signal Processing*, 2010,
//! "Feedforward Comb Filters" and "Feedback Comb Filters". The tuning of the
//! loop with the damping filter in it is worked out from the filter's phase.
//!
//! ```
//! use kudelma_dsp::filter::comb::{Comb, Form, Settings};
//!
//! let mut comb = Comb::new(20.0, 48_000.0);
//! let settings = Settings::new(Form::Peaks, 220.0, 0.9, 0.0, 48_000.0);
//! let y = comb.tick(1.0, settings);
//! // The first sample is the input times `1 - |g|`.
//! assert!((y - 0.1).abs() < 1e-6);
//! ```

use crate::delay::{DelayLine, Interpolation, LAGRANGE6_LOWEST};
use crate::echo::bend;
use core::f64::consts::PI;

/// The largest loop gain in Peaks, so the loop always decays.
pub const MAX_FEEDBACK: f32 = 0.99;

/// The damping filter's pole at a damping of 1.
pub const MAX_POLE: f32 = 0.9;

/// Where the Peaks loop's soft limit starts to bend: 4, +12 dBFS, far above
/// what the loop holds for a normal input, whose highest peak is at 0 dB.
pub const LOOP_KNEE: f32 = 4.0;

/// The size the Peaks loop never passes, so a huge input rings down from a
/// normal level instead of from the guard's limit.
pub const LOOP_CEILING: f32 = 8.0;

/// Which comb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// The feedback comb: peaks at the harmonics.
    Peaks,
    /// The feedforward comb: notches between the harmonics.
    Notches,
}

/// The comb's settings for one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    form: Form,
    /// The line's own delay, in samples: `f_s / f` less the damping filter's
    /// phase delay.
    line_samples: f64,
    gain: f32,
    scale: f32,
    pole: f32,
}

/// The phase delay, in samples, of the damping filter with pole `pole` at
/// `omega` radians per sample: `atan2(p sin ω, 1 - p cos ω) / ω`.
#[inline]
fn damper_delay(pole: f64, omega: f64) -> f64 {
    if pole == 0.0 {
        return 0.0;
    }
    f64::atan2(pole * omega.sin(), 1.0 - pole * omega.cos()) / omega
}

impl Settings {
    /// The settings for `form` tuned to `frequency_hz`, with `amount` the
    /// loop gain in Peaks (-1 to 1, held to ±[`MAX_FEEDBACK`]) or the depth
    /// in Notches (0 to 1), and `damping` 0 to 1. `frequency_hz` must be
    /// above 0 and at most `sample_rate / LAGRANGE6_LOWEST`.
    #[inline]
    pub fn new(form: Form, frequency_hz: f32, amount: f32, damping: f32, sample_rate: f32) -> Self {
        debug_assert!(frequency_hz > 0.0, "frequency {frequency_hz}");
        debug_assert!(
            frequency_hz <= sample_rate / LAGRANGE6_LOWEST as f32,
            "frequency {frequency_hz} above the line's shortest delay"
        );
        debug_assert!((0.0..=1.0).contains(&damping), "damping {damping}");
        let (gain, scale) = match form {
            Form::Peaks => {
                let g = amount.clamp(-MAX_FEEDBACK, MAX_FEEDBACK);
                (g, 1.0 - g.abs())
            }
            Form::Notches => {
                let g = amount.clamp(0.0, 1.0);
                (g, 1.0 / (1.0 + g))
            }
        };
        let pole = MAX_POLE * damping;
        let period = f64::from(sample_rate) / f64::from(frequency_hz);
        // The lowest peak, or the lowest notch: at `f`, or at `f / 2` when
        // the sign puts the series on the odd harmonics of `f / 2`.
        let lowest = match form {
            Form::Peaks if gain >= 0.0 => 1.0,
            _ => 0.5,
        };
        let omega = core::f64::consts::TAU * lowest / period;
        let line_samples = (period - damper_delay(f64::from(pole), omega)).max(LAGRANGE6_LOWEST);
        Self {
            form,
            line_samples,
            gain,
            scale,
            pole,
        }
    }
}

/// A comb filter's line and damping state.
#[derive(Debug, Clone, PartialEq)]
pub struct Comb {
    line: DelayLine,
    damper: f32,
}

impl Comb {
    /// A comb that can tune as low as `lowest_hz` at `sample_rate`. The only
    /// call that allocates.
    #[inline]
    pub fn new(lowest_hz: f32, sample_rate: f32) -> Self {
        let samples = (f64::from(sample_rate) / f64::from(lowest_hz)).ceil() as usize + 8;
        Self {
            line: DelayLine::with_samples(samples),
            damper: 0.0,
        }
    }

    /// Clears the line and the damping filter, with no allocation.
    #[inline]
    pub fn reset(&mut self) {
        self.line.reset();
        self.damper = 0.0;
    }

    /// Takes `other`'s state into this comb's buffer, with no allocation.
    /// Returns false, with nothing changed, if the two lines differ in size.
    #[inline]
    pub fn copy_from(&mut self, other: &Self) -> bool {
        if !self.line.copy_from(&other.line) {
            return false;
        }
        self.damper = other.damper;
        true
    }

    /// The bytes the line holds on the heap.
    #[inline]
    pub fn heap_bytes(&self) -> usize {
        self.line.heap_bytes()
    }

    /// Processes one sample. `input` must be finite, or it comes out again
    /// one period later.
    #[inline]
    pub fn tick(&mut self, input: f32, settings: Settings) -> f32 {
        debug_assert!(input.is_finite(), "input {input}");
        let Settings {
            form,
            line_samples,
            gain,
            scale,
            pole,
        } = settings;
        let read = self.line.read_with(line_samples, Interpolation::Lagrange6);
        let damped = (1.0 - pole) * read + pole * self.damper;
        self.damper = super::flushed(damped);
        match form {
            Form::Peaks => {
                // Only the loop is limited (rule 19): the line gets the bent
                // value, and the output is the sum as it is.
                let y = super::flushed(scale * input + gain * self.damper);
                self.line.write(bend(y, LOOP_KNEE, LOOP_CEILING));
                y
            }
            Form::Notches => {
                self.line.write(input);
                scale * (input + gain * self.damper)
            }
        }
    }
}

/// The comb's magnitude at `at_hz`, in dB, for the same arguments as
/// [`Settings::new`]: the transfer function with the line taken as an exact
/// fractional delay, `c / (1 - g D(ω) e^(-jωM))` or `c (1 + g D(ω) e^(-jωM))`.
#[inline]
pub fn magnitude_db(form: Form, frequency_hz: f32, amount: f32, damping: f32, at_hz: f32, sample_rate: f32) -> f32 {
    let s = Settings::new(form, frequency_hz, amount, damping, sample_rate);
    let omega = core::f64::consts::TAU * f64::from(at_hz) / f64::from(sample_rate);
    let p = f64::from(s.pole);
    // D(ω) e^(-jωM) as a complex number.
    let (dr, di) = {
        let (den_r, den_i) = (1.0 - p * omega.cos(), p * omega.sin());
        let norm = den_r * den_r + den_i * den_i;
        ((1.0 - p) * den_r / norm, -(1.0 - p) * den_i / norm)
    };
    let (er, ei) = ((-omega * s.line_samples).cos(), (-omega * s.line_samples).sin());
    let (tr, ti) = (dr * er - di * ei, dr * ei + di * er);
    let g = f64::from(s.gain);
    let c = f64::from(s.scale);
    let magnitude = match form {
        Form::Peaks => c / f64::hypot(1.0 - g * tr, -g * ti),
        Form::Notches => c * f64::hypot(1.0 + g * tr, g * ti),
    };
    super::to_db(magnitude as f32)
}

/// Where the comb's magnitude turns, in Hz, low to high, up to `highest_hz`,
/// also past half the sample rate, where a picture asks how wide its last
/// tooth is: each peak and each floor between two peaks, by
/// turns, for the same arguments as [`Settings::new`]. They are where the
/// whole delay, the line's and the damping filter's, is a whole number of
/// half cycles. Without damping they are exact; with it, the damping's own
/// slope moves a wide peak or floor by a little.
#[inline]
pub fn turns(
    form: Form,
    frequency_hz: f32,
    amount: f32,
    damping: f32,
    sample_rate: f32,
    highest_hz: f32,
) -> impl Iterator<Item = f32> {
    let s = Settings::new(form, frequency_hz, amount, damping, sample_rate);
    let pole = f64::from(s.pole);
    let to_hz = f64::from(sample_rate) / core::f64::consts::TAU;
    // The phase the delayed path turns by at `omega`. It only rises, because
    // the line is longer than the damping filter's phase ever falls by.
    let turned = move |omega: f64| omega * s.line_samples + damper_delay(pole, omega) * omega;
    let (mut from, mut delay) = (0.0, 0.0);
    (1_u32..)
        .map(move |half_cycles| {
            let target = f64::from(half_cycles) * PI;
            // The damping filter turns by less than a quarter cycle, so the
            // place lies in this span, which halves to a millionth of it.
            let (mut low, mut high) = (from, target / s.line_samples);
            if pole == 0.0 {
                low = high;
            }
            // The damping's delay hardly changes from one place to the next,
            // so a few steps from the last delay nearly always find it. The
            // halving below finds the rest.
            let mut near = target / (s.line_samples + delay);
            for _ in 0..4 {
                delay = damper_delay(pole, near);
                let next = target / (s.line_samples + delay);
                if (next - near).abs() <= 1e-9 * next {
                    (low, high) = (next, next);
                    break;
                }
                near = next;
            }
            while high - low > 1e-6 * high {
                let middle = 0.5 * (low + high);
                if turned(middle) < target {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            from = high;
            // Rounded before it is compared, so a turn at the highest
            // frequency itself is kept.
            (high * to_hz) as f32
        })
        .take_while(move |&hz| hz <= highest_hz)
}

#[cfg(test)]
mod tests;
