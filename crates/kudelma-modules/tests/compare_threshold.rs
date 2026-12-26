//! Compare's Threshold (p1-modules.md, Compare): A is compared with the
//! level, B plus Threshold, in every mode. With no cable in B the level is
//! Threshold alone, since B's normal is 0, and a cable plugged into B or
//! pulled from it fades the level in a straight line (live patching,
//! rule 9), so it fires no pulse the levels do not call for.

use crate::common;

use common::*;
use kudelma_core::{EngineConfig, EngineParts, ModuleId, OutputSafety, create_engine, input, output, param};
use kudelma_modules::logic::COMPARE;
use kudelma_modules::{io, math};
use kudelma_test::{Harness, Signal};

/// The block sizes the engine tests play in.
const BLOCKS: [usize; 3] = [1, 77, 512];

/// Mode numbers, in the order of Compare's Mode list.
const ABOVE: f32 = 0.0;
const BELOW: f32 = 1.0;
const EQUAL: f32 = 2.0;
const WINDOW: f32 = 3.0;
const RISES: f32 = 4.0;
const FALLS: f32 = 5.0;

/// Frames in the harness renders.
const FRAMES: usize = 400;

/// A ramp from −1 to 1 over [`FRAMES`], with frame 300 exactly on 0.5, so
/// it crosses each level the tests use once, upward.
fn ramp(frame: usize) -> f32 {
    -1.0 + 2.0 * frame as f32 / FRAMES as f32
}

/// Compare's gate for A on [`ramp`], in `mode` with Threshold at
/// `threshold` and Width 0.1, B unpatched, checked at every block size.
fn gate_with_no_cable(mode: f32, threshold: f32) -> Vec<f32> {
    let render = Harness::new(&COMPARE)
        .frames(FRAMES)
        .input(input!(COMPARE, "a"), Signal::from_fn(ramp))
        .param(param!(COMPARE, "mode"), mode)
        .param(param!(COMPARE, "threshold"), threshold)
        .check_block_sizes();
    render.output(output!(COMPARE, "gate")).to_vec()
}

/// What each mode gives for the ramp against `level`, worked out from the
/// mode table with no hysteresis: the level tests, then one pulse on the
/// frame where the ramp first passes the level.
fn expected(mode: f32, level: f32) -> Vec<f32> {
    let crossing = (0..FRAMES).find(|&i| ramp(i) > level);
    (0..FRAMES)
        .map(|i| {
            let a = ramp(i);
            let high = match mode {
                ABOVE => a > level,
                BELOW => a < level,
                EQUAL => (a - level).abs() <= 0.00001,
                WINDOW => (a - level).abs() <= 0.1,
                RISES => Some(i) == crossing && i > 0,
                _ => false,
            };
            f32::from(u8::from(high))
        })
        .collect()
}

/// With nothing in B, each mode compares A with Threshold: at −0.5, 0, and
/// 0.5, the gate is the one the mode table gives for that level.
#[test]
fn with_no_cable_each_mode_compares_a_with_threshold() {
    for threshold in [-0.5, 0.0, 0.5] {
        for mode in [ABOVE, BELOW, EQUAL, WINDOW, RISES] {
            assert_eq!(
                gate_with_no_cable(mode, threshold),
                expected(mode, threshold),
                "mode {mode}, threshold {threshold}"
            );
        }
        // An upward ramp never falls past the level.
        assert!(gate_with_no_cable(FALLS, threshold).iter().all(|g| *g == 0.0));
    }
}

/// With a cable in B, the level is B plus Threshold: B at 0.2 and
/// Threshold at 0.3 compare A with 0.5, in Above and in Window.
#[test]
fn with_a_cable_the_level_is_b_plus_threshold() {
    for mode in [ABOVE, WINDOW] {
        let render = Harness::new(&COMPARE)
            .frames(FRAMES)
            .input(input!(COMPARE, "a"), Signal::from_fn(ramp))
            .input(input!(COMPARE, "b"), Signal::constant(0.2))
            .param(param!(COMPARE, "mode"), mode)
            .param(param!(COMPARE, "threshold"), 0.3)
            .check_block_sizes();
        assert_eq!(
            render.output(output!(COMPARE, "gate")),
            &expected(mode, 0.5)[..],
            "mode {mode}"
        );
    }
}

/// Threshold is read each frame: moved mid-render, the gate follows on
/// that frame, at every block size.
#[test]
fn threshold_is_read_each_frame() {
    let render = Harness::new(&COMPARE)
        .frames(FRAMES)
        .input(input!(COMPARE, "a"), Signal::constant(0.3))
        .param(param!(COMPARE, "threshold"), 0.0)
        .param_at(100.0 / f64::from(SAMPLE_RATE), param!(COMPARE, "threshold"), 0.5)
        .check_block_sizes();
    let gate = render.output(output!(COMPARE, "gate"));
    assert!(gate[..100].iter().all(|g| *g == 1.0), "0.3 is above 0");
    assert!(gate[100..].iter().all(|g| *g == 0.0), "0.3 is below 0.5");
}

/// An engine with no output stage, past its fade-in.
fn engine() -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let mut silence = [0.0; 1024];
    parts.engine.process(&mut silence.clone(), &mut silence);
    parts
}

/// A Constant at `value`.
fn constant(parts: &mut EngineParts, value: f32) -> ModuleId {
    let c = &mut parts.controller;
    let module = c.add_module(&math::CONSTANT).unwrap();
    c.set(module, param!(math::CONSTANT, "value"), value).unwrap();
    module
}

/// A Compare in `mode` with Threshold at 0.5, A from a Constant at 0.3,
/// its gate to the audio output, and a Constant at 0.6 not yet patched.
fn compare_at_half(parts: &mut EngineParts, mode: f32) -> (ModuleId, ModuleId) {
    let a = constant(parts, 0.3);
    let b = constant(parts, 0.6);
    let c = &mut parts.controller;
    let compare = c.add_module(&COMPARE).unwrap();
    c.set(compare, param!(COMPARE, "mode"), mode).unwrap();
    c.set(compare, param!(COMPARE, "threshold"), 0.5).unwrap();
    c.connect_ports(a, output!(math::CONSTANT, "out"), compare, input!(COMPARE, "a"))
        .unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(compare, output!(COMPARE, "gate"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    (compare, b)
}

/// Plays `frames` frames in blocks of `block` and returns the left side.
fn play(parts: &mut EngineParts, frames: usize, block: usize) -> Vec<f32> {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    let mut at = 0;
    while at < frames {
        let n = block.min(frames - at);
        parts.engine.process(&mut left[at..at + n], &mut right[at..at + n]);
        at += n;
    }
    left
}

/// The navigator's case: Threshold 0.5, A steady at 0.3, a constant 0.6
/// plugged into B and pulled again. The level moves from 0.5 to 1.1 and
/// back, never under 0.3, so Above stays low and Rises and Falls never
/// fire, through both 5 ms fades, at every block size.
#[test]
fn plugging_or_pulling_b_fires_nothing() {
    for mode in [ABOVE, RISES, FALLS] {
        for block in BLOCKS {
            let mut parts = engine();
            let (compare, b) = compare_at_half(&mut parts, mode);
            let mut gate = play(&mut parts, 1_000, block);
            let c = &mut parts.controller;
            c.connect_ports(b, output!(math::CONSTANT, "out"), compare, input!(COMPARE, "b"))
                .unwrap();
            c.commit().unwrap();
            gate.extend(play(&mut parts, 1_000, block));
            let c = &mut parts.controller;
            let b_in = c.input(compare, input!(COMPARE, "b")).unwrap();
            c.disconnect(b_in).unwrap();
            c.commit().unwrap();
            gate.extend(play(&mut parts, 1_000, block));
            assert!(gate.iter().all(|g| *g == 0.0), "mode {mode}, block {block}");
        }
    }
}

/// An assignment on Threshold moves the level: A at 0.3 is above a
/// Threshold of 0, and below it once a Constant at 1 at full depth lifts
/// the level to the top of its range, the same at every block size.
#[test]
fn a_modulated_threshold_moves_the_level() {
    for (depth, gate) in [(0.0, 1.0), (1.0, 0.0)] {
        for block in BLOCKS {
            let mut parts = engine();
            let a = constant(&mut parts, 0.3);
            let amount = constant(&mut parts, 1.0);
            let c = &mut parts.controller;
            let compare = c.add_module(&COMPARE).unwrap();
            c.connect_ports(a, output!(math::CONSTANT, "out"), compare, input!(COMPARE, "a"))
                .unwrap();
            c.assign(
                amount,
                output!(math::CONSTANT, "out"),
                compare,
                param!(COMPARE, "threshold"),
                depth,
            )
            .unwrap();
            let out = c.add_module(&io::AUDIO_OUT).unwrap();
            c.connect_ports(compare, output!(COMPARE, "gate"), out, input!(io::AUDIO_OUT, "in"))
                .unwrap();
            c.commit().unwrap();
            let played = play(&mut parts, 1_024, block);
            assert_eq!(played[1_023], gate, "depth {depth}, block {block}");
        }
    }
}
