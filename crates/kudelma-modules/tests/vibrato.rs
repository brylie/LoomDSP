//! The built-in Vibrato (MT-MOD-04; sub-patches.md, Built-in abstractions):
//! nothing moves until the delay after a note has passed, then the wobble
//! fades in to its full width, which Amount and the depth input set. The
//! Vibrato is the one in `patch-library/patches/vibrato.ron`, which a test in
//! `kudelma-app` keeps equal to the built-in file.

use crate::common;

use common::{Note, SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_patch::{Patch, PatchCable};

const FRAMES: usize = 96_000;
const NOTE: Note = Note {
    note: 60,
    on: 0,
    off: FRAMES,
};
/// One semitone as a pitch value, 1/120 (ADR-0009).
const SEMITONE: f32 = 1.0 / 120.0;

/// The example patch with Vibrato's output sent straight to the audio
/// output, so the render is the pitch offset itself. With `wheel` false
/// the depth input is left unpatched, so it reads its normal of 1.
fn vibrato_out(wheel: bool, amount: Option<f32>) -> Vec<f32> {
    let mut patch = common::load_patch(&patch_path("vibrato.ron"));
    patch
        .cables
        .retain(|c| c.to.0 != 8 && (wheel || c.to != (3, "depth".to_string())));
    patch.cables.push(PatchCable {
        from: (3, "out".into()),
        to: (8, "in".into()),
    });
    if let Some(amount) = amount {
        let tile = patch.modules.iter_mut().find(|m| m.id == 3).unwrap();
        tile.params.insert("amount".into(), amount.into());
    }
    play(&patch)
}

/// The left channel of `patch` for one held note, output safety off.
fn play(patch: &Patch) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    render(&mut parts, FRAMES, 512, &[NOTE]).0
}

/// The largest size of `samples`.
fn peak(samples: &[f32]) -> f32 {
    // A NaN would vanish in `max` and read as silence.
    assert!(samples.iter().all(|x| x.is_finite()), "a sample is not finite");
    samples.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// For the 0.3 s delay the pitch stays put; once the 0.5 s fade is over,
/// the wobble swings a quarter of a semitone each way, the default Amount
/// of 0.25 of Span's 1 semitone.
#[test]
fn the_vibrato_waits_then_fades_in() {
    let out = vibrato_out(false, None);
    let second = SAMPLE_RATE as usize;
    assert!(
        peak(&out[..second / 4]) < 1e-6,
        "silent in the delay: {}",
        peak(&out[..second / 4])
    );
    let early = peak(&out[second * 35 / 100..second * 45 / 100]);
    let full = peak(&out[second * 3 / 2..]);
    assert!(early > 0.0 && early < full * 0.5, "it fades in: {early} then {full}");
    let want = 0.25 * SEMITONE;
    assert!((full - want).abs() < want * 0.02, "full width {full}, want {want}");
}

/// Amount scales the width, and a depth input of 0 (the mod wheel at rest)
/// stops the wobble.
#[test]
fn amount_and_depth_set_the_width() {
    let second = SAMPLE_RATE as usize;
    let full = peak(&vibrato_out(false, Some(1.0))[second * 3 / 2..]);
    assert!((full - SEMITONE).abs() < SEMITONE * 0.02, "{full}");
    assert!(
        peak(&vibrato_out(true, Some(1.0))) < 1e-9,
        "a wheel at rest gives no vibrato"
    );
}
