use super::*;
use kudelma_style::DARK;
use kudelma_ui::paint::packed;
use kudelma_ui_core::Size;

/// A face's plot, a square of 100 world units at the origin.
fn plot() -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0))
}

/// The path of `points` as segments.
fn drawn(points: &[[f32; 2]], dots: bool) -> Vec<Segment> {
    let trace = Trace {
        points: points.to_vec(),
        dots,
        ..Trace::default()
    };
    let mut segments = Vec::new();
    path(plot(), plot(), &trace, SignalRole::Modulation, &DARK, &mut segments);
    segments
}

/// A flow's path is a line that grows brighter to its newest piece, with
/// the white dot last, over its edge, at the newest point.
#[test]
fn a_path_brightens_to_the_white_dot() {
    let segments = drawn(&[[0.0, 0.0], [0.5, 0.0], [1.0, 1.0]], false);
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
    let segments = drawn(&[[0.0, 0.0], [0.0, 0.0], [1.0, 1.0]], true);
    assert_eq!(segments.len(), 2 + 2, "two dots, then the white dot and its edge");
    assert!(segments.iter().all(|s| s.ends().0 == s.ends().1));
}

/// Nothing to draw before the first point.
#[test]
fn no_points_draw_no_dot() {
    assert!(drawn(&[], false).is_empty());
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
