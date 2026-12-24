use super::*;
use kudelma_core::ModuleConfig;
use kudelma_core::testing::run;

/// What the module sent over a render.
struct Outputs {
    trigger: Vec<f32>,
    gate: Vec<f32>,
    accent: Vec<f32>,
}

impl Outputs {
    /// The frames where `samples` is high.
    fn high(samples: &[f32]) -> Vec<usize> {
        (0..samples.len()).filter(|&i| samples[i] > 0.5).collect()
    }
}

/// A module with these parameters, as the `Controller` starts one.
fn module(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = EUCLID.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: 48_000.0,
        max_block: 4_096,
    });
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m.reset();
    m
}

/// `module` over the inputs, in one block, with no cable in `phase`, for
/// Clock mode, which ignores it. In Phase mode an unplugged `phase` follows
/// the transport, which this call has stopped: use [`process_cabled`], or
/// [`process_running`] for the transport rule.
fn process_unpatched(m: &mut dyn Module, phase: &[f32], clock: &[f32], reset: &[f32]) -> Outputs {
    process_with(m, false, phase, clock, reset)
}

/// `module` over the inputs, in one block, with no cable in `phase` and the
/// transport running: `phase` stands for the bar phase the engine fills in.
fn process_running(m: &mut dyn Module, phase: &[f32], clock: &[f32], reset: &[f32]) -> Outputs {
    let (mut trigger, mut gate, mut accent) = (vec![0.0; phase.len()], vec![0.0; phase.len()], vec![0.0; phase.len()]);
    let transport = kudelma_core::TransportInfo::new(48_000.0, kudelma_core::TransportSettings::default(), 0.0);
    let ctx = ProcessContext::new(48_000.0, phase.len(), &[]).with_transport(transport);
    kudelma_core::testing::run_with_context(
        m,
        &ctx,
        &[phase, clock, reset],
        &[false, true, true],
        &mut [&mut trigger, &mut gate, &mut accent],
    );
    Outputs { trigger, gate, accent }
}

/// `module` over the inputs, in one block, with a cable in `phase`.
fn process_cabled(m: &mut dyn Module, phase: &[f32], clock: &[f32], reset: &[f32]) -> Outputs {
    process_with(m, true, phase, clock, reset)
}

/// `module` over the inputs, in one block, with or without a cable in
/// `phase`; `clock` and `reset` have cables.
fn process_with(m: &mut dyn Module, cabled: bool, phase: &[f32], clock: &[f32], reset: &[f32]) -> Outputs {
    let (mut trigger, mut gate, mut accent) = (vec![0.0; phase.len()], vec![0.0; phase.len()], vec![0.0; phase.len()]);
    run(
        m,
        48_000.0,
        &[phase, clock, reset],
        &[cabled, true, true],
        &mut [&mut trigger, &mut gate, &mut accent],
        &[],
    );
    Outputs { trigger, gate, accent }
}

/// A clock with a rising edge every 10 frames, starting at `first`.
fn clock_pulses(frames: usize, first: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            if i >= first && (i - first).is_multiple_of(10) {
                1.0
            } else {
                0.0
            }
        })
        .collect()
}

/// Clock mode with these parameters.
fn clocked(steps: f32, hits: f32, rotation: f32) -> Box<dyn Module> {
    module(&[
        (Euclid::SOURCE, 1.0),
        (Euclid::STEPS, steps),
        (Euclid::HITS, hits),
        (Euclid::ROTATION, rotation),
    ])
}

/// A phase covering `cycles` cycles over `frames` frames.
fn ramp(frames: usize, cycles: f32) -> Vec<f32> {
    (0..frames)
        .map(|i| {
            let x = i as f32 * cycles / frames as f32;
            x - x.floor()
        })
        .collect()
}

/// In Phase mode, 3 in 8 fires on steps 0, 3, and 6, with the accent on the
/// first (spec, acceptance).
#[test]
fn a_phase_plays_the_pattern() {
    let mut m = module(&[(Euclid::STEPS, 8.0), (Euclid::HITS, 3.0)]);
    let silent = vec![0.0; 800];
    let out = process_cabled(m.as_mut(), &ramp(800, 1.0), &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0, 300, 600]);
    assert_eq!(Outputs::high(&out.accent), [0]);
    assert_eq!(Outputs::high(&out.gate).len(), 300, "three steps of 100 frames");
}

/// Rotation moves the pattern later, and the accent with it.
#[test]
fn rotation_moves_the_hits_later() {
    let mut m = module(&[(Euclid::STEPS, 8.0), (Euclid::HITS, 3.0), (Euclid::ROTATION, 2.0)]);
    let silent = vec![0.0; 800];
    let out = process_cabled(m.as_mut(), &ramp(800, 1.0), &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0, 200, 500]);
    assert_eq!(Outputs::high(&out.accent), [200]);
}

/// A rotation above the steps goes round the pattern.
#[test]
fn a_rotation_above_the_steps_goes_round() {
    let mut m = module(&[(Euclid::STEPS, 8.0), (Euclid::HITS, 3.0), (Euclid::ROTATION, 10.0)]);
    let silent = vec![0.0; 800];
    let out = process_cabled(m.as_mut(), &ramp(800, 1.0), &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0, 200, 500]);
}

/// With 0 hits, nothing fires (spec).
#[test]
fn no_hits_is_silence() {
    let mut m = module(&[(Euclid::STEPS, 8.0), (Euclid::HITS, 0.0)]);
    let silent = vec![0.0; 800];
    let out = process_cabled(m.as_mut(), &ramp(800, 1.0), &silent, &silent);
    assert!(Outputs::high(&out.trigger).is_empty());
    assert!(Outputs::high(&out.gate).is_empty());
    assert!(Outputs::high(&out.accent).is_empty());
}

/// The gate stays high across hits next to each other, and each still fires.
#[test]
fn the_gate_stays_high_across_adjacent_hits() {
    let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0)]);
    let silent = vec![0.0; 400];
    let out = process_cabled(m.as_mut(), &ramp(400, 1.0), &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0, 100, 200, 300]);
    assert_eq!(Outputs::high(&out.gate).len(), 400);
}

/// One step fires once per cycle, because a wrap counts as entering the step
/// (decision in the spec), and a wrap in a longer pattern counts once.
#[test]
fn a_wrap_enters_the_step_once() {
    let mut one = module(&[(Euclid::STEPS, 1.0), (Euclid::HITS, 1.0)]);
    let silent = vec![0.0; 600];
    let out = process_cabled(one.as_mut(), &ramp(600, 3.0), &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0, 200, 400]);

    let mut four = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0)]);
    let out = process_cabled(four.as_mut(), &ramp(600, 3.0), &silent, &silent);
    let entries = Outputs::high(&out.trigger);
    assert_eq!(entries.len(), 12, "{entries:?}");
    assert!(entries.windows(2).all(|pair| pair[1] - pair[0] == 50), "{entries:?}");
}

/// A falling phase enters its steps too, firing from either direction (spec).
#[test]
fn a_falling_phase_fires() {
    let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0)]);
    let falling: Vec<f32> = ramp(400, 1.0).iter().map(|phase| 0.999 - phase).collect();
    let silent = vec![0.0; 400];
    let out = process_cabled(m.as_mut(), &falling, &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger).len(), 4);
}

/// A phase outside 0 to 1 is wrapped, so a large one still picks a step.
#[test]
fn a_phase_outside_the_range_is_wrapped() {
    let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0)]);
    let phase = [0.1, 2.3, -0.4, f32::MAX];
    let silent = [0.0; 4];
    let out = process_cabled(m.as_mut(), &phase, &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0, 1, 2, 3]);
}

/// A bad phase holds the step, with no false entry when it ends.
#[test]
fn a_bad_phase_holds_the_step() {
    let mut m = module(&[(Euclid::STEPS, 2.0), (Euclid::HITS, 2.0)]);
    let phase = [0.1, f32::NAN, f32::INFINITY, 0.2];
    let silent = [0.0; 4];
    let out = process_cabled(m.as_mut(), &phase, &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0]);
    assert_eq!(Outputs::high(&out.gate).len(), 4);
}

/// Changing `hits` mid-step takes effect at the next step (spec, acceptance).
#[test]
fn a_change_of_hits_waits_for_the_next_step() {
    let mut m = module(&[(Euclid::STEPS, 2.0), (Euclid::HITS, 2.0)]);
    let silent = vec![0.0; 100];
    process_cabled(m.as_mut(), &ramp(100, 0.25), &silent, &silent);
    m.set_param(Euclid::HITS, 1.0);
    // The rest of step 0, then step 1, which the new pattern leaves empty.
    let rest: Vec<f32> = (100..400).map(|i| i as f32 / 400.0).collect();
    let silent = vec![0.0; rest.len()];
    let out = process_cabled(m.as_mut(), &rest, &silent, &silent);
    let gate = Outputs::high(&out.gate);
    assert_eq!(
        gate,
        (0..100).collect::<Vec<_>>(),
        "high until step 0 ends, at frame 200"
    );
}

/// A turn of `steps` also waits: the step ends where the old count said.
#[test]
fn a_change_of_steps_waits_for_the_next_step() {
    let mut m = module(&[(Euclid::STEPS, 2.0), (Euclid::HITS, 2.0)]);
    let silent = vec![0.0; 100];
    process_cabled(m.as_mut(), &ramp(100, 0.25), &silent, &silent);
    m.set_param(Euclid::STEPS, 8.0);
    let rest: Vec<f32> = (100..400).map(|i| i as f32 / 400.0).collect();
    let silent = vec![0.0; rest.len()];
    let out = process_cabled(m.as_mut(), &rest, &silent, &silent);
    let fired = Outputs::high(&out.trigger);
    assert_eq!(fired.first(), Some(&100), "the first entry is at frame 200: {fired:?}");
}

/// A clock on the first frame enters step 0 (decision in the spec).
#[test]
fn a_clock_on_the_first_frame_plays_step_0() {
    let mut m = clocked(8.0, 3.0, 0.0);
    let clock = clock_pulses(80, 0);
    let silent = vec![0.0; 80];
    let out = process_unpatched(m.as_mut(), &silent, &clock, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0, 30, 60]);
    assert_eq!(Outputs::high(&out.accent), [0]);
}

/// The first clock long after frame 0, as when a module is added during
/// playback or a clock is patched in later, plays step 0, and nothing plays
/// before it.
#[test]
fn a_late_first_clock_plays_step_0() {
    let mut m = clocked(8.0, 3.0, 0.0);
    let clock = clock_pulses(180, 100);
    let silent = vec![0.0; 180];
    let out = process_unpatched(m.as_mut(), &silent, &clock, &silent);
    assert_eq!(Outputs::high(&out.trigger), [100, 130, 160]);
    assert_eq!(Outputs::high(&out.accent), [100]);
    assert!(Outputs::high(&out.gate).iter().all(|&frame| frame >= 100));
}

/// A reset ahead of a clock leaves step 0 to that clock, and nothing fires on
/// the reset's frame, so the pattern does not run one clock ahead.
#[test]
fn a_reset_ahead_of_a_clock_leaves_step_0_to_it() {
    let mut m = clocked(4.0, 4.0, 0.0);
    let clock = clock_pulses(60, 0);
    let mut reset = vec![0.0; 60];
    reset[25] = 1.0;
    let silent = vec![0.0; 60];
    let out = process_unpatched(m.as_mut(), &silent, &clock, &reset);
    assert_eq!(Outputs::high(&out.trigger), [0, 10, 20, 30, 40, 50]);
    assert_eq!(
        Outputs::high(&out.accent),
        [0, 30],
        "the clock after the reset is step 0"
    );
    assert!(!Outputs::high(&out.gate).contains(&25), "waiting is low");
}

/// A reset and a clock on the same frame give step 0 (spec, acceptance).
#[test]
fn a_reset_and_a_clock_together_give_step_0() {
    let mut m = clocked(4.0, 4.0, 0.0);
    let clock = clock_pulses(40, 0);
    let mut reset = vec![0.0; 40];
    reset[20] = 1.0;
    let silent = vec![0.0; 40];
    let out = process_unpatched(m.as_mut(), &silent, &clock, &reset);
    assert_eq!(Outputs::high(&out.accent), [0, 20]);
}

/// With fewer steps than the current step, the next clock wraps to 0.
#[test]
fn lowering_the_steps_wraps_the_next_clock() {
    let mut m = clocked(16.0, 16.0, 0.0);
    let clock = clock_pulses(150, 0);
    let silent = vec![0.0; 150];
    process_unpatched(m.as_mut(), &silent, &clock, &silent);
    m.set_param(Euclid::STEPS, 8.0);
    // Step 14 is playing. The next clock is step 0 of the shorter pattern.
    let clock = clock_pulses(10, 9);
    let silent = vec![0.0; 10];
    let out = process_unpatched(m.as_mut(), &silent, &clock, &silent);
    assert_eq!(Outputs::high(&out.accent), [9]);
}

/// In Clock mode an unplugged phase is ignored, and in Phase mode the clock
/// and reset are.
#[test]
fn each_source_ignores_the_other() {
    let frames = 40;
    let (clock, silent) = (clock_pulses(frames, 0), vec![0.0; frames]);
    let mut by_clock = clocked(4.0, 4.0, 0.0);
    let out = process_unpatched(by_clock.as_mut(), &ramp(frames, 5.0), &silent, &silent);
    assert!(Outputs::high(&out.trigger).is_empty(), "no clock, no step");

    // With the transport running from the start of the bar.
    let mut by_phase = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0)]);
    let still = vec![0.0; frames];
    let out = process_running(by_phase.as_mut(), &still, &clock, &clock);
    assert_eq!(Outputs::high(&out.trigger), [0]);
}

/// Going from Clock to Phase, with no cable and the transport running,
/// enters the phase's step silently and plays from its next boundary, as
/// the first running frame does. Going back stays on the current step, with
/// no wait (spec).
#[test]
fn a_change_of_source_follows_the_spec() {
    let mut m = clocked(4.0, 4.0, 0.0);
    let silent = [0.0; 3];
    process_unpatched(m.as_mut(), &silent, &[1.0, 0.0, 0.0], &silent);
    m.set_param(Euclid::SOURCE, 0.0);
    let out = process_running(m.as_mut(), &[0.3, 0.3, 0.6], &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [2], "silent in step 1, then step 2 fires");
    assert!(Outputs::high(&out.gate) == [2], "the gate waits for step 2 too");
    m.set_param(Euclid::SOURCE, 1.0);
    let out = process_unpatched(m.as_mut(), &[0.6, 0.6, 0.6], &[1.0, 0.0, 0.0], &silent);
    assert_eq!(Outputs::high(&out.trigger), [0], "the clock moves on from step 2");
    assert!(Outputs::high(&out.accent).is_empty(), "step 3 is not step 0");
}

/// `reset()` goes back to the wait, and a copy keeps the wait and the step.
#[test]
fn a_copy_and_a_reset_keep_the_wait() {
    let mut running = clocked(4.0, 4.0, 0.0);
    let silent = [0.0; 2];
    let mut copy = clocked(4.0, 4.0, 0.0);
    process_unpatched(running.as_mut(), &silent, &[1.0, 0.0], &silent);
    assert!(copy.copy_state_from(&*running));
    let out = process_unpatched(copy.as_mut(), &silent, &[1.0, 0.0], &silent);
    assert!(Outputs::high(&out.accent).is_empty(), "the copy carries on from step 0");

    copy.reset();
    let out = process_unpatched(copy.as_mut(), &silent, &[1.0, 0.0], &silent);
    assert_eq!(Outputs::high(&out.accent), [0], "the next clock is step 0 again");
}

/// A cable in `phase` drives the module in Clock mode, as in Phase mode,
/// and the clock and reset are ignored (ADR-0066).
#[test]
fn a_phase_cable_drives_clock_mode() {
    let frames = 40;
    let (clock, silent) = (clock_pulses(frames, 5), vec![0.0; frames]);
    let mut by_phase = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0)]);
    let want = process_cabled(by_phase.as_mut(), &ramp(frames, 1.0), &silent, &silent);
    let mut by_clock = clocked(4.0, 4.0, 0.0);
    let out = process_cabled(by_clock.as_mut(), &ramp(frames, 1.0), &clock, &clock);
    assert_eq!(Outputs::high(&out.trigger), [0, 10, 20, 30]);
    assert_eq!(out.trigger, want.trigger);
    assert_eq!(out.gate, want.gate);
    assert_eq!(out.accent, want.accent);
}

/// Plugging a phase cable into Clock mode enters the phase's step, as a
/// change from Clock to Phase does; pulling it stays on that step until the
/// next clock, as a change back does (p2-modules.md, Changing the source).
#[test]
fn plugging_and_pulling_follow_the_source_rules() {
    let mut m = clocked(4.0, 4.0, 0.0);
    let silent = [0.0; 2];
    let step = |m: &dyn Module| {
        let mut values = [0.0; 4];
        m.displays(&mut values);
        values[0]
    };
    process_unpatched(m.as_mut(), &silent, &[1.0, 0.0], &silent);
    assert_eq!(step(m.as_ref()), 1.0, "the first clock plays step 1");
    let out = process_cabled(m.as_mut(), &[0.6, 0.6], &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0], "plugged: phase 0.6 is the third step");
    assert_eq!(step(m.as_ref()), 3.0);
    let out = process_unpatched(m.as_mut(), &[0.1, 0.1], &silent, &silent);
    assert!(Outputs::high(&out.trigger).is_empty(), "pulled: it waits for a clock");
    assert_eq!(step(m.as_ref()), 3.0, "and stays on the third step");
    let out = process_unpatched(m.as_mut(), &[0.1, 0.1], &[1.0, 0.0], &silent);
    assert_eq!(Outputs::high(&out.trigger), [0]);
    assert_eq!(step(m.as_ref()), 4.0, "the clock moves on from there");
}

/// Pulling a phase cable in Phase mode, with the transport running, hands
/// the module to the bar: it enters the bar's step silently and plays from
/// the next boundary (p2-modules.md, Changing the source).
#[test]
fn pulling_the_cable_in_phase_mode_waits_for_the_next_boundary() {
    let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0)]);
    let silent = [0.0; 3];
    let out = process_cabled(m.as_mut(), &[0.1, 0.1, 0.1], &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [0]);
    let out = process_running(m.as_mut(), &[0.6, 0.6, 0.8], &silent, &silent);
    assert_eq!(Outputs::high(&out.trigger), [2], "silent in step 2, then step 3 fires");
}

/// `module` over the inputs in blocks of `block` frames, with a cable in
/// `phase`, so a fall is checked across block boundaries.
fn process_blocks(m: &mut dyn Module, block: usize, phase: &[f32], clock: &[f32], reset: &[f32]) -> Outputs {
    let mut all = Outputs {
        trigger: Vec::new(),
        gate: Vec::new(),
        accent: Vec::new(),
    };
    for start in (0..phase.len()).step_by(block) {
        let end = (start + block).min(phase.len());
        let out = process_cabled(m, &phase[start..end], &clock[start..end], &reset[start..end]);
        all.trigger.extend(out.trigger);
        all.gate.extend(out.gate);
        all.accent.extend(out.accent);
    }
    all
}

/// The frames where `samples` rises from low to high, the first frame
/// counting as a rise when it is high.
fn rises(samples: &[f32]) -> Vec<usize> {
    (0..samples.len())
        .filter(|&i| samples[i] > 0.5 && (i == 0 || samples[i - 1] <= 0.5))
        .collect()
}

/// The block sizes the reference tests use.
const BLOCKS: [usize; 3] = [1, 77, 512];

/// At the default length of 100%, the gate is high for the whole of each hit
/// step and low on each rest, in both modes, as before `length` existed.
#[test]
fn the_default_length_holds_the_whole_step() {
    let silent = vec![0.0; 800];
    let mut phased = module(&[(Euclid::STEPS, 8.0), (Euclid::HITS, 3.0)]);
    assert_eq!(phased.as_ref().param_glide(Euclid::LENGTH), None);
    let out = process_cabled(phased.as_mut(), &ramp(800, 1.0), &silent, &silent);
    let hits: Vec<usize> = (0..800).filter(|&i| [0, 3, 6].contains(&(i / 100))).collect();
    assert_eq!(Outputs::high(&out.gate), hits);

    let mut clock_mode = clocked(8.0, 3.0, 0.0);
    let out = process_unpatched(clock_mode.as_mut(), &silent, &clock_pulses(800, 0), &silent);
    let hits: Vec<usize> = (0..800).filter(|&i| [0, 3, 6].contains(&(i / 10 % 8))).collect();
    assert_eq!(Outputs::high(&out.gate), hits);
}

/// At 100% hits next to each other join into one gate; at 99% each hit has
/// its own gate, with a drop before the next.
#[test]
fn adjacent_hits_join_only_at_full_length() {
    let silent = vec![0.0; 400];
    for (length, gates) in [(1.0, 1), (0.99, 4)] {
        let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0), (Euclid::LENGTH, length)]);
        let out = process_cabled(m.as_mut(), &ramp(400, 1.0), &silent, &silent);
        assert_eq!(rises(&out.gate).len(), gates, "length {length}");
        assert_eq!(Outputs::high(&out.trigger), [0, 100, 200, 300]);
    }
}

/// In Phase mode the gate falls on the frame where the phase has moved the
/// length of a step from where the hit started, at every block size.
#[test]
fn a_phase_gate_falls_at_its_length() {
    // 512 frames over one cycle of 4 steps: 128 frames a step, so 25% is
    // 32 frames, and every value is exact in binary.
    let phase: Vec<f32> = (0..512).map(|i| i as f32 / 512.0).collect();
    let silent = vec![0.0; 512];
    for block in BLOCKS {
        let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0), (Euclid::LENGTH, 0.25)]);
        let out = process_blocks(m.as_mut(), block, &phase, &silent, &silent);
        let high: Vec<usize> = (0..512).filter(|i| i % 128 < 32).collect();
        assert_eq!(Outputs::high(&out.gate), high, "block {block}");
    }
}

/// A phase running backwards enters each step at its top, and the gate falls
/// the length of a step below that.
#[test]
fn a_backwards_phase_gate_falls_at_its_length() {
    let phase: Vec<f32> = (0..512).map(|i| (511.5 - i as f32) / 512.0).collect();
    let silent = vec![0.0; 512];
    for block in BLOCKS {
        let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0), (Euclid::LENGTH, 0.25)]);
        let out = process_blocks(m.as_mut(), block, &phase, &silent, &silent);
        let high: Vec<usize> = (0..512).filter(|i| i % 128 < 32).collect();
        assert_eq!(Outputs::high(&out.gate), high, "block {block}");
    }
}

/// A cabled first frame in the middle of a hit step starts the gate there,
/// and the length is measured from that point.
#[test]
fn a_gate_that_starts_mid_step_falls_from_where_it_started() {
    // Half way into step 0 of 4: the gate falls a quarter step later.
    let phase: Vec<f32> = (0..64).map(|i| 0.125 + i as f32 / 512.0).collect();
    let silent = vec![0.0; 64];
    let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0), (Euclid::LENGTH, 0.25)]);
    let out = process_cabled(m.as_mut(), &phase, &silent, &silent);
    assert_eq!(Outputs::high(&out.gate), (0..32).collect::<Vec<_>>());
}

/// In Clock mode the first hit has no measurement and holds its step; later
/// hits fall at the length of the time between the last two clocks, and a
/// reset keeps that time.
#[test]
fn a_clock_gate_falls_at_its_length_of_the_last_clock_time() {
    let mut m = module(&[
        (Euclid::SOURCE, 1.0),
        (Euclid::STEPS, 4.0),
        (Euclid::HITS, 4.0),
        (Euclid::LENGTH, 0.5),
    ]);
    let clock = clock_pulses(60, 0);
    let mut reset = vec![0.0; 60];
    reset[35] = 1.0;
    let out = process_unpatched(m.as_mut(), &vec![0.0; 60], &clock, &reset);
    // Frames 0 to 9 are the first step, whole; then 5 frames of each 10.
    // The reset at 35 ends the step, and the clock at 40 plays step 0 with
    // the time it kept.
    let mut high: Vec<usize> = (0..10).collect();
    for start in [10, 20, 30, 40, 50] {
        high.extend(start..start + 5);
    }
    assert_eq!(Outputs::high(&out.gate), high);
}

/// After a long pause in the clock, the old time does not hold a gate past
/// its step: the next clock ends it, and the clock after that measures anew.
#[test]
fn a_long_pause_never_holds_a_gate_past_its_step() {
    // 1 hit in 2 steps: step 0 a hit, step 1 a rest.
    let mut m = module(&[
        (Euclid::SOURCE, 1.0),
        (Euclid::STEPS, 2.0),
        (Euclid::HITS, 1.0),
        (Euclid::LENGTH, 0.5),
    ]);
    let mut clock = vec![0.0; 1100];
    for at in [0, 10, 1010, 1020, 1030] {
        clock[at] = 1.0;
    }
    let silent = vec![0.0; 1100];
    let out = process_unpatched(m.as_mut(), &silent, &clock, &silent);
    // The first hit has no measurement and holds its step.
    let mut high: Vec<usize> = (0..10).collect();
    // The hit at 1010, after the pause, would last 500 frames; the rest at
    // 1020 ends it. The hit at 1030 uses the 10 frames between the last two
    // clocks.
    high.extend(1010..1020);
    high.extend(1030..1035);
    assert_eq!(Outputs::high(&out.gate), high);
}

/// The length is read as a hit starts, so turning it mid-step changes the
/// next hit, not the one playing.
#[test]
fn a_change_of_length_waits_for_the_next_hit() {
    let phase: Vec<f32> = (0..512).map(|i| i as f32 / 512.0).collect();
    let silent = vec![0.0; 512];
    let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0), (Euclid::LENGTH, 0.25)]);
    let first = process_cabled(m.as_mut(), &phase[..16], &silent[..16], &silent[..16]);
    m.set_param(Euclid::LENGTH, 0.5);
    let rest = process_cabled(m.as_mut(), &phase[16..256], &silent[16..256], &silent[16..256]);
    let gate: Vec<f32> = first.gate.into_iter().chain(rest.gate).collect();
    let mut high: Vec<usize> = (0..32).collect();
    high.extend(128..192);
    assert_eq!(Outputs::high(&gate), high);
}

/// The time between clocks counts both ends' frames: with a clock every 10
/// frames, 55% of a step is 5.5 frames, so the gate is high for 6.
#[test]
fn the_clock_time_is_the_whole_spacing() {
    let mut m = module(&[
        (Euclid::SOURCE, 1.0),
        (Euclid::STEPS, 4.0),
        (Euclid::HITS, 4.0),
        (Euclid::LENGTH, 0.55),
    ]);
    let out = process_unpatched(m.as_mut(), &[0.0; 40], &clock_pulses(40, 0), &[0.0; 40]);
    // The first step has no measurement and holds; the rest are 6 frames.
    let mut high: Vec<usize> = (0..10).collect();
    for start in [10, 20, 30] {
        high.extend(start..start + 6);
    }
    assert_eq!(Outputs::high(&out.gate), high);
}

/// Every length the knob reads as 100% joins adjacent hits, as 100% does,
/// from 0.995 up; 0.9949 reads 99% and drops between hits. Steps of 1000
/// frames are long enough for a 99.49% gate to fall inside them.
#[test]
fn a_length_that_reads_100_percent_joins_adjacent_hits() {
    let silent = vec![0.0; 4000];
    for (length, gates) in [(0.996, 1), (0.995, 1), (0.9949, 4)] {
        let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0), (Euclid::LENGTH, length)]);
        let out = process_cabled(m.as_mut(), &ramp(4000, 1.0), &silent, &silent);
        assert_eq!(rises(&out.gate).len(), gates, "length {length}");
    }
}

/// A reset and a clock on one frame play step 0 with the time measured
/// before the reset.
#[test]
fn a_reset_and_a_clock_together_keep_the_clock_time() {
    let mut m = module(&[
        (Euclid::SOURCE, 1.0),
        (Euclid::STEPS, 4.0),
        (Euclid::HITS, 4.0),
        (Euclid::LENGTH, 0.5),
    ]);
    let mut reset = vec![0.0; 40];
    reset[20] = 1.0;
    let out = process_unpatched(m.as_mut(), &[0.0; 40], &clock_pulses(40, 0), &reset);
    assert_eq!(Outputs::high(&out.trigger), [0, 10, 20, 30]);
    // Step 0 again at 20, with the 10-frame time kept: 5 frames high.
    let mut high: Vec<usize> = (0..10).collect();
    for start in [10, 20, 30] {
        high.extend(start..start + 5);
    }
    assert_eq!(Outputs::high(&out.gate), high);
}

/// A bad phase in the middle of a gated step holds the step and the gate,
/// and the fall comes once a good phase has moved far enough.
#[test]
fn a_bad_phase_holds_the_gate() {
    let mut phase: Vec<f32> = (0..64).map(|i| i as f32 / 512.0).collect();
    for value in &mut phase[10..40] {
        *value = f32::NAN;
    }
    let silent = vec![0.0; 64];
    let mut m = module(&[(Euclid::STEPS, 4.0), (Euclid::HITS, 4.0), (Euclid::LENGTH, 0.25)]);
    let out = process_cabled(m.as_mut(), &phase, &silent, &silent);
    // High through the bad frames; it falls at frame 40, 40/128 of a step in.
    assert_eq!(Outputs::high(&out.gate), (0..40).collect::<Vec<_>>());
}

/// A clock-timed gate counts from the clock that started its hit. After a
/// plugged phase cable holds the same step, clocks that enter no step do
/// not restart its time.
#[test]
fn a_clock_gate_keeps_its_time_after_a_change_to_phase() {
    let mut m = module(&[
        (Euclid::SOURCE, 1.0),
        (Euclid::STEPS, 4.0),
        (Euclid::HITS, 4.0),
        (Euclid::LENGTH, 0.5),
    ]);
    // Clocks at 0, 10, and 20: the hit at 20 enters step 2 and falls 5
    // frames later.
    // Clock mode ignores the phase, but it reads 0.6 throughout, so the
    // plug is no jump of the phase.
    let first = process_unpatched(m.as_mut(), &[0.6; 21], &clock_pulses(21, 0), &[0.0; 21]);
    // From frame 21 a phase cable holds step 2, and clocks come every 2
    // frames.
    let mut clock = [0.0; 19];
    for at in [1, 3, 5, 7] {
        clock[at] = 1.0;
    }
    let rest = process_cabled(m.as_mut(), &[0.6; 19], &clock, &[0.0; 19]);
    assert!(Outputs::high(&rest.trigger).is_empty(), "the plug enters no step");
    let gate: Vec<f32> = first.gate.into_iter().chain(rest.gate).collect();
    let mut high: Vec<usize> = (0..10).collect();
    high.extend(10..15);
    high.extend(20..25);
    assert_eq!(Outputs::high(&gate), high);
}
