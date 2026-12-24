//! The sound map of a finished study: every render and both microphones of
//! every recording, read again with each file checked against what the
//! study wrote down.

use super::{Controls, Failure, MANIFEST, hz_of, pitches, recordings, scene_lines, settings_of};
use kudelma_analysis::review::Fault;
use kudelma_analysis::review::notebook::Report;
use kudelma_analysis::review::read::{digest, digest_bytes, read_audio};
use kudelma_analysis::review::signals::{RATE, bounds};
use kudelma_analysis::review::sound_map::{Point, point, previews, publish};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// Reads a JSON file.
fn load(path: &Path) -> Result<Value, Failure> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
}

/// The two controls of a family from a saved lock.
fn controls_of(family: &str, saved: &Value) -> Result<Controls, Fault> {
    let names = if family == "violin" {
        ["weight", "place"]
    } else {
        ["hardness", "ring"]
    };
    let bad = || Fault::new(format!("invalid controls for {family}"));
    let object = saved.as_object().filter(|o| o.len() == 2).ok_or_else(bad)?;
    let value = |name: &str| {
        object
            .get(name)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .ok_or_else(bad)
    };
    Ok([(names[0], value(names[0])?), (names[1], value(names[1])?)])
}

/// The render of one setting, read from the study's folder by the name the
/// study gives it. A path from the saved data is never opened.
///
/// # Errors
///
/// When the saved record, the scene, or the sound is not what this setting
/// makes.
pub fn model(
    folder: &Path,
    family: &str,
    note: &str,
    index: usize,
    controls: &Controls,
    record: &Value,
) -> Result<(Vec<f64>, String), Failure> {
    let stem = format!("{family}-{note}-{index}");
    let (scene, audio) = (folder.join(format!("{stem}.scene")), folder.join(format!("{stem}.wav")));
    let settings = settings_of(family, controls);
    if record["index"] != json!(index)
        || record["settings"] != Value::Object(settings.clone())
        || record["filename"] != json!(format!("{stem}.wav"))
        || record["scene"] != json!(format!("{stem}.scene"))
        || json!(digest(&scene)?) != record["scene_hash"]
    {
        return Err(Fault::new(format!("mismatched controls or scene for {stem}")).into());
    }
    let text = std::fs::read_to_string(&scene)?;
    let lines: Vec<&str> = text.lines().collect();
    if !scene_lines(&settings).iter().all(|line| lines.contains(&line.as_str())) {
        return Err(Fault::new(format!("unexpected scene settings for {stem}")).into());
    }
    let (sound, source) = read_audio(&audio, false, false)?;
    if json!(source.sha256) != record["sha256"] || source.sample_rate != RATE as u32 || source.channels != 1 {
        return Err(Fault::new(format!("unexpected render for {stem}")).into());
    }
    Ok((sound.left, source.sha256))
}

/// Writes the map of the study in `folder` into the report's folder, and
/// gives the page's path. `originals` holds the recordings. `run` is the
/// study's own record when it has just been made; otherwise it is read from
/// the study's `report.json`.
///
/// # Errors
///
/// When any file of the study is missing or is not what the study wrote
/// down.
pub fn study(
    report: &Report,
    folder: &Path,
    originals: &Path,
    run: Option<&Map<String, Value>>,
) -> Result<PathBuf, Failure> {
    let loaded;
    let run = match run {
        Some(run) => run,
        None => {
            loaded = load(&folder.join("report.json"))?;
            loaded["run"]
                .as_object()
                .ok_or_else(|| Fault::new("incomplete study metadata (run)"))?
        }
    };
    if run.get("command") != Some(&json!("fit")) || run.get("rate") != Some(&json!(RATE)) {
        return Err(Fault::new("expected a 48 kHz fit study").into());
    }
    if run.get("tools").and_then(|t| t.get("iowa.json")) != Some(&json!(digest_bytes(MANIFEST.as_bytes()))) {
        return Err(Fault::new("study used a different input manifest").into());
    }
    let inputs = recordings();
    let (mut media, mut notes) = (Vec::new(), Vec::new());
    for family in ["violin", "marimba"] {
        let bar = family == "marimba";
        let lock = load(&folder.join(format!("{family}-lock.json")))?;
        let rows = load(&folder.join(format!("{family}.json")))?;
        let disagree = || Fault::new(format!("study and lock disagree for {family}"));
        let controls = lock["controls"]
            .as_array()
            .filter(|c| c.len() == 13)
            .ok_or_else(disagree)?;
        let means: Vec<f64> = lock["means"]
            .as_array()
            .filter(|means| means.len() == 13)
            .and_then(|means| means.iter().map(Value::as_f64).collect())
            .ok_or_else(disagree)?;
        let frozen = lock["frozen"]
            .as_u64()
            .filter(|&f| f < 13)
            .and_then(|f| usize::try_from(f).ok())
            .ok_or_else(disagree)?;
        let best = (0..means.len()).fold(0, |best, i| if means[i] < means[best] { i } else { best });
        let names: Vec<&str> = pitches(family).iter().map(|(n, _)| *n).collect();
        let rows = rows.as_object().ok_or_else(disagree)?;
        if Some(&lock["revision"]) != run.get("revision")
            || Some(&lock["binary"]) != run.get("kudelma-lab")
            || means.len() != 13
            || best != frozen
            || rows.len() != names.len()
            || !names.iter().all(|n| rows.contains_key(*n))
        {
            return Err(disagree().into());
        }
        for &(name, key) in pitches(family) {
            let item = inputs
                .iter()
                .find(|r| r.id == format!("{family}{name}"))
                .ok_or_else(disagree)?;
            let hz = hz_of(key);
            let (sound, source) = read_audio(&originals.join(&item.file), true, true)?;
            let known = item.split != "development" || lock["development"][name] == json!(source.sha256);
            if source.sha256 != item.sha256 || !known {
                return Err(Fault::new(format!("unexpected recording for {name}")).into());
            }
            let right = sound
                .right
                .ok_or_else(|| Fault::new(format!("unexpected recording for {name}")))?;
            let first = point(&report.spectra, &sound.left, bar, hz, None)?;
            let second = point(&report.spectra, &right, bar, hz, Some(&first))?;
            let (a, b) = bounds(&sound.left);
            let mut tracks: Vec<(Vec<f64>, Point)> = vec![(sound.left, first), (right, second)];
            let records = rows[name]
                .as_array()
                .filter(|r| r.len() == controls.len())
                .ok_or_else(disagree)?;
            for (i, (control, record)) in controls.iter().zip(records).enumerate() {
                let (y, identity) = model(folder, family, name, i, &controls_of(family, control)?, record)?;
                let mut data = point(&report.spectra, &y, bar, hz, None)?;
                data.settings = Some(control.clone());
                data.sha256 = Some(identity);
                tracks.push((y, data));
            }
            let matched = if bar { 0.6 } else { (b - a) as f64 / RATE as f64 };
            previews(&mut media, &mut tracks, matched);
            let points: Vec<&Point> = tracks.iter().map(|(_, p)| p).collect();
            notes.push(json!({
                "family": family,
                "name": name,
                "split": item.split,
                "source": item,
                "match": matched,
                "refs": points[..2],
                "models": points[2..],
                "frozen": frozen,
            }));
        }
    }
    Ok(publish(&report.out, &report.info, &media, &notes, run)?)
}

#[cfg(test)]
mod tests;
