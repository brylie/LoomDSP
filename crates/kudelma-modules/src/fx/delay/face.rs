//! The Delay's taps face (module-faces.md, The taps face; delay-effect.md,
//! The Taps face): its repeats as stems, from the same time its `process`
//! moves to, its three handles, and its words.

use super::text::spoken_line;
use super::time::{Settings, taps_time};
use super::{Delay, KNOB_MOST_SECONDS, NOTE_NAMES, REVERSE, SHIMMER};
use crate::clock::rate_seconds;
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, Stem, TapsPicture, Tempo};

/// The smallest echo a face draws: -60 dB (module-faces.md, Close stems
/// merge).
const FLOOR: f64 = 0.001;

/// True when `level` is above -60 dB, [`FLOOR`]. An echo exactly at it is
/// not above it, and the compare leaves the rounding of `feedback^r` a
/// little room, as the spoken count's does, so the face draws exactly the
/// echoes the words count: at 10%, 0.1³ rounds a hair above `FLOOR`.
fn above_floor(level: f64) -> bool {
    level > FLOOR * (1.0 + 1e-9)
}

/// The modes that draw one stem and the hollow Feedback mark: their
/// repeats are not copies at fixed levels (delay-effect.md, The Taps face).
const ONE_STEM: &[u32] = &[REVERSE, SHIMMER];

/// The Feedback handle's place in the face's handles: the one that is the
/// hollow mark in [`ONE_STEM`]'s modes.
const FEEDBACK_HANDLE: usize = 2;

/// The Delay's picture: with N taps, stem k of repeat r at
/// `r × T + k × T / N`, at `feedback^r × (N - k + 1) / N`, the first
/// repeat solid and the later ones faded, for every stem above -60 dB up
/// to the axis's end. The first repeat is always drawn, so a note past the
/// end keeps its stems, which the axis draws at its end. Reverse and Shimmer draw the first stem alone, and
/// their Feedback handle is the hollow mark at (2T, feedback). Its handles,
/// in the face's order: Time at the knob's value, Note at the note's own
/// length, both at height `1 / N`, and Feedback on the first stem of the
/// second repeat, at the feedback.
pub(super) fn delay_stems(params: &[f32], tempo: Tempo, rate: f64) -> TapsPicture {
    let (time, held) = taps_time(params, tempo, rate);
    let settings = Settings::of(params);
    let taps = settings.taps();
    let feedback = super::feedback_read(params);
    let one_stem = ONE_STEM.contains(&settings.mode);
    let mut stems = Vec::new();
    let mut level = 1.0;
    // A repeat's first tap is its loudest, at `level`: once it is under
    // the floor, so is every later stem. A later tap under the floor ends
    // only its own repeat, since the next repeat's first tap can be louder.
    'repeats: for repeat in 0.. {
        if !above_floor(level) || (one_stem && repeat > 0) {
            break;
        }
        for k in 1..=taps {
            let at = (repeat as f64 + k as f64 / taps as f64) * time;
            let size = level * (taps - k + 1) as f64 / taps as f64;
            if repeat > 0 && at > KNOB_MOST_SECONDS {
                break 'repeats;
            }
            if !above_floor(size) {
                break;
            }
            stems.push(Stem {
                time: at as f32,
                level: size as f32,
                faded: repeat > 0,
            });
        }
        level *= feedback;
    }
    let first = 1.0 / taps as f32;
    let note = note_place(params, tempo, settings.note.round().max(0.0) as usize);
    let (feedback_at, hollow) = if one_stem {
        (2.0 * time, Some(FEEDBACK_HANDLE))
    } else {
        (time + time / taps as f64, None)
    };
    // Time and Note sit on the last stem of the first repeat, at T, while
    // they show and T is not held; Feedback on the first of the second
    // repeat, unless it is the hollow mark.
    let at_t = (!held).then_some(taps - 1);
    let on_second = (hollow.is_none() && stems.len() > taps).then_some(taps);
    let (time_stem, note_stem) = if settings.in_notes { (None, at_t) } else { (at_t, None) };
    TapsPicture {
        time,
        held,
        stems,
        tail: None,
        handles: vec![
            [params[Delay::TIME], first],
            [note as f32, first],
            [feedback_at as f32, feedback as f32],
        ],
        handle_stems: vec![time_stem, note_stem, on_second],
        hollow,
    }
}

/// Where Note's choice `index` sits: the note's own length at the tempo and
/// the quarter notes in a bar, before the 16 s hold, so two notes held at
/// 16 s keep their own places (module-faces.md, The handles).
pub(super) fn note_place(_: &[f32], tempo: Tempo, index: usize) -> f64 {
    let index = index.min(NOTE_NAMES.len() - 1);
    rate_seconds(index, tempo.bpm, tempo.quarters_per_bar)
}

/// The face's words: the spoken line, then "Repeats follow the mode." in
/// Reverse and Shimmer, and what Ping-pong does to the sides while it is
/// above Off, with the knob's own words: "Ping-pong Full: repeats
/// alternate sides." (module-faces.md, The taps face, Stereo).
pub(super) fn face_line(read: &PanelRead<'_>) -> String {
    let mut line = spoken_line(read);
    let mode = Delay::mode_of(read.params[Delay::MODE]);
    if ONE_STEM.contains(&mode) {
        line.push_str(" Repeats follow the mode.");
    }
    // The knob's own text, "Full" or "75%", so the words and the knob agree.
    let value = read.params[Delay::SPREAD].clamp(0.0, 1.0);
    let spread = kudelma_core::percent_points(value);
    if spread > 0.0 {
        let shown = super::DELAY.params[Delay::SPREAD].value_text(value);
        line.push_str(&format!(" Ping-pong {shown}: {}", spread_words(spread)));
    }
    line
}

/// What Ping-pong at `spread` percent, as said, does to the repeats
/// (delay-effect.md, rule 27). Each pass scales the difference between
/// the sides by `1 - 2s`: above 50% it changes sign, so the louder side
/// swaps on each repeat, fully at 100%; at 50% it is gone after the first
/// pass; below 50% the same side stays louder as the repeats move to the
/// centre.
fn spread_words(spread: f64) -> &'static str {
    if spread >= 100.0 {
        "repeats alternate sides."
    } else if spread > 50.0 {
        "repeats alternate sides and move to the centre."
    } else if spread == 50.0 {
        "repeats after the first are centred."
    } else {
        "repeats move to the centre."
    }
}

/// The Delay's face: its repeats on 1 ms to 8 s, with beat ticks; Time
/// along x, or Note in Notes mode, and Feedback up and down.
pub(super) static DELAY_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Taps,
    handles: &[Handle::along("time"), Handle::along("note"), Handle::level("feedback")],
    reads: &["time_now"],
    mode: Some("mode"),
    draws: FaceDraw::Taps {
        time: taps_time,
        stems: delay_stems,
        line: face_line,
        axis: [0.001, KNOB_MOST_SECONDS as f32],
        follows_tempo: true,
        beats: true,
        signed: false,
        choice_place: Some(note_place),
        band: 0,
        edge: None,
    },
};

#[cfg(test)]
mod tests;
