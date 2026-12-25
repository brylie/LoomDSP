//! `kudelma review tour`: every acoustic instrument played from MIDI through
//! the real engine, and every library patch that holds one.

mod motion;
mod reference;

use super::super::Result;
use super::shortcuts;
use kudelma_analysis::review::Fault;
use kudelma_analysis::review::notebook::csv_rows;
use kudelma_analysis::review::notebook::{Case, Cue, Report, Track, save};
use kudelma_analysis::review::read::{Sound, digest, read_audio, write_sound};
use kudelma_analysis::review::references;
use kudelma_analysis::review::signals::{RATE, bounds, frame, largest, level, minimum};
use kudelma_analysis::review::texture::{centroid, flatness};
use kudelma_core::{EngineConfig, MidiEvent, OutputSafety, offline};
use kudelma_host_desktop::opening::ReadPatch;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The module of struck bars and tines.
pub const BARS: &str = "bars";
/// The module of bells and bowls.
pub const BELLS: &str = "bells";
/// The module of one bowed string instrument.
pub const BOW: &str = "bowed-string";
/// The module of a section of them.
pub const SECTION: &str = "string-section";

/// Each bowed instrument and the MIDI key its phrase starts on.
pub const STRINGS: [(&str, u16); 6] = [
    ("Violin", 67),
    ("Viola", 60),
    ("Cello", 48),
    ("Double bass", 36),
    ("Viola da gamba", 50),
    ("Erhu", 67),
];

/// Each struck bar or bell and the MIDI key its phrase starts on.
const BAR_VOICES: [(&str, u16); 6] = [
    ("Marimba", 60),
    ("Xylophone", 72),
    ("Vibraphone", 65),
    ("Glockenspiel", 84),
    ("Celesta", 72),
    ("Kalimba", 67),
];

/// The key each bar is struck on for the ringing test.
const BAR_KEYS: [u16; 6] = [60, 72, 60, 79, 72, 67];

/// The instruments of Bells and their home keys.
const BELL_VOICES: [(&str, u16); 2] = [("Tubular bells", 60), ("Singing bowl", 55)];

/// The key each bell is struck on for the ringing test.
const BELL_KEYS: [u16; 2] = [60, 55];

/// One note of the dynamics test, measured.
#[derive(Debug, Clone, Copy)]
struct Step {
    /// The largest sample of the note.
    peak: f64,
    /// The level of its first 300 ms, in dBFS.
    level: f64,
    /// The brightness of its first 300 ms, in hertz.
    brightness: Option<f64>,
    /// How like noise its first 300 ms are, in decibels.
    flatness: Option<f64>,
    /// The brightness of its first 30 ms, where a harder blow shows first.
    attack: Option<f64>,
    /// How much louder the same 300 ms are where the note follows the
    /// softer notes in one take, in decibels. A voice that carries something
    /// from one note to the next shows it here.
    carried: f64,
}

/// What the modulation wheel moves in the wheel test: speed, weight, and
/// position together.
pub const WHEEL: [(&str, f64); 3] = [("speed", 0.12), ("weight", 0.1), ("position", -0.1)];

/// A note that differs by more than this from the same note from rest, in
/// decibels, is named under its case.
const CARRIED: f64 = 3.0;

/// The change in sequence that is furthest from zero, with its sign: a
/// voice can be quieter after another note, or louder.
fn furthest_from_rest(steps: &[Step]) -> f64 {
    steps
        .iter()
        .map(|step| step.carried)
        .fold(0.0, |most: f64, next| if next.abs() > most.abs() { next } else { most })
}

/// The velocities of the dynamics test, soft to hard.
const LADDER: [u16; 6] = [20, 40, 60, 80, 100, 127];

/// One MIDI event on channel one: a note as `[ms, key, velocity, length in
/// ms]`, or a control change as `[ms, controller, value]`.
pub type Event = Vec<u16>;

/// Every module of the tour with its instruments and their home keys.
pub fn families() -> Vec<(&'static str, Vec<(&'static str, u16)>)> {
    let at_60 = |names: &[&'static str]| names.iter().map(|&n| (n, 60)).collect::<Vec<_>>();
    vec![
        (BARS, BAR_VOICES.to_vec()),
        (BELLS, BELL_VOICES.to_vec()),
        (
            "plucked-string",
            vec![
                ("Nylon guitar", 55),
                ("Steel guitar", 55),
                ("Harp", 60),
                ("Lute", 60),
                ("Koto", 60),
                ("Kora", 62),
            ],
        ),
        (
            "drum",
            at_60(&["Timpani", "Tom", "Bass drum", "Snare drum", "Frame drum", "Hand drum"]),
        ),
        ("shaker", at_60(&["Maracas", "Shaker", "Tambourine", "Sleigh bells"])),
        (BOW, STRINGS.to_vec()),
        (SECTION, STRINGS.to_vec()),
    ]
}

/// The phrase every instrument plays: soft, loud, loud again, a fifth up,
/// then home. A bowed instrument holds the last note.
pub fn phrase(key: u16, bowed: bool) -> Vec<Event> {
    vec![
        vec![100, key, 45, 190],
        vec![700, key, 115, 190],
        vec![1300, key, 115, 190],
        vec![1900, key + 7, 85, 320],
        vec![2500, key, 110, if bowed { 4000 } else { 420 }],
    ]
}

/// An instrument's name as part of a file name.
pub fn slug(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}

/// How one voice is played.
pub struct Play {
    /// The instrument's settings, with its name left out.
    pub params: Value,
    /// The output port that is recorded.
    pub port: &'static str,
    /// The controls the modulation wheel moves, each with its depth as a
    /// share of the control's range.
    pub wheel: Vec<(&'static str, f64)>,
    /// How the MIDI note module treats a second key.
    pub mode: &'static str,
    /// The output safety stage is off, so the engine's own numbers are read.
    pub off: bool,
    /// Pitch wheel position before the first note, for comparisons
    /// with a recording. The centre is zero.
    pub bend: i16,
}

impl Default for Play {
    fn default() -> Self {
        Self {
            params: json!({}),
            port: "out",
            wheel: Vec::new(),
            mode: "Legato",
            off: false,
            bend: 0,
        }
    }
}

/// A patch of one voice, played by MIDI. Drums and shakers get no pitch.
fn patch(family: &str, name: &str, play: &Play) -> String {
    let mut ports = vec!["gate", "velocity"];
    if !["drum", "shaker"].contains(&family) {
        ports.push("pitch");
    }
    let cables: Vec<String> = ports
        .iter()
        .map(|p| format!("PatchCable(from: (1,\"{p}\"), to: (2,\"{p}\"))"))
        .collect();
    let mut controls = Map::new();
    controls.insert("instrument".into(), json!(name));
    if let Value::Object(params) = &play.params {
        controls.extend(params.clone());
    }
    let (mut modulator, mut modulation) = (String::new(), String::new());
    if !play.wheel.is_empty() {
        modulator = "PatchModule(id: 4, kind: \"core.io.midi-controller@1\"),".to_owned();
        let links: Vec<String> = play
            .wheel
            .iter()
            .map(|(p, v)| format!("PatchModulation(source: (4,\"out\"), target: (2,\"{p}\"), depth: {v})"))
            .collect();
        modulation = format!("modulation: [{}],", links.join(","));
    }
    format!(
        "Patch(version: 1, modules:[
        PatchModule(id: 1, kind: \"core.io.midi-note@1\",params: {{\"mode\":\"{mode}\"}}),
        PatchModule(id: 2, kind: \"core.acoustic.{family}@1\", params: {controls}),
        PatchModule(id: 3, kind: \"core.io.audio-out@1\"),{modulator}
        PatchModule(id: 5, kind: \"core.clock.transport@1\")],
        cables: [{cables},PatchCable(from: (2,\"{port}\"), to: (3,\"in\"))],{modulation})",
        mode = play.mode,
        controls = Value::Object(controls),
        cables = cables.join(","),
        port = play.port,
    )
}

/// The events as the engine takes them, in order of time.
fn schedule(events: &[Event]) -> Result<Vec<(usize, MidiEvent)>> {
    let mut result = Vec::new();
    for event in events {
        let [time, key, value, rest @ ..] = event.as_slice() else {
            return Err("missing event fields".into());
        };
        let at = usize::from(*time) * RATE / 1000;
        let (key, value) = (u8::try_from(*key)?, u8::try_from(*value)?);
        if key > 127 || value > 127 {
            return Err("invalid MIDI data".into());
        }
        match rest {
            [] => result.push((at, MidiEvent::control_change(0, 0, key, value))),
            [length] => {
                result.push((at, MidiEvent::note_on(0, 0, key, value)));
                result.push((at + usize::from(*length) * RATE / 1000, MidiEvent::note_off(0, 0, key)));
            }
            _ => return Err("unexpected event fields".into()),
        }
    }
    result.sort_by_key(|event| event.0);
    Ok(result)
}

/// Plays the patch at `path` for `ms` milliseconds at 48 kHz, with no audio
/// device and no clock, and gives the left output.
fn render(path: &Path, ms: usize, play: &Play, events: &[Event]) -> Result<Vec<f64>> {
    // The dry tests ask for the safety a player hears through a device, so
    // a voice is judged as it is played. This is the opt-in that rule 13 of
    // the output safety spec allows an offline render. Passes that measure
    // the raw output give `off`.
    let config = EngineConfig {
        output_safety: if play.off {
            OutputSafety::Off
        } else {
            OutputSafety::LowLatency
        },
        ..EngineConfig::with_sample_rate(RATE as f32)
    };
    let mut events = schedule(events)?;
    if play.bend != 0 {
        events.insert(0, (0, MidiEvent::pitch_bend(0, 0, play.bend)));
    }
    let registry = kudelma_modules::registry();
    let opening = ReadPatch::file(path, None)?
        .look_now()
        .open_now(&registry, RATE as f32)
        .map_err(|error| error.line("tour"))?;
    let (mut loaded, _) = opening.prepare(registry, config)?;
    if !loaded.notes.is_empty() {
        return Err(format!("unexpected patch warnings: {:?}", loaded.notes).into());
    }
    loaded.parts.controller.build_levels_now()?;
    let frames = ms * RATE / 1000;
    let mut out = Vec::with_capacity(frames);
    let (mut left, mut right) = ([0.0; 256], [0.0; 256]);
    for (time, length) in offline::blocks(frames, left.len()) {
        let dropped = offline::play_block(
            &mut loaded.parts,
            &events,
            time,
            &mut left[..length],
            &mut right[..length],
        );
        if dropped != 0 {
            return Err("offline event dropped".into());
        }
        out.extend(left[..length].iter().map(|&v| f64::from(v)));
    }
    Ok(out)
}

/// The first letter in upper case and the rest in lower case, with each `-`
/// as a space.
pub fn heading(stem: &str) -> String {
    let text = stem.replace('-', " ").to_lowercase();
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// One tour: the report it fills, and the sounds it keeps for a later tour
/// to be heard against.
pub struct Tour<'a> {
    /// The page being written.
    pub report: &'a mut Report,
    /// Where each sound of this tour is kept.
    pub folder: PathBuf,
    /// What made each kept sound, by its key.
    pub index: Map<String, Value>,
    /// The folder of the earlier tour, and its index.
    against: Option<(PathBuf, Value)>,
}

impl<'a> Tour<'a> {
    /// A tour that writes into the report's folder. `against` is the folder
    /// of an earlier tour.
    pub fn new(report: &'a mut Report, against: Option<&Path>) -> Result<Self> {
        let folder = report.out.join("audio");
        std::fs::create_dir(&folder)?;
        let against = match against {
            Some(prior) => {
                let index: Value = serde_json::from_str(&std::fs::read_to_string(prior.join("tour.json"))?)?;
                report.info.insert("against".into(), index["revision"].clone());
                Some((prior.to_path_buf(), index))
            }
            None => None,
        };
        Ok(Self {
            report,
            folder,
            index: Map::new(),
            against,
        })
    }

    /// Plays one voice, and gives its sound and what made it.
    pub fn play(
        &mut self,
        family: &str,
        name: &str,
        events: &[Event],
        ms: usize,
        play: &Play,
    ) -> Result<(Vec<f64>, Value)> {
        let text = patch(family, name, play);
        let file = self.report.out.join("voice.ron");
        std::fs::write(&file, &text)?;
        let x = render(&file, ms, play, events)?;
        if x.iter().any(|v| !v.is_finite()) {
            return Err(format!("invalid output from {name}").into());
        }
        let safety = if play.off { "off" } else { "default" };
        let mut meta = json!({ "events": events, "patch": text, "safety": safety });
        if play.bend != 0 {
            meta["initial_pitch_bend"] = json!(play.bend);
        }
        Ok((x, meta))
    }

    /// Adds a line to the page's heading that says what this run left out
    /// or found.
    pub fn remark(&mut self, text: String) {
        if let Value::Array(notes) = self.report.info.entry("skipped").or_insert_with(|| json!([])) {
            notes.push(json!(text));
        }
    }

    /// Keeps a sound in the tour's folder, and notes its file and its hash.
    pub fn store(&mut self, key: &str, sound: &Sound, meta: &mut Value) -> Result<()> {
        let path = self.folder.join(format!("{key}.wav"));
        write_sound(&path, sound)?;
        meta["file"] = json!(format!("{key}.wav"));
        meta["sha256"] = json!(digest(&path)?);
        self.index.insert(key.to_owned(), meta.clone());
        Ok(())
    }

    /// Keeps a sound and adds its case, with the same sound of the earlier
    /// tour when there is one.
    pub fn add(&mut self, key: &str, sound: Sound, mut meta: Value, mut case: Case) -> Result<()> {
        self.store(key, &sound, &mut meta)?;
        let mut tracks = vec![Track {
            label: "Current".into(),
            sound,
            meta: meta.clone(),
        }];
        if let Some((folder, index)) = &self.against
            && let Some(prior) = index["tracks"].get(key)
        {
            let (old, info) = read_audio(&folder.join("audio").join(format!("{key}.wav")), false, true)?;
            if prior["sha256"] != json!(info.sha256) {
                return Err(Fault::new(format!("prior audio hash mismatch for {key}")).into());
            }
            tracks.push(Track {
                label: "Previous".into(),
                sound: old,
                meta: prior.clone(),
            });
            if prior.get("patch") != meta.get("patch") || prior.get("events") != meta.get("events") {
                case.note.push_str(" Inputs changed between runs.");
            }
        }
        case.tracks = tracks;
        Ok(self.report.case(&case)?)
    }

    /// The phrase on every instrument, dry. A bowed instrument is also
    /// played with an endless bow, to hear its second stroke against.
    fn dry(&mut self) -> Result<()> {
        for (family, voices) in families() {
            let bowed = family == BOW || family == SECTION;
            for (name, key) in voices {
                let events = phrase(key, bowed);
                let ms = if bowed { 7500 } else { 4800 };
                let (x, mut meta) = self.play(family, name, &events, ms, &Play::default())?;
                let title = format!("{name}{}", if family == SECTION { " section" } else { "" });
                let key_name = format!("{family}-{}", slug(name));
                let cues: Vec<Cue> = vec![
                    ("Second stroke".into(), 0.58, 1.14),
                    ("Repeat and fifth".into(), 1.20, 2.4),
                    ("Hold and release".into(), 2.4, ms as f64 / 1000.0),
                ];
                if bowed {
                    meta["second_minimum"] = json!(minimum(&x, 0.76, 0.89)?);
                }
                if family == BOW {
                    let turn = Play {
                        port: "turn",
                        off: true,
                        ..Play::default()
                    };
                    let (turns, _) = self.play(family, name, &events, ms, &turn)?;
                    meta["turn_frames"] = json!(
                        turns
                            .iter()
                            .enumerate()
                            .filter(|(_, v)| **v > 0.5)
                            .map(|(i, _)| i)
                            .collect::<Vec<_>>()
                    );
                    let endless = Play {
                        params: json!({ "bow_length": "Endless" }),
                        ..Play::default()
                    };
                    let (y, mut control) = self.play(family, name, &events, ms, &endless)?;
                    control["second_minimum"] = json!(minimum(&y, 0.76, 0.89)?);
                    self.store(&format!("{key_name}-endless"), &Sound::mono(y.clone()), &mut control)?;
                    self.report.case(&Case {
                        title: name.to_owned(),
                        group: "Second stroke".into(),
                        tracks: vec![
                            Track::mono("Default", x.clone(), meta.clone()),
                            Track::mono("Endless", y, control),
                        ],
                        cues: cues.clone(),
                        note: "Keep the quiet first stroke. Inspect turn_frames and second_minimum below.".into(),
                        ..Case::default()
                    })?;
                }
                let case = Case {
                    title,
                    group: format!("Dry · {family}"),
                    cues,
                    note: format!("Home MIDI {key}. Soft, loud, repeated, fifth, home. Drums and shakers omit Pitch."),
                    ..Case::default()
                };
                self.add(&key_name, Sound::mono(x), meta, case)?;
            }
        }
        Ok(())
    }

    /// What the playing controls do: a long bow that turns, the modulation
    /// wheel, and a second key while the first is held.
    fn controls(&mut self) -> Result<()> {
        let events = vec![vec![100, 60, 110, 8000]];
        let turning = Play {
            port: "turn",
            off: true,
            params: json!({ "bow_length": "Turns" }),
            ..Play::default()
        };
        let (turns, _) = self.play(BOW, "Viola", &events, 9000, &turning)?;
        let times: Vec<usize> = turns
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0.5)
            .map(|(i, _)| i)
            .collect();
        let seconds = |f: usize| f as f64 / RATE as f64;
        let mut tracks = Vec::new();
        for setting in ["Turns", "Endless"] {
            let play = Play {
                params: json!({ "bow_length": setting }),
                ..Play::default()
            };
            let (x, mut meta) = self.play(BOW, "Viola", &events, 9000, &play)?;
            let mut around = Vec::new();
            for &f in times.iter().filter(|&&f| seconds(f) > 0.1 && seconds(f) < 8.1) {
                let (a, b) = (seconds(f) - 0.1, seconds(f) + 0.1);
                let quiet = minimum(&x, a, b)?;
                let step = frame(&x, a, b)
                    .windows(2)
                    .map(|w| (w[1] - w[0]).abs())
                    .fold(0.0, f64::max);
                around.push(json!({ "frame": f, "centre_ms": quiet.centre_ms, "level_dbfs": quiet.level_dbfs, "largest_step": step }));
            }
            meta["around_finite_turns"] = json!(around);
            self.store(&format!("hold-{setting}"), &Sound::mono(x.clone()), &mut meta)?;
            tracks.push(Track::mono(setting, x, meta));
        }
        let cues = times
            .iter()
            .enumerate()
            .map(|(j, &f)| {
                (
                    format!("Turn {}", j + 1),
                    (seconds(f) - 0.5).max(0.0),
                    (seconds(f) + 0.6).min(9.0),
                )
            })
            .collect();
        self.report.case(&Case {
            title: "Viola · one gate".into(),
            group: "Performance".into(),
            tracks,
            cues,
            note: "Turn times from a separate pass with safety off. Compare the same 200 ms windows.".into(),
            ..Case::default()
        })?;
        for family in [BOW, SECTION] {
            let mut tracks = Vec::new();
            for dynamic in [false, true] {
                let mut notes: Vec<Event> = vec![vec![100, 60, 92, 1780]];
                if dynamic {
                    notes.extend((250..1860).step_by(20).map(|t: u16| {
                        let value = 115.0 * (1.0 - f64::from(1050_i32 - i32::from(t)).abs() / 800.0);
                        vec![t, 1, value.round_ties_even() as u16]
                    }));
                }
                let play = Play {
                    params: json!({ "bow_length": "Endless", "speed": 0.145 }),
                    wheel: WHEEL.to_vec(),
                    ..Play::default()
                };
                let (x, mut meta) = self.play(family, "Viola", &notes, 2300, &play)?;
                let tag = if dynamic { "True" } else { "False" };
                self.store(&format!("{family}-wheel-{tag}"), &Sound::mono(x.clone()), &mut meta)?;
                tracks.push(Track::mono(if dynamic { "Wheel" } else { "Flat" }, x, meta));
            }
            self.report.case(&Case {
                title: format!("CC1 · {family}"),
                group: "Performance".into(),
                tracks,
                note: "Modulate speed, weight and position together.".into(),
                ..Case::default()
            })?;
        }
        for (family, name) in [(BARS, "Marimba"), ("plucked-string", "Nylon guitar")] {
            let mut tracks = Vec::new();
            for mode in ["Legato", "Retrigger"] {
                let notes = vec![vec![100, 60, 80, 600], vec![500, 67, 118, 800]];
                let (x, mut meta) = self.play(
                    family,
                    name,
                    &notes,
                    2100,
                    &Play {
                        mode,
                        ..Play::default()
                    },
                )?;
                self.store(
                    &format!("{}-{mode}", name.replace(' ', "-")),
                    &Sound::mono(x.clone()),
                    &mut meta,
                )?;
                tracks.push(Track::mono(mode, x, meta));
            }
            self.report.case(&Case {
                title: format!("{name} · overlapping keys"),
                group: "Performance".into(),
                tracks,
                note: "Does the pitch change make a fresh attack?".into(),
                ..Case::default()
            })?;
        }
        Ok(())
    }

    /// Whether a bar that rings keeps ringing when a second is struck: one
    /// voice that plays both, against the sum of two that play one each.
    fn bars(&mut self) -> Result<()> {
        let ring = || Play {
            off: true,
            params: json!({ "let_ring": "On" }),
            ..Play::default()
        };
        let bars = BAR_VOICES.iter().zip(BAR_KEYS).map(|(voice, key)| (BARS, voice, key));
        let bells = BELL_VOICES
            .iter()
            .zip(BELL_KEYS)
            .map(|(voice, key)| (BELLS, voice, key));
        for (family, (name, _), key) in bars.chain(bells) {
            let first: Event = vec![100, key, 115, 190];
            let (a, mut first_meta) = self.play(family, name, std::slice::from_ref(&first), 2500, &ring())?;
            let name_slug = slug(name);
            self.store(&format!("{name_slug}-first"), &Sound::mono(a.clone()), &mut first_meta)?;
            for step in [0, 7, 12] {
                let second: Event = vec![700, key + step, 85, 320];
                let (b, mut second_meta) = self.play(family, name, std::slice::from_ref(&second), 2500, &ring())?;
                let (pair, mut meta) = self.play(family, name, &[first.clone(), second], 2500, &ring())?;
                let label = format!("{name_slug}-{step}");
                self.store(&format!("{label}-second"), &Sound::mono(b.clone()), &mut second_meta)?;
                let left: Vec<f64> = pair.iter().zip(&b).map(|(p, b)| p - b).collect();
                let (alone, residual) = (level(frame(&a, 0.72, 0.92)), level(frame(&left, 0.72, 0.92)));
                meta["first_dbfs"] = json!(alone);
                meta["residual_dbfs"] = json!(residual);
                self.store(&format!("{label}-pair"), &Sound::mono(pair.clone()), &mut meta)?;
                let sum: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a + b).collect();
                self.report.case(&Case {
                    title: format!("{name} · +{step}"),
                    group: "Ringing".into(),
                    tracks: vec![
                        Track::mono("One voice", pair, meta),
                        Track::mono("Two independent", sum, json!({ "sum": [first_meta["file"], second_meta["file"]] })),
                    ],
                    cues: vec![("Second hit".into(), 0.55, 1.55)],
                    note: format!(
                        "Let ring On. First alone {alone:.1} dBFS. Pair minus second {residual:.1} dBFS at 720–920 ms. Same-bar sums are only a control."
                    ),
                    ..Case::default()
                })?;
            }
        }
        Ok(())
    }

    /// The measures of a note that starts 100 ms into `x`: its first 300 ms
    /// from its onset.
    fn step(&self, x: &[f64]) -> Step {
        let note = frame(x, 0.1, 1.0);
        let heard = frame(&note[bounds(note).0..], 0.0, 0.3);
        let power = self.report.spectra.power(heard);
        Step {
            peak: largest(note),
            level: level(heard),
            brightness: centroid(&power),
            flatness: flatness(&power),
            attack: centroid(&self.report.spectra.power(frame(heard, 0.0, 0.03))),
            carried: 0.0,
        }
    }

    /// One note of `name` at each velocity of the ladder, and the first
    /// 300 ms of each from its onset: level, brightness, and how like noise
    /// it is.
    ///
    /// The sound that is kept holds the six notes a second apart. Each step
    /// is measured on a render of its own, from rest, so that the ladder
    /// shows velocity alone. The level of each note inside the take is kept
    /// too: where it differs, the voice carries something between notes.
    fn ladder(&mut self, family: &str, name: &str, key: u16) -> Result<(Vec<f64>, Value, Vec<Step>)> {
        let held = if family == BOW || family == SECTION { 600 } else { 190 };
        let events: Vec<Event> = LADDER
            .iter()
            .zip(0..)
            .map(|(&v, i)| vec![100 + 1000 * i, key, v, held])
            .collect();
        let (x, meta) = self.play(family, name, &events, 1000 * LADDER.len(), &Play::default())?;
        let mut steps = Vec::new();
        for (velocity, second) in LADDER.into_iter().zip(0_u8..) {
            let (alone, _) = self.play(family, name, &[vec![100, key, velocity, held]], 1000, &Play::default())?;
            // The same window by the clock in both, from the key going
            // down, so that a tail under the note cannot move its onset.
            let start = f64::from(second) + 0.1;
            steps.push(Step {
                carried: level(frame(&x, start, start + 0.3)) - level(frame(&alone, 0.1, 0.4)),
                ..self.step(&alone)
            });
        }
        Ok((x, meta, steps))
    }

    /// How every instrument answers the hand: one note at six velocities,
    /// with the level, the brightness, and the share of noise of each.
    /// Writes `dynamics.csv`.
    fn dynamics(&mut self) -> Result<()> {
        let names = [
            "family",
            "instrument",
            "velocity",
            "peak",
            "level_dbfs",
            "brightness_hz",
            "flatness_db",
            "attack_brightness_hz",
            "in_sequence_change_db",
        ];
        let mut table: Vec<Vec<Value>> = vec![names.map(|n| json!(n)).to_vec()];
        for (family, voices) in families() {
            for (name, key) in voices {
                let (x, meta, steps) = self.ladder(family, name, key)?;
                for (velocity, step) in LADDER.iter().zip(&steps) {
                    table.push(vec![
                        json!(family),
                        json!(name),
                        json!(velocity),
                        json!(step.peak),
                        json!(step.level),
                        json!(step.brightness),
                        json!(step.flatness),
                        json!(step.attack),
                        json!(step.carried),
                    ]);
                }
                let carried = furthest_from_rest(&steps);
                let (soft, hard) = (steps[0], steps[steps.len() - 1]);
                let octaves = match (soft.brightness, hard.brightness) {
                    (Some(a), Some(b)) => format!("{:+.2} octaves", (b / a).log2()),
                    _ => "not measured".to_owned(),
                };
                let case = Case {
                    title: format!("{name}{}", if family == SECTION { " section" } else { "" }),
                    group: format!("Dynamics · {family}"),
                    cues: LADDER
                        .iter()
                        .zip(0..)
                        .map(|(v, i)| (format!("Velocity {v}"), f64::from(i), f64::from(i) + 1.0))
                        .collect(),
                    note: format!(
                        "One note at velocities 20 to 127. From the softest to the hardest, each from rest: level {:+.1} dB, brightness {octaves}.{} Each step is in dynamics.csv.",
                        hard.level - soft.level,
                        if carried.abs() > CARRIED {
                            format!(
                                " In this take, where each note follows the last, one note is {:.1} dB {} than from rest.",
                                carried.abs(),
                                if carried < 0.0 { "quieter" } else { "louder" }
                            )
                        } else {
                            String::new()
                        }
                    ),
                    ..Case::default()
                };
                self.add(&format!("{family}-{}-dynamics", slug(name)), Sound::mono(x), meta, case)?;
            }
        }
        csv_rows(&self.report.out.join("dynamics.csv"), &table)?;
        Ok(())
    }

    /// Every patch in `folder` that holds an acoustic instrument, as it plays
    /// by itself.
    fn library(&mut self, folder: &Path) -> Result<()> {
        let mut patches: Vec<PathBuf> = std::fs::read_dir(folder)
            .map_err(|e| format!("{}: {e}. Run from the repository, or give --library", folder.display()))?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<std::io::Result<Vec<_>>>()?
            .into_iter()
            .filter(|path| path.extension().is_some_and(|e| e == "ron"))
            .collect();
        patches.sort();
        for patch_file in patches {
            if !std::fs::read_to_string(&patch_file)?.contains("core.acoustic.") {
                continue;
            }
            let key = patch_file
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let seconds: u16 = if key.starts_with("six-") || key.starts_with("eight-") {
                22
            } else if key == "pocket-orchestra" {
                13
            } else {
                9
            };
            let (sound, hash, patch) = shortcuts::mix(&self.report.out, &patch_file, seconds)?;
            let meta = json!({
                "patch": patch,
                "render_sha256": hash,
                "seconds": seconds,
                "channels": sound.count(),
            });
            shortcuts::alternative(self.report, &patch_file, &sound, &meta)?;
            let case = Case {
                title: heading(&key),
                group: "Library".into(),
                cues: vec![("Opening".into(), 0.0, 4.8)],
                note: "Library render. Stereo playback, left-channel measurements.".into(),
                ..Case::default()
            };
            self.add(&format!("mix-{key}"), sound, meta, case)?;
        }
        Ok(())
    }
}

/// Runs the whole tour into `report`, and writes `tour.json` for a later
/// tour to be heard against.
pub fn run(report: &mut Report, against: Option<&Path>, library: &[PathBuf], recordings: Option<&Path>) -> Result<()> {
    if let Ok(binary) = std::env::current_exe() {
        report.info.insert("kudelma".into(), json!(digest(&binary)?));
    }
    let mut tour = Tour::new(report, against)?;
    tour.dry()?;
    shortcuts::journeys(&mut tour)?;
    tour.controls()?;
    tour.bars()?;
    tour.dynamics()?;
    tour.settings()?;
    let mut references = references::recordings();
    references.extend(references::vcsl_recordings());
    references.extend(references::string_recordings());
    tour.recordings(recordings, &references)?;
    for folder in library {
        tour.library(folder)?;
    }
    let index = std::mem::take(&mut tour.index);
    // A stable sort: the first-listen reels go first, the rest keep their order.
    report.cases.sort_by_key(|case| case["group"] != "First listen");
    save(
        &report.out.join("tour.json"),
        &json!({ "revision": report.info["revision"], "tracks": index }),
    )?;
    std::fs::remove_file(report.out.join("voice.ron"))?;
    Ok(())
}

#[cfg(test)]
mod tests;
