//! Tests for the chain face on the canvas: where its notes sit, what an
//! empty face draws, and what the reduced step drops (module-faces.md, The
//! chain form).

use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;

/// Markov's face view: 12 by 6 grid units, with one readout row.
fn view() -> FaceView {
    FaceView {
        archetype: Archetype::Chain,
        width: 12,
        height: 6,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Markov chain".to_string(),
    }
}

/// The face's layout at 100% zoom.
fn layout() -> FaceLayout {
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(180.0, 90.0)), &view())
}

/// A picture of `count` notes, the first playing, with a move from each
/// note to the next, bright from the note now.
fn picture(count: usize) -> ChainPicture {
    ChainPicture {
        dots: (0..count)
            .map(|i| ChainDot {
                now: i == 0,
                heard: false,
            })
            .collect(),
        arcs: (0..count.saturating_sub(1))
            .map(|i| ChainArc {
                from: i,
                to: i + 1,
                share: 1.0,
                bright: i == 0,
            })
            .collect(),
        ..ChainPicture::default()
    }
}

/// Notes are spaced evenly from end to end, and one note sits in the
/// middle.
#[test]
fn notes_are_spaced_evenly() {
    let layout = layout();
    let style = &DARK;
    let first = dot_centre(&layout, style, 0, 16);
    let second = dot_centre(&layout, style, 1, 16);
    let last = dot_centre(&layout, style, 15, 16);
    let gap = second.x - first.x;
    assert!(gap > 0.0);
    assert!(((last.x - first.x) - gap * 15.0).abs() < 1e-3);
    let one = dot_centre(&layout, style, 0, 1);
    let middle = layout.plot.x + layout.plot.width * 0.5;
    assert!((one.x - middle).abs() < 1e-3, "one note in the middle");
    assert!(first.x > layout.plot.x && last.x < layout.plot.x + layout.plot.width);
}

/// An empty face draws its 16 ticks and no dot.
#[test]
fn an_empty_face_draws_its_ticks() {
    let mut shapes = Vec::new();
    build(&layout(), &ChainPicture::default(), true, &DARK, &mut shapes);
    assert_eq!(shapes.len(), EMPTY_SLOTS);
}

/// The reduced step drops the dim arcs and keeps the bright ones and the
/// dots.
#[test]
fn the_reduced_step_drops_the_dim_arcs() {
    let picture = picture(4);
    let (mut full, mut reduced) = (Vec::new(), Vec::new());
    build(&layout(), &picture, true, &DARK, &mut full);
    build(&layout(), &picture, false, &DARK, &mut reduced);
    let pieces = ARC_PIECES;
    assert_eq!(full.len(), 3 * pieces + 4, "three arcs and four dots");
    assert_eq!(reduced.len(), pieces + 4, "the bright arc and four dots");
}

/// The bright arcs are drawn after the dim ones, so they sit on top.
#[test]
fn bright_arcs_are_on_top() {
    let picture = picture(3);
    let mut shapes = Vec::new();
    build(&layout(), &picture, true, &DARK, &mut shapes);
    let pitch = kudelma_ui::paint::packed(DARK.signal(SignalRole::Pitch));
    let web = kudelma_ui::paint::packed(DARK.faces.chain.web);
    let first_bright = shapes.iter().position(|s| s.fill() == pitch).expect("a bright arc");
    assert!(shapes[..first_bright].iter().all(|s| s.fill() == web));
}

/// The labels put the note now's name under its dot, the chip and the
/// corner at the top, and an empty face's two lines in the middle.
#[test]
fn the_labels_sit_where_the_boards_put_them() {
    let layout = layout();
    let mut picture = picture(3);
    picture.now_name = Some("D4".to_string());
    picture.chip = Some("Learning".to_string());
    picture.corner = Some("Take 2".to_string());
    let placed = labels(&layout, &DARK, &picture);
    let find = |text: &str| placed.iter().find(|(t, _, _)| *t == text).expect(text);
    let dot = dot_centre(&layout, &DARK, 0, 3);
    let (_, name_at, name_side) = find("D4");
    assert!(name_at.y > dot.y && (name_at.x - dot.x).abs() < 1e-3);
    assert_eq!(*name_side, Side::Centre);
    assert_eq!(find("Learning").2, Side::Start);
    assert_eq!(find("Take 2").2, Side::End);
    let empty = ChainPicture {
        empty: Some([
            "Turn on Learn, then play".to_string(),
            "into Pitch and Played".to_string(),
        ]),
        ..ChainPicture::default()
    };
    assert_eq!(labels(&layout, &DARK, &empty).len(), 2);
}

/// An arc rises with its distance, a step clear of the line and the widest
/// move drawn to the full room, and never below the least height.
#[test]
fn an_arc_rises_with_its_distance() {
    let room = 50.0;
    // The widest move drawn spans 4 notes: a step rises half the room.
    let step = arc_height(1, 4, room, 2.0);
    let third = arc_height(2, 4, room, 2.0);
    assert_eq!(step, 25.0);
    assert!(third > step + 5.0, "{third} {step}");
    assert_eq!(arc_height(4, 4, room, 2.0), room);
    assert_eq!(arc_height(1, 4, 1.0, 2.0), 2.0);
}
