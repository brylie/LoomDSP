use super::*;
use crate::face::{Archetype, FaceView};

/// A phase ring's layout in a face 11 by 5 grid units at 100%.
fn layout(two: bool) -> FaceLayout {
    let face = FaceView {
        archetype: Archetype::PhaseRing(two),
        width: 11,
        height: 5,
        handles: Vec::new(),
        readout_rows: 0,
        measured: false,
        name: "Phase Scale phase ring".to_string(),
    };
    FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(165.0, 75.0)), &face)
}

/// How many shapes are filled with `colour`.
fn filled(shapes: &[Shape], colour: Color) -> usize {
    let packed = loom_ui::paint::packed(colour);
    shapes.iter().filter(|s| s.fill() == packed).count()
}

/// Each form draws what Which phase ring is which gives it: two tracks for
/// two rings, one for one; a ring of step marks, hits in Gate yellow and
/// rests hollow; a Gate-yellow fire mark at the wrap; and, live, a white
/// hand on each ring, the step it is on in white, and the lamp in the
/// light colours (G18 to G21).
#[test]
fn each_ring_has_its_form() {
    let style = &loom_style::DARK;
    let track = style.faces.ring.track;
    let mut two = Vec::new();
    build(
        &layout(true),
        &RingPicture {
            two: true,
            ..RingPicture::default()
        },
        true,
        style,
        &mut two,
    );
    let mut one = Vec::new();
    build(&layout(false), &RingPicture::default(), true, style, &mut one);
    assert_eq!(filled(&two, track), 2 * filled(&one, track), "two tracks against one");
    let steps = RingPicture {
        reads: true,
        steps: vec![true, false, false, true, false, false, true, false],
        ..RingPicture::default()
    };
    let mut euclid = Vec::new();
    build(&layout(false), &steps, true, style, &mut euclid);
    assert_eq!(filled(&euclid, style.roles.gate), 3, "three hits");
    assert_eq!(filled(&euclid, style.surfaces.face_well), 5, "five rests, hollow");
    let trigger = RingPicture {
        reads: true,
        trigger: true,
        ..RingPicture::default()
    };
    let mut fire = Vec::new();
    build(&layout(false), &trigger, true, style, &mut fire);
    assert_eq!(filled(&fire, style.roles.gate), 1, "the fire mark");

    let now = style.faces.now;
    let live = RingLive {
        outer: Some(0.25),
        inner: Some(0.5),
        ..RingLive::default()
    };
    let hands = marks(
        &layout(true),
        &RingPicture {
            two: true,
            ..RingPicture::default()
        },
        &live,
        true,
        style,
    );
    assert_eq!(filled(&hands, now), 2, "a white hand on each ring");
    assert!(
        filled(&hands, style.roles.phase_text) > 0,
        "the input's arc in the Phase tint"
    );
    assert!(
        filled(&hands, style.roles.phase) > 0,
        "the output's arc in Phase violet"
    );
    let on = RingLive {
        outer: Some(0.4),
        step: Some(3),
        ..RingLive::default()
    };
    let current = marks(&layout(false), &steps, &on, true, style);
    assert_eq!(filled(&current, now), 2, "the hand and the step it is on");
    let lit = RingLive {
        lamp: 1.0,
        ..RingLive::default()
    };
    let lamp = marks(&layout(false), &trigger, &lit, true, style);
    assert_eq!(filled(&lamp, style.light(1.0)), 1, "the lamp, lit");
}

/// At the Reduced step a ring draws its main mark only: a two-ring face its
/// output ring's track, arc, and hand, and no step marks or lamp (rule 7).
#[test]
fn at_the_reduced_step_a_ring_draws_its_main_mark_only() {
    let style = &loom_style::DARK;
    let picture = RingPicture {
        two: true,
        ..RingPicture::default()
    };
    let (mut full, mut reduced) = (Vec::new(), Vec::new());
    build(&layout(true), &picture, true, style, &mut full);
    build(&layout(true), &picture, false, style, &mut reduced);
    assert!(
        reduced.len() < full.len() && !reduced.is_empty(),
        "the output's track alone"
    );
    let live = RingLive {
        outer: Some(0.25),
        inner: Some(0.5),
        ..RingLive::default()
    };
    let main = marks(&layout(true), &picture, &live, false, style);
    assert_eq!(filled(&main, style.faces.now), 1, "the output's hand only");
    assert_eq!(filled(&main, style.roles.phase_text), 0, "no input arc");
}

/// Phase Shift's handle sits between the two rings at its phase, which
/// runs clockwise from the top, and a press there takes it
/// (module-faces.md, Handles on the number line and the phase ring).
#[test]
fn a_shift_handle_sits_between_the_rings_at_its_phase() {
    let layout = layout(true);
    let top = layout.handle_centre(shift_place(0.0));
    let right = layout.handle_centre(shift_place(0.25));
    let centre = layout.plot.center();
    assert!((top.x - centre.x).abs() < 0.01 && top.y < centre.y, "0 is at the top");
    assert!(
        (right.y - centre.y).abs() < 0.01 && right.x > centre.x,
        "a quarter turn is at the right"
    );
    assert!(layout.handle_target(shift_place(0.25)).contains(right));
}
