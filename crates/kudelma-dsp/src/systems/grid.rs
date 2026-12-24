//! The step-rate grid for chaotic systems (living-systems.md, rule 9).
//!
//! A chaotic system grows any difference in its input, so a step rate that
//! differs in its last bit between two machines gives two different sounds
//! after a while. `exp2` and `powf` may round differently on different
//! machines, so a rate taken from a pitch through them is not safe. Here a
//! pitch is rounded to a whole number of 1/1024 semitones, and that number
//! becomes hertz with only multiplication by fixed constants, which IEEE 754
//! rounds the same way everywhere.

/// Grid steps per octave: 12 semitones of 1024 steps each.
pub const PER_OCTAVE: i64 = 12 * 1024;

/// The frequency of pitch 0, middle C, in hertz (440 Hz × 2^(−9/12)).
pub const MIDDLE_C: f64 = 261.625_565_300_598_6;

/// `2^(2^j / 12288)` for `j` from 0 to 13, correctly rounded: the factor for
/// each bit of the steps within an octave.
const BIT_FACTORS: [f64; 14] = [
    1.000_056_410_052_946_8,
    1.000_112_823_287_987_7,
    1.000_225_659_305_069_8,
    1.000_451_369_532_261_7,
    1.000_902_942_798_977_7,
    1.001_806_700_903_653_8,
    1.003_616_665_975_462_8,
    1.007_246_412_223_704,
    1.014_545_334_937_523_7,
    1.029_302_236_643_492,
    1.059_463_094_359_295_3,
    1.122_462_048_309_373,
    1.259_921_049_894_873_2,
    1.587_401_051_968_199_6,
];

/// The most octaves above or below middle C that [`hz`] reaches. Past it the
/// rate holds, far outside any sound.
const OCTAVES: i64 = 40;

/// The grid steps nearest `pitch` (0.1 per octave, 0 at middle C), or 0 for a
/// pitch that is not a finite number. One step is 1/1024 of a semitone.
#[inline]
pub fn steps(pitch: f32) -> i64 {
    let steps = f64::from(pitch) * 10.0 * PER_OCTAVE as f64;
    if steps.is_finite() {
        steps
            .round()
            .clamp(-(OCTAVES * PER_OCTAVE) as f64, (OCTAVES * PER_OCTAVE) as f64) as i64
    } else {
        0
    }
}

/// The frequency of `steps` grid steps from middle C, in hertz, the same to
/// the last bit on every machine: whole octaves are exact powers of two, and
/// the rest is a product of fixed constants.
#[inline]
pub fn hz(steps: i64) -> f64 {
    let steps = steps.clamp(-OCTAVES * PER_OCTAVE, OCTAVES * PER_OCTAVE);
    let octave = steps.div_euclid(PER_OCTAVE);
    let within = steps.rem_euclid(PER_OCTAVE);
    let mut value = MIDDLE_C;
    for (bit, factor) in BIT_FACTORS.iter().enumerate() {
        if within & (1 << bit) != 0 {
            value *= factor;
        }
    }
    let (factor, count) = if octave >= 0 { (2.0, octave) } else { (0.5, -octave) };
    for _ in 0..count {
        value *= factor;
    }
    value
}

#[cfg(test)]
mod tests;
