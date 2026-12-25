//! The taps faces of the Simple Delay and the Diffuser (module-faces.md, The
//! taps face): each module's own time, picture, and words, from the code
//! its `process` runs.

use super::{ALLPASS, DELAY};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, Stem, TapsPicture, Tempo, param_index};
use kudelma_dsp::delay::{Allpass, DelayLine};

/// The Simple Delay's Time parameter.
const LINE_TIME: usize = param_index!(DELAY, "time");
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

/// The Simple Delay's time: its knob, held at its 1-sample floor where the
/// sample rate puts the knob under it (delay.md, Simple Delay).
pub(super) fn line_time(params: &[f32], _: Tempo, rate: f64) -> (f64, bool) {
    let most = DELAY.params[LINE_TIME].max;
    held_time(params[LINE_TIME], rate, most, DelayLine::tick_samples_for)
}

/// The Simple Delay's picture: one stem at its time, at full level, and the
/// Time handle at the knob's value, at height 1.
pub(super) fn line_stems(params: &[f32], tempo: Tempo, rate: f64) -> TapsPicture {
    let (time, held) = line_time(params, tempo, rate);
    TapsPicture {
        time,
        held,
        stems: vec![Stem {
            time: time as f32,
            level: 1.0,
            faded: false,
        }],
        tail: None,
        handles: vec![[params[LINE_TIME], 1.0]],
        handle_stems: vec![(!held).then_some(0)],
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
/// floor holds its time (module-faces.md, The taps face, by module).
pub(super) fn line_words(read: &PanelRead<'_>) -> String {
    let time = time_words(read, LINE_TIME, DELAY.params[LINE_TIME].default);
    format!("Simple Delay. {time}.")
}

/// The Simple Delay's face: one stem on 0.1 ms to 2 s, the Time handle on it.
pub(super) static LINE_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("time")],
    reads: &["time_now"],
    mode: None,
    draws: FaceDraw::Taps {
        time: line_time,
        stems: line_stems,
        line: line_words,
        axis: [DELAY.params[LINE_TIME].min, DELAY.params[LINE_TIME].max],
        beats: false,
        signed: false,
        choice_place: None,
        band: 0,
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
/// of its first echo, `1 - gain²`.
pub(super) fn pass_stems(params: &[f32], tempo: Tempo, rate: f64) -> TapsPicture {
    let (time, held) = pass_time(params, tempo, rate);
    let gain = pass_gain(params);
    let first = (gain != 0.0).then_some(Stem {
        time: 0.0,
        level: -gain,
        faded: false,
    });
    let echoes = pass_echoes(gain).enumerate().map(|(k, level)| Stem {
        time: ((k + 1) as f64 * time) as f32,
        level,
        faded: false,
    });
    // The Time handle sits on the first echo, after the stem at 0 if
    // there is one, while T is not held.
    let first_echo = usize::from(first.is_some());
    TapsPicture {
        time,
        held,
        stems: first.into_iter().chain(echoes).collect(),
        tail: None,
        handles: vec![[params[PASS_TIME], 1.0 - gain * gain]],
        handle_stems: vec![(!held).then_some(first_echo)],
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
/// with the Time handle on its first echo. Feedback has no handle: no stem's
/// height moves one way with it.
pub(super) static PASS_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("time")],
    reads: &["time_now"],
    mode: None,
    draws: FaceDraw::Taps {
        time: pass_time,
        stems: pass_stems,
        line: pass_words,
        axis: [ALLPASS.params[PASS_TIME].min, ALLPASS.params[PASS_TIME].max],
        beats: false,
        signed: true,
        choice_place: None,
        band: 0,
        edge: None,
    },
};

#[cfg(test)]
mod tests;
