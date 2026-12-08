//! The built-in Euclidean rings (MT-GATE-04; logic-and-gate-tools.md,
//! Euclidean rings): each ring's trigger and gate are the same, bit for bit,
//! as a lone Euclidean Rhythm with that ring's settings on the bar phase.
//! The rings are the ones in `examples/patches/euclidean-rings.ron`, which a
//! test in `loom-app` keeps equal to the built-in file.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use loom_core::{EngineConfig, OutputSafety, create_engine};
use loom_patch::{Patch, PatchCable, PatchModule};

/// One bar and a half at 120 BPM in 4/4, so every hit of the bar plays and
/// the loop starts again.
const FRAMES: usize = 144_000;

/// The ids of the example's Transport and rings instance, and the id given
/// to the Audio Out.
const TRANSPORT: u32 = 1;
const RINGS: u32 = 2;
const OUT: u32 = 99;

/// The example's Transport, with an Audio Out fed from `from`, plus `extra`.
fn patch_with(from: (u32, &str), extra: Option<PatchModule>) -> Patch {
    let mut patch = common::load_patch(&patch_path("euclidean-rings.ron"));
    patch
        .modules
        .retain(|m| m.id == TRANSPORT || (extra.is_none() && m.id == RINGS));
    patch.modules.extend(extra);
    patch.modules.push(PatchModule::new(OUT, "loom.io.audio-out@1"));
    patch.cables = vec![PatchCable {
        from: (from.0, from.1.to_string()),
        to: (OUT, "in".to_string()),
    }];
    patch.modulation.clear();
    patch
}

/// The left channel of `patch` in buffers of `block`, output safety off.
fn play(patch: &Patch, block: usize) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(loom_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    render(&mut parts, FRAMES, block, &[]).0
}

/// A lone Euclidean Rhythm with ring `ring`'s settings, read from the
/// rings' definition.
fn lone_ring(ring: usize) -> PatchModule {
    let patch = common::load_patch(&patch_path("euclidean-rings.ron"));
    let definition = patch.subpatches.get("euclidean rings").expect("the definition");
    let label = format!("Ring {ring}");
    let inner = definition
        .modules
        .iter()
        .find(|m| m.label.as_deref() == Some(label.as_str()))
        .expect("the ring");
    let mut module = PatchModule::new(RINGS, "loom.gate.euclidean@1");
    module.params = inner.params.clone();
    module
}

/// Each ring's trigger and gate equal a lone Euclidean Rhythm's, at block
/// sizes 1 and 512, and each ring plays.
#[test]
fn each_ring_is_a_euclidean_rhythm_on_the_bar() {
    for ring in 1..=4 {
        for (port, inner) in [(format!("trigger{ring}"), "trigger"), (format!("gate{ring}"), "gate")] {
            let ours = play(&patch_with((RINGS, &port), None), 512);
            assert!(ours.iter().any(|&v| v > 0.5), "{port} plays");
            let lone = play(&patch_with((RINGS, inner), Some(lone_ring(ring))), 512);
            assert_eq!(ours, lone, "{port}");
        }
    }
    let port = "trigger3";
    assert_eq!(
        play(&patch_with((RINGS, port), None), 1),
        play(&patch_with((RINGS, port), None), 512)
    );
}
