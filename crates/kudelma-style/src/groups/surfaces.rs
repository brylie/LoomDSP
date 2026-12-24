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
        /// The middle of a raised body a hand moves or presses: a knob, a
        /// fader's cap, a button that is off.
        cap: Colour,
        /// A sunk body that is read or filled in: a box, a display.
        well: Colour,
        /// A well under the pointer that opens or takes text, a select or
        /// a field: one step lighter than [`well`](Self::well).
        well_hovered: Colour,
        /// The slot a cap slides in, and an empty step.
        slot: Colour,
        /// The raised body of a control a player presses or types into.
        control_body: Colour,
        /// The fill behind control text and in an inactive toggle's track.
        control_track: Colour,
        /// Knob and fader tracks and control outlines, with no text on them.
        control_edge: Colour,
        /// A white key of the Keys widget: light, so the keys read as a
        /// piano's (panel-widgets.md, Keys).
        key_white: Colour,
        /// A black key of the Keys widget.
        key_black: Colour,
        /// A held white key: the amber of an on toggle, dark, so it stands
        /// out from the light key.
        key_held_white: Colour,
        /// A held black key: the amber of an on toggle, light, so it stands
        /// out from the dark key.
        key_held_black: Colour,
        /// A held white key whose note sounds in another octave than the
        /// keys play now: the held amber, dimmed (panel-widgets.md, Keys).
        key_away_white: Colour,
        /// A held black key whose note sounds in another octave.
        key_away_black: Colour,
        /// Titles and bright text on the canvas.
        text: Colour,
        /// Port labels and quieter text on the canvas.
        text_dim: Colour,
    }
}
