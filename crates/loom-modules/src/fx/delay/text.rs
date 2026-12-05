//! The Delay's words: the time as the readout shows it, note names said
//! aloud, the readout, the spoken line, and the repeats preview
//! (delay-effect.md, Panel and The Taps face).

use super::{CLEAN, DIFFUSE, Delay, INTERVALS, MODES, NOTE_NAMES, NOTES_FROM, REVERSE, SHIMMER, TAPPED};
use crate::clock::rate_seconds;
use loom_core::PanelRead;
use loom_dsp::echo::MOST_TAPS;

/// A time as the readout and the spoken line say it: whole milliseconds
/// from 10 ms, one decimal below, and seconds with up to two decimals from
/// 1 s: "375 ms", "1.4 ms", "1.5 s", "8 s" (delay-effect.md, Panel).
fn time_text(seconds: f32) -> String {
    if !seconds.is_finite() {
        return "--".to_string();
    }
    let ms = seconds * 1000.0;
    if ms.round() >= 1000.0 {
        let text = format!("{seconds:.2}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        format!("{text} s")
    } else if ms >= 9.95 {
        format!("{ms:.0} ms")
    } else {
        format!("{ms:.1} ms")
    }
}

/// The note a time-note value names.
fn note_name(value: f32) -> &'static str {
    NOTE_NAMES[(value.round().max(0.0) as usize).min(NOTE_NAMES.len() - 1)]
}

/// A note's name in spoken words: "1/8 dotted" is "a dotted eighth".
fn note_words(name: &str) -> String {
    let (length, kind) = match name.split_once(' ') {
        Some((length, rest)) if length.contains('/') => (length, rest),
        _ => (name, ""),
    };
    let length = match (length, name) {
        ("1/2", _) => "half",
        ("1/4", _) => "quarter",
        ("1/8", _) => "eighth",
        ("1/16", _) => "sixteenth",
        ("1/32", _) => "thirty-second",
        (_, bar) => {
            return match bar.strip_prefix("1 bar").map(str::trim) {
                Some("dotted") => "a dotted bar".to_string(),
                Some("triplet") => "a bar triplet".to_string(),
                _ => "1 bar".to_string(),
            };
        }
    };
    match kind {
        "dotted" => format!("a dotted {length}"),
        "triplet" => format!("{} {length} triplet", article(length)),
        _ => format!("{} {length}", article(length)),
    }
}

/// "an" before a vowel sound, else "a".
fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

/// The readout: the time, with the note in Notes and "held at" when held
/// (delay-effect.md, Panel).
pub(super) fn readout_text(read: &PanelRead<'_>) -> String {
    let (time, held) = (read.displays[0], read.displays[1] >= 0.5);
    let time = time_text(time);
    let time = if held { format!("held at {time}") } else { time };
    if read.params[Delay::TIME_MODE] >= 0.5 {
        format!("{}, {time}", note_name(read.params[Delay::TIME_NOTE]))
    } else {
        time
    }
}

/// The note a time in seconds is within 1% of at the tempo, if any.
fn matching_note(seconds: f64, tempo: f64, beats_per_bar: f64) -> Option<&'static str> {
    (0..NOTE_NAMES.len())
        .map(|i| (i, rate_seconds(NOTES_FROM + i, tempo, beats_per_bar)))
        .find_map(|(i, note)| ((seconds - note).abs() <= 0.01 * note).then_some(NOTE_NAMES[i]))
}

/// The tile's spoken line, until its face is built (delay-effect.md, The
/// Taps face): "Delay, Tape. 375 ms, a dotted eighth. Feedback 50%, 10
/// echoes above minus 60 dB."
pub(super) fn spoken_line(read: &PanelRead<'_>) -> String {
    let params = read.params;
    let mode = (params[Delay::MODE].round().max(0.0) as usize).min(MODES.len() - 1);
    let (seconds, held) = (read.displays[0], read.displays[1] >= 0.5);
    let note = if params[Delay::TIME_MODE] >= 0.5 {
        Some(note_name(params[Delay::TIME_NOTE]))
    } else {
        matching_note(f64::from(seconds), read.tempo, read.beats_per_bar)
    };
    let time = time_text(seconds);
    let time = match (held, note) {
        (true, Some(note)) => format!("Held at {time}, {}", note_words(note)),
        (true, None) => format!("Held at {time}"),
        (false, Some(note)) => format!("{time}, {}", note_words(note)),
        (false, None) => time,
    };
    let time = match taps(params) {
        1 => time,
        count => format!("{time}, {count} taps"),
    };
    let feedback = params[Delay::FEEDBACK].clamp(0.0, 100.0);
    let shown = feedback.round();
    let share = f64::from(feedback) / 100.0;
    // Reverse's and Shimmer's repeats are not copies at fixed levels, so
    // they say no count. At exactly 100% they say the repeats fade slowly,
    // as the other modes that lose a little on each pass do. Shimmer says
    // its interval after its name: "Shimmer, octave up".
    if UNCOUNTED.contains(&(mode as u32)) {
        let slowly = if feedback == 100.0 { ", repeats fade slowly" } else { "" };
        let name = if mode as u32 == SHIMMER {
            let interval = Delay::interval_of(params[Delay::INTERVAL]) as usize;
            format!("{}, {}", MODES[mode], INTERVALS[interval].to_lowercase())
        } else {
            MODES[mode].to_string()
        };
        return format!("Delay, {name}. {time}. Feedback {shown}%{slowly}.");
    }
    // The ends follow the percent said, so the words and the figure agree.
    let echoes = if shown <= 0.0 {
        "1 echo".to_string()
    } else if shown >= 100.0 {
        // They hold only at exactly 100%, as Tone is "Flat" only at exactly
        // 0: at 99.6% the figure says 100, but the repeats still fade.
        // Only Clean and Diffuse pass every repeat whole (rule 16).
        let holds = feedback == 100.0 && [CLEAN, DIFFUSE].contains(&(mode as u32)) && params[Delay::TONE] == 0.0;
        if holds { "repeats hold" } else { "repeats fade slowly" }.to_string()
    } else {
        // Counting the first echo as k = 0, echo k is at share^k, above -60 dB
        // while k < ln(0.001) / ln(share). One exactly at -60 dB is not above it.
        let count = ((0.001_f64.ln() / share.ln() - 1e-9).ceil() as u32).max(1);
        let noun = if count == 1 { "echo" } else { "echoes" };
        format!("{count} {noun} above minus 60 dB")
    };
    format!("Delay, {}. {time}. Feedback {shown}%, {echoes}.", MODES[mode])
}

/// The modes whose spoken line counts no echoes (delay-effect.md, The Taps
/// face).
const UNCOUNTED: &[u32] = &[REVERSE, SHIMMER];

/// The number of taps that play: `taps` in the modes that show it, else 1
/// (rule 26).
fn taps(params: &[f32]) -> usize {
    let mode = params[Delay::MODE].round().max(0.0) as u32;
    if TAPPED.contains(&mode) {
        params[Delay::TAPS].round().clamp(1.0, MOST_TAPS as f32) as usize
    } else {
        1
    }
}

/// The shape preview: a row of repeats, each the last times the feedback,
/// so the repeats fade as they do, with the taps inside each repeat at their
/// levels. It is decoration: the controls and the spoken line say the same
/// in words.
pub(super) fn repeats_preview(params: &[f32], x: f32, _sample_rate: f32) -> f32 {
    const PEAKS: usize = 7;
    const HALF_WIDTH: f32 = 0.03;
    let feedback = (params[Delay::FEEDBACK] / 100.0).clamp(0.0, 1.0);
    let count = taps(params);
    let half_width = HALF_WIDTH / count as f32;
    let mut level = 0.9;
    let mut y: f32 = 0.0;
    for repeat in 0..PEAKS {
        for k in 1..=count {
            // Tap k of the repeat, at its share of the time and its level.
            let place = (repeat as f32 + k as f32 / count as f32) / (PEAKS + 1) as f32;
            let tap = level * (count - k + 1) as f32 / count as f32;
            let near = 1.0 - (x - place).abs() / half_width;
            if near > 0.0 {
                y = y.max(tap * near);
            }
        }
        level *= feedback;
    }
    y
}

#[cfg(test)]
mod tests;
