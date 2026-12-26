//! The canvas's own marks and metrics, and the factors of the colours it
//! mixes from other tokens.

use super::chrome::Shadow;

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
        /// A port label at rest. Hover and focus raise it to
        /// `surfaces.text` (visual-system.md, Jacks).
        port_label: Colour,
        /// The least opacity a cable out of focus rests at. A colour that
        /// would fall under the mark contrast there rests higher
        /// (`Style::cable_rest`).
        cable_dim: Ratio,
        /// The opacity of the tile-coloured veil over a control out of use.
        veil: Ratio,
        /// How much of its alpha a turned-off assignment keeps.
        assignment_off_alpha: Ratio,
        /// The opacity of a fader slot's meter bar, in the audio colour
        /// (module-faces.md, Levels).
        slot_meter_alpha: Ratio,
        /// How dark a fader slot goes while its strip is not heard, muted
        /// or left out by a solo: black at this opacity over the slot.
        slot_silenced: Ratio,
        /// How far a scope's bright trace mixes from light on toward the
        /// text.
        trace_bright_mix: Ratio,
        /// How far a scope's dim trace mixes from light off toward light on.
        trace_dim_mix: Ratio,
        /// The lines of scopes, level histories, spectra, and XY scopes, and
        /// of the curves on faces and shape previews.
        trace: (TraceLines),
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
        /// Outputs in bands.
        bands: (Bands),
        /// The activity ring round a jack carrying signal.
        ring: (Ring),
        /// The ring round the port under the pointer at the header-and-jacks
        /// step, where the row is not drawn, outside where the activity
        /// ring sits.
        hover_ring: (Ring),
        /// A selected tile's or cable's edge.
        selection: (Selection),
        /// The width of a control's outline while MIDI learn has it armed.
        learn_armed_width: Stroke,
        /// The width of the dashed ring round every control MIDI learn can
        /// arm, in the focus colour, while learn is on.
        learn_ready_width: Stroke,
        /// That ring's dash and the space after it.
        learn_ready_dash: [Size; 2],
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
        /// The tile's grid, rows, and body (visual-system.md, Module
        /// anatomy).
        tile: (Tile),
        /// The text on a tile, at 100% zoom.
        text: (CanvasText),
        /// The hover outline round a port's row.
        row_hover: (RowHover),
        /// The marks on a panel that is arranged (visual-system.md, Selection
        /// and focus).
        panel_edit: (PanelEdit),
        /// The corner radius of the focus ring round a port's row.
        row_focus_radius: Radius,
        /// The room between the inner edge of a port row's focus ring and
        /// its label's start (visual-system.md, Jacks).
        label_inset: Spacing,
        /// How far a port's label that does not fit may run on into its
        /// column's gap, toward the focus ring's inner edge.
        label_overrun: Spacing,
        /// The assignment count badge above an output.
        badge: (Badge),
        /// A cable's width at 100% zoom, and the least it is drawn on
        /// screen.
        cable: (Cable),
        /// The list a select opens over the canvas, in screen pixels.
        select: (SelectPopup),
        /// The field that types a value on a control, in screen pixels.
        typed_field: (TypedField),
        /// The outlines that pick out a modulation line's ends.
        modulation: (ModulationLines),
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
        /// The frame of the box that shows the canvas's view: a mark, the
        /// one line the map keeps, since it marks what is seen.
        view_edge: Stroke,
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
    /// Outputs in bands: a sunk band for each row of the panel, and the
    /// dotted thread that leads to it (panels.md, Beside the ports).
    pub struct Bands {
        /// A band's width, from the tile's edge.
        width: Size,
        /// The room between two bands.
        gap: Spacing,
        /// The side of a port symbol's square.
        symbol: Size,
        /// The width of a symbol's lines, and of a thread's dots.
        line: Stroke,
        /// Between the middles of a thread's dots.
        dots: Spacing,
        /// The room at each end of a thread.
        thread_room: Spacing,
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
        /// The width of the part of the ring past the value.
        track: Stroke,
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
        /// How far its focus ring reaches up from its centre: clear of the
        /// range arc, and of the letters of a box in the cell above.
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
        /// How far below the top of its cell's second row the dial's
        /// centre sits, so its range arc stays in its cell and its focus
        /// ring clear of the caption.
        drop: Spacing,
        /// Where the arrow of a value past an end stands: to the side of
        /// the dial's centre and under it, between the body, the end of the
        /// arc, and the focus ring.
        beyond: [Spacing; 2],
        /// How far below the top of its cell its caption's line is centred.
        caption: Spacing,
    }
}

crate::group! {
    /// The small marks on controls.
    pub struct Controls {
        /// The opacity of the light line along a raised body's top edge.
        cap_light: Ratio,
        /// The line across a cap: its width, and its length.
        cap_line: [Size; 2],
        /// How much lighter than its middle a raised body is at the top, and
        /// darker at its foot.
        cap_shade: Ratio,
        /// The shadow under a raised body.
        cap_shadow: (Shadow),
        /// A button's height: the box height of the shared measures.
        button_height: Size,
        /// The height of a number's box in a port row.
        row_box_height: Size,
        /// The room in a select list before its text, and the room its text
        /// leaves to the box's far edge for the mark.
        box_text: [Spacing; 2],
        /// The room before the text of a number as narrow as a knob.
        box_text_narrow: Spacing,
        /// A number's small arrows: how wide, and each stroke's thickness.
        number_arrow: [Size; 2],
        /// Where they stand: from the box's far edge, and above and below
        /// its middle.
        number_arrow_place: [Spacing; 2],
        /// A symbol over a value: its width and height.
        symbol: [Size; 2],
        /// The room above a symbol in its cell.
        symbol_top: Spacing,
        /// The width of a symbol's lines.
        symbol_line: Stroke,
        /// From the top of a symbol's cell to the middle of its value.
        symbol_value: Spacing,
        /// How far a symbol's focus ring stands inside its cell.
        symbol_inset: Spacing,
        /// The least clear space between a symbol's value and the inner
        /// edge of its focus ring's stroke, so no letter seems cut by it.
        symbol_clear: Spacing,
        /// How far a sunk body's inner shade reaches from its top edge.
        well_shade: Size,
        /// The live value's dot.
        live_dot: Size,
        /// The modulation dot.
        modulation_dot: Size,
        /// From a number's sides, and from its foot, to its reach bar.
        reach_inset: [Spacing; 2],
        /// How far the reach bar passes the foot of a box in a port row,
        /// which has no room for it under its text.
        row_reach_below: Spacing,
        /// The height of a number's reach bar.
        reach_bar: Size,
        /// The line at a modulated number's value now, across and high.
        reach_now: [Size; 2],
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
        /// a select, a toggle, a button, an XY pad):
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
        /// A vertical fader's or range's handle: across the track and
        /// along it.
        upright_handle: [Size; 2],
        /// A horizontal fader's handle: along the track and across it.
        fader_handle: [Size; 2],
        /// A horizontal range's handle: along the track and across it.
        range_handle: [Size; 2],
        /// A fader's track, across.
        track_width: Size,
        /// A short horizontal fader's handle, two rows high, such as a
        /// mixer strip's pan bar: along the track and across it
        /// (module-faces.md, The Levels face).
        pan_handle: [Size; 2],
        /// The room between a short horizontal fader's track and the ends
        /// of its cell.
        pan_inset: Spacing,
        /// The room between a fader's track and the ends of its cell.
        track_inset: Spacing,
        /// A select's arrow: its widest stroke and each stroke's height.
        arrow: [Size; 2],
        /// How much narrower each of the arrow's three strokes is than the
        /// one above it.
        arrow_step: Size,
        /// The arrow of a knob whose value is past an end of its travel:
        /// its widest stroke and each stroke's width.
        knob_arrow: [Size; 2],
        /// A ring widget's circle: its radius and its stroke, for the
        /// track, the part played, and the hand (panel-widgets.md, Ring).
        cycle_ring: [Size; 2],
        /// A readout's strip: its height, inside the box's bottom edge
        /// (panel-widgets.md, Readout, Strip).
        readout_strip: Size,
        /// The arrow's left edge, in from the box's right edge.
        arrow_inset: Spacing,
        /// A two-way box's pips, in place of a list's arrow and centred where
        /// it is: each pip's diameter (panel-widgets.md, Two-way box).
        two_way_pip: Size,
        /// The gap between a two-way box's two pips.
        two_way_pip_gap: Spacing,
        /// The ring of the pip that is not chosen.
        two_way_pip_ring: Stroke,
        /// A light's radius.
        light: Size,
        /// A light's ring, all of it that shows while it is dark.
        light_edge: Stroke,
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
        /// A modulation dot in a cell's top right corner, in from its right
        /// side and its top. A toggle's is as far from the right at least.
        dot_inset: [Spacing; 2],
        /// A toggle's modulation dot, right of its track.
        toggle_dot_away: Spacing,
        /// The extra room after every fourth step of a tile's rows.
        cell_group_gap: Spacing,
        /// From one cell to the next inside a group of a tile's rows.
        cell_grouped_pitch: Spacing,
        /// A knob's modulation dot, right of and above the dial's centre: in
        /// the corner between the ring and the focus ring.
        knob_dot: [Spacing; 2],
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
        /// down from the cell's top.
        box_inset: [Spacing; 2],
        /// The room under that box, in its cell.
        box_below: Spacing,
        /// How far above the box's middle its text sits, so letters that
        /// reach below the line clear the edge.
        box_text_lift: Spacing,
        /// How far above the caption row's middle its caption sits.
        box_caption_lift: Spacing,
        /// A button's body, in from each edge of its cell.
        button_inset: Spacing,
        /// A toggle's track: wide and high. Its knob is centred on half its
        /// height.
        toggle_track: [Size; 2],
        /// The focus ring's room around a toggle's track and a button's
        /// body, and its corner radius.
        focus_round: (FocusShape),
        /// The focus ring's room around a number's or a select's box, and
        /// its corner radius.
        focus_box: (FocusShape),
        /// The focus ring's room around a display, and its
        /// corner radius, which a fader's, a range's, and an XY pad's ring
        /// share round what each draws.
        focus_plain: (FocusShape),
        /// The corner radius of an XY pad's square.
        pad_radius: Radius,
        /// The corner radius of a display's box: a scope, a level history, a
        /// readout, a shape preview.
        display_radius: Radius,
        /// The corner radius of a number's and a select's box.
        box_radius: Radius,
        /// The corner radius of a toggle's track.
        toggle_radius: Radius,
        /// The corner radius of a button's body.
        button_radius: Radius,
        /// The gap of the tile's colour between two keys of the Keys
        /// widget (panel-widgets.md, Keys).
        key_gap: Spacing,
        /// The side of a rule square (panel-widgets.md, Rule squares).
        case_square: Size,
        /// The side of one cell of a case, over its square.
        case_cell: Size,
        /// Between two cells of a case.
        case_cell_gap: Spacing,
        /// Between a case's cells and its square.
        case_gap: Spacing,
        /// Under a square, to the widget's edge.
        case_foot: Spacing,
        /// The room at each side of the rule squares, which lines their
        /// cases up with the rows under them.
        case_side: Spacing,
        /// A black key's width and height: a 24 px target.
        key_black: [Size; 2],
        /// The corner radius of a key.
        key_radius: Radius,
        /// The gap between the keys and the focus bar on the tile under
        /// them.
        key_bar_gap: Spacing,
        /// The focus bar under the focused key.
        key_bar: Stroke,
        /// The ring inset inside the focused key.
        key_ring: Stroke,
        /// How far inside the focused key its ring is.
        key_ring_inset: Spacing,
        /// The dot at a latched key's foot.
        key_dot: Size,
        /// The length of each arm of an XY pad's L-shaped corner tick
        /// (panel-widgets.md, XY pad).
        corner_tick: Size,
        /// How far inside the pad's corner its tick is.
        corner_tick_inset: Spacing,
        /// A corner tick's line.
        corner_tick_line: Stroke,
        /// A corner tick's line while its output's port row has the
        /// pointer or the focus.
        corner_tick_bold: Stroke,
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
        /// The width of its line at the live modulated values.
        live_shape_line: Stroke,
        /// That line's dash and the space after it.
        live_shape_dash: [Size; 2],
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
        /// The room between a step grid's cell and its neighbours, on each
        /// side (panel-widgets.md, Step grid).
        cell_inset: Spacing,
        /// The corner of a step grid's cell.
        cell_radius: Radius,
        /// The width of a curve widget's line (panel-widgets.md, Curve).
        curve_line: Stroke,
        /// The side of a curve widget's point, drawn as a dot.
        curve_point: Size,
        /// The least room between a curve's points, across, for their dots
        /// to show: closer, they would merge into a bar, so the line shows
        /// alone.
        curve_point_room: Size,
        /// The side of the square round a curve's point that takes a press
        /// on it, in world units: the 24 px target of WCAG 2.2 SC 2.5.8 at
        /// 100% zoom (panel-widgets.md, Curve, Pointer).
        curve_point_target: Size,
        /// The side of the expand mark that opens a curve's larger view, at
        /// the right end of its caption row, in world units, in
        /// `surfaces.text_dim` (panel-widgets.md, Larger view).
        curve_expand: Size,
        /// The width of the expand mark's strokes, in world units.
        curve_expand_width: Stroke,
        /// The side of the square round the expand mark that takes a press:
        /// the 24 px target of WCAG 2.2 SC 2.5.8 at 100% zoom.
        curve_expand_target: Size,
        /// Between two blocks of a step grid in the larger view
        /// (panel-widgets.md, Step grid, In the larger view).
        block_gap: Spacing,
        /// The width of a curve's live position line, in world units, in
        /// `faces.now` (panel-widgets.md, Curve, Live position).
        curve_now_width: Stroke,
        /// The side of the ring where a curve's live position meets its
        /// line, in world units: wider than a point's dot, so the two never
        /// read alike.
        curve_now_dot: Size,
        /// How far from a curve's line, either side, a press takes the
        /// segment there, in world units.
        curve_line_target: Size,
        /// A curve marker's square flag, in world units: its width and its
        /// height, which a pennant shares (panel-widgets.md, Curve,
        /// Markers).
        curve_flag: [Size; 2],
        /// A curve marker's pennant, in world units: its length from the
        /// stem, and how deep the notch in its far end is.
        curve_pennant: [Size; 2],
        /// How far above its point a marker flag's foot stands, in world
        /// units, on a stem in `surfaces.text_dim`.
        curve_flag_stem: Size,
        /// The width of a marker flag's stem, in world units.
        curve_flag_stem_width: Stroke,
        /// The least height of the filled bar in a cell whose gate is on, in
        /// a lane of gates and values: an on gate with no value still shows
        /// a filled shape, not only a frame of another colour (SC 1.4.1).
        cell_strip: Size,
        /// The fill at the top of a cell of both lanes while it is pressed
        /// and the press may still be a click, a strip high, over a band of
        /// tile colour: 3:1 on the tile, a grey no value bar is taken for
        /// (panel-widgets.md, Step grid, Pointer).
        cell_pressed: Colour,
        /// The room between a repeat's segments, side by side in its cell
        /// (panel-widgets.md, Step grid, Step attributes).
        cell_segment_gap: Size,
        /// The tick in the top right corner of an off gate that holds an
        /// attribute other than its default that the view does not show: a
        /// mark 3:1 on the tile, inside a band of tile colour, so it never
        /// touches what the cell holds under it.
        cell_tick: Colour,
        /// The side of that tick, a square.
        cell_tick_side: Size,
        /// How wide the round dot at the centre of an empty step is, in
        /// `surfaces.control_edge`, 3:1 or more on `surfaces.slot`: it marks
        /// the step as a place to press without an outline
        /// (panel-widgets.md, Step grid, Cells; ADR-0096).
        cell_dot: Size,
        /// The side of a crossing grid's cell, a square (panel-widgets.md,
        /// Crossing grid).
        crossing_cell: Size,
        /// The room between two cells of a crossing grid.
        crossing_gap: Size,
        /// How thick a crossing's level line is.
        crossing_line: Size,
        /// How high the strip along a crossing's foot is, which holds its
        /// level in whole dB or its "M".
        crossing_strip: Size,
        /// How far in from each side of a crossing's cell its level line
        /// starts and ends.
        crossing_inset: Size,
        /// A muted crossing's dashed line: the length of a dash, then of
        /// the room after it.
        crossing_dash: [Size; 2],
        /// The width of the bar in `roles.assignment` up the left edge of
        /// a crossing's level area while its level is modulated.
        crossing_modulation: Size,
        /// How far that bar stands in from the cell's left edge.
        crossing_modulation_inset: Size,
        /// The width of the mark across that bar at the live level, from
        /// the bar's left edge, so it reaches past the bar on the right.
        crossing_modulation_mark: Size,
        /// How far the bar of what passes a crossing now stands in from
        /// each side of its cell.
        crossing_pass_inset: Size,
        /// The least height of that bar while its input reads anything
        /// above the meter's floor, so a quiet signal still shows.
        crossing_pass_least: Size,
        /// How far a crossing grid's row headings stand in from its left
        /// edge, so its focus ring never touches them.
        crossing_heading_inset: Size,
        /// The width on screen of the playing step's outline, in
        /// `roles.light_on`, with a band of tile colour an `edge` wide
        /// inside it: wider than the focus ring and with round corners, so
        /// the two differ by shape, and touching the tile alone, so it shows
        /// on a filled cell (panel-widgets.md, Step grid, Playing step).
        playing_width: Size,
        /// The width of the playing step's filled marker in the row above
        /// the lanes: half a cell.
        playing_marker_width: Size,
        /// The height of that marker: half a grid unit.
        playing_marker_height: Size,
        /// The room between the marker and the top of its column.
        playing_marker_gap: Size,
        /// The pointer that marks step 1 in the middle of a ring grid: its
        /// width and its depth (panel-widgets.md, Step grid, Layouts).
        ring_pointer: [Size; 2],
        /// The room between that pointer and the innermost ring.
        ring_pointer_gap: Size,
        /// The bar that marks the root on a keys grid: its width and its
        /// depth (panel-widgets.md, Step grid, Layouts).
        root_bar: [Size; 2],
        /// The room between that bar and its key: past the playing strip,
        /// so the bar stays where it is when the root plays.
        root_bar_gap: Spacing,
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
        /// How far an input's label moves along its row to make room for
        /// the mark.
        space: Spacing,
    }
}

crate::group! {
    /// The sizes on screen below which a tile leaves a part out
    /// (visual-system.md, Level of detail). Each over its size at 100%
    /// is a step's edge as a zoom (`Style::detail_zooms`).
    pub struct Detail {
        /// A patch opens with port labels at this on screen.
        opening: Size,
        /// Port labels at least this on screen: the Full step.
        full: Size,
        /// Port labels at least this on screen: the Reduced step. Under it,
        /// the header-and-jacks step.
        reduced: Size,
        /// A header's title is drawn as text while it is at least this on
        /// screen, and as a bar below, at every step.
        title: Size,
        /// A header's icon is drawn while it is at least this across on
        /// screen, at every step.
        icon: Size,
    }
}

crate::group! {
    /// A tile's grid and body, in world units, which are pixels at 100%
    /// zoom (visual-system.md, Module anatomy). The grid, the header, the
    /// row, the panel's top, and the padding are layout: the canvas reads
    /// them from `DARK` when it builds, so a style changes no tile's size
    /// (How the definition is built).
    pub struct Tile {
        /// The snap grid and the panel's unit.
        grid: Size,
        /// The header's height.
        header: Size,
        /// A port row's height: the port's pointer target.
        row: Size,
        /// The room between the last port row and the panel.
        panel_top: Spacing,
        /// The room under the panel, and under the last port row.
        padding: Spacing,
        /// The tile's corners.
        radius: Radius,
        /// The tile's edge: a mark, since it outlines the handle.
        edge: Stroke,
        /// The opacity of the light line along a tile's top edge.
        light: Ratio,
        /// Whether a tile has an outline, in `surfaces.tile_edge`, `edge`
        /// wide: 0 in the usual look, where the shadow sets a tile apart, and
        /// 1 when the system asks for more contrast
        /// ([`crate::more_contrast`]). A value between draws it whole.
        outline: Ratio,
        /// The shadow under a tile.
        shadow: (Shadow),
    }
}

crate::group! {
    /// The text on a tile, at 100% zoom (visual-system.md, Type scale).
    pub struct CanvasText {
        /// The module name, `CONTROL`.
        title: Size,
        /// Port labels, knob labels and values, face readouts, `SMALL`.
        label: Size,
        /// A port label's weight.
        label_weight: Weight,
        /// A readout's text: what a module says.
        readout: Size,
        /// The header's badges (POLY) and the assignment count, `SMALL`.
        badge: Size,
        /// A badge's weight.
        badge_weight: Weight,
    }
}

crate::group! {
    /// The hover outline round a port's row (visual-system.md, Jacks).
    pub struct RowHover {
        /// Its width: a mark.
        width: Stroke,
        /// Its corner radius.
        radius: Radius,
    }
}

crate::group! {
    /// The marks on the items of a panel in Edit, each in screen pixels at
    /// every zoom (visual-system.md, Selection and focus).
    pub struct PanelEdit {
        /// The dashed outline of every item: its width.
        outline: Stroke,
        /// Its dash and its gap, on a short side. A dash is longer on a side
        /// that would have too many.
        dash: [Size; 2],
        /// How far outside its border a frame's outline is.
        frame_gap: Spacing,
        /// How far outside an item's text the outer edge of its mark is.
        text_gap: Spacing,
        /// The room every mark leaves round a text it passes.
        clear: Spacing,
        /// The edge of a selected item: its width.
        selected: Stroke,
        /// The side of the filled square on each corner of a selected item.
        corner: Size,
        /// The room round the panel, for the marks of an item at its edge.
        margin: Spacing,
        /// The room round a step grid in the larger view, in screen pixels
        /// (panel-widgets.md, Step grid, In the larger view).
        larger_margin: Spacing,
        /// The solid outline of the place a dragged control would take on
        /// the panel: its width.
        drop: Stroke,
        /// The two equal sides of the filled arrow on that outline's
        /// top-left corner, which points into the place.
        drop_arrow: Size,
        /// The ring in the panel's fill round that outline and its arrow:
        /// the width of a line on their edges, under them, so half of it
        /// shows on each side of the outline and outside the arrow. They
        /// then read where they cross anything else, such as the ghost's
        /// dashes in the same colour.
        drop_ring: Stroke,
        /// How far outside an item that is exposed already its outline
        /// sits, so it never lands on the item's selected edge.
        drop_clear: Spacing,
        /// The opacity of the dragged control's ghost: its fill, under its
        /// dashed outline and its label.
        ghost: Ratio,
    }
}

crate::group! {
    /// The assignment count badge: a pill above an output's jack.
    pub struct Badge {
        /// Its height.
        height: Size,
        /// The room either side of its number.
        pad: Spacing,
        /// The room between it and the jack below it.
        gap: Spacing,
    }
}

crate::group! {
    /// A cable's width (visual-system.md, Cable widths).
    pub struct Cable {
        /// A mono cable's width at 100% zoom.
        width: Size,
        /// The least a mono cable is drawn on screen, at any zoom.
        min: Size,
    }
}

crate::group! {
    /// The list a select opens over the canvas, in screen pixels.
    pub struct SelectPopup {
        /// One row's height: a pointer target.
        row: Size,
        /// The list's least width.
        width: Size,
        /// The list's corners.
        radius: Radius,
        /// The list's border: it only separates.
        border: Rule,
        /// The highlighted row's corners.
        highlight_radius: Radius,
        /// The highlighted row's edge, which marks it: its fill is close to
        /// the list's own.
        highlight_edge: Stroke,
        /// The column before every name that holds the chosen one's check
        /// mark.
        mark_column: Size,
        /// The scroll bar's corners.
        bar_radius: Radius,
    }
}

crate::group! {
    /// The field that types a value on a control, in screen pixels.
    pub struct TypedField {
        /// Its width.
        width: Size,
        /// Its height: a pointer target.
        height: Size,
        /// The room inside it, left and right of its text.
        padding: Spacing,
        /// Its text's size.
        text: Size,
        /// Its corners, and its reason box's.
        radius: Radius,
        /// Its border, and its reason box's: it only separates.
        border: Rule,
        /// Its border while the text is bad: a mark.
        warning_border: Stroke,
    }
}

crate::group! {
    /// The outlines that pick out a modulation line's ends (modulation.md,
    /// Seeing assignments): marks.
    pub struct ModulationLines {
        /// The ring round a pinned badge.
        pin_ring: Stroke,
        /// The outline round a line's sources and targets.
        end_outline: Stroke,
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
    /// at the header-and-jacks step tile text is not drawn, and hover text is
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
        /// The room between its lines.
        line_gap: Spacing,
        /// Its corners.
        radius: Radius,
        /// Its border: it only separates.
        border: Rule,
    }
}

crate::group! {
    /// The lines a live display draws (panels.md, Drawing the scope trace).
    /// The inset is layout, read from `DARK` at compile time; the rest is
    /// look.
    pub struct TraceLines {
        /// A trace's width, in world units: a line of data, not a mark, so
        /// its kind is a size, under no mark floor.
        width: Size,
        /// The thinnest a trace is drawn, in physical pixels.
        min_px: Size,
        /// How far the trace sits inside its widget's rectangle.
        inset: Spacing,
        /// The width of the lighter second line: a level history's peak or a
        /// spectrum's hold.
        peak_width: Size,
        /// How bright an XY scope's oldest point is, from 0 to 1.
        xy_fadest: Ratio,
        /// The width of a dot an XY scope draws for a map's point, in world
        /// units (panel-widgets.md, XY scope, Dots).
        xy_dot: Size,
    }
}
