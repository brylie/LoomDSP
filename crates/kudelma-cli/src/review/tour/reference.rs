//! Each reference recording of the shared folder against the voice that
//! models it: the same note, the same length, and the same measures.
//!
//! Only measures that do not depend on level are put in the table, since a
//! recording's level is not calibrated to ours. A recording is one way of
//! playing one instrument, so it places one point, and the voice is shown
//! at every velocity of the ladder around it.

mod tuning;

use super::super::super::Result;
use super::{BARS, BELLS, Event, LADDER, Play, Tour};
use kudelma_analysis::review::Fault;
use kudelma_analysis::review::notebook::{Case, Track, csv_rows};
use kudelma_analysis::review::read::read_audio;
use kudelma_analysis::review::references::{Recording, State, states};
use kudelma_analysis::review::signals::{RATE, bounds};
use kudelma_analysis::review::texture::{Texture, texture};
use serde_json::{Value, json};
use std::path::Path;

/// The measures of the table, by their names in [`Texture`]. None of them
/// depends on the level of the sound, and all are read in the first 550 ms,
/// which every note here outlasts. The hits and the waver read further, past
/// the end of a short note, so they are left out.
const MEASURES: [&str; 5] = [
    "attack_ms",
    "attack_brightness_hz",
    "body_brightness_hz",
    "attack_flatness_db",
    "body_flatness_db",
];

/// The velocities whose sound is kept on the page, soft to hard. The table
/// holds every velocity of the ladder.
const HEARD: [u16; 3] = [40, 80, 127];

/// The longest note the voice is asked to hold, in milliseconds.
const LONGEST: usize = 8000;

/// One row of the table: what was measured, and its texture.
fn row(item: &Recording, source: &str, velocity: Option<u16>, texture: &Texture) -> Result<Vec<Value>> {
    let measured = serde_json::to_value(texture)?;
    let mut row = vec![
        json!(item.id),
        json!(item.voice),
        json!(item.key),
        json!(source),
        json!(velocity),
        json!(if velocity.is_none() { item.dynamic.as_str() } else { "" }),
    ];
    row.extend(MEASURES.iter().map(|name| measured[*name].clone()));
    Ok(row)
}

/// What listeners need to know about this collection and the way it was recorded.
fn recording_note(id: &str) -> &'static str {
    if id.starts_with("vcsl-") {
        " VCSL: playback and measures use the left channel only. Room, microphone and processing are not verified for this take. A filename's pitch is a label: where the measured pitch differs, the entry gives it. For a drum the key is a trigger, and the drum plays its own note. These are isolated takes, not evidence of connected strokes, natural room-free decay or matched playing effort."
    } else if id.starts_with("iowa-string-") {
        " Iowa: the left channel of one loud isolated stroke is compared. The original pitch is not corrected and may differ from the MIDI key. Bow direction and connected changes are not labelled. A solo player is not an ensemble target."
    } else {
        ""
    }
}

/// A number of the note under a case, or a word when it was not measured.
fn told(value: Option<f64>, unit: &str) -> String {
    value.map_or_else(|| "not measured".to_owned(), |v| format!("{v:.0} {unit}"))
}

/// Where the recording lies against the voice's own range over the ladder.
fn placed(recording: Option<f64>, voice: &[Option<f64>]) -> &'static str {
    let known: Vec<f64> = voice.iter().flatten().copied().collect();
    let (Some(value), false) = (recording, known.is_empty()) else {
        return "cannot be placed";
    };
    let (low, high) = known
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    if value < low {
        "lies below the voice at every velocity"
    } else if value > high {
        "lies above the voice at every velocity"
    } else {
        "lies inside the range of the voice"
    }
}

/// Match the way the recorded drum is held. The tour's ordinary bass
/// drum and every other comparison keep the usual settings.
fn stroke(id: &str) -> (Play, &'static str) {
    let (params, note) = match id {
        "vcsl-bass-drum" => (json!({ "damp": 0.5 }), " The voice has Damp at 50% and Ring at 1."),
        "vcsl-bass-drum-concert" => (json!({ "ring": 3.0 }), " The voice has Damp at zero and Ring at 3."),
        _ => return (Play::default(), ""),
    };
    (
        Play {
            params,
            ..Play::default()
        },
        note,
    )
}

impl Tour<'_> {
    /// Each recording of `list` that `folder` holds, against its voice at
    /// every velocity of the ladder. Writes `references.csv`. With no folder
    /// the tour reads no recording, and says so on the page.
    ///
    /// # Errors
    ///
    /// When a folder is named and is not there, or a file of it is not the
    /// listed recording, since its measures would be credited to the wrong
    /// one.
    pub(super) fn recordings(&mut self, folder: Option<&Path>, list: &[Recording]) -> Result<()> {
        let Some(folder) = folder else {
            self.remark("no folder of recordings, so none was read".into());
            return Ok(());
        };
        if !folder.is_dir() {
            return Err(Fault::new(format!("{} is not a folder of recordings", folder.display())).into());
        }
        let found = states(folder, list)?;
        let mut header = vec!["recording", "instrument", "key", "source", "velocity", "dynamic"];
        header.extend(MEASURES);
        let mut table: Vec<Vec<Value>> = vec![header.into_iter().map(|name| json!(name)).collect()];
        let mut pitch = tuning::Table::new();
        let (mut used, mut missing) = (Vec::new(), Vec::new());
        for (item, state) in list.iter().zip(found) {
            match state {
                State::Changed => {
                    return Err(Fault::new(format!(
                        "{} in the folder of recordings is not the listed recording",
                        item.file
                    ))
                    .into());
                }
                State::Missing => missing.push(item.file.clone()),
                State::Ready => {
                    self.against_recording(folder, item, &mut table, &mut pitch)?;
                    used.push(item.file.clone());
                }
            }
        }
        if !missing.is_empty() {
            self.remark(format!("{} of {} recordings missing", missing.len(), list.len()));
        }
        self.report
            .info
            .insert("references".into(), json!({ "used": used, "missing": missing }));
        csv_rows(&self.report.out.join("references.csv"), &table)?;
        pitch.save(&self.report.out)?;
        Ok(())
    }

    /// One recording and its voice: the rows of the table, and a case with
    /// the recording and three velocities of the voice, matched in level.
    fn against_recording(
        &mut self,
        folder: &Path,
        item: &Recording,
        table: &mut Vec<Vec<Value>>,
        pitch: &mut tuning::Table,
    ) -> Result<()> {
        // The listed AIFF files have their own reader. Any other recording
        // is a WAV file.
        let aiff = Path::new(&item.file).extension().is_some_and(|e| e == "aif");
        let (sound, source) = read_audio(&folder.join(&item.file), aiff, false)?;
        let (start, end) = bounds(&sound.left);
        let recorded = &sound.left[start..];
        let bar = item.module == BARS || item.module == BELLS;
        let unpitched = matches!(item.module.as_str(), "drum" | "shaker");
        let struck = bar || item.module == "plucked-string";
        // A bar or pluck is struck and left. Other voices hold for the
        // estimated active duration of the recording.
        let held = if struck {
            190
        } else {
            ((end - start) * 1000 / RATE).clamp(100, LONGEST)
        };
        let ms = 100 + held + if bar { 2200 } else { 1500 };
        let reference = texture(&self.report.spectra, recorded);
        table.push(row(item, "recording", None, &reference)?);
        let mut meta = serde_json::to_value(item)?;
        meta["read"] = serde_json::to_value(source)?;
        let mut tracks = vec![Track::mono("Recording", recorded.to_vec(), meta)];
        let (play, setting) = stroke(&item.id);
        let (mut bright, mut rise) = (Vec::new(), Vec::new());
        for velocity in LADDER {
            let events: Vec<Event> = vec![vec![100, u16::from(item.key), velocity, u16::try_from(held)?]];
            let (x, meta) = self.play(&item.module, &item.voice, &events, ms, &play)?;
            let note = &x[bounds(&x).0..];
            let measured = texture(&self.report.spectra, note);
            table.push(row(item, "voice", Some(velocity), &measured)?);
            bright.push(measured.body_brightness_hz);
            rise.push(measured.attack_ms);
            if HEARD.contains(&velocity) {
                tracks.push(Track::mono(format!("Voice at {velocity}"), note.to_vec(), meta));
            }
        }
        let seconds = if struck { 0.6 } else { held as f64 / 1000.0 };
        let mut case = Case {
            title: format!("{} · {}", item.voice, item.id),
            group: "Against a recording".into(),
            tracks,
            hz: (!unpitched).then(|| 440.0 * 2.0_f64.powf((f64::from(item.key) - 69.0) / 12.0)),
            bar,
            matched: Some(seconds),
            note: format!(
                "{} recorded {}.{setting} Credit: {}. Brightness of the body: recording {}, voice {} at velocity 20 and {} at 127, so the recording {}. Rise time: recording {}, voice {} to {}, so the recording {}. The tracks are matched in level, and level is not compared. Every velocity is in references.csv.{}",
                item.file,
                item.dynamic,
                item.credit,
                told(reference.body_brightness_hz, "Hz"),
                told(bright[0], "Hz"),
                told(bright[bright.len() - 1], "Hz"),
                placed(reference.body_brightness_hz, &bright),
                told(reference.attack_ms, "ms"),
                told(rise[0], "ms"),
                told(rise[rise.len() - 1], "ms"),
                placed(reference.attack_ms, &rise),
                recording_note(&item.id),
            ),
            ..Case::default()
        };
        let matched = pitch.compare(self, item, &mut case, u16::try_from(held)?, ms)?;
        self.report.case(&case)?;
        if let Some(other) = matched {
            self.report.case(&other)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
