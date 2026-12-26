//! Tests of the LFO's waveform face: what it draws from the parameters and
//! where its handles stand (module-faces.md, The Waveform face).

use super::{LFO, Lfo, elapsed_text, lfo_cycle, lfo_handle, lfo_start, place_text};
use kudelma_core::{Builtin, PanelRead, SlotData};

/// The LFO's parameters at their defaults.
fn defaults() -> Vec<f32> {
    LFO.params.iter().map(|p| p.default).collect()
}

/// The face draws what Out sends: a sine from -1 to 1 at the defaults, and
/// Amount 0.5 with Offset 0.5 from 0 to 1, in the real range, unclamped.
#[test]
fn the_cycle_is_what_out_sends() {
    let mut params = defaults();
    assert!((lfo_cycle(&params, &[], 0.25) - 1.0).abs() < 1e-6);
    assert!((lfo_cycle(&params, &[], 0.75) + 1.0).abs() < 1e-6);
    params[Lfo::AMOUNT] = 0.5;
    params[Lfo::OFFSET] = 0.5;
    assert!((lfo_cycle(&params, &[], 0.25) - 1.0).abs() < 1e-6);
    assert!(lfo_cycle(&params, &[], 0.75).abs() < 1e-6);
    params[Lfo::OFFSET] = 1.0;
    assert!((lfo_cycle(&params, &[], 0.25) - 1.5).abs() < 1e-6);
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
    assert!((lfo_cycle(&params, &[], x) - 1.0).abs() < 1e-3);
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

/// The Wavetable shape is drawn from its table at Position, with Amount and
/// Offset, in every rate mode, so nothing waits for a slow cycle.
#[test]
fn the_wavetable_shape_draws_its_table() {
    let mut params = defaults();
    params[Lfo::SHAPE] = 5.0;
    params[Lfo::AMOUNT] = 0.5;
    params[Lfo::OFFSET] = 0.3;
    for mode in [0.0, 1.0, 2.0] {
        params[Lfo::RATE_MODE] = mode;
        params[Lfo::POSITION] = 0.0;
        // Basic starts at a sine and ends at a square.
        let basic = [SlotData::Builtin(Builtin::Basic)];
        assert!((lfo_cycle(&params, &basic, 0.25) - 0.8).abs() < 1e-3);
        assert!((lfo_cycle(&params, &basic, 0.125) - 0.3 - 0.5 * 0.5f32.sqrt()).abs() < 1e-3);
        params[Lfo::POSITION] = 1.0;
        let square = lfo_cycle(&params, &basic, 0.125);
        assert!(square > 0.7, "{square}");
        // The Harmonics table differs from Basic at the same settings.
        let harmonics = [SlotData::Builtin(Builtin::Harmonics)];
        assert!((lfo_cycle(&params, &harmonics, 0.125) - square).abs() > 0.1);
    }
}

/// Between two frames the picture mixes them, and Skew bends the table as it
/// bends the other shapes.
#[test]
fn position_mixes_and_skew_bends_the_table() {
    let mut params = defaults();
    params[Lfo::SHAPE] = 5.0;
    let at = |params: &[f32], t| lfo_cycle(params, &[], t);
    let sine = at(&params, 0.125);
    params[Lfo::POSITION] = 1.0 / 3.0;
    let triangle = at(&params, 0.125);
    params[Lfo::POSITION] = 1.0 / 6.0;
    assert!((at(&params, 0.125) - (sine + triangle) * 0.5).abs() < 1e-4);
    params[Lfo::POSITION] = 0.0;
    params[Lfo::SKEW] = 0.5;
    let [x, _] = lfo_handle(&params, 2);
    assert!(at(&params, x).abs() < 1e-2, "the half-way point stands at the handle");
}

/// The face says how far into its wave the LFO is in Time only, and that a
/// cable in Phase sets the place while it does.
#[test]
fn time_says_how_far_in_it_is() {
    let mut params = defaults();
    let text = |params: &[f32], phase: f32, inputs_cabled| {
        let mut displays = [0.0; 2];
        displays[Lfo::PHASE_NOW] = phase;
        place_text(&PanelRead {
            displays: &displays,
            params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled,
            data: &[],
            link: None,
        })
    };
    params[Lfo::TIME] = 10_800.0;
    assert_eq!(text(&params, 0.401, 0), "", "Hertz");
    params[Lfo::RATE_MODE] = 1.0;
    assert_eq!(text(&params, 0.401, 0), "1 h 12 min into 3 h");
    assert_eq!(text(&params, 0.0, 0), "0 s into 3 h");
    assert_eq!(text(&params, 0.401, 1 << Lfo::PHASE_IN), "Place from the Phase input");
    params[Lfo::RATE_MODE] = 2.0;
    assert_eq!(text(&params, 0.401, 0), "", "Notes");
    assert_eq!(text(&params, 0.401, 1 << Lfo::PHASE_IN), "", "Notes, with a cable");
}

/// A time gone by is rounded down, in seconds below an hour, in minutes
/// below a day, and in hours from there, so the words change at most once a
/// second.
#[test]
fn the_time_gone_by_is_rounded_down() {
    let cases = [
        (0.9, "0 s"),
        (59.99, "59 s"),
        (90.7, "1 min 30 s"),
        (3_599.9, "59 min 59 s"),
        (3_659.0, "1 h"),
        (86_399.0, "23 h 59 min"),
        (106_000.0, "1 d 5 h"),
    ];
    for (seconds, text) in cases {
        assert_eq!(elapsed_text(seconds), text);
    }
}

/// A ramp is drawn from its jump: one whole rise across the face, from -1
/// at the left to 1 at the right, and Skew's handle at its zero crossing in
/// the middle, apart from Offset's at the left edge.
#[test]
fn a_ramp_is_drawn_from_its_jump() {
    let mut params = defaults();
    params[Lfo::SHAPE] = 2.0;
    assert_eq!(lfo_start(&params), 0.5);
    assert!((lfo_cycle(&params, &[], 0.0) + 1.0).abs() < 1e-3);
    assert!(lfo_cycle(&params, &[], 0.5).abs() < 1e-3);
    assert!((lfo_cycle(&params, &[], 1.0) - 1.0).abs() < 1e-3);
    let [x, y] = lfo_handle(&params, 2);
    assert!((x - 0.5).abs() < 1e-6 && y.abs() < 1e-6, "{x} {y}");
    // Positive Skew moves the crossing later, to the right.
    params[Lfo::SKEW] = 0.4;
    let [x, _] = lfo_handle(&params, 2);
    assert!((x - 0.7).abs() < 1e-3, "{x}");
    assert!(lfo_cycle(&params, &[], x).abs() < 1e-3);
    params[Lfo::SHAPE] = 3.0;
    assert!(
        (lfo_cycle(&params, &[], 0.0) - 1.0).abs() < 1e-3,
        "a falling ramp falls"
    );
    params[Lfo::SHAPE] = 0.0;
    assert_eq!(lfo_start(&params), 0.0);
}
