//! The canvas's own marks, and the factors of the colours it mixes from
//! other tokens. Its metrics join with #943 and #945.

crate::group! {
    /// The canvas's own marks and mixes.
    pub struct Canvas {
        /// The bar that stands in for a title too small to draw.
        title_bar: Colour,
        /// The bar that stands in for a label or caption too small to draw.
        text_bar: Colour,
        /// The marquee's fill while a box is dragged to select.
        marquee: Colour,
        /// The outline of a control armed for MIDI learn.
        learn_armed: Colour,
        /// The ring round a control that would take a dragged output as an
        /// assignment.
        drop_target: Colour,
        /// The ring round the picked part inside a range.
        part_focus: Colour,
        /// The grip that resizes a tile.
        grip: Colour,
        /// The ring round the port under the pointer.
        port_hover: Colour,
        /// How far cables out of focus dim: their opacity.
        cable_dim: Ratio,
        /// The opacity of the tile-coloured veil over a control out of use.
        veil: Ratio,
        /// How far a clock mark's accent mixes toward the dim text.
        clock_mark_mix: Ratio,
        /// A clock mark's opacity.
        clock_mark_alpha: Ratio,
        /// How much of its alpha a turned-off assignment keeps.
        assignment_off_alpha: Ratio,
        /// How far a family accent mixes toward the text, for a meter bar
        /// from zero and a shape preview's line.
        family_tint_mix: Ratio,
        /// How far a scope's bright trace mixes from light on toward the
        /// text.
        trace_bright_mix: Ratio,
        /// How far a scope's dim trace mixes from light off toward light on.
        trace_dim_mix: Ratio,
        /// The room between the grid's dots, in world units.
        grid_dot_spacing: Size,
        /// A grid dot's radius, in screen pixels at a display scale of 1.
        grid_dot_radius: Size,
        /// How far apart the dots are on screen, in pixels at a display
        /// scale of 1, when they start to fade, and the distance over which
        /// they fade out.
        grid_dot_fade: Size,
    }
}
