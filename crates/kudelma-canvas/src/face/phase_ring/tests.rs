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
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Phase Scale phase ring".to_string(),
    };
    FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(220.0, 100.0)), &face)
}

/// A phase ring's layout in a face `width` by `height` grid units at
/// 100%, or at `size` pixels square when given.
fn sized(two: bool, size: Option<f32>, (width, height): (u8, u8)) -> FaceLayout {
    let face = FaceView {
        archetype: Archetype::PhaseRing(two),
        width,
        height,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Ring".to_string(),
    };
    let size = size.map_or(
        Size::new(f32::from(width) * crate::GRID, f32::from(height) * crate::GRID),
        |side| Size::new(side, side),
    );
    FaceLayout::new(Rect::new(Point::ORIGIN, size), &face)
}

/// A shape's centre and its side.
fn place(shape: &Shape) -> (Point, f32) {
    let [x, y, w, h] = shape.rect();
    (Point::new(x + w * 0.5, y + h * 0.5), w.max(h))
}

/// How many shapes are filled with `colour`.
fn filled(shapes: &[Shape], colour: Color) -> usize {
    let packed = kudelma_ui::paint::packed(colour);
    shapes.iter().filter(|s| s.fill() == packed).count()
}

/// Each form draws what Which phase ring is which gives it: two tracks for
/// two rings, one for one; a ring of step marks, hits in Gate yellow and
/// rests hollow; a Gate-yellow fire mark at the wrap; and, live, a white
/// hand on each ring, the step it is on in white, and the lamp in the
/// light colours (G18 to G21).
#[test]
fn each_ring_has_its_form() {
    let style = &kudelma_style::DARK;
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
    assert_eq!(
        filled(&euclid, style.roles.gate),
        6,
        "three hits and the three lines that join them"
    );
    assert_eq!(filled(&euclid, style.surfaces.control_edge), 5, "five rests, small");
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
    // The step it is on keeps its form under the white: a hit white with a
    // Gate-yellow centre, a rest a white ring round a well-coloured centre.
    let on = |step| RingLive {
        outer: Some(0.4),
        step: Some(step),
        ..RingLive::default()
    };
    let hit = marks(&layout(false), &steps, &on(3), true, style);
    assert_eq!(filled(&hit, now), 2, "the hand and the hit it is on");
    assert_eq!(filled(&hit, style.roles.gate), 1, "the hit's yellow centre");
    let rest = marks(&layout(false), &steps, &on(1), true, style);
    assert_eq!(filled(&rest, now), 1, "the hand alone is filled white");
    let ring = kudelma_ui::paint::packed(now);
    assert!(
        rest.iter()
            .any(|s| s.fill() == kudelma_ui::paint::packed(style.surfaces.face_well) && s.border() == ring),
        "the rest is a white ring round a well-coloured centre"
    );

    // 32 steps on Euclidean Rhythm's face: the step it is on stays larger
    // than the others, with 2 px or more to each neighbour.
    let face = sized(false, None, (11, 6));
    let many = RingPicture {
        reads: true,
        steps: (0..32).map(|n| n % 3 == 0).collect(),
        ..RingPicture::default()
    };
    let mut still = Vec::new();
    build(&face, &many, true, style, &mut still);
    let stepped: Vec<(Point, f32)> = still.iter().filter(|s| s.angle() == 0.0).map(place).collect();
    assert_eq!(stepped.len(), 32, "32 step marks");
    for current in [0, 5, 31] {
        let shown = marks(&face, &many, &on(current), true, style);
        let (at, side) = shown
            .iter()
            .filter(|s| s.angle() == 0.0)
            .map(place)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("the step it is on");
        assert!(side > stepped[0].1, "{current}: larger than the others");
        for neighbour in [(current + 1) % 32, (current + 31) % 32] {
            let (other, other_side) = stepped[neighbour];
            let apart = {
                let d = at - other;
                d.x.hypot(d.y)
            } - side * 0.5
                - other_side * 0.5;
            assert!(apart >= 2.0 - 1e-3, "{current}: {apart} px from step {neighbour}");
        }
    }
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
    let style = &kudelma_style::DARK;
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

/// At its smallest size Phase Trigger's lamp stays inside the ring's inner
/// edge, at most 40% of it, so the track, arc, and hand stay in view; on a
/// larger face it is the board's 16 px radius (#947 Checkpoint B review,
/// item 3).
#[test]
fn the_lamp_stays_inside_the_ring_at_the_smallest_size() {
    let style = &kudelma_style::DARK;
    let picture = RingPicture {
        reads: true,
        trigger: true,
        ..RingPicture::default()
    };
    let lit = RingLive {
        lamp: 1.0,
        ..RingLive::default()
    };
    let smallest = sized(false, Some(style.faces.min.phase_ring_one), (4, 4));
    let shapes = marks(&smallest, &picture, &lit, true, style);
    let lamp = shapes
        .iter()
        .find(|s| s.fill() == kudelma_ui::paint::packed(style.light(1.0)))
        .expect("the lamp");
    let (centre, side) = place(lamp);
    let plot = smallest.plot;
    let outer = plot.width.min(plot.height) * 0.5 - OUTPUT_WIDTH * 0.5;
    let edge = outer - style.faces.ring.input_width * 0.5;
    assert!(
        {
            let d = centre - plot.center();
            d.x.hypot(d.y)
        } < 1e-3,
        "in the middle"
    );
    assert!(
        side * 0.5 <= edge * 0.4 + 1e-3,
        "{} against an edge of {edge}",
        side * 0.5
    );
    let large = sized(false, Some(200.0), (11, 11));
    assert_eq!(lamp_radius(&large, &picture), style.faces.ring.lamp);
}

/// A ring's "voice 1" sits beside the output's hand, on the hand's side,
/// clear of the outer ring at its height and inside the plot: the one
/// ring's hand, or a two-ring face's inner output hand; level with the
/// hand's tip, or at the plot's edge nearer it where the ring is too wide
/// (module-faces.md, One voice; #947 Checkpoint B review, item 7). Checked
/// on each ring face's size: 11 by 4, 5, and 6 grid units.
#[test]
fn a_rings_voice_label_sits_beside_its_output_hand_clear_of_the_rings() {
    let size = crate::tile_text::LABEL_SIZE;
    let width = crate::scene::text_width(crate::face::number_line::VOICE_ONE, size);
    for (two, rows) in [(false, 4), (true, 5), (false, 6)] {
        let layout = sized(two, None, (11, rows));
        let picture = RingPicture {
            two,
            ..RingPicture::default()
        };
        let plot = layout.plot;
        let centre = plot.center();
        let outer = plot.width.min(plot.height) * 0.5 - OUTPUT_WIDTH * 0.5;
        let edge = outer + OUTPUT_WIDTH * 0.5;
        for n in 0..20 {
            let phase = n as f32 / 20.0;
            let live = RingLive {
                outer: Some(if two { 0.5 } else { phase }),
                inner: two.then_some(phase),
                ..RingLive::default()
            };
            let (anchor, left) = voice_label(&layout, &picture, &live).expect("room beside the ring");
            let tip = polar(centre, outer, phase);
            assert_eq!(left, tip.x < centre.x, "{rows} {phase}: on the hand's side");
            let far = if left { anchor.x - width } else { anchor.x + width };
            assert!(
                far >= plot.x - 0.01 && far <= plot.x + plot.width + 0.01,
                "{rows} {phase}: in the plot"
            );
            // The label's box keeps out of the ring: its nearest corner lies
            // outside the outer edge.
            let dy = ((anchor.y - centre.y).abs() - size * 0.5).max(0.0);
            let dx = (anchor.x - centre.x).abs();
            assert!(dx.hypot(dy) >= edge, "{rows} {phase}: clear of the rings");
            let level = tip.y.clamp(plot.y + size * 0.5, plot.y + plot.height - size * 0.5);
            let nearer = if tip.y < centre.y {
                plot.y + size * 0.5
            } else {
                plot.y + plot.height - size * 0.5
            };
            assert!(
                (anchor.y - level).abs() < 0.01 || (anchor.y - nearer).abs() < 0.01,
                "{rows} {phase}: level with the hand, or at the nearer edge"
            );
        }
    }
}

/// An arc whose span is not finite draws nothing, and one over a turn
/// draws one turn (#947 Checkpoint B review, item 15).
#[test]
fn an_arc_with_no_finite_span_draws_nothing() {
    let centre = Point::new(50.0, 50.0);
    let mut shapes = Vec::new();
    arc(centre, 20.0, [0.0, f32::NAN], 2.0, Color::WHITE, &mut shapes);
    arc(centre, 20.0, [0.0, f32::INFINITY], 2.0, Color::WHITE, &mut shapes);
    assert!(shapes.is_empty());
    arc(centre, 20.0, [0.0, 1.0e9], 2.0, Color::WHITE, &mut shapes);
    assert_eq!(shapes.len(), 48, "one turn, in 48 pieces");
}
