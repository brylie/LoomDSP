//! The first things to hear in a tour: short reels of several instruments,
//! and library patches with one control changed.

use super::super::render::render_to;
use super::super::{PatchArgs, Result};
use super::tour::{Event, Play, STRINGS, Tour, heading, slug};
use kudelma_analysis::review::notebook::{Case, Cue, Report, Track};
use kudelma_analysis::review::read::{Sound, digest_bytes, read_audio};
use kudelma_analysis::review::signals::{RATE, largest, round_to};
use kudelma_core::{EngineConfig, OutputSafety};
use serde_json::{Value, json};
use std::path::Path;

/// Samples of the fade at the end of each part of a reel, 50 ms.
const FADE: usize = 2400;

/// The instruments of the first two reels: the module, the instrument, the
/// home key, and the settings of the trial version.
fn pairs() -> Vec<(&'static str, &'static str, u16, Value)> {
    vec![
        (
            "bars-and-bells",
            "Marimba",
            60,
            json!({ "hardness": 0.9, "position": 0.65 }),
        ),
        (
            "plucked-string",
            "Nylon guitar",
            55,
            json!({ "hardness": 0.75, "position": 0.33 }),
        ),
        ("drum", "Tom", 60, json!({ "hardness": 0.85, "position": 0.27 })),
        ("drum", "Snare drum", 60, json!({ "snares": 0.32 })),
        (
            "bowed-string",
            "Viola",
            60,
            json!({ "bow_length": "Endless", "weight": 0.51, "position": 0.14 }),
        ),
        (
            "string-section",
            "Viola",
            60,
            json!({ "vibrato": 4.0, "difference": 0.38 }),
        ),
    ]
}

/// Fades the last 50 ms of `x` to silence.
fn fade(x: &mut [f64]) {
    let from = x.len().saturating_sub(FADE);
    for (i, v) in x[from..].iter_mut().enumerate() {
        *v *= 1.0 - i as f64 / (FADE - 1) as f64;
    }
}

/// Adds a case of parts joined end to end, each with a cue. Every part has
/// its own scale already; the sounds kept for measuring are not touched.
pub fn reel(report: &mut Report, title: &str, parts: Vec<(String, Vec<f64>, Value)>, detail: &str) -> Result<()> {
    let (mut clips, mut cues, mut sources) = (Vec::new(), Vec::<Cue>::new(), Vec::new());
    let mut start = 0.0;
    for (label, x, meta) in parts {
        let end = start + x.len() as f64 / RATE as f64;
        cues.push((label, round_to(start, 3), round_to(end, 3)));
        start = end;
        clips.extend(x);
        sources.push(meta);
    }
    Ok(report.case(&Case {
        title: title.to_owned(),
        group: "First listen".into(),
        tracks: vec![Track::mono("Reel", clips, json!({ "parts": sources }))],
        cues,
        note: detail.to_owned(),
        ..Case::default()
    })?)
}

/// Adds the three reels: six instruments as they come, the same six each
/// against a trial setting, and the six string sections.
pub fn journeys(tour: &mut Tour) -> Result<()> {
    let (mut defaults, mut trials) = (Vec::new(), Vec::new());
    for (family, name, key, params) in pairs() {
        let title = if family == "string-section" {
            "Eight violas"
        } else {
            name
        };
        // The dry tour's fourth sound is the maracas, as it was from the start.
        let dry = if name == "Snare drum" { "Maracas" } else { name };
        let prefix = if dry == "Maracas" { "shaker" } else { family };
        let (sound, source) = read_audio(&tour.folder.join(format!("{prefix}-{}.wav", slug(dry))), false, false)?;
        let seconds = if family == "bowed-string" || family == "string-section" {
            7
        } else {
            4
        };
        let mut y = sound.left[..(RATE * seconds).min(sound.left.len())].to_vec();
        fade(&mut y);
        let scale = source.peak.max(1e-8);
        y.iter_mut().for_each(|v| *v /= scale);
        defaults.push((
            if dry == name { title } else { dry }.to_owned(),
            y,
            serde_json::to_value(&source)?,
        ));

        let notes: Vec<Event> = vec![
            vec![100, key, 60, 220],
            vec![500, key, 115, 240],
            vec![900, key + 7, 96, 260],
            vec![1300, key, 110, 700],
        ];
        let mut versions = Vec::new();
        for (tag, controls) in [("Default", json!({})), ("Trial", params.clone())] {
            let (x, mut made) = tour.play(
                family,
                name,
                &notes,
                2400,
                &Play {
                    params: controls,
                    ..Play::default()
                },
            )?;
            tour.store(
                &format!("{family}-{}-short-{tag}", slug(name)),
                &Sound::mono(x.clone()),
                &mut made,
            )?;
            let loud = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt().max(1e-8);
            let mut y = x;
            fade(&mut y);
            versions.extend(y.iter().map(|v| v / loud));
        }
        trials.push((title.to_owned(), versions, params));
    }
    reel(
        tour.report,
        "Six defaults",
        defaults,
        "Peak scaled by voice. Compare touch within each excerpt.",
    )?;
    reel(
        tour.report,
        "Six short pairs",
        trials,
        "Default then trial, 2.4 s each. Each version matched by phrase RMS. Viola begins at 19.2 s. Settings below.",
    )?;
    let mut sections = Vec::new();
    for (name, key) in STRINGS {
        let notes = vec![vec![100, key, 95, 840], vec![1060, key + 5, 75, 570]];
        let (x, made) = tour.play("string-section", name, &notes, 2100, &Play::default())?;
        let scale = largest(&x).max(1e-8);
        sections.push((name.to_owned(), x.iter().map(|v| v / scale).collect(), made));
    }
    reel(
        tour.report,
        "Six sections",
        sections,
        "Two notes per section. Peak scaled by section.",
    )
}

/// Plays a patch by itself for `seconds` at 48 kHz in stereo, and gives the
/// sound, the hash of the rendered file, and the hash of the patch.
///
/// The patch is read once. Those bytes are hashed, and a private copy of
/// them in the run's folder is what plays, so the hash is of the text that
/// played even when the file is saved meanwhile. A library patch holds its
/// own sub-patches and names no file next to it, so the copy plays the
/// same. Neither the copy nor the rendered file is kept.
pub fn mix(out: &Path, patch: &Path, seconds: u16) -> Result<(Sound, String, String)> {
    let bytes = std::fs::read(patch).map_err(|e| format!("{}: {e}", patch.display()))?;
    let played = out.join("playing.ron");
    std::fs::write(&played, &bytes)?;
    let path = out.join("mix.wav");
    let source = PatchArgs {
        patch: played.clone(),
        library: None,
    };
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(RATE as f32)
    };
    let rendered = render_to(&source, &path, f32::from(seconds), config, 128, &[], 1.0);
    std::fs::remove_file(&played)?;
    rendered?;
    let (sound, info) = read_audio(&path, false, true)?;
    std::fs::remove_file(&path)?;
    Ok((sound, info.sha256, digest_bytes(&bytes)))
}

/// Adds a library patch with one control changed, heard against the patch
/// as it is. The changed patch is written in the run's folder only, and only
/// when the text to change is found exactly once.
pub fn alternative(report: &mut Report, source: &Path, original: &Sound, meta: &Value) -> Result<()> {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (old, new, title) = match stem.as_str() {
        "six-bowed-strings-one-tune" => (
            "\"instrument\": \"Violin\"",
            "\"instrument\": \"Violin\", \"bow_length\": \"Endless\"",
            "Endless",
        ),
        "shaken-groove" => ("\"level3\": 0.8", "\"level3\": 0.25", "Lower shaker"),
        _ => return Ok(()),
    };
    let text = std::fs::read_to_string(source)?;
    if text.matches(old).count() != 1 {
        let note = json!(format!("{title} · patch changed, review the control edit"));
        match report.info.entry("skipped").or_insert_with(|| json!([])) {
            Value::Array(skipped) => skipped.push(note),
            other => *other = json!([note]),
        }
        return Ok(());
    }
    let trial = report.out.join(format!("{stem}-trial.ron"));
    std::fs::write(&trial, text.replace(old, new))?;
    let seconds = meta["seconds"]
        .as_u64()
        .and_then(|s| u16::try_from(s).ok())
        .unwrap_or(9);
    let (sound, hash, patch) = mix(&report.out, &trial, seconds)?;
    let info = json!({ "sha256": hash, "change": new, "patch": patch });
    let cues: Vec<Cue> = if title == "Endless" {
        vec![("Bowed changes".into(), 3.0, 10.0)]
    } else {
        vec![("Two bars".into(), 0.0, 4.8)]
    };
    Ok(report.case(&Case {
        title: heading(&stem),
        group: "First listen".into(),
        tracks: vec![
            Track {
                label: "Library".into(),
                sound: original.clone(),
                meta: meta.clone(),
            },
            Track {
                label: title.into(),
                sound,
                meta: info,
            },
        ],
        note: "One temporary patch edit. Linked stereo gain.".into(),
        cues,
        ..Case::default()
    })?)
}

#[cfg(test)]
mod tests;
