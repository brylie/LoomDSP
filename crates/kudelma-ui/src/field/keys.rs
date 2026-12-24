//! A field's keys, as the field kind decides them (ui-layer.md, section 6,
//! rule 6, step 4; section 8): whether the focused field takes input, which
//! of its editor's calls a key or an input method's event goes to, and
//! what of the field must show after. The runtime finds the focus, weighs
//! its gate, and carries out what a [`KeyUse`] asks of the driver and the
//! app: the clipboard, the paste, and the app's messages.

use super::{KeyUse, Lines};
use crate::widget::Gate;
use crate::window::{FieldShow, Window};
use kudelma_ui_core::{Event, Platform, UiId};
use std::time::Instant;

impl Window {
    /// Whether the field with UI ID `id` takes input now: it is one of the
    /// runtime's fields, its element is still in its panel, and `gate`
    /// says it is not turned off (section 7, rule 22) and not below the
    /// layer taking input (section 5, rule 3). A key and a screen reader's
    /// text action both ask this, so the two follow one rule.
    pub(crate) fn field_takes_input(&self, id: &UiId, gate: Gate) -> bool {
        // A rebuild may have removed the element before the layout that
        // drops its state.
        self.fields.has(id) && self.has_node(id) && !gate.off && gate.in_layer
    }

    /// Whether the input method is composing in the field `id`, while it
    /// takes input.
    pub(crate) fn field_composing(&self, id: &UiId, gate: Gate) -> bool {
        self.field_takes_input(id, gate) && self.fields.get(id).is_some_and(super::FieldState::composing)
    }

    /// A key or an input method's event on the focused field `id`. `None`
    /// when the field takes no input, so the event goes on, or for any
    /// other event. Every key event counts, not only a press: a release
    /// may end the input method's work. After the edit it asks for what
    /// must show: Home or End in a multi-line field on a Mac shows its
    /// start or end and the caret stays; any other edit or caret move
    /// shows the caret. Either waits for a current layout, and the last
    /// asked for wins.
    pub(crate) fn field_key(&mut self, id: &UiId, event: &Event, now: Instant, gate: Gate) -> Option<KeyUse> {
        if !self.field_takes_input(id, gate) {
            return None;
        }
        let used = match event {
            Event::Key(key) => self.fields.key(id, key, now, Platform::current()),
            Event::Ime(ime) => self.fields.ime(id, ime, now),
            _ => return None,
        };
        // Home and End move nothing, so they ask for a redraw, whose
        // layout then scrolls.
        if let Some(edge) = used.reveal {
            self.caret_reveal = Some((id.clone(), FieldShow::Edge(edge)));
        } else if used.edited || used.redraw {
            self.follow_caret(id);
        }
        Some(used)
    }

    /// Asks for the caret of the field `id` to be kept in view after an
    /// edit or a caret move in it, when it shows many lines: the containers
    /// around it follow at the next layout, which has the field's new
    /// height (section 8, rule 7). A single-line field scrolls inside
    /// itself instead.
    pub(crate) fn follow_caret(&mut self, id: &UiId) {
        if self.fields.get(id).is_some_and(|field| field.lines() == Lines::Many) {
            self.caret_reveal = Some((id.clone(), FieldShow::Caret));
        }
    }
}

#[cfg(test)]
mod tests;
