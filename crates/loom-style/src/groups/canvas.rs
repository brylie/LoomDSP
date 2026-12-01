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
        /// A meter bar's middle zone, from -12 dB to -3 dB: a level, not an
        /// edit, so a restyle can tell it from `roles.value`.
        meter_mid: Colour,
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
        /// How much of its alpha a turned-off assignment keeps.
        assignment_off_alpha: Ratio,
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
        /// A jack's sizes at its outside edge, stroke included.
        jack: (Jack),
        /// The activity ring round a jack carrying signal.
        ring: (Ring),
        /// The ring round the port under the pointer, outside the activity
        /// ring (until #945 moves hover to the port's row).
        hover_ring: (Ring),
        /// A selected tile's or cable's edge.
        selection: (Selection),
        /// The width of a control's outline while MIDI learn has it armed.
        learn_armed_width: Stroke,
        /// The width of the ring round every control MIDI learn can arm, in
        /// the focus colour, while learn is on.
        learn_ready_width: Stroke,
        /// The width of the dashed ring round a control that would take a
        /// dragged output.
        drop_target_width: Stroke,
        /// The room between that ring and the control.
        drop_target_gap: Spacing,
        /// That ring's dash and the space after it.
        drop_target_dash: [Size; 2],
        /// The ring round the picked part of a range.
        part_focus_ring: Colour,
        /// That ring's width.
        part_focus_ring_width: Stroke,
        /// The width of the resize grip's strokes.
        grip_width: Stroke,
        /// The marquee's dashed edge.
        marquee_edge: Colour,
        /// That edge's width.
        marquee_edge_width: Stroke,
        /// That edge's dash and the space after it.
        marquee_dash: [Size; 2],
        /// A knob's parts.
        knob: (Knob),
        /// The small marks on the other controls.
        controls: (Controls),
        /// The clock mark on an input that follows the transport.
        clock_mark: (ClockMark),
        /// The zoom edges of what a tile draws, as sizes on screen.
        detail: (Detail),
        /// The room between a tile's left and right edges and its
        /// header's parts.
        header_pad: Spacing,
        /// The room between a header's icon and the module name.
        header_icon_gap: Spacing,
        /// The hover text box over the canvas, in screen pixels at any zoom.
        hover: (Hover),
        /// The patch map's panel and its miniature.
        map: (Map),
    }
}

crate::group! {
    /// The patch map in the canvas's corner (canvas-accessibility.md, The
    /// patch map).
    pub struct Map {
        /// The panel's corners.
        radius: Radius,
        /// The panel's border.
        border: Rule,
        /// A miniature tile's corners.
        tile_radius: Radius,
        /// A miniature tile's edge: it separates the tile from the well.
        tile_edge: Rule,
        /// The mark on a module in a feedback loop, on a side.
        loop_mark: Size,
        /// The border of the box that shows the canvas's view.
        view_edge: Rule,
        /// A line between two modules.
        line: Size,
        /// A line that carries stereo.
        stereo_line: Size,
        /// A modulation line's dash.
        dash: Size,
        /// A turned-off modulation line's dot.
        off_dash: Size,
        /// The line height of a miniature tile's name, as a multiple of
        /// its size.
        line_height: Ratio,
    }
}

crate::group! {
    /// A jack's outside sizes, at 100% zoom (visual-system.md, How a jack
    /// is drawn).
    pub struct Jack {
        /// The circle (Audio, and Phase's ring), across.
        circle: Size,
        /// The diamond (Modulation), tip to tip.
        diamond: Size,
        /// The pill (Pitch), wide and high.
        pill: [Size; 2],
        /// The square (Gate), on a side.
        square: Size,
        /// The hollow jack's outline.
        stroke: Stroke,
        /// The width of Phase's hand.
        hand: Stroke,
        /// The corners of the diamond, the square, and the hand.
        corner: Radius,
    }
}

crate::group! {
    /// A ring worked out from a jack's farthest outside point: the room
    /// before it and its width.
    pub struct Ring {
        /// The room between what it rings and the ring, where smallest.
        gap: Spacing,
        /// Its width.
        width: Stroke,
    }
}

crate::group! {
    /// The selection's edge (visual-system.md, Selection and focus).
    pub struct Selection {
        /// Its width, on a tile and on each side of a cable.
        edge: Stroke,
    }
}

crate::group! {
    /// A knob's parts (visual-system.md, Knobs).
    pub struct Knob {
        /// Where its arcs start, clockwise from the top.
        start: Angle,
        /// How far its arcs sweep.
        sweep: Angle,
        /// The radius of its range and value arcs.
        radius: Size,
        /// Their thickness.
        arc: Stroke,
        /// The least of the value arc drawn, as a share of the sweep.
        start_cap: Ratio,
        /// The radius of its body.
        body: Size,
        /// The width of its pointer.
        pointer: Stroke,
        /// How far from the centre its pointer starts.
        pointer_from: Size,
        /// The radius of its modulation range arc.
        range_radius: Size,
        /// That arc's thickness.
        range_arc: Stroke,
        /// The width of the ring shown when every assignment is off.
        ring: Stroke,
        /// How far its focus ring reaches left and right of its centre:
        /// just outside the range arc.
        focus_half_width: Size,
        /// How far its focus ring reaches up from its centre.
        focus_top: Size,
        /// How far its focus ring reaches down: above the caption.
        focus_bottom: Size,
        /// Its focus ring's corner radius.
        focus_corner: Radius,
        /// How far inside its ring a press may land and still take the
        /// range arc.
        range_press_inside: Spacing,
        /// How far past the range arc a press may land and still take it.
        range_press_outside: Spacing,
        /// How far above the top of its cell's second row the dial's
        /// centre sits.
        lift: Spacing,
    }
}

crate::group! {
    /// The small marks on controls.
    pub struct Controls {
        /// The live value's dot.
        live_dot: Size,
        /// The modulation dot.
        modulation_dot: Size,
        /// An XY pad's point.
        xy_point: Size,
        /// An XY pad's modulation bars.
        xy_bar: Stroke,
        /// The edge of a handle: a fader's, a range's, and an XY pad's
        /// point. Not the selection white (Marks on controls, rule 5).
        handle_edge: Colour,
        /// That edge's width: a mark.
        handle_edge_width: Stroke,
        /// A handle's corner radius.
        handle_radius: Radius,
        /// The corner radius of a fader's or a range's track and its value
        /// fill.
        track_radius: Radius,
        /// The corner radius of a modulation bar.
        bar_radius: Radius,
        /// The edge of a display's box (a readout, a scope, a meter, a
        /// shape preview): it only separates.
        edge: Rule,
        /// The edge of the body of a control a player operates (a number,
        /// a select, a toggle, a segment, a button, a radio, an XY pad):
        /// a mark, as the knob's ring is (visual-system.md, Which lines
        /// are marks).
        body_edge: Stroke,
        /// The light outline that keeps a live value's dot apart from the
        /// arc or track under it.
        live_dot_edge: Rule,
        /// The ring an XY pad draws at its live value: a mark.
        xy_live_ring: Stroke,
        /// A toggle's knob, its radius. Its centre sits at the centre of
        /// the track's rounded end.
        toggle_knob: Size,
        /// A radio's dot, its radius.
        radio_dot: Size,
        /// A vertical fader's or range's handle: across the track and
        /// along it.
        upright_handle: [Size; 2],
        /// A horizontal fader's handle: along the track and across it.
        fader_handle: [Size; 2],
        /// A horizontal range's handle: along the track and across it.
        range_handle: [Size; 2],
        /// A fader's track, across.
        track_width: Size,
        /// The room between a fader's track and the ends of its cell.
        track_inset: Spacing,
        /// A select's arrow: its widest stroke and each stroke's height.
        arrow: [Size; 2],
        /// How much narrower each of the arrow's three strokes is than the
        /// one above it.
        arrow_step: Size,
        /// The arrow's left edge, in from the box's right edge.
        arrow_inset: Spacing,
        /// A light's radius.
        light: Size,
        /// A light's outline.
        light_edge: Rule,
        /// How far below the middle of its row a light sits.
        light_drop: Spacing,
        /// A meter's clip light while lit: a filled square, on a side.
        clip_lit: Size,
        /// A meter's clip light while unlit: a ring, its radius.
        clip_ring: Size,
        /// That ring's width.
        clip_ring_edge: Rule,
        /// A mono meter's bar, across.
        meter_width: Size,
        /// The room above and below a meter's bar in its cell.
        meter_inset: Spacing,
        /// A stereo meter's bar for one channel, across.
        meter_channel: Size,
        /// The room between a stereo meter's two bars.
        meter_channel_gap: Spacing,
        /// A meter's peak hold line: a mark.
        peak_line: Stroke,
        /// A scope's zero line, and an XY scope's cross at 0.
        zero_line: Rule,
        /// A shape preview's box in its cell: in from each side, and down
        /// from the top. Its bottom is as far above the caption as a side.
        plot_inset: [Spacing; 2],
        /// The room between a shape preview's box and its line, at each end.
        preview_inset: Spacing,
        /// The exposed mark, in from the cell's top left corner.
        exposed_inset: Spacing,
        /// A modulation dot in a cell's top right corner, in from it.
        dot_inset: Spacing,
        /// A toggle's modulation dot, right of its track.
        toggle_dot_away: Spacing,
        /// A knob's modulation dot, below its ring.
        knob_dot_below: Spacing,
        /// A fader's or a range's modulation bar, across: a mark.
        bar_width: Stroke,
        /// The line at a range handle's live value.
        live_line: Rule,
        /// How long that line is, across a vertical and a horizontal track.
        live_line_across: [Size; 2],
        /// How far a horizontal fader draws above its second row.
        fader_overhang: Spacing,
        /// The room above an XY pad's square, and under it before its bars.
        xy_inset: Spacing,
        /// A number's and a select's box in its cell: in from each side, and
        /// down from the caption row. Its bottom is as far up as a side.
        box_inset: [Spacing; 2],
        /// A button's body, in from each edge of its cell.
        button_inset: Spacing,
        /// A toggle's track in its cell: in from the left, and down from
        /// the top.
        toggle_inset: [Spacing; 2],
        /// A toggle's track: wide and high. Its knob is centred on half its
        /// height.
        toggle_track: [Size; 2],
        /// A radio's dots, in from the cell's left edge.
        radio_inset: Spacing,
        /// A segmented control's segments, in from each side of the cell.
        segment_inset: Spacing,
        /// The room between two segments, and under them.
        segment_gap: Spacing,
        /// The focus ring's room around a toggle's track and a button's
        /// body, and its corner radius.
        focus_round: (FocusShape),
        /// The focus ring's room around a number's or a select's box and a
        /// segmented control's segments, and its corner radius.
        focus_box: (FocusShape),
        /// The focus ring's room around the radios or a display, and its
        /// corner radius, which a fader's, a range's, and an XY pad's ring
        /// share round what each draws.
        focus_plain: (FocusShape),
        /// The corner radius of an XY pad's square.
        pad_radius: Radius,
        /// The corner radius of a display's box: a scope, a level history, a
        /// readout, a shape preview.
        display_radius: Radius,
        /// The corner radius of a segmented control's segment.
        segment_radius: Radius,
        /// The corner radius of a number's and a select's box.
        box_radius: Radius,
        /// The corner radius of a toggle's track.
        toggle_radius: Radius,
        /// The corner radius of a button's body.
        button_radius: Radius,
        /// The corner radius of a meter's track and bar.
        meter_radius: Radius,
        /// The corner radius of a meter's clip light.
        clip_radius: Radius,
        /// The corner radius of the veil over a control out of use.
        veil_radius: Radius,
        /// The corner radius of a select's arrow strokes.
        arrow_radius: Radius,
        /// The side of the mark on a control exposed on a sub-patch's
        /// surface.
        exposed_side: Size,
        /// That mark's corner radius.
        exposed_radius: Radius,
        /// The width of a shape preview's line.
        preview_line: Stroke,
        /// How far an XY pad's modulation bars sit outside its square.
        xy_bar_away: Spacing,
        /// A horizontal range's track centre, below the top of its second
        /// row: room for a bar above and below the handles.
        range_across: Size,
        /// How far a horizontal range's bars sit from its track.
        range_bar_away: Spacing,
        /// A horizontal fader's track centre, below the top of its second
        /// row.
        fader_across: Size,
        /// How far a fader's modulation bar sits from the centre of its
        /// track: clear of the handle.
        fader_bar_away: Spacing,
    }
}

crate::group! {
    /// The clock mark: two hands from its centre, with no ring, in the dim
    /// text, since the ring with a hand is the Phase jack (visual-system.md,
    /// What stays of the family colours; panels.md, Clock mark).
    pub struct ClockMark {
        /// The long hand, up from the centre.
        long: Size,
        /// The short hand, right from the centre.
        short: Size,
        /// The hands' width: a mark.
        hand: Stroke,
        /// The dot that stands in for the mark at middle zoom, its radius.
        dot: Size,
    }
}

crate::group! {
    /// The sizes on screen below which a tile leaves a part out (visual
    /// system, Level of detail; #945 adds the steps).
    pub struct Detail {
        /// A header's icon is drawn while it is at least this across on
        /// screen, at every step.
        icon: Size,
    }
}

crate::group! {
    /// The focus ring round a control on a tile: the room between the
    /// control and the ring, and the ring's corner radius.
    pub struct FocusShape {
        /// The room between the control and the ring.
        gap: Spacing,
        /// The ring's corner radius.
        radius: Radius,
    }
}

crate::group! {
    /// The hover text box over the canvas, in screen pixels at any zoom:
    /// at middle zoom tile text is too small to read, and hover text is
    /// what the player needs there.
    pub struct Hover {
        /// Its text's size.
        text: Size,
        /// The widest it gets, padding included.
        max_width: Size,
        /// The room inside it around its text.
        padding: Spacing,
        /// The room between it and what it describes, and between it and the
        /// canvas's edge.
        gap: Spacing,
    }
}
