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
        /// A warning: an outline triangle and its mark.
        warning: Icon,
        /// An error: the same triangle filled, its mark cut out.
        error: Icon,
        /// The arrow on the outline of the place a dragged control would
        /// take: a filled corner just outside the outline's top-left
        /// corner, with its point on that corner, pointing in.
        drop_arrow: Icon,
        /// The family icons' one colour.
        colour: Colour,
        /// The width of every icon's stroke, in logical pixels at any size.
        stroke: Stroke,
        /// A family icon on a tile's header, at 100% zoom.
        header: Size,
        /// An icon on a row: the module browser, help, the triangles.
        row: Size,
    }
}

impl Icons {
    /// The grid every icon's path data is drawn on: 16 units across, `0 0`
    /// at the top left. A property of the drawings, not a style choice.
    pub const GRID: f32 = 16.0;

    /// The icon named `name`, as a family names its icon
    /// (`loom_core::Family::icon`), or `sub_patch`, `warning`, `error`.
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
            "warning" => self.warning,
            "error" => self.error,
            _ => return None,
        })
    }
}
