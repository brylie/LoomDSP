//! What a slopes face needs from its module (module-faces.md, The slopes
//! face): the list that picks a line, and how steeply each choice falls.

use super::FaceSpec;
use crate::descriptor::ModuleDescriptor;

/// One choice's line on a slopes face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slope {
    /// How its level moves from one octave to the next, in dB: 0 is flat,
    /// and below 0 it falls.
    pub db_per_octave: f32,
    /// What it sounds like, in plain words: "softer highs".
    pub words: &'static str,
}

/// What a slopes face draws: a line for each choice of a list, from low
/// frequencies to high, with the chosen one bright.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlopesDraw {
    /// The parameter whose list picks the line.
    pub choice: &'static str,
    /// Each choice's line, in the list's order.
    pub slopes: &'static [Slope],
}

impl SlopesDraw {
    /// Checks the face against its module: a line for each choice, none
    /// that rises, at least one that falls, and no handles.
    pub(crate) fn check(&self, d: &ModuleDescriptor, face: &FaceSpec) -> Result<(), String> {
        let choices = d.params.iter().find(|p| p.name == self.choice);
        let count = choices.map_or(0, |p| p.options.choices.len());
        if count == 0 {
            return Err(format!("slopes of `{}`: no such parameter with choices", self.choice));
        }
        if count != self.slopes.len() {
            let lines = self.slopes.len();
            return Err(format!("{lines} slopes for the {count} choices of `{}`", self.choice));
        }
        if self
            .slopes
            .iter()
            .any(|s| !s.db_per_octave.is_finite() || s.db_per_octave > 0.0)
        {
            return Err("a slopes face's lines are flat or fall".to_string());
        }
        if self.slopes.iter().all(|s| s.db_per_octave == 0.0) {
            return Err("a slopes face needs a line that falls".to_string());
        }
        if !face.handles.is_empty() {
            return Err("a slopes face has no handles: its list picks the line".to_string());
        }
        Ok(())
    }
}
