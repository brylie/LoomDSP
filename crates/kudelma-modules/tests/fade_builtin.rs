//! The built-in Fade (MT-ARR-06; arrangement.md, Fade): faded in when the
//! patch opens, then flipped between fading out and fading in by each cue,
//! on both sides of a stereo signal, with Recording high while any sound
//! comes through. The definition is the one in `patch-library/patches/fade.ron`,
//! which a test in `kudelma-app` keeps equal to the built-in file.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_modules::{clock, io, math, mix};
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// Five seconds.
const FRAMES: usize = 240_000;

/// One second in frames.
const SECOND: usize = 48_000;

/// The ids of the Fade tile and the Transport in the example, and the ids
/// given to the test's cue Clock, its two constant sides, its Join, and
/// its Audio Out.
const TILE: u32 = 3;
const TRANSPORT: u32 = 6;
const CUE: u32 = 90;
const LEFT: u32 = 91;
const RIGHT: u32 = 92;
const JOIN: u32 = 93;
const OUT: u32 = 99;

/// A wire from one port to another.
fn cable(from: (u32, &str), to: (u32, &str)) -> PatchCable {
    PatchCable {
        from: (from.0, from.1.to_string()),
        to: (to.0, to.1.to_string()),
    }
}

/// A constant module with `id` holding `value`.
fn constant(id: u32, value: f32) -> PatchModule {
    let mut module = PatchModule::new(id, math::CONSTANT.kind());
    module.params.insert("value".into(), value.into());
    module
}

/// The example's Fade, fed a stereo pair of constants (0.5 left, -0.25
/// right), cued at 0 s, 2 s, and 4 s by a Clock of one bar at 120 BPM, with
/// fade in 0.5 s and fade out 0.5 s. The cue at 0 s fades it out as it
/// opens, the one at 2 s in, and the one at 4 s out again. With
/// `recording`, the left side of the output is the Recording gate instead
/// of the sound.
fn patch(recording: bool) -> Patch {
    let mut patch = common::load_patch(&patch_path("fade.ron"));
    patch.modules.retain(|m| m.id == TILE || m.id == TRANSPORT);
    let tile = patch.modules.iter_mut().find(|m| m.id == TILE).expect("the tile");
    tile.params.insert("fade in".into(), 0.5_f32.into());
    tile.params.insert("fade out".into(), 0.5_f32.into());
    let mut cue = PatchModule::new(CUE, clock::CLOCK.kind());
    cue.params.insert("note".into(), "1 bar".into());
    patch.modules.extend([
        cue,
        constant(LEFT, 0.5),
        constant(RIGHT, -0.25),
        PatchModule::new(JOIN, mix::JOIN.kind()),
        PatchModule::new(OUT, io::AUDIO_OUT.kind()),
    ]);
    patch.cables = vec![
        cable((LEFT, "out"), (JOIN, "left")),
        cable((RIGHT, "out"), (JOIN, "right")),
        cable((JOIN, "out"), (TILE, "in")),
        cable((CUE, "trigger"), (TILE, "cue")),
    ];
    let out = if recording { "recording" } else { "out" };
    patch.cables.push(cable((TILE, out), (OUT, "in")));
    patch
}

/// Both sides of the output, in buffers of 512.
fn play(patch: &Patch) -> (Vec<f32>, Vec<f32>) {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    let out = render(&mut parts, FRAMES, 512, &[]);
    assert!(
        out.0.iter().chain(&out.1).all(|x| x.is_finite()),
        "a sample is not finite"
    );
    out
}

/// A cue fades both sides in over Fade in to their full level, and the
/// next fades them out to silence over Fade out, never jumping.
#[test]
fn the_fade_goes_in_on_one_cue_and_out_on_the_next() {
    let (left, right) = play(&patch(false));
    assert!(left[SECOND].abs() < 1e-6, "out after the first cue: {}", left[SECOND]);
    let full = SECOND * 2 + SECOND * 3 / 4;
    assert!((left[full] - 0.5).abs() < 1e-4, "left at full: {}", left[full]);
    assert!((right[full] + 0.25).abs() < 1e-4, "right at full: {}", right[full]);
    let quarter = SECOND * 2 + SECOND / 8;
    assert!(
        left[quarter] > 0.0 && left[quarter] < 0.25,
        "a quarter of the way in, well below full: {}",
        left[quarter]
    );
    let after = SECOND * 4 + SECOND * 3 / 4;
    assert!(
        left[after].abs() < 1e-6 && right[after].abs() < 1e-6,
        "silent after the fade out"
    );
    for pair in left.windows(2) {
        assert!((pair[1] - pair[0]).abs() < 0.01, "no jump: {pair:?}");
    }
}

/// With no cue and no press it fades in when the patch opens, so a shared
/// patch plays by itself.
#[test]
fn the_fade_fades_in_when_the_patch_opens() {
    let mut patch = patch(false);
    patch.cables.retain(|c| c.to != (TILE, "cue".to_string()));
    let (left, _) = play(&patch);
    assert!(
        left[SECOND / 100] < 0.05,
        "it starts from silence: {}",
        left[SECOND / 100]
    );
    assert!((left[SECOND] - 0.5).abs() < 1e-4, "in at full level: {}", left[SECOND]);
}

/// Recording rises as a fade in starts and stays high until the fade out
/// has ended.
#[test]
fn recording_covers_the_whole_fade() {
    let (gate, _) = play(&patch(true));
    assert!(gate[SECOND].abs() < 0.5, "low while faded out");
    assert!(gate[SECOND * 2 + SECOND / 100] > 0.5, "high as the fade in starts");
    assert!(gate[SECOND * 4 + SECOND / 4] > 0.5, "high during the fade out");
    assert!(
        gate[SECOND * 4 + SECOND * 3 / 4] < 0.5,
        "low once the fade out has ended"
    );
}

/// A cue during a fade turns it round from where it is: with 3 s fades and
/// a cue every 2 s, the fade in from 2 s stops short of full at 4 s (two
/// thirds of the way, 20 dB below full on the even-in-decibels fade), then
/// falls from there, and never jumps.
#[test]
fn a_cue_during_a_fade_turns_it_round() {
    let mut patch = patch(false);
    let tile = patch.modules.iter_mut().find(|m| m.id == TILE).unwrap();
    tile.params.insert("fade in".into(), 3.0_f32.into());
    tile.params.insert("fade out".into(), 3.0_f32.into());
    let (left, _) = play(&patch);
    let turn = SECOND * 4;
    assert!(
        left[turn] > 0.01 && left[turn] < 0.45,
        "part way in at the third cue: {}",
        left[turn]
    );
    assert!(left[turn + SECOND / 2] < left[turn], "it falls after the cue");
    for pair in left.windows(2) {
        assert!((pair[1] - pair[0]).abs() < 0.01, "no jump: {pair:?}");
    }
}
