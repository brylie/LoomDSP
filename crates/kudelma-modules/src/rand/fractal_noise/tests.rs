use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;

/// Fractal Noise with these parameters set and reset.
fn noise(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = FRACTAL_NOISE.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 64,
    });
    for &(key, value) in params {
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// Renders the output in blocks of `block`.
fn render(m: &mut dyn Module, reset: &[f32], block: usize) -> Vec<f32> {
    let mut out = vec![0.0; reset.len()];
    for start in (0..reset.len()).step_by(block) {
        let end = (start + block).min(reset.len());
        run(
            m,
            RATE,
            &[&reset[start..end]],
            &[true],
            &mut [&mut out[start..end]],
            &[],
        );
    }
    out
}

/// It starts at 0, stays from -1 to 1, and passes 0 at each new slope of the
/// first layer: every `RATE / rate` frames.
#[test]
fn zero_at_each_new_slope() {
    let mut m = noise(&[
        (param!(FRACTAL_NOISE, "rate"), 4.0),
        (param!(FRACTAL_NOISE, "layers"), 8.0),
    ]);
    let out = render(m.as_mut(), &[0.0; 48_000], 64);
    assert!(out.iter().all(|v| (-1.0..=1.0).contains(v)));
    for k in 0..4 {
        assert!(out[k * 12_000].abs() < 1e-6, "{} at {k}", out[k * 12_000]);
    }
    assert!(out.iter().any(|v| v.abs() > 0.1));
}

/// A reset replays the curve; the block size changes nothing.
#[test]
fn reset_replays_and_blocks_do_not_matter() {
    let mut reset = vec![0.0; 9_600];
    reset[4_800] = 1.0;
    let mut m = noise(&[(param!(FRACTAL_NOISE, "rate"), 2.0)]);
    let out = render(m.as_mut(), &reset, 64);
    assert_eq!(out[..4_800], out[4_800..]);
    let mut one = noise(&[(param!(FRACTAL_NOISE, "rate"), 2.0)]);
    assert_eq!(out, render(one.as_mut(), &reset, 1));
}

/// Another seed gives another curve.
#[test]
fn seeds_differ() {
    let mut a = noise(&[(param!(FRACTAL_NOISE, "seed"), 1.0)]);
    let mut b = noise(&[(param!(FRACTAL_NOISE, "seed"), 2.0)]);
    assert_ne!(
        render(a.as_mut(), &[0.0; 4_800], 64),
        render(b.as_mut(), &[0.0; 4_800], 64)
    );
}
