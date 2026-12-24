//! The built-in Drum voice (MT-SRC-09; sound-source-built-ins.md, Drum
//! voice): a pitched body that drops after the hit, a noise layer, and a
//! decay, restarted the same way at every strike. The voice is the kick in
//! `patch-library/patches/drum-voice.ron` (id 5), which a test in `kudelma-app`
//! keeps equal to the built-in file; here a MIDI note strikes it, and the
//! snare and hat are left out of the mix.

use crate::common;

use common::{Note, SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, create_engine};
use kudelma_modules::midi;
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// The kick's sub-patch instance in the example.
const KICK: u32 = 5;
/// The mixer the example's voices feed.
const MIXER: u32 = 8;
/// The MIDI note module this test adds to strike the kick.
const KEYS: u32 = 20;
/// The body's pitch: two octaves below middle C, which the unpatched pitch
/// input reads (C2, about 65.4 Hz).
const BODY_HZ: f32 = 261.625_58 / 4.0;

/// The example's kick alone into the mixer, struck by a MIDI note's gate,
/// with `values` set on its exposed controls.
fn kick(values: &[(&str, f32)]) -> Patch {
    let mut patch = common::load_patch(&patch_path("drum-voice.ron"));
    patch
        .cables
        .retain(|c| c.to.0 != KICK && (c.to.0 != MIXER || c.from.0 == KICK));
    patch.modules.push(PatchModule::new(KEYS, midi::NOTE_IN.kind()));
    patch.cables.push(PatchCable {
        from: (KEYS, "gate".into()),
        to: (KICK, "gate".into()),
    });
    let tile = patch
        .modules
        .iter_mut()
        .find(|m| m.id == KICK)
        .expect("the kick is in the example");
    for (name, value) in values {
        tile.params.insert((*name).to_string(), (*value).into());
    }
    patch
}

/// The left channel of `patch` for `frames` frames of `notes`, output
/// safety off.
fn play(patch: &Patch, frames: usize, notes: &[Note]) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    let out = render(&mut parts, frames, 512, notes).0;
    assert!(out.iter().all(|x| x.is_finite()), "a sample is not finite");
    out
}

/// One strike at frame 0, held for 0.1 s.
const STRIKE: Note = Note {
    note: 60,
    on: 0,
    off: 4_800,
};

/// The frame count of `seconds`.
fn frames(seconds: f32) -> usize {
    (seconds * SAMPLE_RATE) as usize
}

/// How many times `samples` crosses zero going up.
fn upward_crossings(samples: &[f32]) -> usize {
    samples.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
}

/// The largest size of `samples`.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// Nothing sounds before the first strike.
#[test]
fn it_is_silent_before_the_first_strike() {
    let late = Note {
        note: 60,
        on: 4_800,
        off: 9_600,
    };
    let out = play(&kick(&[]), frames(0.3), &[late]);
    assert!(
        peak(&out[..4_800]) < 1e-6,
        "before the strike it plays {}",
        peak(&out[..4_800])
    );
    assert!(peak(&out[4_800..]) > 0.1, "the strike sounds");
}

/// At the hit the pitch is high, and it falls to the body's pitch, two
/// octaves below the note: the kick's thump, then its tone.
#[test]
fn the_pitch_falls_from_the_hit_to_the_body() {
    let out = play(&kick(&[("decay", 2.0)]), frames(0.5), &[STRIKE]);
    // The body: count whole cycles over 0.15 s to 0.45 s.
    let body = &out[frames(0.15)..frames(0.45)];
    let hz = upward_crossings(body) as f32 / 0.3;
    assert!((hz - BODY_HZ).abs() <= 4.0, "the body plays {hz} Hz, not {BODY_HZ}");
    // The hit: in the first 20 ms a 65 Hz sine would cross upward once or
    // twice; three octaves of sweep make it cross many more times.
    let hit = upward_crossings(&out[..frames(0.02)]);
    assert!(hit >= 4, "the hit crosses upward {hit} times in 20 ms");
}

/// The default decay, 0.4 s, ends the hit: by 0.45 s it is 60 dB down.
#[test]
fn it_dies_away_after_its_decay() {
    let out = play(&kick(&[]), frames(0.6), &[STRIKE]);
    assert!(peak(&out) > 0.2, "the kick peaks at {}", peak(&out));
    let tail = peak(&out[frames(0.45)..]);
    assert!(tail < 1e-3, "after the decay it still plays {tail}");
}

/// Every strike starts the same: the body's phase restarts at the gate, so
/// two hits a while apart are the same wave, sample for sample, to within
/// what the filters' fading state leaves. Both hits come after the first
/// 0.1 s, when the parameters have finished gliding to their loaded values.
#[test]
fn every_strike_starts_the_same() {
    let strike = |on: usize| Note {
        note: 60,
        on,
        off: on + 4_800,
    };
    let (start_one, start_two) = (4_800, 36_011);
    let out = play(&kick(&[]), frames(1.0), &[strike(start_one), strike(start_two)]);
    // Each hit is found by its first sounding sample, so the comparison
    // does not depend on where in a block the note lands.
    let onset = |from: usize| from + out[from..].iter().position(|x| x.abs() > 1e-6).expect("a hit sounds");
    let (one, two) = (onset(start_one - 512), onset(start_two - 512));
    let first = &out[one..one + frames(0.05)];
    let again = &out[two..two + frames(0.05)];
    let differs = first.iter().zip(again).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(
        differs < 1e-3,
        "the second hit differs from the first by up to {differs}"
    );
}

/// The noise layer adds noise: with it up, the hit departs from the tone
/// alone by noise as loud as the layer's share, and at 0 it adds nothing.
#[test]
fn the_noise_layer_adds_noise() {
    let window = frames(0.005)..frames(0.1);
    let tone = play(&kick(&[]), frames(0.1), &[STRIKE]);
    let silent = play(&kick(&[("noise", 0.0)]), frames(0.1), &[STRIKE]);
    let noisy = play(&kick(&[("noise", 0.6)]), frames(0.1), &[STRIKE]);
    let rms = |a: &[f32], b: &[f32]| {
        let sum: f32 = a[window.clone()]
            .iter()
            .zip(&b[window.clone()])
            .map(|(x, y)| (x - y) * (x - y))
            .sum();
        (sum / window.len() as f32).sqrt()
    };
    assert_eq!(rms(&tone, &silent), 0.0, "noise at 0 adds nothing");
    let added = rms(&tone, &noisy);
    assert!(added > 0.02, "noise at 0.6 adds only {added} RMS");
}
