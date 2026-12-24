//! Remap's map (p1-modules.md, Remap): its ends, crossed ends, a zero or
//! tiny input width, and non-finite inputs.

use super::*;
use kudelma_core::testing::run;

/// The defaults map minus 1 to 1 onto 0 to 1.
#[test]
fn the_defaults_turn_bipolar_into_unipolar() {
    let map = |x: f32| remap(x, -1.0, 1.0, 0.0, 1.0);
    assert_eq!(map(-1.0), 0.0);
    assert_eq!(map(0.0), 0.5);
    assert_eq!(map(1.0), 1.0);
    // Not limited to the output range.
    assert_eq!(map(3.0), 2.0);
}

/// Each end maps onto its partner, and crossed ends flip the signal.
#[test]
fn crossed_ends_invert() {
    assert_eq!(remap(0.0, 0.0, 1.0, 10.0, 0.0), 10.0);
    assert_eq!(remap(1.0, 0.0, 1.0, 10.0, 0.0), 0.0);
    assert_eq!(remap(0.0, 1.0, 0.0, 0.0, 10.0), 10.0);
    assert_eq!(remap(0.25, 0.0, 1.0, 0.0, 10.0), 2.5);
}

/// A zero-width input range gives Out low for every finite input.
#[test]
fn a_zero_width_input_range_gives_out_low() {
    for x in [-1e30, -1.0, 0.0, 0.5, 1e30, f32::MAX] {
        assert_eq!(remap(x, 0.5, 0.5, -3.0, 7.0), -3.0, "input {x}");
    }
}

/// A width too small for a normal `f32` gives finite values: Out low at In
/// low, and a held largest value where the map overflows.
#[test]
fn a_subnormal_width_gives_only_finite_values() {
    let tiny = f32::MIN_POSITIVE / 4.0;
    assert!(tiny > 0.0 && !tiny.is_normal());
    assert_eq!(remap(0.0, 0.0, tiny, 0.0, 1.0), 0.0);
    assert_eq!(remap(1.0, 0.0, tiny, 0.0, 1.0), f32::MAX);
    assert_eq!(remap(-1.0, 0.0, tiny, 0.0, 1.0), -f32::MAX);
}

/// A finite result that overflows holds at the largest finite value of its
/// sign (ADR-0037).
#[test]
fn an_overflow_holds_at_the_largest_finite_value() {
    assert_eq!(remap(f32::MAX, 0.0, 1.0, 0.0, 10.0), f32::MAX);
    assert_eq!(remap(f32::MAX, 0.0, 1.0, 0.0, -10.0), -f32::MAX);
}

/// A non-finite input follows IEEE rules: NaN gives NaN, an infinity gives
/// an infinity of the map's sign, and NaN where the map is flat.
#[test]
fn a_non_finite_input_follows_ieee_rules() {
    assert!(remap(f32::NAN, -1.0, 1.0, 0.0, 1.0).is_nan());
    assert!(remap(f32::NAN, 0.5, 0.5, 0.0, 1.0).is_nan());
    assert_eq!(remap(f32::INFINITY, -1.0, 1.0, 0.0, 1.0), f32::INFINITY);
    assert_eq!(remap(f32::INFINITY, -1.0, 1.0, 1.0, 0.0), f32::NEG_INFINITY);
    assert!(remap(f32::INFINITY, -1.0, 1.0, 2.0, 2.0).is_nan());
    assert!(remap(f32::INFINITY, 0.5, 0.5, 0.0, 1.0).is_nan());
}

/// While a smoothed In low slides across In high, the input range passes
/// through widths near zero, and the output of a finite input stays finite
/// on every frame.
#[test]
fn in_low_sliding_across_in_high_gives_only_finite_output() {
    let mut module = Remap::new(48_000.0);
    module.set_param(Remap::IN_HIGH, 0.5);
    module.reset();
    for target in [10.0, -10.0, 0.5, 10.0] {
        module.set_param(Remap::IN_LOW, target);
        let input = [0.3_f32; 960];
        let mut out = [0.0_f32; 960];
        run(&mut module, 48_000.0, &[&input], &[true], &mut [&mut out], &[]);
        assert!(out.iter().all(|v| v.is_finite()), "towards {target}");
    }
}

/// A new value on any of the four ends glides to its target, and an index
/// that is not an end has no glide and changes nothing.
#[test]
fn each_end_glides_and_other_indices_are_ignored() {
    for index in [Remap::IN_LOW, Remap::IN_HIGH, Remap::OUT_LOW, Remap::OUT_HIGH] {
        let mut module = Remap::new(48_000.0);
        assert_eq!(module.param_glide(index), None, "end {index} at rest");
        module.set_param(index, 0.25);
        assert!(module.param_glide(index).is_some(), "end {index} gliding");
        module.reset();
        assert_eq!(module.param_glide(index), None, "end {index} after a reset");
    }
    let mut module = Remap::new(48_000.0);
    module.set_param(REMAP.params.len(), 5.0);
    assert_eq!(module.param_glide(REMAP.params.len()), None);
    let input = [0.0_f32; 4];
    let mut out = [0.0_f32; 4];
    run(&mut module, 48_000.0, &[&input], &[true], &mut [&mut out], &[]);
    assert_eq!(out, [0.5; 4], "the defaults still map 0 to 0.5");
}

/// A copy takes over the running ends of another Remap, mid-glide
/// (ADR-0022).
#[test]
fn a_copy_takes_over_the_running_ends() {
    let mut source = Remap::new(48_000.0);
    source.set_param(Remap::OUT_HIGH, -1.0);
    let input = [1.0_f32; 64];
    let mut out = [0.0_f32; 64];
    run(&mut source, 48_000.0, &[&input], &[true], &mut [&mut out], &[]);
    let mut copy = Remap::new(48_000.0);
    assert!(copy.copy_state_from(&source));
    let (mut a, mut b) = ([0.0_f32; 64], [0.0_f32; 64]);
    run(&mut source, 48_000.0, &[&input], &[true], &mut [&mut a], &[]);
    run(&mut copy, 48_000.0, &[&input], &[true], &mut [&mut b], &[]);
    assert_eq!(a, b);
}
