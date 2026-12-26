//! What the pitch modules' faces draw (module-faces.md, The pitch line),
//! worked out from the functions their `process` runs. They run on the
//! control thread and may allocate.

pub use super::math::pitch_math_line;
pub use super::quantise::quantiser_line;

use kudelma_core::PitchLineInput;
use kudelma_core::scale::Scale;
use kudelma_theory::snap::{self, CENTS_PER_PITCH, cents_of_pitch};

/// The grid rows of a pitch line: room for a dot over the line.
pub(super) const LINE_ROWS: u8 = 4;

/// Cents in a semitone.
const SEMITONE: f64 = 100.0;

/// The notes of `scale` inside the axis of `input`, from the lowest.
pub(super) fn notes(input: &PitchLineInput<'_>, scale: Scale) -> Vec<f32> {
    let [low, high] = input.range.map(cents_of_pitch);
    let mut notes = Vec::new();
    let mut next = snap::at_or_below(input.tuning, scale, high);
    while let Some(note) = next.filter(|note| note.cents(input.tuning) >= low) {
        notes.push(note.pitch(input.tuning));
        next = snap::below(input.tuning, scale, note);
    }
    notes.reverse();
    notes
}

/// `cents` with its unit: "10 cents", "1 cent".
pub(super) fn said_size(cents: i64) -> String {
    if cents == 1 {
        "1 cent".to_string()
    } else {
        format!("{cents} cents")
    }
}

/// `cents` as a face says a distance: "plus 32 cents", "minus 1 cent".
fn said_cents(cents: i64) -> String {
    let sign = if cents < 0 { "minus" } else { "plus" };
    format!("{sign} {}", said_size(cents.abs()))
}

/// `pitch` as a face says it: the nearest note of 12 equal and how far it is
/// from it, "C4 plus 32 cents".
pub(super) fn said_note(pitch: f32) -> String {
    let cents = f64::from(pitch) * CENTS_PER_PITCH;
    let note = (cents / SEMITONE).round() * SEMITONE;
    let name = kudelma_core::note_text((note / CENTS_PER_PITCH) as f32);
    match (cents - note).round() as i64 {
        0 => name,
        off => format!("{name} {}", said_cents(off)),
    }
}

#[cfg(test)]
mod tests;
