//! The taps faces of the Delay Line and the All-Pass (module-faces.md, The
//! taps face): each module's own time, picture, and words, from the code
//! its `process` runs.

use super::DELAY;
use loom_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, Stem, TapsPicture, Tempo};
use loom_dsp::delay::DelayLine;

/// The Delay Line's Time parameter.
const LINE_TIME: usize = DELAY.param_index("time").unwrap();

/// The time a line moves to for a knob at `seconds`: what its `process`
/// reads at with nothing on the Time input, through `read`, the line's own
/// clamp, on a line sized for `most` seconds. True when the clamp holds it.
fn held_time(seconds: f32, rate: f64, most: f32, read: fn(f64, usize) -> f64) -> (f64, bool) {
    let raw = f64::from(seconds) * rate;
    let max = DelayLine::samples_for(most, rate as f32);
    let samples = read(raw, max);
    (samples / rate, samples != raw)
}

/// The Delay Line's time: its knob, held at its 1-sample floor where the
/// sample rate puts the knob under it (delay.md, Delay Line).
pub(super) fn line_time(params: &[f32], _: Tempo, rate: f64) -> (f64, bool) {
    let most = DELAY.params[LINE_TIME].max;
    held_time(params[LINE_TIME], rate, most, DelayLine::tick_samples_for)
}

/// The Delay Line's picture: one stem at its time, at full level, and the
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
    }
}

/// The Delay Line's words: "Delay Line. 200 ms." (module-faces.md, The
/// taps face, by module).
pub(super) fn line_words(read: &PanelRead<'_>) -> String {
    let time = read
        .params
        .get(LINE_TIME)
        .copied()
        .unwrap_or(DELAY.params[LINE_TIME].default);
    format!("Delay Line. {}.", loom_core::seconds_text(f64::from(time), None))
}

/// The Delay Line's face: one stem on 0.1 ms to 2 s, the Time handle on it.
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
        choice_place: None,
    },
};

#[cfg(test)]
mod tests;
