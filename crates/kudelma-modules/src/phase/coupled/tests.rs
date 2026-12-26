use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{output_high, run};

const RATE: f32 = 48_000.0;

/// Coupled Phases with these parameters set and reset.
fn coupled(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    coupled_at(RATE, params)
}

/// The same at a sample rate.
fn coupled_at(sample_rate: f32, params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = COUPLED.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate,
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

/// `together` counts the largest group that last started within the window,
/// and is 0 before the first start.
#[test]
fn together_is_the_largest_group_of_one_window() {
    let count = |last: [u64; 4]| super::together(&last, 96);
    assert_eq!(count([0, 0, 0, 0]), 0);
    assert_eq!(count([1, 0, 0, 0]), 1);
    assert_eq!(count([4_000, 3_000, 2_000, 1_000]), 1);
    assert_eq!(count([5_000, 4_000, 5_000, 5_001]), 3);
    assert_eq!(count([5_000, 5_096, 5_000, 5_000]), 4);
    assert_eq!(count([5_000, 5_097, 5_000, 5_000]), 3);
}

/// The display value says all four are in step once the pull has brought
/// them there, at any place in the cycle, and all apart with no pull and a
/// spread.
#[test]
fn the_face_reads_how_many_are_in_step() {
    let at_the_end = |pull: f32, spread: f32| {
        let mut m = coupled(&[
            (param!(COUPLED, "rate"), 10.0),
            (param!(COUPLED, "spread"), spread),
            (param!(COUPLED, "pull"), pull),
        ]);
        render(m.as_mut(), &[0.0; 96_000], 64);
        // Read all round one more cycle: the phases slide apart between two
        // firings, and the reading does not.
        (0..60)
            .map(|_| {
                render(m.as_mut(), &[0.0; 80], 64);
                let mut values = [0.0; PHASES + 1];
                m.displays(&mut values);
                values[PHASES]
            })
            .collect::<Vec<_>>()
    };
    let pulled = at_the_end(0.3, 0.02);
    assert!(pulled.iter().all(|&count| count == 4.0), "{pulled:?}");
    let apart = at_the_end(0.0, 0.1);
    assert!(apart.iter().all(|&count| count < 4.0), "{apart:?}");
}

/// Two phases at the edge of locking fire on one frame for some cycles and
/// then slip a frame apart. They still sound as one, so they still count as
/// in step, and the count never dips between the two starts (this seed,
/// spread, and pull slip so).
#[test]
fn a_slip_of_a_frame_is_still_in_step() {
    let mut m = coupled(&[
        (param!(COUPLED, "rate"), 20.0),
        (param!(COUPLED, "spread"), 0.1),
        (param!(COUPLED, "pull"), 0.001),
        (param!(COUPLED, "seed"), 4.0),
    ]);
    let frames = 144_000;
    let (mut last, mut slips, mut counts) = ([0_usize; 2], Vec::new(), Vec::with_capacity(frames));
    for frame in 0..frames {
        let outs = render(m.as_mut(), &[0.0], 1);
        for n in 0..2 {
            if output_high(outs[4 + n][0]) {
                last[n] = frame;
            }
        }
        if last[0].max(last[1]) == frame && (1..=2).contains(&last[0].abs_diff(last[1])) {
            slips.push(frame);
        }
        let mut values = [0.0; PHASES + 1];
        m.displays(&mut values);
        counts.push(values[PHASES]);
    }
    assert!(!slips.is_empty(), "a slip to test");
    for slip in slips {
        let around = &counts[slip - 2..(slip + 480).min(frames)];
        assert!(around.iter().all(|&count| count >= 2.0), "at {slip}");
    }
}

/// The display value is the same at any block size, at each place in the
/// cycle.
#[test]
fn how_many_are_in_step_is_the_same_at_any_block_size() {
    let reads = |block: usize| {
        let mut m = coupled(&[
            (param!(COUPLED, "rate"), 20.0),
            (param!(COUPLED, "spread"), 0.1),
            (param!(COUPLED, "pull"), 0.05),
        ]);
        (0..200)
            .map(|_| {
                render(m.as_mut(), &[0.0; 480], block);
                let mut values = [0.0; PHASES + 1];
                m.displays(&mut values);
                values[PHASES]
            })
            .collect::<Vec<_>>()
    };
    let one = reads(1);
    assert_eq!(one, reads(32));
    assert_eq!(one, reads(480));
}

/// Phases with no pull pass one another and never lock, so they seldom count
/// as in step: under one reading in twenty at the fastest Rate, where a pass
/// is most likely, and at the defaults, at two sample rates.
#[test]
fn free_phases_seldom_count_as_in_step() {
    for sample_rate in [44_100.0, 96_000.0] {
        for (rate, spread) in [(20.0, 1.0), (20.0, 0.2), (1.0, 0.2)] {
            let (mut read, mut hits) = (0, 0);
            for seed in 1..=8 {
                let mut m = coupled_at(
                    sample_rate,
                    &[
                        (param!(COUPLED, "rate"), rate),
                        (param!(COUPLED, "spread"), spread),
                        (param!(COUPLED, "pull"), 0.0),
                        (param!(COUPLED, "seed"), seed as f32),
                    ],
                );
                // Twenty readings a second for ten seconds.
                for _ in 0..200 {
                    render(m.as_mut(), &vec![0.0; (sample_rate / 20.0) as usize], 64);
                    let mut values = [0.0; PHASES + 1];
                    m.displays(&mut values);
                    read += 1;
                    hits += usize::from(values[PHASES] > 1.0);
                }
            }
            assert!(
                hits * 20 < read,
                "{sample_rate} Hz, rate {rate}, spread {spread}: {hits} of {read}"
            );
        }
    }
}

/// At the highest Rate, Spread, and Pull, every start is all four on one
/// frame, so they fire together. Between two starts each runs at its own
/// rate, up to three times another's. How far apart that takes them depends on
/// the rates the seed draws, and the widest of these seeds is over 0.6 of a
/// cycle. So "Fire together" is about when they start, not where they are.
#[test]
fn phases_that_fire_together_can_run_far_apart_between_starts() {
    let mut widest = 0.0_f32;
    for seed in 1..=8 {
        let mut m = coupled(&[
            (param!(COUPLED, "rate"), 20.0),
            (param!(COUPLED, "spread"), 1.0),
            (param!(COUPLED, "pull"), 0.5),
            (param!(COUPLED, "seed"), seed as f32),
        ]);
        render(m.as_mut(), &[0.0; 48_000], 64);
        let outs = render(m.as_mut(), &[0.0; 48_000], 64);
        let mut starts = 0;
        for frame in 0..48_000 {
            let fired = (0..4).filter(|&n| output_high(outs[4 + n][frame])).count();
            assert!(fired == 0 || fired == 4, "seed {seed}, frame {frame}: {fired} start");
            starts += usize::from(fired == 4);
            let at = |n: usize| outs[n][frame];
            let (low, high) = (0..4).fold((1.0_f32, 0.0_f32), |(l, h), n| (l.min(at(n)), h.max(at(n))));
            widest = widest.max(high - low);
        }
        let mut values = [0.0; PHASES + 1];
        m.displays(&mut values);
        assert_eq!(values[PHASES], 4.0, "seed {seed}");
        assert!(starts > 20, "seed {seed}: {starts} starts");
    }
    assert!(widest > 0.6, "{widest} of a cycle apart");
}
