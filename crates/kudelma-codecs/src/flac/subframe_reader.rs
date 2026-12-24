//! One channel of a frame (RFC 9639, 9.2).

use super::bit_reader::BitReader;
use super::error::{Fault, Result};
use std::io::Read;
use std::ops::RangeInclusive;

/// The most samples that a predictor looks back (RFC 9639, 9.2.6).
const MOST_ORDER: usize = 32;

/// How a subframe predicts (RFC 9639, 9.2.1).
#[derive(Clone, Copy)]
enum Kind {
    /// One value for every sample.
    Constant,
    /// Each sample on its own.
    Verbatim,
    /// A fixed predictor of this order.
    Fixed(usize),
    /// A predictor of this order, stored in the subframe.
    Linear(usize),
}

impl Kind {
    /// The kind that six bits stand for (RFC 9639, Table 19).
    fn from_code(code: u8) -> Result<Self> {
        match code {
            0b00_0000 => Ok(Self::Constant),
            0b00_0001 => Ok(Self::Verbatim),
            0b00_1000..=0b00_1100 => Ok(Self::Fixed(usize::from(code & 0b111))),
            0b10_0000..=0b11_1111 => Ok(Self::Linear(usize::from(code & 0b1_1111).saturating_add(1))),
            _ => Err(Fault::ReservedSubframe.into()),
        }
    }
}

/// The numbers that fit `depth` bits with a sign.
fn range(depth: u32) -> RangeInclusive<i64> {
    let half = 1_i64.wrapping_shl(depth.saturating_sub(1));
    half.wrapping_neg()..=half.wrapping_sub(1)
}

/// Reads a subframe of `size` samples into `samples`. `depth` is the bit depth
/// of the frame, and one more for a side channel: at most 33. Every sample that
/// comes out fits it.
pub(super) fn read_subframe<R: Read>(
    bits: &mut BitReader<R>,
    depth: u32,
    size: usize,
    samples: &mut Vec<i64>,
) -> Result<()> {
    samples.clear();
    let first = bits.byte()?;
    if first & 0x80 != 0 {
        return Err(Fault::SubframeBit.into());
    }
    let kind = Kind::from_code((first >> 1) & 0x3f)?;
    let mut wasted = 0;
    if first & 1 != 0 {
        // Stored minus 1, and it has to leave a bit (RFC 9639, 9.2.2).
        let most = u64::from(depth.saturating_sub(2));
        let stored = bits.unary(most)?.ok_or(Fault::WastedBits)?;
        wasted = u32::try_from(stored).unwrap_or(0).saturating_add(1);
    }
    let depth = depth
        .checked_sub(wasted)
        .filter(|depth| *depth > 0)
        .ok_or(Fault::WastedBits)?;
    match kind {
        Kind::Constant => {
            let value = bits.signed(depth)?;
            // Room as a list that grows by one has it. With room for just this
            // block, one that is a little larger would double it.
            samples.reserve(size.next_power_of_two());
            samples.resize(size, value);
            bits.step();
        }
        Kind::Verbatim => read_samples(bits, depth, size, samples)?,
        Kind::Fixed(order) => {
            check_order(order, size)?;
            read_samples(bits, depth, order, samples)?;
            read_residual(bits, size, order, samples)?;
            restore(samples, fixed_coefficients(order), 0, &range(depth))?;
        }
        Kind::Linear(order) => {
            check_order(order, size)?;
            read_samples(bits, depth, order, samples)?;
            let precision = u32::try_from(bits.unsigned(4)?).unwrap_or(0).saturating_add(1);
            if precision == 16 {
                return Err(Fault::Precision.into());
            }
            let shift = u32::try_from(bits.signed(5)?).map_err(|_| Fault::NegativeShift)?;
            // The first coefficient belongs to the newest sample. Kept the other
            // way around, they run beside the samples.
            let mut coefficients = [0_i64; MOST_ORDER];
            let used = coefficients.get_mut(..order).unwrap_or(&mut []);
            for coefficient in used.iter_mut().rev() {
                *coefficient = bits.signed(precision)?;
            }
            let used = &*used;
            read_residual(bits, size, order, samples)?;
            restore(samples, used, shift, &range(depth))?;
        }
    }
    if wasted > 0 {
        for sample in samples {
            *sample = sample.wrapping_shl(wasted);
        }
    }
    Ok(())
}

/// The block has to be larger than the order (RFC 9639, 9.2.7).
fn check_order(order: usize, size: usize) -> Result<()> {
    if size <= order {
        return Err(Fault::Partitions.into());
    }
    Ok(())
}

/// Reads `count` samples as they are.
fn read_samples<R: Read>(bits: &mut BitReader<R>, depth: u32, count: usize, samples: &mut Vec<i64>) -> Result<()> {
    for _ in 0..count {
        samples.push(bits.signed(depth)?);
    }
    Ok(())
}

/// The fixed predictors, the oldest sample first (RFC 9639, Table 20).
fn fixed_coefficients(order: usize) -> &'static [i64] {
    match order {
        0 => &[],
        1 => &[1],
        2 => &[-1, 2],
        3 => &[1, -3, 3],
        _ => &[-1, 4, -6, 4],
    }
}

/// Turns the residual after the first samples into samples, in place. The
/// coefficients have the oldest sample's first.
///
/// Nothing here can pass 64 bits. A sample that came out fits 33 bits, a
/// coefficient 15, and there are at most 32 of them: 2^32 x 2^14 x 32 = 2^51.
fn restore(samples: &mut [i64], coefficients: &[i64], shift: u32, range: &RangeInclusive<i64>) -> Result<()> {
    let order = coefficients.len();
    for end in order..samples.len() {
        let start = end.wrapping_sub(order);
        let Some((past, rest)) = samples.split_at_mut_checked(end) else {
            break;
        };
        let past = past.get(start..).unwrap_or(&[]);
        let sum = past.iter().zip(coefficients).fold(0_i64, |sum, (sample, coefficient)| {
            sum.wrapping_add(sample.wrapping_mul(*coefficient))
        });
        if let Some(sample) = rest.first_mut() {
            *sample = sample.wrapping_add(sum.wrapping_shr(shift));
            if !range.contains(sample) {
                return Err(Fault::SampleRange.into());
            }
        }
    }
    Ok(())
}

/// The largest folded residual: 2^31 - 1 doubled (RFC 9639, 9.2.7.3).
const MOST_FOLDED: u64 = 0xffff_fffe;

/// Reads the residual of a subframe that has its first samples (RFC 9639,
/// 9.2.7).
fn read_residual<R: Read>(bits: &mut BitReader<R>, size: usize, order: usize, samples: &mut Vec<i64>) -> Result<()> {
    let parameter_bits = match bits.unsigned(2)? {
        0b00 => 4,
        0b01 => 5,
        _ => return Err(Fault::ReservedResidual.into()),
    };
    let escape = 1_u64.wrapping_shl(parameter_bits).wrapping_sub(1);
    let partition_order = u32::try_from(bits.unsigned(4)?).unwrap_or(0);
    let partitions = 1_usize.wrapping_shl(partition_order);
    let each = size.wrapping_shr(partition_order);
    // The block is divisible by the partitions, and one partition is larger
    // than the order (RFC 9639, 9.2.7).
    if each.wrapping_shl(partition_order) != size || each <= order {
        return Err(Fault::Partitions.into());
    }
    let mut left = each.wrapping_sub(order);
    for _ in 0..partitions {
        let parameter = bits.unsigned(parameter_bits)?;
        if parameter == escape {
            read_escaped(bits, left, samples)?;
        } else {
            read_rice(bits, u32::try_from(parameter).unwrap_or(0), left, samples)?;
        }
        left = each;
    }
    Ok(())
}

/// Reads a partition with a fixed width, 0 to 31 bits (RFC 9639, 9.2.7.1).
fn read_escaped<R: Read>(bits: &mut BitReader<R>, count: usize, samples: &mut Vec<i64>) -> Result<()> {
    let width = u32::try_from(bits.unsigned(5)?).unwrap_or(0);
    for _ in 0..count {
        let residual = if width == 0 { 0 } else { bits.signed(width)? };
        samples.push(residual);
    }
    Ok(())
}

/// Reads a Rice-coded partition (RFC 9639, 9.2.7.2).
fn read_rice<R: Read>(bits: &mut BitReader<R>, parameter: u32, count: usize, samples: &mut Vec<i64>) -> Result<()> {
    let most = MOST_FOLDED.wrapping_shr(parameter);
    for _ in 0..count {
        let high = bits.unary(most)?.ok_or(Fault::ResidualRange)?;
        let folded = high.wrapping_shl(parameter) | bits.unsigned(parameter)?;
        if folded > MOST_FOLDED {
            return Err(Fault::ResidualRange.into());
        }
        let half = (folded >> 1).cast_signed();
        samples.push(if folded & 1 == 0 { half } else { !half });
    }
    Ok(())
}
