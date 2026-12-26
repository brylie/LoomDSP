//! The chord a new Chord Sequencer starts with, so it sounds at once
//! (p2-modules.md, The chord picker).

use super::*;

/// The Chord Sequencer's row of chords.
const CHORDS: DataKey = data!(note::CHORD_SEQUENCER, "chords");

/// Puts C major in the first step of `id`, if it is a Chord Sequencer the
/// player just added. The chord is data of this module, and the slot's own
/// default stays empty, so a file with an empty row opens as it was saved.
pub(crate) fn first_chord(controller: &mut Controller, id: ModuleId) {
    let is_new =
        (controller.graph().node(id)).is_some_and(|node| std::ptr::eq(node.descriptor, &note::CHORD_SEQUENCER));
    let Some(root) = NoteName::parse("C") else {
        return;
    };
    let c_major = ChordEntry::Chord(Chord {
        root: ChordRoot::Name(root),
        shape: ChordShape::Major,
        inversion: None,
        octave_spread: None,
    });
    if is_new && let Some(pattern) = Pattern::default().with_chord(0, 0, Some(c_major)) {
        // The module is not in the engine yet, so this waits for nothing. A
        // refusal would leave the row empty, as a file's is.
        let _ = controller.set_data(id, CHORDS.index(), SlotData::Pattern(Arc::new(pattern)));
    }
}

#[cfg(test)]
mod tests;
