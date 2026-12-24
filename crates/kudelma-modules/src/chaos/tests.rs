use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{output_high, run};

const RATE: f32 = 48_000.0;

/// Attractor with these parameters set and reset.
fn make(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = ATTRACTOR.role else {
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

/// Renders `frames` frames in blocks of `block`, with the phase unpatched
/// or on `phase` when given, and no reset.
fn render(m: &mut dyn Module, phase: Option<&[f32]>, frames: usize, block: usize) -> [Vec<f32>; 5] {
    let mut outs: [Vec<f32>; 5] = core::array::from_fn(|_| vec![0.0; frames]);
    let zeros = vec![0.0; frames];
    let phase_in = phase.unwrap_or(&zeros);
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(
            m,
            RATE,
            &[&phase_in[start..end], &zeros[start..end]],
            &[phase.is_some(), false],
            &mut slices,
            &[],
        );
    }
    outs
}

/// Lorenz at full Chaos, unpatched, visits both lobes: X crosses 0 and
/// Side follows it, and Step fires at Z's peaks.
#[test]
fn lorenz_visits_both_lobes() {
    let mut m = make(&[(param!(ATTRACTOR, "rate"), 10.0)]);
    let [x, _, z, side, step] = render(m.as_mut(), None, 48_000, 64);
    assert!(x.iter().any(|&v| v > 0.25) && x.iter().any(|&v| v < -0.25));
    assert!(x.iter().zip(&side).all(|(&x, &s)| (s == 1.0) == (x > 0.0)));
    assert!(x.iter().chain(&z).all(|v| (-1.0..=1.0).contains(v)));
    let peaks = step.iter().filter(|&&v| output_high(v)).count();
    assert!((5..20).contains(&peaks), "{peaks}");
}

/// Hénon steps once per cycle of the phase: at 10 Hz for one second, ten
/// steps, and Z stays 0.
#[test]
fn henon_steps_once_per_cycle() {
    let mut m = make(&[(param!(ATTRACTOR, "system"), 1.0), (param!(ATTRACTOR, "rate"), 10.0)]);
    let [x, _, z, _, step] = render(m.as_mut(), None, 48_000, 64);
    let steps = step.iter().filter(|&&v| output_high(v)).count();
    assert!((9..=10).contains(&steps), "{steps}");
    assert!(z.iter().all(|&v| v == 0.0));
    assert!(x.iter().any(|&v| v != 0.0));
}

/// A phase cable drives it: a held phase stops Lorenz, and the same ramp
/// as the own phase plays the same.
#[test]
fn a_phase_cable_drives_it() {
    let mut held = make(&[]);
    let [x, ..] = render(held.as_mut(), Some(&[0.3; 4_800]), 4_800, 64);
    assert!(x.windows(2).skip(1).all(|w| w[0] == w[1]));
    let ramp: Vec<f32> = (0..4_800).map(|i| ((i as f64 * 0.5 / 48_000.0) % 1.0) as f32).collect();
    let mut cabled = make(&[]);
    let [moved, ..] = render(cabled.as_mut(), Some(&ramp), 4_800, 64);
    assert!(moved[4_799] != moved[0]);
}

/// The same output in blocks of 1 and of 64.
#[test]
fn block_size_invariant() {
    for system in [0.0, 1.0] {
        let params = [(param!(ATTRACTOR, "system"), system), (param!(ATTRACTOR, "rate"), 15.0)];
        let mut a = make(&params);
        let mut b = make(&params);
        assert_eq!(render(a.as_mut(), None, 9_600, 1), render(b.as_mut(), None, 9_600, 64));
    }
}

/// Low Chaos settles: Lorenz comes to rest on a lobe.
#[test]
fn low_chaos_settles() {
    let mut m = make(&[(param!(ATTRACTOR, "chaos"), 0.0), (param!(ATTRACTOR, "rate"), 20.0)]);
    let [x, ..] = render(m.as_mut(), None, 480_000, 64);
    let tail = &x[470_000..];
    assert!(
        tail.iter().all(|v| (v - tail[0]).abs() < 1e-4),
        "{} {}",
        tail[0],
        tail[9_999]
    );
}

/// Iterated Map with these parameters set and reset.
fn make_map(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = ITERATED_MAP.role else {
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

/// Renders Iterated Map for `frames` frames in blocks of `block`, with the
/// phase unpatched or on `phase` when given, and no reset.
fn render_map(m: &mut dyn Module, phase: Option<&[f32]>, frames: usize, block: usize) -> [Vec<f32>; 3] {
    let mut outs: [Vec<f32>; 3] = core::array::from_fn(|_| vec![0.0; frames]);
    let zeros = vec![0.0; frames];
    let phase_in = phase.unwrap_or(&zeros);
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(
            m,
            RATE,
            &[&phase_in[start..end], &zeros[start..end]],
            &[phase.is_some(), false],
            &mut slices,
            &[],
        );
    }
    outs
}

/// At 10 Hz for one second the map steps ten times, Step fires with each
/// step, and Out holds between steps.
#[test]
fn the_map_steps_once_per_cycle_and_holds() {
    let mut m = make_map(&[(param!(ITERATED_MAP, "rate"), 10.0)]);
    let [out, _, step] = render_map(m.as_mut(), None, 48_000, 64);
    let steps = step.iter().filter(|&&v| output_high(v)).count();
    assert!((9..=10).contains(&steps), "{steps}");
    let changes = out.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(changes <= steps, "{changes} changes for {steps} steps");
    assert!(out.iter().all(|v| (0.0..=1.0).contains(v)));
}

/// At Chaos 0 the value settles on 1 − 1/2.8 (living-systems.md, Iterated
/// map).
#[test]
fn chaos_0_settles() {
    let mut m = make_map(&[
        (param!(ITERATED_MAP, "rate"), 20.0),
        (param!(ITERATED_MAP, "chaos"), 0.0),
    ]);
    let [out, _, _] = render_map(m.as_mut(), None, 48_000 * 5, 64);
    let last = f64::from(*out.last().unwrap());
    assert!((last - (1.0 - 1.0 / 2.8)).abs() < 1e-4, "{last}");
}

/// A phase cable steps the map at each wrap: a saw at 100 Hz for 0.1 s is
/// ten steps.
#[test]
fn a_phase_cable_steps_it() {
    let frames = 4_800;
    let phase: Vec<f32> = (0..frames).map(|i| (i as f32 * 100.0 / RATE).fract()).collect();
    let mut m = make_map(&[]);
    let [_, _, step] = render_map(m.as_mut(), Some(&phase), frames, 64);
    assert_eq!(step.iter().filter(|&&v| output_high(v)).count(), 9);
}

/// The same output for any block size (hard rule 2).
#[test]
fn iterated_map_is_block_size_invariant() {
    let mut a = make_map(&[(param!(ITERATED_MAP, "rate"), 20.0)]);
    let mut b = make_map(&[(param!(ITERATED_MAP, "rate"), 20.0)]);
    assert_eq!(
        render_map(a.as_mut(), None, 9_600, 1),
        render_map(b.as_mut(), None, 9_600, 64)
    );
}

/// Previous holds the value before the last step, so each pair lies on the
/// parabola `out = r previous (1 - previous)`: the return map (May 1976).
#[test]
fn previous_and_out_lie_on_the_parabola() {
    let mut m = make_map(&[(param!(ITERATED_MAP, "rate"), 20.0)]);
    let [out, previous, _] = render_map(m.as_mut(), None, 48_000, 64);
    let mut checked = 0;
    for (&next, &before) in out.iter().zip(&previous).skip(4_800) {
        let expected = 4.0 * f64::from(before) * (1.0 - f64::from(before));
        assert!((f64::from(next) - expected).abs() < 1e-5, "{before} -> {next}");
        checked += 1;
    }
    assert!(checked > 0);
}

/// The Chaotic source with these parameters set and reset.
fn make_source(params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = CHAOTIC_SOURCE.role else {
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

/// Renders the Chaotic source for `frames` frames in blocks of `block`,
/// with no pitch or phase cable and `sync` on the sync input when given.
fn render_source(m: &mut dyn Module, sync: Option<&[f32]>, frames: usize, block: usize) -> [Vec<f32>; 2] {
    let mut outs: [Vec<f32>; 2] = core::array::from_fn(|_| vec![0.0; frames]);
    let zeros = vec![0.0; frames];
    let sync_in = sync.unwrap_or(&zeros);
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(
            m,
            RATE,
            &[
                &zeros[start..end],
                &zeros[start..end],
                &zeros[start..end],
                &sync_in[start..end],
            ],
            &[false, false, false, sync.is_some()],
            &mut slices,
            &[],
        );
    }
    outs
}

/// The same output for any block size, in every system (hard rule 2).
#[test]
fn the_chaotic_source_is_block_size_invariant() {
    for system in 0..4 {
        let params = [
            (param!(CHAOTIC_SOURCE, "system"), system as f32),
            (param!(CHAOTIC_SOURCE, "chaos"), 0.9),
        ];
        let (mut a, mut b) = (make_source(&params), make_source(&params));
        assert_eq!(
            render_source(a.as_mut(), None, 4_800, 1),
            render_source(b.as_mut(), None, 4_800, 64),
            "system {system}"
        );
    }
}

/// With no cable, the default plays middle C: the logistic map in its
/// cycle of 2 crosses 0 upward about 262 times a second.
#[test]
fn the_default_plays_middle_c() {
    let mut m = make_source(&[]);
    let [out, _] = render_source(m.as_mut(), None, 96_000, 64);
    let ups = out[48_000..].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!((259..=264).contains(&ups), "{ups}");
}

/// A sync cable restarts the phase and the system at each wrap, so the wave
/// repeats from one sync cycle to the next, even in chaos.
#[test]
fn sync_repeats_the_wave() {
    let period = 960; // 50 Hz
    let frames = period * 6;
    let sync: Vec<f32> = (0..frames).map(|i| (i % period) as f32 / period as f32).collect();
    for system in 0..4 {
        let mut m = make_source(&[
            (param!(CHAOTIC_SOURCE, "system"), system as f32),
            (param!(CHAOTIC_SOURCE, "chaos"), 1.0),
        ]);
        let [out, _] = render_source(m.as_mut(), Some(&sync), frames, 64);
        // The DC blocker carries on across a restart, so compare the change
        // from frame to frame, past the first frames of each cycle.
        let change = |c: usize| {
            (c * period + 8..(c + 1) * period)
                .map(|i| out[i] - out[i - 1])
                .collect::<Vec<_>>()
        };
        let (a, b) = (change(3), change(4));
        assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-3), "system {system}");
    }
}

/// The seed picks Stochastic's wave: two seeds give two sounds.
#[test]
fn the_seed_picks_the_wave() {
    let play = |seed: f32| {
        let mut m = make_source(&[
            (param!(CHAOTIC_SOURCE, "system"), 3.0),
            (param!(CHAOTIC_SOURCE, "seed"), seed),
        ]);
        render_source(m.as_mut(), None, 4_800, 64)
    };
    assert_eq!(play(5.0), play(5.0));
    assert_ne!(play(5.0), play(6.0));
}

/// Renders the Chaotic source with a phase cable and a sync cable, both
/// connected.
fn render_with_phase(m: &mut dyn Module, phase: &[f32], sync: &[f32]) -> [Vec<f32>; 2] {
    let frames = phase.len();
    let mut outs: [Vec<f32>; 2] = core::array::from_fn(|_| vec![0.0; frames]);
    let zeros = vec![0.0; frames];
    let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[..]).collect();
    run(
        m,
        RATE,
        &[&zeros, phase, &zeros, sync],
        &[false, true, false, true],
        &mut slices,
        &[],
    );
    outs
}

/// A sync cable that never wraps changes no bit: the first frame after it
/// comes in has nothing to wrap from (oscillators.md, rule 19).
#[test]
fn a_sync_that_never_wraps_changes_no_bit() {
    let held = vec![0.0; 4_800];
    for system in 0..4 {
        let params = [(param!(CHAOTIC_SOURCE, "system"), system as f32)];
        let (mut a, mut b) = (make_source(&params), make_source(&params));
        assert_eq!(
            render_source(a.as_mut(), None, 4_800, 64),
            render_source(b.as_mut(), Some(&held), 4_800, 64),
            "system {system}"
        );
    }
}

/// A falling master syncs as a rising one does: each wrap restarts the
/// wave, so it repeats (oscillators.md, rule 24).
#[test]
fn a_falling_master_syncs() {
    let period = 960;
    let frames = period * 6;
    let falling: Vec<f32> = (0..frames).map(|i| 1.0 - (i % period) as f32 / period as f32).collect();
    let mut m = make_source(&[
        (param!(CHAOTIC_SOURCE, "system"), 3.0),
        (param!(CHAOTIC_SOURCE, "chaos"), 1.0),
    ]);
    let [out, _] = render_source(m.as_mut(), Some(&falling), frames, 64);
    let change = |c: usize| {
        (c * period + 8..(c + 1) * period)
            .map(|i| out[i] - out[i - 1])
            .collect::<Vec<_>>()
    };
    let (a, b) = (change(3), change(4));
    assert!(a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-3));
}

/// A phase cable turns sync off: the cable drives the wave, and the sync
/// cable's wraps restart nothing (oscillators.md, rule 20).
#[test]
fn a_phase_cable_turns_sync_off() {
    let frames = 4_800;
    let phase: Vec<f32> = (0..frames).map(|i| (i as f32 * 300.0 / RATE).fract()).collect();
    let sync: Vec<f32> = (0..frames).map(|i| (i as f32 * 70.0 / RATE).fract()).collect();
    let still = vec![0.25; frames];
    let params = [
        (param!(CHAOTIC_SOURCE, "system"), 3.0),
        (param!(CHAOTIC_SOURCE, "chaos"), 1.0),
    ];
    let (mut a, mut b) = (make_source(&params), make_source(&params));
    assert_eq!(
        render_with_phase(a.as_mut(), &phase, &sync),
        render_with_phase(b.as_mut(), &phase, &still)
    );
}
