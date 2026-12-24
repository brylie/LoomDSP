//! The picture of a patch: a map of small squares, each with its module's
//! icon (patch-library.md, The picture).

crate::group! {
    /// The picture of a patch. Its colours are the canvas's.
    pub struct Picture {
        /// A square's side.
        square: Size,
        /// A square's corner radius.
        radius: Radius,
        /// The side of the icon in a square.
        icon: Size,
        /// The width of the icon's stroke.
        icon_stroke: Stroke,
        /// The space between two columns.
        column_gap: Spacing,
        /// The least space between two columns, in a picture that would be
        /// too wide.
        least_column_gap: Spacing,
        /// From the top of one square to the top of the next below it.
        row: Size,
        /// The extra space between two columns of icons view whose modules
        /// stand apart on the canvas (zoom-to-icons.md, rule 2).
        apart_column: Spacing,
        /// The same between two rows.
        apart_row: Spacing,
        /// The room round a name, over the box in the canvas colour that
        /// lets it read over a line.
        name_pad: Spacing,
        /// The space between two lanes.
        lane: Spacing,
        /// The least space between a lane and a square, or the name above
        /// it, in the same column.
        clear: Spacing,
        /// The space around everything.
        margin: Spacing,
        /// A line that carries one side.
        line: Stroke,
        /// A line that carries stereo.
        stereo_line: Stroke,
    }
}
