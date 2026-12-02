//! The moving faces' frame budget in the app (module-faces.md, rule 5;
//! ui-layer.md, section 3, rule 9).
//!
//! A moving face's new picture, such as Spectrum's spectrum, is held here
//! when it arrives, and drawn on the budget's shared tick, at most 30 times
//! a second, when [`loom_canvas::FrameBudget`] finds room for it in the
//! slice. The canvas host times each canvas frame and counts its units
//! (`canvas.rs`), which tells the budget what a unit costs. A face the
//! budget steps down shows the "Simplified" mark, and while any does, the
//! status line says so once.
//!
//! While motion is reduced, faces show still snapshots instead
//! (`monitor.rs`), so nothing is held here.

use crate::App;
use loom_canvas::{Candidate, FrameBudget, Trace};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

/// The status note while any face is stepped down.
pub(crate) const SIMPLIFIED_NOTE: &str = "Some faces are simplified to keep the frame rate.";

/// A face by module and widget.
type Face = (u32, usize);

/// The budget, the pictures it holds, and what each face shows.
#[derive(Debug, Default)]
pub(crate) struct FaceBudget {
    /// The shared budget.
    pub(crate) budget: FrameBudget,
    /// The canvas's last frame as its host timed it: how long building and
    /// uploading it took, and the units it drew. Set while drawing, through
    /// a shared reference, and taken by the next update.
    pub(crate) frame: Cell<Option<(Duration, u32)>>,
    /// Each moving face's newest picture, until a tick lets it draw.
    held: BTreeMap<Face, Trace>,
    /// The still-picture key each face had when it last drew, so a change
    /// of its parameters draws at once, even stepped down.
    drawn: HashMap<Face, u64>,
    /// The faces shown simplified, as last set.
    simplified: BTreeSet<Face>,
}

impl FaceBudget {
    /// Holds `trace`, the newest picture of `face`, for the next tick.
    pub(crate) fn hold(&mut self, face: Face, trace: Trace) {
        self.held.insert(face, trace);
    }

    /// When the app must wake to draw what is held: the next tick, while a
    /// picture waits.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        if self.held.is_empty() {
            return None;
        }
        Some(self.budget.next_tick().unwrap_or_else(Instant::now))
    }

    /// The faces shown simplified.
    #[cfg(test)]
    pub(crate) fn simplified(&self) -> &BTreeSet<Face> {
        &self.simplified
    }
}

impl App {
    /// True for a face that draws a moving picture from a probe: Spectrum's
    /// (module-faces.md, Spectrum's face).
    pub(crate) fn is_moving_face(&self, (module, widget): Face) -> bool {
        self.session
            .scene
            .module(module)
            .and_then(|m| m.panel.widgets.get(widget))
            .and_then(|w| w.face())
            .is_some_and(|face| face.measured)
    }

    /// The key of a face's still picture, as the canvas has it.
    fn face_key(&self, (module, widget): Face) -> Option<u64> {
        self.session
            .values
            .get(module, widget)
            .and_then(|value| value.face.as_ref())
            .map(|value| value.key)
    }

    /// Runs one tick of the budget at `now`, if one is due: takes the
    /// canvas's last frame time, draws each held picture the budget finds
    /// room for, and sets the "Simplified" marks and the status note.
    pub(crate) fn run_face_budget(&mut self, now: Instant) {
        let faces = &mut self.session.face_budget;
        if let Some((took, units)) = faces.frame.take() {
            faces.budget.measured(took, units);
        }
        if faces.held.is_empty() || !faces.budget.due(now) {
            return;
        }
        let held: Vec<(Face, u32)> = faces.held.iter().map(|(&face, trace)| (face, trace.units())).collect();
        let focus = self.a11y.focus();
        let candidates: Vec<Candidate> = held
            .into_iter()
            .map(|(face, units)| Candidate {
                face,
                units,
                focused: focus == Some(face),
                selected: self.session.selection.contains(&face.0),
                area: self
                    .session
                    .scene
                    .module(face.0)
                    .and_then(|m| m.widget_bounds(face.1))
                    .map_or(0.0, |rect| rect.width * rect.height),
                changed: self
                    .face_key(face)
                    .is_some_and(|key| self.session.face_budget.drawn.get(&face) != Some(&key)),
            })
            .collect();
        let drawn = self.session.face_budget.budget.tick(now, &candidates);
        let mut texts = Vec::new();
        for face in drawn {
            let Some(trace) = self.session.face_budget.held.remove(&face) else {
                continue;
            };
            self.session.traces.set(face.0, face.1, trace);
            texts.push(face);
        }
        for &face in &texts {
            if let Some(key) = self.face_key(face) {
                self.session.face_budget.drawn.insert(face, key);
            }
        }
        let graph = self.session.controller.graph();
        let texts: Vec<_> = texts
            .into_iter()
            .filter_map(|(module, widget)| {
                let node = graph.node(loom_core::ModuleId(module))?;
                Some((module, widget, self.measured_text(module, widget, node)))
            })
            .collect();
        for (module, widget, text) in texts {
            self.session.values.set_face_text(module, widget, text);
        }
        self.show_simplified();
    }

    /// Sets each face's "Simplified" mark from the budget, and the status
    /// note: said when the first face steps down, and taken away when the
    /// last steps back up, if it still shows.
    fn show_simplified(&mut self) {
        let now: BTreeSet<Face> = self.session.face_budget.budget.simplified().collect();
        let before = std::mem::replace(&mut self.session.face_budget.simplified, now.clone());
        for face in before.symmetric_difference(&now) {
            self.session.values.set_simplified(face.0, face.1, now.contains(face));
        }
        if before.is_empty() && !now.is_empty() {
            self.alerts.say(SIMPLIFIED_NOTE);
        } else if !before.is_empty() && now.is_empty() && self.alerts.status() == SIMPLIFIED_NOTE {
            self.alerts.say("");
        }
    }

    /// Forgets the faces no longer on screen, and drops what they held.
    pub(crate) fn retain_moving_faces(&mut self) {
        let shown: BTreeSet<u32> = self.session.visible_displays.iter().copied().collect();
        let faces = &mut self.session.face_budget;
        faces.held.retain(|face, _| shown.contains(&face.0));
        faces.budget.retain(|face| shown.contains(&face.0));
        self.show_simplified();
    }
}

#[cfg(test)]
mod tests;
