//! The window's palette (visual-system.md, Palette tokens and Overlays) and
//! the focus ring. The other chrome metrics join with #948.

crate::group! {
    /// The window's colours, and the focus ring that the canvas reads too.
    pub struct Chrome {
        /// The fill of the window's panels.
        panel_fill: Colour,
        /// Body text on the panels.
        text: Colour,
        /// Quiet text: details, IDs, a closed tab's title, a field's edge.
        quiet: Colour,
        /// Links, a highlighted row's outline, a switch that is on.
        accent: Colour,
        /// A raised fill: open tabs, cards, dialogs, hover text.
        raised: Colour,
        /// Rules and the borders of floating panels.
        edge: Colour,
        /// An error's text in the status bar, and a refused field's outline.
        error_text: Colour,
        /// A warning's text in the status bar, until #948.
        warning_text: Colour,
        /// The wash over the window behind a dialog.
        scrim: Colour,
        /// Help's darker backdrop.
        help_scrim: Colour,
        /// The fill behind selected text, and behind an inspector row lit as
        /// a drop target.
        text_selection: Colour,
        /// The opacity of a modulation card's fill and border.
        card_alpha: Ratio,
        /// The shadow under a menu.
        menu_shadow: (Shadow),
        /// The focus ring, on the panels and on the canvas.
        focus: (Focus),
    }
}

crate::group! {
    /// A drop shadow.
    pub struct Shadow {
        /// Its colour.
        colour: Colour,
        /// How far it falls right.
        offset_x: Size,
        /// How far it falls down.
        offset_y: Size,
        /// Its blur.
        blur: Size,
    }
}

crate::group! {
    /// The focus ring's metrics (ui-layer.md, section 6).
    pub struct Focus {
        /// The ring's width.
        width: Stroke,
        /// The room between the ring and what it marks.
        gap: Spacing,
    }
}
