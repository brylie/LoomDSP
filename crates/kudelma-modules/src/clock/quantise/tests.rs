use super::*;
use kudelma_core::testing::{run, run_with_context, run_with_transport};
use kudelma_core::{ModuleConfig, TimeSignature, TransportInfo, TransportSettings};

const RATE: f32 = 48_000.0;
/// The choices of `source` after Notes, the default.
const PHASE: f32 = 1.0;
const CLOCK: f32 = 2.0;

/// A Clock Quantise with these parameters, as the `Controller` starts one.
fn module(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = QUANTISE.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    for &(index, value) in params {
        m.set_param(index, value);
    }
    m
}

/// The frames where `samples` is high.
fn high(samples: &[f32]) -> Vec<usize> {
    (0..samples.len()).filter(|&i| samples[i] > 0.5).collect()
}

/// The trigger and gate outputs over the inputs, every input cabled.
fn process(m: &mut dyn Module, input: &[f32], phase: &[f32], clock: &[f32], reset: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut trigger, mut gate) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    run(
        m,
        RATE,
        &[input, phase, clock, reset],
        &[true, true, true, true],
        &mut [&mut trigger, &mut gate],
        &[],
    );
    (trigger, gate)
}

/// A ramp that wraps every `period` frames, for `frames` frames.
fn ramp(period: usize, frames: usize) -> Vec<f32> {
    (0..frames).map(|i| (i % period) as f32 / period as f32).collect()
}

/// Pulses of one frame at `at`.
fn pulses(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| if at.contains(&i) { 1.0 } else { 0.0 }).collect()
}

/// A trigger between grid points waits for the next one; one on a grid
/// frame goes at once; several rises before one grid point give one.
#[test]
fn a_trigger_waits_for_the_next_grid_point() {
    // A cycle of 400 frames with 4 steps: grid points at 0, 100, 200, 300.
    let phase = ramp(400, 400);
    let zeros = vec![0.0; 400];
    let mut m = module(&[(Quantise::STEPS, 4.0)]);
    let input = pulses(400, &[30, 100, 210, 230, 250]);
    let (trigger, gate) = process(m.as_mut(), &input, &phase, &zeros, &zeros);
    assert_eq!(high(&trigger), [100, 300]);
    // The first: one grid step of gate, 100 to 199. The rise on 100 is on a
    // grid point, so the gate stays high, and falls at 200 where the input is
    // low with no rise since. The three rises from 210 give one, at 300.
    assert_eq!(high(&gate), (100..200).chain(300..400).collect::<Vec<_>>());
}

/// A held gate starts and ends on grid points.
#[test]
fn a_held_gate_starts_and_ends_on_the_grid() {
    let phase = ramp(400, 800);
    let zeros = vec![0.0; 800];
    let input: Vec<f32> = (0..800)
        .map(|i| if (130..520).contains(&i) { 1.0 } else { 0.0 })
        .collect();
    let mut m = module(&[(Quantise::STEPS, 4.0)]);
    let (trigger, gate) = process(m.as_mut(), &input, &phase, &zeros, &zeros);
    assert_eq!(high(&trigger), [200]);
    assert_eq!(high(&gate), (200..600).collect::<Vec<_>>());
}

/// A reset drops a held event and ends the gate, with no trigger; a reset
/// and a rise on one frame still hold the rise.
#[test]
fn a_reset_drops_what_waits() {
    let phase = ramp(400, 400);
    let zeros = vec![0.0; 400];
    let mut m = module(&[(Quantise::STEPS, 4.0)]);
    let input = pulses(400, &[30, 250]);
    let reset = pulses(400, &[60, 250]);
    let (trigger, _) = process(m.as_mut(), &input, &phase, &zeros, &reset);
    assert_eq!(high(&trigger), [300]);
}

/// In Clock mode with no phase cable, each clock is a grid point.
#[test]
fn clock_mode_uses_the_clock() {
    let mut m = module(&[(Quantise::SOURCE, CLOCK)]);
    let input = pulses(300, &[5, 150]);
    let clock = pulses(300, &[0, 100, 200]);
    let zeros = vec![0.0; 300];
    let (mut trigger, mut gate) = (vec![0.0; 300], vec![0.0; 300]);
    run(
        m.as_mut(),
        RATE,
        &[&input, &zeros, &clock, &zeros],
        &[true, false, true, true],
        &mut [&mut trigger, &mut gate],
        &[],
    );
    assert_eq!(high(&trigger), [100, 200]);
    // A phase cable wins over the mode: the grid is then the phase.
    let mut m = module(&[(Quantise::SOURCE, CLOCK), (Quantise::STEPS, 2.0)]);
    let phase = ramp(300, 300);
    let (trigger, _) = process(m.as_mut(), &input, &phase, &clock, &zeros);
    assert_eq!(high(&trigger), [150]);
}

/// A launch pressed while the transport is stopped waits, and plays on bar
/// 1 when it starts.
#[test]
fn a_launch_while_stopped_plays_on_bar_one() {
    let mut m = module(&[]);
    let stopped = TransportInfo::new(
        RATE,
        TransportSettings {
            running: false,
            ..TransportSettings::default()
        },
        0.0,
    );
    let input = pulses(64, &[10]);
    let zeros = vec![0.0; 64];
    let (mut trigger, mut gate) = (vec![0.0; 64], vec![0.0; 64]);
    let ctx = ProcessContext::new(RATE, 64, &[]).with_transport(stopped);
    run_with_context(
        m.as_mut(),
        &ctx,
        &[&input, &zeros, &zeros, &zeros],
        &[true, false, true, true],
        &mut [&mut trigger, &mut gate],
    );
    assert!(high(&trigger).is_empty());
    let running = TransportInfo::new(RATE, TransportSettings::default(), 0.0);
    let ctx = ProcessContext::new(RATE, 64, &[]).with_transport(running);
    let bar: Vec<f32> = (0..64).map(|i| running.bar_phase_at(i)).collect();
    run_with_context(
        m.as_mut(),
        &ctx,
        &[&zeros, &bar, &zeros, &zeros],
        &[true, false, true, true],
        &mut [&mut trigger, &mut gate],
    );
    assert_eq!(high(&trigger), [0]);
}

/// The sample rate of the Notes tests: one sample is a millisecond, so the
/// longest note length passes in few frames.
const SLOW: f32 = 1_000.0;

/// A transport at 300 BPM that runs from `position`, in quarter
/// notes. A quarter note is 200 frames.
fn song(time_signature: TimeSignature, position: f64) -> TransportInfo {
    let settings = TransportSettings {
        tempo: 300.0,
        time_signature,
        running: true,
    };
    TransportInfo::new(SLOW, settings, position)
}

/// The frames where the trigger output of `m` is high, with no cable in
/// `phase` or `clock`: `input` on the trigger input, in blocks of `block`.
fn released(m: &mut dyn Module, input: &[f32], transport: TransportInfo, block: usize) -> Vec<usize> {
    let mut trigger = vec![0.0; input.len()];
    for (n, out) in trigger.chunks_mut(block).enumerate() {
        let (at, frames) = (n * block, out.len());
        let now = transport.later(at);
        let bar: Vec<f32> = (0..frames).map(|i| now.bar_phase_at(i)).collect();
        let (zeros, mut gate) = (vec![0.0; frames], vec![0.0; frames]);
        run_with_transport(
            m,
            SLOW,
            now,
            &[&input[at..at + frames], &bar, &zeros, &zeros],
            &[true, false, false, true],
            &mut [out, &mut gate],
            &[],
        );
    }
    high(&trigger)
}

/// A trigger every second frame, so one waits at every grid point more than
/// a frame after the last, and the output shows the whole grid.
fn always_waiting(frames: usize) -> Vec<f32> {
    (0..frames).map(|i| if i % 2 == 0 { 1.0 } else { 0.0 }).collect()
}

/// The grid of every note length, in three time signatures, is where a Clock
/// of that length with no swing fires.
#[test]
fn a_note_length_is_the_grid_of_a_clock() {
    let ModuleRole::Dsp(create) = crate::clock::CLOCK.role else {
        unreachable!()
    };
    let clock_note = param_index!(crate::clock::CLOCK, "note");
    const FRAMES: usize = 12_000;
    for signature in [(4, 4), (3, 4), (7, 8)] {
        let transport = song(TimeSignature::new(signature.0, signature.1), 0.0);
        for (note, name) in NOTE_LENGTHS.iter().enumerate() {
            let mut clock = create(&ModuleConfig {
                sample_rate: SLOW,
                max_block: FRAMES,
            });
            clock.set_param(clock_note, note as f32);
            let (mut phase, mut fires, mut gate) = (vec![0.0; FRAMES], vec![0.0; FRAMES], vec![0.0; FRAMES]);
            run_with_transport(
                clock.as_mut(),
                SLOW,
                transport,
                &[],
                &[],
                &mut [&mut phase, &mut fires, &mut gate],
                &[],
            );
            let expected = high(&fires);
            assert!(expected.len() > 1, "{name} in {signature:?}");
            for block in [1, 77, 512] {
                let mut m = module(&[(Quantise::NOTE, note as f32)]);
                let grid = released(m.as_mut(), &always_waiting(FRAMES), transport, block);
                assert_eq!(grid, expected, "{name} in {signature:?}, block {block}");
            }
        }
    }
}

/// The defaults, Notes at 1 bar, give the bar line, as Phase does with no
/// cable and one step.
#[test]
fn the_defaults_are_the_bar_line() {
    let transport = song(TimeSignature::FOUR_FOUR, 1.5);
    let input = always_waiting(4_000);
    let notes = released(module(&[]).as_mut(), &input, transport, 77);
    let phase = released(module(&[(Quantise::SOURCE, PHASE)]).as_mut(), &input, transport, 77);
    // A bar is 800 frames, and the song starts 300 frames into the first.
    assert_eq!(notes, [500, 1_300, 2_100, 2_900, 3_700]);
    assert_eq!(phase, notes);
}

/// A turn of Note length, or a change of source into Notes, is no grid point
/// by itself: what waits goes on waiting.
#[test]
fn a_new_note_length_releases_nothing() {
    let transport = song(TimeSignature::FOUR_FOUR, 0.0);
    // The event comes on frame 350, late in the second beat of 200 frames.
    let input = pulses(1_000, &[350]);
    for (first, then) in [
        ((Quantise::NOTE, 6.0), (Quantise::NOTE, 12.0)),
        ((Quantise::SOURCE, CLOCK), (Quantise::SOURCE, 0.0)),
    ] {
        let mut m = module(&[(Quantise::NOTE, 12.0), first]);
        assert!(released(m.as_mut(), &input[..390], transport, 77).is_empty());
        m.set_param(then.0, then.1);
        let later = released(m.as_mut(), &input[390..], transport.later(390), 77);
        assert_eq!(later, [10], "the next quarter note, frame 400");
    }
}

/// While the transport is stopped, Notes has no grid point.
#[test]
fn notes_wait_while_stopped() {
    let stopped = TransportInfo::new(
        SLOW,
        TransportSettings {
            running: false,
            ..TransportSettings::default()
        },
        0.0,
    );
    let mut m = module(&[]);
    assert!(released(m.as_mut(), &pulses(200, &[10]), stopped, 77).is_empty());
}

/// A jump into the middle of a note is no grid point: the event waits for
/// the next one.
#[test]
fn a_jump_is_no_grid_point() {
    let mut m = module(&[(Quantise::NOTE, 12.0)]);
    let before = song(TimeSignature::FOUR_FOUR, 0.0);
    assert!(released(m.as_mut(), &pulses(190, &[150]), before, 77).is_empty());
    // To frame 850: 50 frames into a beat, whose phase is lower.
    let after = song(TimeSignature::FOUR_FOUR, 4.25).with_jump(true);
    assert_eq!(released(m.as_mut(), &vec![0.0; 300], after, 77), [150]);
}
