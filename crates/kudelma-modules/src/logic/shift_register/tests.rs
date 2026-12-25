use super::*;
use crate::logic;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;
const VALUES: f32 = 1.0;
const INPUT: f32 = 1.0;

/// A register with these parameters.
fn register(params: &[(usize, f32)]) -> ShiftRegister {
    let mut module = ShiftRegister::new();
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module
}

/// A clock with a rising edge every other frame, `clocks` edges in all,
/// starting on frame 0.
fn clocks(clocks: usize) -> Vec<f32> {
    (0..clocks * 2).map(|i| if i % 2 == 0 { 1.0 } else { 0.0 }).collect()
}

/// Plays `input`, `clock`, and `reset`, and returns the nine outputs.
fn play(module: &mut ShiftRegister, input: &[f32], clock: &[f32], reset: &[f32]) -> Vec<Vec<f32>> {
    let frames = clock.len();
    let mut outs = vec![vec![0.0; frames]; OUTPUTS + 1];
    let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run(
        module,
        RATE,
        &[input, clock, reset],
        &[true, true, true],
        &mut parts,
        &[],
    );
    outs
}

/// Stage 1's value after each clock: the frame of each edge.
fn after_each_clock(out: &[f32]) -> Vec<f32> {
    out.iter().step_by(2).copied().collect()
}

/// In Loop mode with a change of 0, the pattern repeats every `length`
/// clocks, for 1000 clocks, at every length.
#[test]
fn a_fixed_loop_repeats_with_its_length() {
    for length in [1, 3, 8, 16] {
        // Change 0 gives the fixed loop; a new register starts at 10%.
        let mut module = register(&[(ShiftRegister::LENGTH, length as f32), (ShiftRegister::CHANGE, 0.0)]);
        let clock = clocks(1_000);
        let silent = vec![0.0; clock.len()];
        let out = after_each_clock(&play(&mut module, &silent, &clock, &silent)[0]);
        for k in length..out.len() {
            assert_eq!(out[k], out[k - length], "length {length}, clock {k}");
        }
    }
}

/// In Input mode, stage k holds the input from k clocks ago.
#[test]
fn input_mode_delays_the_input_by_stages() {
    let mut module = register(&[(ShiftRegister::SOURCE, INPUT), (ShiftRegister::MODE, VALUES)]);
    let clock = clocks(40);
    let input: Vec<f32> = (0..clock.len()).map(|i| (i / 2) as f32 * 0.01).collect();
    let silent = vec![0.0; clock.len()];
    let outs = play(&mut module, &input, &clock, &silent);
    for (k, out) in outs.iter().take(OUTPUTS).enumerate() {
        let out = after_each_clock(out);
        for (clock, &value) in out.iter().enumerate().skip(OUTPUTS) {
            let want = (clock - k) as f32 * 0.01;
            assert!((value - want).abs() < 1e-6, "out{} at clock {clock}", k + 1);
        }
    }
}

/// In Input mode every stage starts with the input's value on the first
/// frame, not a seeded value, so a pitch line's first notes are the line's
/// own (practitioner review, 2026-12-13).
#[test]
fn input_mode_starts_with_the_input() {
    let mut module = register(&[(ShiftRegister::SOURCE, INPUT), (ShiftRegister::MODE, VALUES)]);
    let input = [0.25; 4];
    let silent = [0.0; 4];
    let outs = play(&mut module, &input, &silent, &silent);
    for (k, out) in outs.iter().take(OUTPUTS).enumerate() {
        assert_eq!(out, &vec![0.25; 4], "out{}", k + 1);
    }

    // The first clock shifts the line in behind the same value.
    let mut module = register(&[(ShiftRegister::SOURCE, INPUT), (ShiftRegister::MODE, VALUES)]);
    let input = [0.1, 0.1, 0.2, 0.2];
    let outs = play(&mut module, &input, &clocks(2), &silent);
    assert_eq!(outs[0][2], 0.2);
    assert_eq!(outs[1][2], 0.1);
    assert_eq!(outs[2][2], 0.1);

    // In Gates mode a high input starts every stage high.
    let mut module = register(&[(ShiftRegister::SOURCE, INPUT)]);
    let outs = play(&mut module, &[1.0; 2], &silent[..2], &silent[..2]);
    for (k, out) in outs.iter().take(OUTPUTS).enumerate() {
        assert_eq!(out, &vec![1.0; 2], "out{}", k + 1);
    }
}

/// A reset in Input mode fills every stage with the input's value on the
/// reset's frame.
#[test]
fn a_reset_in_input_mode_refills_from_the_input() {
    let mut module = register(&[(ShiftRegister::SOURCE, INPUT), (ShiftRegister::MODE, VALUES)]);
    let clock = clocks(10);
    let input: Vec<f32> = (0..clock.len()).map(|i| (i / 2) as f32 * 0.01).collect();
    let silent = vec![0.0; clock.len()];
    play(&mut module, &input, &clock, &silent);
    let outs = play(&mut module, &[0.7, 0.7], &[0.0, 0.0], &[1.0, 0.0]);
    for (k, out) in outs.iter().take(OUTPUTS).enumerate() {
        assert_eq!(out, &vec![0.7; 2], "out{}", k + 1);
    }
}

/// In Gates mode, Input mode reads the input as a gate with the gate
/// thresholds, so a high input of 0.3 is still high after 0.8.
#[test]
fn input_mode_reads_a_gate() {
    let mut module = register(&[(ShiftRegister::SOURCE, INPUT)]);
    let clock = clocks(3);
    let input = [0.8, 0.8, 0.3, 0.3, 0.05, 0.05];
    let silent = vec![0.0; clock.len()];
    let out = after_each_clock(&play(&mut module, &input, &clock, &silent)[0]);
    assert_eq!(out, vec![1.0, 1.0, 0.0]);
}

/// `stepped` is stages 1 to 8 read as bits, stage 1 the highest.
#[test]
fn stepped_is_the_stages_as_bits() {
    let mut module = register(&[(ShiftRegister::SEED, 77.0)]);
    let clock = clocks(50);
    let silent = vec![0.0; clock.len()];
    let outs = play(&mut module, &silent, &clock, &silent);
    for i in 0..clock.len() {
        let bits: f32 = (0..OUTPUTS).map(|k| outs[k][i] * 0.5_f32.powi(k as i32 + 1)).sum();
        assert_eq!(outs[ShiftRegister::STEPPED][i], bits, "frame {i}");
        let number = outs[ShiftRegister::STEPPED][i] * 256.0;
        assert_eq!(number, number.round(), "frame {i}");
    }
}

/// The stage coming round changes at about the chance set: over 10 000
/// clocks at 25 %, within a few percent of 2 500. A change of 1 inverts the
/// loop each time round, so it repeats every two lengths.
#[test]
fn changes_come_at_the_chance_set() {
    let length = 4;
    let clock = clocks(10_000);
    let silent = vec![0.0; clock.len()];
    let mut module = register(&[(ShiftRegister::LENGTH, length as f32), (ShiftRegister::CHANGE, 0.25)]);
    let out = after_each_clock(&play(&mut module, &silent, &clock, &silent)[0]);
    let flips = (length..out.len()).filter(|&k| out[k] != out[k - length]).count();
    assert!((2_300..2_700).contains(&flips), "{flips} flips");

    let mut module = register(&[(ShiftRegister::LENGTH, length as f32), (ShiftRegister::CHANGE, 1.0)]);
    let out = after_each_clock(&play(&mut module, &silent, &clock, &silent)[0]);
    for k in length..out.len() {
        assert_ne!(out[k], out[k - length], "clock {k}");
        if k >= 2 * length {
            assert_eq!(out[k], out[k - 2 * length], "clock {k}");
        }
    }
}

/// The same seed gives the same output, and another seed another output.
#[test]
fn the_seed_makes_it_repeatable() {
    let clock = clocks(500);
    let silent = vec![0.0; clock.len()];
    let render = |seed: f32| {
        let mut module = register(&[(ShiftRegister::SEED, seed), (ShiftRegister::CHANGE, 0.1)]);
        play(&mut module, &silent, &clock, &silent)
    };
    assert_eq!(render(5.0), render(5.0));
    assert_ne!(render(5.0), render(6.0));
}

/// The stages start seeded, so a fixed Gates loop is not silent.
#[test]
fn the_stages_start_seeded() {
    let module = register(&[]);
    let high = (0..STAGES).filter(|&k| is_high(module.stages[k])).count();
    assert!((1..STAGES).contains(&high), "{high} of {STAGES} stages high");
}

/// A reset and a clock on one frame: the reset fills the stages from the
/// seed first, and the clock shifts them, so the output after it is the same
/// as a fresh module's after one clock.
#[test]
fn reset_comes_before_the_clock() {
    let mut fresh = register(&[(ShiftRegister::CHANGE, 0.5)]);
    let mut played = register(&[(ShiftRegister::CHANGE, 0.5)]);
    let clock = clocks(20);
    let silent = vec![0.0; clock.len()];
    play(&mut played, &silent, &clock, &silent);
    let one = [1.0, 0.0];
    let outs_fresh = play(&mut fresh, &silent[..2], &one, &silent[..2]);
    // An edge on the reset with an edge on the clock: both rise on frame 0.
    let outs_played = play(&mut played, &silent[..2], &one, &one);
    assert_eq!(outs_fresh, outs_played);
}

/// A state copy in Input mode keeps every stage, on the copy's own channel:
/// only its stream starts again (stereo spec, rule 27).
#[test]
fn a_copy_keeps_its_stages() {
    let mut original = register(&[(ShiftRegister::SOURCE, INPUT)]);
    let clock = clocks(8);
    let input: Vec<f32> = (0..clock.len()).map(|i| if i % 6 < 2 { 1.0 } else { 0.0 }).collect();
    let silent = vec![0.0; clock.len()];
    play(&mut original, &input, &clock, &silent);
    let held = original.stages;
    let mut copy = register(&[(ShiftRegister::SOURCE, INPUT)]);
    assert!(copy.copy_state_from(&original));
    let frames = 4;
    let still = vec![0.0; frames];
    let mut outs = vec![vec![0.0; frames]; OUTPUTS + 1];
    let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    kudelma_core::testing::run_with_transport_and_channel(
        &mut copy,
        RATE,
        kudelma_core::TransportInfo::default(),
        &[&still, &still, &still],
        &[true, true, true],
        &mut parts,
        &[],
        1,
    );
    assert_eq!(copy.stages, held, "the copy's stages");
    for (k, out) in outs.iter().take(OUTPUTS).enumerate() {
        assert_eq!(out[0], held[k], "out{}", k + 1);
    }
}

/// A copy that is reset before it runs fills its stages from its own side's
/// stream, as a fresh module on that side does.
#[test]
fn a_reset_copy_refills_for_its_own_side() {
    let mut fresh = register(&[]);
    run_right(&mut fresh);
    let original = register(&[]);
    let mut copy = register(&[]);
    assert!(copy.copy_state_from(&original));
    copy.reset();
    run_right(&mut copy);
    assert_eq!(copy.stages, fresh.stages);
}

/// Plays `clock` on `channel`, with `in` and `reset` silent, and returns the outputs.
fn run_on(module: &mut ShiftRegister, channel: usize, clock: &[f32]) -> Vec<Vec<f32>> {
    let frames = clock.len();
    let still = vec![0.0; frames];
    let mut outs = vec![vec![0.0; frames]; OUTPUTS + 1];
    let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    kudelma_core::testing::run_with_transport_and_channel(
        module,
        RATE,
        kudelma_core::TransportInfo::default(),
        &[&still, clock, &still],
        &[true, true, true],
        &mut parts,
        &[],
        channel,
    );
    outs
}

/// Plays one silent frame on the right side.
fn run_right(module: &mut ShiftRegister) {
    run_on(module, 1, &[0.0]);
}

/// A copy given a new seed before it runs fills its stages from its own
/// side's stream for that seed, as a fresh module on that side does, so the
/// two sides never become one (stereo spec, rule 27).
#[test]
fn a_new_seed_on_a_copy_refills_for_its_own_side() {
    let mut fresh = register(&[(ShiftRegister::SEED, 7.0)]);
    run_right(&mut fresh);
    let original = register(&[]);
    let mut copy = register(&[]);
    assert!(copy.copy_state_from(&original));
    copy.set_param(ShiftRegister::SEED, 7.0);
    run_right(&mut copy);
    assert_eq!(copy.stages, fresh.stages);
    let mut left = register(&[(ShiftRegister::SEED, 7.0)]);
    run_on(&mut left, 0, &[0.0]);
    assert_ne!(copy.stages, left.stages, "the sides differ");
}

/// In Loop mode with changes, a copy keeps the stages but draws its changes
/// from its own side's stream from the start, so its later changes are not
/// the original's.
#[test]
fn a_copy_draws_changes_from_its_own_stream() {
    let mut original = register(&[(ShiftRegister::CHANGE, 0.5)]);
    let clock = clocks(64);
    run_on(&mut original, 0, &clocks(4));
    let mut copy = register(&[(ShiftRegister::CHANGE, 0.5)]);
    assert!(copy.copy_state_from(&original));
    assert_eq!(copy.stages, original.stages);
    let left = run_on(&mut original, 0, &clock);
    let right = run_on(&mut copy, 1, &clock);
    assert_ne!(left[0], right[0], "the copy draws its own changes");
}

/// A copy from another kind of module is refused, and changes nothing.
#[test]
fn a_copy_from_another_module_is_refused() {
    let mut module = register(&[]);
    let stages = module.stages;
    let create = logic::STATE_MACHINE.role.factory().expect("a DSP module");
    let other = create(&kudelma_core::ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    assert!(!module.copy_state_from(other.as_ref()));
    assert_eq!(module.stages, stages);
}

/// A parameter index past the last changes nothing.
#[test]
fn an_unknown_parameter_changes_nothing() {
    let mut module = register(&[]);
    let stages = module.stages;
    module.set_param(SHIFT_REGISTER.params.len(), 3.0);
    assert_eq!(module.stages, stages);
    assert_eq!((module.length, module.change, module.seed), (8.0, 0.1, 1));
}

/// A seed that an assignment moves refills the stages on the frame it
/// changes, as a turned seed does, and the same seed again changes nothing.
#[test]
fn a_modulated_seed_refills_on_its_frame() {
    let mut module = register(&[]);
    let frames = 4;
    let still = vec![0.0; frames];
    let seed = [1.0, 1.0, 7.0, 7.0];
    let mut outs = vec![vec![0.0; frames]; OUTPUTS + 1];
    let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    kudelma_core::testing::run_assigned(
        &mut module,
        RATE,
        &[&still, &still, &still],
        &[true, true, true],
        &mut parts,
        &[(ShiftRegister::SEED, &seed)],
    );
    let seeded = seeded(7.0);
    let first = register(&[]);
    assert_eq!(module.stages, seeded.stages);
    for (k, out) in outs.iter().take(OUTPUTS).enumerate() {
        assert_eq!(out[1], first.stages[k], "out{} before the change", k + 1);
        assert_eq!(out[2], seeded.stages[k], "out{} on the change", k + 1);
    }
}

/// A register given `seed`, after the one frame on which it refills.
fn seeded(seed: f32) -> ShiftRegister {
    let mut module = register(&[(ShiftRegister::SEED, seed)]);
    play(&mut module, &[0.0], &[0.0], &[0.0]);
    module
}

/// A new seed refills the stages on the next frame with the mode in use:
/// Values, when an assignment moves the mode there from Gates.
#[test]
fn a_new_seed_refills_with_the_mode_in_use() {
    let mut module = register(&[]);
    module.set_param(ShiftRegister::SEED, 7.0);
    let still = [0.0];
    let mut outs = vec![vec![0.0; 1]; OUTPUTS + 1];
    let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    kudelma_core::testing::run_assigned(
        &mut module,
        RATE,
        &[&still, &still, &still],
        &[true, true, true],
        &mut parts,
        &[(ShiftRegister::MODE, &[1.0])],
    );
    let values = seeded_values(7.0);
    assert_eq!(module.stages, values);
    assert!(
        module.stages.iter().any(|&v| v != 0.0 && v != 1.0),
        "the stages hold values, not gates: {:?}",
        module.stages
    );
}

/// The stages of a register in Values mode given `seed`, after one frame.
fn seeded_values(seed: f32) -> [f32; STAGES] {
    let mut module = register(&[(ShiftRegister::MODE, 1.0), (ShiftRegister::SEED, seed)]);
    play(&mut module, &[0.0], &[0.0], &[0.0]);
    module.stages
}
