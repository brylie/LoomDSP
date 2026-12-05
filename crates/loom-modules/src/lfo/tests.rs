use super::*;
use loom_core::testing::run;

const RATE: f32 = 48_000.0;

/// Runs the LFO with the given parameters (sync, rate, cycles, shape)
/// over `phase_in`, cabled, in blocks of `block` frames. Returns the three
/// outputs.
fn lfo(params: [f32; 4], phase_in: &[f32], block: usize) -> [Vec<f32>; 3] {
    let mut m = made(params, block);
    play(m.as_mut(), phase_in, true, block)
}

/// An LFO with the given parameters, as the `Controller` starts one.
fn made(params: [f32; 4], block: usize) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = LFO.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: block,
    });
    for (index, value) in params.into_iter().enumerate() {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// Runs `m` over `phase_in`, with or without a cable in `phase`, in blocks
/// of `block` frames. Returns the three outputs.
fn play(m: &mut dyn Module, phase_in: &[f32], cabled: bool, block: usize) -> [Vec<f32>; 3] {
    let frames = phase_in.len();
    let mut outs = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let [a, b, c] = &mut outs;
        run(
            m,
            RATE,
            &[&phase_in[start..end]],
            &[cabled],
            &mut [&mut a[start..end], &mut b[start..end], &mut c[start..end]],
            &[],
        );
    }
    outs
}

/// Runs a free LFO with no cable in `phase`.
fn free(params: [f32; 4], phase_in: &[f32], block: usize) -> [Vec<f32>; 3] {
    play(made(params, block).as_mut(), phase_in, false, block)
}

/// A free LFO starts at phase 0 and runs one wave per period, whatever its
/// unplugged phase input reads, and the output is the same at any block
/// size.
#[test]
fn free_lfo_ignores_an_unplugged_phase_and_block_size() {
    let params = [0.0, 50.0, 1.0, 0.0];
    let ramp: Vec<f32> = (0..1_000).map(|i| i as f32 / 1_000.0).collect();
    let quiet = vec![0.0; 1_000];
    let [out, _, phase] = free(params, &ramp, 1_000);
    assert_eq!(phase[0], 0.0);
    assert_eq!(out[0], 0.0);
    let [other, _, _] = free(params, &quiet, 77);
    assert_eq!(out, other, "the bar phase changes nothing");
    assert_eq!(free(params, &quiet, 1)[0], out, "block size 1");
}

/// A cable in `phase` drives a free LFO as it drives a synced one, cycles
/// included (ADR-0066).
#[test]
fn a_phase_cable_drives_a_free_lfo() {
    let ramp: Vec<f32> = (0..400).map(|i| i as f32 / 400.0).collect();
    let synced = lfo([1.0, 50.0, 2.0, 0.0], &ramp, 77);
    let cabled = lfo([0.0, 50.0, 2.0, 0.0], &ramp, 77);
    assert_eq!(cabled, synced);
}

/// Pulling the cable from a free LFO runs on from the last phase it used,
/// with no jump, and so does switching from Synced to Free (ADR-0066).
#[test]
fn a_pulled_cable_runs_on_from_the_last_phase() {
    let mut m = made([0.0, 48.0, 1.0, 1.0], 16);
    let [_, _, phase] = play(m.as_mut(), &[0.25; 16], true, 16);
    assert_eq!(phase[15], 0.25);
    let [_, _, phase] = play(m.as_mut(), &[0.9; 2], false, 16);
    // 48 Hz at 48 kHz is a thousandth of a cycle a frame.
    assert_eq!(phase[0], 0.25, "it starts where the cable left it");
    assert!((phase[1] - 0.251).abs() < 1e-6, "{}", phase[1]);

    let mut m = made([1.0, 48.0, 1.0, 1.0], 16);
    let [_, _, phase] = play(m.as_mut(), &[0.4; 16], false, 16);
    assert_eq!(phase[15], 0.4, "synced to the bar phase");
    m.set_param(LFO.param_index("sync").unwrap(), 0.0);
    let [_, _, phase] = play(m.as_mut(), &[0.9; 2], false, 16);
    assert_eq!(phase[0], 0.4, "Free starts where Synced left it");
    assert!((phase[1] - 0.401).abs() < 1e-6, "{}", phase[1]);
}

/// 50 Hz is 960 frames a wave: check the rate of a free sine.
#[test]
fn free_rate_sets_the_wave_length() {
    let [out, _, _] = free([0.0, 50.0, 1.0, 0.0], &vec![0.0; 2_000], 512);
    // The sine peaks a quarter wave in and returns to 0 after a full wave.
    assert!((out[240] - 1.0).abs() < 1e-3, "{}", out[240]);
    assert!(out[960].abs() < 1e-3, "{}", out[960]);
}

/// Synced with `cycles` 2 gives two waves per input cycle, and out90 is
/// the same wave a quarter ahead: on a sine, a cosine.
#[test]
fn synced_cycles_and_quadrature() {
    let phase_in: Vec<f32> = (0..400).map(|i| (i % 400) as f32 / 400.0).collect();
    let [out, out90, phase] = lfo([1.0, 1.0, 2.0, 0.0], &phase_in, 400);
    assert!(out[0].abs() < 1e-6 && (out90[0] - 1.0).abs() < 1e-6);
    // Two waves in 400 frames: the phase wraps back at 200.
    assert!(phase[199] > 0.98 && phase[200] == 0.0, "{} {}", phase[199], phase[200]);
    assert!(out[200].abs() < 1e-6);
}

/// Each shape is right at four points of the cycle.
#[test]
fn shapes() {
    let at = |shape: f32, p: f32| {
        let [out, _, _] = lfo([1.0, 1.0, 1.0, shape], &[p], 1);
        out[0]
    };
    // Phase 0, a quarter, a half, and three quarters.
    let table: [(f32, [f32; 4]); 5] = [
        (0.0, [0.0, 1.0, 0.0, -1.0]),
        (1.0, [0.0, 1.0, 0.0, -1.0]),
        (2.0, [0.0, 0.5, -1.0, -0.5]),
        (3.0, [0.0, -0.5, 1.0, 0.5]),
        (4.0, [1.0, 1.0, -1.0, -1.0]),
    ];
    for (shape, expected) in table {
        for (p, want) in [0.0, 0.25, 0.5, 0.75].into_iter().zip(expected) {
            assert!(
                (at(shape, p) - want).abs() < 1e-5,
                "shape {shape} at {p}: {}",
                at(shape, p)
            );
        }
    }
}
