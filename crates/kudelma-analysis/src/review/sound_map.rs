//! The sound map: every measured sound of a study as a point, to hear and to
//! compare. It shows what was measured. It never searches or ranks.

use super::Fault;
use super::notebook::{listen, save, write_player};
use super::read::{Sound, digest_bytes};
use super::signals::{
    RATE, Spectra, bounds, compare_features, frame, largest, level, playback_gains, sample_at, shares, windows,
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

/// One sound on the map.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Point {
    /// Across. For a held note, the share of the attack above 5.5 times the
    /// pitch. For a bar, the attack's level less the body's.
    pub x: f64,
    /// Up. For a held note, how that share moves from the attack to the
    /// body. For a bar, the tail's level less the body's.
    pub y: f64,
    /// Where the sound starts, in samples.
    pub onset: usize,
    /// The pitch that set the band edges, in hertz.
    pub pitch: f64,
    /// The upper share of the attack, in decibels.
    pub attack: f64,
    /// The upper share of the body, in decibels.
    pub body: f64,
    /// A share is at its -45 dB floor, so the point is only a limit.
    pub limited: bool,
    /// The identity of the sound.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// The controls that made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<Value>,
    /// The number of its preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<usize>,
    /// Silence before its preview, in samples, so all onsets line up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pad: Option<usize>,
    /// The gain of its preview, in decibels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain_db: Option<f64>,
}

/// Places one sound of nominal pitch `hz` on the map.
///
/// `left` is the point of the other microphone of the same take: its onset
/// and its pitch are used again, so both are read at one time and with one
/// set of bands.
///
/// # Errors
///
/// When the sound is under 600 ms, too quiet in a window, or holds a sample
/// that is not a number.
pub fn point(spectra: &Spectra, x: &[f64], bar: bool, hz: f64, left: Option<&Point>) -> Result<Point, Fault> {
    let least = (RATE as f64 * 0.6) as usize;
    if x.len() < least || x.iter().any(|v| !v.is_finite()) {
        return Err(Fault::new("short or non-finite map input"));
    }
    let (onset, pitch) = match left {
        Some(left) => (left.onset, left.pitch),
        None => (bounds(x).0, compare_features(spectra, x, hz, bar)?.pitch_hz),
    };
    let y = &x[onset.min(x.len())..];
    let (attack, body) = windows(y, bar);
    if y.len() < least || level(attack).min(level(body)) < -80.0 {
        return Err(Fault::new("too short or too quiet for the map windows"));
    }
    let a = shares(spectra, attack, pitch)?[3];
    let b = shares(spectra, body, pitch)?[3];
    let (u, v) = if bar {
        // The model's high band often sits on the floor. Use the decay that
        // is heard.
        let tail = level(frame(y, 0.45, 0.60));
        if tail < -100.0 {
            return Err(Fault::new("no measurable marimba tail"));
        }
        (level(attack) - level(body), tail - level(body))
    } else {
        (a, b - a)
    };
    Ok(Point {
        x: u,
        y: v,
        onset,
        pitch,
        attack: a,
        body: b,
        limited: !bar && a.min(b) <= -45.0,
        sha256: None,
        settings: None,
        clip: None,
        pad: None,
        gain_db: None,
    })
}

/// Makes the previews of one pitch: every sound matched in level over
/// `matched` seconds, and lined up at its onset.
pub fn previews(media: &mut Vec<String>, tracks: &mut [(Vec<f64>, Point)], matched: f64) {
    let signals: Vec<&[f64]> = tracks.iter().map(|(x, _)| x.as_slice()).collect();
    let starts: Vec<usize> = tracks.iter().map(|(_, p)| p.onset).collect();
    let peaks: Vec<f64> = signals.iter().map(|x| largest(x)).collect();
    let gains = playback_gains(&peaks, &signals, &starts, Some(matched));
    let align = sample_at(0.16).max(starts.iter().copied().max().unwrap_or(0));
    for ((x, p), gain) in tracks.iter_mut().zip(gains) {
        p.clip = Some(media.len());
        p.pad = Some(align - p.onset);
        p.gain_db = Some(20.0 * gain.log10());
        media.push(listen(&Sound::mono(std::mem::take(x)), gain, align - p.onset));
    }
}

/// Writes `map.json` and `map.html` into `out`, and gives the page's path.
///
/// `info` is this run, and `study` is the run that made the sounds.
///
/// # Errors
///
/// When a file cannot be written.
pub fn publish(
    out: &Path,
    info: &Map<String, Value>,
    media: &[String],
    notes: &[Value],
    study: &Map<String, Value>,
) -> Result<PathBuf, Fault> {
    let data = json!({
        "run": info,
        "study": study.get("revision"),
        "lab": study.get("kudelma-lab"),
        "notes": notes,
    });
    save(&out.join("map.json"), &data)?;
    write_player(out, "map", &data, media, "")?;
    Ok(out.join("map.html"))
}

/// A map of made-up tones: one upper partial whose level at the start and
/// after it settles are set apart. It shows the page with no recording.
///
/// # Errors
///
/// When a file cannot be written.
pub fn demo(out: &Path, info: &Map<String, Value>, spectra: &Spectra) -> Result<PathBuf, Fault> {
    let (mut media, mut notes) = (Vec::new(), Vec::new());
    for (name, hz) in [("E5", 659.255), ("G5", 783.991)] {
        let make = |a: f64, b: f64| -> Result<(Vec<f64>, Point), Fault> {
            let x: Vec<f64> = (0..RATE)
                .map(|i| {
                    let t = i as f64 / RATE as f64;
                    let moved = ((t - 0.08) / 0.1).clamp(0.0, 1.0);
                    let high = (a + (b - a) * moved) / 100.0;
                    let tone = (TAU * hz * t).sin() + high * (6.0 * TAU * hz * t).sin();
                    tone * 0.2 * (100.0 * t).min(1.0) * (12.0 * (1.0 - t)).min(1.0)
                })
                .collect();
            let mut p = point(spectra, &x, false, hz, None)?;
            let bytes: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
            p.sha256 = Some(digest_bytes(&bytes));
            Ok((x, p))
        };
        let mut tracks = vec![make(48.0, 18.0)?];
        for a in [8.0, 25.0, 60.0] {
            for b in [6.0, 20.0, 45.0] {
                let (x, mut p) = make(a, b)?;
                p.settings = Some(json!({ "start": a, "end": b }));
                tracks.push((x, p));
            }
        }
        previews(&mut media, &mut tracks, 0.6);
        let points: Vec<&Point> = tracks.iter().map(|(_, p)| p).collect();
        notes.push(json!({
            "family": "demo",
            "name": name,
            "split": "synthetic",
            "match": 0.6,
            "source": { "credit": "Synthetic tones · No recordings" },
            "refs": [points[0]],
            "models": points[1..],
            "frozen": null,
        }));
    }
    publish(out, info, &media, &notes, info)
}

#[cfg(test)]
mod tests;
