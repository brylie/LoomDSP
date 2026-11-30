//! The canvas's neutral surfaces, the controls' fills and edges, and the
//! canvas's text (visual-system.md, Surfaces).

crate::group! {
    /// What the canvas draws its marks on, and its text.
    pub struct Surfaces {
        /// The background behind the tiles.
        canvas: Colour,
        /// A tile's body.
        tile: Colour,
        /// The line round a tile: what separates one tile from the next.
        tile_edge: Colour,
        /// A tile's header: the tile's own fill, the same for every family.
        header: Colour,
        /// The area a face draws in. Decoration.
        face_well: Colour,
        /// A knob's and an XY pad's recessed body. Decoration.
        knob_body: Colour,
        /// The dots of the canvas grid. Decoration.
        canvas_dot: Colour,
        /// The raised body of a control a player presses or types into.
        control_body: Colour,
        /// The fill behind control text and in an inactive toggle's track.
        control_track: Colour,
        /// Knob and fader tracks and control outlines, with no text on them.
        control_edge: Colour,
        /// Titles and bright text on the canvas.
        text: Colour,
        /// Port labels and quieter text on the canvas.
        text_dim: Colour,
    }
}
