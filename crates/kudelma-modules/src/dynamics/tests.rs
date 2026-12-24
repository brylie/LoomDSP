use super::*;

/// The default values, with each `(index, value)` of `set` in place.
fn params(set: &[(usize, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = DYNAMICS.params.iter().map(|p| p.default).collect();
    for &(index, value) in set {
        values[index] = value;
    }
    values
}

/// The curve's output level in dB at the right edge, a 0 dB input.
fn top_right_db(values: &[f32]) -> f32 {
    face::transfer_curve(values, 0.0).min(0.0)
}

/// The curve includes Auto make-up (spec, rule 20): at the defaults it meets
/// the top right corner, a 0 dB input giving 0 dB, where Manual stays below.
#[test]
fn the_curve_includes_auto_makeup() {
    let manual = top_right_db(&params(&[]));
    let auto = top_right_db(&params(&[(Dynamics::MAKEUP, 1.0)]));
    assert!(manual < -10.0, "Manual reaches {manual} dB");
    assert!(auto.abs() < 1e-4, "Auto make-up reaches {auto} dB");
}

/// Where the cap holds, the curve stops short of the corner by the part over
/// +24 dB: at -60 dB and 20:1 the curve takes 57 dB off, so 0 dB in is -33
/// dB out.
#[test]
fn the_curve_shows_the_cap() {
    let values = params(&[
        (Dynamics::MAKEUP, 1.0),
        (Dynamics::THRESHOLD, -60.0),
        (Dynamics::RATIO, 20.0),
        (Dynamics::KNEE, 0.0),
    ]);
    let top = top_right_db(&values);
    assert!((top - -33.0).abs() < 1e-3, "{top} dB");
}

/// Outside Compress, Auto make-up draws the same curve as Manual.
#[test]
fn the_curve_has_no_makeup_outside_compress() {
    for mode in 1..5 {
        for step in 0..=20 {
            let x = -60.0 + 3.0 * step as f32;
            let manual = face::transfer_curve(&params(&[(Dynamics::MODE, mode as f32)]), x);
            let auto = face::transfer_curve(&params(&[(Dynamics::MODE, mode as f32), (Dynamics::MAKEUP, 1.0)]), x);
            assert_eq!(manual, auto, "mode {mode} at {x}");
        }
    }
}
