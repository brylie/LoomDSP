//! A hi-hat's two plates: the gap is the foot, and the handle is the top
//! plate's rim (module-faces.md, The body form, Two plates).

use super::super::plates::{RIM, both};
use super::super::*;
use super::layout;
use kudelma_style::DARK;

/// The rims of a plate's stations: its first and last.
fn rims(stations: &[Station]) -> [Point; 2] {
    [stations[0].at, stations[stations.len() - 1].at]
}

/// Closed, the rims touch; fully open, the top plate's rims are a third of the
/// plot's height over the bottom's; the cups bulge apart.
#[test]
fn the_gap_is_the_foot() {
    let plot = layout().plot;
    for (pedal, gap) in [(1.0, 0.0), (0.5, plot.height / 6.0), (0.0, plot.height / 3.0)] {
        let [low, top] = both(plot, pedal);
        let ([low_rim, _], [top_rim, _]) = (rims(&low), rims(&top));
        assert!(
            (low_rim.y - top_rim.y - gap).abs() < 1e-3,
            "Pedal {pedal}: {low_rim:?} {top_rim:?}"
        );
        let middle = |stations: &[Station]| stations[stations.len() / 2].at.y;
        assert!(
            middle(&top) < top_rim.y && middle(&low) > low_rim.y,
            "the cups face apart"
        );
    }
}

/// The plates swing most at the rims and not at the rod.
#[test]
fn the_plates_swing_at_their_rims() {
    for stations in both(layout().plot, 0.0) {
        let shares: Vec<f32> = stations.iter().map(|station| station.share).collect();
        assert!(shares[0] > 0.99 && shares[shares.len() - 1] > 0.99);
        assert!(shares[shares.len() / 2] < 1e-6);
    }
}

/// The handle stands on the top plate's right rim at every foot.
#[test]
fn the_handle_is_the_top_plates_rim() {
    let layout = layout();
    for pedal in [0.0, 0.3, 1.0] {
        let shape = BodyShape::Plates { gap: 0 };
        let point = layout.handle_point(handle_place(shape, pedal, true));
        let [_, rim] = rims(&both(layout.plot, pedal)[1]);
        assert!(
            (point.x - rim.x).abs() < 1e-3 && (point.y - rim.y).abs() < 1e-3,
            "{pedal}: {point:?} {rim:?}"
        );
        assert!((RIM - (rim.x - layout.plot.x) / layout.plot.width).abs() < 1e-4);
    }
}

/// The overlay draws the plates at the foot in use, with a band only while
/// they sound, inside the plot; before the module has run, at the knob's gap.
#[test]
fn the_overlay_draws_the_plates_at_the_foot_in_use() {
    let plot = layout().plot;
    let drawn = |moves: Option<f32>, swing: f32| {
        let live = BodyLive {
            swing,
            moves,
            ..BodyLive::default()
        };
        super::super::plates::marks(plot, 100, &live, true, &DARK)
    };
    let top = |shapes: &[Shape]| shapes.iter().map(|shape| shape.rect()[1]).fold(f32::INFINITY, f32::min);
    assert!(
        top(&drawn(Some(1.0), 0.0)) > top(&drawn(None, 0.0)),
        "closed sits lower than the knob's open gap"
    );
    assert!(
        drawn(Some(0.0), 1.0).len() > drawn(Some(0.0), 0.0).len(),
        "no band while it sounds"
    );
    for shape in drawn(Some(0.0), 1.0) {
        let [x, y, width, height] = shape.rect();
        assert!(
            x >= plot.x - 4.0 && x + width <= plot.x + plot.width + 4.0,
            "{:?}",
            shape.rect()
        );
        assert!(
            y >= plot.y - 4.0 && y + height <= plot.y + plot.height + 4.0,
            "{:?}",
            shape.rect()
        );
    }
}

/// The band counts from the plate's line's edge: at a full swing it reaches
/// past the line by REACH of the plot's height, and under half a pixel past
/// the line it is not drawn at all.
#[test]
fn the_band_counts_from_the_lines_edge() {
    use super::super::plates::{REACH, band_reach};
    let plot = layout().plot;
    let line = DARK.faces.body.line;
    let full = band_reach(plot, 1.0, line).expect("a full swing shows");
    assert!((full - (line * 0.5 + plot.height * REACH)).abs() < 1e-4, "{full}");
    let half_pixel = 0.5 / (plot.height * REACH);
    assert_eq!(
        band_reach(plot, half_pixel * 0.9, line),
        None,
        "hidden under half a pixel"
    );
    assert!(
        band_reach(plot, half_pixel * 1.1, line).is_some(),
        "shown past half a pixel"
    );
    // The overlay draws the band exactly when it shows.
    let drawn = |swing: f32| {
        let live = BodyLive {
            swing,
            moves: Some(0.0),
            ..BodyLive::default()
        };
        super::super::plates::marks(plot, 100, &live, true, &DARK).len()
    };
    assert_eq!(drawn(half_pixel * 0.9), drawn(0.0));
    assert!(drawn(half_pixel * 1.1) > drawn(0.0));
}
