//! Gestures in progress that edit modulation from the inspector and the
//! canvas: the open assignment chooser, an output dragged onto an
//! inspector row, an arc drag that changes depth, and a placeholder label
//! being typed. Spec: `docs/design/modulation.md`.
//!
//! Each lives only until its gesture ends. What a finished gesture does to
//! the patch (an assignment, a depth, a label) stays with the app, because
//! it goes through undo.

use kudelma_core::AssignmentId;
use kudelma_ui_core::Point;

/// A parameter: module ID and parameter index.
pub type Param = (u32, usize);

/// What a drag holds still on a face, from its first edit to its end, so a
/// handle stays under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldFace {
    /// A contour's axis in seconds, or the number of the mark a standing
    /// handle is on (module-faces.md, The contour form, A handle on a
    /// distance).
    pub at: f32,
    /// Whether the dragged handle was lifted when the drag began; `None`
    /// when the drag moves something else, whose lift is then free
    /// (module-faces.md, The look of a handle).
    pub lifted: Option<bool>,
}

/// An output dragged over the window toward an inspector row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssignDrag {
    /// The output the drag started from.
    pub from: kudelma_canvas::PortRef,
    /// Where the drag started, in window coordinates.
    pub start: Point,
    /// Where the pointer is now, or `None` while it is over the canvas.
    pub at: Option<Point>,
    /// The canvas zoom, so the drawn line matches the canvas cables.
    pub zoom: f32,
}

/// The assignment chooser while it is open under a tile's **Add
/// modulation…** button (visual-system.md, The inspector).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chooser {
    /// The tile whose inspector it is open in.
    pub tile: u32,
    /// The chosen parameter, by its place in the chooser's parameter list.
    pub param: usize,
    /// The highlighted source, by its place in the source list.
    pub source: usize,
}

/// What marked a row as edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edited {
    /// The parameter `index` of `module` changed, from the inspector, a
    /// knob on the tile, or an output dropped on its row.
    Param(Param),
    /// A part of this row was pressed, or an assignment was made on it.
    Row(kudelma_ui_core::UiId),
}

/// The marks on the selected tile's inspector rows, which choose the
/// parameter the assignment chooser opens on (visual-system.md, The
/// inspector, the assignment chooser).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowMarks {
    /// The tile they were made on, the one selected alone then.
    pub tile: Option<u32>,
    /// The row last edited since the tile was selected.
    pub edited: Option<Edited>,
    /// The row that last had the keyboard focus. It counts only while no
    /// row was edited since the tile was selected.
    pub focused: Option<kudelma_ui_core::UiId>,
}

/// The modulation gestures in progress. At most one of each.
#[derive(Debug, Default)]
pub struct Gestures {
    /// The assignment chooser, while it is open.
    chooser: Option<Chooser>,
    /// The inspector rows of the selected tile that the chooser may open
    /// on: the last one edited, and the last one that had the focus.
    rows: RowMarks,
    /// The output being dragged toward the inspector.
    assign_drag: Option<AssignDrag>,
    /// The inspector row under that drag, if it can take it.
    drop_row: Option<Param>,
    /// During an arc drag: the assignment it changes, once picked, or
    /// `Some(None)` when none fits and the drag does nothing.
    depth_drag: Option<Option<AssignmentId>>,
    /// Unapplied label text for a placeholder module.
    label_draft: Option<(u32, String)>,
    /// Unapplied text of a text slot: the module, the slot, and the text
    /// (module-data.md, Text).
    text_draft: Option<(u32, usize, String)>,
    /// During a drag, the span each contour face's axis had when the drag
    /// first moved one of its parameters, by (module, face widget), so the
    /// axis holds still under the pointer until the drag ends
    /// (module-faces.md, The contour form).
    contour_axes: std::collections::BTreeMap<(u32, usize), HeldFace>,
}

impl Gestures {
    /// The assignment chooser, while it is open.
    pub fn chooser(&self) -> Option<Chooser> {
        self.chooser
    }

    /// Opens the chooser, or moves what it has chosen.
    pub fn set_chooser(&mut self, chooser: Chooser) {
        self.chooser = Some(chooser);
    }

    /// Closes the chooser.
    pub fn close_chooser(&mut self) {
        self.chooser = None;
    }

    /// The marks on the selected tile's rows, for the chooser to open on.
    pub fn rows(&self) -> &RowMarks {
        &self.rows
    }

    /// Starts the marks again when the selected tile is not the one they
    /// were made on: nothing on a tile is edited until it is selected.
    pub fn follow_selection(&mut self, tile: Option<u32>) {
        if self.rows.tile != tile {
            self.rows = RowMarks {
                tile,
                ..RowMarks::default()
            };
        }
    }

    /// Notes an edit on a row: its value changed, its control was pressed,
    /// a knob on the tile turned it, or an output was dropped on it.
    pub fn note_edit(&mut self, edit: Edited) {
        self.rows.edited = Some(edit);
    }

    /// Notes that the row `row`, or a part inside it, took the keyboard
    /// focus.
    pub fn note_focus(&mut self, row: kudelma_ui_core::UiId) {
        self.rows.focused = Some(row);
    }

    /// The output drag in progress.
    pub fn assign_drag(&self) -> Option<AssignDrag> {
        self.assign_drag
    }

    /// Starts or moves an output drag.
    pub fn drag(&mut self, drag: AssignDrag) {
        self.assign_drag = Some(drag);
    }

    /// The inspector row under the output drag.
    pub fn drop_row(&self) -> Option<Param> {
        self.drop_row
    }

    /// Notes the inspector row under the pointer. It counts only during an
    /// output drag, and only when `allowed` (not in MIDI learn mode).
    pub fn hover_row(&mut self, row: Option<Param>, allowed: bool) {
        self.drop_row = if self.assign_drag.is_some() && allowed {
            row
        } else {
            None
        };
    }

    /// Ends the output drag from `from`. Returns the row to assign to when
    /// it `landed` on one: the drag started from this output and a row was
    /// under it. The drag ends either way.
    pub fn finish_drag(&mut self, from: kudelma_canvas::PortRef, landed: bool) -> Option<Param> {
        let ours = self.assign_drag.is_some_and(|drag| drag.from == from);
        let row = self.drop_row.filter(|_| landed && ours);
        self.cancel_drag();
        row
    }

    /// Ends the output drag without assigning.
    pub fn cancel_drag(&mut self) {
        self.assign_drag = None;
        self.drop_row = None;
    }

    /// The assignment an arc drag changes, once picked.
    pub fn depth_target(&self) -> Option<AssignmentId> {
        self.depth_drag.flatten()
    }

    /// True during an arc drag, picked or not, for tests.
    #[cfg(test)]
    pub fn depth_dragging(&self) -> bool {
        self.depth_drag.is_some()
    }

    /// The assignment this arc drag changes. The first step picks it with
    /// `pick`; the rest of the drag keeps that choice, even `None`.
    pub fn pick_depth(&mut self, pick: impl FnOnce() -> Option<AssignmentId>) -> Option<AssignmentId> {
        *self.depth_drag.get_or_insert_with(pick)
    }

    /// Follows an assignment the hierarchy sync gave a new id, so an arc
    /// drag in progress keeps changing the same assignment.
    pub fn renumber_depth(&mut self, old: AssignmentId, new: AssignmentId) {
        if self.depth_drag == Some(Some(old)) {
            self.depth_drag = Some(Some(new));
        }
    }

    /// Shows an arc drag on `target`, for a screenshot of one.
    pub fn show_depth(&mut self, target: Option<AssignmentId>) {
        self.depth_drag = Some(target);
    }

    /// Holds face `face` as `held` says, unless the drag holds it already.
    pub fn hold_axis(&mut self, face: (u32, usize), held: HeldFace) {
        self.contour_axes.entry(face).or_insert(held);
    }

    /// Every axis a drag holds, by (module, face widget).
    pub fn held_axes(&self) -> &std::collections::BTreeMap<(u32, usize), HeldFace> {
        &self.contour_axes
    }

    /// Lets every held axis go. Returns true if any was held.
    pub fn end_axes(&mut self) -> bool {
        let held = !self.contour_axes.is_empty();
        self.contour_axes.clear();
        held
    }

    /// Ends an arc drag. Returns true if one was in progress.
    pub fn end_depth(&mut self) -> bool {
        self.depth_drag.take().is_some()
    }

    /// Notes the label typed for placeholder `module`, not yet applied.
    pub fn draft_label(&mut self, module: u32, value: String) {
        self.label_draft = Some((module, value));
    }

    /// The label being typed for placeholder `module`, if any.
    pub fn label_draft(&self, module: u32) -> Option<&str> {
        self.label_draft
            .as_ref()
            .filter(|(id, _)| *id == module)
            .map(|(_, value)| value.as_str())
    }

    /// Takes the label typed for `module`, if it is the one being typed.
    /// Any other draft is dropped.
    pub fn take_label(&mut self, module: u32) -> Option<String> {
        self.label_draft
            .take()
            .filter(|(id, _)| *id == module)
            .map(|(_, value)| value)
    }

    /// Drops an unapplied label, as undo does.
    pub fn clear_label(&mut self) {
        self.label_draft = None;
    }

    /// Notes the text typed into slot `index` of `module`, not yet applied.
    pub fn draft_text(&mut self, module: u32, index: usize, value: String) {
        self.text_draft = Some((module, index, value));
    }

    /// The text being typed into slot `index` of `module`, if any.
    pub fn text_draft(&self, module: u32, index: usize) -> Option<&str> {
        self.text_draft
            .as_ref()
            .filter(|(id, slot, _)| (*id, *slot) == (module, index))
            .map(|(_, _, value)| value.as_str())
    }

    /// Drops an unapplied text, as Escape and undo do.
    pub fn clear_text(&mut self) {
        self.text_draft = None;
    }
}

#[cfg(test)]
mod tests;
