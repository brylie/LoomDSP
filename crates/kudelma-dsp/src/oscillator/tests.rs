use super::*;
use crate::testing::alias_share;
use std::f32::consts::TAU;

/// A high note that aliases badly when it is naive.
const NOTE: u32 = 3_517;

/// The phase one sample before phase 0 at [`NOTE`], so the first step is the
/// note's.
const BEFORE: f32 = 1.0 - NOTE as f32 / 48_000.0;

/// The table leaves less than a millionth of a naive saw's alias power.
#[test]
fn saw_has_far_less_aliasing_than_a_naive_saw() {
    let naive = alias_share(NOTE, |t| 2.0 * t - 1.0);
    let (table, mut saw) = (SawTable::new(), Saw::new());
    saw.tick(&table, BEFORE);
    let corrected = alias_share(NOTE, |t| saw.tick(&table, t));
    assert!(corrected < naive * 1e-6, "{corrected} against {naive}");
}

/// The table leaves less than a millionth of a naive pulse's alias power.
#[test]
fn pulse_has_far_less_aliasing_than_a_naive_pulse() {
    let naive = alias_share(NOTE, |t| if t < 0.5 { 1.0 } else { -1.0 });
    let (table, mut pulse) = (SawTable::new(), Pulse::new());
    pulse.tick(&table, BEFORE, 0.5);
    let corrected = alias_share(NOTE, |t| pulse.tick(&table, t, 0.5));
    assert!(corrected < naive * 1e-6, "{corrected} against {naive}");
}

/// The correction removes at least 90% of a triangle's alias power.
#[test]
fn triangle_has_far_less_aliasing_than_a_naive_triangle() {
    let naive = alias_share(NOTE, |t| 1.0 - 4.0 * ((t + 0.25).fract() - 0.5).abs());
    let mut triangle = Triangle::new();
    let corrected = alias_share(NOTE, |t| triangle.tick(t));
    assert!(corrected < naive * 0.1, "{corrected} against {naive}");
}

/// The ramp correction only acts near a corner.
#[test]
fn corrections_are_zero_away_from_the_edge() {
    assert_eq!(poly_blamp(0.5, 0.01), 0.0);
}

/// Audio-rate changes of width, at both ends of its range, keep the pulse
/// bounded: the ripples of its two jumps add up to no more than 1.5.
#[test]
fn a_pulse_stays_bounded_with_a_moving_width() {
    let (table, mut pulse) = (SawTable::new(), Pulse::new());
    let mut most = 0.0f32;
    for i in 0..48_000 {
        let t = (i as f32 * 0.021).fract();
        let width = 0.5 + 0.49 * (i as f32 * 0.37).sin();
        most = most.max(pulse.tick(&table, t, width).abs());
    }
    assert!(most <= 1.5, "{most}");
}

/// A width that moves at audio rate moves the pulse's mean with it and
/// aliases far less than a naive pulse with the same width.
#[test]
fn a_moving_width_is_band_limited() {
    let width = |t: f32| 0.5 + 0.3 * (TAU * t).sin();
    let hz = 1_763;
    let naive = alias_share(hz, |t| if t < width(t) { 1.0 } else { -1.0 });
    let (table, mut pulse) = (SawTable::new(), Pulse::new());
    let played = alias_share(hz, |t| pulse.tick(&table, t, width(t)));
    assert!(played < naive * 0.03, "{played} against {naive}");
}

/// A phase that stops reads the plain waves at once, so a still or a stepped
/// phase can use Saw and Pulse as shapes.
#[test]
fn a_still_phase_reads_the_plain_shape() {
    let (table, mut saw, mut pulse) = (SawTable::new(), Saw::new(), Pulse::new());
    for t in [0.0, 0.1, 0.499, 0.75, 0.999] {
        saw.tick(&table, t);
        pulse.tick(&table, t, 0.3);
        assert_eq!(saw.tick(&table, t), 2.0 * t - 1.0);
        assert_eq!(pulse.tick(&table, t, 0.3), if t < 0.3 { 1.0 } else { -1.0 });
    }
}

/// The table works the same on a falling phase: a saw read backward aliases
/// as little (#543).
#[test]
fn descending_saw_has_far_less_aliasing_than_a_naive_saw() {
    let backward = |t: f32| wrap(1.0 - t);
    let naive = alias_share(NOTE, |t| 2.0 * backward(t) - 1.0);
    let (table, mut saw) = (SawTable::new(), Saw::new());
    saw.tick(&table, backward(BEFORE));
    let corrected = alias_share(NOTE, |t| saw.tick(&table, backward(t)));
    assert!(corrected < naive * 1e-6, "{corrected} against {naive}");
}

/// A descending phase reads the ramp backward. This looks only away from the
/// edge.
#[test]
fn descending_phase_reads_the_ramp_backward() {
    let (table, mut saw) = (SawTable::new(), Saw::new());
    saw.tick(&table, 0.5);
    assert!((saw.tick(&table, 0.499) - -0.002).abs() < 2e-3);
}

/// Each struct gives what its function gives for the true step. The phases are
/// exact in binary, so the step it works out is exact too.
#[test]
fn structs_match_their_functions() {
    let step = 1.0 / 64.0;
    let width = 0.25;
    let table = SawTable::new();
    let (mut saw_tick, mut pulse_tick, mut triangle_tick) = (Saw::new(), Pulse::new(), Triangle::new());
    pulse_tick.reset(width);
    for i in 0..256 {
        let t = (i % 64) as f32 * step;
        let (s, p, tri) = (
            saw_tick.tick(&table, t),
            pulse_tick.tick(&table, t, width),
            triangle_tick.tick(t),
        );
        // The first frame has no earlier phase to compare with.
        if i > 0 {
            assert_eq!(s, table.saw(t, step), "saw frame {i}");
            assert_eq!(p, table.pulse(t, width, step), "pulse frame {i}");
            assert_eq!(tri, triangle(t, step), "triangle frame {i}");
        }
    }
}

/// A jump in the phase, as from a reset. The struct reads the jump as one
/// large step, so it plays that sample with too few harmonics. The table knows
/// the true step and gets it right. This is why both layers exist.
#[test]
fn a_known_step_is_not_fooled_by_a_phase_jump() {
    let (step, t) = (0.01, 0.07);
    let table = SawTable::new();
    let mut inferred = Saw::new();
    inferred.tick(&table, 0.6);
    let ramp = 2.0 * t - 1.0;
    assert!((inferred.tick(&table, t) - ramp).abs() > 0.05);
    assert!((table.saw(t, step) - ramp).abs() < 0.03);
}

/// The sine crosses 0 going up at phase 0, peaks at a quarter, and wraps.
#[test]
fn the_sine_lines_up_with_its_phase() {
    assert_eq!(sine(0.0), 0.0);
    assert!((sine(0.25) - 1.0).abs() < 1e-6);
    assert!((sine(0.75) + 1.0).abs() < 1e-6);
    assert_eq!(sine(1.25), sine(0.25));
    assert_eq!(sine(-0.75), sine(0.25));
}

/// Every slow wave crosses 0 going up at phase 0, except the square, which
/// starts high.
#[test]
fn slow_waves_line_up() {
    let waves = [SlowWave::Sine, SlowWave::Triangle, SlowWave::RampUp];
    for wave in waves {
        assert!(wave.value(0.0).abs() < 1e-6, "{wave:?}");
        assert!(wave.value(0.01) > 0.0, "{wave:?}");
    }
    assert!(SlowWave::RampDown.value(0.0).abs() < 1e-6);
    assert!(SlowWave::RampDown.value(0.01) < 0.0);
    assert_eq!(SlowWave::Square.value(0.25), 1.0);
    assert_eq!(SlowWave::Square.value(0.75), -1.0);
}

/// `reset` returns each shape to phase 0, so the next sample is as new.
#[test]
fn reset_returns_to_the_start() {
    let (table, mut saw) = (SawTable::new(), Saw::new());
    saw.tick(&table, 0.3);
    saw.reset();
    assert_eq!(saw, Saw::new());
    let mut triangle = Triangle::new();
    triangle.tick(0.3);
    triangle.reset();
    assert_eq!(triangle, Triangle::new());
    let mut pulse = Pulse::new();
    pulse.tick(&table, 0.3, 0.5);
    pulse.reset(0.5);
    assert_eq!(pulse, Pulse::new());
}

/// A phase running backward is band limited with the size of its step, so a
/// negative step from a `Phasor` needs only its absolute value.
#[test]
fn a_backward_phase_is_band_limited_with_the_step_size() {
    let step = 0.01;
    let mut backward = Triangle::new();
    backward.tick(0.26);
    assert!((backward.tick(0.25) - triangle(0.25, step)).abs() < 1e-5);
    assert_ne!(triangle(0.25, step), triangle(0.25, -step));
}

/// Every slow wave, for the skew tests.
const SLOW_WAVES: [SlowWave; 5] = [
    SlowWave::Sine,
    SlowWave::Triangle,
    SlowWave::RampUp,
    SlowWave::RampDown,
    SlowWave::Square,
];

/// A skew of 0 gives every shape exactly as it was, bit for bit, so patches
/// saved before Skew play the same.
#[test]
fn no_skew_changes_nothing() {
    let corner = skew_corner(0.0, 0.95);
    assert_eq!(corner.to_bits(), 0.5_f64.to_bits());
    for wave in SLOW_WAVES {
        for i in 0..1000 {
            let p = f64::from(i) / 1000.0;
            assert_eq!(
                wave.skewed(p, corner).to_bits(),
                wave.value(p).to_bits(),
                "{wave:?} at {p}"
            );
        }
    }
}

/// The phase of the peak of a sine or triangle, found by search.
fn peak_place(wave: SlowWave, corner: f64) -> f64 {
    let n = 10_000;
    let at = |i: u32| f64::from(i) / f64::from(n);
    (0..n)
        .max_by(|a, b| wave.skewed(at(*a), corner).total_cmp(&wave.skewed(at(*b), corner)))
        .map_or(0.0, at)
}

/// A negative skew makes a sine and a triangle rise faster and fall slower,
/// a positive one the reverse. The trough stays at phase 0.75.
#[test]
fn skew_moves_the_peak() {
    for wave in [SlowWave::Sine, SlowWave::Triangle] {
        let (early, middle, late) = (
            peak_place(wave, skew_corner(-0.5, 0.95)),
            peak_place(wave, 0.5),
            peak_place(wave, skew_corner(0.5, 0.95)),
        );
        assert!((middle - 0.25).abs() < 1e-3, "{wave:?} {middle}");
        assert!(early < middle && middle < late, "{wave:?} {early} {middle} {late}");
        // The rise from the trough takes a quarter of the cycle at -50%.
        assert!((early - (0.75 + 0.25 - 1.0)).abs() < 1e-3, "{wave:?} {early}");
        for corner in [0.1, 0.5, 0.9] {
            assert!(
                (wave.skewed(0.75, corner) + 1.0).abs() < 1e-6,
                "{wave:?} trough at {corner}"
            );
        }
    }
}

/// At full skew a triangle is a ramp: it rises over the whole cycle at +100%
/// and falls over it at -100%, from the trough.
#[test]
fn a_fully_skewed_triangle_is_a_ramp() {
    let (up, down) = (skew_corner(1.0, 1.0), skew_corner(-1.0, 1.0));
    let mut last_up = f32::NEG_INFINITY;
    let mut last_down = f32::INFINITY;
    // Across the cycle from the trough, leaving out the steep edge at its end.
    for i in 0..990 {
        let p = (0.75 + f64::from(i) / 1000.0).fract();
        let (rising, falling) = (SlowWave::Triangle.skewed(p, up), SlowWave::Triangle.skewed(p, down));
        assert!(rising >= last_up, "rises at {p}");
        // The fall starts after the steep rise at the trough.
        assert!(i < 2 || falling <= last_down, "falls at {p}");
        (last_up, last_down) = (rising, falling);
    }
    // A straight ramp: half way through, half way up.
    assert!(SlowWave::Triangle.skewed(0.25, up).abs() < 1e-5);
}

/// A skewed square is a pulse of another width: high for the corner's share
/// of the cycle.
#[test]
fn a_skewed_square_is_a_pulse() {
    let corner = skew_corner(0.5, 0.95);
    assert_eq!(SlowWave::Square.skewed(0.74, corner), 1.0);
    assert_eq!(SlowWave::Square.skewed(0.76, corner), -1.0);
    let corner = skew_corner(-0.5, 0.95);
    assert_eq!(SlowWave::Square.skewed(0.24, corner), 1.0);
    assert_eq!(SlowWave::Square.skewed(0.26, corner), -1.0);
}

/// The limit holds the corner inside the cycle, so the shorter part keeps a
/// length, and NaN counts as no skew.
#[test]
fn the_limit_holds_the_corner() {
    assert_eq!(skew_corner(1.0, 0.95), 0.975);
    assert!((skew_corner(-1.0, 0.95) - 0.025).abs() < 1e-12);
    assert_eq!(skew_corner(-3.0, 0.5), 0.25);
    assert_eq!(skew_corner(f32::NAN, 0.95), 0.5);
    assert!(skew_corner(1.0, 2.0) < 1.0);
    assert!(skew_corner(-1.0, 2.0) > 0.0);
}

/// A skewed phase stays inside the cycle and keeps the shape continuous
/// where the cycle wraps.
#[test]
fn a_skewed_phase_stays_in_the_cycle() {
    for start in [0.0, 0.5, 0.75] {
        for corner in [0.025, 0.3, 0.7, 0.975] {
            for i in 0..=1000 {
                let p = f64::from(i) / 1000.0;
                let bent = skew_phase(p.min(1.0 - 1e-12), start, corner);
                assert!((0.0..1.0).contains(&bent), "{start} {corner} {p} -> {bent}");
            }
            assert!((skew_phase(start, start, corner) - start).abs() < 1e-12);
        }
    }
}
