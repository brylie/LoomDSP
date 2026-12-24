//! The family icons and the warning and error triangles (visual-system.md,
//! Family icons, The icons' path data).

crate::group! {
    /// The icons: each is SVG path data on a 16-unit grid, a stroke path
    /// and a fill path (filled by the even-odd rule), our own drawings.
    pub struct Icons {
        /// Sources: a wave.
        sources: Icon,
        /// Filters and effects: a falling curve.
        filters_and_effects: Icon,
        /// Modulation: a contour.
        modulation: Icon,
        /// Time and rhythm: a ring with a hand.
        time_and_rhythm: Icon,
        /// Notes and pitch: a note.
        notes_and_pitch: Icon,
        /// Logic and math: a plus and a minus.
        logic_and_math: Icon,
        /// Level and routing: two faders.
        level_and_routing: Icon,
        /// Interface: a plug.
        interface: Icon,
        /// A sub-patch: a box inside a box.
        sub_patch: Icon,
        /// A module this build does not have: a question mark.
        unknown: Icon,
        /// A warning: an outline triangle and its mark.
        warning: Icon,
        /// An error: the same triangle filled, its mark cut out.
        error: Icon,
        /// The arrow on the outline of the place a dragged control would
        /// take: a filled corner just outside the outline's top-left
        /// corner, with its point on that corner, pointing in.
        drop_arrow: Icon,
        /// Undo: an arrow back to the left over a hook.
        undo: Icon,
        /// Redo: the same, to the right.
        redo: Icon,
        /// Add: a plus.
        add: Icon,
        /// A menu button's mark: a small chevron down.
        menu: Icon,
        /// The sidebar: a window with its right column ruled off.
        sidebar: Icon,
        /// Help: a question mark in a circle, the sidebar header's Help
        /// button.
        help: Icon,
        /// A submenu: a small triangle pointing right, in a menu item's key
        /// column, as Open recent's; also an Outline section that is closed.
        submenu: Icon,
        /// An Outline section that is open: a small triangle pointing down.
        expanded: Icon,
        /// Remove: a small ×, the quiet icon button that takes an item out
        /// of the sidebar, such as a modulation card.
        remove: Icon,
        /// A push-pin, outlined: the inspector's toggle that shows a row's
        /// item on the panel, while it is not shown.
        pin: Icon,
        /// The same push-pin with its head filled: the toggle while the
        /// item is on the panel.
        pinned: Icon,
        /// The family icons' one colour.
        colour: Colour,
        /// The width of every icon's stroke, in logical pixels at any size.
        stroke: Stroke,
        /// A family icon on a tile's header, at 100% zoom.
        header: Size,
        /// An icon on a row: the module browser, help, the triangles, and
        /// a menu button's chevron.
        row: Size,
        /// An icon on a button of the window: a 20 px glyph in a 32 px
        /// button, as a module's icons are drawn.
        button: Size,
    }
}

impl Icons {
    /// The grid every icon's path data is drawn on: 16 units across, `0 0`
    /// at the top left. A property of the drawings, not a style choice.
    pub const GRID: f32 = 16.0;

    /// The icon named `name`, as a family names its icon
    /// (`kudelma_core::Family::icon`), or `sub_patch`, `unknown`,
    /// `warning`, `error`.
    pub fn named(&self, name: &str) -> Option<crate::Icon> {
        Some(match name {
            "sources" => self.sources,
            "filters_and_effects" => self.filters_and_effects,
            "modulation" => self.modulation,
            "time_and_rhythm" => self.time_and_rhythm,
            "notes_and_pitch" => self.notes_and_pitch,
            "logic_and_math" => self.logic_and_math,
            "level_and_routing" => self.level_and_routing,
            "interface" => self.interface,
            "sub_patch" => self.sub_patch,
            "unknown" => self.unknown,
            "warning" => self.warning,
            "error" => self.error,
            "undo" => self.undo,
            "redo" => self.redo,
            "add" => self.add,
            "menu" => self.menu,
            "sidebar" => self.sidebar,
            "help" => self.help,
            "submenu" => self.submenu,
            "expanded" => self.expanded,
            "remove" => self.remove,
            "pin" => self.pin,
            "pinned" => self.pinned,
            _ => return None,
        })
    }
}
