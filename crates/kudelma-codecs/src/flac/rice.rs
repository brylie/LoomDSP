//! How a residual is written in the fewest bits (RFC 9639, 9.2.7).

use super::bit_writer::BitWriter;

/// The largest partition order that the streamable subset takes (RFC 9639, 7).
const MOST_PARTITION_ORDER: u32 = 8;

/// The largest parameter of 4 bits, as 15 is the escape code.
const MOST_SHORT: u32 = 14;

/// The largest parameter that is written.
const MOST_PARAMETER: u32 = 30;

/// The unsigned number that stands for a residual (RFC 9639, 9.2.7.2).
#[inline]
fn fold(residual: i32) -> u32 {
    ((residual << 1) ^ (residual >> 31)).cast_unsigned()
}

/// How a residual is cut into partitions, and the parameter of each.
#[derive(Clone, Debug, Default)]
pub(super) struct Partitions {
    /// Two to this power is how many there are.
    order: u32,
    /// The Rice parameter of each.
    parameters: Vec<u32>,
    /// How many bits each parameter takes.
    parameter_bits: u32,
    /// How many bits the whole coded residual takes, exactly.
    pub(super) bits: u64,
}

/// The parameter that fits `count` folded residuals with this sum, and about how
/// many bits they take with it.
fn best_parameter(sum: u64, count: u64) -> (u32, u64) {
    // The low bits that a parameter cuts off are about half of what they could
    // be. So the unary parts are about (sum - cut) / 2^parameter.
    let cost = |parameter: u32| {
        let cut = count.wrapping_mul(1_u64.wrapping_shl(parameter).wrapping_sub(1)) >> 1;
        let unary = sum.saturating_sub(cut).wrapping_shr(parameter);
        count
            .wrapping_mul(u64::from(parameter).wrapping_add(1))
            .wrapping_add(unary)
    };
    let mean = sum.checked_div(count).unwrap_or(0);
    let guess = mean.checked_ilog2().unwrap_or(0).min(MOST_PARAMETER);
    let candidates = [
        guess.saturating_sub(1),
        guess,
        guess.saturating_add(1).min(MOST_PARAMETER),
    ];
    let mut best = (0, u64::MAX);
    for parameter in candidates {
        let bits = cost(parameter);
        if bits < best.1 {
            best = (parameter, bits);
        }
    }
    best
}

/// Finds good partitions for the residual of a block: `residual` leaves out
/// the first `predictor_order` samples.
pub(super) fn plan(residual: &[i32], predictor_order: usize) -> Partitions {
    let size = residual.len().saturating_add(predictor_order);
    let mut order = size.trailing_zeros().min(MOST_PARTITION_ORDER);
    while order > 0 && size.wrapping_shr(order) <= predictor_order {
        order = order.saturating_sub(1);
    }
    // The finest partitions first. Those of each coarser order are sums of two.
    let mut sums: Vec<u64> = Vec::with_capacity(1_usize.wrapping_shl(order));
    let mut rest = residual;
    let mut length = size.wrapping_shr(order).saturating_sub(predictor_order);
    while let Some((partition, after)) = rest.split_at_checked(length).filter(|_| length > 0) {
        sums.push(
            partition
                .iter()
                .map(|residual| u64::from(fold(*residual)))
                .fold(0, u64::wrapping_add),
        );
        rest = after;
        length = size.wrapping_shr(order);
    }
    let mut best = Partitions::default();
    let mut best_bits = u64::MAX;
    loop {
        let each = u64::try_from(size.wrapping_shr(order)).unwrap_or(0);
        let mut count = each.saturating_sub(u64::try_from(predictor_order).unwrap_or(0));
        let mut parameters = Vec::with_capacity(sums.len());
        let mut bits = 0_u64;
        for sum in &sums {
            let (parameter, taken) = best_parameter(*sum, count);
            parameters.push(parameter);
            bits = bits.wrapping_add(taken);
            count = each;
        }
        let parameter_bits = if parameters.iter().any(|parameter| *parameter > MOST_SHORT) {
            5
        } else {
            4
        };
        let many = u64::try_from(parameters.len()).unwrap_or(0);
        bits = bits.wrapping_add(many.wrapping_mul(u64::from(parameter_bits)));
        if bits < best_bits {
            best_bits = bits;
            best = Partitions {
                order,
                parameters,
                parameter_bits,
                bits: 0,
            };
        }
        let Some(coarser) = order.checked_sub(1) else {
            break;
        };
        order = coarser;
        sums = sums
            .chunks(2)
            .map(|pair| pair.iter().copied().fold(0, u64::wrapping_add))
            .collect();
    }
    best.bits = best.exact_bits(residual, predictor_order);
    best
}

impl Partitions {
    /// Calls `each` with every partition's parameter and residual.
    fn for_each(&self, residual: &[i32], predictor_order: usize, mut each: impl FnMut(u32, &[i32])) {
        let size = residual.len().saturating_add(predictor_order);
        let whole = size.wrapping_shr(self.order);
        let mut length = whole.saturating_sub(predictor_order);
        let mut rest = residual;
        for parameter in &self.parameters {
            let (partition, after) = rest.split_at_checked(length).unwrap_or((rest, &[]));
            each(*parameter, partition);
            rest = after;
            length = whole;
        }
    }

    /// How many bits [`Self::write`] writes.
    fn exact_bits(&self, residual: &[i32], predictor_order: usize) -> u64 {
        // The coding method and the partition order.
        let mut bits = 6_u64;
        self.for_each(residual, predictor_order, |parameter, partition| {
            let fixed = u64::from(parameter).wrapping_add(1);
            let many = u64::try_from(partition.len()).unwrap_or(0);
            let unary = partition
                .iter()
                .map(|residual| u64::from(fold(*residual).wrapping_shr(parameter)))
                .fold(0, u64::wrapping_add);
            bits = bits
                .wrapping_add(u64::from(self.parameter_bits))
                .wrapping_add(fixed.wrapping_mul(many))
                .wrapping_add(unary);
        });
        bits
    }

    /// Writes the coded residual.
    pub(super) fn write(&self, residual: &[i32], predictor_order: usize, out: &mut BitWriter) {
        out.unsigned(u64::from(self.parameter_bits == 5), 2);
        out.unsigned(u64::from(self.order), 4);
        self.for_each(residual, predictor_order, |parameter, partition| {
            out.unsigned(u64::from(parameter), self.parameter_bits);
            for residual in partition {
                let folded = fold(*residual);
                out.unary(u64::from(folded.wrapping_shr(parameter)));
                out.unsigned(u64::from(folded), parameter);
            }
        });
    }
}
