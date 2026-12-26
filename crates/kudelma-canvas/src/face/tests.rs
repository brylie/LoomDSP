//! Tests for the face on the canvas: the axis, the layout, the words that
//! fit, and the layout's independence from a restyle.

use super::*;

/// A face's picture while a player is in it: the shapes under its curves, its
/// lines, and the shapes over them, the handles last.
fn picture(
    rect: Rect,
    face: &FaceView,
    value: &FaceValue,
    bands: &[[f32; 2]],
    full: bool,
    style: &Style,
) -> (Vec<Shape>, Vec<Segment>, Vec<Shape>) {
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut lists = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    let layout = FaceLayout::drawn(rect, face, full, false);
    build(&layout, face, Some(value), bands, full, style, &mut lists);
    if full {
        over.extend(handle::tests::lit_marks(&layout, value, style));
    }
    (shapes, lines, over)
}

/// The axis runs by the logarithm of the frequency from 20 Hz to 20 kHz, and
/// a frequency outside it sits at its end, as One-Pole's 1 Hz does
/// (module-faces.md, The frequency axis).
#[test]
fn the_axis_is_log_frequency_from_20_hz_to_20_khz() {
    assert_eq!(axis_position(20.0), 0.0);
    assert_eq!(axis_position(20_000.0), 1.0);
    let thousand = axis_position(1_000.0);
    assert!(
        (thousand - (50.0f32).ln() / (1_000.0f32).ln()).abs() < 1e-6,
        "{thousand}"
    );
    assert_eq!(axis_position(1.0), 0.0, "below the axis sits at its left end");
    assert_eq!(axis_position(40_000.0), 1.0);
    assert_eq!(axis_position(f32::NAN), 0.0);
    assert!((axis_hz(thousand) - 1_000.0).abs() < 0.1);
}

/// The octave grid has nine lines, one at each doubling from 40 Hz (G12).
#[test]
fn the_octave_grid_has_nine_lines() {
    let lines: Vec<f32> = octave_lines().collect();
    assert_eq!(lines.len(), 9);
    assert!((axis_hz(lines[0]) - 40.0).abs() < 0.01);
    assert!((axis_hz(lines[8]) - 10_240.0).abs() < 1.0);
}

/// A face keeps its handles a margin in from its edges, the handle's half
/// size, the ring's gap and width, and 2 px, so a handle at either end of
/// its axis keeps its whole ring inside the face (module-faces.md, A face as
/// a focus stop).
#[test]
fn a_handle_at_the_end_of_its_axis_keeps_its_ring_inside() {
    assert_eq!(HANDLE_MARGIN, 12.625);
    let rect = Rect::new(Point::new(100.0, 50.0), Size::new(160.0, 120.0));
    let layout = FaceLayout::curve(rect, 1);
    let ring_reach = DARK.chrome.focus.gap + DARK.chrome.focus.width;
    for place in [
        HandlePlace {
            x: 0.0,
            y: 0.0,
            shown: true,
            lifted: None,
        },
        HandlePlace {
            x: 1.0,
            y: 1.0,
            shown: true,
            lifted: None,
        },
    ] {
        let ring = layout.handle_rect(place).expand(ring_reach);
        let inner = rect.expand(-FOCUS_INSET);
        // Edges may meet: the ring's outer edge is the line 2 px in.
        assert!(
            ring.x >= inner.x - 1e-4
                && ring.y >= inner.y - 1e-4
                && ring.x + ring.width <= inner.x + inner.width + 1e-4
                && ring.y + ring.height <= inner.y + inner.height + 1e-4,
            "{ring:?} inside {inner:?}"
        );
    }
    assert!(layout.fits);
    let readouts = layout.readouts.expect("a row of readouts");
    assert!(
        readouts.y >= layout.plot.y + layout.plot.height,
        "the readouts sit under the curve"
    );
    assert!(!FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(90.0, 30.0)), 1).fits);
}

/// A handle's target is at least 24 px across at 100% zoom, round its
/// centre (visual-system.md, the floors).
#[test]
fn a_handles_target_is_24_px() {
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(160.0, 120.0)), 0);
    let place = HandlePlace {
        x: 0.5,
        y: 0.5,
        shown: true,
        lifted: None,
    };
    let target = layout.handle_target(place);
    assert!(target.width >= 24.0 && target.height >= 24.0);
    assert_eq!(target.center(), layout.handle_centre(place));
}

/// The places and sizes hit-testing uses are layout, read from `DARK`: a
/// style with another handle size, margin, padding, and readout row moves
/// no handle and no target, and the drawn handle keeps `DARK`'s size, while
/// its colours follow the style.
#[test]
fn a_faces_layout_does_not_follow_a_restyle() {
    let mut restyled = DARK;
    restyled.faces.handle.size = 20.0;
    restyled.faces.handle.target = 40.0;
    restyled.faces.well.padding = 12.0;
    restyled.faces.readout_row = 30.0;
    restyled.faces.focus_inset = 6.0;
    restyled.roles.value = kudelma_ui_core::Color::rgb(0.1, 0.9, 0.1);
    assert_ne!(
        restyled.faces.handle.size, DARK.faces.handle.size,
        "the restyle would move it"
    );
    assert_ne!(restyled.face_handle_margin(), DARK.face_handle_margin());
    let rect = Rect::new(Point::ORIGIN, Size::new(160.0, 120.0));
    let face = FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 8,
        height: 6,
        handles: vec![HandleView::default()],
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "SVF response curve".into(),
    };
    let value = FaceValue {
        handles: vec![HandlePlace {
            x: 0.25,
            y: 0.75,
            shown: true,
            lifted: None,
        }],
        ..FaceValue::default()
    };
    let drawn = |style: &Style| {
        let (_, _, over) = picture(rect, &face, &value, &[], true, style);
        over.into_iter()
            .find(|s| s.fill() == kudelma_ui::paint::packed(style.roles.value) && s.radius() > 0.0)
            .expect("the handle")
    };
    let (dark, restyled_handle) = (drawn(&DARK), drawn(&restyled));
    assert_eq!(
        dark.rect(),
        restyled_handle.rect(),
        "the handle keeps its place and size"
    );
    assert_ne!(dark.fill(), restyled_handle.fill(), "its colour follows the style");
    let layout = FaceLayout::curve(rect, 1);
    assert_eq!(layout.handle_rect(value.handles[0]).width, DARK.faces.handle.size);
    a_faces_widths_do_not_follow_a_restyle(restyled);
}

/// The widths a face keeps room for are layout too: with the phase ring's
/// output width, the number line's output dot, and its arrow width
/// restyled, every shape keeps `DARK`'s place and size, so the room
/// `frame` and the labels keep still bounds what is drawn; the track's
/// colour follows the style.
fn a_faces_widths_do_not_follow_a_restyle(mut restyled: Style) {
    restyled.faces.ring.output_width = DARK.faces.ring.output_width * 3.0;
    restyled.faces.ring.track = kudelma_ui_core::Color::rgb(0.9, 0.1, 0.1);
    restyled.faces.line.output_dot = DARK.faces.line.output_dot * 2.0;
    restyled.faces.line.arrow_width = DARK.faces.line.arrow_width * 3.0;
    let rects =
        |shapes: &[kudelma_ui::paint::Shape]| shapes.iter().map(kudelma_ui::paint::Shape::rect).collect::<Vec<_>>();
    let ring_face = FaceView {
        archetype: crate::face::Archetype::PhaseRing(crate::RingRoom::One),
        width: 6,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Phase ring".into(),
    };
    let ring_layout = FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(90.0, 90.0)), &ring_face);
    let ring = phase_ring::RingPicture::default();
    let ring_shapes = |style: &Style| {
        let mut shapes = Vec::new();
        phase_ring::build(&ring_layout, &ring, true, style, &mut shapes);
        shapes
    };
    let (dark_ring, restyled_ring) = (ring_shapes(&DARK), ring_shapes(&restyled));
    assert_eq!(rects(&dark_ring), rects(&restyled_ring), "the ring keeps its width");
    assert_ne!(
        dark_ring.first().map(kudelma_ui::paint::Shape::fill),
        restyled_ring.first().map(kudelma_ui::paint::Shape::fill),
        "the track's colour follows the style"
    );
    let line_face = FaceView {
        archetype: crate::face::Archetype::NumberLine { named: false },
        width: 11,
        height: 3,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Number line".into(),
    };
    let line_layout = FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(165.0, 45.0)), &line_face);
    let line = number_line::LinePicture {
        rulers: vec![number_line::RulerView { ticks: Vec::new() }],
        ..number_line::LinePicture::default()
    };
    let marks = [
        number_line::LineMark {
            ruler: 0,
            kind: number_line::MarkKind::Arrow { from: 0.2 },
            at: 0.7,
            past: None,
            role: kudelma_style::SignalRole::Modulation,
            second: false,
            main: false,
        },
        number_line::LineMark {
            ruler: 0,
            kind: number_line::MarkKind::Dot,
            at: 0.5,
            past: None,
            role: kudelma_style::SignalRole::Modulation,
            second: false,
            main: true,
        },
    ];
    let line_shapes = |style: &Style| number_line::marks(&line_layout, &line, &marks, true, style);
    assert_eq!(
        rects(&line_shapes(&DARK)),
        rects(&line_shapes(&restyled)),
        "the arrow and the output dot keep their size"
    );
}

/// Under its minimum size a face shows its spoken line as text: whole
/// sentences from the front, the first never dropped, and "…" where the
/// rest was cut (module-faces.md, A face on a tile).
#[test]
fn a_small_face_drops_its_line_from_the_end() {
    let parts: Vec<String> = ["SVF response curve.", "Low-pass.", "Cutoff 1.2 kHz, resonance 0.40."]
        .map(String::from)
        .to_vec();
    let size = 11.0;
    let all = fit_line(&parts, 400.0, 100.0, size);
    assert_eq!(all.join(" "), parts.join(" "), "all of it fits");
    let cut = fit_line(&parts, 150.0, 2.0 * size * LINE_HEIGHT, size);
    let text = cut.join(" ");
    assert!(text.starts_with("SVF response curve."), "{text}");
    assert!(text.ends_with('…'), "{text}");
    assert!(!text.contains("Cutoff"), "the live values go first: {text}");
    let tiny = fit_line(&parts, 40.0, size, size);
    assert!(tiny.join(" ").contains("SVF"), "the name is never cut: {tiny:?}");
}

/// A legend of `names`, one slot for each output from 0.
fn legend(names: &[&str]) -> Vec<LegendSlot> {
    names
        .iter()
        .enumerate()
        .map(|(output, name)| LegendSlot {
            output,
            name: (*name).into(),
        })
        .collect()
}

/// SVF's face at its built-in size: four outputs, two readout rows.
fn svf() -> (Rect, FaceView) {
    let face = FaceView {
        archetype: Archetype::ResponseCurve,
        width: 11,
        height: 9,
        handles: vec![HandleView::default()],
        readout_rows: 2,
        readout_widths: Vec::new(),
        legend: legend(&["Lowpass", "Bandpass", "Highpass", "Notch"]),
        measured: false,
        bars_below: 0,
        name: "SVF response curve".into(),
    };
    (Rect::new(Point::ORIGIN, Size::new(220.0, 180.0)), face)
}

/// The flat response of output `output`, at `height` up the axis.
fn flat(output: usize, height: f32) -> FaceCurve {
    FaceCurve {
        name: format!("Output {output}"),
        output,
        points: FaceCurve::even(&[height; 97]),
        columns: Vec::new(),
    }
}

/// The legend lies under the graph and over the readouts, two fixed slots
/// to a row in output order, with its rows kept whatever is patched, so
/// SVF's graph keeps the height it had with no legend (module-faces.md,
/// H3).
#[test]
fn the_legend_has_a_fixed_slot_for_each_output_under_the_graph() {
    let (rect, face) = svf();
    let layout = FaceLayout::new(rect, &face);
    assert_eq!(face.legend_rows(), 2);
    assert_eq!(layout.plot.height, 74.75, "SVF's graph");
    let (area, readouts) = (layout.legend.unwrap(), layout.readouts.unwrap());
    assert!(layout.plot.y + layout.plot.height <= area.y, "under the graph");
    assert_eq!(area.y + area.height, readouts.y, "over the readouts");
    let at: Vec<Rect> = (0..4).map(|i| layout.legend_slot(i).unwrap()).collect();
    assert_eq!((at[0].y, at[2].y), (at[1].y, at[3].y), "two to a row");
    assert!(at[0].x < at[1].x && at[0].y < at[2].y, "by rows, in output order");
    assert!(at.iter().all(|slot| slot.height == DARK.faces.legend.row));
    // Three outputs take two rows, two take one, and a face with one
    // response has no legend.
    for (names, rows) in [(3, 2), (2, 1), (0, 0)] {
        let face = FaceView {
            legend: legend(&["a", "b", "c"][..names]),
            ..face.clone()
        };
        assert_eq!(face.legend_rows(), rows, "{names} names");
        assert_eq!(FaceLayout::new(rect, &face).legend.is_some(), rows > 0);
    }
}

/// A slot shows only while its output's curve is drawn, and keeps its place
/// (module-faces.md, H3).
#[test]
fn a_legend_slot_shows_only_while_its_curve_is_drawn() {
    let (rect, face) = svf();
    let layout = FaceLayout::new(rect, &face);
    let value = FaceValue {
        curves: vec![flat(1, 0.5), flat(3, 0.3)],
        ..FaceValue::default()
    };
    let shown: Vec<(usize, &str)> = shown_slots(&face, &value)
        .map(|(index, slot)| (index, slot.name.as_str()))
        .collect();
    assert_eq!(shown, [(1, "Bandpass"), (3, "Notch")]);
    // Its sample lies inside its own slot, 16 px long, and no sample is in
    // another's.
    let (_, lines, _) = picture(rect, &face, &value, &[], true, &DARK);
    for index in 0..4 {
        let slot = layout.legend_slot(index).unwrap();
        let reach = DARK.faces.curve.width * 0.5;
        let inside: Vec<f32> = lines
            .iter()
            .map(Segment::ends)
            .filter(|(from, _)| slot.contains(*from))
            .flat_map(|(from, to)| [from.x - reach, to.x + reach])
            .collect();
        assert_eq!(!inside.is_empty(), [1, 3].contains(&index), "slot {index}");
        let end = slot.x + DARK.faces.legend.sample;
        assert!(inside.iter().all(|x| (slot.x..=end + 1e-3).contains(x)), "{inside:?}");
    }
}

/// A line's marks along a straight 200 px line, each from where it starts
/// to show to where it stops: a capsule reaches half its width past its
/// ends.
fn marks(output: usize, width: f32) -> Vec<(f32, f32)> {
    let pieces: Vec<(Point, Point, bool)> = (0..100)
        .map(|i| {
            let x = i as f32 * 2.0;
            (Point::new(x, 0.0), Point::new(x + 2.0, 0.0), true)
        })
        .collect();
    let mut marks: Vec<(f32, f32)> = Vec::new();
    for (from, to) in cut(&pieces, line_style(output, &DARK), width) {
        match marks.last_mut() {
            // The next piece of the same mark.
            Some(mark) if (mark.1 - from.x).abs() < 1e-3 && from.x != to.x => mark.1 = to.x,
            _ => marks.push((from.x, to.x)),
        }
    }
    marks
        .into_iter()
        .map(|(from, to)| (from - width * 0.5, to + width * 0.5))
        .collect()
}

/// Each output has its own line style, by its place in the module's output
/// list: solid, dashes of 8 with spaces of 4, dots with spaces of 3, and
/// dash-dot (module-faces.md, H2). The pattern starts at the line's start,
/// and the thicker line keeps the marks' lengths.
#[test]
fn each_output_has_its_own_line_style() {
    let close = |marks: &[(f32, f32)], expected: &[(f32, f32)]| {
        for (mark, want) in marks.iter().zip(expected) {
            assert!(
                (mark.0 - want.0).abs() < 1e-3 && (mark.1 - want.1).abs() < 1e-3,
                "{marks:?} starts {expected:?}"
            );
        }
        assert!(marks.len() >= expected.len(), "{marks:?}");
    };
    assert_eq!(marks(0, 2.0), [(-1.0, 201.0)], "solid");
    close(&marks(1, 2.0), &[(0.0, 8.0), (12.0, 20.0), (24.0, 32.0)]);
    close(&marks(2, 2.0), &[(-1.0, 1.0), (4.0, 6.0), (9.0, 11.0)]);
    close(&marks(3, 2.0), &[(0.0, 8.0), (11.0, 13.0), (16.0, 24.0), (27.0, 29.0)]);
    close(&marks(1, 3.0), &[(0.0, 8.0), (12.0, 20.0)]);
    assert_eq!(marks(2, 2.0).len(), marks(2, 3.0).len(), "the same dots, thicker");
    // Every style is another, in the light of no colour at all.
    let styles: Vec<&[f32]> = (0..4).map(|output| line_style(output, &DARK)).collect();
    for (i, a) in styles.iter().enumerate() {
        assert!(styles[i + 1..].iter().all(|b| a != b), "{styles:?}");
    }
}

/// How far past an edge the tests' lines still touch it.
const HALF_A_STROKE: f32 = 0.01;

/// The drawn pieces of a solid curve through `points`, one layout unit wide
/// for each, in heights from the floor (0) to the top (1).
fn drawn_heights(points: &[f32]) -> Vec<[(f32, f32); 2]> {
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(200.0, 150.0)), 0);
    let curve = FaceCurve {
        points: FaceCurve::even(points),
        ..FaceCurve::default()
    };
    let last = (points.len() - 1) as f32;
    let place = |p: Point| {
        (
            (p.x - layout.plot.x) / layout.plot.width * last,
            1.0 - (p.y - layout.plot.y) / layout.plot.height,
        )
    };
    curve_points(&layout, &curve.points, HALF_A_STROKE)
        .filter(|(.., drawn)| *drawn)
        .map(|(from, to, _)| [place(from), place(to)])
        .collect()
}

/// Where a response leaves the axis, its line ends on the edge at its own
/// slope, and nothing is drawn along the edge (module-faces.md, Past the
/// axis).
#[test]
fn a_line_ends_on_the_edge_at_its_own_slope() {
    // Each curve with its drawn pieces, by hand: x in samples, then height.
    type Pieces = &'static [[(f32, f32); 2]];
    let cases: &[(&str, &[f32], Pieces)] = &[
        (
            "the floor",
            &[0.5, 0.25, -0.25, -1.0],
            &[[(0.0, 0.5), (1.0, 0.25)], [(1.0, 0.25), (1.5, 0.0)]],
        ),
        ("the top", &[0.75, 1.25, 2.0], &[[(0.0, 0.75), (0.5, 1.0)]]),
        (
            "both in one piece",
            &[-1.0, 2.0],
            &[[(1.0 / 3.0, 0.0), (2.0 / 3.0, 1.0)]],
        ),
        ("wholly below", &[-0.5, -0.2, -1.0], &[]),
        ("wholly above", &[1.5, 1.2, 2.0], &[]),
        ("along the floor", &[0.0, 0.0], &[[(0.0, 0.0), (1.0, 0.0)]]),
        ("along the top", &[1.0, 1.0], &[[(0.0, 1.0), (1.0, 1.0)]]),
        ("from the top upwards", &[1.0, 1.5], &[]),
        (
            "out and back",
            &[0.5, 1.5, 0.5],
            &[[(0.0, 0.5), (0.5, 1.0)], [(1.5, 1.0), (2.0, 0.5)]],
        ),
    ];
    for (name, points, expected) in cases {
        let drawn = drawn_heights(points);
        assert_eq!(drawn.len(), expected.len(), "{name}: {drawn:?}");
        for (piece, expected) in drawn.iter().zip(*expected) {
            for (&(x, y), &(to_x, to_y)) in piece.iter().zip(expected) {
                assert!((x - to_x).abs() < 1e-4 && (y - to_y).abs() < 1e-4, "{name}: {drawn:?}");
            }
        }
    }
}

/// A line whose stroke still touches an edge is drawn on it, at the top and
/// at the bottom, and past that it is cut, at the edge and with no stub
/// along it (module-faces.md, Past the axis).
#[test]
fn a_line_whose_stroke_touches_the_edge_is_drawn_on_it() {
    let (under, over) = (HALF_A_STROKE * 0.99, HALF_A_STROKE * 1.01);
    for (edge, inside, out) in [(1.0_f32, 0.5, 1.0_f32), (0.0, 0.5, -1.0)] {
        let past = |by: f32| edge + out * by;
        // Just under half a stroke past the edge, the line goes on along it.
        let drawn = drawn_heights(&[inside, past(under), past(under), inside]);
        assert!(
            drawn.windows(2).all(|pair| (pair[0][1].0 - pair[1][0].0).abs() < 1e-4),
            "one line: {drawn:?}"
        );
        assert!((drawn.last().unwrap()[1].0 - 3.0).abs() < 1e-4, "{drawn:?}");
        for (_, y) in drawn.iter().flatten() {
            assert!((-1e-5..=1.0 + 1e-5).contains(y), "on the graph: {drawn:?}");
        }
        // Just over it, the line ends where it meets the edge.
        let drawn = drawn_heights(&[inside, past(over), past(over), inside]);
        let meets = 0.5 / (0.5 + over);
        assert_eq!(drawn.len(), 2, "{drawn:?}");
        for (end, x) in [(drawn[0][1], meets), (drawn[1][0], 3.0 - meets)] {
            assert!((end.0 - x).abs() < 1e-4 && (end.1 - edge).abs() < 1e-4, "{drawn:?}");
        }
        // A peak over a shelf that touches the edge cuts itself alone: the
        // shelf on both sides of it stays.
        let shelf = past(under * 0.5);
        let drawn = drawn_heights(&[shelf, shelf, past(0.5), shelf, shelf]);
        assert_eq!(drawn.len(), 2, "{drawn:?}");
    }
}

/// How far past an edge a line is still drawn is half the line's own width
/// in the tile's units, for the line and for the thicker one over it.
#[test]
fn half_a_stroke_is_the_lines_own() {
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(200.0, 150.0)), 0);
    let half = DARK.faces.curve.width * 0.5 / layout.plot.height;
    for width in [DARK.faces.curve.width, DARK.faces.curve.focus_width] {
        for (by, drawn) in [(half * 0.99, true), (half * 1.01, false)] {
            for y in [1.0 + by, -by] {
                let curve = FaceCurve {
                    points: FaceCurve::even(&[y, y]),
                    ..FaceCurve::default()
                };
                let pieces = curve_pieces(&layout, &curve, width, &DARK);
                assert_eq!(!pieces.is_empty(), drawn, "{y} at {width}");
            }
        }
        // EQ's high shelf at +24 dB, alone and lifted by its mid band, as
        // kudelma-app's `a_shelf_at_the_top_of_the_axis_is_one_line` finds them.
        let curve = FaceCurve {
            points: FaceCurve::even(&[0.999_999_8, 1.000_036_4, 0.999_999_8]),
            ..FaceCurve::default()
        };
        let pieces = curve_pieces(&layout, &curve, width, &DARK);
        assert!(
            pieces.windows(2).all(|pair| pair[0].1 == pair[1].0),
            "one line: {pieces:?}"
        );
        let (from, to) = (pieces[0].0, pieces[pieces.len() - 1].1);
        assert!(
            (to.x - from.x - layout.plot.width).abs() < 0.01,
            "the whole axis: {pieces:?}"
        );
    }
}

/// A part of a line outside the graph counts its width along a dash
/// pattern, so the dashes go on where the line comes back as if it had
/// followed the edge.
#[test]
fn a_dash_pattern_counts_the_width_of_a_part_outside() {
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(200.0, 150.0)), 0);
    let curve = FaceCurve {
        points: FaceCurve::even(&[0.5, 1.5, 0.5]),
        ..FaceCurve::default()
    };
    let pieces: Vec<_> = curve_points(&layout, &curve.points, HALF_A_STROKE).collect();
    let outside: f32 = pieces
        .iter()
        .filter(|(.., drawn)| !drawn)
        .map(|(from, to, _)| (*to - *from).x.hypot((*to - *from).y))
        .sum();
    assert!((outside - layout.plot.width * 0.5).abs() < 0.01, "{outside}");
    for pair in pieces.windows(2) {
        let gap = pair[1].0 - pair[0].1;
        assert!(gap.x.hypot(gap.y) < 0.01, "the pieces join: {pieces:?}");
    }
}

/// A pattern runs on through a piece that is not drawn, so a curve that
/// dips below the axis keeps its pattern's place, and a turn in the line
/// does not restart it. A pattern with no length is a solid line.
#[test]
fn a_pattern_runs_on_through_gaps_and_turns() {
    let at = |x: f32, y: f32| Point::new(x, y);
    let pieces = [
        (at(0.0, 0.0), at(5.0, 0.0), true),
        (at(5.0, 0.0), at(13.0, 0.0), false),
        (at(13.0, 0.0), at(13.0, 20.0), true),
    ];
    let drawn = cut(&pieces, &[8.0, 4.0], 2.0);
    // The second dash shows from 12 to 20 along the line, so its capsule
    // runs from 13, where the last piece starts, to 19; the third from 25.
    assert_eq!(
        drawn,
        [
            (at(1.0, 0.0), at(5.0, 0.0)),
            (at(13.0, 0.0), at(13.0, 6.0)),
            (at(13.0, 12.0), at(13.0, 18.0)),
        ]
    );
    for pattern in [&[][..], &[0.0, 0.0], &[f32::NAN, 1.0]] {
        assert_eq!(cut(&pieces, pattern, 2.0).len(), 2, "solid, its drawn pieces");
    }
}

/// A response keeps its output's line style when it is drawn alone, and the
/// thicker line keeps its pattern (module-faces.md, H2).
#[test]
fn a_lone_response_and_the_thicker_line_keep_the_line_style() {
    let (rect, face) = svf();
    let layout = FaceLayout::new(rect, &face);
    let lines_of = |output| {
        let value = FaceValue {
            curves: vec![flat(output, 0.5)],
            ..FaceValue::default()
        };
        let (_, lines, _) = picture(rect, &face, &value, &[], true, &DARK);
        lines
            .iter()
            .map(Segment::ends)
            .filter(|(from, _)| layout.plot.contains(*from))
            .collect::<Vec<_>>()
    };
    let solid = lines_of(0);
    assert!(solid.windows(2).all(|pair| pair[0].1 == pair[1].0), "one joined line");
    let dots = lines_of(2);
    assert!(!dots.is_empty() && dots.iter().all(|(from, to)| from == to), "{dots:?}");
    assert_eq!(dots[0].0.x, layout.plot.x, "from the graph's left edge");
    let thick = emphasis(&layout, &FaceValue::default(), &flat(2, 0.5), &DARK);
    assert_eq!(thick.len(), dots.len(), "a thicker dot over each dot");
    assert!(thick.iter().all(|dot| dot.rect()[2] == DARK.faces.curve.focus_width));
}

/// A face's parts, bottom to top: the grid, the bands, the curves with the
/// first output's on top, the cutoff line, and the handle over every curve
/// (module-faces.md, H3).
#[test]
fn the_grid_is_under_the_bands_and_the_handle_over_the_curves() {
    let (rect, face) = svf();
    let value = FaceValue {
        curves: vec![flat(0, 0.8), flat(2, 0.2)],
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
            lifted: None,
        }],
        ..FaceValue::default()
    };
    let (shapes, lines, over) = picture(rect, &face, &value, &[[0.3, 0.6]], true, &DARK);
    let packed = kudelma_ui::paint::packed;
    let last_grid = shapes
        .iter()
        .rposition(|s| s.fill() == packed(DARK.faces.grid))
        .unwrap();
    let band = shapes
        .iter()
        .position(|s| s.fill() == packed(DARK.face_band()))
        .unwrap();
    assert!(last_grid < band, "the grid under the band");
    let value_colour = packed(DARK.roles.value);
    assert!(
        shapes.iter().all(|s| s.fill() != value_colour),
        "no cutoff line or handle under the curves"
    );
    let layout = FaceLayout::new(rect, &face);
    let ys: Vec<f32> = lines
        .iter()
        .map(|line| line.ends().0)
        .filter(|from| layout.plot.contains(*from))
        .map(|from| from.y)
        .collect();
    assert!(
        ys.first() > ys.last(),
        "the last output's curve first, so the first's is on top"
    );
    let [line @ .., gap, handle] = &over[..] else {
        panic!("the cutoff line, the gap, and the handle");
    };
    assert!(!line.is_empty() && line.iter().chain([handle]).all(|s| s.fill() == value_colour));
    assert_eq!(gap.fill(), packed(DARK.surfaces.face_well));
    assert!(handle.radius() > 0.0, "the handle over its cutoff line");
}

/// At the Reduced step a face draws only its main mark: its well and its
/// curves, with no grid, band, cutoff line, handle, or legend (panel-widgets.md,
/// rule 9).
#[test]
fn a_face_at_reduced_draws_its_main_mark_only() {
    let rect = Rect::new(Point::ORIGIN, Size::new(165.0, 105.0));
    let face = FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 11,
        height: 7,
        handles: vec![HandleView::default()],
        readout_rows: 2,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "SVF response curve".into(),
    };
    let value = FaceValue {
        curves: vec![FaceCurve {
            name: "Lowpass".into(),
            output: 0,
            points: FaceCurve::even(&[0.8, 0.8, 0.5, 0.2]),
            columns: Vec::new(),
        }],
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
            lifted: None,
        }],
        ..FaceValue::default()
    };
    let draw = |full| {
        let (shapes, lines, over) = picture(rect, &face, &value, &[[0.3, 0.6]], full, &DARK);
        (shapes.len() + over.len(), lines.len())
    };
    let (full_shapes, full_lines) = draw(true);
    let (reduced_shapes, reduced_lines) = draw(false);
    assert_eq!(reduced_shapes, 1, "the well alone");
    assert_eq!(reduced_lines, full_lines, "the curve stays");
    assert!(
        full_shapes > 1 + 9,
        "the grid, the band, the cutoff line, and the handle at Full"
    );
}

/// At the Reduced step a response curve's graph takes the rows of the
/// legend and the readouts it does not draw, so it fills the box the face
/// keeps; a face of another kind keeps its layout (module-faces.md, SVF's
/// responses).
#[test]
fn a_reduced_response_curve_fills_its_box() {
    let (rect, mut face) = svf();
    let layout = FaceLayout::reduced(rect, &face);
    assert!(layout.legend.is_none() && layout.readouts.is_none());
    assert_eq!(layout.plot, rect.expand(-HANDLE_MARGIN));
    assert!(layout.plot.height > FaceLayout::new(rect, &face).plot.height);
    let lowest = |full| {
        let value = FaceValue {
            curves: vec![flat(0, 0.1)],
            ..FaceValue::default()
        };
        let (_, lines, _) = picture(rect, &face, &value, &[], full, &DARK);
        lines[0].ends().0.y
    };
    assert_eq!(lowest(false), layout.at(0.0, 0.1).y);
    assert_eq!(lowest(true), FaceLayout::new(rect, &face).at(0.0, 0.1).y);
    face.archetype = Archetype::NumberLine { named: false };
    assert_eq!(FaceLayout::reduced(rect, &face), FaceLayout::new(rect, &face));
}

/// A face as wide as its tile leaves the tile's edge whole: its well stands
/// inside the edge at both sides, also in a face too small to draw
/// (visual-system.md, A tile).
#[test]
fn a_well_stands_inside_the_tiles_edge() {
    let inset = DARK.faces.well.inset;
    // The edge's width at the Reduced step, where it is at least 1 px, and
    // the half pixel it fades over.
    let reduced = 2.0 / 3.0;
    assert!(inset * reduced >= (DARK.canvas.tile.edge * reduced).max(1.0) + 0.5);
    let (_, face) = svf();
    for size in [Size::new(165.0, 105.0), Size::new(2.0, 2.0)] {
        let rect = Rect::new(Point::new(10.0, 20.0), size);
        let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
        let mut lists = Picture {
            shapes: &mut shapes,
            lines: &mut lines,
            over: &mut over,
        };
        build(&FaceLayout::new(rect, &face), &face, None, &[], true, &DARK, &mut lists);
        let [x, y, width, height] = shapes[0].rect();
        assert_eq!((x, y, height), (10.0 + inset, 20.0, size.height));
        assert_eq!(width, (size.width - 2.0 * inset).max(0.0));
    }
}

/// No part of a face is white: white marks a selected module or cable, so
/// no well, grid line, band, edge, handle, or curve is the selection white
/// or the text colour, and the focus ring and the thick curve are overlay,
/// built elsewhere (module-faces.md, rule 4).
#[test]
fn no_part_of_a_face_is_white() {
    let rect = Rect::new(Point::ORIGIN, Size::new(165.0, 105.0));
    let face = FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 11,
        height: 7,
        handles: vec![HandleView::default()],
        readout_rows: 2,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "SVF response curve".into(),
    };
    let value = FaceValue {
        curves: vec![FaceCurve {
            name: "Lowpass".into(),
            output: 0,
            points: FaceCurve::even(&[0.8, 0.8, 0.5, 0.2]),
            columns: Vec::new(),
        }],
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
            lifted: None,
        }],
        ..FaceValue::default()
    };
    let (mut shapes, lines, over) = picture(rect, &face, &value, &[[0.3, 0.6]], true, &DARK);
    shapes.extend(over);
    assert!(!shapes.is_empty() && !lines.is_empty());
    for white in [DARK.roles.selection, DARK.surfaces.text] {
        let white = kudelma_ui::paint::packed(white);
        assert!(
            shapes.iter().all(|s| s.border() != white && s.fill() != white),
            "no shape is white"
        );
        assert!(lines.iter().all(|line| line.colour() != white), "no line is white");
    }
}

/// No part of a taps face is white either: its axis, ticks, labels'
/// marks, stems solid and faded, falling line and cap, band, handles, the
/// hollow mark and its guide, and a past-the-end arrow (module-faces.md,
/// The taps face, Colour).
#[test]
fn no_part_of_a_taps_face_is_white() {
    use crate::face::FacePicture;
    use crate::face::number_line::End;
    use crate::face::taps::{Decade, EchoPicture, EchoStem};
    let rect = Rect::new(Point::ORIGIN, Size::new(360.0, 90.0));
    for signed in [false, true] {
        let face = FaceView {
            archetype: crate::face::Archetype::Taps { signed, band: 0 },
            width: 24,
            height: 6,
            handles: vec![HandleView::default(); 3],
            readout_rows: 1,
            readout_widths: Vec::new(),
            legend: Vec::new(),
            measured: false,
            bars_below: 0,
            name: "Delay taps".into(),
        };
        let mut stems: Vec<EchoStem> = (0..200)
            .map(|i| EchoStem {
                at: 0.3 + i as f32 * 0.002,
                level: if signed && i % 2 == 1 { -0.4 } else { 0.6 },
                faded: i > 2,
                kind: taps::EchoKind::Plain,
                holds_handle: i == 0,
            })
            .collect();
        stems.push(EchoStem {
            at: 0.9,
            level: 0.2,
            faded: true,
            kind: taps::EchoKind::Plain,
            holds_handle: false,
        });
        let echoes = EchoPicture {
            ends: ["1 ms".into(), "8 s".into()],
            decades: vec![Decade {
                at: 0.5,
                label: "100 ms".into(),
            }],
            beats: vec![0.4, 0.5, 0.6],
            stems,
            hollow: Some(1),
            past: vec![None, None, Some(End::High)],
            first_echo: 0,
            tail: None,
            floor: None,
            live: Vec::new(),
            ..EchoPicture::default()
        };
        let place = |x: f32, y: f32| HandlePlace {
            x,
            y,
            shown: true,
            lifted: None,
        };
        let value = FaceValue {
            handles: vec![place(0.3, 0.6), place(0.6, 0.5), place(1.0, 0.3)],
            picture: FacePicture::Taps(echoes),
            ..FaceValue::default()
        };
        let (mut shapes, lines, over) = picture(rect, &face, &value, &[[0.3, 0.6]], true, &DARK);
        shapes.extend(over);
        assert!(!shapes.is_empty() && !lines.is_empty());
        for white in [DARK.roles.selection, DARK.surfaces.text] {
            let white = kudelma_ui::paint::packed(white);
            assert!(
                shapes.iter().all(|s| s.border() != white && s.fill() != white),
                "signed {signed}: no shape is white"
            );
            assert!(
                lines.iter().all(|line| line.colour() != white),
                "signed {signed}: no line is white"
            );
        }
    }
}

/// Formant's ticks: one at each place, whole, under the foot of the plot and
/// over the readouts, in `text_dim`. The handle's centre line at the middle
/// peak ends above its tick, so the tick reads apart from it. None at the
/// Reduced step, which draws the main mark only (module-faces.md, The
/// curve's points).
#[test]
fn a_whole_tick_hangs_under_the_plot_for_each_peak() {
    let (rect, face) = svf();
    let value = FaceValue {
        curves: vec![flat(0, 0.5)],
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
            lifted: None,
        }],
        ticks: vec![0.25, 0.5, 0.75],
        ..FaceValue::default()
    };
    let ticks = |full| {
        let (shapes, ..) = picture(rect, &face, &value, &[], full, &DARK);
        shapes
            .into_iter()
            .filter(|shape| shape.fill() == kudelma_ui::paint::packed(DARK.surfaces.text_dim))
            .map(|shape| shape.rect())
            .collect::<Vec<_>>()
    };
    let layout = FaceLayout::drawn(rect, &face, true, false);
    let drawn = ticks(true);
    assert_eq!(drawn.len(), 3);
    let foot = layout.plot.y + layout.plot.height;
    for (&[x, y, width, height], place) in drawn.iter().zip([0.25, 0.5, 0.75]) {
        assert!((x + width * 0.5 - layout.at(place, 0.0).x).abs() < 1e-3, "{x}");
        assert!((y - foot - DARK.faces.line.tick_gap).abs() < 1e-3, "{y} under {foot}");
        assert_eq!(height, DARK.faces.line.tick);
        assert!(y + height <= layout.readouts.unwrap().y, "{y} over the readouts");
    }
    // Nothing the handle draws reaches the middle tick.
    let (_, _, over) = picture(rect, &face, &value, &[], true, &DARK);
    assert!(over.len() > 1, "the centre line's dashes and the disc");
    for mark in over {
        let [_, y, _, height] = mark.rect();
        assert!(y + height <= foot + 1e-3, "{y} + {height} past {foot}");
    }
    assert!(ticks(false).is_empty());
}

/// Ticks closer than the taps face's stems may be merge into one solid bar,
/// from the first to the last; one with room stays a tick.
#[test]
fn close_ticks_merge_into_one_bar() {
    let (rect, face) = svf();
    let layout = FaceLayout::drawn(rect, &face, true, false);
    let step = DARK.faces.taps.stem_gap / layout.plot.width;
    let x = |place: f32| layout.at(place, 0.0).x;
    let width = DARK.faces.line.tick_width;
    let close = [0.2, 0.2 + step * 0.5, 0.2 + step * 1.0, 0.2 + step * 3.0];
    let bars: Vec<[f32; 4]> = (ticks::shapes(&layout, &close, &DARK).iter())
        .map(|shape| shape.rect())
        .collect();
    assert_eq!(bars.len(), 2, "{bars:?}");
    assert!((bars[0][0] - (x(close[0]) - width * 0.5)).abs() < 1e-3);
    assert!(
        (bars[0][2] - (x(close[2]) - x(close[0]) + width)).abs() < 1e-3,
        "to the last"
    );
    assert!((bars[1][2] - width).abs() < 1e-3, "a tick alone");
}

/// A column is filled from its lowest to its highest level, cut to the plot,
/// in the dim audio colour, and one the line covers by itself has no fill
/// (module-faces.md, A curve with many teeth).
#[test]
fn a_crowded_column_is_filled_between_its_levels() {
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(260.0, 120.0)), 1);
    let curve = FaceCurve {
        columns: vec![[0.0, 0.1, 0.25, 0.75], [0.1, 0.2, 0.5, 0.5], [0.2, 0.3, -0.5, 1.5]],
        ..flat(0, 0.75)
    };
    let shapes = column_shapes(&layout, &curve, &DARK);
    assert_eq!(shapes.len(), 2, "the flat column has none");
    let plot = layout.plot;
    for (shape, [x, top, tall]) in shapes.iter().zip([[0.0, 0.25, 0.5], [0.2, 0.0, 1.0]]) {
        let [left, up, _, height] = shape.rect();
        assert!((left - (plot.x + x * plot.width)).abs() < 1e-3, "{shape:?}");
        assert!((up - (plot.y + top * plot.height)).abs() < 1e-3, "{shape:?}");
        assert!((height - tall * plot.height).abs() < 1e-3, "{shape:?}");
        assert_eq!(shape.fill(), kudelma_ui::paint::packed(DARK.face_teeth()));
    }
}

/// A live curve is dashed in the assignment colour, inside the graph's
/// height: a part past the axis is not drawn. With no curves there is
/// nothing (module-faces.md, The live curve).
#[test]
fn a_live_curve_is_dashed_and_cut_at_the_edge() {
    let style = &kudelma_style::DARK;
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(200.0, 150.0)), 0);
    let curve = vec![[0.0, 0.5], [0.5, 0.5], [1.0, -1.0]];
    let lines = live_curve_lines(&layout, std::slice::from_ref(&curve), style);
    assert!(lines.len() > 5, "dashes, not one line: {}", lines.len());
    let width = style.canvas.controls.live_shape_line;
    let as_drawn = Segment::with_width(
        Point::ORIGIN,
        Point::ORIGIN,
        style.roles.assignment,
        layout.area,
        width,
        1.0,
    );
    // The line leaves the graph a third of the way along its second half.
    let right = layout.at(0.5 + 0.5 / 3.0, 0.0);
    for line in &lines {
        assert_eq!((line.colour(), line.width()), (as_drawn.colour(), width));
        let (_, to) = line.ends();
        assert!(
            to.x <= right.x + 0.5 && to.y <= right.y + 1.0,
            "{to:?} against {right:?}"
        );
    }
    assert!(live_curve_lines(&layout, &[], style).is_empty());
}

/// A live mark is one solid line over the graph's height, in the assignment
/// colour.
#[test]
fn a_live_mark_is_one_solid_line() {
    let style = &kudelma_style::DARK;
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(200.0, 150.0)), 0);
    let lines = live_mark_lines(&layout, &[0.25, 0.5], style);
    assert_eq!(lines.len(), 2, "one piece each, no dashes");
    for (line, x) in lines.iter().zip([0.25, 0.5]) {
        assert_eq!(line.ends(), (layout.at(x, 0.0), layout.at(x, 1.0)));
    }
    assert!(live_mark_lines(&layout, &[], style).is_empty());
}

/// A measured face writes 100, 1k, and 10k under its plot, each at its own
/// frequency and inside the face, and its plot is the same at every zoom
/// step, since its trace is laid out once (module-faces.md, Spectrum's
/// face).
#[test]
fn a_measured_face_names_its_frequencies_under_the_plot() {
    let face = FaceView {
        bars_below: 0,
        archetype: Archetype::ResponseCurve,
        width: 11,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: true,
        name: "Spectrum response curve".into(),
    };
    let rect = Rect::new(Point::new(10.0, 20.0), Size::new(220.0, 120.0));
    let layout = FaceLayout::new(rect, &face);
    assert!(layout.fits);
    assert_eq!(FaceLayout::reduced(rect, &face).plot, layout.plot);
    let bottom = layout.plot.y + layout.plot.height;
    let labels = frequency_labels(&layout);
    assert_eq!(labels.map(|(text, _)| text), ["100", "1k", "10k"]);
    for ((text, at), hz) in labels.into_iter().zip([100.0, 1_000.0, 10_000.0]) {
        let half = crate::scene::text_width(text, crate::tile_text::LABEL_SIZE) * 0.5;
        assert!(at.x - half >= rect.x && at.x + half <= rect.x + rect.width, "{text}");
        assert!(at.y > bottom && at.y < rect.y + rect.height, "{text}");
        let share = (at.x - layout.plot.x) / layout.plot.width;
        assert!((axis_hz(share) / hz - 1.0).abs() < 1e-3, "{text}");
    }
    // Each number stands under its own line, and there is no other line.
    let grid = |face: &FaceView| {
        let (shapes, _, _) = picture(rect, face, &FaceValue::default(), &[], true, &DARK);
        let of_grid = |shape: &&Shape| shape.fill() == kudelma_ui::paint::packed(DARK.faces.grid);
        let lines = shapes.iter().filter(of_grid).map(|shape| shape.rect());
        lines.map(|[x, _, width, _]| x + width * 0.5).collect::<Vec<f32>>()
    };
    let drawn = grid(&face);
    assert_eq!(drawn.len(), labels.len());
    for (line, (text, at)) in drawn.into_iter().zip(labels) {
        assert!((line - at.x).abs() < 1e-3, "{text}");
    }
    let curve = FaceView {
        measured: false,
        ..face
    };
    assert_eq!(grid(&curve).len(), 9, "a curve keeps its octaves");
}
