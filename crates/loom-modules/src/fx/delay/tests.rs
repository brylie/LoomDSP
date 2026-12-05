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

/// What the panel reads for these display values and parameters, at
/// 120 BPM in 4/4.
fn read<'a>(displays: &'a [f32], params: &'a [f32]) -> PanelRead<'a> {
    PanelRead {
        displays,
        params,
        tempo: 120.0,
        beats_per_bar: 4.0,
    }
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

/// Times read as whole milliseconds from 10 ms, one decimal below, and
/// seconds with up to two decimals from 1 s.
#[test]
fn times_read_as_the_readout_shows_them() {
    assert_eq!(time_text(0.375), "375 ms");
    assert_eq!(time_text(0.016), "16 ms");
    assert_eq!(time_text(0.0014), "1.4 ms");
    assert_eq!(time_text(0.00999), "10 ms");
    assert_eq!(time_text(0.9996), "1 s");
    assert_eq!(time_text(1.5), "1.5 s");
    assert_eq!(time_text(1.25), "1.25 s");
    assert_eq!(time_text(8.0), "8 s");
    assert_eq!(time_text(f32::NAN), "--");
}

/// Note names said in words, with the right article.
#[test]
fn notes_are_said_in_words() {
    assert_eq!(note_words("1/8 dotted"), "a dotted eighth");
    assert_eq!(note_words("1/8 triplet"), "an eighth triplet");
    assert_eq!(note_words("1/4"), "a quarter");
    assert_eq!(note_words("1/16"), "a sixteenth");
    assert_eq!(note_words("1/32 triplet"), "a thirty-second triplet");
    assert_eq!(note_words("1 bar"), "1 bar");
    assert_eq!(note_words("1 bar dotted"), "a dotted bar");
    assert_eq!(note_words("1 bar triplet"), "a bar triplet");
    // Every note in the list has words.
    for name in NOTE_NAMES {
        assert!(!note_words(name).is_empty(), "{name}");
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

/// The readout shows the note and its time in Notes, and "held at" when a
/// limit holds the time.
#[test]
fn the_readout_names_the_note_and_the_hold() {
    let notes = params(&[(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1/8 dotted"))]);
    assert_eq!(readout_text(&read(&[0.375, 0.0], &notes)), "1/8 dotted, 375 ms");
    let seconds = params(&[]);
    assert_eq!(readout_text(&read(&[8.0, 1.0], &seconds)), "held at 8 s");
    let bar = params(&[(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1 bar"))]);
    assert_eq!(readout_text(&read(&[8.0, 1.0], &bar)), "1 bar, held at 8 s");
}

/// The spoken line says the mode, the time with its note, and how the
/// repeats fall.
#[test]
fn the_spoken_line_says_what_the_echoes_do() {
    let tape = params(&[
        (Delay::MODE, 1.0),
        (Delay::TIME_MODE, 1.0),
        (Delay::TIME_NOTE, note("1/8 dotted")),
        (Delay::FEEDBACK, 50.0),
    ]);
    assert_eq!(
        spoken_line(&read(&[0.375, 0.0], &tape)),
        "Delay, Tape. 375 ms, a dotted eighth. Feedback 50%, 10 echoes above minus 60 dB."
    );
    // In Seconds, a time on a note at the tempo is named too.
    let seconds = params(&[(Delay::FEEDBACK, 0.0)]);
    assert_eq!(
        spoken_line(&read(&[0.375, 0.0], &seconds)),
        "Delay, Clean. 375 ms, a dotted eighth. Feedback 0%, 1 echo."
    );
    let held = params(&[
        (Delay::TIME_MODE, 1.0),
        (Delay::TIME_NOTE, note("1 bar")),
        (Delay::FEEDBACK, 100.0),
        (Delay::TONE, 0.0),
    ]);
    assert_eq!(
        spoken_line(&read(&[8.0, 1.0], &held)),
        "Delay, Clean. Held at 8 s, 1 bar. Feedback 100%, repeats hold."
    );
    let fading = params(&[(Delay::MODE, 1.0), (Delay::FEEDBACK, 100.0)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &fading)).ends_with("Feedback 100%, repeats fade slowly."));
    let dark = params(&[(Delay::FEEDBACK, 100.0), (Delay::TONE, -0.2)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &dark)).ends_with("repeats fade slowly."));
    // At 10%, the echoes are at 0, -20, and -40 dB; the fourth is at -60 dB,
    // not above it.
    let tenth = params(&[(Delay::FEEDBACK, 10.0)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &tenth)).ends_with("Feedback 10%, 3 echoes above minus 60 dB."));
    // The ends follow the percent said: 0.05% is said as 0%, and 99.6% as 100%.
    let tiny = params(&[(Delay::FEEDBACK, 0.05)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &tiny)).ends_with("Feedback 0%, 1 echo."));
    let nearly = params(&[(Delay::MODE, 1.0), (Delay::FEEDBACK, 99.6)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &nearly)).ends_with("Feedback 100%, repeats fade slowly."));
    // Clean at 99.6% with Tone flat fades too, by 0.035 dB a pass: only
    // exactly 100% holds.
    let clean = params(&[(Delay::FEEDBACK, 99.6), (Delay::TONE, 0.0)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &clean)).ends_with("Feedback 100%, repeats fade slowly."));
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
}

/// The repeats preview is a row of peaks, each the last times the feedback.
#[test]
fn the_preview_fades_with_the_feedback() {
    let half = params(&[(Delay::FEEDBACK, 50.0)]);
    let first = repeats_preview(&half, 1.0 / 8.0, RATE);
    let second = repeats_preview(&half, 2.0 / 8.0, RATE);
    assert!((first - 0.9).abs() < 1e-6);
    assert!((second - 0.45).abs() < 1e-6);
    assert_eq!(repeats_preview(&half, 0.0, RATE), 0.0);
}
