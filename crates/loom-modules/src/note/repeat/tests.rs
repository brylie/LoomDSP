//! Unit tests for Note repeat's list of future events.

use super::pending::{Event, PENDING, Pending};
use loom_dsp::voice::{Note, NoteId};

/// A note with id `id`.
fn note(id: u64) -> Note {
    Note {
        id: NoteId(id),
        pitch: 0.0,
        velocity: 1.0,
        pressure: 0.0,
        timbre: 0.0,
    }
}

/// An event due on `due`, a start or an end, for note `id`.
fn event(due: u64, start: bool, id: u64) -> Event {
    Event {
        due,
        start,
        note: note(id),
        length: 1,
    }
}

/// Events come out by frame; on one frame, ends before starts, and each
/// kind in the order it was added.
#[test]
fn events_come_out_by_frame_with_ends_first() {
    let mut pending = Pending::new(note(0));
    for (due, start, id) in [(5, true, 1), (3, true, 2), (5, false, 3), (5, true, 4), (3, false, 5)] {
        assert!(pending.add(event(due, start, id)));
    }
    assert_eq!(pending.due(2), None);
    let order: Vec<u64> = std::iter::from_fn(|| pending.due(10)).map(|e| e.note.id.0).collect();
    assert_eq!(order, vec![5, 2, 3, 1, 4]);
}

/// A full list drops the start due last, never an end while a start is
/// there, and keeps every end that comes.
#[test]
fn a_full_list_drops_the_start_due_last() {
    let mut pending = Pending::new(note(0));
    for n in 0..PENDING as u64 {
        assert!(pending.add(event(100 + n, true, n)));
    }
    // A later start is the one dropped.
    assert!(!pending.add(event(10_000, true, 999)));
    // An end takes the place of the start due last.
    assert!(pending.add(event(10_000, false, 1_000)));
    assert_eq!(pending.len(), PENDING);
    let ids: Vec<u64> = std::iter::from_fn(|| pending.due(u64::MAX))
        .map(|e| e.note.id.0)
        .collect();
    assert!(!ids.contains(&(PENDING as u64 - 1)));
    assert_eq!(ids.last(), Some(&1_000));
}
