use super::*;
use loom_core::testing::run_with_transport;
use loom_core::{TimeSignature, TransportInfo, TransportSettings};

const RATE: f32 = 48_000.0;

/// The index of a note name in the Notes list.
fn note(name: &str) -> f32 {
    NOTE_NAMES.iter().position(|&n| n == name).expect("a note name") as f32
}

/// Every parameter at its default, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = DELAY.params.iter().map(|p| p.default).collect();
    for &(index, value) in changes {
        values[index] = value;
    }
    values
}

/// A Delay with `changes` set, and reset, at [`RATE`].
fn delay_with(changes: &[(usize, f32)], max_block: usize) -> Delay {
    let mut delay = Delay::new(&ModuleConfig {
        sample_rate: RATE,
        max_block,
    });
    for (index, value) in params(changes).into_iter().enumerate() {
        delay.set_param(index, value);
    }
    delay.reset();
    delay
}

/// Runs a Delay on `frames` of silence at `tempo`.
fn run(delay: &mut Delay, tempo: f64, frames: usize) {
    let settings = TransportSettings {
        tempo,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let silence = vec![0.0; frames];
    let mut out = vec![0.0; frames];
    run_with_transport(
        delay,
        RATE,
        TransportInfo::new(RATE, settings, 0.0),
        &[&silence],
        &[true],
        &mut [&mut out],
        &[],
    );
}

/// A Delay with `changes` set, run for `frames` at `tempo`, and its two
/// display values after.
fn displays_after(changes: &[(usize, f32)], tempo: f64, frames: usize) -> [f32; 2] {
    let mut delay = delay_with(changes, frames);
    run(&mut delay, tempo, frames);
    let mut values = [0.0; 2];
    delay.displays(&mut values);
    values
}

/// Tape at 100% wobble: from the first frame after a reset, the wobble's
/// amount stays within rule 20's depth for the time, so the read is never
/// closer than 2 samples and never past the buffer, at 1 ms, 3 ms, and 8 s.
#[test]
fn tapes_read_stays_inside_its_floor_and_the_buffer() {
    let rate = f64::from(RATE);
    let most = (MOST_SECONDS + HEADROOM_SECONDS) * rate;
    for seconds in [0.001_f32, 0.003, 8.0] {
        let mut delay = delay_with(
            &[(Delay::MODE, 1.0), (Delay::WOBBLE, 100.0), (Delay::TIME, seconds)],
            64,
        );
        let depth = (f64::from(seconds) / WOBBLE_FULL_SECONDS).min(1.0);
        // Frame by frame at first, then in blocks, past the 250 ms glide.
        for step in 0..(480 + 400) {
            run(&mut delay, 120.0, if step < 480 { 1 } else { 64 });
            let amount = f64::from(delay.wobble_amount.current());
            assert!(
                amount <= depth + 1e-6,
                "{seconds} s, step {step}: amount {amount}, depth {depth}"
            );
            let reach = amount * echo::WOBBLE_MOST * rate;
            let head = delay.sides[0].heads.delay();
            assert!(
                head - reach >= 2.0,
                "{seconds} s, step {step}: read {} samples back",
                head - reach
            );
            assert!(head + reach <= most, "{seconds} s, step {step}: read past the buffer");
        }
    }
}

/// Tone reads "Dark 40%", "Flat", and "Thin 40%" (delay-effect.md,
/// acceptance).
#[test]
fn tone_reads_in_words() {
    let tone = &DELAY.params[Delay::TONE];
    assert_eq!(tone.value_text(-0.4), "Dark 40%");
    assert_eq!(tone.value_text(0.0), "Flat");
    assert_eq!(tone.value_text(0.4), "Thin 40%");
}

/// In Notes at 20 BPM, "1 bar" is 12 s, so it is held at 8 s with `held` 1;
/// at 120 BPM a dotted eighth is 0.375 s and not held.
#[test]
fn a_note_past_the_longest_time_is_held() {
    let bar = [(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1 bar"))];
    assert_eq!(displays_after(&bar, 20.0, 64), [8.0, 1.0]);
    let eighth = [(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1/8 dotted"))];
    assert_eq!(displays_after(&eighth, 120.0, 64), [0.375, 0.0]);
}

/// Diffuse holds a time shorter than its all-pass chain at its floor, the
/// right chain plus 2 samples, with `held` 1 (rule 19).
#[test]
fn diffuse_holds_a_short_time_at_its_floor() {
    let [time, held] = displays_after(&[(Delay::MODE, 2.0), (Delay::TIME, 0.001)], 120.0, 64);
    assert_eq!(held, 1.0);
    let right: usize = DIFFUSER_SECONDS
        .iter()
        .map(|s| echo::nearest_prime((s * RIGHT_LONGER * f64::from(RATE)).round() as usize))
        .sum();
    assert!((time - (right as f32 + 2.0) / RATE).abs() < 1e-7, "{time}");
    // Clean holds the same time at 2 samples only where it is shorter.
    assert_eq!(displays_after(&[(Delay::TIME, 0.001)], 120.0, 64), [0.001, 0.0]);
    // With 4 taps the floor is four times as long, so the first tap still
    // reads 2 samples behind the write (rule 26).
    let four = [(Delay::MODE, 2.0), (Delay::TAPS, 4.0), (Delay::TIME, 0.010)];
    let [time, held] = displays_after(&four, 120.0, 64);
    assert_eq!(held, 1.0);
    assert!((time - 4.0 * (right as f32 + 2.0) / RATE).abs() < 1e-7, "{time}");
    let clean = [(Delay::TAPS, 4.0), (Delay::TIME, 0.0001)];
    assert_eq!(displays_after(&clean, 120.0, 64), [8.0 / RATE, 1.0]);
}

/// `frames` of `input` through `delay` at 120 BPM: its output.
fn play(delay: &mut Delay, input: &[f32]) -> Vec<f32> {
    let settings = TransportSettings {
        tempo: 120.0,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let mut out = vec![0.0; input.len()];
    run_with_transport(
        delay,
        RATE,
        TransportInfo::new(RATE, settings, 0.0),
        &[input],
        &[true],
        &mut [&mut out],
        &[],
    );
    out
}

/// A copy taken while Analog's time glides, so its cutoff moves, plays on
/// exactly as the original: the cutoff and its filters' settings are state
/// (rule 30).
#[test]
fn analog_copies_while_its_clock_moves() {
    let input: Vec<f32> = (0..4_800).map(|n| (n as f32 * 0.05).sin() * 0.5).collect();
    let changes = [(Delay::MODE, 3.0), (Delay::FEEDBACK, 70.0), (Delay::TIME, 0.05)];
    let mut first = delay_with(&changes, 4_800);
    play(&mut first, &input);
    first.set_param(Delay::TIME, 0.2);
    play(&mut first, &input);
    let mut copy = delay_with(&changes, 4_800);
    copy.set_param(Delay::TIME, 0.2);
    assert!(copy.copy_state_from(&first));
    assert_eq!(copy.chain_hz, first.chain_hz);
    for _ in 0..4 {
        let (a, b) = (play(&mut first, &input), play(&mut copy, &input));
        assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()));
    }
    // The clock moved while they played.
    assert!(first.chain_hz < 6_000.0, "{}", first.chain_hz);
}
