//! Reference renders of the voice set's modules.

use super::*;
use kudelma_core::{input, output, param};
use kudelma_modules::voice;

/// Voice merge's five modes retain a deterministic reference across gate edges.
#[test]
fn voice_merge() {
    Harness::new(&voice::MERGE)
        .reference_outputs(&[output!(voice::MERGE, "out"), output!(voice::MERGE, "gate")])
        .seconds(0.1)
        .bundle_input(
            input!(voice::MERGE, "in"),
            (0..8)
                .map(|voice| {
                    Signal::from_fn(move |frame| (voice as f32 + 1.0) * 0.05 + (frame as f32 * 0.001).sin() * 0.01)
                })
                .collect(),
        )
        .bundle_input(
            input!(voice::MERGE, "gate"),
            (0..8)
                .map(|voice| Signal::from_fn(move |frame| if (frame / 120 + voice) % 3 == 0 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .param_at(0.02, param!(voice::MERGE, "mode"), 1.0)
        .param_at(0.04, param!(voice::MERGE, "mode"), 2.0)
        .param_at(0.06, param!(voice::MERGE, "mode"), 3.0)
        .param_at(0.08, param!(voice::MERGE, "mode"), 4.0)
        .check(reference!("voice_merge"));
}

/// Voice merge with Hand-off set to Retrigger, on the same voices and
/// mode steps as `voice_merge`: each hand-off between held voices drops
/// `gate` for one sample (#804).
#[test]
fn voice_merge_retrigger() {
    Harness::new(&voice::MERGE)
        .reference_outputs(&[output!(voice::MERGE, "out"), output!(voice::MERGE, "gate")])
        .seconds(0.1)
        .param(param!(voice::MERGE, "retrigger"), 1.0)
        .bundle_input(
            input!(voice::MERGE, "in"),
            (0..8)
                .map(|voice| {
                    Signal::from_fn(move |frame| (voice as f32 + 1.0) * 0.05 + (frame as f32 * 0.001).sin() * 0.01)
                })
                .collect(),
        )
        .bundle_input(
            input!(voice::MERGE, "gate"),
            (0..8)
                .map(|voice| Signal::from_fn(move |frame| if (frame / 120 + voice) % 3 == 0 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .param_at(0.02, param!(voice::MERGE, "mode"), 1.0)
        .param_at(0.04, param!(voice::MERGE, "mode"), 2.0)
        .param_at(0.06, param!(voice::MERGE, "mode"), 3.0)
        .param_at(0.08, param!(voice::MERGE, "mode"), 4.0)
        .check(reference!("voice_merge_retrigger"));
}

/// Voice assigner: a mono pitch and gate step through 6 notes into 8 voices,
/// so each note's release overlaps the next on another voice.
#[test]
fn voice_assign() {
    Harness::new(&voice::ASSIGN)
        .reference_outputs(&[
            output!(voice::ASSIGN, "pitch"),
            output!(voice::ASSIGN, "gate"),
            output!(voice::ASSIGN, "velocity"),
        ])
        .seconds(0.1)
        .param(param!(voice::ASSIGN, "voices"), 8.0)
        .param(param!(voice::ASSIGN, "mode"), 0.0)
        .input(
            input!(voice::ASSIGN, "pitch"),
            Signal::from_fn(|frame| (frame / 800) as f32 * 0.02),
        )
        .input(
            input!(voice::ASSIGN, "gate"),
            Signal::from_fn(|frame| if frame % 800 < 500 && frame < 4800 { 1.0 } else { 0.0 }),
        )
        .input(
            input!(voice::ASSIGN, "velocity"),
            Signal::from_fn(|frame| 0.5 + (frame / 800) as f32 * 0.05),
        )
        .check(reference!("voice_assign"));
}

/// Voice split on an 8-voice bundle of tones, one pitch per voice. `first`
/// steps from 1 to 3 to 8, so the outputs move to later voices, and the ones
/// past voice 8 hold the default.
#[test]
fn voice_split() {
    Harness::new(&voice::SPLIT)
        .seconds(0.06)
        .bundle_input(
            input!(voice::SPLIT, "in"),
            (0..8)
                .map(|voice| Signal::from_fn(move |frame| (frame as f32 * 0.01 * (voice as f32 + 1.0)).sin() * 0.25))
                .collect(),
        )
        .param_at(0.02, param!(voice::SPLIT, "first"), 3.0)
        .param_at(0.04, param!(voice::SPLIT, "first"), 8.0)
        .check(reference!("voice_split"));
}

/// Chord Parts on four voices that cross: voice 1 sweeps up through the
/// others, so it passes from Bass to Part 4, and voice 3's gate drops at
/// 0.03 s, so the parts above it move down and Part 4 holds its last pitch.
#[test]
fn chord_parts() {
    Harness::new(&voice::PARTS)
        .seconds(0.06)
        .bundle_input(
            input!(voice::PARTS, "pitch"),
            vec![
                Signal::from_fn(|frame| frame as f32 / 2_880.0 * 0.12 - 0.01),
                Signal::constant(0.04 / 1.2),
                Signal::constant(0.07 / 1.2),
                Signal::constant(0.1 / 1.2),
            ],
        )
        .bundle_input(
            input!(voice::PARTS, "gate"),
            vec![
                Signal::constant(1.0),
                Signal::constant(1.0),
                Signal::from_fn(|frame| if frame < 1_440 { 1.0 } else { 0.0 }),
                Signal::constant(0.7),
            ],
        )
        .check(reference!("chord_parts"));
}

/// Voice spread as voice 3 of 8, so every mode has an offset that is not 0:
/// Even, then Series, then Random with seed 7, on a slow sine. The amount
/// glides from 0.05 to 0.1 in Series, and the mode switches on the sample.
/// Drift is 0, so the offsets hold still.
#[test]
fn voice_spread() {
    Harness::new(&voice::SPREAD)
        .seconds(0.06)
        .voice(3, 8)
        .input(
            input!(voice::SPREAD, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.002).sin() * 0.2),
        )
        .param(param!(voice::SPREAD, "mode"), 0.0)
        .param(param!(voice::SPREAD, "amount"), 0.05)
        .param(param!(voice::SPREAD, "seed"), 7.0)
        .param(param!(voice::SPREAD, "drift"), 0.0)
        .param_at(0.02, param!(voice::SPREAD, "mode"), 1.0)
        .param_at(0.03, param!(voice::SPREAD, "amount"), 0.1)
        .param_at(0.04, param!(voice::SPREAD, "mode"), 2.0)
        .check(reference!("voice_spread"));
}

/// Voice spread's Drift as voice 3 of 8, in Random at Amount 0.05 and Drift
/// 100%, on a silent input, so the output is the offset alone. It wanders
/// around its random place for 3 s, and the seed changes from 7 to 9 at
/// 0.5 s, which reseeds the wander in place with no step. The 2.5 s after the
/// change hold more than one 2 s step of the new seed's path.
#[test]
fn voice_spread_drift() {
    Harness::new(&voice::SPREAD)
        .seconds(3.0)
        .voice(3, 8)
        .input(input!(voice::SPREAD, "in"), Signal::from_fn(|_| 0.0))
        .param(param!(voice::SPREAD, "mode"), 2.0)
        .param(param!(voice::SPREAD, "amount"), 0.05)
        .param(param!(voice::SPREAD, "drift"), 1.0)
        .param(param!(voice::SPREAD, "seed"), 7.0)
        .param_at(0.5, param!(voice::SPREAD, "seed"), 9.0)
        .check(reference!("voice_spread_drift"));
}
