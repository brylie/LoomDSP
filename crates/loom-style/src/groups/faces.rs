//! Each face kind's size, stroke, and marks (module-faces.md), and each
//! kind's minimum size, under which it shows its spoken line as text.
//!
//! The well's padding, the handle's size and target, the focus inset, the
//! readout row, the legend's sizes, the minimum sizes, and the number line's and the phase
//! ring's sizes, widths, and ratios are layout: the canvas reads them from
//! `DARK` at compile time, because hit-testing, placement, and the room a
//! face keeps for its labels and rings use them. The rest is look, read
//! from the borrowed style: the colours, the zone's opacity, and the
//! response curve's lines (visual-system.md, Layout, not look).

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
        /// The legend under a face with more than one response (H3).
        legend: (FaceLegend),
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
        /// A number line's axis, dots, arrows, and brackets (G23 to G26).
        line: (FaceLine),
        /// A phase ring's rings, hands, step marks, fire mark, and lamp
        /// (G18 to G21).
        ring: (FaceRing),
        /// A taps face's stems and labels (module-faces.md, The taps face).
        taps: (FaceTaps),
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
        /// How far its sides stand in from the face's, and so from the
        /// outside of the tile's edge: half a pixel more than that edge at
        /// the Reduced step, so the edge is whole beside a well.
        inset: Spacing,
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
    /// A response curve's line (G13, H2).
    pub struct FaceCurve {
        /// Its width.
        width: Stroke,
        /// Its width while the face has focus, for the response its handle
        /// sits on, and for a response whose output's row has focus or the
        /// pointer.
        focus_width: Stroke,
        /// The line styles that tell a face's responses apart (H2).
        lines: (CurveLines),
    }
}

crate::group! {
    /// The line styles of a face's second, third, and fourth output: a mark
    /// and the space after it, in turn, along the curve from the graph's
    /// left edge. The first output's line is solid. Two marks of one type
    /// differ by line style, never by a second hue (G24, H2), so they read
    /// in greyscale.
    pub struct CurveLines {
        /// The second output's dashes.
        dash: [Size; 2],
        /// The third output's dots: no length of their own, so each is as
        /// wide as the line.
        dot: [Size; 2],
        /// The fourth output's dash and dot.
        dash_dot: [Size; 4],
    }
}

crate::group! {
    /// The legend under a response curve's graph (H3): a slot for each
    /// output, two to a row.
    pub struct FaceLegend {
        /// A row's height.
        row: Size,
        /// The length of a slot's sample of its output's line.
        sample: Size,
        /// The room between the sample and the name.
        gap: Spacing,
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
    /// A number line's parts (module-faces.md, the number line; G22 to
    /// G26). The axis is decoration: the dots, arrows, ticks, and labels are
    /// the marks, each at 3:1 or more on the well.
    pub struct FaceLine {
        /// The axis line's colour: decoration, as the board draws it (G23).
        axis: Colour,
        /// The axis line's width.
        axis_width: Rule,
        /// A tick's length below the axis: layout.
        tick: Size,
        /// A tick's width: a mark, in `text_dim`.
        tick_width: Stroke,
        /// A dot's side, for an input.
        dot: Size,
        /// The output's dot: larger, and ringed round its fill, so the
        /// result reads apart from the inputs by form, not colour alone
        /// (WCAG 2.2, SC 1.4.1; #947 fixes, item 3).
        output_dot: Size,
        /// An arrow's width: A solid, B dashed (G24).
        arrow_width: Stroke,
        /// An arrow head's arm, and the arrow at an axis's end that says a
        /// value is past it (G23).
        arrow_head: Size,
        /// B's dash and the space after it (G24).
        dash: [Size; 2],
        /// A bracket's height across the axis, for Clamp's limits (G25).
        bracket: Size,
        /// The opacity of Phase Wrap and Fold's 0 to 1 zone (G22).
        zone_alpha: Ratio,
        /// The width of Divide's guard line at zero, in the warning colour
        /// (G25).
        guard_width: Stroke,
        /// The height of a single axis in the plot, from its bottom (0) to
        /// its top (1): layout, so a handle sits on it.
        level_one: Ratio,
        /// The heights of two rulers, input above and output below (G26):
        /// layout.
        levels_two: [Ratio; 2],
        /// The heights of two rulers on one scale, labelled once under the
        /// lower (Scale, G26): layout. Higher than `levels_two`, since the
        /// upper ruler keeps no label row, so a three-row face holds both
        /// and its labels inside the focus ring.
        levels_shared: [Ratio; 2],
    }
}

crate::group! {
    /// A phase ring's parts (module-faces.md, Which phase ring is which; G18
    /// to G21). Two rings of one type differ by width and lightness: the
    /// input ring is the Phase tint, thin, and the output ring full Phase
    /// violet, thick (G18). The track is decoration.
    pub struct FaceRing {
        /// The input ring's width (G18).
        input_width: Stroke,
        /// The output ring's width (G18).
        output_width: Stroke,
        /// The track under each ring: decoration.
        track: Colour,
        /// A hand's width: white, what is happening now (G19).
        hand_width: Stroke,
        /// The inner ring's radius as a share of the outer's: layout.
        inner: Ratio,
        /// A step's mark on Euclidean Rhythm's ring (G21): layout.
        step: Size,
        /// The step it is on, larger (G21): layout.
        step_now: Size,
        /// The width of Phase Trigger's fire mark at the wrap (G20).
        fire_mark: Stroke,
        /// Phase Trigger's lamp in the ring's middle, its largest radius
        /// (G20): layout.
        lamp: Size,
        /// The lamp's radius as its largest share of the ring's inner edge,
        /// so at the smallest size it leaves the track, arc, and hand in
        /// view: layout.
        lamp_share: Ratio,
        /// How much larger the step it is on is than the other steps, at
        /// least, wherever it fits (G21): layout.
        step_floor: Ratio,
        /// The room left between the step it is on and its neighbours:
        /// layout.
        step_gap: Size,
        /// The centre of the step it is on, as a share of its side: a hit's
        /// Gate-yellow centre, a rest's well-coloured one, so the white
        /// never hides which it is (WCAG 2.2, SC 1.4.1): layout.
        step_centre: Ratio,
    }
}

crate::group! {
    /// A taps face's parts (module-faces.md, The taps face). Its axis and
    /// ticks are the number line's; its stems are marks in the audio role,
    /// later repeats in `text_dim`, each at 3:1 on the well.
    pub struct FaceTaps {
        /// A stem's width.
        stem_width: Stroke,
        /// The least room between a decade tick's label and every other
        /// label on the axis: layout.
        label_room: Size,
        /// Stems closer together than this merge into the falling line:
        /// layout, in world units.
        stem_gap: Size,
        /// The least room between a beat tick and the one before it: a
        /// closer one is not drawn, so the long notes near 8 s do not
        /// crowd. Layout, in world units.
        beat_gap: Size,
        /// A beat tick's length, hanging below the axis beside the decade
        /// ticks: half a decade tick's, so the two time marks differ by
        /// their length, and only a decade has a label. Layout, in world
        /// units.
        beat_tick: Size,
        /// A hollow stem's width, the All-Pass's negative echo: wide
        /// enough that its empty centre shows.
        hollow_width: Size,
        /// A hollow stem's edge.
        hollow_edge: Stroke,
        /// The falling line's width, through the tops of merged stems.
        fall_width: Stroke,
        /// The falling line's cap: a short upright mark at its end, this
        /// tall.
        cap: Size,
        /// The hollow mark's ring: the Delay's Feedback in Reverse and
        /// Shimmer, a handle's size with an empty centre.
        ring: Stroke,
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
        /// A taps face: width and height.
        taps: [Size; 2],
        /// A taps face with its row of readouts: width and height. Under
        /// it the face leaves the row out, and its words keep the values.
        taps_readouts: [Size; 2],
    }
}
