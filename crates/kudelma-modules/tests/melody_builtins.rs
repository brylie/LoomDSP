//! The built-in Scale melody and Changing melody (MT-SEQ-04; generators.md,
//! Scale melody and Changing melody): each plays notes on the patch's
//! semitones within its range, one per clock, and repeats or changes as its
//! settings say. The definitions are the ones in
//! `patch-library/patches/scale-melody.ron` and `changing-melody.ron`, which a
//! test in `kudelma-app` keeps equal to the built-in files.

use crate::common;

use common::{SAMPLE_RATE, patch_path, render};
use kudelma_core::{EngineConfig, OutputSafety, SavedValue, create_engine, param};
use kudelma_modules::{clock, io, mix, transport};
use kudelma_patch::{Patch, PatchCable, PatchModule};

/// Four bars at 120 BPM in 4/4: 32 eighth notes.
const FRAMES: usize = 384_000;

/// The frames in one eighth note at 120 BPM.
const EIGHTH: usize = 12_000;

/// One semitone at 0.1 per octave.
const SEMITONE: f32 = 1.0 / 120.0;

/// The ids of the built-in's tile and the Transport in both examples, and
/// the ids given to the Join and Audio Out that read the tile.
const TILE: u32 = 1;
const TRANSPORT: u32 = 6;
const JOIN: u32 = 98;
const OUT: u32 = 99;

/// The id given to a one-bar Clock that resets the tile.
const BAR_RESET: u32 = 97;

/// The example `name` with the tile's `pitch` on the left and its `gate` on
/// the right, its exposed items set to `params`, and nothing else sounding.
fn patch(name: &str, params: &[(&str, SavedValue)]) -> Patch {
    let mut patch = common::load_patch(&patch_path(name));
    patch.modules.retain(|m| m.id == TILE || m.id == TRANSPORT);
    let tile = patch.modules.iter_mut().find(|m| m.id == TILE).expect("the tile");
    for (name, value) in params {
        tile.params.insert((*name).into(), value.clone());
    }
    patch.modules.push(PatchModule::new(JOIN, mix::JOIN.kind()));
    patch.modules.push(PatchModule::new(OUT, io::AUDIO_OUT.kind()));
    let cable = |from: (u32, &str), to: (u32, &str)| PatchCable {
        from: (from.0, from.1.to_string()),
        to: (to.0, to.1.to_string()),
    };
    patch.cables = vec![
        cable((TILE, "pitch"), (JOIN, "left")),
        cable((TILE, "gate"), (JOIN, "right")),
        cable((JOIN, "out"), (OUT, "in")),
    ];
    patch
}

/// The pitch at the middle of each eighth note, in buffers of `block`.
fn notes(patch: &Patch, block: usize) -> Vec<f32> {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(SAMPLE_RATE)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    patch.load_into(&mut parts.controller).expect("the patch loads");
    let (pitch, gate) = render(&mut parts, FRAMES, block, &[]);
    assert!(pitch.iter().all(|x| x.is_finite()), "a pitch is not finite");
    assert!(gate.iter().any(|&g| g > 0.5), "the gate plays");
    (0..FRAMES / EIGHTH).map(|i| pitch[i * EIGHTH + EIGHTH / 2]).collect()
}

/// Every note is a whole semitone between `low` and `high`.
fn on_semitones(notes: &[f32], low: f32, high: f32) {
    for &note in notes {
        let steps = note / SEMITONE;
        assert!((steps - steps.round()).abs() < 1e-3, "{note} is a semitone");
        assert!(
            note >= low - 1e-6 && note <= high + SEMITONE,
            "{note} is in {low} to {high}"
        );
    }
}

/// How many different notes `notes` holds.
fn distinct(notes: &[f32]) -> usize {
    let mut steps: Vec<i32> = notes.iter().map(|n| (n / SEMITONE).round() as i32).collect();
    steps.sort_unstable();
    steps.dedup();
    steps.len()
}

/// Scale melody plays a new semitone in its range on each eighth, the same
/// line at every buffer size, and another line from another seed.
#[test]
fn scale_melody_plays_semitones_in_its_range() {
    let line = notes(&patch("scale-melody.ron", &[]), 512);
    on_semitones(&line, 0.0, 0.2);
    assert!(distinct(&line) >= 8, "the line moves: {line:?}");
    assert_eq!(
        line,
        notes(&patch("scale-melody.ron", &[]), 77),
        "the buffer size changes nothing"
    );
    assert_ne!(
        line,
        notes(&patch("scale-melody.ron", &[("seed", SavedValue::Number(2.0))]), 512),
        "the seed picks the line"
    );
}

/// Scale melody keeps to its Lowest and Span, in semitones from middle C,
/// and its walk moves at most a share of the span from one note to the
/// next.
#[test]
fn scale_melody_follows_lowest_and_span_and_walks() {
    on_semitones(
        &notes(
            &patch(
                "scale-melody.ron",
                &[("lowest", SavedValue::Number(12.0)), ("span", SavedValue::Number(6.0))],
            ),
            512,
        ),
        0.1,
        0.15,
    );
    let walk = notes(
        &patch(
            "scale-melody.ron",
            &[("mode", "Walk".into()), ("walk size", SavedValue::Number(0.1))],
        ),
        512,
    );
    on_semitones(&walk, 0.0, 0.2);
    for pair in walk.windows(2) {
        assert!((pair[1] - pair[0]).abs() <= 0.02 + SEMITONE, "a walk step: {pair:?}");
    }
}

/// Changing melody at no change repeats its loop of `length` notes, and
/// with change it drifts away from that loop.
#[test]
fn changing_melody_repeats_then_drifts() {
    let fixed = notes(
        &patch(
            "changing-melody.ron",
            &[("change", SavedValue::Number(0.0)), ("length", SavedValue::Number(8.0))],
        ),
        512,
    );
    on_semitones(&fixed, 0.0, 0.2);
    assert!(distinct(&fixed) >= 3, "the loop has a tune: {fixed:?}");
    for i in 8..fixed.len() {
        assert_eq!(fixed[i], fixed[i - 8], "note {i} repeats the loop");
    }
    let drifting = notes(
        &patch(
            "changing-melody.ron",
            &[("change", SavedValue::Number(0.5)), ("length", SavedValue::Number(8.0))],
        ),
        512,
    );
    on_semitones(&drifting, 0.0, 0.2);
    assert!(
        (8..drifting.len()).any(|i| drifting[i] != drifting[i - 8]),
        "the loop changes"
    );
}

/// Changing melody keeps to its Lowest and Span.
#[test]
fn changing_melody_follows_lowest_and_span() {
    on_semitones(
        &notes(
            &patch(
                "changing-melody.ron",
                &[("lowest", SavedValue::Number(-12.0)), ("span", SavedValue::Number(6.0))],
            ),
            512,
        ),
        -0.1,
        -0.05,
    );
}

/// `patch` with a Clock that triggers the tile's `reset` at the start of
/// every bar, eight eighth notes.
fn reset_every_bar(mut patch: Patch) -> Patch {
    let mut bar = PatchModule::new(BAR_RESET, clock::CLOCK.kind());
    bar.params.insert("note".into(), "1 bar".into());
    patch.modules.push(bar);
    patch.cables.push(PatchCable {
        from: (BAR_RESET, "trigger".into()),
        to: (TILE, "reset".into()),
    });
    patch
}

/// A trigger in `reset` each bar makes both melodies play the same eight
/// notes every bar, even where Changing melody would drift.
#[test]
fn reset_repeats_the_line() {
    for (name, params) in [
        ("scale-melody.ron", &[][..]),
        ("changing-melody.ron", &[("change", SavedValue::Number(0.5))][..]),
    ] {
        let line = notes(&reset_every_bar(patch(name, params)), 512);
        assert!(distinct(&line[..8]) >= 3, "{name} has a tune: {line:?}");
        for i in 8..line.len() {
            assert_eq!(line[i], line[i - 8], "{name}: note {i} repeats bar one");
        }
    }
}

/// With no cable in the tile's `reset`, the modules inside it read their own
/// normal, the transport reset (ADR-0105): after a return to bar 1 each
/// melody plays its line again from the first note. Changing melody would
/// drift otherwise.
#[test]
fn an_unpatched_reset_on_the_tile_follows_the_song() {
    for (name, params) in [
        ("scale-melody.ron", &[][..]),
        ("changing-melody.ron", &[("change", SavedValue::Number(0.5))][..]),
    ] {
        let patch = patch(name, params);
        for block in [77, 512] {
            let config = EngineConfig {
                output_safety: OutputSafety::Off,
                ..EngineConfig::with_sample_rate(SAMPLE_RATE)
            };
            let mut parts = create_engine(kudelma_modules::registry(), config);
            patch.load_into(&mut parts.controller).expect("the patch loads");
            let (transport, _) = parts
                .controller
                .graph()
                .nodes()
                .find(|(_, node)| node.descriptor.id == transport::TRANSPORT.id)
                .expect("the Transport");
            // The first buffer that starts in the second bar, in its middle.
            let again = (FRAMES * 3 / 8).div_ceil(block) * block;
            let (pitch, _) = common::render_with(&mut parts, FRAMES, block, &[], |frame, parts| {
                if frame == again {
                    let reset = param!(transport::TRANSPORT, "reset");
                    parts
                        .controller
                        .set(transport, reset, 1.0)
                        .expect("the Transport's Reset");
                }
            });
            let line = |from: usize| -> Vec<f32> { (0..8).map(|i| pitch[from + i * EIGHTH + EIGHTH / 2]).collect() };
            assert!(distinct(&line(0)) >= 3, "{name} has a tune");
            assert_eq!(
                line(again),
                line(0),
                "{name}: the line from the top, in buffers of {block}"
            );
        }
    }
}
