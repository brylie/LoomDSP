//! Canvas shortcuts shared with the editor's shortcut help.

/// A canvas shortcut and the entry that explains it in the app.
pub struct Shortcut {
    /// Key identity. The focus owner checks modifiers.
    pub key: kudelma_ui_core::Key,
    /// How the shortcut appears in the app's help list.
    pub help: &'static str,
}

impl Shortcut {
    /// Matches a single letter from a toolkit key event.
    pub fn matches_letter(&self, text: &str) -> bool {
        matches!(self.key, kudelma_ui_core::Key::Character(key) if text.eq_ignore_ascii_case(key.encode_utf8(&mut [0; 4])))
    }
}

/// A opens the browser at the pointer or at the centre of the view.
pub const ADD: Shortcut = Shortcut {
    key: kudelma_ui_core::Key::Character('a'),
    help: "A opens the module browser at the pointer or canvas centre. Type, then Enter adds.",
};

/// C opens the port picker for the selected tile.
pub const CABLE: Shortcut = Shortcut {
    key: kudelma_ui_core::Key::Character('c'),
    help: "C opens the cable picker on the selected tile.",
};

/// Space with no control focused toggles the Transport's Run control.
pub const RUN: Shortcut = Shortcut {
    key: kudelma_ui_core::Key::Space,
    help: "Space toggles Run when no control has focus.",
};

/// Cmd+0 (Ctrl+0) zooms to 100%, where every floor holds.
pub const ZOOM_ACTUAL: Shortcut = Shortcut {
    key: kudelma_ui_core::Key::Character('0'),
    help: "Cmd+0 (Ctrl+0) zooms to 100%.",
};

/// Cmd+= or Cmd++ zooms in by one wheel step.
pub const ZOOM_IN: Shortcut = Shortcut {
    key: kudelma_ui_core::Key::Character('='),
    help: "Cmd+= or Cmd++ (Ctrl+= or Ctrl++) zooms in one step.",
};

/// Cmd+- zooms out by one wheel step.
pub const ZOOM_OUT: Shortcut = Shortcut {
    key: kudelma_ui_core::Key::Character('-'),
    help: "Cmd+- (Ctrl+-) zooms out one step.",
};

/// Home or F frames the patch.
pub const FRAME: Shortcut = Shortcut {
    key: kudelma_ui_core::Key::Home,
    help: "Home or F frames the patch: every tile fits in the canvas.",
};

/// Shortcuts whose help is drawn straight from their bindings. The zoom
/// keys work while the canvas holds the keys, wherever the pointer is, and
/// Cmd+0, Cmd+=, and Cmd+- also from a focused toolbar button
/// (visual-system.md, Zoom from the keyboard).
pub const EDITOR_SHORTCUTS: [Shortcut; 7] = [ADD, CABLE, RUN, ZOOM_ACTUAL, ZOOM_IN, ZOOM_OUT, FRAME];
