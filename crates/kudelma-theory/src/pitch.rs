//! Note names of a pitch value.
//!
//! A pitch value is 0.1 per octave with 0 at middle C, so one 12-note
//! semitone is 1/120 (`docs/learn/pitch.md`).

/// Pitch units in one 12-note equal-tempered semitone.
pub const SEMITONES_PER_UNIT: f32 = 120.0;

/// The 12-note class nearest `pitch`, from 0 (C) to 11 (B):
/// `floor(pitch × 120 + 0.5) mod 12`. A pitch in another tuning gets the
/// name nearest it, as chord names do. A pitch half way between two names
/// takes the upper one, as the note names on a knob do from C-1 up. A
/// non-finite pitch is class 0.
#[inline]
#[must_use]
pub fn class_12(pitch: f32) -> u8 {
    if !pitch.is_finite() {
        return 0;
    }
    let semitone = (f64::from(pitch) * f64::from(SEMITONES_PER_UNIT) + 0.5).floor();
    // The remainder is 0 to 11, so the cast cannot truncate.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the remainder is 0 to 11"
    )]
    let class = semitone.rem_euclid(12.0) as u8;
    class
}

#[cfg(test)]
mod tests;
