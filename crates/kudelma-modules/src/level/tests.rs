use super::*;
use crate::math;
use kudelma_core::testing::run;

/// Runs one block with a fixed input and level and returns the last sample.
fn amp(response: f32, level: Option<f32>) -> f32 {
    let mut module = Amp {
        gain: Smoothed::new(1.0, 48_000.0, 0.005),
        exponential: false,
    };
    module.set_param(1, response);
    let input = [0.8_f32; 8];
    // With no cable the engine fills `level` with its port default.
    let PortDefault::Value(unplugged) = AMP.inputs[1].default else {
        panic!("a fixed default");
    };
    let levels = [level.unwrap_or(unplugged); 8];
    let mut out = [0.0_f32; 8];
    run(
        &mut module,
        48_000.0,
        &[&input, &levels],
        &[true, level.is_some()],
        &mut [&mut out],
        &[],
    );
    out[7]
}

/// Level 0.5 halves the input in linear mode.
#[test]
fn linear_halves() {
    assert!((amp(0.0, Some(0.5)) - 0.4).abs() < 1e-6);
}

/// Level 0.5 is -30 dB in exponential mode.
#[test]
fn exponential_minus_30_db() {
    let db = 20.0 * (amp(1.0, Some(0.5)) / 0.8).log10();
    assert!((db + 30.0).abs() < 1e-3, "{db}");
    assert!((amp(1.0, Some(1.0)) - 0.8).abs() < 1e-6);
}

/// Level 0 and negative levels give silence in both modes.
#[test]
fn zero_and_negative_levels_are_silent() {
    for response in [0.0, 1.0] {
        assert_eq!(amp(response, Some(0.0)), 0.0);
        assert_eq!(amp(response, Some(-0.5)), 0.0);
    }
}

/// With no cable on `level`, it reads its default of 1, so only the gain
/// acts.
#[test]
fn unconnected_level_reads_one() {
    assert!((amp(0.0, None) - 0.8).abs() < 1e-6);
    assert!((amp(1.0, None) - 0.8).abs() < 1e-6);
}

/// Above level 1 both responses are linear, so the exponential curve meets
/// the linear one at 1 and a level of 2 doubles the input in both, never
/// the 60 dB the exponential formula would give there (audit A-04).
#[test]
fn above_level_1_both_responses_are_linear() {
    for response in [0.0, 1.0] {
        assert!((amp(response, Some(2.0)) - 1.6).abs() < 1e-6, "{response}");
        assert!((amp(response, Some(1.25)) - 1.0).abs() < 1e-6, "{response}");
    }
}

/// In exponential mode the curve meets the line at level 1 with no step:
/// just above 1 the gain is the level, and a sweep across 1 never falls and
/// never jumps more than the curve's own slope allows (audit A-04).
#[test]
fn the_exponential_curve_meets_the_line_at_1_with_no_step() {
    assert!((amp(1.0, Some(1.05)) - 0.8 * 1.05).abs() < 1e-6);
    // The curve's slope at 1 is 60 dB per unit level: ln(10) * 60 / 20
    // times the gain, its steepest point below 2.
    let step = 0.005_f32;
    let slope = 0.8 * std::f32::consts::LN_10 * EXP_RANGE_DB / 20.0;
    let mut last = amp(1.0, Some(0.95));
    for i in 1..=50 {
        let level = 0.95 + step * i as f32;
        let now = amp(1.0, Some(level));
        assert!(now >= last, "falls at level {level}: {last} to {now}");
        assert!(
            now - last <= slope * step * 1.01,
            "jumps at level {level}: {last} to {now}"
        );
        last = now;
    }
}

/// Scale's ranges are the wide list with -0.01 to 0.01 in front, so the
/// two lists cannot drift apart.
#[test]
fn scales_ranges_are_the_wide_list_with_a_finer_one_first() {
    assert_eq!(SCALE_RANGES[0], ParamRange::new(-0.01, 0.01));
    assert_eq!(&SCALE_RANGES[1..], math::WIDE_RANGES);
}
