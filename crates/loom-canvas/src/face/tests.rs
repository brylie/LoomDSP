//! Tests for the face on the canvas: the axis, the layout, the words that
//! fit, and the layout's independence from a restyle.

use super::*;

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
    assert_eq!(HANDLE_MARGIN, 11.0);
    let rect = Rect::new(Point::new(100.0, 50.0), Size::new(120.0, 90.0));
    let layout = FaceLayout::curve(rect, 1);
    let ring_reach = DARK.chrome.focus.gap + DARK.chrome.focus.width;
    for place in [
        HandlePlace {
            x: 0.0,
            y: 0.0,
            shown: true,
        },
        HandlePlace {
            x: 1.0,
            y: 1.0,
            shown: true,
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
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(120.0, 90.0)), 0);
    let place = HandlePlace {
        x: 0.5,
        y: 0.5,
        shown: true,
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
    restyled.roles.value = loom_ui_core::Color::rgb(0.1, 0.9, 0.1);
    assert_ne!(
        restyled.faces.handle.size, DARK.faces.handle.size,
        "the restyle would move it"
    );
    assert_ne!(restyled.face_handle_margin(), DARK.face_handle_margin());
    let rect = Rect::new(Point::ORIGIN, Size::new(120.0, 90.0));
    let face = FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 8,
        height: 6,
        handles: vec![HandleView { axes: Vec::new() }],
        readout_rows: 1,
        measured: false,
        name: "SVF response curve".into(),
    };
    let value = FaceValue {
        handles: vec![HandlePlace {
            x: 0.25,
            y: 0.75,
            shown: true,
        }],
        ..FaceValue::default()
    };
    let drawn = |style: &Style| {
        let (mut shapes, mut lines) = (Vec::new(), Vec::new());
        build(rect, &face, Some(&value), &[], true, style, &mut shapes, &mut lines);
        shapes
            .into_iter()
            .find(|s| s.fill() == loom_ui::paint::packed(style.roles.value) && s.radius() > 0.0)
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
    restyled.faces.ring.track = loom_ui_core::Color::rgb(0.9, 0.1, 0.1);
    restyled.faces.line.output_dot = DARK.faces.line.output_dot * 2.0;
    restyled.faces.line.arrow_width = DARK.faces.line.arrow_width * 3.0;
    let rects = |shapes: &[loom_ui::paint::Shape]| shapes.iter().map(loom_ui::paint::Shape::rect).collect::<Vec<_>>();
    let ring_face = FaceView {
        archetype: crate::face::Archetype::PhaseRing(false),
        width: 6,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        measured: false,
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
        dark_ring.first().map(loom_ui::paint::Shape::fill),
        restyled_ring.first().map(loom_ui::paint::Shape::fill),
        "the track's colour follows the style"
    );
    let line_face = FaceView {
        archetype: crate::face::Archetype::NumberLine,
        width: 11,
        height: 3,
        handles: Vec::new(),
        readout_rows: 0,
        measured: false,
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
            role: loom_style::SignalRole::Modulation,
            second: false,
            main: false,
        },
        number_line::LineMark {
            ruler: 0,
            kind: number_line::MarkKind::Dot,
            at: 0.5,
            past: None,
            role: loom_style::SignalRole::Modulation,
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

/// Each response's name sits at its feature, and the names stack as a
/// legend at the right edge, in output order, when two would overlap
/// (module-faces.md, SVF's responses).
#[test]
fn names_stack_as_a_legend_when_they_would_overlap() {
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(120.0, 90.0)), 1);
    let curve = |name: &str, output: usize, label: [f32; 2]| FaceCurve {
        name: name.into(),
        output,
        points: Vec::new(),
        label,
    };
    let apart = [curve("Lowpass", 0, [0.2, 0.7]), curve("Highpass", 2, [0.8, 0.3])];
    let places = name_places(&layout, &apart, &[]);
    // Just above its feature, so its backing covers no curve.
    let feature = layout.at(0.2, 0.7);
    assert_eq!(places[0].1.x, feature.x);
    assert!(places[0].1.y < feature.y, "above: {:?} over {feature:?}", places[0].1);
    assert_eq!(places[0].2, loom_ui::paint::Align::Center);
    let close = [curve("Lowpass", 0, [0.5, 0.5]), curve("Bandpass", 1, [0.52, 0.5])];
    let legend = name_places(&layout, &close, &[]);
    assert!(
        legend
            .iter()
            .all(|(_, _, align)| *align == loom_ui::paint::Align::Right)
    );
    assert!(legend[0].1.y < legend[1].1.y, "in output order, down the right edge");
}

/// At the Reduced step a face draws only its main mark: its well and its
/// curves, with no grid, band, cutoff line, or handle (panel-widgets.md,
/// rule 9).
#[test]
fn a_face_at_reduced_draws_its_main_mark_only() {
    let rect = Rect::new(Point::ORIGIN, Size::new(165.0, 105.0));
    let face = FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 11,
        height: 7,
        handles: vec![HandleView { axes: Vec::new() }],
        readout_rows: 2,
        measured: false,
        name: "SVF response curve".into(),
    };
    let value = FaceValue {
        curves: vec![FaceCurve {
            name: "Lowpass".into(),
            output: 0,
            points: vec![0.8, 0.8, 0.5, 0.2],
            label: [0.2, 0.9],
        }],
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
        }],
        ..FaceValue::default()
    };
    let draw = |full| {
        let (mut shapes, mut lines) = (Vec::new(), Vec::new());
        build(
            rect,
            &face,
            Some(&value),
            &[[0.3, 0.6]],
            full,
            &DARK,
            &mut shapes,
            &mut lines,
        );
        (shapes.len(), lines.len())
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
        handles: vec![HandleView { axes: Vec::new() }],
        readout_rows: 2,
        measured: false,
        name: "SVF response curve".into(),
    };
    let value = FaceValue {
        curves: vec![FaceCurve {
            name: "Lowpass".into(),
            output: 0,
            points: vec![0.8, 0.8, 0.5, 0.2],
            label: [0.2, 0.9],
        }],
        handles: vec![HandlePlace {
            x: 0.5,
            y: 0.5,
            shown: true,
        }],
        ..FaceValue::default()
    };
    let (mut shapes, mut lines) = (Vec::new(), Vec::new());
    build(
        rect,
        &face,
        Some(&value),
        &[[0.3, 0.6]],
        true,
        &DARK,
        &mut shapes,
        &mut lines,
    );
    assert!(!shapes.is_empty() && !lines.is_empty());
    for white in [DARK.roles.selection, DARK.surfaces.text] {
        let white = loom_ui::paint::packed(white);
        assert!(
            shapes.iter().all(|s| s.border() != white && s.fill() != white),
            "no shape is white"
        );
        assert!(lines.iter().all(|line| line.colour() != white), "no line is white");
    }
}
