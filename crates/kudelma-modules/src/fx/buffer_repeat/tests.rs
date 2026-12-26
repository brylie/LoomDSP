use super::face::slice_seconds;
use super::*;
use core::f64::consts::TAU;
use kudelma_core::testing::run;
use kudelma_core::{SLICE_BEFORE, SliceMode, SliceState};

const RATE: f32 = 48_000.0;

/// A Stutter at `RATE` with `changes` set, after `reset`.
fn module(changes: &[(usize, f32)]) -> BufferRepeat {
    let mut module = BufferRepeat::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for &(index, value) in changes {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// `frames` of a sine at `hz`, amplitude 0.5.
fn sine_wave(hz: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| (0.5 * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// A gate high from frame `from` to frame `to`, `frames` long.
fn gate(from: usize, to: usize, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| if (from..to).contains(&n) { 1.0 } else { 0.0 })
        .collect()
}

/// Runs `module` over `input` with `repeat` and `stop` on cables.
fn render(module: &mut BufferRepeat, input: &[f32], repeat: &[f32], stop: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    run(
        module,
        RATE,
        &[input, repeat, stop],
        &[true, true, true],
        &mut [&mut out],
        &[],
    );
    out
}

/// The largest step between two neighbouring samples of `x`.
fn largest_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// With no gate the sound passes, bit for bit.
#[test]
fn with_no_gate_the_sound_passes() {
    let input = sine_wave(440.0, 4_800);
    let zeros = vec![0.0; input.len()];
    let out = render(&mut module(&[]), &input, &zeros, &zeros);
    assert_eq!(out, input);
}

/// For the first Length after the gate rises the output is the sound; then
/// the slice plays again from its start, so the second pass, past its
/// opening splice, is the first (rule 2).
#[test]
fn the_slice_repeats_from_its_start() {
    let length = 4_800;
    let input = sine_wave(330.0, 4 * length);
    let at = 1_000;
    let repeat = gate(at, input.len(), input.len());
    let zeros = vec![0.0; input.len()];
    let changes = [(BufferRepeat::LENGTH, length as f32 / RATE)];
    let out = render(&mut module(&changes), &input, &repeat, &zeros);
    assert_eq!(
        out[at..at + length],
        input[at..at + length],
        "the first pass is the sound"
    );
    let splice = (SPLICE_SECONDS * RATE) as usize;
    for k in splice..length {
        assert_eq!(out[at + length + k], input[at + k], "frame {k} of the second pass");
        assert_eq!(out[at + 2 * length + k], input[at + k], "frame {k} of the third pass");
    }
}

/// Reverse plays each repeat after the first from its end to its start
/// (rule 3).
#[test]
fn reverse_plays_the_slice_backwards() {
    let length = 2_400;
    let input = sine_wave(220.0, 4 * length);
    let at = 500;
    let repeat = gate(at, input.len(), input.len());
    let zeros = vec![0.0; input.len()];
    let changes = [
        (BufferRepeat::LENGTH, length as f32 / RATE),
        (BufferRepeat::REVERSE, 1.0),
    ];
    let out = render(&mut module(&changes), &input, &repeat, &zeros);
    let splice = (SPLICE_SECONDS * RATE) as usize;
    for k in splice..length {
        assert_eq!(out[at + length + k], input[at + length - 1 - k], "frame {k}");
    }
}

/// Each seam and the gate's fall are spliced: on a sine whose slice does
/// not end where it began, no step is much larger than the sine's own
/// (rule 4).
#[test]
fn the_seams_are_spliced() {
    for reverse in [0.0, 1.0] {
        let input = sine_wave(250.0, 24_000);
        let repeat = gate(1_000, 20_000, input.len());
        let zeros = vec![0.0; input.len()];
        // 1,234 frames is not a whole number of the sine's cycles.
        let changes = [(BufferRepeat::LENGTH, 1_234.0 / RATE), (BufferRepeat::REVERSE, reverse)];
        let out = render(&mut module(&changes), &input, &repeat, &zeros);
        let own = largest_step(&input);
        let step = largest_step(&out);
        assert!(
            step < 2.0 * own,
            "reverse {reverse}: largest step {step}, the sine's own {own}"
        );
        assert_eq!(out[20_200..], input[20_200..], "back to the sound after the splice");
    }
}

/// A stop slows the read evenly: after Stop time the output is silent, and
/// halfway through, the read is an eighth of Stop time behind, the area
/// under a speed that falls evenly from 1 to 0 (rule 5). No step is larger than the sound's.
#[test]
fn a_stop_slows_to_silence_over_stop_time() {
    let stop_time = 0.5;
    let frames = (stop_time * RATE) as usize;
    let input = sine_wave(200.0, 3 * frames);
    let zeros = vec![0.0; input.len()];
    let stop = gate(0, input.len(), input.len());
    let mut m = module(&[(BufferRepeat::STOP_TIME, stop_time)]);
    let out = render(&mut m, &input[..frames / 2], &zeros[..frames / 2], &stop[..frames / 2]);
    let eighth = f64::from(stop_time * RATE) / 8.0;
    assert!(
        (m.behind - eighth).abs() < 2.0,
        "behind {}, expected {eighth}",
        m.behind
    );
    let rest = render(&mut m, &input[frames / 2..], &zeros[frames / 2..], &stop[frames / 2..]);
    assert!(rest[frames..].iter().all(|v| *v == 0.0), "silent once halted");
    let mut all = out;
    all.extend(rest);
    assert!(largest_step(&all) <= largest_step(&input) * 1.01);
}

/// When the stop gate falls the sound comes back over 5 ms (rule 5).
#[test]
fn the_sound_returns_after_a_stop() {
    let input = sine_wave(200.0, 48_000);
    let zeros = vec![0.0; input.len()];
    let stop = gate(0, 24_000, input.len());
    let changes = [(BufferRepeat::STOP_TIME, 0.1)];
    let out = render(&mut module(&changes), &input, &zeros, &stop);
    assert_eq!(out[24_300..], input[24_300..]);
}

/// Mix 0 is the dry sound whatever the gates do (Q12).
#[test]
fn mix_zero_is_the_dry_sound() {
    let input = sine_wave(440.0, 9_600);
    let high = vec![1.0; input.len()];
    let out = render(&mut module(&[(BufferRepeat::MIX, 0.0)]), &input, &high, &high);
    assert_eq!(out, input);
}

/// A slice longer than 4 s is cut to 4 s, and a slice is at least two
/// splices, so its seams never overlap (rule 1).
#[test]
fn a_slice_is_two_splices_to_four_seconds() {
    let m = module(&[]);
    assert_eq!(m.slice_frames(10.0), (LONGEST * RATE) as usize);
    assert_eq!(m.slice_frames(0.0), 2 * m.splice);
    assert_eq!(m.slice_frames(f32::NAN), (0.125 * RATE) as usize);
}

/// Runs `module` over `input` in blocks of `block` frames, as the engine
/// would.
fn render_in_blocks(module: &mut BufferRepeat, input: &[f32], repeat: &[f32], stop: &[f32], block: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(input.len());
    let mut start = 0;
    while start < input.len() {
        let end = (start + block).min(input.len());
        out.extend(render(
            module,
            &input[start..end],
            &repeat[start..end],
            &stop[start..end],
        ));
        start = end;
    }
    out
}

/// The output is the same at any block size, with both gates rising and
/// falling mid-block and Reverse on (block-size invariance).
#[test]
fn any_block_size_gives_the_same_bits() {
    let input = sine_wave(310.0, 30_000);
    let repeat = gate(1_111, 17_777, input.len());
    let stop = gate(9_000, 25_000, input.len());
    let changes = [
        (BufferRepeat::LENGTH, 0.031),
        (BufferRepeat::REVERSE, 1.0),
        (BufferRepeat::STOP_TIME, 0.2),
    ];
    let one = render_in_blocks(&mut module(&changes), &input, &repeat, &stop, 1);
    let many = render_in_blocks(&mut module(&changes), &input, &repeat, &stop, 512);
    assert_eq!(one, many);
}

/// Turning Reverse on or off during a repeat waits for the next seam, so
/// it never clicks (rule 3).
#[test]
fn turning_reverse_mid_repeat_waits_for_the_seam() {
    let input = sine_wave(250.0, 20_000);
    let repeat = gate(500, input.len(), input.len());
    let zeros = vec![0.0; input.len()];
    let mut m = module(&[(BufferRepeat::LENGTH, 1_234.0 / RATE)]);
    let mut out = Vec::new();
    for (n, start) in (0..input.len()).step_by(777).enumerate() {
        m.set_param(BufferRepeat::REVERSE, (n % 2) as f32);
        let end = (start + 777).min(input.len());
        out.extend(render(
            &mut m,
            &input[start..end],
            &repeat[start..end],
            &zeros[start..end],
        ));
    }
    assert!(largest_step(&out) < 2.0 * largest_step(&input));
}

/// Shortening Length during a repeat shortens the loop at its next start,
/// to a part of what was recorded (rule 2).
#[test]
fn a_shorter_length_shortens_the_loop_at_its_next_start() {
    let long = 4_800;
    let short = 1_200;
    let input = sine_wave(330.0, 8 * long);
    let at = 0;
    let repeat = gate(at, input.len(), input.len());
    let zeros = vec![0.0; input.len()];
    let mut m = module(&[(BufferRepeat::LENGTH, long as f32 / RATE)]);
    let first = render(
        &mut m,
        &input[..long + 100],
        &repeat[..long + 100],
        &zeros[..long + 100],
    );
    assert_eq!(first[..long], input[..long]);
    m.set_param(BufferRepeat::LENGTH, short as f32 / RATE);
    let rest = render(
        &mut m,
        &input[long + 100..],
        &repeat[long + 100..],
        &zeros[long + 100..],
    );
    // The pass that was playing ends at 2 × long; then the loop is short.
    let splice = (SPLICE_SECONDS * RATE) as usize;
    let begin = 2 * long - long - 100;
    for pass in 0..3 {
        for k in splice..short {
            assert_eq!(rest[begin + pass * short + k], input[k], "pass {pass}, frame {k}");
        }
    }
}

/// In Notes the slice is the note at the tempo: a 1/16 at 120 BPM is
/// 125 ms; a slice longer than 4 s is cut to 4 s (rule 1).
#[test]
fn in_notes_the_slice_follows_the_tempo() {
    use kudelma_core::testing::run_with_transport;
    use kudelma_core::{TimeSignature, TransportInfo, TransportSettings};
    for (note, tempo, seconds) in [("1/16", 120.0, 0.125), ("1/4", 60.0, 1.0), ("4 bars", 60.0, 4.0)] {
        let index = NOTE_LENGTHS.iter().position(|n| *n == note).unwrap();
        let mut m = module(&[(BufferRepeat::TIME_MODE, 1.0), (BufferRepeat::NOTE, index as f32)]);
        let settings = TransportSettings {
            tempo,
            time_signature: TimeSignature::FOUR_FOUR,
            running: false,
        };
        let input = vec![0.0; 16];
        let high = vec![1.0; 16];
        let zeros = vec![0.0; 16];
        let mut out = vec![0.0; 16];
        run_with_transport(
            &mut m,
            RATE,
            TransportInfo::new(RATE, settings, 0.0),
            &[&input, &high, &zeros],
            &[true, true, true],
            &mut [&mut out],
            &[],
        );
        assert_eq!(m.recorded, (seconds * RATE) as usize, "{note} at {tempo}");
    }
}

/// A stop during a repeat slows the repeat: the stop stage reads what the
/// repeat stage gave (rule 5).
#[test]
fn a_stop_during_a_repeat_slows_the_repeat() {
    let input = sine_wave(200.0, 24_000);
    let repeat = gate(0, input.len(), input.len());
    let stop = gate(12_000, input.len(), input.len());
    let changes = [(BufferRepeat::LENGTH, 0.05), (BufferRepeat::STOP_TIME, 0.1)];
    let mut m = module(&changes);
    let out = render(&mut m, &input, &repeat, &stop);
    assert!(matches!(m.repeat, Repeat::Looping { .. }), "still repeating");
    assert!(out[12_000 + 4_800..].iter().all(|v| *v == 0.0), "halted");
    assert!(largest_step(&out) <= largest_step(&input) * 1.01);
}

/// A copy taken mid-repeat carries on the same repeat, bit for bit
/// (ADR-0022).
#[test]
fn a_copy_carries_a_live_repeat() {
    let input = sine_wave(270.0, 12_000);
    let repeat = gate(100, input.len(), input.len());
    let stop = gate(9_000, input.len(), input.len());
    let changes = [(BufferRepeat::LENGTH, 0.03), (BufferRepeat::REVERSE, 1.0)];
    let mut running = module(&changes);
    render(&mut running, &input[..6_000], &repeat[..6_000], &stop[..6_000]);
    let mut copy = module(&changes);
    assert!(copy.copy_state_from(&running));
    let a = render(&mut running, &input[6_000..], &repeat[6_000..], &stop[6_000..]);
    let b = render(&mut copy, &input[6_000..], &repeat[6_000..], &stop[6_000..]);
    assert_eq!(a, b);
}

/// The picture the module publishes.
fn picture(module: &BufferRepeat) -> SliceState {
    let mut words = [0; SliceState::WORDS];
    module.readout(&mut words);
    SliceState::read(&words)
}

/// The picture follows the gate: it listens, catches the slice for the
/// first Length, goes round with it, and listens again (module-faces.md,
/// The slice form).
#[test]
fn the_picture_follows_the_gate() {
    let length = 4_800;
    let mut m = module(&[(BufferRepeat::LENGTH, 0.1)]);
    let mut pass = |frames: usize, high: bool| {
        let input = sine_wave(330.0, frames);
        let repeat = vec![f32::from(u8::from(high)); frames];
        render(&mut m, &input, &repeat, &vec![0.0; frames]);
        picture(&m)
    };
    let listening = pass(9_600, false);
    assert_eq!((listening.mode, listening.scale), (SliceMode::Listening, 0.1));
    assert!(
        listening.columns[..SLICE_BEFORE].iter().all(|c| c[1] > c[0]),
        "the sound"
    );
    let catching = pass(length / 2, true);
    assert_eq!(catching.mode, SliceMode::Catching);
    assert!((catching.head - 0.05).abs() < 1e-3, "{}", catching.head);
    let repeating = pass(length, true);
    assert_eq!(repeating.mode, SliceMode::Repeating);
    assert!((repeating.head - 0.05).abs() < 1e-3, "{}", repeating.head);
    assert!((repeating.length - 0.1).abs() < 1e-6);
    assert!(
        repeating.columns[SLICE_BEFORE..].iter().all(|c| c[1] > c[0]),
        "the slice"
    );
    assert_eq!(pass(9_600, false).mode, SliceMode::Listening);
}

/// The slice the face lays out is the one the module catches, in seconds
/// and in notes, with the same limits.
#[test]
fn the_face_and_the_sound_agree_on_the_length() {
    let tempo = Tempo {
        bpm: 120.0,
        quarters_per_bar: 4.0,
    };
    let longest = NOTE_LENGTHS.iter().position(|note| *note == "4 bars").unwrap() as f32;
    for (changes, seconds) in [
        (vec![(BufferRepeat::LENGTH, 0.3)], 0.3),
        (vec![(BufferRepeat::TIME_MODE, 1.0)], 0.125),
        (vec![(BufferRepeat::TIME_MODE, 1.0), (BufferRepeat::NOTE, longest)], 4.0),
    ] {
        let mut params: Vec<f32> = BUFFER_REPEAT.params.iter().map(|p| p.default).collect();
        for &(index, value) in &changes {
            params[index] = value;
        }
        assert!((slice_seconds(&params, tempo) - seconds).abs() < 1e-6, "{seconds} s");
        let mut m = module(&changes);
        let silence = vec![0.0; 480];
        render(&mut m, &silence, &silence, &silence);
        assert!((picture(&m).length - seconds).abs() < 1e-4, "{}", picture(&m).length);
    }
}
