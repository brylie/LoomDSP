//! Unit tests for Note hold's list of sounding notes.

use super::{HELD, Held, Hold};
use loom_core::ModuleConfig;
use loom_dsp::voice::NoteId;

/// A sounding note of id `id` that rose on frame `rise`.
fn held(id: u64, rise: u64) -> Held {
    Held {
        id: NoteId(id),
        input: None,
        rise,
        end: None,
        factor: 1.0,
        waiting: false,
        latched: false,
        serial: 0,
    }
}

/// A full list makes room for a new pitch by ending the note that started
/// first; a pitch that already sounds keeps its own place.
#[test]
fn a_full_list_ends_the_note_that_started_first() {
    let mut hold = Hold::new(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 64,
    });
    // Slot 5 rose first.
    for (slot, note) in hold.notes.iter_mut().enumerate() {
        let rise = if slot == 5 { 1 } else { 100 + slot as u64 };
        *note = Some(held(1_000 + slot as u64, rise));
    }
    assert_eq!(hold.notes.len(), HELD);
    assert_eq!(hold.slot_for(NoteId(1_007)), 7);
    assert!(hold.notes[5].is_some());
    assert_eq!(hold.slot_for(NoteId(9_999)), 5);
    assert!(hold.notes[5].is_none());
}
