//! The built-in Envelope filter (MT-FX-15; sub-patches.md, Built-in
//! abstractions): a band-pass filter whose cutoff rises with the input's
//! level and with a pedal. The Envelope filter is the one in
//! `patch-library/patches/envelope-filter.ron`, which a test in `kudelma-app` keeps
//! equal to the built-in file.

use crate::common;

use common::{SAMPLE_RATE, patch_path};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_modules::{level, math, osc};
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// One second of frames.
const FRAMES: usize = SAMPLE_RATE as usize;

/// Semitones above middle C (261.63 Hz) of 1200 Hz, two octaves above the
/// 300 Hz cutoff, and of 4800 Hz, four octaves above it.
const TWO_OCTAVES_UP: f32 = 26.38;
const FOUR_OCTAVES_UP: f32 = 50.38;
/// Semitones above middle C of 300 Hz, the cutoff.
const CENTRE: f32 = 2.37;

/// The ids of the Envelope filter tile, the Audio Out, and the Transport in
/// the example, and the ids given to the test's pitch, sine, level, and
/// pedal modules.
const TILE: u32 = 5;
const OUT: u32 = 7;
const TRANSPORT: u32 = 8;
const PITCH: u32 = 20;
const SINE: u32 = 21;
const LEVEL: u32 = 22;
const PEDAL: u32 = 23;

/// A wire from one port to another.
fn cable(from: (u32, &str), to: (u32, &str)) -> PatchCable {
    PatchCable {
        from: (from.0, from.1.to_string()),
        to: (to.0, to.1.to_string()),
    }
}

/// A module of `kind` with `id` and one parameter set.
fn module(id: u32, kind: String, param: &str, value: f32) -> PatchModule {
    let mut module = PatchModule::new(id, kind);
    module.params.insert(param.into(), value.into());
    module
}

/// The example's Envelope filter alone, fed a sine `semitones` above
/// middle C at linear gain `gain` and, when `pedal` is `Some`, a Constant
/// into its sweep input, with `params` set on the tile. Returns the left
/// channel of the audio output.
fn filtered(semitones: f32, gain: f32, pedal: Option<f32>, params: &[(&str, f32)]) -> Vec<f32> {
    let mut patch = common::load_patch(&patch_path("envelope-filter.ron"));
    patch.modules.retain(|m| [TILE, OUT, TRANSPORT].contains(&m.id));
    let tile = patch.modules.iter_mut().find(|m| m.id == TILE).expect("the tile");
    for &(name, value) in params {
        tile.params.insert(name.into(), value.into());
    }
    patch.modules.extend([
        module(PITCH, math::PITCH_CONSTANT.kind(), "semitones", semitones),
        PatchModule::new(SINE, osc::OSCILLATOR.kind()),
        module(LEVEL, level::AMP.kind(), "gain", gain),
    ]);
    patch.cables = vec![
        cable((PITCH, "out"), (SINE, "pitch")),
        cable((SINE, "out"), (LEVEL, "in")),
        cable((LEVEL, "out"), (TILE, "in")),
        cable((TILE, "out"), (OUT, "in")),
    ];
    if let Some(value) = pedal {
        patch.modules.push(module(PEDAL, math::CONSTANT.kind(), "value", value));
        patch.cables.push(cable((PEDAL, "out"), (TILE, "sweep")));
    }
    play(&patch)
}

/// The left channel of `patch` over [`FRAMES`], output safety off.
fn play(patch: &Patch) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    common::render(&mut parts, FRAMES, 512, &[]).0
}

/// The largest size in the last half of `samples`, once the follower and
/// the filter have settled.
fn settled_peak(samples: &[f32]) -> f32 {
    assert!(samples.iter().all(|x| x.is_finite()), "a sample is not finite");
    samples[samples.len() / 2..].iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// A tone two octaves above the 300 Hz cutoff is quiet when it is soft,
/// and louder when it is loud, since a loud input opens the filter toward
/// it: the auto-wah.
#[test]
fn a_louder_input_opens_the_filter() {
    let soft = settled_peak(&filtered(TWO_OCTAVES_UP, 0.01, None, &[])) / 0.01;
    let loud = settled_peak(&filtered(TWO_OCTAVES_UP, 0.8, None, &[])) / 0.8;
    assert!(loud > soft * 2.0, "gain at 1200 Hz: soft {soft}, loud {loud}");
}

/// With amount 0 the level no longer moves the filter, and a pedal at
/// its top opens it four octaves, to 4.8 kHz: a 4.8 kHz tone passes near
/// the band's peak, and with the pedal at rest it does not.
#[test]
fn the_pedal_opens_the_filter_four_octaves() {
    let still = [("amount", 0.0)];
    let rest = settled_peak(&filtered(FOUR_OCTAVES_UP, 0.5, Some(0.0), &still)) / 0.5;
    let full = settled_peak(&filtered(FOUR_OCTAVES_UP, 0.5, Some(1.0), &still)) / 0.5;
    assert!(
        full > rest * 4.0,
        "gain at 4.8 kHz: pedal at rest {rest}, at its top {full}"
    );
    assert!(full > 0.5, "the band's peak passes: {full}");
}

/// At the defaults the band's peak and the inner trim cancel: a tone at
/// the 300 Hz centre, with amount 0 so the level does not move the
/// filter, comes out at its own level within 0.5 dB.
#[test]
fn a_tone_at_the_centre_keeps_its_level() {
    let gain = settled_peak(&filtered(CENTRE, 0.5, None, &[("amount", 0.0)])) / 0.5;
    assert!((gain.log10() * 20.0).abs() < 0.5, "gain at the centre: {gain}");
}
