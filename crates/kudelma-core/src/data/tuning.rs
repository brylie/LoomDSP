//! An imported tuning: a Scala file's pitches as written, its name, and the
//! tuning they make (`docs/design/module-data.md`, Tunings).

use crate::text::is_hidden;
use kudelma_theory::scala::{self, BuildError, Pitch, PitchError};
use kudelma_theory::tuning::{OCTAVE_CENTS, Tuning};

/// A tuning imported from a Scala file, as a data slot holds it. It keeps the
/// pitches as the file writes them, so a ratio such as `3/2` is never
/// rounded, and the tuning they make, worked out once. Its fields are
/// private: a value that does not make a tuning cannot exist.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedTuning {
    /// The name, cleaned and cut to [`ImportedTuning::MAX_NAME`] characters.
    name: String,
    /// The pitches above 1/1 as written, the last of them the period.
    pitches: Vec<String>,
    /// The tuning the pitches make.
    tuning: Tuning,
}

/// Why pitches do not make a tuning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuningRefused {
    /// The pitch at this index, from 0, is not one Kudelma reads.
    Pitch(usize, PitchError),
    /// The pitches read, and do not make a tuning.
    Build(BuildError),
}

impl ImportedTuning {
    /// The most characters a name keeps, as a sub-patch item's name.
    pub const MAX_NAME: usize = 80;

    /// The most pitches: one for each class, the last of them the period.
    pub const MAX_PITCHES: usize = kudelma_theory::MAX_CLASSES;

    /// The longest pitch, in characters: a longer one is not a pitch.
    pub const MAX_PITCH_CHARS: usize = scala::MAX_PITCH_CHARS;

    /// The tuning `pitches` make, with `name`. Each pitch is read as a Scala
    /// file's line is ([`scala::parse_pitch`]), and they must make a tuning
    /// as a file's must ([`scala::tuning_of`]). The name loses its hidden
    /// characters and the space around it, and is cut after
    /// [`Self::MAX_NAME`] characters.
    ///
    /// # Errors
    ///
    /// The first pitch that does not read, or why the pitches make no tuning.
    pub fn new(name: &str, pitches: &[impl AsRef<str>]) -> Result<Self, TuningRefused> {
        let read = pitches
            .iter()
            .enumerate()
            .map(|(index, token)| {
                scala::parse_pitch(token.as_ref()).map_err(|error| TuningRefused::Pitch(index, error))
            })
            .collect::<Result<Vec<Pitch>, _>>()?;
        let tuning = scala::tuning_of(&read).map_err(TuningRefused::Build)?;
        let cleaned: String = name.chars().filter(|&c| !is_hidden(c)).collect();
        Ok(Self {
            name: cleaned.trim().chars().take(Self::MAX_NAME).collect(),
            pitches: read.iter().map(|pitch| pitch.token().to_owned()).collect(),
            tuning,
        })
    }

    /// The name, as the inspector shows it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The pitches above 1/1 as written, the last of them the period.
    pub fn pitches(&self) -> &[String] {
        &self.pitches
    }

    /// The tuning the pitches make.
    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// The period as written, when it is not an octave: `3/1` for a tritave.
    pub fn period_word(&self) -> Option<&str> {
        let octave = self.tuning.period_cents() == OCTAVE_CENTS;
        (!octave).then(|| self.pitches.last().map(String::as_str)).flatten()
    }
}

#[cfg(test)]
mod tests;
