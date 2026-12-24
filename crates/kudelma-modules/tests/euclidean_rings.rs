//! The built-in Euclidean rings (MT-GATE-04; logic-and-gate-tools.md,
//! Euclidean rings): each ring's trigger and gate are the same, bit for bit,
//! as a lone Euclidean Rhythm with that ring's settings on the bar phase.
//! The rings are the ones in `patch-library/patches/euclidean-rings.ron`, which a
//! test in `kudelma-app` keeps equal to the built-in file.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_modules::{gate, io};
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// One bar and a half at 120 BPM in 4/4, so every hit of the bar plays and
/// the loop starts again.
const FRAMES: usize = 144_000;

/// The ids of the example's Transport and rings instance, and the id given
/// to the Audio Out.
const TRANSPORT: u32 = 1;
const RINGS: u32 = 2;
const OUT: u32 = 99;

/// Where the rings read their phase: the bar phase they read unpatched, or
/// a cable from the Transport's beat phase.
#[derive(Clone, Copy, Debug)]
enum Phase {
    Unpatched,
    Beat,
}

/// The example's Transport, with an Audio Out fed from `from`, plus `extra`,
/// reading `phase`.
fn patch_with(from: (u32, &str), extra: Option<PatchModule>, phase: Phase) -> Patch {
    let mut patch = common::load_patch(&patch_path("euclidean-rings.ron"));
    patch
        .modules
        .retain(|m| m.id == TRANSPORT || (extra.is_none() && m.id == RINGS));
    patch.modules.extend(extra);
    patch.modules.push(PatchModule::new(OUT, io::AUDIO_OUT.kind()));
    patch.cables = vec![PatchCable {
        from: (from.0, from.1.to_string()),
        to: (OUT, "in".to_string()),
    }];
    if let Phase::Beat = phase {
        patch.cables.push(PatchCable {
            from: (TRANSPORT, "beat_phase".to_string()),
            to: (RINGS, "phase".to_string()),
        });
    }
    patch.modulation.clear();
    patch
}

/// The left channel of `patch` in buffers of `block`, output safety off.
fn play(patch: &Patch, block: usize) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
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
    let mut module = PatchModule::new(RINGS, gate::EUCLID.kind());
    module.params = inner.params.clone();
    module
}

/// Each ring's trigger and gate equal a lone Euclidean Rhythm's, on the bar
/// phase it reads unpatched and on a beat phase in a cable, and each ring
/// plays.
#[test]
fn each_ring_is_a_euclidean_rhythm() {
    for phase in [Phase::Unpatched, Phase::Beat] {
        for ring in 1..=4 {
            for (port, inner) in [(format!("trigger{ring}"), "trigger"), (format!("gate{ring}"), "gate")] {
                let ours = play(&patch_with((RINGS, &port), None, phase), 512);
                assert!(ours.iter().any(|&v| v > 0.5), "{port} plays, {phase:?}");
                let lone = play(&patch_with((RINGS, inner), Some(lone_ring(ring)), phase), 512);
                assert_eq!(ours, lone, "{port}, {phase:?}");
            }
        }
    }
    // The cable reaches the rings: a beat phase plays a bar's hits in a beat.
    let on = |phase| play(&patch_with((RINGS, "trigger1"), None, phase), 512);
    assert_ne!(on(Phase::Beat), on(Phase::Unpatched), "the cable in phase is read");
}

/// A ring gives the same output at block sizes 1, 77, and 512.
#[test]
fn the_rings_are_the_same_at_every_block_size() {
    let patch = patch_with((RINGS, "trigger3"), None, Phase::Unpatched);
    let first = play(&patch, 512);
    for block in [1, 77] {
        assert_eq!(play(&patch, block), first, "block {block}");
    }
}

/// Each ring has its own length: a ring's gate with `ring N length` set falls
/// as a lone Euclidean Rhythm's does with that length, and the other rings
/// keep theirs.
#[test]
fn each_ring_has_its_own_length() {
    for ring in 1..=4 {
        let mut patch = patch_with((RINGS, &format!("gate{ring}")), None, Phase::Unpatched);
        let rings = patch.modules.iter_mut().find(|m| m.id == RINGS).expect("the rings");
        rings.params.insert(format!("ring {ring} length"), 0.25_f32.into());
        let ours = play(&patch, 512);
        let mut lone = lone_ring(ring);
        lone.params.insert("length".to_string(), 0.25_f32.into());
        assert_eq!(
            ours,
            play(&patch_with((RINGS, "gate"), Some(lone), Phase::Unpatched), 512),
            "ring {ring}"
        );
        let full = play(
            &patch_with((RINGS, &format!("gate{ring}")), None, Phase::Unpatched),
            512,
        );
        assert!(
            ours.iter().filter(|&&v| v > 0.5).count() < full.iter().filter(|&&v| v > 0.5).count(),
            "ring {ring}'s length shortens its gate"
        );
        // The other rings keep their own length, the default.
        for other in (1..=4).filter(|&other| other != ring) {
            let port = format!("gate{other}");
            let mut set = patch_with((RINGS, &port), None, Phase::Unpatched);
            let rings = set.modules.iter_mut().find(|m| m.id == RINGS).expect("the rings");
            rings.params.insert(format!("ring {ring} length"), 0.25_f32.into());
            let default = play(&patch_with((RINGS, &port), None, Phase::Unpatched), 512);
            assert_eq!(play(&set, 512), default, "ring {ring}'s length leaves ring {other}");
        }
    }
}
