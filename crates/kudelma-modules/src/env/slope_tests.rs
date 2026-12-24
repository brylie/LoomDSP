use super::slope::{SLOPE, Slope};
use kudelma_core::testing::run;
use kudelma_core::{Module, ModuleConfig, ModuleRole};

const RATE: f32 = 48_000.0;

/// A Slope Detector with these parameters, as the `Controller` starts one.
fn slope(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = SLOPE.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// The four outputs for `input`: rising, falling, still, and slope.
fn process(m: &mut dyn Module, input: &[f32]) -> [Vec<f32>; 4] {
    let n = input.len();
    let (mut rising, mut falling, mut still, mut slope) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    run(
        m,
        RATE,
        &[input],
        &[true],
        &mut [&mut rising, &mut falling, &mut still, &mut slope],
        &[],
    );
    [rising, falling, still, slope]
}

/// A ramp of `per_second` units per second, `n` frames long, from `start`.
fn ramp(start: f32, per_second: f32, n: usize) -> Vec<f32> {
    (0..n).map(|i| start + per_second * i as f32 / RATE).collect()
}

/// A ramp up opens `rising`, a ramp down opens `falling`, and a held value
/// goes back to `still` (spec).
#[test]
fn a_ramp_up_is_rising_and_down_is_falling() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.0)]);
    let [rising, falling, still, _] = process(m.as_mut(), &ramp(0.0, 10.0, 100));
    assert_eq!(rising[99], 1.0);
    assert_eq!(falling[99], 0.0);
    assert_eq!(still[99], 0.0);
    let [rising, falling, _, _] = process(m.as_mut(), &ramp(0.02, -10.0, 100));
    assert_eq!(falling[99], 1.0);
    assert_eq!(rising[99], 0.0);
    let [_, _, still, _] = process(m.as_mut(), &[0.5; 10]);
    assert_eq!(still[9], 1.0);
}

/// On every frame of a wandering signal, exactly one gate is high (spec).
#[test]
fn exactly_one_gate_is_high() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.001)]);
    let input: Vec<f32> = (0..4_800)
        .map(|i| (i as f32 * 0.003).sin() * 0.5 + (i as f32 * 0.051).sin() * 0.01)
        .collect();
    let [rising, falling, still, _] = process(m.as_mut(), &input);
    let mut seen = [false; 3];
    for i in 0..input.len() {
        assert_eq!(rising[i] + falling[i] + still[i], 1.0, "frame {i}");
        for (k, gate) in [&rising, &falling, &still].iter().enumerate() {
            seen[k] |= gate[i] == 1.0;
        }
    }
    assert_eq!(seen, [true; 3], "the signal reaches all three ways");
}

/// A slope between half the threshold and the threshold keeps the gate as it
/// was, so a slope that wobbles around the threshold does not chatter (spec).
#[test]
fn hysteresis_stops_chatter_near_threshold() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.0), (Slope::THRESHOLD, 1.0)]);
    // Above the threshold: rising.
    let [rising, ..] = process(m.as_mut(), &ramp(0.0, 1.5, 10));
    assert_eq!(rising[9], 1.0);
    // Down to 0.6 per second, above half: still rising.
    let start = 1.5 * 9.0 / RATE;
    let [rising, ..] = process(m.as_mut(), &ramp(start + 0.6 / RATE, 0.6, 10));
    assert!(rising.iter().all(|&g| g == 1.0), "{rising:?}");
    // From still, 0.9 per second, below the threshold, stays still.
    let mut m = slope(&[(Slope::SMOOTHING, 0.0), (Slope::THRESHOLD, 1.0)]);
    let [rising, _, still, _] = process(m.as_mut(), &ramp(0.0, 0.9, 10));
    assert!(rising.iter().all(|&g| g == 0.0) && still.iter().all(|&g| g == 1.0));
}

/// The first frame has no sample before it: still, with a slope of 0, even
/// when the input starts far from 0. A reset does the same (spec).
#[test]
fn the_first_frame_is_still() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.0)]);
    let [rising, _, still, value] = process(m.as_mut(), &[5.0, 5.0]);
    assert_eq!((rising[0], still[0], value[0]), (0.0, 1.0, 0.0));
    assert_eq!(value[1], 0.0);
    m.reset();
    let [rising, _, still, value] = process(m.as_mut(), &[-3.0]);
    assert_eq!((rising[0], still[0], value[0]), (0.0, 1.0, 0.0));
}

/// The `slope` output is in units per second: a ramp of 2 per second reads 2
/// with no smoothing, and settles at 2 with smoothing (spec).
#[test]
fn slope_is_units_per_second() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.0)]);
    let [.., value] = process(m.as_mut(), &ramp(0.0, 2.0, 10));
    assert!((value[9] - 2.0).abs() < 1e-3, "{}", value[9]);
    let mut m = slope(&[(Slope::SMOOTHING, 0.01)]);
    let [.., value] = process(m.as_mut(), &ramp(0.0, 2.0, 9_600));
    assert!((value[9_599] - 2.0).abs() < 1e-2, "{}", value[9_599]);
    // After one time constant the smoothed slope is about 63% of the way.
    assert!((value[480] / 2.0 - 0.632).abs() < 0.02, "{}", value[480]);
}

/// An input that is not finite holds the slope and the gates (spec).
#[test]
fn a_non_finite_input_holds() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.0)]);
    let mut input = ramp(0.0, 10.0, 10);
    input.extend([f32::NAN, f32::INFINITY, f32::NEG_INFINITY]);
    let [rising, _, _, value] = process(m.as_mut(), &input);
    for i in 10..13 {
        assert_eq!(rising[i], 1.0);
        assert_eq!(value[i], value[9]);
    }
}

/// A step so large that its slope overflows holds at the largest finite slope
/// (ADR-0037), and the gates follow it.
#[test]
fn an_overflowing_step_holds() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.0)]);
    let [rising, falling, _, value] = process(m.as_mut(), &[0.0, f32::MAX, 0.0]);
    assert_eq!((value[1], rising[1]), (f32::MAX, 1.0));
    assert_eq!((value[2], falling[2]), (-f32::MAX, 1.0));
}

/// At smoothing 0, a step whose difference overflows from a slope already
/// huge never makes NaN: the slope stays finite on every frame, and the gates
/// come back to still.
#[test]
fn no_smoothing_never_makes_nan() {
    let mut m = slope(&[(Slope::SMOOTHING, 0.0)]);
    let [_, _, still, value] = process(m.as_mut(), &[0.0, 3e33, -3e33, 0.0, 0.0, 0.0]);
    assert!(value.iter().all(|v| v.is_finite()), "{value:?}");
    assert_eq!(still[5], 1.0);
    assert_eq!(value[5], 0.0);
}

/// After one step whose slope overflows, held at the largest finite value
/// (ADR-0037), a steady input brings the slope back through Smoothing: it
/// falls every frame, and is below half the threshold, with `still` high, by
/// the frames that many time constants take. From `f32::MAX` to 0.05 is
/// ln(f32::MAX / 0.05), about 92 time constants; two more are the margin.
/// With Smoothing at 0 it is back on the next frame.
#[test]
fn an_overflowing_slope_comes_back() {
    let smoothing = 0.01;
    let mut m = slope(&[(Slope::SMOOTHING, smoothing)]);
    let [.., value] = process(m.as_mut(), &[0.0, f32::MAX]);
    let first = f32::MAX * (1.0 - (-1.0 / (smoothing * RATE)).exp());
    assert!((value[1] / first - 1.0).abs() < 1e-4, "{} != {first}", value[1]);
    // ln(MAX / 0.05), split so the division does not overflow to infinity.
    let constants = f32::MAX.ln() - 0.05_f32.ln() + 2.0;
    let bound = (constants * smoothing * RATE).ceil() as usize;
    let mut last = value[1];
    let mut frames = 0;
    while frames < bound {
        let [_, _, still, value] = process(m.as_mut(), &[f32::MAX; 4_096]);
        for v in value {
            assert!(v.is_finite() && v >= 0.0);
            assert!(
                v < last || v == 0.0 || last < 1e-30,
                "falls every frame: {v} after {last}"
            );
            last = v;
        }
        frames += 4_096;
        if frames >= bound {
            assert!(last < 0.05, "{last} after {frames} frames");
            assert_eq!(still[4_095], 1.0);
        }
    }
    let mut m = slope(&[(Slope::SMOOTHING, 0.0)]);
    let [_, _, still, value] = process(m.as_mut(), &[0.0, f32::MAX, f32::MAX]);
    assert_eq!((value[1], value[2], still[2]), (f32::MAX, 0.0, 1.0));
}
