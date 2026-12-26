//! The checks on gate display values: a gate display's range gives its
//! gate count, only a face reads more than one gate, and no band of a face
//! reads a trigger or gate (telemetry.md, Gate values, rules 5 and 7).

use super::*;

impl ModuleDescriptor {
    /// Checks this module's gate display values against its panel, and
    /// gives the first problem found.
    pub(super) fn check_gate_displays(&self) -> Result<(), String> {
        // A gate display gives its gate count by its range (telemetry.md,
        // Gate values, rule 7).
        if let Some(d) = self
            .displays
            .iter()
            .find(|d| d.kind == DisplayKind::Gate && d.range.gate_count().is_none())
        {
            return Err(format!(
                "display `{}`: a gate's range is 0 to 2ⁿ − 1 for n gates",
                d.name
            ));
        }
        // A light, a lamp, or any other one-value widget says one gate's
        // "on" or "off", so only a face reads a mask of more than one.
        let several = |name: &str| {
            self.displays
                .iter()
                .any(|d| d.name == name && d.kind == DisplayKind::Gate && d.range.gate_count() > Some(1))
        };
        if let Some(w) = self
            .panel
            .widgets
            .iter()
            .find(|w| w.face_spec().is_none() && several(w.bind))
        {
            return Err(format!(
                "panel widget `{}`: only a face reads more than one gate",
                w.bind
            ));
        }
        Ok(())
    }

    /// Checks that no band of `face` reads a trigger or gate: a response
    /// curve's reads, and a taps face's other than its edge, are bands, read
    /// as the latest value, and reading a latched value would take its latch
    /// from the light watcher (telemetry.md, Gate values, rule 5).
    pub(super) fn check_band_reads(&self, face: &FaceSpec) -> Result<(), String> {
        let edge = match face.draws {
            FaceDraw::ResponseCurve { .. } => None,
            FaceDraw::Taps { edge, .. } => edge,
            _ => return Ok(()),
        };
        let latches = |read: &&&str| {
            Some(**read) != edge
                && self
                    .display_index(read)
                    .is_some_and(|i| self.displays[i].kind.latches())
        };
        match face.reads.iter().find(latches) {
            Some(read) => Err(format!(
                "reads `{read}`: a band cannot show a trigger or gate, because reading one takes it"
            )),
            None => Ok(()),
        }
    }
}
