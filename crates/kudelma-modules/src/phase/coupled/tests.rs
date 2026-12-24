use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{output_high, run};

const RATE: f32 = 48_000.0;

/// Coupled Phases with these parameters set and reset.
fn coupled(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = COUPLED.role else {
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

/// Renders the eight outputs in blocks of `block`.
fn render(m: &mut dyn Module, reset: &[f32], block: usize) -> [Vec<f32>; 8] {
    let frames = reset.len();
    let mut outs: [Vec<f32>; 8] = core::array::from_fn(|_| vec![0.0; frames]);
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(m, RATE, &[&reset[start..end]], &[true], &mut slices, &[]);
    }
    outs
}

/// How many times each fire output fired.
fn fires(outs: &[Vec<f32>; 8]) -> [usize; 4] {
    core::array::from_fn(|n| outs[4 + n].iter().filter(|&&v| output_high(v)).count())
}

/// With no pull and no spread, each phase fires once per cycle of the Rate.
#[test]
fn no_pull_runs_at_the_rate() {
    let mut m = coupled(&[
        (param!(COUPLED, "rate"), 4.0),
        (param!(COUPLED, "spread"), 0.0),
        (param!(COUPLED, "pull"), 0.0),
    ]);
    let outs = render(m.as_mut(), &[0.0; 48_000], 64);
    for count in fires(&outs) {
        assert!((3..=4).contains(&count), "{count}");
    }
    for phase in &outs[..4] {
        assert!(phase.iter().all(|p| (0.0..1.0).contains(p)));
    }
}

/// With enough pull, all four end up firing together: after a while, every
/// frame with a firing has all four.
#[test]
fn enough_pull_brings_them_into_step() {
    let mut m = coupled(&[
        (param!(COUPLED, "rate"), 10.0),
        (param!(COUPLED, "spread"), 0.02),
        (param!(COUPLED, "pull"), 0.3),
    ]);
    let outs = render(m.as_mut(), &[0.0; 96_000], 64);
    let frames = 48_000..96_000;
    for i in frames {
        let high: Vec<bool> = outs[4..8].iter().map(|out| output_high(out[i])).collect();
        assert!(high.iter().all(|&h| h) || !high.contains(&true), "{high:?} at {i}");
    }
    assert!(fires(&outs).iter().all(|&count| count > 0));
}

/// The block size changes nothing, and a reset replays from the seeded
/// starts.
#[test]
fn blocks_and_reset() {
    let mut reset = vec![0.0; 9_600];
    reset[4_800] = 1.0;
    let mut a = coupled(&[(param!(COUPLED, "rate"), 3.0)]);
    let outs = render(a.as_mut(), &reset, 64);
    let mut b = coupled(&[(param!(COUPLED, "rate"), 3.0)]);
    assert_eq!(outs, render(b.as_mut(), &reset, 1));
    let mut fresh = coupled(&[(param!(COUPLED, "rate"), 3.0)]);
    let first = render(fresh.as_mut(), &[0.0; 1], 1);
    for n in 0..4 {
        assert_eq!(outs[n][4_800], first[n][0], "phase {n}");
    }
}
