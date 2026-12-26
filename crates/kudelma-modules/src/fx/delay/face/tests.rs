//! Tests for the Delay's taps face: its stems, its handles, the hollow
//! mark, and its words.

use super::*;
use crate::fx;
use crate::fx::delay::{CLEAN, DELAY, TAPE};

/// 120 BPM in 4/4.
const TEMPO: Tempo = Tempo {
    bpm: 120.0,
    quarters_per_bar: 4.0,
};

/// The sample rate the faces are drawn at.
const RATE: f64 = 48_000.0;

/// Every parameter at its default, but Time mode in Seconds and Ping-pong at
/// 0, the settings these tests were written for, then `changes` set.
fn params(changes: &[(usize, f32)]) -> Vec<f32> {
    let mut values: Vec<f32> = DELAY.params.iter().map(|p| p.default).collect();
    values[Delay::TIME_MODE] = 0.0;
    values[Delay::SPREAD] = 0.0;
    for &(index, value) in changes {
        values[index] = value;
    }
    values
}

/// The index of a note name in the Notes list.
fn note(name: &str) -> f32 {
    NOTE_NAMES.iter().position(|&n| n == name).expect("a note name") as f32
}

/// With N taps, stem k of repeat r sits at `r × T + k × T / N`, at
/// `feedback^r × (N - k + 1) / N`; the first repeat is solid and the later
/// ones faded; T is the time `process` moves to; and the stems stop at the
/// last above -60 dB (module-faces.md, The taps face, by module).
#[test]
fn the_delays_stems_are_its_repeats_and_taps() {
    let four = params(&[(Delay::MODE, CLEAN as f32), (Delay::TAPS, 4.0), (Delay::FEEDBACK, 0.5)]);
    let picture = delay_stems(&four, TEMPO, RATE);
    let (time, held) = taps_time(&four, TEMPO, RATE);
    assert_eq!((picture.time, picture.held), (time, held));
    // Every stem of every repeat above -60 dB, up to the axis's end, in
    // time order: a repeat's quiet last taps can fall under the floor while
    // the next repeat's first taps are still above it. The dry sound comes
    // before them, at 0.
    let expected: Vec<(f64, f64, bool)> = (0..64)
        .flat_map(|repeat| {
            (1..=4).map(move |k| {
                let at = (repeat as f64 + k as f64 / 4.0) * time;
                let level = 0.5f64.powi(repeat) * (5 - k) as f64 / 4.0;
                (at, level, repeat > 0)
            })
        })
        .filter(|&(at, level, _)| level > FLOOR && at <= KNOB_MOST_SECONDS)
        .collect();
    let (dry, echoes) = picture.stems.split_first().expect("the dry sound");
    assert_eq!((dry.time, dry.level, dry.kind), (0.0, 1.0, StemKind::Dry));
    assert_eq!(echoes.len(), expected.len());
    for (i, (stem, (at, level, faded))) in echoes.iter().zip(&expected).enumerate() {
        assert!((f64::from(stem.time) - at).abs() < 1e-6, "{i}: {stem:?}");
        assert!((f64::from(stem.level) - level).abs() < 1e-6, "{i}: {stem:?}");
        assert_eq!(stem.faded, *faded, "{i}");
    }
    assert_eq!(picture.hollow, None);
    // Time at the knob, Note at its own length, both at 1 / N; Feedback on
    // the first stem of the second repeat.
    assert_eq!(picture.handles[0], [0.375, 0.25]);
    assert_eq!(picture.handles[1][1], 0.25);
    assert!((f64::from(picture.handles[2][0]) - (time + time / 4.0)).abs() < 1e-6);
    assert_eq!(picture.handles[2][1], 0.5);
    let second = &echoes[4];
    assert_eq!([second.time, second.level], picture.handles[2]);
}

/// A repeat whose last taps fall under -60 dB ends there, and the next
/// repeat's first taps, still above it, are drawn: at 10 ms, 4 taps, and
/// 50%, repeat 8's fourth tap is under the floor, and repeat 9 has stems at
/// 92.5 and 95 ms (module-faces.md, Close stems merge: every echo above -60
/// dB).
#[test]
fn a_repeat_under_the_floor_does_not_end_the_next_one() {
    let short = params(&[
        (Delay::MODE, CLEAN as f32),
        (Delay::TIME, 0.01),
        (Delay::TAPS, 4.0),
        (Delay::FEEDBACK, 0.5),
    ]);
    let picture = delay_stems(&short, TEMPO, RATE);
    let at = |seconds: f32| picture.stems.iter().any(|stem| (stem.time - seconds).abs() < 1e-6);
    assert!(at(0.0875), "repeat 8, tap 3");
    assert!(!at(0.09), "repeat 8, tap 4, under the floor");
    assert!(at(0.0925) && at(0.095), "repeat 9, taps 1 and 2");
    assert!(picture.stems.iter().all(|stem| f64::from(stem.level) > FLOOR));
}

/// At 100% feedback the repeats hold, so the stems stop at the axis's end,
/// 8 s; at 0% there is the first repeat alone.
#[test]
fn the_stems_stop_at_the_axis_end_and_at_minus_60_db() {
    let held = params(&[(Delay::FEEDBACK, 1.0), (Delay::TIME, 1.0)]);
    let picture = delay_stems(&held, TEMPO, RATE);
    assert_eq!(picture.stems.len(), 1 + 8, "the dry sound and 8 repeats");
    assert!(
        picture
            .stems
            .iter()
            .all(|stem| f64::from(stem.time) <= KNOB_MOST_SECONDS)
    );
    let none = params(&[(Delay::FEEDBACK, 0.0)]);
    assert_eq!(delay_stems(&none, TEMPO, RATE).stems.len(), 1 + 1);
}

/// Reverse and Shimmer draw the first stem alone, and their Feedback handle
/// is the hollow mark at (2T, feedback); their line adds "Repeats follow
/// the mode." (delay-effect.md, The Taps face).
#[test]
fn reverse_and_shimmer_draw_one_stem_and_the_hollow_mark() {
    for mode in [REVERSE, SHIMMER] {
        let values = params(&[(Delay::MODE, mode as f32), (Delay::FEEDBACK, 0.5)]);
        let picture = delay_stems(&values, TEMPO, RATE);
        assert_eq!(picture.stems.len(), 1 + 1, "mode {mode}: the dry sound and one stem");
        assert_eq!(picture.hollow, Some(FEEDBACK_HANDLE));
        assert!((f64::from(picture.handles[2][0]) - 2.0 * picture.time).abs() < 1e-6);
        assert_eq!(picture.handles[2][1], 0.5);
        let line = face_line(&PanelRead {
            data: &[],
            displays: &[picture.time as f32, 0.0],
            params: &values,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        });
        assert!(line.ends_with("Feedback 50%. Repeats follow the mode."), "{line}");
    }
}

/// In Notes mode the Note handle sits at the note's own length before the
/// 16 s hold, so 2 bars at 20 BPM sits at 24 s while the stem is held at
/// 16 s; and two notes held at 16 s keep their own places
/// (module-faces.md, The handles).
#[test]
fn the_note_handle_sits_at_the_notes_own_length() {
    let slow = Tempo {
        bpm: 20.0,
        quarters_per_bar: 4.0,
    };
    let bars = params(&[(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("2 bars"))]);
    let picture = delay_stems(&bars, slow, RATE);
    assert!(picture.held);
    assert_eq!(picture.stems[1].time, 16.0);
    assert_eq!(picture.handles[1][0], 24.0, "8 beats at 20 BPM");
    let dotted = note_place(&bars, slow, note("2 bars dotted") as usize);
    assert!(dotted > 24.0);
}

/// A note past the axis's end and not held keeps its first repeat, each tap
/// at its own time, and its handle names its stem: 4 bars at 60 BPM with 4
/// taps has the dry sound, then stems at 4, 8, 12, and 16 s, and no later repeat (module-faces.md,
/// Marks outside the axis).
#[test]
fn a_note_past_the_axis_end_keeps_its_first_repeat() {
    let long = params(&[
        (Delay::TIME_MODE, 1.0),
        (Delay::TIME_NOTE, note("4 bars")),
        (Delay::TAPS, 4.0),
        (Delay::FEEDBACK, 0.9),
    ]);
    let picture = delay_stems(&long, Tempo { bpm: 60.0, ..TEMPO }, RATE);
    assert_eq!((picture.time, picture.held), (16.0, false));
    let times: Vec<f32> = picture.stems.iter().map(|stem| stem.time).collect();
    assert_eq!(times, [0.0, 4.0, 8.0, 12.0, 16.0]);
    assert_eq!(picture.handle_stems, [None, Some(4), None]);
}

/// With one tap the face draws exactly the echoes the words count: at
/// 10% the fourth is exactly at -60 dB, so neither draws nor counts it,
/// and just above 10% both have it. At 0.4%, said as 0%, both have the
/// second echo, at -48 dB; at 0% and 0.05% both have one (module-faces.md,
/// The taps face, Close stems merge).
#[test]
fn the_stems_and_the_words_count_the_same_echoes() {
    for (feedback, echoes) in [(0.0, 1), (0.0005, 1), (0.004, 2), (0.1, 3), (0.101, 4)] {
        let one = params(&[
            (Delay::MODE, CLEAN as f32),
            (Delay::TAPS, 1.0),
            (Delay::FEEDBACK, feedback),
        ]);
        let picture = delay_stems(&one, TEMPO, RATE);
        assert_eq!(
            picture.stems.len(),
            1 + echoes,
            "feedback {feedback}: {:?}",
            picture.stems
        );
        let line = face_line(&PanelRead {
            data: &[],
            displays: &[0.375, 0.0],
            params: &one,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        });
        let words = if echoes == 1 {
            ", 1 echo.".to_string()
        } else {
            format!(", {echoes} echoes above")
        };
        assert!(line.contains(&words), "feedback {feedback}: {line}");
    }
}

/// The face's line is the spoken line, then what Ping-pong does to the
/// sides while it is above Off, with the knob's words, and nothing more at
/// Off. "Full" is only the saved 1: 99.6% says 100%. The repeats swap sides only
/// above 50%, where the difference between the sides changes sign on each
/// pass (module-faces.md, Stereo; delay-effect.md, rule 27).
#[test]
fn the_line_says_the_spread() {
    let tape = params(&[(Delay::MODE, TAPE as f32), (Delay::SPREAD, 0.4)]);
    let line = face_line(&PanelRead {
        data: &[],
        displays: &[0.375, 0.0],
        params: &tape,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    });
    assert_eq!(
        line,
        "Delay, Tape. 375 ms, a dotted eighth. Feedback 40%, 8 echoes above minus 60 dB. Ping-pong 40%: repeats move to the centre."
    );
    for (spread, words) in [
        (0.5, "Ping-pong 50%: repeats after the first are centred."),
        (0.75, "Ping-pong 75%: repeats alternate sides and move to the centre."),
        (0.996, "Ping-pong 100%: repeats alternate sides."),
        (1.0, "Ping-pong Full: repeats alternate sides."),
    ] {
        let set = params(&[(Delay::MODE, TAPE as f32), (Delay::SPREAD, spread)]);
        let line = face_line(&PanelRead {
            data: &[],
            displays: &[0.375, 0.0],
            params: &set,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        });
        assert!(line.ends_with(words), "{line}");
    }
    let none = params(&[(Delay::MODE, TAPE as f32)]);
    let line = face_line(&PanelRead {
        data: &[],
        displays: &[0.375, 0.0],
        params: &none,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    });
    assert!(!line.contains("Ping-pong"), "{line}");
}

/// Each handle names the stem it sits on, by index, not by comparing
/// times: Time on the last stem of the first repeat at a knob that is no
/// whole number of samples, Note there in Notes, Feedback on the first of
/// the second repeat; a held time's handle and the hollow mark on none
/// (module-faces.md, Close stems merge).
#[test]
fn each_handle_names_the_stem_it_sits_on() {
    let odd = params(&[(Delay::MODE, CLEAN as f32), (Delay::TAPS, 4.0), (Delay::TIME, 0.0103)]);
    assert_eq!(delay_stems(&odd, TEMPO, RATE).handle_stems, [Some(4), None, Some(5)]);
    let notes = params(&[(Delay::TIME_MODE, 1.0), (Delay::FEEDBACK, 0.5)]);
    assert_eq!(delay_stems(&notes, TEMPO, RATE).handle_stems, [None, Some(1), Some(2)]);
    let held = params(&[(Delay::TIME_MODE, 1.0), (Delay::TIME_NOTE, note("2 bars"))]);
    let slow = Tempo { bpm: 20.0, ..TEMPO };
    assert_eq!(delay_stems(&held, slow, RATE).handle_stems[1], None, "held at 16 s");
    let reverse = params(&[(Delay::MODE, fx::delay::REVERSE as f32)]);
    assert_eq!(
        delay_stems(&reverse, TEMPO, RATE).handle_stems[2],
        None,
        "the hollow mark"
    );
}

/// Each mode that changes its repeats says so by their shape: Tape's stand
/// early or late by Wobble, Diffuse's widen on each pass, Analog's lose some
/// of their dot, and Clean's are plain (delay-effect.md, The Taps face).
#[test]
fn each_modes_repeats_have_their_own_shape() {
    let kinds = |mode: u32, set: (usize, f32)| -> Vec<StemKind> {
        let values = params(&[(Delay::MODE, mode as f32), (Delay::FEEDBACK, 0.5), set]);
        let stems = delay_stems(&values, TEMPO, RATE).stems;
        stems[1..].iter().map(|stem| stem.kind).collect()
    };
    let clean = kinds(CLEAN, (Delay::TAPS, 1.0));
    assert!(clean.iter().all(|kind| *kind == StemKind::Echo), "{clean:?}");
    let still = kinds(TAPE, (Delay::WOBBLE, 0.0));
    assert!(still.iter().all(|kind| *kind == StemKind::Adrift(0.0)), "{still:?}");
    let tape = kinds(TAPE, (Delay::WOBBLE, 1.0));
    assert_eq!(tape[..2], [StemKind::Adrift(ADRIFT[0]), StemKind::Adrift(ADRIFT[1])]);
    let diffuse = kinds(DIFFUSE, (Delay::DIFFUSION, 1.0));
    assert_eq!(diffuse[..2], [StemKind::Smeared(0.25), StemKind::Smeared(0.5)]);
    let analog = kinds(ANALOG, (Delay::WOBBLE, 0.0));
    assert_eq!(analog[..2], [StemKind::Dulled(1.0), StemKind::Dulled(DULLED[0])]);
}
