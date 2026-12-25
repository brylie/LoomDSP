use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;

/// A contour face's layout in a 400 by 120 px area.
fn layout() -> FaceLayout {
    let view = FaceView {
        archetype: Archetype::Contour { band: 0 },
        width: 20,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 120.0)), &view)
}

/// At idle there is no dot; while a voice plays there is one, white, as
/// big as its token, centred on its place.
#[test]
fn the_dot_is_white_and_only_while_a_voice_plays() {
    let layout = layout();
    assert!(marks(&layout, &ContourLive::default(), &DARK).is_empty());
    let mut live = ContourLive::default();
    live.dots[0] = Some([0.5, 0.5]);
    let shapes = marks(&layout, &live, &DARK);
    assert_eq!(shapes.len(), 1);
    let [x, _, width, _] = shapes[0].rect();
    assert_eq!(width, DARK.faces.contour.dot);
    let centre = layout.at(0.5, 0.5);
    assert!((x + width * 0.5 - centre.x).abs() < 1e-3);
    assert_eq!(shapes[0].fill(), kudelma_ui::paint::packed(DARK.faces.now));
}

/// Each playing voice has its own dot, in voice order, and an idle voice
/// has none (module-faces.md, One voice).
#[test]
fn each_playing_voice_has_a_dot() {
    let layout = layout();
    let mut live = ContourLive {
        every_voice: true,
        ..ContourLive::default()
    };
    live.dots[0] = Some([0.1, 0.9]);
    live.dots[2] = Some([0.6, 0.5]);
    let shapes = marks(&layout, &live, &DARK);
    assert_eq!(shapes.len(), 2);
    let centre = |shape: &Shape| {
        let [x, y, w, h] = shape.rect();
        (x + w * 0.5, y + h * 0.5)
    };
    let first = layout.at(0.1, 0.9);
    let (x, y) = centre(&shapes[0]);
    assert!((x - first.x).abs() < 1e-3 && (y - first.y).abs() < 1e-3);
    let third = layout.at(0.6, 0.5);
    let (x, _) = centre(&shapes[1]);
    assert!((x - third.x).abs() < 1e-3);
}

/// The corner says "+N" past the dots when every voice is shown, and
/// "voice 1" only for a module that publishes one voice and plays more.
#[test]
fn the_corner_says_plus_n_or_voice_1() {
    let mut live = ContourLive {
        every_voice: true,
        ..ContourLive::default()
    };
    live.dots = [Some([0.5, 0.5]); CONTOUR_DOTS];
    assert_eq!(corner_words(&live, 8), None);
    live.more = 4;
    assert_eq!(corner_words(&live, 12).as_deref(), Some("+4"));
    let mut one = ContourLive::default();
    one.dots[0] = Some([0.5, 0.5]);
    assert_eq!(corner_words(&one, 4).as_deref(), Some("voice 1"));
    assert_eq!(corner_words(&one, 1), None);
    assert_eq!(corner_words(&ContourLive::default(), 4), None);
}

/// The corner words stand in the middle of the title band, clear of a
/// 6-unit control at each end of it (module-faces.md, The contour form,
/// The dots).
#[test]
fn the_corner_words_stand_between_the_band_controls() {
    let grid = kudelma_style::tile::GRID;
    let view = FaceView {
        archetype: Archetype::Contour { band: 2 },
        width: 21,
        height: 9,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    let area = Rect::new(Point::new(0.0, 0.0), Size::new(21.0 * grid, 9.0 * grid));
    let layout = FaceLayout::new(area, &view);
    let at = words_place(&layout);
    assert_eq!(at.y, grid, "the middle of a 2-unit band");
    assert!(at.y < layout.plot.y, "above the plot");
    // "+16" at 14 px is far narrower than the 9 units between the controls.
    let (left, right) = (6.0 * grid, 15.0 * grid);
    assert!(at.x - 2.0 * grid > left && at.x + 2.0 * grid < right, "{at:?}");
}

/// A shape that runs past the plot's right edge is cut where it crosses
/// it, keeping its slope, with nothing past it.
#[test]
fn a_shape_past_the_edge_is_cut_at_it() {
    let cut = cut_at_edge(&[[0.0, 0.0], [0.5, 1.0], [1.5, 0.0], [2.0, 0.0]]);
    assert_eq!(cut, vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.5]]);
    let inside = [[0.0, 0.0], [1.0, 1.0]];
    assert_eq!(cut_at_edge(&inside), inside.to_vec());
}

/// A handle at full level sits at least `band_clear` below the controls in
/// a 2-unit title band, which are as tall as a button and inset from the
/// well's top by `space.row`
/// (module-faces.md, The contour form).
#[test]
fn a_full_level_handle_clears_the_band_controls() {
    let grid = kudelma_style::tile::GRID;
    let view = FaceView {
        archetype: Archetype::Contour { band: 2 },
        width: 21,
        height: 9,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    let area = Rect::new(Point::new(0.0, 0.0), Size::new(21.0 * grid, 9.0 * grid));
    let layout = FaceLayout::new(area, &view);
    let top = layout
        .handle_rect(crate::face::HandlePlace {
            x: 0.0,
            y: 1.0,
            shown: true,
            lifted: false,
        })
        .y;
    let controls_bottom = DARK.chrome.space.row + DARK.canvas.controls.button_height;
    assert!(
        top - controls_bottom >= DARK.faces.band_clear - 0.01,
        "{top} under {controls_bottom}"
    );
}
