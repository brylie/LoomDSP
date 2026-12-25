//! The kept rows give the pitches the lane gives voiced from the anchor,
//! across jumps, edits, and changes of the octave, inversion, tuning and
//! scale (p2-modules.md, Chord Sequencer, Voice leading, the cost).

use super::super::{ChordPlayer, MAX_STEPS};
use super::Rows;
use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern};
use kudelma_theory::chord::Voicing;

/// The chord of `root` and `shape`, with no inversion or spread of its own.
fn named(root: &str, shape: &str) -> ChordEntry {
    ChordEntry::Chord(Chord {
        root: ChordRoot::Name(NoteName::parse(root).unwrap()),
        shape: ChordShape::parse(shape).unwrap(),
        inversion: None,
        octave_spread: None,
    })
}

/// A full lane round the circle of fifths, with seventh chords, triads and
/// scale-step chords, a Rest at step 10 and empty steps at 30 and 31, and
/// `edit` written over step 20 when given.
fn lane(edit: Option<ChordEntry>) -> Pattern {
    const ROOTS: [&str; 12] = ["C", "G", "D", "A", "E", "B", "F#", "C#", "Ab", "Eb", "Bb", "F"];
    const SHAPES: [&str; 4] = ["7", "major", "minor", "scale7"];
    let mut steps: Vec<Option<ChordEntry>> = (0..MAX_STEPS)
        .map(|step| Some(named(ROOTS[(step * 7) % 12], SHAPES[step % 4])))
        .collect();
    steps[10] = Some(ChordEntry::Rest);
    steps[30] = None;
    steps[31] = None;
    if let Some(entry) = edit {
        steps[20] = Some(entry);
    }
    Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0
}

/// The steps a jumping Select plays: every step once, out of order.
fn jumps() -> impl Iterator<Item = usize> {
    (0..MAX_STEPS).map(|k| (k * 37 + 11) % MAX_STEPS)
}

/// Checks that every step of `pattern`, entered in jumping order, plays the
/// same pitches from `rows` as voiced from the anchor.
fn same_both_ways(rows: &mut Rows, pattern: &Pattern, voicing: Voicing, tuning: &Tuning, scale: Scale, what: &str) {
    for step in jumps() {
        let kept = ChordPlayer::resolve_led(rows, pattern, step, MAX_STEPS, voicing, tuning, scale);
        let anchor = ChordPlayer::led_from_anchor(pattern, step, MAX_STEPS, voicing, tuning, scale);
        assert_eq!(kept, anchor, "{what}: step {step}");
    }
}

/// The module's voicing with `octave` and `inversion`, spread 1, and no
/// drop, which the Chord Sequencer does not use.
fn voicing(octave: i8, inversion: u8) -> Voicing {
    Voicing {
        octave,
        inversion,
        spread: 1,
        ..Voicing::default()
    }
}

/// The kept rows play what the anchor plays, after a jump, an edit of one
/// step, a new octave, a new inversion, a new tuning, and a new scale, each
/// with the same rows kept from before.
#[test]
fn the_kept_rows_play_as_the_anchor_does() {
    let mut rows = Rows::new();
    let tuning = Tuning::EQUAL_12;
    let major = Scale::new(0, 0b1010_1011_0101);
    same_both_ways(&mut rows, &lane(None), voicing(0, 0), &tuning, major, "first run");
    same_both_ways(
        &mut rows,
        &lane(Some(named("E", "minor"))),
        voicing(0, 0),
        &tuning,
        major,
        "step 20 edited",
    );
    same_both_ways(
        &mut rows,
        &lane(Some(ChordEntry::Rest)),
        voicing(0, 0),
        &tuning,
        major,
        "step 20 a Rest",
    );
    same_both_ways(&mut rows, &lane(None), voicing(-1, 0), &tuning, major, "octave down");
    same_both_ways(&mut rows, &lane(None), voicing(-1, 2), &tuning, major, "inversion 2");
    let nineteen = Tuning::equal(19, 1200.0).unwrap();
    same_both_ways(
        &mut rows,
        &lane(None),
        voicing(-1, 2),
        &nineteen,
        major.fit(19),
        "19 equal",
    );
    let minor = Scale::new(9, 0b1010_1011_0101);
    same_both_ways(&mut rows, &lane(None), voicing(-1, 2), &tuning, minor, "a scale switch");
}

/// A step entry with nothing changed voices nothing again: after the last
/// step, an earlier step and the last step again leave every row kept.
#[test]
fn an_unchanged_lane_is_voiced_once() {
    let mut rows = Rows::new();
    let pattern = lane(None);
    let (tuning, scale) = (Tuning::EQUAL_12, Scale::CHROMATIC);
    let _ = rows.before(&pattern, MAX_STEPS - 1, voicing(0, 0), &tuning, scale);
    assert_eq!(rows.voiced, MAX_STEPS - 1);
    let _ = rows.before(&pattern, 5, voicing(0, 0), &tuning, scale);
    let _ = rows.before(&pattern, MAX_STEPS - 1, voicing(0, 0), &tuning, scale);
    assert_eq!(
        rows.voiced,
        MAX_STEPS - 1,
        "nothing changed, so nothing is voiced again"
    );
}

/// An edit of one step keeps the rows before it, and a new octave keeps
/// none: the rows go back to step 20 when an entry reaches past it, then to
/// the anchor.
#[test]
fn a_change_sets_the_rows_back_only_as_far_as_it_reaches() {
    let mut rows = Rows::new();
    let (tuning, scale) = (Tuning::EQUAL_12, Scale::CHROMATIC);
    let _ = rows.before(&lane(None), MAX_STEPS - 1, voicing(0, 0), &tuning, scale);
    let edited = lane(Some(named("E", "minor")));
    let _ = rows.before(&edited, 5, voicing(0, 0), &tuning, scale);
    assert_eq!(
        rows.voiced,
        MAX_STEPS - 1,
        "an entry before the edit checks only the steps before it"
    );
    let _ = rows.before(&edited, 21, voicing(0, 0), &tuning, scale);
    assert_eq!(
        rows.voiced, 21,
        "step 20 changed: the rows from it are voiced again, up to 21"
    );
    let _ = rows.before(&edited, 3, voicing(1, 0), &tuning, scale);
    assert_eq!(rows.voiced, 3, "a new octave voices from the anchor");
}

/// The store is copied on the audio thread at a schedule swap, so it stays
/// small: under 8 KiB.
#[test]
fn the_store_stays_small() {
    let size = std::mem::size_of::<Rows>();
    println!(
        "Rows: {size} bytes; Chord Sequencer: {} bytes",
        std::mem::size_of::<ChordPlayer>()
    );
    assert!(size <= 8 * 1024, "{size} bytes");
}
