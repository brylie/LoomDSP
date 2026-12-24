//! Finds the predictor that fits a block best (RFC 9639, 4.3).
//!
//! The method is the autocorrelation method of J. Makhoul, "Linear Prediction:
//! A Tutorial Review", Proceedings of the IEEE, 63(4), 1975. Only plus, minus,
//! times, division, and rounding are used, which give the same result on every
//! system.

/// The most samples that a written predictor looks back. The streamable subset
/// allows no more up to 48 kHz (RFC 9639, 7).
pub(super) const MOST_ORDER: usize = 12;

/// One number for each lag, from 0.
const LAGS: usize = MOST_ORDER + 1;

/// The bits of each coefficient, its sign with it. At most 15 (RFC 9639, 9.2.6).
pub(super) const PRECISION: u32 = 14;

/// The predictor that a block gets.
#[derive(Clone, Debug)]
pub(super) struct Predictor {
    /// The oldest sample's coefficient first.
    pub(super) coefficients: Vec<i32>,
    /// How far the sum is shifted to the right, 0 to 15.
    pub(super) shift: u32,
}

/// The window that a block of one size is weighted with, kept from block to
/// block.
#[derive(Debug, Default)]
pub(super) struct Window {
    weights: Vec<f64>,
    weighted: Vec<f64>,
}

impl Window {
    /// The weights for `size` samples: a parabola with its top in the middle,
    /// and 0 one step past each end (Welch's window).
    fn prepare(&mut self, size: usize) {
        if self.weights.len() == size {
            return;
        }
        let size = f64::from(u32::try_from(size).unwrap_or(0));
        let half = (size + 1.0) / 2.0;
        self.weights.clear();
        let mut position = 1.0;
        while position <= size {
            let offset = (position - half) / half;
            self.weights.push(1.0 - offset * offset);
            position += 1.0;
        }
    }

    /// The autocorrelation of the weighted samples at each lag.
    fn autocorrelation(&mut self, samples: &[i32]) -> [f64; LAGS] {
        self.prepare(samples.len());
        self.weighted.clear();
        let weighted = samples
            .iter()
            .zip(&self.weights)
            .map(|(sample, weight)| f64::from(*sample) * weight);
        self.weighted.extend(weighted);
        let mut sums = [0.0; LAGS];
        // Whole windows first, each with every lag at once.
        for window in self.weighted.array_windows::<LAGS>() {
            let [.., newest] = *window;
            for (sum, sample) in sums.iter_mut().zip(window.iter().rev()) {
                *sum += newest * sample;
            }
        }
        // The samples that have fewer than `MOST_ORDER` before them.
        for end in 1..LAGS {
            let Some((newest, before)) = self.weighted.get(..end).and_then(<[f64]>::split_last) else {
                break;
            };
            sums[0] += newest * newest;
            for (sum, sample) in sums.iter_mut().skip(1).zip(before.iter().rev()) {
                *sum += newest * sample;
            }
        }
        sums
    }
}

/// The base 2 logarithm of a positive number, at most 0.09 too low. It is read
/// from the number's bits, so it is the same on every system.
fn rough_log2(number: f64) -> f64 {
    let bits = number.to_bits();
    let exponent = u32::try_from((bits >> 52) & 0x7ff).unwrap_or(0);
    let mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    f64::from(exponent) - 1023.0 + (mantissa - 1.0)
}

/// Finds the predictor that should take the fewest bits for samples of `depth`
/// bits, or `None` when there is none.
pub(super) fn find(samples: &[i32], depth: u32, window: &mut Window) -> Option<Predictor> {
    if samples.len() <= LAGS {
        return None;
    }
    let sums = window.autocorrelation(samples);
    let [energy, ..] = sums;
    if energy <= 0.0 {
        return None;
    }
    let count = f64::from(u32::try_from(samples.len()).unwrap_or(0));
    let cost_of_order = f64::from(depth.saturating_add(PRECISION));
    let mut error = energy;
    let mut weights = [0.0_f64; MOST_ORDER];
    let mut best: Option<(f64, usize, [f64; MOST_ORDER])> = None;
    // Levinson and Durbin's recursion (Makhoul, equation 38). The newest
    // sample's weight is first.
    for order in 1..=MOST_ORDER {
        let known = order.saturating_sub(1);
        let mut correlation = sums.get(order).copied().unwrap_or(0.0);
        let older = sums.get(1..order).unwrap_or(&[]).iter().rev();
        for (weight, sum) in weights.iter().take(known).zip(older) {
            correlation -= weight * sum;
        }
        let reflection = correlation / error;
        let before = weights;
        let mirrored = before.iter().take(known).rev();
        for (weight, mirror) in weights.iter_mut().take(known).zip(mirrored) {
            *weight -= reflection * mirror;
        }
        if let Some(weight) = weights.get_mut(known) {
            *weight = reflection;
        }
        error *= 1.0 - reflection * reflection;
        if error.is_nan() || error <= 0.0 {
            break;
        }
        // Half a logarithm of the error's power is how many bits each residual
        // takes, up to a number that is the same for every order.
        let bits = count * 0.5 * rough_log2(error) + cost_of_order * f64::from(u32::try_from(order).unwrap_or(0));
        if best.is_none_or(|(least, ..)| bits < least) {
            best = Some((bits, order, weights));
        }
    }
    let (_, order, weights) = best?;
    quantize(weights.get(..order)?)
}

/// Makes whole numbers of the weights, newest first, or `None` when they cannot
/// be.
fn quantize(weights: &[f64]) -> Option<Predictor> {
    let largest = weights
        .iter()
        .fold(0.0_f64, |largest, weight| largest.max(weight.abs()));
    if largest <= 0.0 || !largest.is_finite() {
        return None;
    }
    let most = f64::from(1_u32.wrapping_shl(PRECISION.saturating_sub(1))) - 1.0;
    // The largest shift with which the largest weight still fits.
    let mut shift = 15_u32;
    while largest * f64::from(1_u32.wrapping_shl(shift)) > most {
        shift = shift.checked_sub(1)?;
    }
    let scale = f64::from(1_u32.wrapping_shl(shift));
    // What rounding leaves goes to the next weight, so the sum stays right.
    let mut left = 0.0;
    let mut coefficients = Vec::with_capacity(weights.len());
    for weight in weights {
        let exact = weight * scale + left;
        let rounded = exact.round().clamp(-most, most);
        left = exact - rounded;
        coefficients.push(to_whole(rounded));
    }
    coefficients.reverse();
    Some(Predictor { coefficients, shift })
}

/// A float that is whole and far inside the range, as a whole number.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the caller rounds and limits it to PRECISION bits; `as` gives 0 for NaN and never wraps"
)]
fn to_whole(number: f64) -> i32 {
    number as i32
}
