//! Tests of the LFO's waveform face: what it draws from the parameters and
//! where its handles stand (module-faces.md, The Waveform face).

use super::{LFO, Lfo, lfo_cycle, lfo_handle, lfo_start, reads_table};

/// The LFO's parameters at their defaults.
fn defaults() -> Vec<f32> {
    LFO.params.iter().map(|p| p.default).collect()
}

/// The face draws what Out sends: a sine from -1 to 1 at the defaults, and
/// Amount 0.5 with Offset 0.5 from 0 to 1, in the real range, unclamped.
#[test]
fn the_cycle_is_what_out_sends() {
    let mut params = defaults();
    assert!((lfo_cycle(&params, 0.25) - 1.0).abs() < 1e-6);
    assert!((lfo_cycle(&params, 0.75) + 1.0).abs() < 1e-6);
    params[Lfo::AMOUNT] = 0.5;
    params[Lfo::OFFSET] = 0.5;
    assert!((lfo_cycle(&params, 0.25) - 1.0).abs() < 1e-6);
    assert!(lfo_cycle(&params, 0.75).abs() < 1e-6);
    params[Lfo::OFFSET] = 1.0;
    assert!((lfo_cycle(&params, 0.25) - 1.5).abs() < 1e-6);
}

/// Skew moves the drawn peak, and the Skew handle stands on it.
#[test]
fn the_skew_handle_stands_on_the_peak() {
    let mut params = defaults();
    let [x, y] = lfo_handle(&params, 2);
    assert!((x - 0.25).abs() < 1e-6 && (y - 1.0).abs() < 1e-6);
    params[Lfo::SKEW] = 0.5;
    let [x, _] = lfo_handle(&params, 2);
    assert!((x - 0.5).abs() < 1e-3, "{x}");
    assert!((lfo_cycle(&params, x) - 1.0).abs() < 1e-3);
}

/// Offset stands on the centre line at the left, Amount on the top line at
/// the right.
#[test]
fn offset_and_amount_stand_on_their_lines() {
    let mut params = defaults();
    params[Lfo::AMOUNT] = 0.4;
    params[Lfo::OFFSET] = -0.2;
    assert_eq!(lfo_handle(&params, 0), [0.0, -0.2]);
    let [x, y] = lfo_handle(&params, 1);
    assert_eq!(x, 1.0);
    assert!((y - 0.2).abs() < 1e-6);
}

/// The Wavetable shape is captured always; until then it draws no line,
/// which a cycle of NaN says.
#[test]
fn the_wavetable_shape_is_captured() {
    let mut params = defaults();
    assert!(!reads_table(&params));
    params[Lfo::SHAPE] = 5.0;
    params[Lfo::OFFSET] = 0.3;
    assert!(reads_table(&params));
    assert!(lfo_cycle(&params, 0.25).is_nan());
}

/// A ramp is drawn from its jump: one whole rise across the face, from -1
/// at the left to 1 at the right, and Skew's handle at its zero crossing in
/// the middle, apart from Offset's at the left edge.
#[test]
fn a_ramp_is_drawn_from_its_jump() {
    let mut params = defaults();
    params[Lfo::SHAPE] = 2.0;
    assert_eq!(lfo_start(&params), 0.5);
    assert!((lfo_cycle(&params, 0.0) + 1.0).abs() < 1e-3);
    assert!(lfo_cycle(&params, 0.5).abs() < 1e-3);
    assert!((lfo_cycle(&params, 1.0) - 1.0).abs() < 1e-3);
    let [x, y] = lfo_handle(&params, 2);
    assert!((x - 0.5).abs() < 1e-6 && y.abs() < 1e-6, "{x} {y}");
    // Positive Skew moves the crossing later, to the right.
    params[Lfo::SKEW] = 0.4;
    let [x, _] = lfo_handle(&params, 2);
    assert!((x - 0.7).abs() < 1e-3, "{x}");
    assert!(lfo_cycle(&params, x).abs() < 1e-3);
    params[Lfo::SHAPE] = 3.0;
    assert!((lfo_cycle(&params, 0.0) - 1.0).abs() < 1e-3, "a falling ramp falls");
    params[Lfo::SHAPE] = 0.0;
    assert_eq!(lfo_start(&params), 0.0);
}
