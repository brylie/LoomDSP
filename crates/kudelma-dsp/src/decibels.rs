//! Conversions between amplitude gain and decibels.

/// Converts an amplitude in decibels to a linear gain.
#[inline]
pub fn db_to_gain(db: f32) -> f32 {
    // 10^(db / 20) = 2^(db × log2(10) / 20), with the exact power of 2 so
    // every machine gives the same bits.
    crate::exact::exp2_wide(f64::from(db) * (core::f64::consts::LOG2_10 / 20.0))
}

/// `20 log10(2)`: decibels per octave of gain, since `20 log10(g) = 20 log10(2)
/// log2(g)`.
const DB_PER_OCTAVE: f64 = 20.0 * core::f64::consts::LOG10_2;

/// Converts a nonnegative linear gain to decibels. Zero gives negative infinity,
/// and a negative gain NaN. It takes the exact logarithm and rounds to `f32` once,
/// so every machine gives the same bits, as [`db_to_gain`] does.
#[inline]
pub fn gain_to_db(gain: f32) -> f32 {
    (crate::exact::log2(f64::from(gain)) * DB_PER_OCTAVE) as f32
}

/// Converts a nonnegative power, a squared gain, to decibels: `10 log10(power)`.
/// Zero gives negative infinity. The same bits on every machine, as
/// [`gain_to_db`].
#[inline]
pub fn power_to_db(power: f32) -> f32 {
    (crate::exact::log2(f64::from(power)) * (DB_PER_OCTAVE / 2.0)) as f32
}

/// Converts a measured gain to decibels at the precision of the measurement.
/// Zero gives negative infinity.
#[inline]
pub fn gain_to_db_f64(gain: f64) -> f64 {
    20.0 * gain.log10()
}

#[cfg(test)]
mod tests;
