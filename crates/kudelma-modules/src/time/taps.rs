//! The taps faces of the Simple Delay and the Diffuser (module-faces.md, The
//! taps face): each module's own time, picture, and words, from the code
//! its `process` runs.

use super::{ALLPASS, DELAY, note_time};
use crate::clock::{NOTE_LENGTHS, rate_index, rate_seconds};
use crate::fx::time_text::{note_words, time_text};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, Stem, StemKind, TapsPicture, Tempo, param_index};
use kudelma_dsp::delay::{Allpass, DelayLine};

/// The Simple Delay's Time parameter.
const LINE_TIME: usize = param_index!(DELAY, "time");
/// The Simple Delay's Time mode parameter.
const LINE_MODE: usize = param_index!(DELAY, "time_mode");
/// The Simple Delay's Note length parameter.
const LINE_NOTE: usize = param_index!(DELAY, "note");
/// The Diffuser's Time parameter.
const PASS_TIME: usize = param_index!(ALLPASS, "time");
/// The Diffuser's Feedback parameter.
const PASS_FEEDBACK: usize = param_index!(ALLPASS, "feedback");
/// The smallest echo a face counts: -60 dB of the input (module-faces.md,
/// Counting echoes).
const FLOOR: f32 = 0.001;

/// The time a line moves to for a knob at `seconds`: what its `process`
/// reads at with nothing on the Time input, through `read`, the line's own
/// clamp, on a line sized for `most` seconds. True when the clamp holds it.
fn held_time(seconds: f32, rate: f64, most: f32, read: fn(f64, usize) -> f64) -> (f64, bool) {
    let raw = f64::from(seconds) * rate;
    let max = DelayLine::samples_for(most, rate as f32);
    let samples = read(raw, max);
    (samples / rate, samples != raw)
}

/// True while the Simple Delay's time is a note.
fn line_in_notes(params: &[f32]) -> bool {
    params[LINE_MODE] >= 0.5
}

/// The Simple Delay's time: its knob in Seconds, held at its 1-sample floor
/// where the sample rate puts the knob under it, or its note at the tempo
/// in Notes, held at the longest time (delay.md, Simple Delay).
pub(super) fn line_time(params: &[f32], tempo: Tempo, rate: f64) -> (f64, bool) {
    let (seconds, held) = if line_in_notes(params) {
        note_time(params[LINE_NOTE], tempo)
    } else {
        (params[LINE_TIME], false)
    };
    let (time, floored) = held_time(seconds, rate, DELAY.params[LINE_TIME].max, DelayLine::tick_samples_for);
    (time, held || floored)
}

/// Where Note length's choice `index` sits: the note's own length at the
/// tempo, before the 2 s hold, so two notes held there keep their own
/// places (module-faces.md, The handles).
pub(super) fn note_place(_: &[f32], tempo: Tempo, index: usize) -> f64 {
    let index = index.min(NOTE_LENGTHS.len() - 1);
    rate_seconds(index, tempo.bpm, tempo.quarters_per_bar)
}

/// The Simple Delay's picture: one stem at its time, at full level, the Time
/// handle at the knob's value, and the Note handle at the note's own
/// length, both at height 1. The one its mode shows sits on the stem while
/// the time is not held.
pub(super) fn line_stems(params: &[f32], tempo: Tempo, rate: f64) -> TapsPicture {
    let (time, held) = line_time(params, tempo, rate);
    let note = note_place(params, tempo, rate_index(params[LINE_NOTE]));
    let on_stem = (!held).then_some(0);
    TapsPicture {
        time,
        held,
        stems: vec![Stem {
            time: time as f32,
            level: 1.0,
            faded: false,
            kind: StemKind::Echo,
        }],
        tail: None,
        handles: vec![[params[LINE_TIME], 1.0], [note as f32, 1.0]],
        handle_stems: if line_in_notes(params) {
            vec![None, on_stem]
        } else {
            vec![on_stem, None]
        },
        hollow: None,
    }
}

/// A line's time in its words: the knob's, and where a floor holds it, the
/// time it plays too, "0.10 ms, held at 0.13 ms", as its readout says. The
/// face fills `time_now`, the first display value, with T, the time the
/// stems are drawn at, so it differs from the knob only when T is held.
fn time_words(read: &PanelRead<'_>, param: usize, default: f32) -> String {
    let knob = read.params.get(param).copied().unwrap_or(default);
    let text = kudelma_core::seconds_text(f64::from(knob), None);
    match read.displays.first() {
        Some(&time) if (time - knob).abs() > knob * 1e-4 => {
            format!("{text}, held at {}", kudelma_core::seconds_text(f64::from(time), None))
        }
        _ => text,
    }
}

/// The Simple Delay's words: "Simple Delay. 200 ms.", with "held at" where a
/// floor holds its time, and in Notes "Simple Delay. 375 ms, a dotted
/// eighth.", in the Delay's words (module-faces.md, The taps face, by
/// module).
pub(super) fn line_words(read: &PanelRead<'_>) -> String {
    if line_in_notes(read.params) {
        let tempo = Tempo {
            bpm: read.tempo,
            quarters_per_bar: read.quarters_per_bar,
        };
        let (seconds, held) = note_time(read.params[LINE_NOTE], tempo);
        let time = time_text(read.displays.first().copied().unwrap_or(seconds));
        let time = if held { format!("Held at {time}") } else { time };
        let note = note_words(NOTE_LENGTHS[rate_index(read.params[LINE_NOTE])]);
        return format!("Simple Delay. {time}, {note}.");
    }
    let time = time_words(read, LINE_TIME, DELAY.params[LINE_TIME].default);
    format!("Simple Delay. {time}.")
}

/// The Simple Delay's face: one stem on 0.1 ms to 2 s, with the Time handle
/// on it, or the Note handle in Notes.
pub(super) static LINE_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("time"), Handle::along("note")],
    reads: &["time_now"],
    mode: None,
    draws: FaceDraw::Taps {
        time: line_time,
        stems: line_stems,
        line: line_words,
        axis: [DELAY.params[LINE_TIME].min, DELAY.params[LINE_TIME].max],
        follows_tempo: true,
        beats: false,
        signed: false,
        choice_place: Some(note_place),
        band: 0,
        direct: None,
        sweep: None,
        edge: None,
    },
};

/// The Diffuser's time: its knob, held at its 2-sample floor where the
/// sample rate puts the knob under it (delay.md, Diffuser).
pub(super) fn pass_time(params: &[f32], _: Tempo, rate: f64) -> (f64, bool) {
    let most = ALLPASS.params[PASS_TIME].max;
    held_time(params[PASS_TIME], rate, most, Allpass::tick_samples_for)
}

/// The Diffuser's feedback, its gain `g`, as its `process` uses it, kept
/// inside +-0.95.
fn pass_gain(params: &[f32]) -> f32 {
    params
        .get(PASS_FEEDBACK)
        .copied()
        .unwrap_or(ALLPASS.params[PASS_FEEDBACK].default)
        .clamp(-0.95, 0.95)
}

/// The Diffuser's echoes after its first output, at `gain`: the k-th, at k
/// times its time, has the size `(1 - gain²) × gain^(k - 1)`, signed, and
/// each above [`FLOOR`] counts. Its stems and its count both come from
/// here, so they cannot disagree (module-faces.md, Counting echoes).
fn pass_echoes(gain: f32) -> impl Iterator<Item = f32> {
    std::iter::successors(Some(1.0 - gain * gain), move |level| Some(level * gain))
        .take_while(|level| level.abs() > FLOOR)
}

/// The Diffuser's picture: its impulse response, `-gain` at time 0, at the
/// axis start, then each echo at k times its time; a negative one hangs
/// below the axis. The Time handle sits at the knob's value, at the height
/// of its first echo, `1 - gain²`, and the Feedback handle on the tip of the
/// direct sound, so it goes down as the feedback rises.
pub(super) fn pass_stems(params: &[f32], tempo: Tempo, rate: f64) -> TapsPicture {
    let (time, held) = pass_time(params, tempo, rate);
    let gain = pass_gain(params);
    let first = (gain != 0.0).then_some(Stem {
        time: 0.0,
        level: -gain,
        faded: false,
        kind: StemKind::Echo,
    });
    let echoes = pass_echoes(gain).enumerate().map(|(k, level)| Stem {
        time: ((k + 1) as f64 * time) as f32,
        level,
        faded: false,
        kind: StemKind::Echo,
    });
    // The Time handle sits on the first echo, after the stem at 0 if
    // there is one, while T is not held.
    let first_echo = usize::from(first.is_some());
    TapsPicture {
        time,
        held,
        stems: first.into_iter().chain(echoes).collect(),
        tail: None,
        handles: vec![[params[PASS_TIME], 1.0 - gain * gain], [0.0, -gain]],
        handle_stems: vec![(!held).then_some(first_echo), first.map(|_| 0)],
        hollow: None,
    }
}

/// The Diffuser's words: "Diffuser. 10.0 ms, feedback 50%, 10 echoes
/// above minus 60 dB."; at a negative feedback "feedback -50%"; at a
/// feedback that reads 0%, "a plain delay". Feedback reads in its knob's
/// own text, so the words and the knob agree (module-faces.md, The taps
/// face, by module).
pub(super) fn pass_words(read: &PanelRead<'_>) -> String {
    let time = time_words(read, PASS_TIME, ALLPASS.params[PASS_TIME].default);
    let gain = pass_gain(read.params);
    let feedback = ALLPASS.params[PASS_FEEDBACK].value_text(gain);
    let echoes = match pass_echoes(gain).count() {
        _ if kudelma_core::percent_points(gain) == 0.0 => "a plain delay".to_string(),
        1 => "1 echo above minus 60 dB".to_string(),
        count => format!("{count} echoes above minus 60 dB"),
    };
    format!("Diffuser. {time}, feedback {feedback}, {echoes}.")
}

/// The Diffuser's face: its impulse response on 0.1 ms to 200 ms, signed,
/// with the Time handle on its first echo and the Feedback handle on the
/// direct sound, at minus the feedback.
pub(super) static PASS_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("time"), Handle::level("feedback")],
    reads: &["time_now"],
    mode: None,
    draws: FaceDraw::Taps {
        time: pass_time,
        stems: pass_stems,
        line: pass_words,
        axis: [ALLPASS.params[PASS_TIME].min, ALLPASS.params[PASS_TIME].max],
        follows_tempo: false,
        beats: false,
        signed: true,
        choice_place: None,
        band: 0,
        direct: Some("Direct"),
        sweep: None,
        edge: None,
    },
};

#[cfg(test)]
mod tests;
