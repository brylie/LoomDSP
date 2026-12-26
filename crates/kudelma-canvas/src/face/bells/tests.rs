//! Tests of the bells form's places and shapes (module-faces.md, The bells
//! form).

use super::*;
use crate::face::Archetype;

/// A tubular bell's tones at Beats 1.5: three single modes, then seven pairs.
fn tube() -> BellsPicture {
    let single = [(0.24, 0.03), (0.65, 0.06), (1.25, 0.25)];
    let pairs = [2.0, 2.88, 3.86, 4.93, 6.08, 7.3, 8.62];
    let mut tones: Vec<BellTone> = single
        .iter()
        .map(|&(ratio, level)| BellTone {
            ratio,
            level,
            beat: None,
            upper: 0.0,
        })
        .collect();
    tones.extend(pairs.iter().map(|&ratio| BellTone {
        ratio,
        level: 0.5,
        beat: Some(1.5 * ratio.sqrt()),
        upper: 0.6,
    }));
    BellsPicture {
        tube: true,
        hardness: 0.5,
        tones,
        tick: true,
        beat: 1.5 * 2f32.sqrt(),
    }
}

/// A bells face's layout, 600 by 200 px, with no readouts.
fn layout() -> FaceLayout {
    let face = crate::face::FaceView {
        bars_below: 0,
        archetype: Archetype::Body { round: false },
        width: 17,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(10.0, 20.0), Size::new(600.0, 200.0)), &face)
}

/// The handle stands one beat in, and the place it is dragged to gives that
/// beat back: the drag and the picture agree (module-faces.md, The bells form,
/// The handle).
#[test]
fn the_handle_and_its_rate_agree() {
    for hz in [0.6, 1.0, 1.5, 2.12, 4.0, 5.66] {
        let place = handle_place(hz, true);
        let back = rate_at(place.x).unwrap();
        assert!((back - hz).abs() < hz * 1e-4, "{hz} came back as {back}");
        // One beat in is a swell, the top of the line.
        assert!((place.y - (1.0 - BEAT[0])).abs() < 1e-4, "{hz}: {}", place.y);
    }
    // A faster beat is further left.
    assert!(handle_place(3.0, true).x < handle_place(1.0, true).x);
}

/// A beat too slow for one to fit rests the handle at the line's right end,
/// where a drag sets nothing, so the rest is the knob's and the keys'.
#[test]
fn a_slow_beat_rests_at_the_end() {
    for hz in [0.0, 0.1, 0.49] {
        let place = handle_place(hz, true);
        assert!((place.x - ACROSS[1]).abs() < 1e-6, "{hz}: {}", place.x);
    }
    assert_eq!(rate_at(ACROSS[1]), None);
    assert_eq!(rate_at(1.2), None);
    assert!(rate_at(ACROSS[1] - 0.01).is_some());
}

/// Each single mode is one stem and each pair two, and the stems grow with the
/// swing and never past the tallest.
#[test]
fn every_mode_has_a_stem_that_grows_with_the_swing() {
    let style = kudelma_style::DARK;
    let layout = layout();
    let picture = tube();
    let still = stems(&layout, &picture, 0.0, &style);
    let struck = stems(&layout, &picture, 1.0, &style);
    // A stem is a line and a dot.
    assert_eq!(still.len(), 2 * (3 + 2 * 7));
    assert_eq!(struck.len(), still.len());
    let top = |shapes: &[Shape]| shapes.iter().map(|shape| shape.rect()[1]).fold(f32::MAX, f32::min);
    assert!(top(&struck) < top(&still), "a swing grows the stems");
    assert!(top(&struck) >= layout.plot.y + layout.plot.height * TONES[1] - 20.0);
}

/// The pairs' upper stems stand right of their lower ones and never reach the
/// next tone.
#[test]
fn a_pair_stays_short_of_the_next_tone() {
    let style = kudelma_style::DARK;
    let layout = layout();
    let picture = tube();
    // Each stem is a line and its dot; the lines' middles, in drawing order:
    // a tone, then its pair's upper stem.
    let shapes = stems(&layout, &picture, 1.0, &style);
    let xs: Vec<f32> = shapes
        .iter()
        .step_by(2)
        .map(|shape| shape.rect()[0] + shape.rect()[2] / 2.0)
        .collect();
    let plot = layout.plot;
    let mut drawn = xs.iter().copied();
    let mut places = Vec::new();
    for tone in &picture.tones {
        let x = drawn.next().expect("a stem for every tone");
        let upper = tone.beat.map(|_| drawn.next().expect("a pair's upper stem"));
        places.push((x, upper));
    }
    let right = plot.x + plot.width * ACROSS[1];
    for (index, &(x, upper)) in places.iter().enumerate() {
        let Some(upper) = upper else { continue };
        let next = places.get(index + 1).map_or(right, |&(next, _)| next);
        assert!(upper > x, "pair {index}: the upper stem is to the right");
        assert!(
            upper - x <= GAP_MOST * (next - x) + 0.5,
            "pair {index}: {} of {}",
            upper - x,
            next - x
        );
    }
}

/// At the reduced zoom step the mallet and the tick go, and the body and the
/// beat line stay.
#[test]
fn the_reduced_step_drops_the_mallet_and_the_tick() {
    let style = kudelma_style::DARK;
    let layout = layout();
    let picture = tube();
    let mut full = Vec::new();
    build(&layout, &picture, true, &style, &mut full);
    let mut reduced = Vec::new();
    build(&layout, &picture, false, &style, &mut reduced);
    assert_eq!(full.len(), reduced.len() + 2);
    let no_tick = BellsPicture { tick: false, ..tube() };
    let mut without = Vec::new();
    build(&layout, &no_tick, true, &style, &mut without);
    assert_eq!(without.len(), full.len() - 1);
}

/// The played line is dashed in the assignment colour, as long as the set
/// line, and only while it is given (module-faces.md, The bells form, The
/// beat).
#[test]
fn the_played_line_is_dashed_in_the_assignment_colour() {
    let style = kudelma_style::DARK;
    let layout = layout();
    let dashes = played_line(&layout, 2.0, &style);
    // The shared dash pattern along the same points as the set line.
    let points = beat_points(layout.plot, 2.0);
    assert_eq!(points.len(), POINTS + 1);
    assert_eq!(dashes.len(), crate::controls::live_dashes(&points, &style).len());
    assert!(dashes.len() > 10, "{}", dashes.len());
    assert!(
        dashes
            .iter()
            .all(|shape| shape.fill() == kudelma_ui::paint::packed(style.roles.assignment))
    );
    let xs = dashes.iter().map(|shape| shape.rect()[0]);
    let left = xs.clone().fold(f32::MAX, f32::min);
    let right = dashes
        .iter()
        .map(|shape| shape.rect()[0] + shape.rect()[2])
        .fold(f32::MIN, f32::max);
    let plot = layout.plot;
    assert!(left < plot.x + plot.width * (ACROSS[0] + 0.02));
    assert!(right > plot.x + plot.width * (ACROSS[1] - 0.05));
}
