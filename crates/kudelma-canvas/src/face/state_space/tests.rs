use super::*;
use kudelma_style::DARK;
use kudelma_ui::paint::packed;
use kudelma_ui_core::Size;

/// A face's plot, a square of 100 world units at the origin.
fn plot() -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0))
}

/// A face 240 px on each side.
fn layout() -> FaceLayout {
    let view = crate::face::FaceView {
        bars_below: 0,
        archetype: crate::face::Archetype::StateSpace {
            signal: SignalRole::Modulation,
            path: PathForm::Stairs,
        },
        width: 12,
        height: 12,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(240.0, 240.0)), &view)
}

/// What the overlay draws over the path: the handles, then the point.
fn over(layout: &FaceLayout, value: &FaceValue, trace: Option<&Trace>, style: &Style) -> Vec<Shape> {
    let mut shapes = crate::face::handle::tests::lit_marks(layout, value, style);
    shapes.extend(point_over(layout, value, trace, style));
    shapes
}

/// The path of `points` as segments.
fn drawn(points: &[[f32; 2]], form: PathForm) -> Vec<Segment> {
    let trace = Trace {
        points: points.to_vec(),
        ..Trace::default()
    };
    let mut segments = Vec::new();
    path(
        plot(),
        plot(),
        &trace,
        (SignalRole::Modulation, form),
        &DARK,
        &mut segments,
        &mut Vec::new(),
    );
    segments
}

/// A flow's path is a line that grows brighter to its newest piece, with
/// the white dot last, over its edge, at the newest point.
#[test]
fn a_path_brightens_to_the_white_dot() {
    let segments = drawn(&[[0.0, 0.0], [0.5, 0.0], [1.0, 1.0]], PathForm::Line);
    let [old, new, edge, dot] = segments.as_slice() else {
        panic!("two pieces and a dot with its edge, not {}", segments.len());
    };
    assert_ne!(old.colour(), new.colour());
    assert_eq!(new.colour(), packed(DARK.signal(SignalRole::Modulation)));
    assert_eq!(dot.colour(), packed(DARK.faces.now));
    assert_eq!(edge.colour(), packed(DARK.surfaces.face_well));
    assert!(edge.width() > dot.width());
    assert_eq!(dot.ends(), (Point::new(100.0, 0.0), Point::new(100.0, 0.0)));
}

/// A map's points are dots, none joined, and a held point is one dot.
#[test]
fn a_maps_points_are_never_joined() {
    let segments = drawn(&[[0.0, 0.0], [0.0, 0.0], [1.0, 1.0]], PathForm::Dots);
    assert_eq!(segments.len(), 2 + 2, "two dots, then the white dot and its edge");
    assert!(segments.iter().all(|s| s.ends().0 == s.ends().1));
}

/// Nothing to draw before the first point.
#[test]
fn no_points_draw_no_dot() {
    assert!(drawn(&[], PathForm::Line).is_empty());
}

/// A map's staircase goes level to the diagonal, then upright to the next
/// point; a held value adds nothing; and a reset, whose next point does not
/// follow from the last value, leaves a gap.
#[test]
fn a_staircase_turns_on_the_diagonal() {
    // Across from 0 to 1, up from -1 to 1: 0.25 becomes 0.75, then 0.5.
    let (first, second) = ([0.25, 0.5], [0.75, 0.0]);
    let steps = stairs(&[first, first, second, second]);
    assert_eq!(steps, vec![(0, [first, [0.75, 0.5], second])]);
    assert!(stairs(&[first, [0.1, 0.0]]).is_empty(), "a reset breaks it");
    assert!(stairs(&[first; 4]).is_empty(), "a settled value is one point");
    assert_eq!(drawn(&[first, second], PathForm::Stairs).len(), 2 + 2);
}

/// A map's newest four dots pass 3:1 against the well (WCAG 2.2, SC
/// 1.4.11), with the 16 steps Attractor shows, and its oldest keeps more of
/// the colour than the still shape under it.
#[test]
fn a_maps_newest_dots_stand_clear_of_the_well() {
    let state = &DARK.faces.state;
    let shade = |i: usize| {
        let share = state.oldest_dot + (1.0 - state.oldest_dot) * i as f32 / 15.0;
        DARK.face_fade(SignalRole::Modulation, share)
    };
    for i in 12..16 {
        let ratio = kudelma_style::measure::contrast_ratio(shade(i), DARK.surfaces.face_well);
        assert!(ratio >= 3.0, "dot {i}: {ratio}");
    }
    assert!(state.oldest_dot > state.shape);
}

/// A staircase is thinner than the bright rule it climbs, so the two can be
/// told apart in grey too; a path with no rule beside it keeps a curve's
/// width.
#[test]
fn a_staircase_is_thinner_than_its_rule() {
    let faces = &DARK.faces;
    let points = [[0.25, 0.5], [0.75, 0.2]];
    let widths = |form| drawn(&points, form).iter().map(Segment::width).collect::<Vec<_>>();
    assert_eq!(widths(PathForm::Stairs)[..2], [faces.state.stair_width; 2]);
    assert_eq!(widths(PathForm::Line)[0], faces.curve.width);
    assert!(faces.state.stair_width < faces.curve.width * 0.6);
}

/// Over a path that passes through the handle, the overlay has the whole
/// handle, its gap first, and then the point now, last of all.
#[test]
fn the_handle_and_then_the_point_lie_over_the_path() {
    let layout = layout();
    let mut value = FaceValue {
        handles: vec![crate::face::HandlePlace {
            x: 0.5,
            y: 1.0,
            shown: true,
            lifted: None,
        }],
        picture: crate::face::FacePicture::StateSpace(StatePicture {
            signal: SignalRole::Modulation,
            runs: Vec::new(),
            bars: vec![true],
            live: Vec::new(),
            tether: None,
            moving: false,
            image: false,
        }),
        ..FaceValue::default()
    };
    // The newest point is on the bar.
    let trace = Trace {
        points: vec![[0.2, 0.0], [0.5, 1.0]],
        ..Trace::default()
    };
    let shapes = over(&layout, &value, Some(&trace), &DARK);
    let fills: Vec<_> = shapes.iter().map(Shape::fill).collect();
    let [well, bar, now] = [DARK.surfaces.face_well, DARK.roles.value, DARK.faces.now].map(packed);
    assert_eq!(fills, [well, bar, now]);
    assert_eq!(shapes[1].rect()[2..], DARK.faces.handle.bar);
    let centre = |shape: &Shape| {
        let [x, y, width, height] = shape.rect();
        [x + width * 0.5, y + height * 0.5]
    };
    assert_eq!(centre(&shapes[2]), centre(&shapes[1]), "the path's own place");
    // A body's bob is as large as a handle, so it stays under one, and the
    // small point shows where it is behind it.
    let mut body = Trace {
        joints: vec![[0.5, 0.0], [0.5, 1.0]],
        ..trace.clone()
    };
    let under = over(&layout, &value, Some(&body), &DARK);
    assert_eq!(under[2].rect()[2..], [DARK.faces.contour.dot; 2]);
    body.points.push([0.2, -1.0]);
    assert_eq!(over(&layout, &value, Some(&body), &DARK).len(), 2, "away from it");
    assert_eq!(over(&layout, &value, None, &DARK).len(), 2, "no path yet");
    value.handles.clear();
    assert!(over(&layout, &value, Some(&trace), &DARK).is_empty(), "no handle");
}

/// A body draws its arms and joints over its path, and its bob, larger than
/// a point, over them.
#[test]
fn a_body_draws_its_arms_under_its_bob() {
    let trace = Trace {
        points: vec![[0.5, -1.0], [1.0, 0.0]],
        joints: vec![[0.5, 0.0], [0.75, 0.0], [1.0, 0.0]],
        ..Trace::default()
    };
    let mut segments = Vec::new();
    let look = (SignalRole::Modulation, PathForm::Line);
    path(plot(), plot(), &trace, look, &DARK, &mut segments, &mut Vec::new());
    assert_eq!(
        segments.len(),
        1 + 4 + 2,
        "the path, two arms and joints, the bob and its edge"
    );
    let arms = segments.iter().filter(|s| s.colour() == packed(DARK.surfaces.text_dim));
    assert_eq!(arms.count(), 4);
    let bob = segments.last().expect("the bob");
    assert_eq!(bob.width(), DARK.faces.state.bob);
    assert_eq!(bob.ends().0, Point::new(100.0, 50.0));
}

/// At the Reduced step a body stands still where its handle holds it: one
/// grey line from its pivot with a dot on both joints, and no handle. The
/// line follows the handle's place, and a face with no body gets none.
#[test]
fn a_reduced_body_stands_where_its_handle_holds_it() {
    let layout = layout();
    let reduced = |tether, x| {
        let picture = StatePicture {
            signal: SignalRole::Modulation,
            runs: Vec::new(),
            bars: vec![false],
            live: Vec::new(),
            tether,
            moving: false,
            image: false,
        };
        let value = FaceValue {
            handles: vec![crate::face::HandlePlace {
                x,
                y: 0.9,
                shown: true,
                lifted: None,
            }],
            ..FaceValue::default()
        };
        let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
        let mut lists = Picture {
            shapes: &mut shapes,
            lines: &mut lines,
            over: &mut over,
        };
        build(&layout, &value, &picture, false, &DARK, &mut lists);
        assert!(over.is_empty(), "no handle");
        lines
    };
    let lines = reduced(Some([0.5, 0.5]), 0.8);
    assert_eq!(lines.len(), 1 + 2);
    assert_eq!(lines[0].ends(), (layout.at(0.5, 0.5), layout.at(0.8, 0.9)));
    assert_eq!(lines[0].width(), DARK.faces.state.arm);
    assert_ne!(reduced(Some([0.5, 0.5]), 0.6)[0].ends(), lines[0].ends());
    assert!(reduced(None, 0.8).is_empty());
}

/// A moving shape: its lit part is flat strips under the lines that keep its
/// area, its edges are weaker than the signal, and the dashed line is
/// grey.
#[test]
fn a_moving_shape_lights_its_cell_under_its_edges() {
    let corners = vec![[0.25, 0.25], [0.75, 0.25], [0.75, 0.75], [0.25, 0.75]];
    let run = |look, points: &[[f32; 2]]| ShapeRun {
        look,
        points: points.to_vec(),
    };
    let trace = Trace {
        runs: vec![
            run(ShapeLook::Lit, &corners),
            run(ShapeLook::Edge, &corners),
            run(ShapeLook::Shift, &[[0.0, 0.5], [1.0, 0.5]]),
        ],
        ..Trace::default()
    };
    let (mut segments, mut fills) = (Vec::new(), Vec::new());
    let look = (SignalRole::Modulation, PathForm::Point);
    path(plot(), plot(), &trace, look, &DARK, &mut segments, &mut fills);
    let square = [[25.0, 25.0], [75.0, 25.0], [75.0, 75.0], [25.0, 75.0]].map(|[x, y]| Point::new(x, y));
    let strips = lit_strips(&square, plot(), DARK.faces.state.strip);
    assert_eq!(fills.len(), strips.len());
    let lit: f32 = strips.iter().map(|strip| strip.width * strip.height).sum();
    let row = 50.0 * DARK.faces.state.strip;
    assert!((lit - 2_500.0 * OVERLAP).abs() <= 2.0 * row, "{lit} of 2500");
    let under = strips.windows(2).all(|pair| pair[0].y + pair[0].height > pair[1].y);
    assert!(under, "each strip reaches under the next");
    let weaker = packed(DARK.face_fade(SignalRole::Modulation, DARK.faces.state.edge));
    assert_eq!(segments.iter().filter(|s| s.colour() == weaker).count(), 3);
    let grey = packed(DARK.surfaces.text_dim);
    assert!(segments.iter().filter(|s| s.colour() == grey).count() > 3, "dashes");
}

/// A moving shape's edges pass 3:1 against the well (WCAG 2.2, SC 1.4.11),
/// as a player reads them, and stay weaker than its dots.
#[test]
fn a_moving_shapes_edges_stand_clear_of_the_well() {
    let ratio = |colour| kudelma_style::measure::contrast_ratio(colour, DARK.surfaces.face_well);
    let edges = ratio(DARK.face_fade(SignalRole::Modulation, DARK.faces.state.edge));
    let dots = ratio(DARK.signal(SignalRole::Modulation));
    assert!(edges >= 3.0, "{edges}");
    assert!(edges < dots * 0.6, "{edges} against {dots}");
}

/// An orbit's older dots grow brighter to the newest of them, which is still
/// clearly dimmer than the white point: white alone means now.
#[test]
fn only_the_point_now_is_white() {
    let run = ShapeRun {
        look: ShapeLook::Orbit,
        points: vec![[0.2, 0.2], [0.4, 0.4], [0.6, 0.6]],
    };
    let mut lines = Vec::new();
    run_lines(
        &run,
        |[x, y]| Point::new(x, y),
        plot(),
        SignalRole::Modulation,
        &DARK,
        &mut lines,
    );
    let well = packed(DARK.surfaces.face_well);
    let dots: Vec<_> = lines.iter().map(Segment::colour).filter(|&c| c != well).collect();
    assert_eq!(dots, [0.0, 0.5, 1.0].map(|age| packed(DARK.orbit(age))));
    let over = |colour| kudelma_style::measure::contrast_ratio(colour, DARK.surfaces.face_well);
    let (newest, now) = (over(DARK.orbit(1.0)), over(DARK.faces.now));
    assert!(newest < now * 0.65, "{newest} against {now}");
}
