//! What a split face needs from its module (module-faces.md, The split
//! face): the example tone it splits, the parameters that set the spacing
//! and the levels, and the input that takes the module's own sine's place.

use super::FaceSpec;
use crate::descriptor::ModuleDescriptor;

/// What a split face draws: an example tone, and the difference and the sum
/// it makes with the module's own sine, on a linear frequency axis.
#[derive(Debug, Clone, Copy)]
pub struct SplitDraw {
    /// The example tone that goes in, in Hz: what the picture means, so
    /// part of the face, not a token.
    pub tone: f32,
    /// The parameter that is the own sine's frequency, in Hz: how far the
    /// difference and the sum stand from the tone.
    pub spacing: &'static str,
    /// How loud what is left of the tone is, and how loud the difference
    /// and the sum each are, by the module's parameters: linear, 1 for the
    /// level the tone goes in at.
    pub levels: fn(&[f32]) -> [f32; 2],
    /// The input whose cable takes the own sine's place. The face cannot
    /// know that signal's frequency, so the spacing then shows no value.
    pub replaced_by: &'static str,
}

/// Equal by what a face names; the module's own function does not compare.
impl PartialEq for SplitDraw {
    fn eq(&self, other: &Self) -> bool {
        self.tone == other.tone && self.spacing == other.spacing && self.replaced_by == other.replaced_by
    }
}

impl SplitDraw {
    /// Checks the face against its module: a tone it can draw, a spacing in
    /// Hz, an input for the cable, and one handle, along the spacing and up
    /// for a level.
    pub(crate) fn check(&self, d: &ModuleDescriptor, face: &FaceSpec) -> Result<(), String> {
        if !(self.tone.is_finite() && self.tone > 0.0) {
            return Err(format!("example tone {}: needs a frequency above 0", self.tone));
        }
        let spacing = d.params.iter().find(|p| p.name == self.spacing);
        if spacing.is_none_or(|p| p.unit != "Hz") {
            return Err(format!("spacing `{}`: no such parameter in Hz", self.spacing));
        }
        if d.input_index(self.replaced_by).is_none() {
            return Err(format!("replaced by `{}`: no such input", self.replaced_by));
        }
        match face.handles {
            [handle] if handle.along == self.spacing && handle.across.is_some() => Ok(()),
            _ => Err(format!(
                "a split face has one handle, along `{}` and up for a level",
                self.spacing
            )),
        }
    }
}
