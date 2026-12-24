//! Compare's modes (p1-modules.md, Compare): Equal's band, Window's
//! half-width, and the crossings of Rises and Falls.

use super::*;
use kudelma_core::testing::run;

/// Compare's output for each frame of `a` against `b`, from a new module
/// in `mode` with the given hysteresis and width.
fn compare(mode: u8, hysteresis: f32, width: f32, a: &[f32], b: &[f32]) -> Vec<f32> {
    let mut module = Compare::new();
    module.set_param(Compare::MODE, f32::from(mode));
    module.set_param(Compare::HYSTERESIS, hysteresis);
    module.set_param(Compare::WIDTH, width);
    let mut out = vec![0.0; a.len()];
    run(&mut module, 48_000.0, &[a, b], &[true, true], &mut [&mut out], &[]);
    out
}

/// The frames where `out` is high.
fn high_frames(out: &[f32]) -> Vec<usize> {
    out.iter()
        .enumerate()
        .filter(|(_, v)| **v == 1.0)
        .map(|(i, _)| i)
        .collect()
}

/// A ramp from `from` to `to` over `frames`, with a small square wobble on
/// top, so it crosses any level between its ends many times in a row.
fn noisy_ramp(from: f32, to: f32, frames: usize, noise: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let wobble = if i % 2 == 0 { noise } else { -noise };
            from + (to - from) * i as f32 / frames as f32 + wobble
        })
        .collect()
}

/// A Counter's step read back as a phase is rounded up, a hair above the
/// value typed into a knob; Equal still calls the two equal.
#[test]
fn equal_holds_a_counters_step_equal_to_a_typed_value() {
    let step = kudelma_dsp::phase::fraction(7, 10);
    assert_ne!(step, 0.7, "the test needs the rounded-up step");
    let out = compare(Compare::EQUAL_MODE, 0.0, 0.1, &[step; 4], &[0.7; 4]);
    assert_eq!(out, [1.0; 4]);
    // One cent of pitch away is not equal.
    let cent = 0.1 / 1200.0;
    let out = compare(Compare::EQUAL_MODE, 0.0, 0.1, &[0.7 + cent; 4], &[0.7; 4]);
    assert_eq!(out, [0.0; 4]);
}

/// Window is high while A is within the half-width of B, on both sides,
/// and low just outside it.
#[test]
fn window_is_b_plus_or_minus_the_width() {
    let a = [0.29, 0.31, 0.5, 0.69, 0.71];
    let out = compare(Compare::WINDOW_MODE, 0.0, 0.2, &a, &[0.5; 5]);
    assert_eq!(out, [0.0, 1.0, 1.0, 1.0, 0.0]);
}

/// A width below Equal's band counts as the band, so a window is never
/// narrower than Equal.
#[test]
fn the_narrowest_window_is_equals_band() {
    let a = [0.5 + EQUAL_BAND * 0.5; 3];
    let out = compare(Compare::WINDOW_MODE, 0.0, 0.0, &a, &[0.5; 3]);
    assert_eq!(out, [1.0; 3]);
}

/// Once high, Window and Equal hold until A is a hysteresis further out.
#[test]
fn hysteresis_widens_the_window_once_it_is_high() {
    // Inside, then 0.05 past the edge (held by a 0.1 hysteresis), then 0.15
    // past it (out), then 0.05 past it again (still out: it must come back
    // inside the window itself).
    let a = [0.5, 0.75, 0.85, 0.75, 0.6];
    let out = compare(Compare::WINDOW_MODE, 0.1, 0.2, &a, &[0.5; 5]);
    assert_eq!(out, [1.0, 1.0, 0.0, 0.0, 1.0]);
}

/// A noisy ramp up through B gives one Rises pulse, on the first frame A is
/// above B, and a ramp down gives one Falls pulse, on the first frame A is
/// below B: both fire at B, never at B minus the hysteresis.
#[test]
fn rises_and_falls_fire_once_per_noisy_crossing_at_b() {
    let up = noisy_ramp(0.0, 1.0, 400, 0.02);
    let out = compare(Compare::RISES_MODE, 0.1, 0.1, &up, &[0.5; 400]);
    let first_above = up.iter().position(|&v| v > 0.5).unwrap();
    assert_eq!(high_frames(&out), [first_above]);

    let down = noisy_ramp(1.0, 0.0, 400, 0.02);
    let out = compare(Compare::LAST_MODE, 0.1, 0.1, &down, &[0.5; 400]);
    let first_below = down.iter().position(|&v| v < 0.5).unwrap();
    assert_eq!(high_frames(&out), [first_below]);
}

/// Without hysteresis, the same noisy ramp chatters: each wobble across B
/// is a crossing. This is what the band is for.
#[test]
fn without_hysteresis_a_noisy_crossing_fires_many_times() {
    let up = noisy_ramp(0.0, 1.0, 400, 0.02);
    let out = compare(Compare::RISES_MODE, 0.0, 0.1, &up, &[0.5; 400]);
    assert!(high_frames(&out).len() > 1);
}

/// A Compare that starts while A is already above B fires nothing in
/// Rises, and one already below B fires nothing in Falls: the first frame
/// after a reset only sets the tests. The same holds after a reset.
#[test]
fn the_first_frame_after_a_reset_fires_nothing() {
    let mut module = Compare::new();
    module.set_param(Compare::MODE, f32::from(Compare::RISES_MODE));
    assert!(!module.step(Compare::RISES_MODE, 1.0, 0.0, 0.0, 0.1));
    assert!(!module.step(Compare::RISES_MODE, 1.0, 0.0, 0.0, 0.1));
    module.reset();
    assert!(!module.step(Compare::RISES_MODE, 1.0, 0.0, 0.0, 0.1));
    module.reset();
    assert!(!module.step(Compare::LAST_MODE, -1.0, 0.0, 0.0, 0.1));
}

/// With steady inputs, switching through every mode on every frame fires no
/// pulse: each test is kept in every mode, so a switch is never an edge.
#[test]
fn a_mode_switch_with_steady_inputs_fires_nothing() {
    for (a, b) in [(1.0, 0.0), (-1.0, 0.0), (0.5, 0.5)] {
        let mut module = Compare::new();
        for frame in 0..60 {
            let mode = (frame % 6) as u8;
            let out = module.step(mode, a, b, 0.0, 0.1);
            if mode >= Compare::RISES_MODE {
                assert!(!out, "a {a}, b {b}: mode {mode} fired on frame {frame}");
            }
        }
    }
}

/// Above and Below keep the existing rules: equal values are low in both.
#[test]
fn equal_values_are_low_above_and_below() {
    assert_eq!(compare(Compare::ABOVE_MODE, 0.0, 0.1, &[0.5], &[0.5]), [0.0]);
    assert_eq!(compare(Compare::BELOW_MODE, 0.0, 0.1, &[0.5], &[0.5]), [0.0]);
}

/// A stored mode past the list is held at its last choice.
#[test]
fn a_mode_past_the_list_is_falls() {
    let mut module = Compare::new();
    module.set_param(Compare::MODE, 9.0);
    assert_eq!(module.mode, Compare::LAST_MODE);
}

/// Each mode constant names the choice the descriptor gives it, so the
/// code's modes and the list the player picks from cannot drift apart.
#[test]
fn the_mode_constants_name_their_choices() {
    let choices = COMPARE.params[Compare::MODE].options.choices;
    let constants = [
        (Compare::ABOVE_MODE, "Above"),
        (Compare::BELOW_MODE, "Below"),
        (Compare::EQUAL_MODE, "Equal"),
        (Compare::WINDOW_MODE, "Window"),
        (Compare::RISES_MODE, "Rises"),
        (Compare::LAST_MODE, "Falls"),
    ];
    assert_eq!(choices.len(), constants.len());
    for (mode, name) in constants {
        assert_eq!(choices[usize::from(mode)], name);
    }
}
