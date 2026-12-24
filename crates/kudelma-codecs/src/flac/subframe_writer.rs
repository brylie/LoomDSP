//! Chooses how one channel of a frame is written (RFC 9639, 9.2).

use super::bit_writer::BitWriter;
use super::lpc::{self, PRECISION, Predictor, Window};
use super::rice::{self, Partitions};

#[cfg(test)]
mod tests;

/// The largest order of a fixed predictor (RFC 9639, 9.2.5).
const MOST_FIXED: usize = 4;

/// How a subframe is written.
#[derive(Debug)]
enum Kind {
    /// One value for every sample.
    Constant(i32),
    /// Each sample on its own.
    Verbatim,
    /// A fixed predictor, and what it leaves.
    Fixed(Residual),
    /// A predictor of its own, and what it leaves.
    Linear(Predictor, Residual),
}

/// What a predictor leaves.
#[derive(Debug)]
struct Residual {
    order: usize,
    residual: Vec<i32>,
    partitions: Partitions,
}

/// One channel of a frame, and how it is written.
#[derive(Debug)]
pub(super) struct Subframe {
    /// The samples, with their lowest bits cut off where all are 0.
    samples: Vec<i32>,
    /// How many bits were cut off.
    wasted: u32,
    /// How many bits a sample takes.
    depth: u32,
    kind: Kind,
    /// How many bits the subframe takes.
    pub(super) bits: u64,
}

impl Subframe {
    /// Finds the shortest way to write samples of `depth` bits. The depth is at
    /// most 25, so a residual of a fixed predictor has at most 29 bits.
    pub(super) fn plan(mut samples: Vec<i32>, depth: u32, window: &mut Window) -> Self {
        let first = samples.first().copied().unwrap_or(0);
        if samples.iter().all(|sample| *sample == first) {
            return Self {
                samples: Vec::new(),
                wasted: 0,
                depth,
                kind: Kind::Constant(first),
                bits: u64::from(depth).wrapping_add(8),
            };
        }
        // Not all samples are equal, so one has a bit that is 1.
        let wasted = samples.iter().fold(0, |all, sample| all | sample).trailing_zeros();
        if wasted > 0 {
            for sample in &mut samples {
                *sample = sample.wrapping_shr(wasted);
            }
        }
        let depth = depth.saturating_sub(wasted);
        let count = u64::try_from(samples.len()).unwrap_or(0);
        let mut bits = u64::from(depth).wrapping_mul(count);
        let mut kind = Kind::Verbatim;
        let fixed = fixed(&samples);
        let fixed_bits = fixed.bits(depth);
        if fixed_bits < bits {
            bits = fixed_bits;
            kind = Kind::Fixed(fixed);
        }
        if let Some(predictor) = lpc::find(&samples, depth, window)
            && let Some(residual) = linear(&samples, &predictor)
        {
            let order = u64::try_from(predictor.coefficients.len()).unwrap_or(0);
            let stored = order.wrapping_mul(u64::from(PRECISION)).wrapping_add(9);
            let linear_bits = residual.bits(depth).wrapping_add(stored);
            if linear_bits < bits {
                bits = linear_bits;
                kind = Kind::Linear(predictor, residual);
            }
        }
        // The header is 8 bits and the wasted bits, in unary.
        let bits = bits.wrapping_add(8).wrapping_add(u64::from(wasted));
        Self {
            samples,
            wasted,
            depth,
            kind,
            bits,
        }
    }

    /// Writes it.
    pub(super) fn write(&self, out: &mut BitWriter) {
        let code = match &self.kind {
            Kind::Constant(_) => 0b00_0000,
            Kind::Verbatim => 0b00_0001,
            Kind::Fixed(residual) => 0b00_1000 | residual.order,
            Kind::Linear(_, residual) => 0b10_0000 | residual.order.saturating_sub(1),
        };
        out.unsigned(u64::try_from(code).unwrap_or(0), 7);
        out.unsigned(u64::from(self.wasted > 0), 1);
        if let Some(stored) = self.wasted.checked_sub(1) {
            out.unary(u64::from(stored));
        }
        match &self.kind {
            Kind::Constant(value) => out.signed(i64::from(*value), self.depth),
            Kind::Verbatim => self.write_samples(self.samples.len(), out),
            Kind::Fixed(residual) => {
                self.write_samples(residual.order, out);
                residual.write(out);
            }
            Kind::Linear(predictor, residual) => {
                self.write_samples(residual.order, out);
                out.unsigned(u64::from(PRECISION.saturating_sub(1)), 4);
                out.unsigned(u64::from(predictor.shift), 5);
                // The newest sample's coefficient first (RFC 9639, 9.2.6).
                for coefficient in predictor.coefficients.iter().rev() {
                    out.signed(i64::from(*coefficient), PRECISION);
                }
                residual.write(out);
            }
        }
    }

    /// Writes the first `count` samples as they are.
    fn write_samples(&self, count: usize, out: &mut BitWriter) {
        for sample in self.samples.iter().take(count) {
            out.signed(i64::from(*sample), self.depth);
        }
    }
}

impl Residual {
    /// How many bits the first samples and the residual take.
    fn bits(&self, depth: u32) -> u64 {
        let first = u64::try_from(self.order).unwrap_or(0).wrapping_mul(u64::from(depth));
        self.partitions.bits.wrapping_add(first)
    }

    /// Writes the residual.
    fn write(&self, out: &mut BitWriter) {
        self.partitions.write(&self.residual, self.order, out);
    }
}

/// The fixed predictor whose residual is smallest. Each order's residual is the
/// difference of the one before (RFC 9639, Table 20).
fn fixed(samples: &[i32]) -> Residual {
    let size = |residual: &[i32]| {
        // Leaves out the samples that the largest order cannot predict, so the
        // sums can be compared.
        let compared = residual.get(residual.len().saturating_sub(samples.len().saturating_sub(MOST_FIXED))..);
        let sizes = compared
            .unwrap_or(&[])
            .iter()
            .map(|residual| u64::from(residual.unsigned_abs()));
        sizes.fold(0, u64::wrapping_add)
    };
    let mut current = samples.to_vec();
    let mut best_size = size(&current);
    let mut best = (0, current.clone());
    // A block has to be larger than the order.
    let most = MOST_FIXED.min(samples.len().saturating_sub(1));
    for order in 1..=most {
        let pairs = current.array_windows::<2>();
        current = pairs.map(|[before, after]| after.wrapping_sub(*before)).collect();
        let this = size(&current);
        if this < best_size {
            best_size = this;
            best = (order, current.clone());
        }
    }
    let (order, residual) = best;
    let partitions = rice::plan(&residual, order);
    Residual {
        order,
        residual,
        partitions,
    }
}

/// What a predictor leaves, or `None` when a residual does not fit 32 bits
/// without the lowest value (RFC 9639, 9.2.7.3).
///
/// Nothing here can pass 64 bits: 12 times 2^25 times 2^13 is below 2^42.
fn linear(samples: &[i32], predictor: &Predictor) -> Option<Residual> {
    let order = predictor.coefficients.len();
    let mut residual = Vec::with_capacity(samples.len().saturating_sub(order));
    for window in samples.windows(order.saturating_add(1)) {
        let (newest, past) = window.split_last()?;
        let sum = past
            .iter()
            .zip(&predictor.coefficients)
            .fold(0_i64, |sum, (sample, coefficient)| {
                sum.wrapping_add(i64::from(*sample).wrapping_mul(i64::from(*coefficient)))
            });
        let left = i64::from(*newest).wrapping_sub(sum.wrapping_shr(predictor.shift));
        residual.push(i32::try_from(left).ok().filter(|left| *left != i32::MIN)?);
    }
    let partitions = rice::plan(&residual, order);
    Some(Residual {
        order,
        residual,
        partitions,
    })
}
