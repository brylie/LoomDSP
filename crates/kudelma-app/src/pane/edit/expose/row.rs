//! Expose by drag from the inspector (panels.md, Expose by drag, From the
//! inspector): a plain drag of a row's label onto the Panel pane exposes
//! the row's one item, as the row's Expose button for the surface the pane
//! shows does. The label is a drag source of the runtime's (ui-layer.md,
//! section 5, rule 20), so a press and release with no move stays what it
//! was, and the drag moves no focus.

use super::{CANNOT_CONTROL, ExposeDrag, Source, Wanted, Wants};
use crate::App;
use crate::inspector::{DisplayRow, ExposureRow, Inspector, ParamRow, ids};
use kudelma_ui::DragPhase;
use kudelma_ui_core::{Cursor, Point, UiId};

/// The hover text's last line on a row's label that a drag takes to the
/// panel, while the pane is open.
pub(crate) const ROW_TIP: &str = "Drag to the panel to expose it.";

/// Said once a drag begins from a display's row whose item has nowhere to
/// go on the surface the pane shows. A parameter's row says
/// [`CANNOT_CONTROL`], as a tile's control does.
pub(crate) const CANNOT_DISPLAY: &str = "This display cannot be exposed";

/// A row's label that a drag can take, as the model holds it.
pub(crate) struct Label<'a> {
    /// The label's UI ID.
    pub(crate) id: UiId,
    /// The row's Expose button for the enclosing surface, if it has one.
    pub(crate) exposure: Option<&'a ExposureRow>,
    /// Whether the label's hover text ends with [`ROW_TIP`].
    pub(crate) tip: &'a mut bool,
}

/// Every row label of `model` that has an Expose button for the enclosing
/// surface: the parameter rows and the rows under **Displays**.
pub(crate) fn labels(model: &mut Inspector) -> Vec<Label<'_>> {
    let (params, displays): (Vec<&mut ParamRow>, &mut Vec<DisplayRow>) = match model {
        Inspector::Module(m) => (m.params.iter_mut().collect(), &mut m.displays),
        Inspector::Slot(s) => {
            let rows = s.role_params.iter_mut().chain(&mut s.other_params);
            (rows.map(|(_, _, row)| row).collect(), &mut s.displays)
        }
        Inspector::SubPatch(s) => (s.params.iter_mut().map(|e| &mut e.row).collect(), &mut s.displays),
        _ => return Vec::new(),
    };
    let params = params.into_iter().map(|row| Label {
        id: ids::part(&row.ui, ids::LABEL),
        exposure: row.exposure.as_ref(),
        tip: &mut row.drag_tip,
    });
    let displays = displays.iter_mut().map(|row| Label {
        id: ids::part(&row.ui, ids::LABEL),
        exposure: row.exposure.as_ref(),
        tip: &mut row.drag_tip,
    });
    params.chain(displays).collect()
}

impl App {
    /// What a drop of the row behind `row` would expose: its one item, on
    /// the surface the pane shows.
    pub(crate) fn row_wanted(&self, row: &ExposureRow) -> Wanted {
        if let Some(why) = row.off {
            return Wanted::Cannot(why.to_string());
        }
        let cannot = || {
            let words = if row.display.is_some() {
                CANNOT_DISPLAY
            } else {
                CANNOT_CONTROL
            };
            words.to_string()
        };
        let mut wants = Wants::default();
        if !self.want_row(row, &mut wants) {
            return Wanted::Cannot(cannot());
        }
        self.wanted_of(wants, cannot)
    }

    /// Marks each label in `model` whose drag would expose something not
    /// on the panel yet, while the pane is open: only there does its hover
    /// text end with [`ROW_TIP`], as on a tile.
    pub(crate) fn set_row_tips(&self, model: &mut Inspector) {
        if !self.pane_open {
            return;
        }
        for label in labels(model) {
            let wants = label.exposure.map(|row| self.row_wanted(row));
            *label.tip = matches!(wants, Some(Wanted::Expose { .. }));
        }
    }

    /// The Expose button for the enclosing surface on the row whose label
    /// is `id`, if the inspector shows one. It reads the inspector's rows
    /// alone, with no tips and no chooser, since the pointer's shape asks
    /// for it on every turn while the pointer is over a label.
    fn row_exposure(&self, id: &UiId) -> Option<ExposureRow> {
        if !id.is_under(&crate::inspector::panel::inspector_id()) {
            return None;
        }
        let mut rows = self.inspector_rows();
        let label = labels(&mut rows).into_iter().find(|label| label.id == *id)?;
        label.exposure.cloned()
    }

    /// The row the drag under way carries, if it is a row's.
    fn dragged_row(&self) -> Option<ExposureRow> {
        match &self.session.pane.expose.as_ref()?.source {
            Source::Row(row) => Some(row.clone()),
            Source::Widgets(_) => None,
        }
    }

    /// The message for a drag from the label `id`. Start carries the row,
    /// read as the drag starts; the rest carry none and act on the row the
    /// drag holds, so an End or a Cancel always arrives, also when the
    /// inspector no longer shows the row. `None` for a Start on a label
    /// with no row to expose.
    pub(crate) fn row_dragged(&self, id: &UiId, phase: DragPhase, at: Option<Point>) -> Option<crate::Message> {
        let row = match phase {
            DragPhase::Start => Some(self.row_exposure(id)?),
            _ => None,
        };
        id.is_under(&crate::inspector::panel::inspector_id())
            .then_some(crate::Message::RowDrag(row, phase, at))
    }

    /// A drag of an inspector row is at `phase`, with the pointer at `at`,
    /// a window point, or `None` outside the window. `row` is the row on
    /// Start; after it the drag holds the row.
    pub(crate) fn row_drag(&mut self, row: Option<ExposureRow>, phase: DragPhase, at: Option<Point>) {
        let held = self.dragged_row();
        let Some(row) = row.or(held.clone()) else {
            return;
        };
        let source = Source::Row(row.clone());
        self.drop_change(|app| match phase {
            DragPhase::Start | DragPhase::Move => app.expose_drag_from(row.module, source, at),
            DragPhase::End => app.expose_drop_from(row.module, &source, at),
            DragPhase::Cancel { escape } => {
                if held.is_some() {
                    app.expose_cancel(escape);
                }
            }
        });
    }

    /// The pointer over the label `id`, or during its drag: the grab hand
    /// over a label whose drag the pane would take, and while dragging, the
    /// pointer the drop would give, the closed hand by default.
    pub(crate) fn row_drag_cursor(&self, id: &UiId, dragging: bool) -> Option<Cursor> {
        if dragging {
            let ours = self.session.pane.expose.as_ref().is_some_and(ExposeDrag::is_from_row);
            return ours.then(|| self.expose_cursor().unwrap_or(Cursor::Grabbing));
        }
        let row = self.row_exposure(id).filter(|_| self.pane_open)?;
        (!matches!(self.row_wanted(&row), Wanted::Cannot(_))).then_some(Cursor::Grab)
    }
}

impl ExposeDrag {
    /// True for a drag from an inspector row.
    fn is_from_row(&self) -> bool {
        matches!(self.source, Source::Row(_))
    }
}
