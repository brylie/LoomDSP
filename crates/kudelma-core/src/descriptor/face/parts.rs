//! What the part cells draw: each part of a chord a module gives out, from
//! the bass up, decoded from its read-out (module-faces.md, The part cells;
//! telemetry.md, Module read-outs). Chord Parts draws them.

use super::VoiceCell;

/// How many parts the cells show: as many as Chord Parts gives out.
pub const MAX_PARTS: usize = 4;

/// Every part, as the control thread reads it: plain data, so the app
/// needs no module's word layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartCells {
    /// The parts, Bass first. A part is held while it has a note; its
    /// count of starts moves with each new note it takes, and its pitch is
    /// the note it holds, or the last one.
    pub parts: [VoiceCell; MAX_PARTS],
    /// How many notes the module holds in all, sent out or not.
    pub notes: usize,
}

impl PartCells {
    /// How many held notes no part sends out: those past the top part.
    pub fn more(&self) -> usize {
        self.notes.saturating_sub(MAX_PARTS)
    }
}

/// What a face of part cells takes from its module.
#[derive(Clone, Copy, Debug)]
pub struct PartsDraw {
    /// How many 32-bit words its read-out has.
    pub words: usize,
    /// The parts in those words.
    pub read: fn(&[u32]) -> PartCells,
    /// The index of the top part's pitch output. The cells stand beside
    /// the outputs from here on, two rows a part, the top part first, so
    /// the bass is at the bottom.
    pub first: usize,
}

impl crate::descriptor::ModuleDescriptor {
    /// Checks part cells: a read-out of 1 to [`MAX_READOUT`](crate::MAX_READOUT)
    /// words, no handles, and two outputs a part from `first` on, a pitch
    /// then its gate, so each cell spans its part's two rows
    /// (module-faces.md, The part cells).
    pub(crate) fn check_parts_draw(&self, face: &super::FaceSpec, draw: PartsDraw) -> Result<(), String> {
        if draw.words == 0 || draw.words > crate::MAX_READOUT {
            return Err(format!(
                "part cells read 1 to {} words, not {}",
                crate::MAX_READOUT,
                draw.words
            ));
        }
        if !face.handles.is_empty() {
            return Err("part cells have no handles: the notes come from inputs".to_string());
        }
        let ports = self.outputs.get(draw.first..draw.first + 2 * MAX_PARTS);
        let paired = ports.is_some_and(|ports| {
            ports
                .chunks(2)
                .all(|pair| pair[0].signal == crate::SignalType::Pitch && pair[1].signal == crate::SignalType::Gate)
        });
        if !paired {
            return Err(format!(
                "part cells stand beside {} outputs from {}, each part a pitch then its gate",
                2 * MAX_PARTS,
                draw.first
            ));
        }
        Ok(())
    }
}
