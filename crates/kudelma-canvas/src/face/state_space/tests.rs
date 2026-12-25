use super::*;
use kudelma_style::DARK;
use kudelma_ui::paint::packed;
use kudelma_ui_core::Size;

/// A face's plot, a square of 100 world units at the origin.
fn plot() -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0))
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
    let view = crate::face::FaceView {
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
    let layout = FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(240.0, 240.0)), &view);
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
        }),
        ..FaceValue::default()
    };
    // The newest point is on the bar.
    let trace = Trace {
        points: vec![[0.2, 0.0], [0.5, 1.0]],
        ..Trace::default()
    };
    let shapes = marks(&layout, &value, Some(&trace), &DARK);
    let fills: Vec<_> = shapes.iter().map(Shape::fill).collect();
    let [well, bar, now] = [DARK.surfaces.face_well, DARK.roles.value, DARK.faces.now].map(packed);
    assert_eq!(fills, [well, bar, now]);
    assert_eq!(shapes[1].rect()[2..], DARK.faces.handle.bar);
    let centre = |shape: &Shape| {
        let [x, y, width, height] = shape.rect();
        [x + width * 0.5, y + height * 0.5]
    };
    assert_eq!(centre(&shapes[2]), centre(&shapes[1]), "the path's own place");
    assert_eq!(marks(&layout, &value, None, &DARK).len(), 2, "no path yet");
    value.handles.clear();
    assert!(marks(&layout, &value, Some(&trace), &DARK).is_empty(), "no handle");
}
