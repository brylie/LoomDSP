//! Tests for Chord Parts' read-out: what the face reads is what each part
//! holds, Bass first (module-faces.md, The part cells).

use super::PARTS_COUNT;
use super::readout::{DRAW, PartRows, read};

/// The read-out of `rows`, as the face reads it.
fn round_trip(rows: &PartRows) -> kudelma_core::PartCells {
    let mut words = vec![0; DRAW.words];
    rows.write(&mut words);
    read(&words)
}

/// A frame of four notes gives each part its note, Bass first, and counts
/// them all.
#[test]
fn each_part_reads_its_own_note() {
    let mut rows = PartRows::new(0.0);
    rows.frame(4, [Some(0.0), Some(0.04 / 1.2), Some(0.07 / 1.2), Some(0.1 / 1.2)]);
    let cells = round_trip(&rows);
    assert_eq!(cells.notes, 4);
    let pitches: Vec<_> = cells.parts.iter().map(|part| part.pitch).collect();
    assert_eq!(
        pitches,
        [Some(0.0), Some(0.04 / 1.2), Some(0.07 / 1.2), Some(0.1 / 1.2)],
        "Bass first"
    );
    assert!(cells.parts.iter().all(|part| part.held && part.starts == 1));
    assert_eq!(cells.more(), 0);
}

/// Six notes fill the four parts and leave two counted, not sent.
#[test]
fn notes_past_the_top_part_are_counted() {
    let mut rows = PartRows::new(0.0);
    rows.frame(6, [Some(0.0), Some(0.01), Some(0.02), Some(0.03)]);
    assert_eq!(round_trip(&rows).more(), 2);
}

/// A part that lets go keeps its pitch but is no longer held, and a part
/// that never had a note reads no pitch.
#[test]
fn a_released_part_keeps_its_pitch_unheld() {
    let mut rows = PartRows::new(0.0);
    rows.frame(1, [Some(0.25), None, None, None]);
    rows.frame(0, [None; PARTS_COUNT]);
    let cells = round_trip(&rows);
    assert!(!cells.parts[0].held);
    assert_eq!(cells.parts[0].pitch, Some(0.25));
    assert_eq!(cells.parts[1].pitch, None, "Part 2 never had a note");
}

/// A note that starts and ends between two reads still moves its part's
/// count of starts, so the face can show it.
#[test]
fn a_short_note_moves_the_count() {
    let mut rows = PartRows::new(0.0);
    let before = rows.version();
    rows.frame(1, [Some(0.1), None, None, None]);
    rows.frame(0, [None; PARTS_COUNT]);
    let cells = round_trip(&rows);
    assert_eq!(cells.parts[0].starts, 1);
    assert!(!cells.parts[0].held);
    assert_ne!(rows.version(), before);
}

/// A new pitch on a held part is a new note; the same pitch again is not.
#[test]
fn a_new_pitch_is_a_new_note() {
    let mut rows = PartRows::new(0.0);
    rows.frame(1, [Some(0.1), None, None, None]);
    rows.frame(1, [Some(0.1), None, None, None]);
    assert_eq!(round_trip(&rows).parts[0].starts, 1);
    rows.frame(1, [Some(0.2), None, None, None]);
    assert_eq!(round_trip(&rows).parts[0].starts, 2);
}

/// Clearing forgets every note but moves the version on, so the screen
/// reads the empty parts.
#[test]
fn clearing_moves_the_version_on() {
    let mut rows = PartRows::new(0.0);
    rows.frame(1, [Some(0.1), None, None, None]);
    let version = rows.version();
    let cleared = rows.cleared(0.0);
    assert!(cleared.version() != version);
    assert_eq!(round_trip(&cleared).parts[0].starts, 0);
}
