//! The notes on a sub-patch tile's inspector about its surface: that
//! nothing is exposed, or what the tile does not draw.

use super::{Looks, body};
use crate::inspector::SubPatchRows;
use kudelma_ui::Element;
use kudelma_ui::access::Access;

/// Said on a sub-patch tile whose surface has nothing.
const NOTHING: &str = "Nothing exposed. Open it and press the pin of a parameter or a display.";

/// The notes for the sub-patch tile `s`, each a line of quiet text that a
/// screen reader reads as it is.
pub(super) fn surface_notes(s: &SubPatchRows, looks: Looks) -> Vec<Element> {
    let mut notes = Vec::new();
    if s.params.is_empty() && s.displays.is_empty() {
        notes.push(
            body(NOTHING, looks.quiet)
                .key("nothing_exposed")
                .access(Access::label(NOTHING)),
        );
    }
    if let Some(note) = &s.grid_note {
        notes.push(
            body(note, looks.quiet)
                .key("grid_note")
                .access(Access::label(note.as_str())),
        );
    }
    notes
}
