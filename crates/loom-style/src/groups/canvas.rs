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
        /// How far below the top of its cell its caption's line is centred.
        caption: Spacing,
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
        /// The arrow of a knob whose value is past an end of its travel:
        /// its widest stroke and each stroke's width. It fits between the
        /// knob's focus ring and the corner of its cell.
        knob_arrow: [Size; 2],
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
        /// A modulation dot in a cell's top right corner, in from its right
        /// side and its top. A toggle's is as far from the right at least.
        dot_inset: [Spacing; 2],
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
        /// The focus ring's room around a number's or a select's box, and
        /// its corner radius.
        focus_box: (FocusShape),
        /// The focus ring's room around a segmented control's segments, and
        /// its corner radius.
        focus_segments: (FocusShape),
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
    }
}
