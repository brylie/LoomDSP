//! Unit tests for Note repeat's list of future events.

use super::pending::{Added, Event, PENDING, Pending};
use kudelma_dsp::voice::{Note, NoteId};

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
        assert_eq!(pending.add(event(due, start, id)), Added::Waits);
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
        assert_eq!(pending.add(event(100 + n, true, n)), Added::Waits);
    }
    // A later start is the one dropped.
    assert_eq!(pending.add(event(10_000, true, 999)), Added::Dropped);
    // An end takes the place of the start due last.
    assert_eq!(pending.add(event(10_000, false, 1_000)), Added::Waits);
    assert_eq!(pending.len(), PENDING);
    let ids: Vec<u64> = std::iter::from_fn(|| pending.due(u64::MAX))
        .map(|e| e.note.id.0)
        .collect();
    assert!(!ids.contains(&(PENDING as u64 - 1)));
    assert_eq!(ids.last(), Some(&1_000));
}

/// A list that holds only ends gives back the end due last when one more
/// comes, so that note ends now and no note is left without its end.
#[test]
fn a_list_full_of_ends_gives_back_the_end_due_last() {
    let mut pending = Pending::new(note(0));
    for n in 0..PENDING as u64 {
        assert_eq!(pending.add(event(100 + n, false, n)), Added::Waits);
    }
    // An end due before the last one takes its place, and the last is given back.
    assert_eq!(
        pending.add(event(50, false, 1_000)),
        Added::EndNow(event(100 + PENDING as u64 - 1, false, PENDING as u64 - 1))
    );
    assert_eq!(pending.len(), PENDING);
    // An end due after every other is itself given back.
    assert_eq!(
        pending.add(event(100_000, false, 1_001)),
        Added::EndNow(event(100_000, false, 1_001))
    );
    let ids: Vec<u64> = std::iter::from_fn(|| pending.due(u64::MAX))
        .map(|e| e.note.id.0)
        .collect();
    assert_eq!(ids.first(), Some(&1_000));
    assert!(!ids.contains(&1_001));
}

/// Taking out a note's end frees its place, keeps the order of the rest, and
/// leaves a start of the same id.
#[test]
fn remove_end_takes_out_only_that_notes_end() {
    let mut pending = Pending::new(note(0));
    for (due, start, id) in [(5, false, 1), (3, true, 1), (4, false, 2), (6, false, 3)] {
        assert_eq!(pending.add(event(due, start, id)), Added::Waits);
    }
    pending.remove_end(NoteId(1));
    assert_eq!(pending.len(), 3);
    let order: Vec<(u64, bool)> = std::iter::from_fn(|| pending.due(10))
        .map(|e| (e.note.id.0, e.start))
        .collect();
    assert_eq!(order, vec![(1, true), (2, false), (3, false)]);
}
