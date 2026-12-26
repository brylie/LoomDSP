use super::waiting::CAPACITY;
use super::*;
use kudelma_core::testing::{output_high, run, run_with_transport};
use kudelma_core::{TimeSignature, TransportSettings};

/// One sample is a millisecond, so times in seconds are easy to read.
const RATE: f32 = 1_000.0;
const SECONDS: f32 = 0.0;
const NOTES: f32 = 1.0;
/// The delay mode with no delay.
const OFF: f32 = 2.0;
const FROM_INPUT: f32 = 2.0;
const RESTART: f32 = 1.0;
const IGNORE: f32 = 0.0;

/// What the outputs did: the frames where the gate is high, as spans from the
/// first frame to the one after the last, and the frames of each trigger.
#[derive(Debug, PartialEq, Clone)]
struct Played {
    gates: Vec<(usize, usize)>,
    starts: Vec<usize>,
    ends: Vec<usize>,
}

/// A module configuration at a sample rate.
fn config(rate: f32) -> ModuleConfig {
    ModuleConfig {
        sample_rate: rate,
        max_block: 512,
    }
}

/// A shaper at [`RATE`] with these parameters.
fn shaper(params: &[(usize, f32)]) -> Shaper {
    let mut module = Shaper::new(&config(RATE));
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module
}

/// A gate input that is high in each span, from its first frame to before its
/// last.
fn spans(frames: usize, high: &[(usize, usize)]) -> Vec<f32> {
    (0..frames)
        .map(|i| trigger(high.iter().any(|&(from, to)| (from..to).contains(&i))))
        .collect()
}

/// The frames where `gate` is high, one sample each.
fn fired(out: &[f32]) -> Vec<usize> {
    (0..out.len()).filter(|&i| output_high(out[i])).collect()
}

/// Plays in blocks of `block`. `change` runs before the frame it is given, so
/// the blocks break there too, as a parameter change breaks them in the engine.
fn play_with(
    module: &mut Shaper,
    gate: &[f32],
    reset: &[f32],
    block: usize,
    changes: &[(usize, usize, f32)],
) -> Played {
    let frames = gate.len();
    let mut outs = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
    let mut at = 0;
    while at < frames {
        for &(_, index, value) in changes.iter().filter(|c| c.0 == at) {
            module.set_param(index, value);
        }
        let next = changes.iter().map(|c| c.0).filter(|&c| c > at).min().unwrap_or(frames);
        let to = (at + block).min(next).min(frames);
        let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(|out| &mut out[at..to]).collect();
        run(
            module,
            RATE,
            &[&gate[at..to], &reset[at..to]],
            &[true, true],
            &mut parts,
            &[],
        );
        at = to;
    }
    let mut gates = Vec::new();
    for (i, &x) in outs[0].iter().enumerate() {
        let before = i > 0 && output_high(outs[0][i - 1]);
        match (before, output_high(x)) {
            (false, true) => gates.push((i, frames)),
            (true, false) => gates.last_mut().unwrap().1 = i,
            _ => {}
        }
    }
    Played {
        gates,
        starts: fired(&outs[1]),
        ends: fired(&outs[2]),
    }
}

/// Plays a gate input with no reset, and checks that blocks of 1, 77, and 512
/// agree.
fn play(params: &[(usize, f32)], gate: &[f32], changes: &[(usize, usize, f32)]) -> Played {
    let silent = vec![0.0; gate.len()];
    let whole = play_with(&mut shaper(params), gate, &silent, 512, changes);
    for block in [1, 77] {
        let blocks = play_with(&mut shaper(params), gate, &silent, block, changes);
        assert_eq!(blocks, whole, "block {block}");
    }
    whole
}

/// A one-sample trigger becomes a gate of the set length, at once. The end
/// fires on the frame after its last.
#[test]
fn a_trigger_becomes_a_gate() {
    let input = spans(200, &[(10, 11), (100, 101)]);
    let played = play(&[(Shaper::LENGTH, 0.05)], &input, &[]);
    assert_eq!(played.gates, [(10, 60), (100, 150)]);
    assert_eq!(played.starts, [10, 100]);
    assert_eq!(played.ends, [60, 150]);
}

/// A long input gate is cut to the set length too.
#[test]
fn a_long_gate_is_cut() {
    let played = play(&[(Shaper::LENGTH, 0.05)], &spans(200, &[(10, 180)]), &[]);
    assert_eq!(played.gates, [(10, 60)]);
}

/// The delay moves the whole gate later.
#[test]
fn a_delay_moves_the_gate() {
    let params = [(Shaper::LENGTH, 0.05), (Shaper::DELAY, 0.3)];
    let played = play(&params, &spans(600, &[(10, 11), (20, 21), (100, 101)]), &[]);
    // The second takes over from the first while it plays.
    assert_eq!(played.gates, [(310, 370), (400, 450)]);
    assert_eq!(played.starts, [310, 320, 400]);
    assert_eq!(played.ends, [370, 450]);
}

/// From input keeps the input's length, with and without a delay.
#[test]
fn from_input_keeps_the_length() {
    let input = spans(600, &[(10, 60), (100, 101)]);
    let played = play(&[(Shaper::LENGTH_MODE, FROM_INPUT)], &input, &[]);
    assert_eq!(played.gates, [(10, 60), (100, 101)]);
    assert_eq!(played.starts, [10, 100]);
    assert_eq!(played.ends, [60, 101]);
    for (delay, shift) in [(0.02, 20), (0.3, 300)] {
        let played = play(
            &[(Shaper::LENGTH_MODE, FROM_INPUT), (Shaper::DELAY, delay)],
            &input,
            &[],
        );
        assert_eq!(
            played.gates,
            [(10 + shift, 60 + shift), (100 + shift, 101 + shift)],
            "delay {delay}"
        );
        assert_eq!(played.ends, [60 + shift, 101 + shift]);
    }
}

/// A gate held for longer than 32 bits of frames, over a day at 48 kHz, still
/// lasts as long as its input, after its delay.
#[test]
fn a_gate_held_for_over_a_day_keeps_its_length() {
    let mut module = shaper(&[(Shaper::LENGTH_MODE, FROM_INPUT), (Shaper::DELAY, 0.01)]);
    let start = play_with(&mut module, &spans(20, &[(0, 20)]), &[0.0; 20], 512, &[]);
    assert_eq!(start.gates, [(10, 20)]);
    let frames = u64::from(u32::MAX) + 2_000;
    module.now += frames;
    let end = play_with(&mut module, &spans(40, &[(0, 5)]), &[0.0; 40], 512, &[]);
    assert_eq!(end.gates, [(0, 15)], "the delay of 10 frames, after the fall");
    assert_eq!(end.ends, [15]);
}

/// Retrigger takes over the gate that plays, and gives it the new length. Off, it
/// drops a gate that comes due while another plays.
#[test]
fn retrigger_restarts_or_ignores() {
    let input = spans(300, &[(10, 11), (40, 41), (90, 91)]);
    let restart = [(Shaper::LENGTH, 0.06), (Shaper::RETRIGGER, RESTART)];
    let played = play(&restart, &input, &[]);
    assert_eq!(played.gates, [(10, 150)], "it stays high through every start");
    assert_eq!((played.starts, played.ends), (vec![10, 40, 90], vec![150]));
    let ignore = [(Shaper::LENGTH, 0.06), (Shaper::RETRIGGER, IGNORE)];
    let played = play(&ignore, &input, &[]);
    assert_eq!(played.gates, [(10, 70), (90, 150)]);
    assert_eq!((played.starts, played.ends), (vec![10, 90], vec![70, 150]));
}

/// Retrigger is judged when a gate is due, not when its trigger comes: a gate
/// whose trigger came while another played is heard when its own turn is free.
#[test]
fn retrigger_is_judged_when_a_gate_is_due() {
    let params = [
        (Shaper::LENGTH, 0.05),
        (Shaper::DELAY, 0.1),
        (Shaper::RETRIGGER, IGNORE),
    ];
    let played = play(&params, &spans(400, &[(10, 11), (70, 71), (130, 131)]), &[]);
    assert_eq!(played.gates, [(110, 160), (170, 220), (230, 280)]);
    // Turned off only while the second waits.
    let params = [(Shaper::LENGTH, 0.05), (Shaper::DELAY, 0.1)];
    let played = play(
        &params,
        &spans(400, &[(10, 11), (40, 41)]),
        &[(120, Shaper::RETRIGGER, IGNORE)],
    );
    assert_eq!(played.gates, [(110, 160)]);
}

/// Two gates that meet leave no low frame, and the end and the start fire
/// together.
#[test]
fn gates_that_meet_join() {
    for retrigger in [RESTART, IGNORE] {
        let params = [(Shaper::LENGTH, 0.05), (Shaper::RETRIGGER, retrigger)];
        let played = play(&params, &spans(200, &[(10, 11), (60, 61)]), &[]);
        assert_eq!(played.gates, [(10, 110)]);
        assert_eq!((played.starts, played.ends), (vec![10, 60], vec![60, 110]));
    }
}

/// A gate keeps the mode of its rise when the mode changes while it is high.
#[test]
fn a_gate_keeps_its_mode() {
    let input = spans(400, &[(10, 150), (200, 250)]);
    for delay in [0.0, 0.02] {
        let shift = (delay * RATE) as usize;
        let params = [
            (Shaper::LENGTH_MODE, FROM_INPUT),
            (Shaper::DELAY, delay),
            (Shaper::LENGTH, 0.01),
        ];
        let played = play(&params, &input, &[(60, Shaper::LENGTH_MODE, SECONDS)]);
        assert_eq!(played.gates, [(10 + shift, 150 + shift), (200 + shift, 210 + shift)]);
        let params = [
            (Shaper::LENGTH_MODE, SECONDS),
            (Shaper::DELAY, delay),
            (Shaper::LENGTH, 0.01),
        ];
        let played = play(&params, &input, &[(15, Shaper::LENGTH_MODE, FROM_INPUT)]);
        assert_eq!(played.gates, [(10 + shift, 20 + shift), (200 + shift, 250 + shift)]);
    }
}

/// Turning the delay down while a gate waits leaves that gate where it is, and
/// the next one passes it.
#[test]
fn a_shorter_delay_passes_a_waiting_gate() {
    let params = [(Shaper::LENGTH, 0.01), (Shaper::DELAY, 0.2)];
    let played = play(
        &params,
        &spans(400, &[(10, 11), (50, 51), (100, 101)]),
        &[(40, Shaper::DELAY, 0.02), (90, Shaper::DELAY, 0.0)],
    );
    assert_eq!(played.starts, [70, 100, 210]);
}

/// With a full queue, gates with a shorter delay still play on time, and the
/// ones that would start last are dropped.
#[test]
fn a_shorter_delay_is_not_held_up_by_a_full_queue() {
    // Two frames a trigger, so a delay of 2 s fills the queue in 1.024 s.
    let mut input: Vec<f32> = (0..1_400).map(|i| trigger(i % 2 == 0)).collect();
    input.extend(vec![0.0; 2_600]);
    let params = [(Shaper::LENGTH, 0.001), (Shaper::DELAY, 2.0)];
    let played = play(
        &params,
        &input,
        &[(1_200, Shaper::DELAY, 0.1), (1_300, Shaper::DELAY, 0.0)],
    );
    // The triggers of 1200 to 1298 play 100 later, and the rest at once.
    let soon: Vec<usize> = (1_300..1_400).step_by(2).collect();
    assert_eq!(played.starts[..50], soon);
    // The queue held 512 gates of delay 2 s. The 50 with the short delay each
    // dropped the latest of them.
    let late: Vec<usize> = (0..CAPACITY - 50).map(|n| 2_000 + 2 * n).collect();
    assert_eq!(played.starts[50..], late);
}

/// A dropped gate's fall is ignored, so nothing hangs and no other gate takes
/// its length: dropped by Ignore, and dropped by a full queue.
#[test]
fn the_fall_of_a_dropped_gate_is_ignored() {
    // Dropped by Ignore at 70, while the first plays. Its fall at 75 comes
    // while the first still plays, and must not end it.
    let params = [
        (Shaper::LENGTH_MODE, FROM_INPUT),
        (Shaper::RETRIGGER, IGNORE),
        (Shaper::DELAY, 0.02),
    ];
    let played = play(&params, &spans(400, &[(10, 60), (70, 75)]), &[(65, Shaper::DELAY, 0.0)]);
    assert_eq!(played.gates, [(30, 80)]);
    assert_eq!(played.ends, [80]);
    // Dropped by a full queue. An open gate is always the newest, so the only
    // open gate a full queue drops is the one that has just come. It lasts two
    // samples, and every gate that waits lasts one.
    let mut module = shaper(&[(Shaper::LENGTH_MODE, FROM_INPUT), (Shaper::DELAY, 2.0)]);
    let mut input: Vec<f32> = (0..2 * CAPACITY).map(|i| trigger(i % 2 == 0)).collect();
    input.extend([1.0, 1.0, 0.0, 0.0]);
    let silent = vec![0.0; input.len()];
    play_with(&mut module, &input, &silent, 512, &[]);
    let mut left = 0;
    while let Some(gate) = module.waiting.due(u64::MAX) {
        assert_eq!(gate.length, NonZeroU32::new(1), "gate {left}");
        left += 1;
    }
    assert_eq!(left, CAPACITY);
}

/// A reset ends the gate, drops those that wait, and fires no end. A rise on
/// its frame starts a gate. A gate input that stays high does not.
#[test]
fn a_reset_drops_everything() {
    let play = |params: &[(usize, f32)], gate: &[(usize, usize)], reset: &[(usize, usize)]| {
        play_with(&mut shaper(params), &spans(400, gate), &spans(400, reset), 77, &[])
    };
    let params = [(Shaper::LENGTH, 0.05), (Shaper::DELAY, 0.1)];
    let played = play(&params, &[(10, 11), (60, 61)], &[(120, 130)]);
    assert_eq!(played.gates, [(110, 120)]);
    assert!(played.ends.is_empty());
    let params = [(Shaper::LENGTH, 0.05)];
    let played = play(&params, &[(10, 11), (30, 31)], &[(30, 31)]);
    assert_eq!((played.starts, played.ends), (vec![10, 30], vec![80]));
    let params = [(Shaper::LENGTH_MODE, FROM_INPUT)];
    let played = play(&params, &[(10, 100), (150, 160)], &[(50, 51)]);
    assert_eq!(played.gates, [(10, 50), (150, 160)]);
    assert_eq!(played.ends, [160]);
}

/// Times are rounded once, to whole samples, at every sample rate, and a gate
/// plays for that many. A length is at least one sample.
#[test]
fn times_are_whole_samples() {
    for (rate, samples) in [(44_100.0f32, 441), (48_000.0, 480), (96_000.0, 960)] {
        let mut module = Shaper::new(&config(rate));
        assert_eq!(module.samples(f64::from(0.01f32)), samples, "{rate}");
        module.set_param(Shaper::LENGTH, 0.01);
        module.set_param(Shaper::DELAY, 0.01);
        let input = spans(3_000, &[(5, 6)]);
        let played = play_with(&mut module, &input, &vec![0.0; 3_000], 512, &[]);
        let start = 5 + samples as usize;
        assert_eq!(played.gates, [(start, start + samples as usize)], "{rate}");
    }
    let mut module = Shaper::new(&config(100.0));
    module.set_param(Shaper::LENGTH, 0.001);
    let input = spans(20, &[(5, 6)]);
    let played = play_with(&mut module, &input, &[0.0; 20], 512, &[]);
    assert_eq!(played.gates, [(5, 6)], "0.1 samples is one");
}

/// Bad values on the gate are low.
#[test]
fn bad_values_are_low() {
    let mut input = spans(100, &[(10, 11)]);
    input[50] = f32::NAN;
    input[60] = f32::NEG_INFINITY;
    let played = play(&[(Shaper::LENGTH, 0.005)], &input, &[]);
    assert_eq!(played.gates, [(10, 15)]);
}

/// The light shows the shaped gate.
#[test]
fn the_light_shows_the_gate() {
    let mut module = shaper(&[(Shaper::LENGTH, 0.01)]);
    let mut shown = [9.0];
    for (from, expected) in [(0, 1.0), (5, 1.0), (10, 0.0)] {
        let input = spans(5, if from == 0 { &[(0, 1)] } else { &[] });
        play_with(&mut module, &input, &[0.0; 5], 5, &[]);
        module.displays(&mut shown);
        // After frame 4, 9, and 14.
        assert_eq!(shown, [expected], "from {from}");
    }
}

/// A gate that starts and ends inside one block lights the light, and a reset
/// forgets it.
#[test]
fn a_gate_shorter_than_a_block_lights_the_light() {
    let mut module = shaper(&[(Shaper::LENGTH, 0.001)]);
    let mut shown = [9.0];
    for (fires, expected) in [(true, 1.0), (false, 0.0)] {
        let input = spans(50, if fires { &[(10, 11)] } else { &[] });
        play_with(&mut module, &input, &[0.0; 50], 50, &[]);
        module.displays(&mut shown);
        assert_eq!(shown, [expected]);
    }
    play_with(&mut module, &spans(50, &[(10, 11)]), &[0.0; 50], 50, &[]);
    module.reset();
    module.displays(&mut shown);
    assert_eq!(shown, [0.0], "after a reset");
}

/// Plays a trigger on frame 10 in notes, at a transport, and gives the span of
/// its gate. A delay note of `None` turns the delay off.
fn note_gate(transport: TransportInfo, length_note: f32, delay_note: Option<f32>) -> (usize, usize) {
    let mut module = shaper(&[
        (Shaper::LENGTH_MODE, NOTES),
        (Shaper::DELAY_MODE, if delay_note.is_some() { NOTES } else { OFF }),
        (Shaper::LENGTH_NOTE, length_note),
        (Shaper::DELAY_NOTE, delay_note.unwrap_or(0.0)),
    ]);
    let input = spans(8_000, &[(10, 11)]);
    let silent = vec![0.0; input.len()];
    let mut outs = vec![vec![0.0; input.len()]; 3];
    let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run_with_transport(
        &mut module,
        RATE,
        transport,
        &[&input, &silent],
        &[true, true],
        &mut parts,
        &[],
    );
    let high = fired(&outs[0]);
    (high[0], high[high.len() - 1] + 1)
}

/// A transport at `tempo` in 4/4, running or stopped.
fn transport(tempo: f64, running: bool) -> TransportInfo {
    TransportInfo::new(
        RATE,
        TransportSettings {
            tempo,
            time_signature: TimeSignature::FOUR_FOUR,
            running,
        },
        0.0,
    )
}

/// A length and a delay in notes are the same lengths as the Clock's, and they
/// work while the transport is stopped.
#[test]
fn notes_follow_the_tempo() {
    let rate = |name: &str| NOTE_LENGTHS.iter().position(|n| *n == name).unwrap() as f32;
    for running in [true, false] {
        // At 120 BPM and 1 sample per ms, a quarter note is 500 samples.
        let at = transport(120.0, running);
        assert_eq!(note_gate(at, rate("1/4"), None), (10, 510), "running {running}");
        assert_eq!(note_gate(at, rate("1/8 dotted"), None), (10, 385));
        assert_eq!(note_gate(at, rate("1 bar"), None), (10, 2_010));
        assert_eq!(note_gate(at, rate("1/16"), Some(rate("1/4"))), (510, 635));
        assert_eq!(note_gate(at, rate("1/16"), Some(rate("1 bar"))), (2_010, 2_135));
        assert_eq!(note_gate(transport(60.0, running), rate("1/4"), None), (10, 1_010));
    }
    assert_eq!(SHAPER.params[Shaper::DELAY_NOTE].options.choices, NOTE_LENGTHS);
}

/// The length and the delay each have their own unit: a length in notes with a
/// delay in seconds, a length in seconds with a delay in notes, and a length
/// from the input with a delay in notes. The times of a mode not chosen do
/// nothing.
#[test]
fn length_and_delay_have_their_own_units() {
    let quarter = NOTE_LENGTHS.iter().position(|n| *n == "1/4").unwrap() as f32;
    // At 120 BPM a quarter note is 500 samples.
    for (length_mode, delay_mode, gate) in [
        (SECONDS, SECONDS, (30, 80)),
        (NOTES, SECONDS, (30, 530)),
        (FROM_INPUT, SECONDS, (30, 37)),
        (SECONDS, NOTES, (510, 560)),
        (NOTES, NOTES, (510, 1_010)),
        (FROM_INPUT, NOTES, (510, 517)),
        (SECONDS, OFF, (10, 60)),
        (NOTES, OFF, (10, 510)),
    ] {
        let mut module = shaper(&[
            (Shaper::LENGTH_MODE, length_mode),
            (Shaper::DELAY_MODE, delay_mode),
            (Shaper::LENGTH, 0.05),
            (Shaper::DELAY, 0.02),
            (Shaper::LENGTH_NOTE, quarter),
            (Shaper::DELAY_NOTE, quarter),
        ]);
        let input = spans(2_000, &[(10, 17)]);
        let silent = vec![0.0; input.len()];
        let mut outs = vec![vec![0.0; input.len()]; 3];
        let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
        run_with_transport(
            &mut module,
            RATE,
            transport(120.0, true),
            &[&input, &silent],
            &[true, true],
            &mut parts,
            &[],
        );
        assert_eq!(
            fired(&outs[0]),
            (gate.0..gate.1).collect::<Vec<_>>(),
            "length mode {length_mode}, delay mode {delay_mode}"
        );
    }
}

/// A tempo change does not stretch a gate that waits or plays: its times were
/// fixed when its input rose.
#[test]
fn a_tempo_change_does_not_stretch_a_gate() {
    let quarter = NOTE_LENGTHS.iter().position(|n| *n == "1/4").unwrap() as f32;
    // At 120 BPM the gate waits until 500 and plays until 1000.
    for (change, what) in [(250, "while it waits"), (750, "while it plays")] {
        let mut module = shaper(&[
            (Shaper::LENGTH_MODE, NOTES),
            (Shaper::DELAY_MODE, NOTES),
            (Shaper::LENGTH_NOTE, quarter),
            (Shaper::DELAY_NOTE, quarter),
        ]);
        let input = spans(2_000, &[(0, 1)]);
        let silent = vec![0.0; 2_000];
        let mut outs = vec![vec![0.0; 2_000]; 3];
        for (from, to, tempo) in [(0, change, 120.0), (change, 2_000, 240.0)] {
            let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(|out| &mut out[from..to]).collect();
            run_with_transport(
                &mut module,
                RATE,
                transport(tempo, true),
                &[&input[from..to], &silent[from..to]],
                &[true, true],
                &mut parts,
                &[],
            );
        }
        assert_eq!(fired(&outs[0]), (500..1_000).collect::<Vec<_>>(), "{what}");
    }
}

/// The choice Percent of `length_mode`.
const PERCENT: f32 = 3.0;

/// In Percent, a gate lasts its share of the time between gates, from the
/// second gate on. The first, with nothing measured, uses `length`.
#[test]
fn percent_is_a_share_of_the_time_between_gates() {
    let params = [
        (Shaper::LENGTH_MODE, PERCENT),
        (Shaper::PERCENT, 0.25),
        (Shaper::LENGTH, 0.5),
    ];
    let input = spans(36_000, &[(0, 1), (12_000, 12_001), (24_000, 24_001)]);
    let played = play(&params, &input, &[]);
    assert_eq!(played.gates, [(0, 500), (12_000, 15_000), (24_000, 27_000)]);
}

/// A change of tempo changes the length one gate later, since the time to
/// the next gate is not known yet. A pause changes nothing.
#[test]
fn a_new_tempo_changes_the_length_one_gate_later() {
    let params = [(Shaper::LENGTH_MODE, PERCENT), (Shaper::LENGTH, 0.01)];
    let input = spans(3_000, &[(0, 1), (100, 101), (200, 201), (260, 261), (2_000, 2_001)]);
    let played = play(&params, &input, &[]);
    assert_eq!(
        played.gates,
        [(0, 10), (100, 150), (200, 250), (260, 290), (2_000, 2_030)]
    );
}

/// At 100% the gates join into one, and `start` still fires for each.
#[test]
fn at_all_of_the_time_gates_join() {
    let params = [
        (Shaper::LENGTH_MODE, PERCENT),
        (Shaper::PERCENT, 1.0),
        (Shaper::LENGTH, 0.1),
    ];
    let input = spans(350, &[(0, 1), (100, 101), (200, 201)]);
    let played = play(&params, &input, &[]);
    assert_eq!(played.gates, [(0, 300)]);
    assert_eq!(played.starts, [0, 100, 200]);
}

/// A share of less than one sample still gives a gate of one.
#[test]
fn the_shortest_share_is_one_sample() {
    let params = [
        (Shaper::LENGTH_MODE, PERCENT),
        (Shaper::PERCENT, 0.01),
        (Shaper::LENGTH, 0.001),
    ];
    let played = play(&params, &spans(40, &[(0, 1), (10, 11), (20, 21)]), &[]);
    assert_eq!(played.gates, [(0, 1), (10, 11), (20, 21)]);
}

/// The length is set at the input's rise, and a delay does not change it.
#[test]
fn a_delay_does_not_change_the_share() {
    let params = [
        (Shaper::LENGTH_MODE, PERCENT),
        (Shaper::LENGTH, 0.01),
        (Shaper::DELAY, 0.03),
    ];
    let played = play(
        &params,
        &spans(300, &[(0, 1), (100, 101)]),
        &[(110, Shaper::PERCENT, 0.9)],
    );
    assert_eq!(played.gates, [(30, 40), (130, 180)]);
}
