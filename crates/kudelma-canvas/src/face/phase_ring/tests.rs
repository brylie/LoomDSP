use super::*;
use crate::face::{Archetype, FaceView};

/// A phase ring's layout in a face 11 by 5 grid units at 100%.
fn layout(two: bool) -> FaceLayout {
    let face = FaceView {
        archetype: Archetype::PhaseRing(if two { RingRoom::Two } else { RingRoom::One }),
        width: 11,
        height: 5,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Phase Ratio phase ring".to_string(),
    };
    FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(220.0, 100.0)), &face)
}

/// A phase ring's layout in a face `width` by `height` grid units at
/// 100%, or at `size` pixels square when given.
fn sized(two: bool, size: Option<f32>, (width, height): (u8, u8)) -> FaceLayout {
    let face = FaceView {
        archetype: Archetype::PhaseRing(if two { RingRoom::Two } else { RingRoom::One }),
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
/// rests hollow; and, live, a white hand on each ring and the step it is on
/// in white (G18 to G21).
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
    assert_eq!(filled(&euclid, style.roles.gate), 3, "three hits");
    assert_eq!(filled(&euclid, style.surfaces.slot), 5, "five rests, dark");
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
    // The step it is on keeps its fill inside a white edge: yellow for a
    // hit, dark for a rest.
    let on = |step| RingLive {
        outer: Some(0.4),
        step: Some(step),
        ..RingLive::default()
    };
    let hit = marks(&layout(false), &steps, &on(3), true, style);
    assert_eq!(filled(&hit, now), 1, "the hand alone is filled white");
    assert_eq!(filled(&hit, style.roles.gate), 1, "the hit it is on stays yellow");
    let rest = marks(&layout(false), &steps, &on(1), true, style);
    assert_eq!(filled(&rest, now), 1, "the hand alone is filled white");
    let ring = kudelma_ui::paint::packed(now);
    assert!(
        rest.iter()
            .any(|s| s.fill() == kudelma_ui::paint::packed(style.surfaces.slot) && s.border() == ring),
        "the rest is dark with a white edge"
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
}

/// At the Reduced step a ring draws its main mark only: a two-ring face its
/// output ring's track, arc, and hand, and no step marks (rule 7).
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

/// Zoomed out, a ring of steps keeps every cell and the step it is on, and
/// drops its hand: the pattern is its main mark (rule 7).
#[test]
fn a_ring_of_steps_keeps_its_cells_at_the_reduced_step() {
    let style = &kudelma_style::DARK;
    let steps = RingPicture {
        reads: true,
        steps: vec![true, false, false, true, false, false, true, false],
        ..RingPicture::default()
    };
    let mut reduced = Vec::new();
    build(&layout(false), &steps, false, style, &mut reduced);
    assert_eq!(filled(&reduced, style.roles.gate), 3, "three hits");
    assert_eq!(filled(&reduced, style.surfaces.slot), 5, "five rests");
    let live = RingLive {
        outer: Some(0.4),
        step: Some(3),
        ..RingLive::default()
    };
    let shown = marks(&layout(false), &steps, &live, false, style);
    let white = kudelma_ui::paint::packed(style.faces.now);
    assert!(shown.iter().any(|s| s.border() == white), "the step it is on");
    assert_eq!(filled(&shown, style.faces.now), 0, "no hand");
}

/// The handle of a ring of steps stands outside its step, clear of the
/// cell also while it is the step now, and inside the face.
#[test]
fn a_step_handle_stands_outside_its_cell() {
    let layout = sized(false, None, (11, 6));
    for count in [1, 8, 16, 32] {
        let picture = RingPicture {
            reads: true,
            steps: vec![false; count],
            ..RingPicture::default()
        };
        let (centre, _) = frame(&layout);
        let ring = radius(&layout, &picture);
        for step in 0..count {
            let at = layout.handle_centre(step_place(step, count));
            let away = at.distance(centre) - ring;
            let clear = (RING.step_now + super::super::HANDLE_SIZE) * 0.5;
            assert!(away >= clear, "{count} steps, step {step}: {away} px out");
            let mark = layout.handle_rect(step_place(step, count));
            assert!(
                mark.x >= layout.area.x
                    && mark.y >= layout.area.y
                    && mark.x + mark.width <= layout.area.x + layout.area.width
                    && mark.y + mark.height <= layout.area.y + layout.area.height,
                "{count} steps, step {step}: inside the face"
            );
        }
    }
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

/// A ring of steps draws no arc, which would hide the cells it has passed:
/// its hand and the step it is on show the place.
#[test]
fn a_ring_of_steps_has_no_arc_over_its_cells() {
    let style = &kudelma_style::DARK;
    let live = RingLive {
        outer: Some(0.4),
        step: Some(3),
        ..RingLive::default()
    };
    let arcs = |steps: Vec<bool>| {
        let picture = RingPicture {
            reads: true,
            steps,
            ..RingPicture::default()
        };
        filled(
            &marks(&layout(false), &picture, &live, true, style),
            style.roles.phase_text,
        )
    };
    assert_eq!(arcs(vec![true, false, false, true, false]), 0, "cells");
    assert!(arcs(Vec::new()) > 0, "a plain ring keeps its arc");
}

/// The layout of a ring's face with words, 11 grid units wide and `height`
/// tall, with `rows` rows under the ring.
fn worded(room: RingRoom, rows: u8, height: u8) -> FaceLayout {
    let face = FaceView {
        bars_below: 0,
        archetype: Archetype::PhaseRing(room),
        width: 11,
        height,
        handles: Vec::new(),
        readout_rows: rows,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: "Ring".to_string(),
    };
    let size = Size::new(11.0 * crate::GRID, f32::from(height) * crate::GRID);
    FaceLayout::new(Rect::new(Point::ORIGIN, size), &face)
}

/// Coupled Phases' picture in its face, 11 by 9 grid units.
fn runners() -> (FaceLayout, RingPicture) {
    let picture = RingPicture {
        runners: true,
        ..RingPicture::default()
    };
    (worded(RingRoom::One, 1, 9), picture)
}

/// The dots of runners at these phases.
fn dots_at(phases: [f32; RUNNERS]) -> Vec<(usize, Point)> {
    let (layout, picture) = runners();
    let live = RingLive {
        runners: phases.map(Some),
        ..RingLive::default()
    };
    runner_dots(&layout, &picture, &live)
}

/// Four phases on one spot stack inward in number order, and the stack
/// ends before the centre; phases apart stand on the ring.
#[test]
fn dots_that_meet_stack_inward() {
    let (layout, picture) = runners();
    let centre = frame(&layout).0;
    let ring = radius(&layout, &picture);
    assert!(ring > 44.0, "the ring is large: {ring}");
    let last = ring - (RUNNERS - 1) as f32 * RING.stack;
    assert!(last > fired_side() * 0.5, "a stack ends before the centre: {last}");
    for n in 0..64 {
        let phase = n as f32 / 64.0;
        let dots = dots_at([phase; RUNNERS]);
        assert_eq!(dots.iter().map(|d| d.0).collect::<Vec<_>>(), [0, 1, 2, 3]);
        for (step, (_, at)) in dots.iter().enumerate() {
            assert!((at.distance(centre) - (ring - step as f32 * RING.stack)).abs() < 0.01);
        }
    }
    let apart = dots_at([0.0, 0.25, 0.5, 0.75]);
    assert!(apart.iter().all(|(_, at)| (at.distance(centre) - ring).abs() < 0.01));
}

/// Phases on both sides of 0 are near one another, so they stack too.
#[test]
fn dots_meet_across_the_top() {
    let (layout, picture) = runners();
    let ring = radius(&layout, &picture);
    let close = 2.0 / (std::f32::consts::TAU * ring);
    let group = groups(&[Some(1.0 - close), Some(0.5), Some(close), None], ring, near(ring));
    assert_eq!(group, [vec![0, 2], vec![1]]);
}

/// A group is named once: a run by its ends, others each by number.
#[test]
fn a_group_is_named_once() {
    assert_eq!(numbers(&[1]), "2");
    assert_eq!(numbers(&[0, 1, 2, 3]), "1\u{2013}4");
    assert_eq!(numbers(&[0, 2]), "1, 3");
    let (layout, picture) = runners();
    let live = RingLive {
        runners: [Some(0.98), Some(0.5), Some(0.02), Some(0.0)],
        ..RingLive::default()
    };
    let said = words(&layout, &picture, &live);
    let texts: Vec<&str> = said.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(texts, ["1, 3, 4", "2"]);
    assert!(said[0].at.y < layout.plot.center().y, "at the top, not the bottom");
}

/// At any places, the numbers stay outside the ring, clear of the dots and
/// their white rings, inside the well and over the row of words; and they
/// never touch one another, and name each phase once.
#[test]
fn the_numbers_never_meet_a_dot_or_one_another() {
    let (layout, picture) = runners();
    let (centre, ring) = (frame(&layout).0, radius(&layout, &picture));
    let row = layout.readouts.expect("the row of words");
    let padding = crate::face::WELL_PADDING;
    let place = |n: usize| n as f32 / 24.0;
    for n in 0..24_usize.pow(3) {
        let phases = [0.01, place(n % 24), place(n / 24 % 24), place(n / 576)].map(Some);
        let said = runner_numbers(centre, ring, &phases);
        let mut named: Vec<usize> = said.iter().flat_map(|(group, _)| group.clone()).collect();
        named.sort_unstable();
        assert_eq!(named, [0, 1, 2, 3], "{phases:?}");
        // A label names dots near one another, so it still tells them apart
        // from the rest.
        for (group, _) in &said {
            for (&a, &b) in group.iter().flat_map(|a| group.iter().map(move |b| (a, b))) {
                let apart = (phases[a].unwrap_or(0.0) - phases[b].unwrap_or(0.0)).abs();
                assert!(apart.min(1.0 - apart) <= 0.27, "{phases:?}: {group:?}");
            }
        }
        for (i, (_, room)) in said.iter().enumerate() {
            let nearest = Point::new(
                centre.x.clamp(room.x, room.x + room.width),
                centre.y.clamp(room.y, room.y + room.height),
            );
            assert!(nearest.distance(centre) >= ring + fired_side() * 0.5, "{phases:?}");
            assert!(
                room.x >= padding - 0.1
                    && room.x + room.width <= layout.area.width - padding + 0.1
                    && room.y >= padding - 0.1
                    && room.y + room.height <= row.y + 0.1,
                "{phases:?}: {room:?}"
            );
            assert!(said[..i].iter().all(|(_, other)| !touch(*room, *other)), "{phases:?}");
        }
    }
    // Two stacks that are not one do not touch one step in either.
    for n in 0..200 {
        let other = n as f32 / 200.0;
        let dots = dots_at([0.0, 0.0, other, other]);
        for (i, a) in dots.iter().enumerate() {
            for b in &dots[..i] {
                assert!(a.1.distance(b.1) >= RING.stack - 0.01, "{other}: {dots:?}");
            }
        }
    }
    let apart = runner_numbers(centre, ring, &[0.0, 0.25, 0.5, 0.75].map(Some));
    assert_eq!(apart.len(), RUNNERS, "a quarter apart, each has its own number");
}

/// A phase that starts a cycle has a white ring round its dot, and only it;
/// all four dots are drawn zoomed out too.
#[test]
fn a_phase_that_starts_has_a_white_ring() {
    let style = &kudelma_style::DARK;
    let (layout, picture) = runners();
    let live = RingLive {
        runners: [0.0, 0.25, 0.5, 0.75].map(Some),
        fired: [false, true, false, false],
        ..RingLive::default()
    };
    let white = kudelma_ui::paint::packed(style.faces.now);
    for full in [true, false] {
        let shapes = marks(&layout, &picture, &live, full, style);
        assert_eq!(filled(&shapes, style.roles.phase), 4);
        assert_eq!(shapes.iter().filter(|s| s.border() == white).count(), 1);
    }
}

/// Phase Split lights the part that plays and says its number in the middle;
/// Phase Ratio has a dot at each start and says its ratio.
#[test]
fn a_ring_of_parts_lights_one_and_says_its_number() {
    let style = &kudelma_style::DARK;
    let layout = sized(false, None, (11, 5));
    let picture = RingPicture {
        parts: 4,
        ..RingPicture::default()
    };
    let live = RingLive {
        outer: Some(0.3),
        part: Some((1, 4)),
        ..RingLive::default()
    };
    let lit = |live: &RingLive| {
        let shapes = marks(&layout, &picture, live, true, style);
        let packed = kudelma_ui::paint::packed(style.roles.phase);
        let places: Vec<Point> = shapes
            .iter()
            .filter(|s| s.fill() == packed)
            .map(|s| place(s).0)
            .collect();
        places
    };
    let centre = frame(&layout).0;
    let part = lit(&live);
    assert!(!part.is_empty());
    // Part 2 of 4 is the lower right quarter.
    assert!(part.iter().all(|at| at.x > centre.x - 2.0 && at.y > centre.y - 2.0));
    let moved = RingLive {
        outer: Some(0.49),
        ..live.clone()
    };
    assert_eq!(lit(&moved).len(), part.len(), "the whole part, wherever the hand is");
    let said = words(&layout, &picture, &live);
    assert_eq!((said[0].text.as_str(), said[0].main, said[0].at), ("2", true, centre));
    // Modulated to 8 parts, the last one is half as wide and says 8.
    let more = RingLive {
        outer: Some(0.9),
        part: Some((7, 8)),
        ..RingLive::default()
    };
    let last = lit(&more);
    assert!(!last.is_empty());
    assert!(last.iter().all(|at| at.x < centre.x + 2.0 && at.y < centre.y + 2.0));
    let across = |places: &[Point]| places.iter().map(|at| (at.x - centre.x).abs()).fold(0.0, f32::max);
    assert!(across(&last) < 0.8 * across(&part), "an eighth, not a quarter");
    assert_eq!(words(&layout, &picture, &more)[0].text, "8");
    let ratio = RingPicture {
        starts: 3,
        centre: "3/2".to_string(),
        ..RingPicture::default()
    };
    let mut still = Vec::new();
    build(&layout, &ratio, true, style, &mut still);
    let dots = filled(&still, style.roles.phase_text);
    assert_eq!(dots, 3);
    assert_eq!(words(&layout, &ratio, &RingLive::default())[0].text, "3/2");
}

/// The ring of a module that can follow a phase fills the well with no
/// cable, and with one it is the inner ring: a change seen once, at the
/// cable (module-faces.md, Which phase ring is which).
#[test]
fn a_ring_that_follows_fills_the_well_with_no_cable() {
    let layout = sized(true, None, (11, 5));
    let alone = RingPicture {
        follows: true,
        ..RingPicture::default()
    };
    let cabled = RingPicture {
        two: true,
        ..alone.clone()
    };
    assert_eq!(radius(&layout, &alone), frame(&layout).1);
    assert_eq!(radius(&layout, &cabled), frame(&layout).1);
    let live = RingLive {
        outer: Some(0.0),
        ..RingLive::default()
    };
    let shapes = marks(&layout, &alone, &live, true, &kudelma_style::DARK);
    let hand = shapes.last().expect("a hand").rect();
    assert!(
        hand[1] >= layout.area.y && hand[1] + hand[3] <= layout.area.y + layout.area.height,
        "the hand inside the face"
    );
}

/// Phase Ratio's ring stands in the middle of its well at one size, and its
/// longest words stand inside it, the turn under the ratio, clear of the
/// dots and of the handle wherever it stands, at each size text is drawn in
/// (module-faces.md, Which phase ring is which).
#[test]
fn a_ratios_longest_words_stand_inside_its_ring() {
    let layout = worded(RingRoom::One, 0, 6);
    let picture = RingPicture {
        starts: 15,
        centre: "15/16".to_string(),
        ..RingPicture::default()
    };
    let (centre, ring) = (frame(&layout).0, radius(&layout, &picture));
    assert!(ring > 40.0, "the ring is large: {ring}");
    assert_eq!(centre, layout.area.center(), "in the middle of the well");
    let said = |caption: &str| {
        let live = RingLive {
            caption: caption.to_string(),
            ..RingLive::default()
        };
        words(&layout, &picture, &live)
    };
    let alone = said("");
    assert_eq!(alone.len(), 1, "the ratio alone");
    assert_eq!(alone[0].at, centre, "in the middle");
    let past = said("turn 16");
    assert_eq!(past.len(), 2, "a turn past the set ones stands inside too");
    let both = said("16 of 16");
    assert_eq!(both.len(), 2);
    let clear = ring - super::super::HANDLE_SIZE.max(RING.mark) * 0.5;
    let mut middles = Vec::new();
    for word in &both {
        let size = if word.main {
            crate::tile_text::READOUT_SIZE
        } else {
            crate::tile_text::LABEL_SIZE
        };
        assert_eq!(word.at.x, centre.x);
        for zoom in [crate::READABLE_ZOOM, 0.82, 1.0, 1.5, 2.0] {
            let drawn = (size * zoom * 2.0).round() / 2.0;
            let half = crate::text_width(&word.text, drawn) / zoom * 0.5;
            let far = (word.at.y - centre.y).abs() + digits_height(drawn) / zoom * 0.5;
            let corner = half.hypot(far);
            assert!(corner <= clear, "{} at {zoom}: {corner} of {clear}", word.text);
        }
        middles.push((word.at.y, digits_height(size) * 0.5));
    }
    let [(ratio, above), (turn, below)] = middles[..] else {
        panic!("two lines");
    };
    assert!(ratio + above < turn - below, "the turn under the ratio, not on it");
}
