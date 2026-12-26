//! Unit tests for the voice modules: value conversions, shared parameter
//! specs, and the assigner's port builders.

use super::rows;
use super::{Assign, Merge, SPLIT_OUTPUTS, SPREAD, split_voice, spread_offsets, spread_wander};
use kudelma_core::testing::{BundleLayout, run_bundles};
use kudelma_core::{Followed, Module, ProcessContext, VoiceCells, Width, input, param};

/// `unison` becomes a voice count from 1 to 4 for any value, including the
/// non-finite ones a direct `set_param` can send. The harness clamps a
/// parameter before `set_param`, so only a direct call reaches this.
#[test]
fn unison_becomes_a_count_from_one_to_four() {
    assert_eq!(Assign::unison_from(f32::NAN), 1);
    assert_eq!(Assign::unison_from(f32::NEG_INFINITY), 1);
    assert_eq!(Assign::unison_from(f32::INFINITY), 4);
    assert_eq!(Assign::unison_from(2.6), 3);
    assert_eq!(Assign::unison_from(0.0), 1);
}

/// `mode` becomes a stored choice from 0 to 3, and NaN gives the default,
/// Legato.
#[test]
fn mode_becomes_a_choice_with_nan_at_the_default() {
    assert_eq!(Assign::mode_from(f32::NAN), 2);
    assert_eq!(Assign::mode_from(f32::NEG_INFINITY), 0);
    assert_eq!(Assign::mode_from(f32::INFINITY), 3);
    assert_eq!(Assign::mode_from(1.4), 1);
}

/// Note input and Voice assigner build `voices` and `mode` from one shared
/// definition, so the two note sources cannot drift. Called here at run
/// time, the shared builders are also measured by coverage: in a `static`
/// they only run at compile time.
#[test]
fn note_input_and_voice_assigner_share_voices_and_mode() {
    use crate::midi::NOTE_IN;
    for (spec, note, assign) in [
        (
            super::voices_param(1.0),
            param!(NOTE_IN, "voices"),
            param!(super::ASSIGN, "voices"),
        ),
        (
            super::mode_param(super::LEGATO),
            param!(NOTE_IN, "mode"),
            param!(super::ASSIGN, "mode"),
        ),
    ] {
        let (name, note, assign) = (spec.name, *note.spec(), *assign.spec());
        for other in [note, assign] {
            assert_eq!(other.name, spec.name);
            assert_eq!(
                (other.min, other.max, other.default),
                (spec.min, spec.max, spec.default)
            );
            assert_eq!(other.options.choices, spec.options.choices, "{name}");
            assert_eq!(other.options.shapes_graph, spec.options.shapes_graph, "{name}");
            assert_eq!(
                other.options.count_choices.is_some(),
                spec.options.count_choices.is_some(),
                "{name}"
            );
        }
    }
}

/// Every Voice assigner port is a bundle, the port builder makes one, and
/// each note input's declared default is the value its notes start from.
#[test]
fn voice_assigners_ports_are_bundles_with_their_defaults() {
    use kudelma_core::{Channels, PortDefault};
    let assign = &super::ASSIGN;
    for port in assign.inputs.iter().chain(assign.outputs) {
        assert_eq!(port.channels, Channels::Voices, "{}", port.name);
    }
    let built = super::assign_port(
        "pitch",
        "Pitch",
        "A test port.",
        kudelma_core::SignalType::Pitch,
        0.25,
        kudelma_core::PortRange::Signal,
    );
    assert_eq!(built.channels, Channels::Voices);
    assert!(matches!(built.default, PortDefault::Value(v) if v == 0.25));
    for (key, value) in [
        (input!(super::ASSIGN, "pitch"), Assign::DEFAULTS.pitch),
        (input!(super::ASSIGN, "velocity"), Assign::DEFAULTS.velocity),
        (input!(super::ASSIGN, "pressure"), Assign::DEFAULTS.pressure),
        (input!(super::ASSIGN, "timbre"), Assign::DEFAULTS.timbre),
    ] {
        let (index, name) = (key.index(), key.name());
        let PortDefault::Value(declared) = assign.inputs[index].default else {
            panic!("{name} has a fixed-value default");
        };
        assert_eq!(value, declared, "{name}");
        assert_eq!(Assign::port_default(index), declared, "{name}");
    }
}

/// Runs `merge` over `gates`, a slice for each voice, whose In is the
/// voice's number from 1, `block` frames at a time.
fn merge_plays(merge: &mut dyn Module, gates: &[Vec<f32>], block: usize) {
    let (voices, frames) = (gates.len(), gates[0].len());
    let layout = BundleLayout::new(vec![Width { voices, sides: 1 }; 2]);
    let values: Vec<Vec<f32>> = (1..=voices).map(|voice| vec![voice as f32; frames]).collect();
    for start in (0..frames).step_by(block) {
        let range = start..(start + block).min(frames);
        let mut inputs: Vec<&[f32]> = vec![&[]; layout.channels()];
        for voice in 0..voices {
            inputs[layout.index(Merge::IN, voice, 0)] = &values[voice][range.clone()];
            inputs[layout.index(Merge::GATE_IN, voice, 0)] = &gates[voice][range.clone()];
        }
        let (mut out, mut gate) = (vec![0.0; range.len()], vec![0.0; range.len()]);
        run_bundles(
            merge,
            &ProcessContext::new(48_000.0, range.len(), &[]),
            &layout,
            &inputs,
            &[true, true],
            &BundleLayout::new(vec![Width::MONO; 2]),
            &mut [&mut out, &mut gate],
        );
    }
}

/// What a screen reads of `merge`.
fn cells(merge: &dyn Module) -> VoiceCells {
    let mut words = [0; rows::VOICE_WORDS];
    merge.readout(&mut words);
    (rows::VOICES.read)(&words)
}

/// A gate of 40 frames that is high in `high`.
fn gate(high: std::ops::Range<usize>) -> Vec<f32> {
    (0..40)
        .map(|frame| f32::from(u8::from(high.contains(&frame))))
        .collect()
}

/// Voice Merge reads out all 16 voices, which are held, each start, even of
/// a note shorter than a block, and the voice Out follows. It is the same
/// in blocks of any size (module-faces.md, The voice cells).
#[test]
fn merge_reads_out_every_voice() {
    let gates: Vec<Vec<f32>> = (0..16)
        .map(|voice| match voice {
            3 => gate(5..7),
            9 => gate(10..40),
            15 => gate(20..40),
            _ => gate(0..0),
        })
        .collect();
    for block in [1, 7, 40] {
        let mut merge = Merge::default();
        merge.set_param(Merge::MODE, 2.0);
        merge_plays(&mut merge, &gates, block);
        let read = cells(&merge);
        assert_eq!(read.count, 16);
        let held: Vec<usize> = (0..16).filter(|&voice| read.cells[voice].held).collect();
        assert_eq!(held, [9, 15], "blocks of {block}");
        let starts: Vec<u32> = read.voices().iter().map(|voice| voice.starts).collect();
        assert_eq!(starts, [0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1]);
        assert_eq!(read.followed, Followed::One(15), "the last to start");
        assert!(
            read.voices().iter().all(|voice| voice.pitch.is_none()),
            "In is no pitch"
        );
        merge.set_param(Merge::MODE, 0.0);
        merge_plays(&mut merge, &gates, block);
        assert_eq!(cells(&merge).followed, Followed::Sum);
    }
}

/// A steady chord makes no new read-out, a narrower In drops its voices, a
/// swap keeps the rows, and a reset is read as empty.
#[test]
fn merge_reads_out_only_what_changed() {
    let held = vec![gate(0..40); 4];
    let mut merge = Merge::default();
    merge_plays(&mut merge, &held, 40);
    let version = merge.readout_version();
    merge_plays(&mut merge, &held, 40);
    assert_eq!(merge.readout_version(), version, "a steady chord");
    let mut swapped = Merge::default();
    assert!(swapped.copy_state_from(&merge));
    assert_eq!(cells(&swapped), cells(&merge));
    merge_plays(&mut swapped, &held[..2], 40);
    assert_ne!(swapped.readout_version(), version);
    let read = cells(&swapped);
    assert_eq!(read.count, 2);
    assert!(read.voices().iter().all(|voice| voice.held && voice.starts == 1));
    let version = swapped.readout_version();
    swapped.reset();
    assert_ne!(swapped.readout_version(), version);
    assert_eq!(cells(&swapped), VoiceCells::default());
}

/// Each output of Voice split carries the voice after the one before it, and
/// none past the cable's last voice.
#[test]
fn a_split_output_past_the_last_voice_carries_none() {
    let carried = |first, voices| -> Vec<usize> {
        (0..SPLIT_OUTPUTS)
            .filter_map(|k| split_voice(first, voices, k))
            .collect()
    };
    assert_eq!(carried(3, 4), [3, 4]);
    assert_eq!(carried(1, 1), [1]);
    assert_eq!(carried(2, 1), [0; 0]);
    assert_eq!(carried(9, 16), [9, 10, 11, 12, 13, 14, 15, 16]);
    assert_eq!(carried(16, 16), [16]);
}

/// The offsets that Voice spread's face draws: even from -1 to 1, a series
/// from 0 to 1, and random inside -1 to 1, the same ones for the same seed.
/// One voice has none.
#[test]
fn spread_offsets_follow_the_mode() {
    let offsets = |mode: f32, seed: f32, count: usize| {
        let mut params: Vec<f32> = SPREAD.params.iter().map(|spec| spec.default).collect();
        params[param!(SPREAD, "mode").index()] = mode;
        params[param!(SPREAD, "seed").index()] = seed;
        spread_offsets(&params, count)
    };
    assert_eq!(offsets(0.0, 1.0, 3), [-1.0, 0.0, 1.0]);
    assert_eq!(offsets(1.0, 1.0, 3), [0.0, 0.5, 1.0]);
    let random = offsets(2.0, 1.0, 16);
    assert!(random.iter().all(|offset| (-1.0..1.0).contains(offset)), "{random:?}");
    assert_eq!(random[..4], offsets(2.0, 1.0, 4), "a voice keeps its offset");
    assert_ne!(random, offsets(2.0, 2.0, 16));
    for mode in [0.0, 1.0, 2.0] {
        assert_eq!(offsets(mode, 1.0, 1), [0.0]);
    }
}

/// The face's wander lines are Drift long in Random, and there are none in
/// Even, in Series, or on a one-voice cable.
#[test]
fn only_random_voices_wander() {
    let wander = |mode: f32, count: usize| {
        let mut params: Vec<f32> = SPREAD.params.iter().map(|spec| spec.default).collect();
        params[param!(SPREAD, "mode").index()] = mode;
        params[param!(SPREAD, "drift").index()] = 0.25;
        spread_wander(&params, count)
    };
    assert_eq!(wander(2.0, 4), 0.25);
    assert_eq!([wander(0.0, 4), wander(1.0, 4), wander(2.0, 1)], [0.0; 3]);
}
