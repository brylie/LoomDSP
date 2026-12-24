//! Scenes: instruments, their settings, an LFO, a random source, and notes, as
//! a small text file that the page and the command both read
//! (`docs/design/instrument-lab.md`, The command).

use crate::instrument::{Control, Entry, Scale, catalogue, find};
use crate::player::{HIGHEST, LOWEST, MOST_VOICES};
use serde::Serialize;

/// The longest scene, in seconds.
pub const LONGEST: f64 = 600.0;

/// How long a voice rings on after its note before another note may take it,
/// in seconds.
const RINGS_ON: f64 = 1.0;

/// A slow wave, or a random value that steps, that moves one control.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Lfo {
    /// The control's place in the instrument's list.
    pub control: usize,
    /// Cycles or steps a second.
    pub hz: f32,
    /// How far it moves to each side, as a share of the control's range.
    pub depth: f32,
}

/// One note.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Note {
    /// When it starts, in seconds.
    pub start: f64,
    /// How long it is held, in seconds.
    pub length: f64,
    /// Its pitch, in hertz.
    pub hz: f32,
    /// How hard it is played, from 0 to 1.
    pub velocity: f32,
}

/// What to play.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Scene {
    /// The instrument's place in the catalogue.
    pub instrument: usize,
    /// How long the scene is, in seconds.
    pub seconds: f64,
    /// Every control's value.
    pub controls: Vec<f32>,
    /// The LFO, if one moves a control.
    pub lfo: Option<Lfo>,
    /// The random source, if one moves a control.
    pub random: Option<Lfo>,
    /// How loud the instrument is, in decibels.
    pub level: f32,
    /// The notes, in the file's order.
    pub notes: Vec<Note>,
    /// The other instruments that play with this one, as scenes with no others
    /// of their own.
    pub others: Vec<Self>,
}

/// Why a scene file cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneError {
    /// The line, counted from 1, or 0 for the whole file.
    pub line: usize,
    /// What is wrong.
    pub problem: String,
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.problem)
        } else {
            write!(f, "line {}: {}", self.line, self.problem)
        }
    }
}

impl std::error::Error for SceneError {}

/// `text` as `N` numbers parted by spaces.
fn numbers<const N: usize>(text: &str, what: &str) -> Result<[f64; N], String> {
    let found: Vec<f64> = text
        .split_whitespace()
        .map(|word| word.parse().ok().filter(|x: &f64| x.is_finite()))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{what}, not \"{text}\""))?;
    found.try_into().map_err(|_| format!("{what}, not \"{text}\""))
}

/// The value `text` names for `control`: a choice's name, or a number in
/// range.
fn value(control: &Control, text: &str) -> Result<f32, String> {
    if let Scale::Choice(choices) = control.scale {
        return choices
            .iter()
            .position(|choice| choice.eq_ignore_ascii_case(text))
            .map(|i| i as f32)
            .ok_or_else(|| format!("\"{}\" is one of {}, not \"{text}\"", control.id, choices.join(", ")));
    }
    let [number] = numbers::<1>(text, &format!("\"{}\" is a number", control.id))?;
    let number = number as f32;
    if number < control.min || number > control.max {
        return Err(format!(
            "\"{}\" goes from {} to {} {}, not {number}",
            control.id, control.min, control.max, control.unit
        ));
    }
    Ok(number)
}

/// The place of control `id` of `entry`.
fn control_index(entry: &Entry, id: &str) -> Result<usize, String> {
    entry
        .controls
        .iter()
        .position(|control| control.id == id)
        .ok_or_else(|| {
            let known: Vec<&str> = entry.controls.iter().map(|control| control.id).collect();
            format!("{} has no \"{id}\". It has {}", entry.id, known.join(", "))
        })
}

impl Scene {
    /// Instrument number `instrument` at its default settings, with one note
    /// at `hz`, held for `length` of `seconds`.
    #[must_use]
    pub fn of_one_note(instrument: usize, hz: f32, length: f64, seconds: f64) -> Self {
        Self {
            instrument,
            seconds,
            controls: catalogue()[instrument]
                .controls
                .iter()
                .map(|control| control.default)
                .collect(),
            lfo: None,
            random: None,
            level: 0.0,
            notes: vec![Note {
                start: 0.0,
                length,
                hz,
                velocity: 1.0,
            }],
            others: Vec::new(),
        }
    }

    /// Reads a scene file.
    ///
    /// Each line that names an instrument after the first starts the part of
    /// another one. The scene is as long as its longest part.
    ///
    /// # Errors
    ///
    /// When a line is not `name = value`, or names something the lab does not
    /// know, or a value is out of range.
    pub fn parse(text: &str) -> Result<Self, SceneError> {
        let mut lines = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, value) = line.split_once('=').ok_or_else(|| SceneError {
                line: i + 1,
                problem: "a line is a name, \"=\", and a value".into(),
            })?;
            lines.push((i + 1, name.trim(), value.trim()));
        }
        let mut starts: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].1 == "instrument").collect();
        // What stands before the first instrument belongs to it.
        if let Some(first) = starts.first_mut() {
            *first = 0;
        }
        let ends = starts.iter().copied().skip(1).chain([lines.len()]);
        let mut parts = starts
            .iter()
            .zip(ends)
            .map(|(&start, end)| Self::part(&lines[start..end]))
            .collect::<Result<Vec<_>, _>>()?;
        if parts.is_empty() {
            return Self::part(&lines);
        }
        let mut scene = parts.remove(0);
        scene.seconds = parts.iter().fold(scene.seconds, |most, part| most.max(part.seconds));
        scene.others = parts;
        Ok(scene)
    }

    /// Reads the lines of one instrument.
    fn part(lines: &[(usize, &str, &str)]) -> Result<Self, SceneError> {
        // The instrument comes first, as it says which names the rest may use.
        let (line, id) = lines
            .iter()
            .find(|(_, name, _)| *name == "instrument")
            .map(|&(line, _, id)| (line, id))
            .ok_or_else(|| SceneError {
                line: 0,
                problem: "the scene names no instrument".into(),
            })?;
        let instrument = find(id).ok_or_else(|| {
            let known: Vec<&str> = catalogue().iter().map(|entry| entry.id).collect();
            SceneError {
                line,
                problem: format!("the lab has no \"{id}\". It has {}", known.join(", ")),
            }
        })?;
        let mut scene = Self {
            notes: Vec::new(),
            ..Self::of_one_note(instrument, 220.0, 0.0, 4.0)
        };
        for &(line, name, value) in lines {
            scene
                .read_line(name, value)
                .map_err(|problem| SceneError { line, problem })?;
        }
        if scene.voices().iter().any(|&voice| voice >= MOST_VOICES) {
            return Err(SceneError {
                line: 0,
                problem: format!("more than {MOST_VOICES} notes of one instrument sound at once"),
            });
        }
        Ok(scene)
    }

    /// Takes one line into the scene.
    fn read_line(&mut self, name: &str, text: &str) -> Result<(), String> {
        let entry = &catalogue()[self.instrument];
        match name {
            "instrument" => {}
            "seconds" => {
                let [seconds] = numbers::<1>(text, "\"seconds\" is a number")?;
                if !(0.0..=LONGEST).contains(&seconds) || seconds == 0.0 {
                    return Err(format!("a scene is up to {LONGEST} seconds long, not {seconds}"));
                }
                self.seconds = seconds;
            }
            "level" => {
                let [level] = numbers::<1>(text, "\"level\" is a number")?;
                if !(-60.0..=12.0).contains(&level) {
                    return Err(format!("\"level\" goes from -60 to 12 dB, not {level}"));
                }
                self.level = level as f32;
            }
            "lfo" | "random" => {
                let what = "an \"lfo\" or a \"random\" is a control, a rate in hertz, and a depth from 0 to 1";
                let (id, rest) = text.split_once(' ').ok_or(what)?;
                let [hz, depth] = numbers::<2>(rest, what)?;
                if !(0.0..=100.0).contains(&hz) || !(0.0..=1.0).contains(&depth) {
                    return Err(format!("{what}, not \"{text}\""));
                }
                let source = Some(Lfo {
                    control: control_index(entry, id)?,
                    hz: hz as f32,
                    depth: depth as f32,
                });
                if name == "lfo" {
                    self.lfo = source;
                } else {
                    self.random = source;
                }
            }
            "note" => {
                let what = format!(
                    "a \"note\" is a start, a length, a pitch from {LOWEST} to {HIGHEST} Hz, and perhaps a velocity from 0 to 1"
                );
                let ([start, length, hz], velocity) = match numbers::<4>(text, &what) {
                    Ok([start, length, hz, velocity]) => ([start, length, hz], velocity),
                    Err(_) => (numbers::<3>(text, &what)?, 1.0),
                };
                let pitches = f64::from(LOWEST)..=f64::from(HIGHEST);
                if start < 0.0 || length < 0.0 || !pitches.contains(&hz) || !(0.0..=1.0).contains(&velocity) {
                    return Err(format!("{what}, not \"{text}\""));
                }
                self.notes.push(Note {
                    start,
                    length,
                    hz: hz as f32,
                    velocity: velocity as f32,
                });
            }
            id => {
                let index = control_index(entry, id)?;
                self.controls[index] = value(&entry.controls[index], text)?;
            }
        }
        Ok(())
    }

    /// The voice of each note: the first that is free, where a voice stays
    /// taken for `RINGS_ON` after its note, unless the next note starts just
    /// where it ends, which is the same player going on.
    #[must_use]
    pub fn voices(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.notes.len()).collect();
        order.sort_by(|&a, &b| self.notes[a].start.total_cmp(&self.notes[b].start));
        let mut ends: Vec<f64> = Vec::new();
        let mut voices = vec![0; self.notes.len()];
        for i in order {
            let note = self.notes[i];
            let goes_on = ends.iter().position(|end| (note.start - end).abs() < 1e-6);
            let free = goes_on.or_else(|| ends.iter().position(|end| end + RINGS_ON <= note.start));
            let voice = free.unwrap_or_else(|| {
                ends.push(0.0);
                ends.len() - 1
            });
            ends[voice] = note.start + note.length;
            voices[i] = voice;
        }
        voices
    }
}

#[cfg(test)]
mod tests;
