//! Clock to Phase, Step Select, and the modules they are played with, in the
//! engine (clock.md, arrangement.md). Each patch takes its input from Audio In,
//! so a test says on which frame each trigger comes.

use loom_core::audio_input::input_ring;
use loom_core::signal::{EdgeDetector, trigger};
use loom_core::{Controller, EngineConfig, ModuleId, ProbeKind, create_engine};

/// The block sizes every test here runs at.
const BLOCKS: [usize; 3] = [1, 77, 512];

/// An input of `frames` frames with a trigger on each frame in `at`.
fn triggers(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| trigger(at.contains(&i))).collect()
}

/// The frames where a gate rises.
fn rises(gate: &[f32]) -> Vec<usize> {
    let mut edge = EdgeDetector::new();
    (0..gate.len()).filter(|&i| edge.rising(gate[i])).collect()
}

/// Plays a patch in blocks of `block`. `build` adds it after the Audio In it is
/// given, and names the outputs to read. Returns the samples of each.
fn play(
    block: usize,
    input: &[f32],
    build: impl Fn(&mut Controller, ModuleId) -> Vec<(ModuleId, &'static str)>,
) -> Vec<Vec<f32>> {
    let mut parts = create_engine(
        loom_modules::registry(),
        EngineConfig {
            max_block: 512,
            ..EngineConfig::with_sample_rate(48_000.0)
        },
    );
    let (mut writer, reader) = input_ring(input.len(), 1);
    for &x in input {
        assert!(writer.push([x; 8]));
    }
    let c = &mut parts.controller;
    c.set_audio_input(Some(reader)).unwrap();
    let source = c.add_module("loom.io.audio-in").unwrap();
    let outputs = build(c, source);
    let probes: Vec<_> = outputs
        .iter()
        .map(|&(module, name)| {
            let port = c.output_ref(module, name).unwrap();
            c.add_probe(port, ProbeKind::Scope).unwrap()
        })
        .collect();
    c.commit().unwrap();
    let mut samples = vec![Vec::new(); probes.len()];
    let (mut left, mut right) = (vec![0.0; block], vec![0.0; block]);
    let mut done = 0;
    while done < input.len() {
        let n = block.min(input.len() - done);
        parts.engine.process(&mut left[..n], &mut right[..n]);
        done += n;
        for chunk in parts.telemetry.scope() {
            let index = probes.iter().position(|&id| id == chunk.probe).unwrap();
            samples[index].extend_from_slice(chunk.samples());
        }
    }
    for samples in &samples {
        assert_eq!(samples.len(), input.len());
    }
    samples
}

/// Clock to Phase, then Phase Scale ×4 and Phase Trigger, fires four times per
/// clock trigger, on the clock's own frames and at the quarters between (spec,
/// clock.md acceptance).
#[test]
fn a_clock_is_multiplied_by_four() {
    let ticks: Vec<usize> = (0..10).map(|n| 100 + 1_000 * n).collect();
    let input = triggers(9_500, &ticks);
    for block in BLOCKS {
        let out = play(block, &input, |c, source| {
            let phase = c.add_module("loom.phase.from-clock").unwrap();
            let scale = c.add_module("loom.phase.scale").unwrap();
            let fire = c.add_module("loom.phase.trigger").unwrap();
            c.set_param_named(scale, "multiply", 4.0).unwrap();
            c.connect_named(source, "out", phase, "clock").unwrap();
            c.connect_named(phase, "phase", scale, "phase").unwrap();
            c.connect_named(scale, "phase", fire, "phase").unwrap();
            vec![(fire, "trigger"), (phase, "running")]
        });
        // The first frame fires because the phase is exactly 0 there, and the
        // second trigger finds it still at 0. From then on, every 250 samples.
        let expected: Vec<usize> = [0].into_iter().chain((1_350..9_500).step_by(250)).collect();
        assert_eq!(rises(&out[0]), expected, "block {block}");
        assert_eq!(rises(&out[1]), [1_100], "block {block}");
    }
}
