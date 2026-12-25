use super::*;

/// A shape with an amount.
type Shape = fn(f32, f32) -> f32;

/// The three shapes that rise through the cycle, by name.
const RISING: [(&str, Shape); 3] = [("bend", bend), ("s-curve", s_curve), ("skew", skew)];

const AMOUNTS: [f32; 9] = [-1.0, -0.7, -0.5, -0.1, 0.0, 0.1, 0.5, 0.7, 1.0];

/// Places all through the cycle: runs of neighbouring floats, where a rounding
/// error shows as a step back, the smallest values, and the last ones before 1.
fn places() -> Vec<f32> {
    let mut places = vec![f32::MIN_POSITIVE, 1e-40, 1e-9];
    for start in 0..1_000 {
        let mut place = start as f32 / 1_000.0;
        for _ in 0..100 {
            places.push(place);
            place = place.next_up();
        }
    }
    let mut last = LAST;
    for _ in 0..1_000 {
        places.push(last);
        last = last.next_down();
    }
    places.sort_by(f32::total_cmp);
    places
}

/// Every shape starts at 0, never falls, and stays below 1, at every amount, so
/// the cycles line up and the wraps stay the same.
#[test]
fn a_rising_phase_stays_rising_and_below_one() {
    let places = places();
    for (name, shape) in RISING {
        for amount in AMOUNTS {
            assert_eq!(shape(0.0, amount), 0.0, "{name} at {amount}");
            let mut before = 0.0;
            for &p in &places {
                let x = shape(p, amount);
                assert!(x >= before, "{name} at {amount} falls at {p}");
                assert!(x < 1.0, "{name} at {amount} reaches 1 at {p}");
                before = x;
            }
        }
    }
}

/// Amount 0 gives back the phase bit for bit.
#[test]
fn amount_zero_changes_nothing() {
    for (name, shape) in RISING {
        for p in places() {
            assert_eq!(shape(p, 0.0).to_bits(), p.to_bits(), "{name} at {p}");
        }
    }
}

/// The theory: the values of the curves at a few points.
#[test]
fn the_shapes_match_their_formulas() {
    let close = |x: f32, y: f64| assert!((f64::from(x) - y).abs() < 1e-7, "{x} {y}");
    // Schlick's bias with end slope 8: the middle goes to 1/9.
    close(bend(0.5, 1.0), 1.0 / 9.0);
    close(bend(0.5, -1.0), 8.0 / 9.0);
    // Gain: half the bias of twice the phase, and turned over past the middle.
    close(s_curve(0.25, 1.0), 1.0 / 18.0);
    close(s_curve(0.5, 1.0), 0.5);
    close(s_curve(0.75, 1.0), 17.0 / 18.0);
    // Skew reaches the middle at its corner.
    close(skew(15.0 / 16.0, 1.0), 0.5);
    close(skew(1.0 / 16.0, -1.0), 0.5);
    close(skew(0.75, 4.0 / 7.0), 0.5);
}

/// A positive amount moves the middle later in Bend and Skew, and slows the ends
/// of the S-curve.
#[test]
fn a_positive_amount_is_slow_first() {
    assert!(bend(0.5, 0.3) < 0.5);
    assert!(skew(0.5, 0.3) < 0.5);
    assert!(s_curve(0.25, 0.3) < 0.25);
    assert!(s_curve(0.75, 0.3) > 0.75);
}

/// The opposite amount undoes Bend and S-curve. Skew's opposite does not, as its
/// docs do not promise: it is checked so that the claim stays honest.
#[test]
fn the_opposite_amount_undoes_bend_and_s_curve() {
    for amount in AMOUNTS {
        for i in 0..1_000 {
            let p = i as f32 / 1_000.0;
            assert!((bend(bend(p, amount), -amount) - p).abs() < 1e-5, "bend {p} {amount}");
            assert!(
                (s_curve(s_curve(p, amount), -amount) - p).abs() < 1e-5,
                "s-curve {p} {amount}"
            );
        }
    }
    assert!((skew(skew(0.8, 0.5), -0.5) - 0.8).abs() > 0.01);
}

/// No part of any shape runs more than 8 times as fast as its input, so a wrap
/// shows as a jump of over half a cycle while the input moves less than 1/16 of
/// a cycle per sample.
#[test]
fn the_slope_is_at_most_eight() {
    let step = 1.0 / 4_096.0;
    for (name, shape) in RISING {
        for amount in AMOUNTS {
            for i in 0..4_095 {
                let (a, b) = (shape(i as f32 * step, amount), shape((i + 1) as f32 * step, amount));
                assert!(b - a <= 8.0 * step + 1e-6, "{name} at {amount}, {i}");
            }
        }
    }
    for (name, shape) in RISING {
        for amount in AMOUNTS {
            // Just under 1/16 of a cycle per sample, so wraps fall at many places.
            let mut phase = 0.0f32;
            let mut before = shape(phase, amount);
            for _ in 0..2_000 {
                let next = phase + 0.0624;
                let wraps = next >= 1.0;
                phase = wrap(next);
                let x = shape(phase, amount);
                assert_eq!((x - before).abs() > 0.5, wraps, "{name} at {amount}, {phase}");
                before = x;
            }
        }
    }
}

/// Mirror goes up to just below 1 and back, and is even round the middle.
#[test]
fn mirror_goes_up_and_back() {
    assert_eq!(mirror(0.0), 0.0);
    assert_eq!(mirror(0.25), 0.5);
    assert_eq!(mirror(0.5), LAST);
    assert_eq!(mirror(0.75), 0.5);
    for i in 1..512 {
        let p = i as f32 / 1_024.0;
        assert_eq!(mirror(p), mirror(1.0 - p), "{p}");
    }
}

/// The three exact places of `turn`: the middle is `mirror`, 1 is the wrapped
/// input, and 0 is the input run backward. A place outside is held at the end,
/// and NaN is the middle.
#[test]
fn turn_is_exact_in_the_middle_and_at_the_ends() {
    for i in -2_000..4_000 {
        let p = i as f32 / 1_999.0;
        for middle in [0.5, f32::NAN] {
            assert_eq!(turn(p, middle).to_bits(), mirror(p).to_bits(), "{p}");
        }
        for end in [1.0, 7.0, f32::INFINITY] {
            assert_eq!(turn(p, end).to_bits(), wrap(p).to_bits(), "{p}");
        }
        for start in [0.0, -7.0, f32::NEG_INFINITY] {
            assert_eq!(turn(p, start).to_bits(), wrap(1.0 - wrap(p)).to_bits(), "{p}");
        }
    }
}

/// Between its ends, `turn` rises to its top at the place it is given, falls
/// from there, and stays inside the cycle.
#[test]
fn turn_goes_up_to_its_place_and_back() {
    for at in [f32::MIN_POSITIVE, 0.001, 0.25, 0.499, 0.501, 0.75, 0.999, LAST] {
        assert_eq!(turn(0.0, at), 0.0, "{at}");
        assert_eq!(turn(at, at), LAST, "{at}");
        let mut last = 0.0;
        for i in 0..4_096 {
            let p = i as f32 / 4_096.0;
            let out = turn(p, at);
            assert!((0.0..1.0).contains(&out), "{p} {at}");
            if p < at {
                assert!(out >= last, "{p} {at}");
            } else if i > 0 && (i - 1) as f32 / 4_096.0 >= at {
                assert!(out <= last, "{p} {at}");
            }
            last = out;
        }
    }
    assert_eq!(turn(f32::NAN, 0.3), 0.0);
}

/// No shape ever gives 1: the middle of Mirror, and the last places of Bend with
/// a negative amount, are where it would.
#[test]
fn no_shape_gives_exactly_one() {
    assert!(mirror(0.5) < 1.0);
    let mut p = LAST;
    for _ in 0..10_000 {
        for amount in [-1.0, -0.5] {
            assert!(bend(p, amount) < 1.0, "{p} {amount}");
        }
        p = p.next_down();
    }
}

/// The phase is wrapped, a bad phase gives 0, and a bad or huge amount is held.
#[test]
fn bad_values_stay_out() {
    for (name, shape) in RISING {
        assert_eq!(shape(2.25, 0.5), shape(0.25, 0.5), "{name}");
        assert_eq!(shape(-0.75, 0.5), shape(0.25, 0.5), "{name}");
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(shape(bad, 0.5), 0.0, "{name}");
        }
        assert_eq!(shape(0.25, f32::NAN), 0.25, "{name}");
        assert_eq!(shape(0.25, f32::INFINITY), shape(0.25, 1.0), "{name}");
        assert_eq!(shape(0.25, -50.0), shape(0.25, -1.0), "{name}");
    }
    assert_eq!(mirror(f32::NAN), 0.0);
    assert_eq!(mirror(-0.75), 0.5);
}

/// `skew` still gives what its own two lines gave before they moved into
/// `skew_at_corner`, bit for bit, and the corner of a swing share of two
/// thirds splits the output at two thirds of the input (clock.md, Swing).
#[test]
fn skew_at_corner_is_skew_with_its_corner() {
    for amount in AMOUNTS {
        let corner = 0.5 + 7.0 / 16.0 * f64::from(amount);
        for p in places() {
            // The lines as `skew` wrote them before `skew_at_corner` existed.
            let x = f64::from(p);
            let before = if x < corner {
                0.5 * x / corner
            } else {
                0.5 + 0.5 * (x - corner) / (1.0 - corner)
            };
            let before = (before as f32).min(LAST);
            assert_eq!(skew(p, amount).to_bits(), before.to_bits(), "{p} at {amount}");
        }
    }
    let third = 2.0_f64 / 3.0;
    assert_eq!(skew_at_corner(0.0, third), 0.0);
    assert_eq!(skew_at_corner(third, third), 0.5);
    assert!((skew_at_corner(5.0 / 6.0, third) - 0.75).abs() < 1e-15);
    assert!(skew_at_corner(1.0_f64.next_down(), third) < 1.0);
}

/// `bend_within` keeps both ends exact at every amount, gives `t` itself at amount 0,
/// and inside is Schlick's bias `t / (t + r(1 - t))`, with
/// `r = (1 + 7/9 a) / (1 - 7/9 a)`.
#[test]
fn bend_within_keeps_both_ends() {
    for amount in AMOUNTS {
        assert_eq!(bend_within(0.0, amount), 0.0, "{amount}");
        assert_eq!(bend_within(1.0, amount), 1.0, "{amount}");
        assert_eq!(bend_within(2.0, amount), 1.0, "held at the end");
        assert_eq!(bend_within(f64::NAN, amount), 0.0);
        let x = 7.0 / 9.0 * f64::from(amount);
        let r = (1.0 + x) / (1.0 - x);
        for t in [0.001, 0.25, 0.5, 0.75, 0.999] {
            let closed = t / (t + r * (1.0 - t));
            let inside = bend_within(t, amount);
            assert!((inside - closed).abs() < 1e-12, "{t} {amount}");
        }
    }
    for t in [0.1, 1.0 / 3.0, 0.999_999] {
        assert_eq!(bend_within(t, 0.0).to_bits(), t.to_bits(), "bit for bit");
    }
}

/// Opposite amounts are the same shape turned half a turn: the one is 1 less the
/// other read backward (Schlick's bias with its slope inverted).
#[test]
fn opposite_amounts_of_bend_within_mirror_each_other() {
    for amount in AMOUNTS {
        for step in 0..=100 {
            let t = f64::from(step) / 100.0;
            let mirrored = 1.0 - bend_within(1.0 - t, amount);
            assert!((bend_within(t, -amount) - mirrored).abs() < 1e-12, "{t} {amount}");
        }
    }
}
