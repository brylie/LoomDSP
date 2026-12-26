//! What a fork needs from its module (module-faces.md, The fork form): the
//! input row the path leaves, the two output rows it reaches, the gate that
//! lights each way, the last choice, and the odds.

use crate::descriptor::{DisplayKind, DisplayRange, FaceDraw, FaceSpec, ModuleDescriptor};

/// A path that forks from one input's row to two outputs' rows, with the
/// way taken lit: Chance's face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForkDraw {
    /// The input whose row the path leaves, as `trigger`.
    pub from: &'static str,
    /// The two outputs it reaches: the first straight on in the same row,
    /// the second by a curve down to its row.
    pub ways: [&'static str; 2],
    /// For each way, the Gate display that lights it, the same one that
    /// lights the lamp beside that output's jack.
    pub lit: [&'static str; 2],
    /// The Level display of the last choice: 0 before any, 1 for the first
    /// way, 2 for the second.
    pub choice: &'static str,
    /// The parameter that gives the first way's odds, a share from 0 to 1.
    pub odds: &'static str,
}

impl ForkDraw {
    /// The display values it reads: each way's gate, then the last choice.
    pub const fn reads(&self) -> [&'static str; 3] {
        [self.lit[0], self.lit[1], self.choice]
    }
}

impl ModuleDescriptor {
    /// Checks a fork against this module: its ports exist, each way is lit
    /// by a single gate, the last choice is a level, the odds a share, and
    /// it has no handles (module-faces.md, The fork form).
    pub(crate) fn check_fork_draw(&self, face: &FaceSpec) -> Result<(), String> {
        let FaceDraw::Fork(draw) = face.draws else {
            return Ok(());
        };
        if !self.inputs.iter().any(|port| port.name == draw.from) {
            return Err(format!("a fork leaves `{}`: no such input", draw.from));
        }
        if let Some(way) = draw
            .ways
            .iter()
            .find(|way| !self.outputs.iter().any(|port| port.name == **way))
        {
            return Err(format!("a fork reaches `{way}`: no such output"));
        }
        if draw.ways[0] == draw.ways[1] {
            return Err("a fork's two ways are two outputs".to_string());
        }
        for name in draw.reads() {
            if !face.reads.contains(&name) {
                return Err(format!("a fork draws `{name}`, so it must read it"));
            }
        }
        for name in draw.lit {
            let gate = self.display_index(name).map(|i| &self.displays[i]);
            if gate.is_none_or(|gate| gate.kind != DisplayKind::Gate || gate.range != DisplayRange::UNIT) {
                return Err(format!("a fork's way is lit by `{name}`, a gate display of one gate"));
            }
        }
        if self
            .display_index(draw.choice)
            .is_none_or(|i| self.displays[i].kind != DisplayKind::Level)
        {
            return Err(format!(
                "a fork reads its last choice, `{}`, as a level display",
                draw.choice
            ));
        }
        let odds = self.param_index(draw.odds).map(|i| &self.params[i]);
        if odds.is_none_or(|odds| odds.min != 0.0 || odds.max != 1.0) {
            return Err(format!("a fork's odds, `{}`, are a share from 0 to 1", draw.odds));
        }
        if !face.handles.is_empty() {
            return Err("a fork has no handles: which way an event goes is chance".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
