//! What a split picture needs from its module (module-faces.md, The split
//! picture): the values its system settles on at every setting of one
//! control, and the output they are values of.

/// The picture's dots at the module's parameters, each from 0 to 1 on both
/// axes: the control's setting across, and a value the system settles on
/// there up. It runs the module's own arithmetic, on the control thread. The
/// module works a picture out once and keeps it, so a face built again costs
/// nothing. Empty where the setting splits nothing.
pub type SplitDots = fn(&[f32]) -> &'static [[f32; 2]];

/// What a split picture draws.
#[derive(Debug, Clone, Copy)]
pub struct SplitsDraw {
    /// Its dots.
    pub dots: SplitDots,
    /// The output the dots are values of, whose signal colours them.
    pub output: &'static str,
}

impl SplitsDraw {
    /// The registry's rules for a split picture on `d`'s panel: an output of
    /// `d`, one handle with one axis for the control it runs along, and its
    /// own kind (module-faces.md, The split picture).
    pub(crate) fn check(&self, d: &crate::ModuleDescriptor, face: &crate::FaceSpec) -> Result<(), String> {
        if !d.outputs.iter().any(|p| p.name == self.output) {
            return Err(format!("a split picture draws `{}`: no such output", self.output));
        }
        if face.handles.len() != 1 || face.handle_params().count() != 1 || face.handles[0].level {
            return Err("a split picture has one handle, along the control it runs over".to_string());
        }
        if face.kind != crate::FaceKind::Splits {
            return Err("a split picture is of the split picture kind".to_string());
        }
        Ok(())
    }
}

impl PartialEq for SplitsDraw {
    /// Compares the visible form. Function addresses are not stable
    /// identities across codegen units.
    fn eq(&self, other: &Self) -> bool {
        self.output == other.output
    }
}

#[cfg(test)]
mod tests;
