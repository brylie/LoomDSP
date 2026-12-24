//! `kudelma-lab fit`, `map`, and `drive`: a small, fixed listening study of the
//! violin and the marimba against nine of the fifteen audited recordings
//! (`docs/dev/acoustic-review.md`).
//!
//! The study tries a fixed grid of settings, picks one on two development
//! notes, and then only reports how that one does on the notes it never saw.
//! It writes no product setting.

mod drive;
mod sound_map;

use kudelma_analysis::review::Fault;
use kudelma_analysis::review::notebook::{Case, Report, Track, csv_rows, fresh_folder, save};
use kudelma_analysis::review::read::{digest, digest_bytes, read_audio, write_float};
use kudelma_analysis::review::references as library;
pub use kudelma_analysis::review::references::{MANIFEST, recordings};
use kudelma_analysis::review::signals::{Features, Gaps, RATE, bounds, compare_features, gaps};
use kudelma_lab::{Player, Scene};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What can go wrong, as text for the person who ran the command.
type Failure = Box<dyn std::error::Error>;

/// Each family's notes and their MIDI keys. `E5A` is E5 on another string.
pub fn pitches(family: &str) -> &'static [(&'static str, u8)] {
    match family {
        "marimba" => &[("C4", 60), ("E4", 64), ("G4", 67), ("C5", 72)],
        _ => &[("E5", 76), ("G5", 79), ("A5", 81), ("C6", 84), ("E5A", 76)],
    }
}

/// The pitch of MIDI key `key`, in hertz.
pub fn hz_of(key: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(key) - 69.0) / 12.0)
}

/// Two controls of an instrument, each with its value.
pub type Controls = [(&'static str, f64); 2];

/// Nine coarse pairs of settings, the review's own first. Around `best`,
/// four pairs half a step away in each direction.
pub fn grid(family: &str, best: Option<&Controls>) -> Vec<Controls> {
    let signs = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
    let pairs = |first: [f64; 3], second: [f64; 3]| first.into_iter().flat_map(move |a| second.map(|b| (a, b)));
    if family == "marimba" {
        let rows: Vec<(f64, f64)> = match best {
            None => pairs([50.0, 25.0, 75.0], [1.0, 0.7, 1.4]).collect(),
            Some(best) => signs
                .iter()
                .map(|(a, b)| (best[0].1 + a * 12.5, best[1].1 * 2.0_f64.powf(0.18 * b)))
                .collect(),
        };
        return rows
            .into_iter()
            .map(|(h, r)| [("hardness", h), ("ring", (r * 1e4).round() / 1e4)])
            .collect();
    }
    let rows: Vec<(f64, f64)> = match best {
        None => pairs([40.0, 25.0, 55.0], [10.0, 6.0, 14.0]).collect(),
        Some(best) => signs
            .iter()
            .map(|(a, b)| (best[0].1 + a * 7.5, best[1].1 + 2.0 * b))
            .collect(),
    };
    rows.into_iter().map(|(w, p)| [("weight", w), ("place", p)]).collect()
}

/// The settings in words.
fn describe(settings: &Controls) -> String {
    if settings[0].0 == "hardness" {
        format!("hardness {}%, ring ×{}", settings[0].1, settings[1].1)
    } else {
        format!("weight {}%, place {}%", settings[0].1, settings[1].1)
    }
}

/// The settings as the scene and the saved files hold them. A violin's bow
/// turns at its end.
pub fn settings_of(family: &str, controls: &Controls) -> Map<String, Value> {
    let mut settings: Map<String, Value> = controls.iter().map(|(k, v)| ((*k).to_owned(), json!(v))).collect();
    if family == "violin" {
        settings.insert("bow".into(), json!("Turns at its end"));
    }
    settings
}

/// The lines of a scene that set `settings`.
pub fn scene_lines(settings: &Map<String, Value>) -> Vec<String> {
    settings
        .iter()
        .map(|(k, v)| match v {
            Value::String(text) => format!("{k} = {text}"),
            other => format!("{k} = {other}"),
        })
        .collect()
}

/// A sound of the study with what is known of it.
#[derive(Debug, Clone)]
pub struct Take {
    /// The left channel at 48 kHz.
    pub x: Vec<f64>,
    /// Where it came from, and what was measured on it.
    pub meta: Value,
}

/// Plays one note of one family with `controls`, writes its scene and its
/// WAV file into `out`, and gives the sound.
///
/// # Errors
///
/// When the lab holds a sample at its limit, or a file cannot be written.
pub fn render(
    out: &Path,
    family: &str,
    note: &str,
    key: u8,
    index: usize,
    controls: &Controls,
    gate: f64,
) -> Result<Take, Failure> {
    let settings = settings_of(family, controls);
    let seconds = if family == "violin" {
        ((gate + 1.5) * 1e3).round() / 1e3
    } else {
        2.3
    };
    let stem = format!("{family}-{note}-{index}");
    let mut lines = vec![format!("instrument = {family}"), format!("seconds = {seconds}")];
    lines.extend(scene_lines(&settings));
    lines.push(format!("note = 0.1 {gate} {:.6} 1", hz_of(key)));
    let scene_path = out.join(format!("{stem}.scene"));
    let text = lines.join("\n") + "\n";
    std::fs::write(&scene_path, &text)?;
    let scene = Scene::parse(&text).map_err(|e| format!("{stem}.scene: {e}"))?;
    let seconds = scene.seconds;
    let mut player = Player::of_scene(scene, RATE as f32);
    let samples = player.play(seconds);
    let faults = player.faults();
    if faults.limited + faults.not_finite > 0 {
        return Err(Fault::new(format!("lab reported a fault in {stem}.scene")).into());
    }
    let wav = out.join(format!("{stem}.wav"));
    let x: Vec<f64> = samples.iter().map(|&v| f64::from(v)).collect();
    write_float(&wav, &x)?;
    let (_, source) = read_audio(&wav, false, false)?;
    let mut meta = serde_json::to_value(source)?;
    meta["scene"] = json!(format!("{stem}.scene"));
    meta["scene_hash"] = json!(digest_bytes(text.as_bytes()));
    meta["settings"] = Value::Object(settings);
    meta["index"] = json!(index);
    meta["gate"] = json!(gate);
    Ok(Take { x, meta })
}

/// The setting with the lowest mean gap over the two development notes. The
/// first wins a tie.
///
/// # Errors
///
/// When there are not exactly two complete rows.
pub fn choose(scores: &[Vec<f64>]) -> Result<(usize, Vec<f64>), Fault> {
    let [a, b] = scores else {
        return Err(Fault::new("expected two complete development rows"));
    };
    if a.len() != b.len() || a.is_empty() || a.iter().chain(b).any(|v| !v.is_finite()) {
        return Err(Fault::new("expected two complete development rows"));
    }
    let means: Vec<f64> = a.iter().zip(b).map(|(a, b)| f64::midpoint(*a, *b)).collect();
    Ok((lowest(&means), means))
}

/// The place of the lowest value, the first of equals.
fn lowest(values: &[f64]) -> usize {
    (0..values.len()).fold(0, |best, i| if values[i] < values[best] { i } else { best })
}

/// The study of one family.
struct Study<'a> {
    /// The page being written.
    report: &'a mut Report,
    /// `violin` or `marimba`.
    family: &'static str,
    /// The settings tried so far.
    candidates: Vec<Controls>,
    /// Each note's renders, in the order of the settings.
    sets: BTreeMap<&'static str, Vec<Take>>,
    /// The recordings, by their id.
    inputs: &'a mut BTreeMap<String, Take>,
}

impl Study<'_> {
    /// Whether the family is a struck bar.
    fn bar(&self) -> bool {
        self.family == "marimba"
    }

    /// The key of `note`.
    fn key(&self, note: &str) -> u8 {
        pitches(self.family)
            .iter()
            .find(|(n, _)| *n == note)
            .map_or(69, |(_, key)| *key)
    }

    /// The mean gap of every setting on `note`. Renders the settings not
    /// yet played.
    fn evaluate(&mut self, note: &'static str) -> Result<Vec<f64>, Failure> {
        let (hz, bar) = (hz_of(self.key(note)), self.bar());
        let id = format!("{}{note}", self.family);
        let recording = self
            .inputs
            .get_mut(&id)
            .ok_or_else(|| Fault::new(format!("no recording {id}")))?;
        let (a, b) = bounds(&recording.x);
        let gate = if bar {
            0.5
        } else {
            ((b - a) as f64 / RATE as f64 * 1e3).round() / 1e3
        };
        if !self.sets.contains_key(note) {
            recording.meta["features"] = json!(compare_features(&self.report.spectra, &recording.x, hz, bar)?);
            self.sets.insert(note, Vec::new());
        }
        let reference: Features = serde_json::from_value(recording.meta["features"].clone())?;
        let done = self.sets[note].len();
        for j in done..self.candidates.len() {
            let mut take = render(
                &self.report.out,
                self.family,
                note,
                self.key(note),
                j,
                &self.candidates[j],
                gate,
            )?;
            let features = compare_features(&self.report.spectra, &take.x, hz, bar)?;
            take.meta["gap"] = json!(gaps(&features, &reference));
            take.meta["features"] = json!(features);
            self.sets.get_mut(note).expect("the note was just added").push(take);
        }
        self.sets[note]
            .iter()
            .map(|take| Ok(take.meta["gap"]["mean"].as_f64().unwrap_or(f64::NAN)))
            .collect()
    }

    /// Fixes one setting on the development notes, then measures every
    /// note with it, and writes the family's cases and files.
    fn run(&mut self, gesture: bool) -> Result<(), Failure> {
        let family = self.family;
        let split = |inputs: &BTreeMap<String, Take>, note: &str| {
            inputs
                .get(&format!("{family}{note}"))
                .and_then(|t| t.meta["split"].as_str())
                .unwrap_or("")
                .to_owned()
        };
        let development: Vec<&'static str> = pitches(family)
            .iter()
            .map(|(n, _)| *n)
            .filter(|n| split(self.inputs, n) == "development")
            .collect();
        let scores = development
            .iter()
            .map(|n| self.evaluate(n))
            .collect::<Result<Vec<_>, _>>()?;
        let (winner, _) = choose(&scores)?;
        let around = grid(family, Some(&self.candidates[winner]));
        self.candidates.extend(around);
        let scores = development
            .iter()
            .map(|n| self.evaluate(n))
            .collect::<Result<Vec<_>, _>>()?;
        let (frozen, means) = choose(&scores)?;
        let controls: Vec<Value> = self
            .candidates
            .iter()
            .map(|c| Value::Object(c.iter().map(|(k, v)| ((*k).to_owned(), json!(v))).collect()))
            .collect();
        let hashes: Map<String, Value> = development
            .iter()
            .map(|n| {
                (
                    (*n).to_owned(),
                    self.inputs[&format!("{family}{n}")].meta["sha256"].clone(),
                )
            })
            .collect();
        let lock = json!({
            "revision": self.report.info["revision"],
            "binary": self.report.info["kudelma-lab"],
            "controls": controls,
            "development": hashes,
            "means": means,
            "frozen": frozen,
        });
        save(&self.report.out.join(format!("{family}-lock.json")), &lock)?;
        let mut table: Vec<Vec<Value>> = vec![
            [
                "note",
                "split",
                "index",
                "frozen",
                "winner",
                "attack_db",
                "body_db",
                "envelope_db",
                "mean_db",
                "sha256",
            ]
            .map(|name| json!(name))
            .to_vec(),
        ];
        let mut all_rows = Map::new();
        for &(note, key) in pitches(family) {
            let optimum = lowest(&self.evaluate(note)?);
            let rows = &self.sets[note];
            let recording = &self.inputs[&format!("{family}{note}")];
            let note_split = split(self.inputs, note);
            all_rows.insert(note.to_owned(), json!(rows.iter().map(|t| &t.meta).collect::<Vec<_>>()));
            for (j, take) in rows.iter().enumerate() {
                let gap: Gaps = serde_json::from_value(take.meta["gap"].clone())?;
                table.push(vec![
                    json!(note),
                    json!(note_split),
                    json!(j),
                    json!(j == frozen),
                    json!(j == optimum),
                    json!(gap.attack),
                    json!(gap.body),
                    json!(gap.envelope),
                    json!(gap.mean),
                    take.meta["sha256"].clone(),
                ]);
            }
            let track = |label: &str, take: &Take| Track::mono(label, take.x.clone(), take.meta.clone());
            let mut tracks = vec![
                track("Iowa", recording),
                track("Stock", &rows[0]),
                track("Frozen", &rows[frozen]),
            ];
            if gesture && note == "E5" {
                let gate = rows[0].meta["gate"]
                    .as_f64()
                    .ok_or_else(|| Fault::new("the stock take has no gate"))?;
                tracks.push(drive::shaped(self.report, &rows[0].x, gate)?);
            }
            tracks.push(track("Per-note best", &rows[optimum]));
            let (a, b) = bounds(&recording.x);
            let bar = self.bar();
            self.report.case(&Case {
                title: format!("{note} · {note_split}"),
                group: if bar { "Marimba".into() } else { "Violin".into() },
                tracks,
                hz: (!bar).then(|| hz_of(key)),
                matched: Some(if bar { 0.6 } else { (b - a) as f64 / RATE as f64 }),
                bar,
                note: format!(
                    "Stock uses the review controls. Frozen {}. Best on this note {}. Lower gap means closer on three features only.",
                    describe(&self.candidates[frozen]),
                    describe(&self.candidates[optimum])
                ),
                ..Case::default()
            })?;
        }
        csv_rows(&self.report.out.join(format!("{family}.csv")), &table)?;
        save(
            &self.report.out.join(format!("{family}.json")),
            &Value::Object(all_rows),
        )?;
        Ok(())
    }
}

/// The source tree this run was started in: its commit, and whether files
/// differ from it.
fn revision() -> Value {
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    match (git(&["rev-parse", "HEAD"]), git(&["status", "--porcelain"])) {
        (Some(commit), Some(status)) => json!({ "commit": commit, "dirty": !status.is_empty() }),
        _ => json!({ "commit": "unavailable" }),
    }
}

/// A report for `command` in the new folder `out`, with this program's hash
/// and the hash of the list of recordings.
fn start(out: &Path, command: &str) -> Result<Report, Failure> {
    let folder = fresh_folder(out)?;
    let mut report = Report::new(folder, command, revision());
    report
        .info
        .insert("kudelma-lab".into(), json!(digest(&std::env::current_exe()?)?));
    if let Some(Value::Object(tools)) = report.info.get_mut("tools") {
        tools.insert("iowa.json".into(), json!(digest_bytes(MANIFEST.as_bytes())));
    }
    Ok(report)
}

/// `kudelma-lab fit`: the whole study, its page, and its sound map. `folder`
/// holds the fifteen recordings.
pub fn fit(out: &Path, folder: &Path, gesture: bool) -> Result<(), Failure> {
    let mut report = start(out, "fit")?;
    let mut inputs = BTreeMap::new();
    for item in recordings() {
        let path = folder.join(&item.file);
        if digest(&path)? != item.sha256 {
            return Err(Fault::new(format!("unexpected file hash for {}. Check the release.", item.file)).into());
        }
        let (sound, source) = read_audio(&path, true, false)?;
        let mut meta = serde_json::to_value(&item)?;
        if let (Value::Object(meta), Value::Object(source)) = (&mut meta, serde_json::to_value(source)?) {
            meta.extend(source);
        }
        write_float(&report.out.join(format!("{}.wav", item.id)), &sound.left)?;
        inputs.insert(item.id.clone(), Take { x: sound.left, meta });
    }
    for family in ["marimba", "violin"] {
        let candidates = grid(family, None);
        Study {
            report: &mut report,
            family,
            candidates,
            sets: BTreeMap::new(),
            inputs: &mut inputs,
        }
        .run(gesture)?;
    }
    let info = report.info.clone();
    let page = sound_map::study(&report, &report.out.clone(), folder, Some(&info))?;
    println!("{}", page.display());
    println!("{}", report.finish()?.display());
    Ok(())
}

/// `kudelma-lab map`: the sound map of a finished study in `study`, read again
/// with every file checked. Runs no instrument.
pub fn map(out: &Path, study: &Path, folder: &Path) -> Result<(), Failure> {
    let report = start(out, "map")?;
    println!("{}", sound_map::study(&report, study, folder, None)?.display());
    Ok(())
}

/// `kudelma-lab drive`: one violin E5 with the body filter at three settings,
/// and the same note with a stroke that leans in.
pub fn drive(out: &Path) -> Result<(), Failure> {
    let mut report = start(out, "drive")?;
    let stock = render(
        &report.out,
        "violin",
        "E5",
        76,
        0,
        &grid("violin", None)[0],
        drive::GATE,
    )?;
    drive::add(&mut report, &stock.x)?;
    println!("{}", report.finish()?.display());
    Ok(())
}

/// The shared folder of recordings: `given`, or the one that
/// `KUDELMA_REFERENCES` names.
pub fn shared(given: Option<PathBuf>) -> Result<PathBuf, Failure> {
    Ok(library::folder(given.as_deref(), std::env::var_os(library::VARIABLE))?)
}

/// `kudelma-lab references`: which of the listed recordings `folder` holds.
pub fn references(folder: &Path) -> Result<(), Failure> {
    let mut list = recordings();
    list.extend(library::vcsl_recordings());
    list.extend(library::string_recordings());
    print!("{}", library::check(folder, &list)?);
    Ok(())
}

/// The folder a run writes into, kept for the commands' options.
#[derive(clap::Args)]
pub struct Out {
    /// A new private folder outside any Git checkout. It will hold audio.
    #[arg(short, long, value_name = "DIR")]
    pub out: PathBuf,
}

#[cfg(test)]
mod tests;
