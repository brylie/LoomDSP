//! The shared folder of reference recordings.
//!
//! A recording is fetched once, by hand, into one folder outside every
//! checkout, and every branch and worktree reads it there. The repository
//! holds only the list: each file's name, hash, credit, terms, and address.
//! Nothing here fetches a file.

use super::Fault;
use super::read::digest;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The list of recordings: file names, hashes, credits, and terms.
pub const MANIFEST: &str = include_str!("iowa.json");

/// One recording of the list.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Recording {
    /// The family and the note, as one word.
    pub id: String,
    /// The file's path relative to the shared folder.
    pub file: String,
    /// The acoustic module that holds the instrument, as in its kind.
    pub module: String,
    /// The instrument's name in that module.
    pub voice: String,
    /// The MIDI key of the note.
    pub key: u8,
    /// How hard it was played, in the recording's own word.
    pub dynamic: String,
    /// The SHA-256 hash the file must have.
    pub sha256: String,
    /// `development`, `reserve`, `alternate string`, or `other mallet`.
    pub split: String,
    /// Who made it.
    pub credit: String,
    /// When its terms were read.
    pub date: String,
    /// Where its terms are.
    pub terms: String,
    /// The page that lists it.
    pub catalogue: String,
    /// Where it came from.
    pub source: String,
}

/// The recordings of the list.
///
/// # Panics
///
/// Never: the list is part of the build, and a test reads it.
#[must_use]
pub fn recordings() -> Vec<Recording> {
    serde_json::from_str(MANIFEST).expect("the bundled list of recordings is valid JSON")
}

/// Curated VCSL files that add voices and gestures to the listening tour.
/// They do not enter the fixed Iowa violin and marimba fit.
///
/// # Panics
///
/// Never: the list is part of the build, and a test reads it.
#[must_use]
pub fn vcsl_recordings() -> Vec<Recording> {
    serde_json::from_str(include_str!("vcsl.json")).expect("the bundled VCSL list is valid JSON")
}

/// Additional Iowa bowed-string references for the tour, not the fixed fit.
///
/// # Panics
///
/// Never: the bundled list is checked by tests.
#[must_use]
pub fn string_recordings() -> Vec<Recording> {
    serde_json::from_str(include_str!("iowa-strings.json")).expect("the bundled string list is valid JSON")
}

/// The environment variable that names the shared folder.
pub const VARIABLE: &str = "KUDELMA_REFERENCES";

/// The shared folder: `given` when there is one, or else the value of the
/// environment variable, passed in as `variable`.
pub fn folder(given: Option<&Path>, variable: Option<OsString>) -> Result<PathBuf, Fault> {
    match (given, variable) {
        (Some(path), _) => Ok(path.to_path_buf()),
        (None, Some(value)) if !value.is_empty() => Ok(PathBuf::from(value)),
        _ => Err(Fault::new(format!(
            "no folder of recordings: give one, or set {VARIABLE} to the folder that holds them"
        ))),
    }
}

/// What the shared folder holds of one recording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The file is there, and it is the listed one.
    Ready,
    /// The file is not there.
    Missing,
    /// A file of that name is there, and it is not the listed one.
    Changed,
}

/// The state of each recording of `list` in `folder`, in order.
pub fn states(folder: &Path, list: &[Recording]) -> Result<Vec<State>, Fault> {
    list.iter()
        .map(|item| {
            let path = folder.join(&item.file);
            Ok(if !path.is_file() {
                State::Missing
            } else if digest(&path)? == item.sha256 {
                State::Ready
            } else {
                State::Changed
            })
        })
        .collect()
}

/// The list as text: each recording's state, name, and credit, and for one
/// that is not ready, its terms and its address.
pub fn listing(list: &[Recording], states: &[State]) -> String {
    let mut text = String::new();
    for (item, state) in list.iter().zip(states) {
        let word = match state {
            State::Ready => "ready  ",
            State::Missing => "missing",
            State::Changed => "CHANGED",
        };
        let _ = writeln!(text, "{word}  {}  ({})", item.file, item.credit);
        if *state != State::Ready {
            let _ = writeln!(text, "         terms  {}\n         from   {}", item.terms, item.source);
        }
    }
    let count = |wanted| states.iter().filter(|&&state| state == wanted).count();
    let _ = writeln!(
        text,
        "{} ready, {} missing, {} changed",
        count(State::Ready),
        count(State::Missing),
        count(State::Changed)
    );
    text
}

/// `kudelma-lab references`: the list against `folder`. An error when a
/// file is not the listed one, since a measurement of it would be credited
/// to the wrong recording.
pub fn check(folder: &Path, list: &[Recording]) -> Result<String, Fault> {
    let states = states(folder, list)?;
    let text = listing(list, &states);
    if states.contains(&State::Changed) {
        return Err(Fault::new(format!(
            "{text}a file in {} is not the listed recording",
            folder.display()
        )));
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
