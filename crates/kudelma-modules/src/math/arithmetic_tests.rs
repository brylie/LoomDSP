use super::*;
use kudelma_core::testing::run;

/// Runs a module over `a` and `b`, with `b` cabled or not.
fn apply(module: &mut dyn Module, a: &[f32], b: &[f32], b_connected: bool) -> Vec<f32> {
    let mut out = vec![0.0; a.len()];
    run(module, 48_000.0, &[a, b], &[true, b_connected], &mut [&mut out], &[]);
    out
}

/// 3 minus 5 gives -2.
#[test]
fn subtract_known_point() {
    assert_eq!(apply(&mut Sub, &[3.0], &[5.0], true), [-2.0]);
}

/// 6 divided by 3 gives 2.
#[test]
fn divide_known_point() {
    assert_eq!(apply(&mut Div::default(), &[6.0], &[3.0], true), [2.0]);
}

/// A zero or tiny divisor gives 0, never infinity or NaN, even for 0 / 0.
#[test]
fn divide_by_zero_gives_zero() {
    let a = [1.0, -1.0, 0.0, 5.0, 5.0, 5.0];
    let b = [0.0, 0.0, 0.0, -0.0, 1e-9, -1e-9];
    assert_eq!(apply(&mut Div::default(), &a, &b, true), [0.0; 6]);
    assert_eq!(apply(&mut Div::default(), &[1.0], &[2e-9], true), [5e8]);
}

/// With no cable on B, Divide passes A unchanged: B reads its port
/// default, 1, which the engine fills in.
#[test]
fn divide_without_cable_passes_a() {
    let a = [0.25, -3.0, 7.5];
    let PortDefault::Value(one) = DIV.inputs[1].default else {
        panic!("a fixed default");
    };
    assert_eq!(one, 1.0);
    assert_eq!(apply(&mut Div::default(), &a, &[one; 3], false), a);
}

/// The modules keep no state, so a NaN or infinity on one frame does not
/// touch the next one.
#[test]
fn non_finite_input_does_not_stick() {
    let a = [f32::NAN, f32::INFINITY, 1.0, 6.0];
    let b = [1.0, 1.0, f32::NEG_INFINITY, 3.0];
    let sub = apply(&mut Sub, &a, &b, true);
    assert!(sub[0].is_nan() && sub[1].is_infinite() && sub[2].is_infinite());
    assert_eq!(sub[3], 3.0);
    let div = apply(&mut Div::default(), &a, &b, true);
    assert!(div[0].is_nan() && div[1].is_infinite());
    assert_eq!(div[2], 0.0);
    assert_eq!(div[3], 2.0);
}

/// Runs Divide over `a` and `b` in blocks of `block` frames, and gives its
/// two counts after.
fn divide_counts(a: &[f32], b: &[f32], block: usize) -> [f32; 2] {
    let mut div = Div::default();
    for (a, b) in a.chunks(block).zip(b.chunks(block)) {
        apply(&mut div, a, b, true);
    }
    let mut counts = [0.0; 2];
    div.displays(&mut counts);
    counts
}

/// Divide counts events, not samples: a B held at 0 counts one guard, a B
/// that leaves the guard and comes back counts two, and a result that
/// clips for a while counts one clip; the same at block sizes 1, 77, and
/// 512 (module-faces.md, Divide near zero).
#[test]
fn divide_counts_each_guard_and_clip_once() {
    let n = 2_000;
    let a = vec![1.0; n];
    // B: 0 for 300 samples, then 1, then 0 again for 300, then 1.
    let b: Vec<f32> = (0..n)
        .map(|i| {
            if (100..400).contains(&i) || (900..1_200).contains(&i) {
                0.0
            } else {
                1.0
            }
        })
        .collect();
    // A huge A over a tiny B clips while it lasts, once.
    let huge = vec![f32::MAX; n];
    let tiny: Vec<f32> = (0..n)
        .map(|i| if (500..800).contains(&i) { 1e-3 } else { 1.0 })
        .collect();
    for block in [1, 77, 512] {
        assert_eq!(divide_counts(&a, &b, block), [2.0, 0.0], "guards at block {block}");
        assert_eq!(divide_counts(&huge, &tiny, block), [0.0, 1.0], "clips at block {block}");
        let held = vec![0.0; n];
        assert_eq!(
            divide_counts(&a, &held, block),
            [1.0, 0.0],
            "a B held at 0, block {block}"
        );
    }
}

/// A count stops at 9,999,999, which a display value's `f32` holds
/// exactly; a reset clears both.
#[test]
fn divide_counts_stop_at_the_cap_and_reset_clears_them() {
    let mut div = Div {
        guards: COUNT_CAP - 1,
        ..Div::default()
    };
    let b = [0.0, 1.0, 0.0, 1.0, 0.0];
    apply(&mut div, &[1.0; 5], &b, true);
    let mut counts = [0.0; 2];
    div.displays(&mut counts);
    assert_eq!(counts[0], COUNT_CAP as f32);
    assert_eq!(COUNT_CAP as f32 as u32, COUNT_CAP, "an f32 holds the cap exactly");
    div.reset();
    div.displays(&mut counts);
    assert_eq!(counts, [0.0, 0.0]);
}

/// A NaN on B makes a NaN result, not one too large to store, so it counts
/// no clip (#947 fixes, item 13).
#[test]
fn a_nan_divisor_counts_no_clip() {
    let b = [f32::NAN; 8];
    assert_eq!(divide_counts(&[1.0; 8], &b, 8), [0.0, 0.0]);
}
