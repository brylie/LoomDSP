use super::*;
use crate::fx;
use kudelma_core::PanelRead;

/// The index of a note name in the Notes list.
fn note(name: &str) -> f32 {
    NOTE_NAMES.iter().position(|&n| n == name).expect("a note name") as f32
}

/// Every parameter at its default, but Time mode in Seconds and Ping-pong at
/// 0, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = super::super::DELAY.params.iter().map(|p| p.default).collect();
    // Seconds with Ping-pong Off, the settings these tests were written for.
    values[Delay::TIME_MODE] = 0.0;
    values[Delay::SPREAD] = 0.0;
    for &(index, value) in changes {
        values[index] = value;
    }
    values
}

/// What the panel reads for these display values and parameters, at
/// 120 BPM in 4/4.
fn read<'a>(displays: &'a [f32], params: &'a [f32]) -> PanelRead<'a> {
    PanelRead {
        data: &[],
        displays,
        params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    }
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
    assert_eq!(note_words("4 bars"), "4 bars");
    assert_eq!(note_words("2 bars dotted"), "2 bars dotted");
    // Every note in the list has words.
    for name in NOTE_NAMES {
        assert!(!note_words(name).is_empty(), "{name}");
    }
}

/// The readout shows the note and its time in Notes, and "held at" when a
/// limit holds the time.
#[test]
fn the_readout_names_the_note_and_the_hold() {
    let notes = params(&[(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1/8 dotted"))]);
    assert_eq!(readout_text(&read(&[0.375, 0.0], &notes)), "1/8 dotted, 375 ms");
    let seconds = params(&[]);
    assert_eq!(readout_text(&read(&[8.0, 1.0], &seconds)), "held at 8.0 s");
    let bar = params(&[(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("1 bar"))]);
    assert_eq!(readout_text(&read(&[8.0, 1.0], &bar)), "1 bar, held at 8.0 s");
}

/// The spoken line says the mode, the time with its note, and how the
/// repeats fall.
#[test]
fn the_spoken_line_says_what_the_echoes_do() {
    let tape = params(&[
        (Delay::MODE, 1.0),
        (Delay::TIME_MODE, 1.0),
        (Delay::TIME_NOTE, note("1/8 dotted")),
        (Delay::FEEDBACK, 0.5),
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
        (Delay::FEEDBACK, 1.0),
        (Delay::TONE, 0.0),
    ]);
    assert_eq!(
        spoken_line(&read(&[8.0, 1.0], &held)),
        "Delay, Clean. Held at 8.0 s, 1 bar. Feedback 100%, repeats hold."
    );
    let fading = params(&[(Delay::MODE, 1.0), (Delay::FEEDBACK, 1.0)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &fading)).ends_with("Feedback 100%, repeats fade slowly."));
    let dark = params(&[(Delay::FEEDBACK, 1.0), (Delay::TONE, -0.2)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &dark)).ends_with("repeats fade slowly."));
    // At 10%, the echoes are at 0, -20, and -40 dB; the fourth is at -60 dB,
    // not above it.
    let tenth = params(&[(Delay::FEEDBACK, 0.1)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &tenth)).ends_with("Feedback 10%, 3 echoes above minus 60 dB."));
    // The count follows the feedback, not the percent said: 0.05% is said
    // as 0% with its one echo, and 0.4% as 0% with the second echo, at
    // -48 dB, that the face draws. The top end follows the percent said:
    // 99.6% is said as 100%.
    let tiny = params(&[(Delay::FEEDBACK, 0.0005)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &tiny)).ends_with("Feedback 0%, 1 echo."));
    let small = params(&[(Delay::FEEDBACK, 0.004)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &small)).ends_with("Feedback 0%, 2 echoes above minus 60 dB."));
    let nearly = params(&[(Delay::MODE, 1.0), (Delay::FEEDBACK, 0.996)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &nearly)).ends_with("Feedback 100%, repeats fade slowly."));
    // Clean at 99.6% with Tone flat fades too, by 0.035 dB a pass: only
    // exactly 100% holds.
    let clean = params(&[(Delay::FEEDBACK, 0.996), (Delay::TONE, 0.0)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &clean)).ends_with("Feedback 100%, repeats fade slowly."));
}

/// With more than one tap the spoken line says the count after the time,
/// in the modes that play taps (delay-effect.md, The Taps face).
#[test]
fn the_spoken_line_counts_the_taps() {
    let four = params(&[(Delay::TAPS, 4.0)]);
    assert_eq!(
        spoken_line(&read(&[0.375, 0.0], &four)),
        "Delay, Clean. 375 ms, a dotted eighth, 4 taps. Feedback 40%, 8 echoes above minus 60 dB."
    );
    let notes = params(&[
        (Delay::TAPS, 2.0),
        (Delay::TIME_MODE, 1.0),
        (Delay::TIME_NOTE, note("1 bar")),
    ]);
    assert!(spoken_line(&read(&[8.0, 1.0], &notes)).contains("Held at 8.0 s, 1 bar, 2 taps."));
    let one = params(&[(Delay::TAPS, 1.0)]);
    assert!(!spoken_line(&read(&[0.375, 0.0], &one)).contains("tap"));
}

/// Analog loses treble on every pass, so at 100% its repeats fade slowly,
/// as Tape's do.
#[test]
fn analog_at_full_feedback_fades_slowly() {
    let analog = params(&[(Delay::MODE, 3.0), (Delay::FEEDBACK, 1.0)]);
    assert!(spoken_line(&read(&[0.3, 0.0], &analog)).ends_with("Feedback 100%, repeats fade slowly."));
}

/// Reverse says no count: "Delay, Reverse. 375 ms. Feedback 50%.", with
/// "Held at" when held, and "repeats fade slowly" at exactly 100% only. In
/// Seconds a time on a note at the tempo is named, as in every mode.
#[test]
fn reverse_says_no_count() {
    let at_100_bpm = |displays: &[f32], params: &[f32]| {
        spoken_line(&PanelRead {
            data: &[],
            displays,
            params,
            tempo: 100.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    let half = params(&[(Delay::MODE, 4.0), (Delay::FEEDBACK, 0.5)]);
    assert_eq!(
        at_100_bpm(&[0.375, 0.0], &half),
        "Delay, Reverse. 375 ms. Feedback 50%."
    );
    assert_eq!(
        at_100_bpm(&[4.0, 1.0], &half),
        "Delay, Reverse. Held at 4.0 s. Feedback 50%."
    );
    assert_eq!(
        spoken_line(&read(&[0.375, 0.0], &half)),
        "Delay, Reverse. 375 ms, a dotted eighth. Feedback 50%."
    );
    let full = params(&[(Delay::MODE, 4.0), (Delay::FEEDBACK, 1.0)]);
    assert_eq!(
        at_100_bpm(&[0.375, 0.0], &full),
        "Delay, Reverse. 375 ms. Feedback 100%, repeats fade slowly."
    );
    let nearly = params(&[(Delay::MODE, 4.0), (Delay::FEEDBACK, 0.996)]);
    assert_eq!(
        at_100_bpm(&[0.375, 0.0], &nearly),
        "Delay, Reverse. 375 ms. Feedback 100%."
    );
    // Taps are hidden in Reverse, so a count left set says nothing.
    let taps = params(&[(Delay::MODE, 4.0), (Delay::FEEDBACK, 0.5), (Delay::TAPS, 3.0)]);
    assert!(!at_100_bpm(&[0.375, 0.0], &taps).contains("tap"));
    // The readout says the hold in lower case.
    assert_eq!(readout_text(&read(&[4.0, 1.0], &half)), "held at 4.0 s");
    assert_eq!(readout_text(&read(&[0.02, 1.0], &half)), "held at 20.0 ms");
}

/// Shimmer says no count, and says its interval in lower case after its
/// name: "Delay, Shimmer, octave up. 375 ms. Feedback 50%.". Held at its
/// floor, the spoken line says "Held at 30.1 ms" and the readout "held at
/// 30.1 ms".
#[test]
fn shimmer_says_its_interval() {
    let at_100_bpm = |displays: &[f32], params: &[f32]| {
        spoken_line(&PanelRead {
            data: &[],
            displays,
            params,
            tempo: 100.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    let half = params(&[(Delay::MODE, 5.0), (Delay::FEEDBACK, 0.5)]);
    assert_eq!(
        at_100_bpm(&[0.375, 0.0], &half),
        "Delay, Shimmer, octave up. 375 ms. Feedback 50%."
    );
    let floor = 1443.0 / 48_000.0;
    assert_eq!(
        at_100_bpm(&[floor, 1.0], &half),
        "Delay, Shimmer, octave up. Held at 30.1 ms. Feedback 50%."
    );
    assert_eq!(readout_text(&read(&[floor, 1.0], &half)), "held at 30.1 ms");
    for (interval, name) in [(1.0, "fifth up"), (2.0, "octave down")] {
        let moved = params(&[(Delay::MODE, 5.0), (Delay::FEEDBACK, 0.5), (Delay::INTERVAL, interval)]);
        assert_eq!(
            at_100_bpm(&[0.375, 0.0], &moved),
            format!("Delay, Shimmer, {name}. 375 ms. Feedback 50%.")
        );
    }
    let full = params(&[(Delay::MODE, 5.0), (Delay::FEEDBACK, 1.0)]);
    assert_eq!(
        at_100_bpm(&[0.375, 0.0], &full),
        "Delay, Shimmer, octave up. 375 ms. Feedback 100%, repeats fade slowly."
    );
}

/// A feedback of 0.055 reads the same in the spoken line as on its knob:
/// both round its percent once, in double precision
/// (`kudelma_core::percent_text`), so the words never say 6% while the knob
/// says 5%.
#[test]
fn the_spoken_feedback_reads_as_the_knob_does() {
    for value in [0.055_f32, 0.125, 0.335, 0.005, 0.995] {
        let knob = fx::delay::DELAY.params[Delay::FEEDBACK].value_text(value);
        let line = spoken_line(&read(&[0.3, 0.0], &params(&[(Delay::FEEDBACK, value)])));
        assert!(
            line.contains(&format!("Feedback {knob}")),
            "{value}: {knob:?} in {line:?}"
        );
    }
    assert_eq!(fx::delay::DELAY.params[Delay::FEEDBACK].value_text(0.055), "5%");
}
