use super::*;
use crate::dynamics::DYNAMICS;

/// Every parameter at its default, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut params: Vec<f32> = DYNAMICS.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in changes {
        params[index] = value;
    }
    params
}

/// Below the threshold and its knee the curve is the diagonal; above, it
/// rises 1 dB for every `ratio` dB in.
#[test]
fn compress_follows_the_diagonal_then_the_ratio() {
    let p = params(&[
        (Dynamics::KNEE, 0.0),
        (Dynamics::THRESHOLD, -20.0),
        (Dynamics::RATIO, 4.0),
    ]);
    assert!((transfer_curve(&p, -40.0) + 40.0).abs() < 1e-4);
    assert!((transfer_curve(&p, 0.0) + 15.0).abs() < 1e-4);
}

/// Threshold stands on the knee; Ratio on the slope, halfway between the
/// threshold and 0 dB in Compress, and halfway between -60 dB and the
/// threshold in Expand, on the curve.
#[test]
fn the_handles_stand_on_the_curve() {
    let p = params(&[(Dynamics::THRESHOLD, -20.0), (Dynamics::RATIO, 4.0)]);
    let [x, y] = handle_places(&p, 0);
    assert_eq!(x, -20.0);
    assert_eq!(y, transfer_curve(&p, -20.0));
    assert_eq!(handle_places(&p, 1)[0], -10.0);
    let expand = params(&[(Dynamics::MODE, 2.0), (Dynamics::THRESHOLD, -20.0)]);
    let [x, y] = handle_places(&expand, 1);
    assert_eq!(x, -40.0);
    assert_eq!(y, transfer_curve(&expand, -40.0));
}

/// A larger ratio puts Ratio's handle lower in Expand, and in Compress with
/// Manual make-up; with Auto make-up in Compress it puts it higher, since
/// the curve then pivots on 0 dB. So no one direction is right, and the app
/// takes it at each press.
#[test]
fn which_way_ratio_moves_depends_on_the_make_up() {
    let at = |changes: &[(usize, f32)], ratio: f32| {
        let mut p = params(changes);
        p[Dynamics::RATIO] = ratio;
        handle_places(&p, 1)[1]
    };
    for mode in [0.0, 2.0] {
        let manual = [(Dynamics::MODE, mode), (Dynamics::MAKEUP, 0.0)];
        assert!(at(&manual, 3.0) < at(&manual, 2.0), "mode {mode}");
    }
    let auto = [(Dynamics::MODE, 0.0), (Dynamics::MAKEUP, 1.0)];
    assert!(at(&auto, 3.0) > at(&auto, 2.0));
}

/// Auto make-up lifts the curve so a 0 dB input comes out at 0 dB (rule 17).
#[test]
fn auto_make_up_lifts_the_curve() {
    let p = params(&[
        (Dynamics::MAKEUP, 1.0),
        (Dynamics::THRESHOLD, -20.0),
        (Dynamics::RATIO, 4.0),
    ]);
    assert!(transfer_curve(&p, 0.0).abs() < 1e-4);
}
