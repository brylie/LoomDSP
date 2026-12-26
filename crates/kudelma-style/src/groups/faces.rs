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
        /// The room between a control in a contour's title band and the
        /// top of a handle at full level under it.
        band_clear: Spacing,
        /// The least room between a label's letters, tails included, and a
        /// line or a curve on the phase axis.
        phase_label_clear: Spacing,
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
        /// A number line's axis, dots, and arrows (G23 to G26).
        line: (FaceLine),
        /// A phase ring's rings, hands, and step marks
        /// (G18 to G21).
        ring: (FaceRing),
        /// A taps face's stems and labels (module-faces.md, The taps face).
        taps: (FaceTaps),
        /// A chain face's notes, moves, and marks (module-faces.md, The
        /// chain form).
        chain: (FaceChain),
        /// A rows face's steps (module-faces.md, The rows form).
        rows: (FaceRows),
        /// A body face's line, swing, and holds (module-faces.md, The body
        /// form).
        body: (FaceBody),
        /// A contour face's voice dot (module-faces.md, The contour form).
        contour: (FaceContour),
        /// A note picture's bars and marks (module-faces.md, The note
        /// picture).
        notes: (FaceNotes),
        /// A bar face's beat cells (module-faces.md, The bar form).
        bar: (FaceBar),
        /// A step grid's level bars, which stand on a face's well
        /// (panel-widgets.md, Step grid, The bars layout).
        levels: (FaceLevels),
        /// A lamp column's cells (module-faces.md, The lamp column).
        lamp: (FaceLamp),
        /// A fork's path (module-faces.md, The fork form).
        fork: (FaceFork),
        /// The part cells (module-faces.md, The part cells).
        parts: (FaceParts),
        /// The meter in a port row (module-faces.md, The meter in a port
        /// row).
        port_meter: (FacePortMeter),
        /// The voice cells (module-faces.md, The voice cells).
        voices: (FaceVoices),
        /// The voice fan (module-faces.md, The voice fan).
        fan: (FaceFan),
        /// A key column's keys (module-faces.md, The lamp column, Keys).
        keys: (FaceKeys),
        /// A time trace's lines, lane, and dashed marks (module-faces.md,
        /// The time trace).
        trace: (FaceTrace),
        /// A state space face's shape and path (module-faces.md, The shape
        /// form).
        state: (FaceState),
        /// A table's waves, one behind another (module-faces.md, A table's
        /// waves).
        stack: (FaceStack),
        /// A split picture's dots and its upright line (module-faces.md, The
        /// split picture).
        splits: (FaceSplits),
        /// A slice face's bracket and playhead (module-faces.md, The slice
        /// form).
        slice: (FaceSlice),
        /// A stems face's stems and hanging bars (module-faces.md, The
        /// response curve's stems form).
        stems: (FaceStems),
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
    /// A handle on a face (G10): solid in the value colour, with no edge, and
    /// a gap round it in the well's colour.
    pub struct FaceHandle {
        /// Its side while it is pointed at, dragged, or chosen with the keys.
        size: Size,
        /// The share of its size that a handle has while it only shows that it
        /// can be moved.
        quiet: Ratio,
        /// The side of the square round its centre that takes a press: at
        /// least 24 px (WCAG 2.2, SC 2.5.8).
        target: Size,
        /// A level handle on a contour, which moves only up and down: a
        /// short bar, wide then high, so its shape says which way it goes
        /// where a round handle moves in time.
        bar: [Size; 2],
        /// The gap round it in the well's colour, which keeps it clear of a
        /// line it stands on and of an orange bar.
        gap: Stroke,
        /// How far the glow reaches out past the gap, while the pointer is
        /// over the handle or drags it.
        glow: Size,
        /// The opacity of the glow, in the value colour. An extra cue: the
        /// pointer's own shape changes too.
        glow_alpha: Ratio,
        /// How far a lifted handle's centre stands from its point.
        lift: Size,
        /// The width of the line that ties a lifted handle to its point.
        tie: Stroke,
        /// The least gap, edge to edge, between two handles on one curve
        /// that the face can move apart, as a transfer face's Threshold
        /// and Ratio: 4 px, so each can be taken hold of (module-faces.md,
        /// The level form).
        apart: Size,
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
        /// How strongly the fill under the line of a crowded curve's peaks is
        /// drawn: it alone shows how deep the teeth are, so it is 3:1 on the
        /// well, and no more, so the line stands 3:1 on it too
        /// (module-faces.md, A curve with many teeth).
        fill_alpha: Ratio,
        /// How far in from the plot's right edge a line that runs past it
        /// starts to fade out, so it reads as going on, not as cut off.
        fade: Size,
        /// How close a curve's turns may come before they are drawn as one
        /// band, as close stems merge: closer lines would alias into a
        /// ragged block (module-faces.md, The signal form).
        turn_gap: Size,
        /// How strongly that band is filled with the curve's colour.
        turn_alpha: Ratio,
        /// How far a transfer face's words stand right of its square plot
        /// (module-faces.md, rule G8, on a transfer face).
        words_gap: Size,
        /// How far apart the lines of those words are, one fact a line.
        words_line: Size,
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
        /// The space between a response curve's foot and its ticks, so a
        /// handle's centre line, which ends at the foot, does not run into
        /// the tick under it: layout.
        tick_gap: Size,
        /// A dot's side, for an input.
        dot: Size,
        /// The output's dot: larger, and ringed round its fill, so the
        /// result reads apart from the inputs by form, not colour alone
        /// (WCAG 2.2, SC 1.4.1; #947 fixes, item 3).
        output_dot: Size,
        /// The side of a small dot beside the result, as Pitch Math's pair:
        /// smaller than the result's own dot, and wider than a tick.
        small_dot: Size,
        /// How far over its line a pitch line's input dot stands: layout.
        raised: Size,
        /// How close a pitch line's threshold may come to a tick before it
        /// is left out: layout.
        threshold_gap: Size,
        /// An arrow's width: A solid, B dashed (G24).
        arrow_width: Stroke,
        /// An arrow head's arm, and the arrow at an axis's end that says a
        /// value is past it (G23).
        arrow_head: Size,
        /// B's dash and the space after it (G24).
        dash: [Size; 2],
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
        /// The heights of two rulers with a band on each (Remap): layout.
        /// The lower is high enough for the output's ring to keep clear of
        /// a handle that hangs under it.
        levels_bands: [Ratio; 2],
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
        /// The width of the edge round a rest on Euclidean Rhythm's ring.
        rest_edge: Stroke,
        /// The step it is on, larger (G21): layout.
        step_now: Size,
        /// How much larger the step it is on is than the other steps, at
        /// least, wherever it fits (G21): layout.
        step_floor: Ratio,
        /// The room left between the step it is on and its neighbours:
        /// layout.
        step_gap: Size,
        /// A dot for a phase that moves round a ring, as Coupled Phases'
        /// four: wider than the ring, so it stands clear of it: layout.
        phase: Size,
        /// How far apart the dots of a stack stand, inward from the ring:
        /// layout.
        stack: Size,
        /// The width of the white ring round the dot of a phase that starts
        /// a cycle.
        fired_width: Stroke,
        /// The width of the line between two parts of Phase Split's ring.
        part_width: Stroke,
    }
}

crate::group! {
    /// A taps face's parts (module-faces.md, The taps face). Its axis and
    /// ticks are the number line's; its stems are marks in the audio role,
    /// later repeats in `text_dim`, each at 3:1 on the well.
    pub struct FaceTaps {
        /// A stem's width.
        stem_width: Stroke,
        /// The dot on the top of a white stem, which shows where a copy is
        /// now, across.
        stem_head: Size,
        /// The least height of a drawn stem, so a very quiet one still
        /// shows.
        stem_least: Size,
        /// The most a copy whose time drifts stands from its even place:
        /// layout, in world units.
        adrift: Size,
        /// The widest a smeared copy's bar grows: layout, in world units.
        smear: Size,
        /// A thin stem's width, in a reverb's crowd of early reflections.
        crowd_width: Stroke,
        /// The band a delay sweeps through, inside its outline: decoration,
        /// so it needs no contrast.
        sweep: Colour,
        /// The band's outline, in the dim token, which carries its ends.
        sweep_edge: Stroke,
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
        /// The direct sound's column on a face with its axis in the
        /// middle, from the well's edge: its centre, then where the time
        /// axis starts.
        direct: [Size; 2],
        /// How far the word "Damping" is lifted off the line it stands on.
        name_lift: Size,
        /// The falling line's cap: a short upright mark at its end, this
        /// tall.
        cap: Size,
        /// The hollow mark's ring: the Delay's Feedback in Reverse and
        /// Shimmer, a handle's size with an empty centre.
        ring: Stroke,
    }
}

crate::group! {
    /// A chain face's parts (module-faces.md, The chain form): notes on a
    /// line, moves as arcs, and the note now. The note now is `now`, the
    /// moves out of it are the pitch role, and the other notes' edges are
    /// `text_dim`.
    pub struct FaceChain {
        /// The arcs of every move but the note now's: decoration, so it
        /// needs no contrast.
        web: Colour,
        /// The thinnest arc, a move with a small share of its note's moves.
        arc_min: Stroke,
        /// The widest arc, a note's only move.
        arc_max: Stroke,
        /// A learned note's hollow dot: its radius.
        dot: Size,
        /// The note now's filled dot: its radius.
        dot_now: Size,
        /// A learned note's dot's edge.
        dot_edge: Stroke,
        /// The dashed ring round the note just heard: its gap outside the
        /// dot, and its dash and space.
        heard_gap: Size,
        heard_dash: [Size; 2],
        /// An empty slot's tick on the line, while nothing is learned:
        /// decoration.
        tick: Size,
        /// A repeat's loop above its dot: its height.
        repeat: Size,
    }
}

crate::group! {
    /// A body face's parts (module-faces.md, The body form): what rings as a
    /// line, and the band it swings in. The band's edges are the audio role,
    /// and the body is `text`.
    pub struct FaceBody {
        /// The band's fill: decoration, as its edges carry the swing.
        band: Colour,
        /// The body behind a string, at its full share of the sound:
        /// decoration, as the Body knob carries the share.
        glow: Colour,
        /// The band's edges, and the edge of a hold.
        edge: Stroke,
        /// The body's line.
        line: Stroke,
        /// A cord's dot: its radius.
        hold: Size,
        /// A shaken shell's bead: its radius, one size at every Size, so a
        /// larger shell has more room round its beads.
        bead: Size,
        /// A string section's strings: the thickness of the highest and of
        /// the lowest, with the ones between in steps.
        strings: [Size; 2],
        /// How strongly the mallet ring shows for the softest mallet, as a
        /// share of `surfaces.text_dim`: 3:1 or more on the well, so every
        /// state of the ring reads. The hardest shows it whole.
        mallet: Ratio,
    }
}

crate::group! {
    /// A contour face's voice dot (module-faces.md, The contour form): white,
    /// `now`, as every live point is.
    pub struct FaceContour {
        /// The dot's size across.
        dot: Size,
        /// The ring in the well's colour round the dot, which keeps it clear
        /// of the line and a handle under it.
        dot_edge: Stroke,
    }
}

crate::group! {
    /// A note picture's bars and marks (module-faces.md, The note picture).
    pub struct FaceNotes {
        /// The height of a bar at full velocity where nothing crowds it.
        bar: Size,
        /// The least height of a bar, whatever its velocity.
        thin: Size,
        /// The least width of a bar.
        short: Size,
        /// The least room between two bars that sound together.
        apart: Size,
        /// The least room between two bars of one pitch, one after the
        /// other, and how far the mark that a note goes on shows past the
        /// handle.
        clear: Size,
        /// A bar's corner radius.
        radius: Radius,
        /// The edge of a note that comes in, which is hollow.
        hollow: Stroke,
        /// The stroke through a note that stays silent: how far it reaches
        /// across and up.
        silent: [Size; 2],
        /// The width of the column that says a note's velocity.
        level: Size,
        /// How white the two steps before the one that plays are, the newest
        /// first. The one that plays is `faces.now`.
        faded: [Ratio; 2],
        /// The stroke of the mark that a note goes on.
        stroke: Stroke,
        /// The mark that a note goes on past the picture: how far it stands
        /// from the bar, then its width and its height.
        on: [Size; 3],
        /// The triangle at the top of the live line: its width.
        head: Size,
    }
}

crate::group! {
    /// A row of level bars on a sunk well: each a dim body under a bright
    /// top edge in `roles.value`, which is the value (panel-widgets.md, Step
    /// grid, The bars layout).
    pub struct FaceLevels {
        /// A bar's body, at 3:1 on the well, so its height reads without
        /// its top edge.
        body: Colour,
        /// The height of its top edge.
        top: Stroke,
        /// The share of a bar's place left empty beside it.
        gap: Ratio,
        /// The room between the well's edge and the bars, on every side.
        pad: Spacing,
        /// The band between a wave and the bars under it, for the wave's
        /// words.
        words: Size,
        /// The height of the white line at the level a bar sounds at now.
        mark: Stroke,
        /// The least room between the focused bar's ring and the bar on
        /// each side of it.
        ring_clear: Spacing,
    }
}

crate::group! {
    /// A lamp column's cells (module-faces.md, The lamp column). A lit cell
    /// is `roles.light_on` and an unlit one `surfaces.slot`: lamps take the
    /// light colours, never white.
    pub struct FaceLamp {
        /// A cell's side: a square beside its jack.
        cell: Size,
    }
}

crate::group! {
    /// The part cells (module-faces.md, The part cells): a cell beside
    /// each part's two outputs, filled `roles.pitch` while it holds a note,
    /// with the note's name in `faces.voices.text`.
    pub struct FaceParts {
        /// A cell's width: room for the widest name, "C#−1".
        width: Size,
        /// A cell's height: two port rows less the room between two cells.
        height: Size,
    }
}

crate::group! {
    /// A fork's path (module-faces.md, The fork form). The way taken is
    /// `roles.light_on` from the fork to its end, as a lamp is.
    pub struct FaceFork {
        /// Both branches' width, the same, so at phone size they read as
        /// two ways, not as odds.
        line: Size,
        /// The path while dark: the grey of a knob's track.
        idle: Colour,
    }
}

crate::group! {
    /// The meter in a port row: a well with two bars, then a clip light
    /// (module-faces.md, The meter in a port row). Its bars take a mixer
    /// slot's colour, and its light the meters'.
    pub struct FacePortMeter {
        /// The well's size.
        well: [Size; 2],
        /// The well's corner radius.
        radius: Radius,
        /// A bar's height.
        bar: Size,
        /// A bar's corner radius.
        bar_radius: Radius,
        /// From the well's edge to its bars.
        inset: Size,
        /// Between the two bars.
        gap: Size,
        /// From the well to the clip light.
        light_gap: Size,
        /// From the tile's edge to the meter.
        edge: Size,
    }
}

crate::group! {
    /// The voice fan (module-faces.md, The voice fan). The fan, its lines, and
    /// its dots are `roles.modulation`.
    pub struct FaceFan {
        /// The axis's height in the plot, from its bottom, as a share.
        level: Ratio,
        /// The width of the fan and the upright marks.
        line: Size,
        /// The height of the mark at 0.
        zero: Size,
        /// The height of the tick at the amount.
        tick: Size,
        /// The height of the band behind a dot, as far as the voice wanders.
        band: Size,
        /// A dot's side.
        dot: Size,
        /// The width of the ring in the well's colour round a dot, so dots
        /// that meet stay apart.
        edge: Size,
        /// The least room between the middles of two numbers.
        apart: Size,
    }
}

crate::group! {
    /// The voice cells (module-faces.md, The voice cells). A held voice is
    /// `roles.gate`, one let go its outline, and one not used yet
    /// `surfaces.slot`; the ring on a new note is `faces.now`.
    pub struct FaceVoices {
        /// A cell's height.
        cell: Size,
        /// The room between two cells in a row.
        gap: Size,
        /// The room between two rows, which holds the bars.
        row_gap: Size,
        /// The width of a released voice's outline.
        edge: Size,
        /// The height of the bar under a voice that goes to the output.
        bar: Size,
        /// The room between a cell and its bar.
        bar_gap: Size,
        /// The width of the ring round a new note's cell, all outside it.
        ring: Size,
        /// The room before a number at the left of its cell.
        pad: Size,
        /// A held voice's number, dark on the gate colour.
        text: Colour,
    }
}

crate::group! {
    /// A key column's keys (module-faces.md, The lamp column, Keys): a
    /// lamp cell drawn as a key, white for a natural note and black for a
    /// sharp, `surfaces.slot` as an unlit cell is, with the note's name
    /// inside. A lit key is `roles.light_on`,
    /// as every lit cell is.
    pub struct FaceKeys {
        /// A natural note's key: a mid grey, so a lit key differs from it
        /// by 3:1 in lightness, not by hue alone, and its light name text
        /// passes 4.5:1.
        natural: Colour,
        /// The name's text on a lit key: dark, against `roles.light_on`.
        text: Colour,
        /// A key's width, so "C#" fits with its padding; its height is the
        /// lamp cell's.
        width: Size,
        /// A chord keyboard's white key (module-faces.md, The chord
        /// keyboard): a grey, so `roles.pitch` on it is 3:1 and the black
        /// keys, `surfaces.slot`, stay apart.
        chord_white: Colour,
        /// A chord keyboard's black key width, as a share of one white
        /// key's pitch: the keyboard widens to six octaves, so a black key
        /// scales with the white keys and is no fixed size.
        chord_black_width: Ratio,
        /// A chord keyboard's black key height, as a share of the keys'
        /// height.
        chord_black_height: Ratio,
    }
}

crate::group! {
    /// A rows face's steps (module-faces.md, The rows form). A live step of
    /// the row that plays is the gate role, a dead one `surfaces.slot`, and
    /// the step that plays is `now`. The rows before it are the modulation
    /// role over the well, a share of it.
    pub struct FaceRows {
        /// The room between two steps, and between two rows.
        gap: Spacing,
        /// The room between two steps where the usual gap would take a
        /// quarter of a step, as at 32 steps.
        tight_gap: Spacing,
        /// A step's corner radius.
        radius: Radius,
        /// How much of its colour the row just before the newest keeps.
        young: Ratio,
        /// The same for the oldest row.
        old: Ratio,
    }
}

crate::group! {
    /// A bar face's beat cells (module-faces.md, The bar form). Beats to
    /// come are `surfaces.slot`, and the edge of the beat now playing is
    /// white, `now`, as every live point is.
    pub struct FaceBar {
        /// A cell's height.
        cell: Size,
        /// The room between two cells of one group.
        gap: Spacing,
        /// The room between two groups of the bar's pulses.
        group_gap: Spacing,
        /// The room between two cells of one group when the usual gap would
        /// leave a cell narrower than the gap, as at 32 beats.
        tight_gap: Spacing,
        /// The room between two groups then.
        tight_group_gap: Spacing,
        /// A beat already played in this bar: a dim warm tone.
        past: Colour,
        /// The beat now playing, as far as it has played: a brighter warm
        /// tone, at 3:1 against the slot.
        now: Colour,
        /// The white edge where the beat now playing's fill ends.
        edge: Stroke,
        /// The narrowest a pulse's cell may be for its row to have handles:
        /// closer pulses could not be told apart under a pointer.
        handle_cell: Size,
    }
}

crate::group! {
    /// A time trace's lines, lane, and dashed marks (module-faces.md, The
    /// time trace). An output takes its signal's colour; an input is that
    /// colour mixed toward the well by its role's share. Thresholds, edges,
    /// zones and spans are in the Modulation tint (`roles.modulation_text`).
    pub struct FaceTrace {
        /// How much of an Audio input's colour its line keeps over the
        /// well: the lowest share that still gives 3:1.
        faint_audio: Ratio,
        /// The same for a Modulation input.
        faint_modulation: Ratio,
        /// The same for a Pitch input.
        faint_pitch: Ratio,
        /// The same for a Gate input.
        faint_gate: Ratio,
        /// The same for a Phase input.
        faint_phase: Ratio,
        /// An input's line width: thinner than an output's
        /// (`faces.curve.width`), so the two differ by width as well as
        /// strength (SC 1.4.1).
        input: Stroke,
        /// The height of the lane under the plot, where a gate is lit.
        lane: Size,
        /// The room between the plot and the lane.
        lane_gap: Spacing,
        /// The narrowest lit run in the lane, so a pulse one sample long
        /// still shows.
        lane_min: Size,
        /// A threshold's dash and the space after it (G24).
        threshold_dash: [Size; 2],
        /// A threshold's width.
        threshold_width: Stroke,
        /// A band edge's dash and the space after it.
        edge_dash: [Size; 2],
        /// A band edge's width.
        edge_width: Stroke,
        /// The least room between a band edge and the threshold it
        /// follows: an edge nearer draws no dashes, and its band shows it.
        edge_clear: Spacing,
        /// How strongly the span an output can reach is filled: fainter
        /// than a zone (`faces.line.zone_alpha`).
        span_alpha: Ratio,
    }
}

crate::group! {
    /// A state space face in its shape form (module-faces.md, The shape
    /// form): each part is its signal's colour mixed toward the well.
    pub struct FaceState {
        /// How much of the colour the still shape keeps: decoration under
        /// the path, whose lines lie close together, so it stays low.
        shape: Ratio,
        /// The still shape's line width.
        shape_width: Stroke,
        /// The width of a map's staircase: thinner than the bright rule it
        /// climbs, so the two can be told apart without colour.
        stair_width: Stroke,
        /// How much of the colour the oldest piece of the path keeps.
        fadest: Ratio,
        /// The same for a map's oldest dot, which has no line to lead the eye
        /// to it.
        oldest_dot: Ratio,
        /// The width of a map's dot on the path.
        path_dot: Size,
        /// The width of a body's arm.
        arm: Stroke,
        /// The width of the dot on each of its joints.
        joint: Size,
        /// The width of the white dot at its tip.
        bob: Size,
        /// How much of the colour the lines of a moving shape keep.
        edge: Ratio,
        /// Their width.
        edge_width: Stroke,
        /// How much of the colour the lit part of a moving shape keeps.
        lit: Ratio,
        /// How high one strip of that lit part is.
        strip: Size,
        /// How far from grey to white the newest of an orbit's older dots is:
        /// clearly dimmer than the white point, which alone means now.
        orbit_near: Ratio,
        /// An image's colour inside a fractal's set.
        inside: Colour,
        /// How much of the colour an image keeps where it is darkest, far
        /// outside the set.
        image_far: Ratio,
        /// How much it keeps where it is brightest, at the set's edge.
        image_near: Ratio,
    }
}

crate::group! {
    /// A waveform face that draws a table's waves one behind another
    /// (module-faces.md, A table's waves). The shares are of the plot.
    pub struct FaceStack {
        /// The colours of the waves that do not play, the first wave's and
        /// the last's: each between is a mix, and each is a mark on the well.
        shades: [Colour; 2],
        /// The line widths of the first wave and the last, which stands at the
        /// back.
        widths: [Stroke; 2],
        /// Where the last wave starts, as a share of the plot's width. The
        /// rail stands left of it.
        left: Ratio,
        /// A wave's width, as a share of the plot's.
        wave: Ratio,
        /// A wave's height above or below its middle, at a level of 1, as a
        /// share of the plot's height.
        height: Ratio,
        /// The width of the rail that the handle moves on.
        rail: Size,
    }
}

crate::group! {
    /// A split picture (module-faces.md, The split picture).
    pub struct FaceSplits {
        /// A dot's width.
        dot: Size,
        /// How much of the signal's colour a dot keeps.
        shade: Ratio,
        /// The width of the upright line at the control's value.
        line: Stroke,
    }
}

crate::group! {
    /// A slice face's columns, bracket, and playhead (module-faces.md, The
    /// slice form). Its sound takes the Audio colour, faint outside the
    /// slice by `faces.trace.faint_audio`.
    pub struct FaceSlice {
        /// The width of the bracket's lines.
        line: Stroke,
        /// The length of the short arms at the bracket's ends.
        arm: Size,
        /// The width of the playhead.
        playhead: Stroke,
        /// How far the playhead's trail reaches behind it.
        trail: Size,
        /// The opacity of the trail beside the playhead, at full speed.
        trail_alpha: Ratio,
        /// The space between two columns, as a share of a column's step.
        gap: Ratio,
        /// The room between the loudest column and the bracket, which
        /// keeps the sound clear of the handle on the floor.
        clear: Spacing,
        /// How far the whole picture is raised, so the handle's glow stays
        /// clear of the words under it.
        raise: Spacing,
        /// The space between the bracket's floor line and the arrow of a
        /// handle past the axis's end.
        past_gap: Spacing,
    }
}

crate::group! {
    /// A stems face's stems, ring bars, and lines (module-faces.md, The
    /// response curve's stems form). A stem that would ring takes the Audio
    /// colour, faint by `faces.trace.faint_audio`.
    pub struct FaceStems {
        /// The width of a stem and its bar, where the face has room.
        wide: Stroke,
        /// Their width where the face has many tones.
        thin: Stroke,
        /// Stems closer together than this draw the louder one alone.
        apart: Spacing,
        /// The shortest ring bar, so a tone that dies at once shows one.
        bar_min: Size,
        /// The marks and spaces of the line at the first tone's ring time.
        dash: [Size; 2],
        /// The width of that line and of the floor.
        line: Stroke,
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
        /// A chain face with its row of readouts: width and height.
        chain: [Size; 2],
        /// A chord keyboard: two octaves of keys and the R above them.
        chord_keys: [Size; 2],
        /// A body face with its row of readouts: width and height.
        body: [Size; 2],
        /// A rows face: width and height.
        rows: [Size; 2],
        /// A contour face: width and height.
        contour: [Size; 2],
        /// The least plot height under a title band: a face with a band
        /// whose plot would be shorter shows its spoken line as text, since
        /// a flat strip with its handles stacked says nothing
        /// (module-faces.md, The title band).
        band_plot: Size,
        /// A waveform face: width and height. As small as an oscillator's
        /// picture, 11 grid units across its tile and 4 high: a plot and
        /// a row for its voices' notes.
        waveform: [Size; 2],
        /// A note picture with its row of words: width and height.
        notes: [Size; 2],
        /// A bar face: width and height.
        bar: [Size; 2],
        /// The voice cells: width and height.
        voices: [Size; 2],
        /// The voice fan: width and height.
        fan: [Size; 2],
        /// A time trace: width and height. The age row must fit, so it is a
        /// little larger than a response curve.
        time_trace: [Size; 2],
        /// A time trace with a lane under its plot: width and height.
        time_trace_lane: [Size; 2],
        /// A state space face in its shape form: across and down.
        state_space: Size,
        /// A split picture: width and height. The strip of an XY scope six
        /// grid units high.
        splits: [Size; 2],
        /// A slice face with its row of readouts: width and height.
        slice: [Size; 2],
        /// A stems face with its row of readouts: width and height.
        stems: [Size; 2],
    }
}
