//! Tests of the Drive's face.

use super::*;
use crate::distort::drive::DRIVE;

/// In every mode the handle stands on the curve, and more drive never
/// moves it down.
#[test]
fn the_handle_rises_with_drive_on_the_curve() {
    let FaceDraw::Transfer(draw) = FACE.draws else {
        panic!("a transfer face");
    };
    let mut params: Vec<f32> = DRIVE.params.iter().map(|spec| spec.default).collect();
    for mode in 0..DRIVE_MODES.len() {
        params[Drive::MODE] = mode as f32;
        let mut last = -1.0;
        for step in 0..=20 {
            params[Drive::DRIVE] = step as f32 / 20.0;
            let [x, y] = (draw.places)(&params, 0);
            assert_eq!(y, curve(&params, x), "mode {mode}, step {step}");
            assert!(y >= last - 1e-6, "mode {mode}, step {step}: {y} under {last}");
            last = y;
        }
    }
}

/// The words name the drive in the mode's own dB, and the mode.
#[test]
fn the_words_name_the_drive_and_the_mode() {
    let params: Vec<f32> = DRIVE.params.iter().map(|spec| spec.default).collect();
    let knob = |index: usize| {
        DRIVE
            .spec_at(index, &params)
            .map(|spec| spec.value_text(params[index]))
            .unwrap_or_default()
    };
    assert_eq!(words(&params, &knob), ["Drive +12 dB", "Overdrive"]);
}
