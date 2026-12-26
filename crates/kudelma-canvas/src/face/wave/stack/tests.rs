//! Tests of a table's waves on a waveform face.

use super::*;
use kudelma_style::measure::contrast_ratio;

/// The first wave stands in front, at the bottom right, and the last at the
/// back, at the top left, and both are whole inside the plot at a level
/// of 1 (module-faces.md, A table's waves).
#[test]
fn the_waves_rise_from_the_bottom_right_to_the_top_left() {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let (first, last) = (point(0.0, 1.0, -1.0), point(1.0, 0.0, 1.0));
    assert!(near(last[0], DARK.faces.stack.left) && near(last[1], 1.0), "{last:?}");
    assert!(near(first[0], 1.0) && near(first[1], 0.0), "{first:?}");
    let steps: Vec<[f32; 2]> = (0..8).map(|k| point(k as f32 / 7.0, 0.0, 0.0)).collect();
    assert!(steps.windows(2).all(|w| w[1][0] < w[0][0] && w[1][1] > w[0][1]));
}

/// The handle is level with the middle of the wave it picks, at every place.
#[test]
fn the_handle_is_level_with_its_wave() {
    for place in [0.0, 0.37, 1.0] {
        assert_eq!(handle(place).y, point(place, 0.5, 0.0)[1]);
        assert_eq!(handle(place).x, 0.0);
    }
}

/// Every wave is a mark, so each keeps 3:1 against the well, in front and at
/// the back (visual-system.md, The floors).
#[test]
fn every_wave_is_a_mark_on_the_well() {
    for step in 0..8 {
        let ratio = contrast_ratio(DARK.stack_wave(step as f32 / 7.0), DARK.surfaces.face_well);
        assert!(ratio >= kudelma_style::floors::MARK_CONTRAST, "{step}: {ratio}");
    }
}

/// A nearer wave hides the part of a farther one that lies under it, cut where
/// the two cross; the part over it, and the part beside it, stay.
#[test]
fn a_nearer_wave_hides_what_lies_under_it() {
    let far = [[0.0, 0.2], [0.5, 0.2], [1.0, 0.6]];
    let near = [[0.25, 0.4], [1.0, 0.4]];
    assert_eq!(seen(&far, &[]), [far.to_vec()], "nothing in front");
    let runs = seen(&far, &[&near]);
    let (first, last) = (&runs[0], runs.last().unwrap());
    assert_eq!(first[0], [0.0, 0.2], "beside it");
    let [x, y] = last[0];
    assert!((x - 0.75).abs() < 1e-5 && (y - 0.4).abs() < 1e-5, "{x} {y}");
    assert_eq!(*last.last().unwrap(), [1.0, 0.6], "over it");
    let high = [[0.0, 0.9], [1.0, 0.9]];
    assert!(seen(&far, &[&near, &high]).is_empty(), "all of it");
}

/// Both words stand in the row under the plot, so no wave crosses the
/// table's name, however many waves there are (module-faces.md, A table's
/// waves).
#[test]
fn the_words_stand_under_the_waves() {
    let layout = FaceLayout::curve(Rect::new(Point::ORIGIN, Size::new(220.0, 140.0)), 1);
    let [words, name] = words_at(&layout).expect("a row of words");
    let foot = layout.plot.y + layout.plot.height;
    assert!(words.y > foot && name.y > foot, "{words:?} {name:?}");
    assert!(words.x < name.x && name.x <= layout.area.x + layout.area.width);
}
