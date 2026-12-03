//! Keyboard focus among the runtime's own elements, and the nodes it gives
//! a screen reader (ui-layer.md, sections 6 and 7).
//!
//! The runtime keeps which of its elements has focus, and whether the
//! keyboard put it there, which is when a ring shows (section 6, rule 3).

use crate::view::Layer;
use crate::window::Window;
use accesskit::{Node, NodeId};
use loom_ui_core::{Color, UiId};

/// Where a step through the focus order lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusStep {
    /// On this focus stop.
    To(UiId),
    /// Past the first or the last stop, or there are none: focus leaves
    /// the order.
    PastEnd,
}

/// How a focus ring looks. The app fills it from its own style tokens: this
/// crate keeps no palette.
///
/// The ring must stand out against what it sits on: at least 3:1 against
/// the backgrounds around the focused element (WCAG 2.2, success criteria
/// 1.4.11 and 2.4.13), and at least 2 logical pixels wide. The app checks
/// its values against its own backgrounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingStyle {
    /// Its colour.
    pub color: Color,
    /// How wide its line is, in logical pixels.
    pub width: f32,
    /// How far outside the element's bounds it is drawn, in logical pixels.
    pub offset: f32,
}

/// The runtime's elements as a screen reader meets them, as last laid out:
/// one node per element with an [`Access`](crate::access::Access), nested
/// as the elements are, with a slot's panel inside the node around the
/// slot. Node IDs come from the app's table, so every node in the window
/// has an ID from one table (section 4, rule 4).
#[derive(Debug, Clone, Default)]
pub struct AccessNodes {
    /// Every node, parents before their children.
    pub nodes: Vec<(NodeId, Node)>,
    /// Each root panel, in draw order: its key, its layer, and its nodes
    /// that no other of its nodes holds. The app puts them in its tree
    /// where that panel is.
    pub roots: Vec<(UiId, Layer, Vec<NodeId>)>,
    /// The node of the element with focus, when one of these has it.
    pub focus: Option<NodeId>,
    /// The nodes that show a live value ([`Access::live`](crate::access::Access::live)).
    pub live: std::collections::BTreeSet<NodeId>,
    /// The message each status that names one says
    /// ([`Access::message`](crate::access::Access::message)).
    pub(crate) messages: std::collections::BTreeMap<NodeId, u64>,
    /// Each custom element's converted parts: what they were made from and
    /// their node IDs, so a send can leave unchanged parts out of its diff.
    pub(crate) part_keys: Vec<(UiId, crate::window::order::PartKey, Vec<NodeId>)>,
}

/// Which of the runtime's own elements has keyboard focus, and what a
/// layout still owes it. The runtime owns it, and lends it with the panels
/// ([`Panels`](crate::Panels)), so a layout through a driver's parts
/// settles the focus as [`Runtime::lay_out`](crate::Runtime::lay_out) does.
#[derive(Debug, Default)]
pub(crate) struct Focus {
    /// The element with focus. Private, so [`Focus::set`] is the only way
    /// to change it and no move escapes its count; read it with
    /// [`Focus::id`].
    id: Option<UiId>,
    /// The keyboard, or a focus effect, put it there, so a ring shows
    /// (ui-layer.md, section 6, rule 3). A press does not.
    pub(crate) ring: bool,
    /// A focus effect named a UI ID that no laid-out stop has yet, such as
    /// a field in a panel opened in the same turn. The next layout takes it
    /// if a focus stop has it by then, and drops it otherwise; a focus that
    /// moves first drops it too.
    pub(crate) wanted: Option<UiId>,
    /// The wanted focus that shows no ring when taken: one a focus effect
    /// that follows a pointer press asked for ([`Effects::focus_as_input`](crate::Effects::focus_as_input)).
    /// Kept by its UI ID, so another wanted focus never inherits it.
    pub(crate) wanted_quiet: Option<UiId>,
    /// The wanted focus that selects all of its field's text when taken:
    /// one a focus effect asked for with [`Selection::All`](crate::Selection::All).
    /// Kept by its UI ID, as the quiet mark is.
    pub(crate) wanted_select: Option<UiId>,
    /// The latest input that pressed something was a key, not the pointer:
    /// what [`Effects::focus_as_input`](crate::Effects::focus_as_input) reads.
    pub(crate) by_key: bool,
    /// The latest input was a key the keyboard repeats while it is held:
    /// what [`Context::repeated_key`](crate::Context::repeated_key) reads.
    pub(crate) repeat: bool,
    /// The focus the app was last told of ([`App::focus_moved`](crate::App::focus_moved)).
    pub(crate) reported: Option<UiId>,
    /// How many times the focused element changed: a held Space clicks
    /// only if this has not moved since it went down (ui-layer.md,
    /// section 3, rule 4), whatever moved the focus and back.
    pub(crate) moves: u64,
}

impl Focus {
    /// The element with focus, if any.
    pub(crate) fn id(&self) -> Option<&UiId> {
        self.id.as_ref()
    }

    /// Gives the focus to `id`, or to none, counting a change of element.
    /// Every path that moves the focus goes through here.
    pub(crate) fn set(&mut self, id: Option<UiId>) {
        if self.id != id {
            self.moves += 1;
        }
        self.id = id;
    }

    /// After a layout: takes a focus that a focus effect asked for before
    /// its element was laid out, or moves
    /// a focus whose element is gone to the first stop of the panel that
    /// held it, or to none when that panel is gone too or has no stop
    /// (section 6, rule 4). A focus it takes is brought into view, as any
    /// focus from an effect is (section 5, rule 12). Returns true when the
    /// focus it took asked to select all of its field's text.
    pub(crate) fn settle(&mut self, window: &mut Window) -> bool {
        // The quiet mark and the select mark go with the wanted focus,
        // taken or dropped, and count only for the ID they were set for.
        let quiet = self.wanted_quiet.take();
        let select = self.wanted_select.take();
        if let Some(wanted) = self.wanted.take()
            && window.stops().contains(&wanted)
        {
            window.reveal = Some(wanted.clone());
            self.ring = quiet.as_ref() != Some(&wanted);
            let select_all = select.as_ref() == Some(&wanted);
            self.set(Some(wanted));
            return select_all;
        }
        let Some(focus) = &self.id else {
            return false;
        };
        if !window.stops().contains(focus) {
            let fallback = window
                .panel_of(focus)
                .cloned()
                .and_then(|panel| window.first_stop_in(&panel));
            // The old field's waiting caret request goes with the focus.
            window.drop_caret_reveal_leaving(self.id.as_ref(), fallback.as_ref());
            self.set(fallback);
        }
        false
    }
}

#[cfg(test)]
mod tests;
