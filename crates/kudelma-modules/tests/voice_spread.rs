//! Voice spread's offsets, rendered as a voice past 1 with `Harness::voice`
//! at block sizes 1, 77, and 512 (`docs/design/polyphony.md`, Voice spread).

use kudelma_core::{input, output, param};
use kudelma_dsp::blend::spread_offset;
use kudelma_modules::voice::SPREAD;
use kudelma_test::{Harness, Signal};

/// Frames in each render.
const FRAMES: usize = 1_024;

/// The input every test feeds: a slow sine with a few awkward values, so
/// `out = in` is checked on more than one number.
fn input(frame: usize) -> f32 {
    match frame {
        10 => -0.0,
        11 => f32::MIN_POSITIVE / 4.0,
        _ => (frame as f32 * 0.01).sin() * 0.3,
    }
}

/// Voice spread as voice `voice` of `count`, in `mode`, with `amount` and
/// `seed`, and Drift 0, checked at every block size. Returns its output.
/// Every test built on it shows that Drift 0 gives the offsets bit for bit
/// as before Drift existed.
fn spread(voice: usize, count: usize, mode: f32, amount: f32, seed: f32) -> Vec<f32> {
    Harness::new(&SPREAD)
        .frames(FRAMES)
        .voice(voice, count)
        .input(input!(SPREAD, "in"), Signal::from_fn(input))
        .param(param!(SPREAD, "mode"), mode)
        .param(param!(SPREAD, "amount"), amount)
        .param(param!(SPREAD, "seed"), seed)
        .param(param!(SPREAD, "drift"), 0.0)
        .check_block_sizes()
        .output(output!(SPREAD, "out"))
        .to_vec()
}

/// Checks that a render added `amount * offset` to the input on every frame.
/// `out` must equal `in + amount * offset` exactly, so the test compares
/// against that sum, not against `out - in`, which rounds. An offset of 0
/// passes the input as it is, so -0.0 stays -0.0.
fn offset_of(out: &[f32], amount: f32, offset: f32) {
    for (frame, &value) in out.iter().enumerate() {
        let expected = if offset == 0.0 {
            input(frame)
        } else {
            input(frame) + amount * offset
        };
        assert_eq!(
            value.to_bits(),
            expected.to_bits(),
            "frame {frame}: {value} != {expected}"
        );
    }
}

/// The first Random offset of voice `voice` of `count` at `seed`, read back
/// from a render of a constant 0 input with `amount` 1.
fn random_offset(voice: usize, count: usize, seed: f32) -> f32 {
    let out = Harness::new(&SPREAD)
        .frames(FRAMES)
        .voice(voice, count)
        .param(param!(SPREAD, "mode"), 2.0)
        .param(param!(SPREAD, "amount"), 1.0)
        .param(param!(SPREAD, "seed"), seed)
        .param(param!(SPREAD, "drift"), 0.0)
        .check_block_sizes()
        .output(output!(SPREAD, "out"))
        .to_vec();
    assert!(out.iter().all(|&v| v == out[0]), "voice {voice}: the offset moves");
    out[0]
}

/// Even gives the stack's offsets: `spread_offset`, from -1 at voice 1 to 1
/// at the last voice.
#[test]
fn even_gives_the_stacks_offsets() {
    for count in [2, 3, 8, 16] {
        for voice in 1..=count {
            let expected = spread_offset(voice as u32 - 1, count as u32);
            offset_of(&spread(voice, count, 0.0, 0.25, 1.0), 0.25, expected);
        }
    }
}

/// Even's middle voice of an odd count has offset 0, so it plays `in` bit
/// for bit.
#[test]
fn even_middle_voice_passes_the_input() {
    let out = spread(2, 3, 0.0, 0.5, 1.0);
    for (frame, value) in out.iter().enumerate() {
        assert_eq!(value.to_bits(), input(frame).to_bits(), "frame {frame}");
    }
}

/// Series runs from 0 at voice 1 up to `amount` at the last voice.
#[test]
fn series_runs_from_zero_up_to_the_amount() {
    for count in [2, 5, 8] {
        for voice in 1..=count {
            let expected = (voice - 1) as f32 / (count - 1) as f32;
            offset_of(&spread(voice, count, 1.0, 0.4, 1.0), 0.4, expected);
        }
    }
    let first = spread(1, 8, 1.0, 0.4, 1.0);
    let last = spread(8, 8, 1.0, 0.4, 1.0);
    assert_eq!(first[100], input(100));
    assert_eq!(last[100], input(100) + 0.4);
}

/// Random gives each voice its own offset from -1 up to 1, which is not 0.
/// The same seed gives the same offsets, and another seed other ones.
#[test]
fn random_differs_per_voice_and_repeats_per_seed() {
    let offsets: Vec<f32> = (1..=8).map(|voice| random_offset(voice, 8, 7.0)).collect();
    for (i, &offset) in offsets.iter().enumerate() {
        assert!((-1.0..1.0).contains(&offset), "voice {}: {offset}", i + 1);
        assert_ne!(offset, 0.0, "voice {}", i + 1);
        assert!(!offsets[..i].contains(&offset), "voice {} repeats {offset}", i + 1);
    }
    let again: Vec<f32> = (1..=8).map(|voice| random_offset(voice, 8, 7.0)).collect();
    assert_eq!(again, offsets, "the same seed gives the same offsets");
    let other: Vec<f32> = (1..=8).map(|voice| random_offset(voice, 8, 8.0)).collect();
    assert_ne!(other, offsets, "another seed gives other offsets");
    // A signal on `in` gets exactly the offset times the amount.
    offset_of(&spread(5, 8, 2.0, 0.3, 7.0), 0.3, offsets[4]);
}

/// With one voice, every mode gives `out = in` bit for bit, whatever the
/// amount and the seed.
#[test]
fn one_voice_passes_the_input_in_every_mode() {
    for mode in [0.0, 1.0, 2.0] {
        for amount in [0.0, 0.5, -10.0] {
            let out = spread(1, 1, mode, amount, 9.0);
            for (frame, value) in out.iter().enumerate() {
                assert_eq!(
                    value.to_bits(),
                    input(frame).to_bits(),
                    "mode {mode}, amount {amount}, frame {frame}"
                );
            }
        }
    }
}

/// Raising the count from 4 to 8 leaves the Random offsets of voices 1 to 4
/// where they were, so the voices already tuned do not move.
#[test]
fn random_offsets_hold_when_the_count_grows() {
    for voice in 1..=4 {
        assert_eq!(
            random_offset(voice, 4, 3.0).to_bits(),
            random_offset(voice, 8, 3.0).to_bits(),
            "voice {voice}"
        );
    }
}

/// A right side plays what its left side plays, at its default Drift too:
/// the side is in neither the draw nor the wander (ADR-0045). A right side
/// that takes the left side's state continues it bit for bit (the strict copy check, stereo spec, rule 27).
#[test]
fn both_sides_of_a_voice_agree() {
    for mode in [0.0, 1.0, 2.0] {
        let side = |channel| {
            Harness::new(&SPREAD)
                .frames(FRAMES)
                .voice(6, 8)
                .channel(channel)
                .input(input!(SPREAD, "in"), Signal::from_fn(input))
                .param(param!(SPREAD, "mode"), mode)
                .param(param!(SPREAD, "amount"), 0.2)
                .param(param!(SPREAD, "seed"), 11.0)
        };
        assert_eq!(
            side(0).render().output(output!(SPREAD, "out")),
            side(1).render().output(output!(SPREAD, "out")),
            "mode {mode}"
        );
        assert!(
            side(1).check_copy_state(300),
            "mode {mode}: copy_state_from returned false"
        );
    }
}

/// A mode set during the render switches on its frame, and a seed set
/// during the render picks the new offset on its frame. These are knob
/// changes (`set_param`), not modulation: `modulated_choices.rs` checks a
/// modulated mode and seed.
#[test]
fn mode_and_seed_changes_land_on_their_frame() {
    let out = Harness::new(&SPREAD)
        .frames(FRAMES)
        .voice(1, 8)
        .param(param!(SPREAD, "mode"), 0.0)
        .param(param!(SPREAD, "amount"), 1.0)
        .param(param!(SPREAD, "drift"), 0.0)
        .param_at(200.0 / 48_000.0, param!(SPREAD, "mode"), 1.0)
        .param_at(400.0 / 48_000.0, param!(SPREAD, "mode"), 2.0)
        .param_at(600.0 / 48_000.0, param!(SPREAD, "seed"), 5.0)
        .check_block_sizes()
        .output(output!(SPREAD, "out"))
        .to_vec();
    assert_eq!(out[199], -1.0, "Even, voice 1");
    assert_eq!(out[200], 0.0, "Series, voice 1");
    assert_eq!(out[400], random_offset(1, 8, 1.0));
    assert_eq!(out[599], random_offset(1, 8, 1.0));
    assert_eq!(out[600], random_offset(1, 8, 5.0));
}

/// Six seconds at 48 kHz: three of the wander's 2 s steps.
const WANDER_FRAMES: usize = 6 * 48_000;

/// Voice `voice` of `count` in `mode`, on a constant 0 input with `amount`
/// 1, so the output is the offset itself, at `drift` and `seed`, checked at
/// every block size.
fn wandering_in(mode: f32, voice: usize, count: usize, drift: f32, seed: f32) -> Vec<f32> {
    Harness::new(&SPREAD)
        .frames(WANDER_FRAMES)
        .voice(voice, count)
        .param(param!(SPREAD, "mode"), mode)
        .param(param!(SPREAD, "amount"), 1.0)
        .param(param!(SPREAD, "seed"), seed)
        .param(param!(SPREAD, "drift"), drift)
        .check_block_sizes()
        .output(output!(SPREAD, "out"))
        .to_vec()
}

/// `wandering_in` Random, the one mode that wanders.
fn wandering(voice: usize, count: usize, drift: f32, seed: f32) -> Vec<f32> {
    wandering_in(2.0, voice, count, drift, seed)
}

/// Each voice's offset wanders around its place and stays within its place
/// plus or minus Drift, and it really moves: over 6 s it spans more than a
/// tenth of that room.
#[test]
fn the_offset_wanders_within_the_drift() {
    for voice in [1, 2, 4] {
        let place = random_offset(voice, 4, 1.0);
        let out = wandering(voice, 4, 0.5, 1.0);
        let (low, high) = out.iter().fold((f32::MAX, f32::MIN), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(
            low >= place - 0.5 && high <= place + 0.5,
            "voice {voice}: {low} to {high}"
        );
        assert!(high - low > 0.1, "voice {voice} hardly moves: {low} to {high}");
    }
}

/// Two voices wander on paths of their own, and the same seed gives the
/// same path again; another seed gives another.
#[test]
fn each_voice_wanders_its_own_seeded_path() {
    let path = |voice: usize, seed| -> Vec<f32> {
        let place = random_offset(voice, 4, seed);
        wandering(voice, 4, 1.0, seed).iter().map(|v| v - place).collect()
    };
    assert_ne!(path(1, 1.0), path(2, 1.0));
    assert_eq!(path(3, 7.0), path(3, 7.0));
    assert_ne!(path(3, 7.0), path(3, 8.0));
}

/// Two seeds wander apart from the first second, not only after the first
/// 2 s step: a voice's wander starts from the seed in force, not from the
/// seed a new module holds before its parameters arrive.
#[test]
fn two_seeds_wander_apart_within_the_first_second() {
    let first_second = |seed| -> Vec<f32> {
        let place = random_offset(3, 8, seed);
        wandering(3, 8, 1.0, seed)[..48_000].iter().map(|v| v - place).collect()
    };
    // Rounding alone leaves paths a millionth apart, so ask for a real gap.
    let gap = first_second(7.0)
        .iter()
        .zip(first_second(9.0))
        .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(
        gap > 0.05,
        "Seeds 7 and 9 wander together for the first second: at most {gap} apart"
    );
}

/// A reset starts the wander again as a new module starts it, at the seed in
/// force, so a patch plays the same first seconds after a load and after a
/// Panic.
#[test]
fn a_reset_starts_the_wander_as_a_new_module_does() {
    let harness = Harness::new(&SPREAD)
        .frames(WANDER_FRAMES)
        .voice(3, 8)
        .param(param!(SPREAD, "mode"), 2.0)
        .param(param!(SPREAD, "amount"), 1.0)
        .param(param!(SPREAD, "seed"), 7.0)
        .param(param!(SPREAD, "drift"), 1.0);
    harness.check_block_sizes();
    harness.check_reset();
}

/// The wander has no step: from one frame to the next the offset moves by
/// at most the steepest part of a raised cosine across the whole room, from
/// -1 to 1 over one 2 s step: `π / (2 × 48000)` per frame.
#[test]
fn the_wander_never_steps() {
    let out = wandering(2, 4, 1.0, 3.0);
    let steepest = std::f32::consts::PI / (2.0 * 48_000.0);
    for (frame, pair) in out.windows(2).enumerate() {
        assert!((pair[1] - pair[0]).abs() <= steepest * 1.01, "frame {frame}: {pair:?}");
    }
}

/// At Amount 0 the output is the input at every Drift, and with one voice
/// it is the input bit for bit: nothing to spread against, nothing wanders.
#[test]
fn no_amount_or_one_voice_passes_the_input_at_every_drift() {
    for drift in [0.0, 0.3, 1.0] {
        let render = |count, amount| {
            Harness::new(&SPREAD)
                .frames(FRAMES)
                .voice(1, count)
                .input(input!(SPREAD, "in"), Signal::from_fn(input))
                .param(param!(SPREAD, "amount"), amount)
                .param(param!(SPREAD, "drift"), drift)
                .check_block_sizes()
                .output(output!(SPREAD, "out"))
                .to_vec()
        };
        for (frame, &value) in render(4, 0.0).iter().enumerate() {
            assert!(value == input(frame), "drift {drift}, frame {frame}");
        }
        for (frame, &value) in render(1, 0.5).iter().enumerate() {
            assert_eq!(value.to_bits(), input(frame).to_bits(), "drift {drift}, frame {frame}");
        }
    }
}

/// Even and Series place the voices exactly: at Drift 100% every offset is
/// bit for bit the one at Drift 0, for every voice of four
/// (polyphony.md, Voice spread).
#[test]
fn even_and_series_hold_their_places_at_every_drift() {
    for mode in [0.0, 1.0] {
        for voice in 1..=4 {
            let still: Vec<u32> = wandering_in(mode, voice, 4, 0.0, 1.0)
                .iter()
                .map(|v| v.to_bits())
                .collect();
            let full: Vec<u32> = wandering_in(mode, voice, 4, 1.0, 1.0)
                .iter()
                .map(|v| v.to_bits())
                .collect();
            assert!(still == full, "mode {mode}, voice {voice}");
        }
    }
}

/// A mode change while Random wanders steps the offset on its own frame
/// only, as it does at Drift 0: Random to Even at 1 s, then back at 2 s,
/// at Drift 100%. The two steps are from the wandering place to Even's
/// place and back, so each differs from the step at Drift 0 by at most
/// Drift times Amount. Every other frame moves no more than the wander's
/// steepest slope.
#[test]
fn a_mode_change_steps_only_on_its_frame() {
    let out = Harness::new(&SPREAD)
        .frames(3 * 48_000)
        .voice(2, 4)
        .param(param!(SPREAD, "mode"), 2.0)
        .param(param!(SPREAD, "amount"), 1.0)
        .param(param!(SPREAD, "drift"), 1.0)
        .param_at(1.0, param!(SPREAD, "mode"), 0.0)
        .param_at(2.0, param!(SPREAD, "mode"), 2.0)
        .check_block_sizes()
        .output(output!(SPREAD, "out"))
        .to_vec();
    let still = random_offset(2, 4, 1.0);
    let even = spread_offset(1, 4);
    let steepest = std::f32::consts::PI / (2.0 * 48_000.0);
    for (frame, pair) in out.windows(2).enumerate() {
        let step = (pair[1] - pair[0]).abs();
        if frame + 1 == 48_000 || frame + 1 == 96_000 {
            let today = (even - still).abs();
            assert!(
                (step - today).abs() <= 1.0 + 1e-6,
                "frame {frame}: {step} against {today}"
            );
        } else {
            assert!(step <= steepest * 1.01, "frame {frame}: {pair:?}");
        }
    }
    assert!(out[48_000..96_000].iter().all(|&v| v == even), "Even holds its place");
}
