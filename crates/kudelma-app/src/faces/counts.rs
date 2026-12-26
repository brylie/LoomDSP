//! A Divide's counts on its face: which face shows them, what the module
//! last published, and the resets the face keeps (module-faces.md, How the
//! counts are kept).

use kudelma_core::{FaceDraw, ModuleId, display};
use kudelma_modules::math;

use super::number_line;

/// What the status line says when a Divide's counts are reset.
pub(crate) const COUNTS_RESET: &str = "Counts reset";

/// A Divide's counts as read at its last reset, and the engine generation
/// they were read from (module-faces.md, How the counts are kept).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CountReset {
    /// The engine they were read from: a new engine starts its counts at 0,
    /// so a reset from another is dropped.
    pub(crate) generation: u64,
    /// The guard and clip counts at the reset.
    pub(crate) counts: [f32; 2],
}

impl crate::App {
    /// The Divide a face at `widget` of tile `module` shows the counts of:
    /// the module itself, or a slot's part, when its face is a quotient.
    pub(crate) fn counts_face(&self, module: u32, widget: usize) -> Option<ModuleId> {
        let id = self
            .session
            .hierarchy
            .slot(ModuleId(module))
            .and_then(|slot| slot.part)
            .map_or(ModuleId(module), ModuleId);
        let node = self.session.controller.graph().node(id)?;
        let face = node.descriptor.panel.widgets.get(widget)?.face_spec()?;
        matches!(
            face.draws,
            FaceDraw::NumberLine {
                form: kudelma_core::LineForm::Quotient { .. }
            }
        )
        .then_some(id)
    }

    /// A Divide's face widget and its two counts as the module last
    /// published them.
    fn raw_counts(&self, id: ModuleId) -> Option<(usize, [f32; 2])> {
        let node = self.session.controller.graph().node(id)?;
        let widget = node
            .descriptor
            .panel
            .widgets
            .iter()
            .position(|w| w.face_spec().is_some())?;
        self.counts_face(id.0, widget)?;
        // From the display table, not the lights on screen, so a reset off
        // screen keeps the module's counts (#947 fixes, item 11).
        let controller = &self.session.controller;
        let reader = controller.display_reader();
        let read = |key: kudelma_core::DisplayKey| {
            let index = key.is_of(node.descriptor).then(|| key.index())?;
            Some(reader.read(controller.display_source(id, index)?))
        };
        let (guards, clips) = (display!(math::DIV, "guards"), display!(math::DIV, "clips"));
        Some((widget, [read(guards).unwrap_or(0.0), read(clips).unwrap_or(0.0)]))
    }

    /// Drops each kept reset that a count has fallen below: the module's
    /// counts went back to 0, as after a Panic, which resets every module,
    /// so the kept value no longer says where the counting starts (#947
    /// fixes, item 10).
    pub(crate) fn drop_stale_count_resets(&mut self) {
        let stale: Vec<u32> = self
            .session
            .count_resets
            .iter()
            .filter(|(id, reset)| {
                self.raw_counts(ModuleId(**id))
                    .is_none_or(|(_, raw)| raw[0] < reset.counts[0] || raw[1] < reset.counts[1])
            })
            .map(|(&id, _)| id)
            .collect();
        for id in stale {
            self.session.count_resets.remove(&id);
        }
    }

    /// A Divide's counts since its last reset, each with whether the
    /// module's own count has stopped at the cap, so its "+" shows reset or
    /// not. A reset kept from another engine is dropped, and a count never
    /// shows below 0 (module-faces.md, How the counts are kept).
    pub(crate) fn divide_counts(&self, id: ModuleId) -> Option<[(f32, bool); 2]> {
        let (_, raw) = self.raw_counts(id)?;
        let base = self
            .session
            .count_resets
            .get(&id.0)
            .filter(|reset| reset.generation == self.generation)
            .map_or([0.0; 2], |reset| reset.counts);
        let one = |i: usize| ((raw[i] - base[i]).max(0.0), raw[i] >= number_line::COUNT_CAP);
        Some([one(0), one(1)])
    }

    /// Resets a Divide's counts: keeps what it has counted so far, and its
    /// face shows each count less that. Nothing goes to the engine, and it
    /// is no undo step (module-faces.md, Divide near zero).
    pub(crate) fn reset_counts(&mut self, module: u32) {
        let id = self
            .session
            .hierarchy
            .slot(ModuleId(module))
            .and_then(|slot| slot.part)
            .map_or(ModuleId(module), ModuleId);
        let Some((_, counts)) = self.raw_counts(id) else {
            return;
        };
        self.session.count_resets.insert(
            id.0,
            CountReset {
                generation: self.generation,
                counts,
            },
        );
        // A reset changes nothing a player sees until the next event, so
        // the status line says it happened (#947 fixes, item 12).
        self.alerts.say(COUNTS_RESET);
        self.refresh_values();
    }
}
