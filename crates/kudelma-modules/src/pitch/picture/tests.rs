use super::*;
use crate::pitch::{MATH, QUANTISE};
use kudelma_core::scale::Tuning;
use kudelma_core::{ModuleDescriptor, PitchJoin, PitchLine, param_index};

/// C major's classes in a 12-note tuning.
const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];

/// A pitch from semitones above middle C.
fn semitones(semitones: f32) -> f32 {
    semitones / 120.0
}

/// What `line` draws over the two octaves round middle C, in C major, with
/// `set` over the defaults of `descriptor`.
fn drawn(
    descriptor: &ModuleDescriptor,
    line: fn(&PitchLineInput<'_>) -> PitchLine,
    set: &[(usize, f32)],
    (input, output): (Option<f32>, Option<f32>),
) -> PitchLine {
    let mut params: Vec<f32> = descriptor.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in set {
        params[index] = value;
    }
    line(&PitchLineInput {
        params: &params,
        tuning: &Tuning::EQUAL_12,
        patch_scale: Scale::from_classes(0, &MAJOR),
        own_scale: Scale::from_classes(0, &[]),
        range: [-0.1, 0.1],
        input,
        output,
    })
}

/// Whether two pitches are the same to a hundredth of a cent.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}

/// The ticks are the notes of the scale the module follows, both ends of the
/// axis included, and an empty scale has none.
#[test]
fn the_ticks_are_the_scales_notes() {
    let line = drawn(&QUANTISE, quantiser_line, &[], (None, None));
    let expected: Vec<f32> = (-1..=1)
        .flat_map(|octave| MAJOR.map(|class| octave * 12 + class as i32))
        .filter(|note| note.abs() <= 12)
        .map(|note| semitones(note as f32))
        .collect();
    assert_eq!(line.notes.len(), expected.len(), "{:?}", line.notes);
    assert!(line.notes.iter().zip(&expected).all(|(a, b)| near(*a, *b)));
    let own = [(param_index!(QUANTISE, "scale"), 1.0)];
    assert!(drawn(&QUANTISE, quantiser_line, &own, (None, None)).notes.is_empty());
    let own = [(param_index!(MATH, "scale"), 1.0)];
    assert!(drawn(&MATH, pitch_math_line, &own, (None, None)).notes.is_empty());
}

/// In Continuous mode a mark stands at the end of the held note's band on
/// the input's side: past the midpoint to the next note by a tenth of the
/// gap. On trigger, nothing moves the note but an edge, so there is none.
#[test]
fn the_threshold_is_where_the_note_moves() {
    let shown = |input: f32| drawn(&QUANTISE, quantiser_line, &[], (Some(input), Some(0.0)));
    let up = shown(semitones(0.3));
    assert_eq!(up.join, PitchJoin::Drop);
    // C to D is 2 semitones: 1 and a fifth.
    assert!(near(up.threshold.unwrap(), semitones(1.2)));
    // C to B is 1 semitone: a half and a tenth.
    assert!(near(shown(semitones(-0.3)).threshold.unwrap(), semitones(-0.6)));
    let on_trigger = [(param_index!(QUANTISE, "mode"), 1.0)];
    let waits = drawn(&QUANTISE, quantiser_line, &on_trigger, (Some(0.01), Some(0.0)));
    assert_eq!((waits.join, waits.threshold), (PitchJoin::Wait, None));
}

/// Pitch Math walks from the pitch that arrives to the moved one, with its
/// pair half the spread either side, and no pair at Spread 0.
#[test]
fn pitch_math_walks_to_the_result() {
    let pitches = (Some(0.0), Some(semitones(7.0)));
    let line = drawn(&MATH, pitch_math_line, &[], pitches);
    assert_eq!((line.join, line.pair), (PitchJoin::Walk, None));
    assert_eq!(line.words, ["C4 to G4."]);
    let spread = [(param_index!(MATH, "spread"), 20.0)];
    let line = drawn(&MATH, pitch_math_line, &spread, pitches);
    let [low, high] = line.pair.unwrap();
    assert!(near(low, semitones(6.9)) && near(high, semitones(7.1)));
    assert_eq!(line.words, ["C4 to G4. Low minus 10 cents, high plus 10 cents."]);
}

/// The quantiser says both pitches as notes, with the distance in cents, and
/// says nothing before a pitch arrives.
#[test]
fn the_quantiser_says_both_notes() {
    let words = |input, output| drawn(&QUANTISE, quantiser_line, &[], (input, output)).words;
    assert_eq!(
        words(Some(semitones(0.32)), Some(0.0)),
        ["In C4 plus 32 cents, out C4."]
    );
    assert_eq!(
        words(Some(semitones(-0.01)), Some(0.0)),
        ["In C4 minus 1 cent, out C4."]
    );
    assert!(words(None, Some(0.0)).is_empty());
    assert!(words(Some(f32::NAN), Some(0.0)).is_empty());
}
