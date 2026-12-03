use super::*;

/// The scales are the powers of two from 2^-24 to 2^10, and each is found by
/// its own number.
#[test]
fn a_scale_is_a_power_of_two() {
    let all: Vec<Scale> = Scale::all().collect();
    assert_eq!(all.len(), 35);
    for (n, &scale) in all.iter().enumerate() {
        assert_eq!(f64::from(scale.value()), 2.0_f64.powi(n as i32 - 24));
        assert_eq!(Scale::from_value(scale.value()), Some(scale));
    }
    assert_eq!((all[0], all[34]), (Scale::LEAST, Scale::MOST));
    for other in [0.0, -1.0, 3.0, 0.125_f32.next_up(), 2048.0, f32::NAN, f32::INFINITY] {
        assert_eq!(Scale::from_value(other), None);
    }
}

/// Audio gets the smallest scale that is not below its peak, and silence gets
/// 1.
#[test]
fn the_peak_gives_the_scale() {
    let of = |peak: f32| Scale::of_peak(peak).value();
    assert_eq!(of(0.0), 1.0);
    for scale in Scale::all() {
        assert_eq!(Scale::of_peak(scale.value()), scale);
        assert_eq!(Scale::of_peak(scale.value().next_down()), scale);
    }
    assert_eq!(of(1.0_f32.next_up()), 2.0);
    assert_eq!(of(0.3), 0.5);
    assert_eq!(of(1000.0), 1024.0);
    assert_eq!(of(1e-20), Scale::LEAST.value());
}

/// At every scale the lowest value, the highest, one step, and 0 come back
/// exactly, and none is so small that it would be made silent.
#[test]
fn steps_come_back_at_every_scale() {
    for scale in Scale::all() {
        for steps in [-8_388_608, -8_388_607, -1, 0, 1, 12_345, 8_388_607] {
            let sample = scale.from_steps(steps);
            assert_eq!(scale.to_steps(sample), steps);
            assert!(sample == 0.0 || sample.abs() > 1e-30 && sample.is_normal());
        }
        // Full scale is not a step, so it becomes the one below.
        assert_eq!(scale.to_steps(scale.value()), 8_388_607);
        assert_eq!(scale.to_steps(-scale.value()), -8_388_608);
    }
}

/// A sample between two steps goes to the nearer one, at most half a step away.
#[test]
fn the_nearest_step_is_taken() {
    let step = Scale::ONE.from_steps(1);
    assert_eq!(Scale::ONE.to_steps(step * 2.4), 2);
    assert_eq!(Scale::ONE.to_steps(step * 2.6), 3);
    assert_eq!(Scale::ONE.to_steps(step * -2.6), -3);
    assert_eq!(Scale::ONE.to_steps(5.0), 8_388_607);
    assert_eq!(Scale::ONE.to_steps(-5.0), -8_388_608);
}
