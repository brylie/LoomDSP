//! A module added with values other than its built-in ones starts at them,
//! with no glide (live patching spec, rule 7, issue #230). The controller
//! holds a new module until the commit, sets its values directly, and calls
//! `reset()` once before it goes to the engine. Paste, duplicate, undo of a
//! delete, and loading a patch all add modules this way.

use kudelma_core::{EngineConfig, EngineParts, OutputSafety, ProbeKind, create_engine, input, output, param};
use kudelma_modules::filter::SVF;
use kudelma_modules::{filter, io, level, math, osc};
use kudelma_test::{Harness, Signal};

const SAMPLE_RATE: f32 = 48_000.0;

/// Frames rendered after the commit.
const FRAMES: usize = 1_024;

/// An engine with every built-in module and no output safety.
fn engine() -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        scope_capacity: 4_096,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    create_engine(kudelma_modules::registry(), config)
}

/// Host buffer sizes the tests run at (rule 7 asks for these).
const BLOCKS: [usize; 3] = [1, 77, 512];

/// Runs the engine for `frames` frames in buffers of up to `block`.
fn run(parts: &mut EngineParts, frames: usize, block: usize) {
    let mut left = vec![0.0; block];
    let mut right = vec![0.0; block];
    let mut done = 0;
    while done < frames {
        let n = block.min(frames - done);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        done += n;
    }
}

/// A Constant at 0.5 feeding input `port` of a new `kind` with `param` set
/// to `value`, added after the engine has played for a while, as a paste
/// would add it. Returns what output `output` of the new module played
/// from its first frame, in host buffers of `block` frames.
fn added_while_playing(
    param: kudelma_core::ParamKey,
    value: f32,
    port: kudelma_core::InputKey,
    output: kudelma_core::OutputKey,
    block: usize,
) -> Vec<f32> {
    let mut parts = engine();
    // Something plays first, so the new modules join a running engine.
    let running = parts.controller.add_module(&osc::OSCILLATOR).unwrap();
    let speaker = parts.controller.add_module(&io::AUDIO_OUT).unwrap();
    let out = parts
        .controller
        .output(running, output!(osc::OSCILLATOR, "out"))
        .unwrap();
    let left = parts.controller.input(speaker, input!(io::AUDIO_OUT, "in")).unwrap();
    parts.controller.connect(out, left).unwrap();
    parts.controller.commit().unwrap();
    run(&mut parts, 4_800, block);

    let c = &mut parts.controller;
    let constant = c.add_module(&math::CONSTANT).unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), 0.5).unwrap();
    let module = c.add_module(param.descriptor()).unwrap();
    // `set_params`, as paste and undo set a module's values.
    // Ranges first, as paste sets them, so the range does not clamp the value.
    let descriptor = c.graph().node(module).unwrap().descriptor;
    let index = c.param(module, param).unwrap();
    if let Some(&range) = descriptor.params[index]
        .options
        .ranges
        .iter()
        .find(|r| (r.min..=r.max).contains(&value))
    {
        c.set_range(module, index, range).unwrap();
    }
    c.set_params(module, &[(index, value)]).unwrap();
    let from = c.output(constant, output!(math::CONSTANT, "out")).unwrap();
    let to = c.input(module, port).unwrap();
    c.connect(from, to).unwrap();
    let probe = c
        .add_probe(c.output(module, output).unwrap(), ProbeKind::Scope)
        .unwrap();
    c.commit().unwrap();
    run(&mut parts, FRAMES, block);
    let mut samples = Vec::new();
    for chunk in parts.telemetry.scope() {
        if chunk.probe == probe {
            samples.extend_from_slice(chunk.samples());
        }
    }
    assert_eq!(samples.len(), FRAMES);
    samples
}

/// Scale with depth 3 plays 3 times its input from its first frame, not a
/// glide up from its built-in depth of 1.
#[test]
fn a_new_scale_starts_at_its_factor() {
    for block in BLOCKS {
        let out = added_while_playing(
            param!(level::SCALE, "depth"),
            3.0,
            input!(level::SCALE, "in"),
            output!(level::SCALE, "out"),
            block,
        );
        assert!(out.iter().all(|&x| x == 1.5), "block {block}: {:?}", &out[..8]);
    }
}

/// A Multimode Filter at 200 Hz plays from its first frame what a new instance at
/// 200 Hz plays in the harness, which starts settled. Without the reset it
/// would sweep down from its built-in 1000 Hz for about 10 ms.
#[test]
fn a_new_svf_starts_at_its_cutoff() {
    let settled = Harness::new(&SVF)
        .frames(FRAMES)
        .param(param!(SVF, "cutoff"), 200.0)
        .input(input!(SVF, "in"), Signal::constant(0.5))
        .render();
    for block in BLOCKS {
        let out = added_while_playing(
            param!(filter::SVF, "cutoff"),
            200.0,
            input!(filter::SVF, "in"),
            output!(filter::SVF, "low_pass"),
            block,
        );
        assert_eq!(out, settled.output(output!(SVF, "low_pass")), "block {block}");
    }
}
