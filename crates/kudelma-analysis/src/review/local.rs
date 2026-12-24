//! Comparisons of sounds on this computer: WAV files that the person names,
//! and the made-up tones of the demonstration.

use super::Fault;
use super::notebook::{Case, Report, Track};
use super::read::{read_audio, write_float};
use super::signals::RATE;
use serde::Deserialize;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

/// One case of a set file.
#[derive(Debug, Deserialize)]
struct SetCase {
    /// The heading.
    title: String,
    /// The nominal pitch of a single held note, in hertz.
    hz: Option<f64>,
    /// Each track's name and its WAV file, a path from the set file's folder.
    /// They keep the order of the file.
    #[serde(deserialize_with = "in_order")]
    tracks: Vec<(String, String)>,
}

/// Reads a JSON object of text values as pairs, in the order of the file.
fn in_order<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<(String, String)>, D::Error> {
    /// Collects the pairs of one object.
    struct Pairs;
    impl<'de> serde::de::Visitor<'de> for Pairs {
        type Value = Vec<(String, String)>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("an object of labels and WAV paths")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut pairs = Vec::new();
            while let Some(pair) = map.next_entry()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }
    from.deserialize_map(Pairs)
}

/// Adds one case of two to six WAV files, each with the name the page shows.
///
/// # Errors
///
/// When there are fewer than two files or more than six, `hz` is outside 1 Hz
/// to 20 kHz, a file cannot be read, or one is shorter than 10 ms.
pub fn local(report: &mut Report, title: &str, files: &[(String, PathBuf)], hz: Option<f64>) -> Result<(), Fault> {
    if hz.is_some_and(|hz| !(1.0..=20_000.0).contains(&hz)) {
        return Err(Fault::new("use a finite nominal frequency in Hz"));
    }
    if !(2..=6).contains(&files.len()) {
        return Err(Fault::new("supply two to six named tracks per case"));
    }
    let mut tracks = Vec::new();
    for (label, path) in files {
        let (sound, source) = read_audio(path, false, true)?;
        if sound.left.len() < RATE / 100 {
            return Err(Fault::new("need at least 10 ms of audio"));
        }
        tracks.push(Track {
            label: label.clone(),
            sound,
            meta: serde_json::to_value(source)?,
        });
    }
    report.case(&Case {
        title: title.to_owned(),
        group: "Local comparison".to_owned(),
        tracks,
        hz,
        matched: Some(0.6),
        note: "Each preview uses the same gain on both channels. Levels and motion use the left channel.".to_owned(),
        ..Case::default()
    })
}

/// Adds the WAV files named on the command line as one case.
///
/// # Errors
///
/// As [`local`].
pub fn files(report: &mut Report, paths: &[PathBuf], hz: Option<f64>) -> Result<(), Fault> {
    let named: Vec<(String, PathBuf)> = paths
        .iter()
        .enumerate()
        .map(|(j, path)| {
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            (format!("{} · {stem}", j + 1), path.clone())
        })
        .collect();
    local(report, "Local WAVs", &named, hz)
}

/// Adds every case of a set: a JSON list of cases, each with a `title`, an
/// optional `hz`, and a `tracks` object of names and WAV paths.
///
/// # Errors
///
/// When the file is not such a list, or as [`local`].
pub fn set(report: &mut Report, file: &Path) -> Result<(), Fault> {
    let text = std::fs::read_to_string(file).map_err(|e| Fault::new(format!("{}: {e}", file.display())))?;
    let cases: Vec<SetCase> = serde_json::from_str(&text).map_err(|e| {
        Fault::new(format!(
            "the set must be a list of cases, each with a title and a tracks object of labels and WAV paths ({e})"
        ))
    })?;
    let folder = file.parent().unwrap_or(Path::new("."));
    for case in cases {
        let named: Vec<(String, PathBuf)> = case
            .tracks
            .into_iter()
            .map(|(label, path)| (label, folder.join(path)))
            .collect();
        local(report, &case.title, &named, case.hz)?;
    }
    Ok(())
}

/// Adds two made-up notes, each steady and with moving harmonics, so the
/// graphs can be seen with no instrument built. The four WAV files are kept
/// in the run's folder.
///
/// # Errors
///
/// When a file cannot be written.
pub fn demo(report: &mut Report) -> Result<(), Fault> {
    for (title, hz) in [("E5", 659.255), ("G5", 783.991)] {
        let mut named = Vec::new();
        for (label, depth) in [("Steady", 0.0), ("Moving", 1.0)] {
            let x: Vec<f64> = (0..RATE)
                .map(|i| {
                    let t = i as f64 / RATE as f64;
                    let tone: f64 = (1..=6)
                        .map(|k| {
                            let k = f64::from(k);
                            (1.0 + 0.65 * depth * (TAU * t * k).sin()) * (TAU * hz * k * t).sin() / k
                        })
                        .sum();
                    tone * 0.12 * (100.0 * t).min(1.0) * (12.0 * (1.0 - t)).min(1.0)
                })
                .collect();
            let path = report.out.join(format!("{title}-{label}.wav"));
            write_float(&path, &x)?;
            named.push((label.to_owned(), path));
        }
        local(report, title, &named, Some(hz))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
