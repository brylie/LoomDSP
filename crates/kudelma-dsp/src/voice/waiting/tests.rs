use super::*;

/// The waiting notes come free in the order they started waiting.
#[test]
fn notes_end_in_the_order_they_started_waiting() {
    let mut waiting = Waiting::<4>::default();
    for id in [3, 1, 2] {
        assert_eq!(waiting.start(NoteId(id)), None);
    }
    let mut order = Vec::new();
    while let Some(id) = waiting.next_free(|_| false) {
        order.push(id.0);
    }
    assert_eq!(order, [3, 1, 2]);
    assert!(waiting.iter().next().is_none());
}

/// A note something still keeps stays waiting; the others come free.
#[test]
fn a_kept_note_stays_waiting() {
    let mut waiting = Waiting::<4>::default();
    waiting.start(NoteId(1));
    waiting.start(NoteId(2));
    assert_eq!(waiting.next_free(|id| id == NoteId(1)), Some(NoteId(2)));
    assert_eq!(waiting.next_free(|id| id == NoteId(1)), None);
    assert!(waiting.is_waiting(NoteId(1)));
}

/// When the list is full, the note that has waited longest gives its place
/// and is returned, so a new note never waits for room.
#[test]
fn a_full_list_gives_up_the_longest_waiting_note() {
    let mut waiting = Waiting::<2>::default();
    waiting.start(NoteId(1));
    waiting.start(NoteId(2));
    assert_eq!(waiting.start(NoteId(3)), Some(NoteId(1)));
    assert!(!waiting.is_waiting(NoteId(1)));
    assert!(waiting.is_waiting(NoteId(2)) && waiting.is_waiting(NoteId(3)));
    assert_eq!(waiting.next_free(|_| false), Some(NoteId(2)));
}

/// A note that already waits keeps its place when it starts again.
#[test]
fn a_waiting_note_keeps_its_place() {
    let mut waiting = Waiting::<4>::default();
    waiting.start(NoteId(1));
    waiting.start(NoteId(2));
    assert_eq!(waiting.start(NoteId(1)), None);
    assert_eq!(waiting.next_free(|_| false), Some(NoteId(1)));
}

/// A stopped note no longer waits, and its slot is free again.
#[test]
fn a_stopped_note_no_longer_waits() {
    let mut waiting = Waiting::<1>::default();
    waiting.start(NoteId(1));
    assert!(waiting.stop(NoteId(1)));
    assert!(!waiting.stop(NoteId(1)));
    assert_eq!(waiting.start(NoteId(2)), None, "the slot is free");
    waiting.clear();
    assert!(!waiting.is_waiting(NoteId(2)));
}
