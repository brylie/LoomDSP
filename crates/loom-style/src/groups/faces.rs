//! Each face kind's size, stroke, and marks (module-faces.md). The response
//! curve's come with #946; the number line's and the phase ring's draw with
//! #947, and their minimum sizes are here already so the floor covers every
//! kind.
//!
//! The well's padding, the handle's size and target, the focus inset, the
//! readout row, and the minimum sizes are layout: the canvas reads them from
//! `DARK` at compile time, because hit-testing and placement use them. The
//! rest is look, read from the borrowed style (visual-system.md, How the
//! definition is built).

crate::group! {
    /// The faces' tokens.
    pub struct Faces {
        /// The well a face draws in: its corner and the room inside it.
        well: (FaceWell),
        /// A face's handle.
        handle: (FaceHandle),
        /// How far a focused face's ring sits inside its area, at its outer
        /// edge, so it never covers a port row or a control.
        focus_inset: Spacing,
        /// A response curve's line.
        curve: (FaceCurve),
        /// The orange line through a handle at its frequency, the face's
        /// height (G9).
        cutoff_line: (CutoffLine),
        /// The opacity of the pink band that shows how far inputs and
        /// assignments move a frequency now (G11).
        band_alpha: Ratio,
        /// The width of the line at each end of the band, in the full
        /// assignment colour, which makes the band's reach a mark of 3:1 or
        /// more on the well where its fill alone is not.
        band_edge: Stroke,
        /// The octave grid: decoration (G12).
        grid: Colour,
        /// The grid's line width.
        grid_width: Rule,
        /// What is happening now inside a face: a playhead, a hand, a live
        /// point (G15). Never an outline: white edges mean selection.
        now: Colour,
        /// The height of the row of readouts under a response curve (G8).
        readout_row: Size,
        /// Each face kind's smallest size at 100% zoom, under which it shows
        /// its spoken line as text (module-faces.md, A face on a tile).
        min: (FaceMinimums),
    }
}

crate::group! {
    /// The well a face draws in (G16).
    pub struct FaceWell {
        /// Its corner radius.
        radius: Radius,
        /// The room between its edge and its text.
        padding: Spacing,
    }
}

crate::group! {
    /// A handle on a face (G10). Its edge is the handle edge every control
    /// handle has, `canvas.controls.handle_edge`.
    pub struct FaceHandle {
        /// Its side.
        size: Size,
        /// The side of the square round its centre that takes a press: at
        /// least 24 px (WCAG 2.2, SC 2.5.8).
        target: Size,
    }
}

crate::group! {
    /// A response curve's line (G13).
    pub struct FaceCurve {
        /// Its width.
        width: Stroke,
        /// Its width while the face has focus, for the response its handle
        /// sits on, and for a response whose output's row has focus or the
        /// pointer.
        focus_width: Stroke,
    }
}

crate::group! {
    /// The cutoff line through a handle (G9).
    pub struct CutoffLine {
        /// Its width.
        width: Stroke,
        /// Its dash and the space after it.
        dash: [Size; 2],
    }
}

crate::group! {
    /// The smallest size of each face kind, at 100% zoom.
    pub struct FaceMinimums {
        /// A response curve: width and height.
        response_curve: [Size; 2],
        /// A number line: width and height.
        number_line: [Size; 2],
        /// A phase ring with one ring: across.
        phase_ring_one: Size,
        /// A phase ring with two rings: across.
        phase_ring_two: Size,
    }
}
