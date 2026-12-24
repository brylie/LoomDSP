//! The private listening page: one HTML file that holds the player, the
//! measurements, and the previews, with a JSON file and a CSV table next to
//! it. Nothing is fetched from a network, and the previews never leave the
//! folder.

mod band_curves;
mod comparison;

use super::read::{Sound, digest_bytes};
use super::signals::{
    RATE, Spectra, bounds, db, largest, level, motion, playback_gains, round_to, sample_at, thumbnail, windows,
};
use super::texture::texture;
use super::{Fault, envelope};
use serde_json::{Map, Value, json};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The player's page and script, and the map's.
const ASSETS: [(&str, &str); 4] = [
    ("listen.html", include_str!("assets/listen.html")),
    ("listen.js", include_str!("assets/listen.js")),
    ("map.html", include_str!("assets/map.html")),
    ("map.js", include_str!("assets/map.js")),
];

/// The texture measures in the table of tracks, in the order of their
/// columns.
const TEXTURE_COLUMNS: [&str; 10] = [
    "attack_ms",
    "attack_brightness_hz",
    "body_brightness_hz",
    "attack_flatness_db",
    "body_flatness_db",
    "hits_per_second",
    "hit_unevenness",
    "hit_spread_db",
    "waver_hz",
    "waver_db",
];

/// The 64 characters of base64, in order.
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `bytes` as base64 text with padding (RFC 4648, 2006).
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let n = u32::from(group[0]) << 16
            | u32::from(*group.get(1).unwrap_or(&0)) << 8
            | u32::from(*group.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= group.len() {
                text.push(char::from(BASE64[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// A preview as a 16-bit WAV file at 48 kHz, in base64. `gain` scales every
/// channel, and `pad` samples of silence come first.
#[must_use]
pub fn listen(sound: &Sound, gain: f64, pad: usize) -> String {
    let count = sound.count();
    let frames = pad + sound.left.len();
    let size = (frames * count * 2) as u32;
    let mut file = Vec::with_capacity(44 + size as usize);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + size).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&(count as u16).to_le_bytes());
    file.extend_from_slice(&(RATE as u32).to_le_bytes());
    file.extend_from_slice(&((RATE * count * 2) as u32).to_le_bytes());
    file.extend_from_slice(&((count * 2) as u16).to_le_bytes());
    file.extend_from_slice(&16_u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&size.to_le_bytes());
    file.resize(44 + pad * count * 2, 0);
    for i in 0..sound.left.len() {
        for channel in sound.channels() {
            let value = (channel.get(i).copied().unwrap_or(0.0) * gain * 32_767.0).round_ties_even();
            file.extend_from_slice(&(value.clamp(-32_768.0, 32_767.0) as i16).to_le_bytes());
        }
    }
    base64(&file)
}

/// Makes the new private folder of one run, and gives its full path.
///
/// # Errors
///
/// When the folder is there already, or is inside a Git checkout: a run
/// holds audio, and audio is never committed.
pub fn fresh_folder(out: &Path) -> Result<PathBuf, Fault> {
    let out = std::path::absolute(out)?;
    // Follow links in the part of the path that is there already.
    let mut real = out.clone();
    let mut rest = Vec::new();
    while !real.exists() {
        let Some(name) = real.file_name().map(std::ffi::OsStr::to_owned) else {
            break;
        };
        rest.push(name);
        real.pop();
    }
    let mut real = real.canonicalize().unwrap_or(real);
    real.extend(rest.iter().rev());
    // A `..` after a folder that is not there cannot be followed yet, and
    // could lead into a checkout once the folders are made.
    if real.components().any(|part| part == std::path::Component::ParentDir) {
        return Err(Fault::new(
            "give the output directory without `..` through folders that are not there",
        ));
    }
    if real.ancestors().any(|folder| folder.join(".git").exists()) {
        return Err(Fault::new("choose a private output directory outside a Git checkout"));
    }
    if real.exists() {
        return Err(Fault::new(format!("{} exists already", real.display())));
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&real)?;
    Ok(real)
}

/// Writes `data` as indented JSON with a last newline.
///
/// # Errors
///
/// When the file cannot be written, or a number in it is not finite.
pub fn save(path: &Path, data: &Value) -> Result<(), Fault> {
    std::fs::write(path, serde_json::to_string_pretty(data)? + "\n")?;
    Ok(())
}

/// One cell of a CSV table as text. Text that a spreadsheet could read as a
/// formula gets a quote mark first.
fn cell(value: &Value) -> String {
    let text = match value {
        Value::Null => String::new(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::String(text) if text.trim_start().starts_with(['=', '+', '-', '@']) => format!("'{text}"),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    if text.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// Writes `rows` as a CSV table.
///
/// # Errors
///
/// When the file cannot be written.
pub fn csv_rows(path: &Path, rows: &[Vec<Value>]) -> Result<(), Fault> {
    let mut text = String::new();
    for row in rows {
        text.push_str(&row.iter().map(cell).collect::<Vec<_>>().join(","));
        text.push_str("\r\n");
    }
    std::fs::write(path, text)?;
    Ok(())
}

/// Writes the page `name` (`listen` or `map`) into `out`: the bundled page,
/// the data, each preview, then the bundled script.
///
/// No text from a file name or a label becomes markup: the data is JSON in a
/// script element, with every `<` written as an escape.
///
/// # Errors
///
/// When the file cannot be written.
pub fn write_player(out: &Path, name: &str, data: &Value, media: &[String], link: &str) -> Result<(), Fault> {
    let asset = |file: String| ASSETS.iter().find(|(n, _)| *n == file).map_or("", |(_, text)| *text);
    let mut page = asset(format!("{name}.html")).replace("<!-- map link -->", link);
    let payload = serde_json::to_string(data)?.replace('<', "\\u003c");
    let _ = writeln!(page, "<script type=\"application/json\" id=\"data\">{payload}</script>");
    for (i, clip) in media.iter().enumerate() {
        let _ = writeln!(
            page,
            "<audio preload=\"none\" id=\"clip{i}\" src=\"data:audio/wav;base64,{clip}\"></audio>"
        );
    }
    let _ = writeln!(page, "<script>{}</script></body></html>", asset(format!("{name}.js")));
    std::fs::write(out.join(format!("{name}.html")), page)?;
    Ok(())
}

/// One sound of a case.
#[derive(Debug, Clone)]
pub struct Track {
    /// The name the page shows.
    pub label: String,
    /// What is played. Measurements read the left channel.
    pub sound: Sound,
    /// Where it came from, kept with the measurements.
    pub meta: Value,
}

impl Track {
    /// Nyquist belongs to the original recording, before rate conversion.
    fn source_rate(&self) -> f64 {
        self.meta
            .get("sample_rate")
            .or_else(|| self.meta.pointer("/read/sample_rate"))
            .and_then(Value::as_f64)
            .unwrap_or(RATE as f64)
    }

    /// A track of one channel.
    pub fn mono(label: impl Into<String>, x: Vec<f64>, meta: Value) -> Self {
        Self {
            label: label.into(),
            sound: Sound::mono(x),
            meta,
        }
    }
}

/// A part of a case that the page offers to play alone: its name, and its
/// start and end in seconds.
pub type Cue = (String, f64, f64);

/// Keep listening cues aligned to the same part of the clock. Include
/// the first 20 ms of lead-in so a blow at the onset is heard in full.
fn listening_cues(case: &Case, matched: bool, times: &[usize], start: usize) -> Vec<Cue> {
    if !matched || !case.cues.is_empty() {
        return case.cues.clone();
    }
    let origin = start as f64 / RATE as f64;
    let common = case
        .tracks
        .iter()
        .zip(times)
        .map(|(track, &at)| track.sound.left.len().saturating_sub(at))
        .min()
        .unwrap_or(0);
    [
        ("Start · 0 to 85 ms", -0.02, 0.085),
        ("Middle · 85 to 550 ms", 0.085, 0.55),
        ("Late · 550 to 1800 ms", 0.55, 1.8),
    ]
    .into_iter()
    .filter(|&(_, _, end)| sample_at(end) <= common)
    .map(|(label, begin, end)| (label.into(), origin + begin, origin + end))
    .collect()
}

/// Long table for comparing many takes. Keep a row for a band with no
/// measurement so the gap stays visible. Use the same values as the page.
fn band_rows(cases: &[Value]) -> Vec<Vec<Value>> {
    let mut rows = vec![
        vec![
            "case",
            "track",
            "sha256",
            "part",
            "from_ms",
            "to_ms",
            "low_hz",
            "high_hz",
            "level_db",
            "peak_hz",
            "above_median_db",
            "width_ms",
            "peak_ms",
            "fall_10_ms",
            "fall_20_ms",
            "share_percent",
            "spread_percent",
            "note_hz",
            "first_multiple",
            "last_multiple",
        ]
        .into_iter()
        .map(Value::from)
        .collect(),
    ];
    for case in cases {
        for track in case["tracks"].as_array().into_iter().flatten() {
            let e = &track["envelope"];
            let Some(bands) = e["bands"].as_array() else { continue };
            let source = &track["source"];
            let digest = source.get("sha256").unwrap_or(&source["read"]["sha256"]);
            for w in e["windows"].as_array().into_iter().flatten() {
                for (i, band) in bands.iter().enumerate() {
                    let r = &w["readings"][i];
                    rows.push(vec![
                        case["title"].clone(),
                        track["label"].clone(),
                        digest.clone(),
                        w["part"].clone(),
                        w["from_ms"].clone(),
                        w["to_ms"].clone(),
                        band["low_hz"].clone(),
                        band["high_hz"].clone(),
                        r["level_db"].clone(),
                        r["peak_hz"].clone(),
                        r["above_median_db"].clone(),
                        band["width_ms"].clone(),
                        band["peak_ms"].clone(),
                        band["fall_10_ms"].clone(),
                        band["fall_20_ms"].clone(),
                        r["share_percent"].clone(),
                        r["spread_percent"].clone(),
                        band["multiples"]["note_hz"].clone(),
                        band["multiples"]["first"].clone(),
                        band["multiples"]["last"].clone(),
                    ]);
                }
            }
        }
    }
    rows
}

/// One comparison on the page: one to six tracks heard and measured together.
#[derive(Debug, Clone, Default)]
pub struct Case {
    /// The heading.
    pub title: String,
    /// The section of the page.
    pub group: String,
    /// The tracks.
    pub tracks: Vec<Track>,
    /// The nominal pitch of a single held note, for the harmonic motion.
    pub hz: Option<f64>,
    /// A struck bar: its attack and body are read sooner.
    pub bar: bool,
    /// Seconds from each onset over which the tracks are matched in level and
    /// lined up. `None` keeps one linked gain and the original timing.
    pub matched: Option<f64>,
    /// Parts to play alone.
    pub cues: Vec<Cue>,
    /// A line of text under the heading.
    pub note: String,
    /// The onset of every track, in samples, when it is known. Otherwise
    /// each is found.
    pub origin: Option<usize>,
}

/// One run in a new private folder. The previews are kept out of the JSON
/// file.
pub struct Report {
    /// The run's folder.
    pub out: PathBuf,
    /// What ran: the command, the source revision, and the hashes of the
    /// tools.
    pub info: Map<String, Value>,
    /// The cases so far, as the page reads them.
    pub cases: Vec<Value>,
    /// The previews, as base64 WAV files.
    pub media: Vec<String>,
    /// The table of tracks, a header row first.
    pub rows: Vec<Vec<Value>>,
    /// The spectrum reader of this run.
    pub spectra: Spectra,
}

impl Report {
    /// A run of `command` that writes into `out`. `revision` names the
    /// source tree that was built.
    #[must_use]
    pub fn new(out: PathBuf, command: &str, revision: Value) -> Self {
        let tools: Map<String, Value> = ASSETS
            .iter()
            .map(|(name, text)| ((*name).to_owned(), json!(digest_bytes(text.as_bytes()))))
            .collect();
        let mut info = Map::new();
        info.insert("command".into(), json!(command));
        info.insert("revision".into(), revision);
        info.insert("rate".into(), json!(RATE));
        info.insert("kudelma-analysis".into(), json!(env!("CARGO_PKG_VERSION")));
        info.insert("tools".into(), Value::Object(tools));
        let mut header: Vec<Value> = [
            "case",
            "track",
            "sha256",
            "onset_frame_48k",
            "raw_peak",
            "raw_rms_dbfs",
            "gain_db",
            "gap_db",
            "level_span_db",
        ]
        .map(|name| json!(name))
        .to_vec();
        header.extend((2..7).map(|k| json!(format!("H{k}_span_db"))));
        header.extend(TEXTURE_COLUMNS.map(|name| json!(name)));
        Self {
            out,
            info,
            cases: Vec::new(),
            media: Vec::new(),
            rows: vec![header],
            spectra: Spectra::new(),
        }
    }

    /// Measures the original samples of one track. Only the listening copy
    /// gets the gain and the silence that line up a matched pair.
    fn track(
        &mut self,
        case: &Case,
        track: &Track,
        at: usize,
        gain: f64,
        origin: Option<usize>,
    ) -> Result<Value, Fault> {
        let x = track.sound.left.as_slice();
        let y = if origin.is_some() { &x[at.min(x.len())..] } else { x };
        let pad = origin.map_or(0, |start| start - at);
        let index = self.media.len();
        self.media.push(listen(&track.sound, gain, pad));
        let levels: Vec<f64> = y
            .as_chunks::<{ RATE / 100 }>()
            .0
            .iter()
            .map(|block| round_to(db(block.iter().map(|v| v * v).sum::<f64>() / block.len() as f64), 2))
            .collect();
        let mut item = Map::new();
        item.insert("label".into(), json!(track.label));
        item.insert("media".into(), json!(index));
        item.insert("playback_channels".into(), json!(track.sound.count()));
        item.insert("source".into(), track.meta.clone());
        item.insert("onset".into(), json!(at));
        item.insert("preview_pad".into(), json!(pad));
        item.insert("peak".into(), json!(largest(x)));
        item.insert("rms_dbfs".into(), json!(level(x)));
        item.insert("gain_db".into(), json!(20.0 * gain.log10()));
        item.insert("level_db".into(), json!(levels));
        if origin.is_some() {
            let (attack, body) = windows(y, case.bar);
            item.insert("attack".into(), json!(thumbnail(&self.spectra, attack)));
            item.insert("body".into(), json!(thumbnail(&self.spectra, body)));
            let rate = track.source_rate();
            item.insert(
                "envelope".into(),
                serde_json::to_value(envelope::with_pitch(&self.spectra, y, rate, case.hz))?,
            );
        }
        let felt = serde_json::to_value(texture(&self.spectra, &x[at.min(x.len())..]))?;
        item.insert("texture".into(), felt.clone());
        let mut spans = vec![None; 6];
        if let Some(hz) = case.hz.filter(|&hz| hz != 0.0) {
            let rate = track
                .meta
                .get("sample_rate")
                .and_then(Value::as_f64)
                .unwrap_or(RATE as f64);
            let moved = motion(&self.spectra, y, Some(hz), rate);
            spans = moved.spans();
            item.insert("motion".into(), serde_json::to_value(moved)?);
        }
        let mut row = vec![
            json!(case.title),
            json!(track.label),
            track.meta.get("sha256").cloned().unwrap_or(Value::Null),
            json!(at),
            item["peak"].clone(),
            item["rms_dbfs"].clone(),
            item["gain_db"].clone(),
            track.meta.pointer("/gap/mean").cloned().unwrap_or(Value::Null),
        ];
        row.extend(spans.into_iter().map(|span| json!(span)));
        row.extend(TEXTURE_COLUMNS.map(|name| felt[name].clone()));
        self.rows.push(row);
        Ok(Value::Object(item))
    }

    /// Adds a case with a preview and measurements for each track.
    ///
    /// # Errors
    ///
    /// When there are no tracks or more than six, or a sample is not a
    /// number.
    pub fn case(&mut self, case: &Case) -> Result<(), Fault> {
        if !(1..=6).contains(&case.tracks.len()) {
            return Err(Fault::new("use a text title and one to six tracks"));
        }
        if case
            .tracks
            .iter()
            .any(|t| t.sound.channels().flatten().any(|v| !v.is_finite()))
        {
            return Err(Fault::new("invalid track name or samples"));
        }
        let matched = case.matched.filter(|&m| m > 0.0);
        let channels: Vec<&[f64]> = case.tracks.iter().map(|t| t.sound.left.as_slice()).collect();
        let times: Vec<usize> = channels
            .iter()
            .map(|x| case.origin.unwrap_or_else(|| bounds(x).0))
            .collect();
        let latest = times.iter().copied().max().unwrap_or(0);
        let start = if matched.is_some() {
            sample_at(0.16).max(latest)
        } else {
            0
        };
        let peaks: Vec<f64> = case
            .tracks
            .iter()
            .map(|t| t.sound.channels().map(largest).fold(0.0, f64::max))
            .collect();
        let gains = playback_gains(&peaks, &channels, &times, matched);
        let mut data = Vec::new();
        for ((track, &at), &gain) in case.tracks.iter().zip(&times).zip(&gains) {
            data.push(self.track(case, track, at, gain, matched.map(|_| start))?);
        }
        let mut measured = json!({
            "title": case.title,
            "group": case.group,
            "note": case.note,
            "hz": case.hz,
            "match": case.matched,
            "origin": start as f64 / RATE as f64,
            "cues": listening_cues(case, matched.is_some(), &times, start),
            "tracks": data,
            "bar": case.bar,
        });
        if matched.is_some() && channels.len() > 1 {
            measured["curves"] = comparison::levels(case, &times);
        }
        self.cases.push(measured);
        Ok(())
    }

    /// Writes `report.json`, `tracks.csv`, `bands.csv`, `curves.csv`, `band-curves.csv` and `listen.html`,
    /// and gives the page's path.
    ///
    /// # Errors
    ///
    /// When there are no cases, or a file cannot be written.
    pub fn finish(&self) -> Result<PathBuf, Fault> {
        if self.cases.is_empty() {
            return Err(Fault::new("no clips to compare"));
        }
        let data = json!({ "run": self.info, "cases": self.cases });
        save(&self.out.join("report.json"), &data)?;
        csv_rows(&self.out.join("tracks.csv"), &self.rows)?;
        csv_rows(&self.out.join("bands.csv"), &band_rows(&self.cases))?;
        comparison::write(&self.out.join("curves.csv"), &self.cases)?;
        band_curves::write(&self.out.join("band-curves.csv"), &self.cases)?;
        let link = if self.out.join("map.html").is_file() {
            "<a href=\"map.html\">Explore all settings on the sound map</a>"
        } else {
            ""
        };
        write_player(&self.out, "listen", &data, &self.media, link)?;
        Ok(self.out.join("listen.html"))
    }
}

#[cfg(test)]
mod tests;
