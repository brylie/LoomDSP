//! Which control has the keyboard, and what the keys do there.
//!
//! Keyboard focus is one value: nothing, or one control in one mode. A
//! control is browsed (the arrows change its value), inside a range with a
//! part picked (panel-widgets.md, rule 4), showing its open choice list, or
//! taking a typed value. One control cannot be in two modes, and a mode
//! cannot belong to a control other than the focused one. A new widget with
//! its own keyboard adds a [`FocusMode`] variant.
//!
//! The scene and the selection come from the app, so a focused control can
//! still vanish, be hidden by a mode, or lose its selection between two
//! events. [`CanvasModel::reconcile_focus`] brings a mode that no longer
//! fits back to browsing, on every event. Plain focus is checked only when a
//! key arrives, in `focus_keys`, so reselecting a module before any key
//! press keeps its focus.

use super::select_popup::{SelectPopup, select_rows};
use super::typed_field::TypedField;
use super::*;

/// Keyboard focus on the canvas.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) enum FocusState {
    /// No control has the keys.
    #[default]
    None,
    /// One control has the keys.
    Control(FocusedControl),
}

/// The focused control and what the keys do on it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FocusedControl {
    /// The module's ID.
    pub(super) module: u32,
    /// The widget's index in the module's panel.
    pub(super) widget: usize,
    /// True when Tab or Enter gave the focus, so the focus ring and hover
    /// text show. A click also focuses a control, but the pointer is on it
    /// then.
    pub(super) via_tab: bool,
    /// What the keys do on it.
    pub(super) mode: FocusMode,
}

/// What the keys do on the focused control.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum FocusMode {
    /// The arrows change the value.
    Browse,
    /// The keyboard is inside a range, with a part picked (panel-widgets.md,
    /// rule 4).
    RangePart(RangePart),
    /// The control's choice list is open.
    Popup(SelectPopup),
    /// A field for a typed value is open over the control.
    Typing(TypedField),
    /// The keyboard is inside a face with several handles, with one picked,
    /// or a press picked a handle (module-faces.md, A face as a focus
    /// stop). A face with one handle, browsed, moves it with the arrows.
    Face(FaceFocus),
    /// The keyboard is inside a step grid, on one cell (panel-widgets.md,
    /// Step grid, Keyboard).
    Grid(GridFocus),
    /// The keyboard is on a step grid's "+" cell, which is no step
    /// (panel-widgets.md, Step grid, The + cell).
    AddStep,
    /// The roving key of a Keys widget, from C (panel-widgets.md, Keys), or
    /// the roving square of rule squares, from the left (Rule squares).
    /// The widget has no inside mode: this is set on a press or an arrow,
    /// and browsing a Keys widget means its key last used.
    Keys(u8),
    /// The keyboard or a press picked a point or a segment of a curve
    /// (panel-widgets.md, Curve, Keyboard).
    Curve(CurveFocus),
}

/// The point or segment of a curve that is selected, and whether the
/// arrows change it (a grab) or move between parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CurveFocus {
    /// A point or a segment, never empty space.
    pub(super) part: CurvePart,
    /// True while a grab lets the arrows move the point or bend the
    /// segment.
    pub(super) grab: bool,
}

/// The cell of a step grid the keyboard is on, inside it, and whether the
/// arrows change its value (a grab) or move between cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GridFocus {
    /// The lane, top first.
    pub(super) lane: usize,
    /// The step, from the lane's first.
    pub(super) step: usize,
    /// True while a grab lets the arrows change a value cell.
    pub(super) grab: bool,
}

/// The handle of a face the keyboard or a press picked, and whether the
/// arrows move it (a grab) or move between handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FaceFocus {
    /// The handle's index in the face's handles.
    pub(super) handle: usize,
    /// True while a grab lets the arrows move the handle, inside a face
    /// with several handles (panel-widgets.md, rule 4).
    pub(super) grab: bool,
}

/// The part of a range the keyboard has picked, inside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RangePart {
    /// 0 is the low handle, 1 the band, and 2 the high handle.
    pub(super) part: u8,
    /// How the arrows change the part while it is grabbed.
    pub(super) grab: Option<RangeGrab>,
}

impl FocusState {
    /// Focus on one control in one mode.
    pub(super) fn at(module: u32, widget: usize, via_tab: bool, mode: FocusMode) -> Self {
        Self::Control(FocusedControl {
            module,
            widget,
            via_tab,
            mode,
        })
    }

    /// The focused control: module ID and widget index.
    pub(super) fn control(&self) -> Option<(u32, usize)> {
        match self {
            Self::Control(c) => Some((c.module, c.widget)),
            Self::None => None,
        }
    }

    /// The focused control, when Tab or Enter gave it the focus.
    pub(super) fn tab_control(&self) -> Option<(u32, usize)> {
        match self {
            Self::Control(c) if c.via_tab => Some((c.module, c.widget)),
            _ => None,
        }
    }

    /// Focuses a control, browsing.
    pub(super) fn set(&mut self, module: u32, widget: usize, via_tab: bool) {
        *self = Self::Control(FocusedControl {
            module,
            widget,
            via_tab,
            mode: FocusMode::Browse,
        });
    }

    /// Takes the focus from every control.
    pub(super) fn clear(&mut self) {
        *self = Self::None;
    }

    /// What the keys do on the focused control.
    pub(super) fn mode(&self) -> Option<&FocusMode> {
        match self {
            Self::Control(c) => Some(&c.mode),
            Self::None => None,
        }
    }

    /// A key was used on the focused control, so its focus ring shows, even
    /// when a press gave it the focus.
    pub(super) fn keyed(&mut self) {
        if let Self::Control(c) = self {
            c.via_tab = true;
        }
    }

    /// A pointer press on the canvas: the focus is now the pointer's, and
    /// the keyboard leaves a range's inside and lets go of its grab
    /// (panel-widgets.md, rule 4). An open list or field has already taken
    /// or closed on the press.
    pub(super) fn pressed(&mut self) {
        if let Self::Control(c) = self {
            c.via_tab = false;
            if matches!(
                c.mode,
                FocusMode::RangePart(_) | FocusMode::Face(_) | FocusMode::Curve(_)
            ) {
                c.mode = FocusMode::Browse;
            }
        }
    }

    /// The picked handle, inside a face.
    pub(super) fn face_handle(&self) -> Option<FaceFocus> {
        match self.mode() {
            Some(FocusMode::Face(face)) => Some(*face),
            _ => None,
        }
    }

    /// Goes inside the focused face with this handle picked, or with `None`
    /// leaves it. Nothing changes with no focus.
    pub(super) fn set_face_handle(&mut self, face: Option<FaceFocus>) {
        if let Self::Control(c) = self
            && matches!(c.mode, FocusMode::Browse | FocusMode::Face(_))
        {
            c.mode = face.map_or(FocusMode::Browse, FocusMode::Face);
        }
    }

    /// The roving key of the focused Keys widget, if a press or an arrow
    /// set one.
    pub(super) fn piano_key(&self) -> Option<u8> {
        match self.mode() {
            Some(FocusMode::Keys(key)) => Some(*key),
            _ => None,
        }
    }

    /// Puts the roving key of the focused Keys widget on `key`. Nothing
    /// changes with no focus, or with a list or field open.
    pub(super) fn set_piano_key(&mut self, key: u8) {
        if let Self::Control(c) = self
            && matches!(c.mode, FocusMode::Browse | FocusMode::Keys(_))
        {
            c.mode = FocusMode::Keys(key);
        }
    }

    /// The cell the keyboard is on, inside a step grid.
    pub(super) fn grid_cell(&self) -> Option<GridFocus> {
        match self.mode() {
            Some(FocusMode::Grid(cell)) => Some(*cell),
            _ => None,
        }
    }

    /// Goes inside the focused step grid on this cell, or with `None`
    /// leaves it. Nothing changes with no focus, or with a list or field
    /// open.
    pub(super) fn set_grid_cell(&mut self, cell: Option<GridFocus>) {
        if let Self::Control(c) = self
            && matches!(c.mode, FocusMode::Browse | FocusMode::Grid(_) | FocusMode::AddStep)
        {
            c.mode = cell.map_or(FocusMode::Browse, FocusMode::Grid);
        }
    }

    /// True while the keyboard is on a step grid's "+" cell.
    pub(super) fn on_add_step(&self) -> bool {
        matches!(self.mode(), Some(FocusMode::AddStep))
    }

    /// Goes onto the focused step grid's "+" cell. Nothing changes with no
    /// focus, or with a list or field open.
    pub(super) fn set_add_step(&mut self) {
        if let Self::Control(c) = self
            && matches!(c.mode, FocusMode::Browse | FocusMode::Grid(_))
        {
            c.mode = FocusMode::AddStep;
        }
    }

    /// The selected point or segment, inside a curve.
    pub(super) fn curve_part(&self) -> Option<CurveFocus> {
        match self.mode() {
            Some(FocusMode::Curve(part)) => Some(*part),
            _ => None,
        }
    }

    /// Selects this part of the focused curve, or with `None` leaves it.
    /// Nothing changes with no focus, or with a list or field open.
    pub(super) fn set_curve_part(&mut self, part: Option<CurveFocus>) {
        if let Self::Control(c) = self
            && matches!(c.mode, FocusMode::Browse | FocusMode::Curve(_))
        {
            c.mode = part.map_or(FocusMode::Browse, FocusMode::Curve);
        }
    }

    /// The picked part, while the keyboard is inside a range.
    pub(super) fn range_part(&self) -> Option<RangePart> {
        match self.mode() {
            Some(FocusMode::RangePart(part)) => Some(*part),
            _ => None,
        }
    }

    /// Goes inside the focused range with this part picked, or with `None`
    /// leaves it. Nothing changes with no focus, or with a list or field
    /// open.
    pub(super) fn set_range_part(&mut self, part: Option<RangePart>) {
        if let Self::Control(c) = self
            && matches!(c.mode, FocusMode::Browse | FocusMode::RangePart(_))
        {
            c.mode = part.map_or(FocusMode::Browse, FocusMode::RangePart);
        }
    }

    /// The open choice list.
    pub(super) fn popup(&self) -> Option<&SelectPopup> {
        match self.mode() {
            Some(FocusMode::Popup(popup)) => Some(popup),
            _ => None,
        }
    }

    /// The open choice list, to change.
    pub(super) fn popup_mut(&mut self) -> Option<&mut SelectPopup> {
        match self {
            Self::Control(FocusedControl {
                mode: FocusMode::Popup(popup),
                ..
            }) => Some(popup),
            _ => None,
        }
    }

    /// Opens a control's choice list. The control takes the focus, and keeps
    /// how it got it if it had it already.
    pub(super) fn open_popup(&mut self, module: u32, widget: usize, popup: SelectPopup) {
        let via_tab = matches!(self, Self::Control(c) if (c.module, c.widget) == (module, widget) && c.via_tab);
        *self = Self::Control(FocusedControl {
            module,
            widget,
            via_tab,
            mode: FocusMode::Popup(popup),
        });
    }

    /// Closes the open choice list, if one is open. The control keeps the
    /// focus.
    pub(super) fn close_popup(&mut self) {
        if let Self::Control(c) = self
            && matches!(c.mode, FocusMode::Popup(_))
        {
            c.mode = FocusMode::Browse;
        }
    }

    /// The open field for a typed value.
    pub(super) fn typed(&self) -> Option<&TypedField> {
        match self.mode() {
            Some(FocusMode::Typing(field)) => Some(field),
            _ => None,
        }
    }

    /// Opens a field for a typed value on the focused control. Nothing
    /// happens with no focus.
    pub(super) fn open_typing(&mut self, field: TypedField) {
        if let Self::Control(c) = self {
            c.mode = FocusMode::Typing(field);
        }
    }

    /// Takes the open field out, leaving the control browsed, or a step
    /// grid's cell field's keys inside on its cell. Put it back with
    /// [`FocusState::open_typing`] to keep it open.
    pub(super) fn take_typing(&mut self) -> Option<TypedField> {
        let Self::Control(c) = self else {
            return None;
        };
        match std::mem::replace(&mut c.mode, FocusMode::Browse) {
            FocusMode::Typing(field) => {
                if let Some((lane, step)) = field.cell {
                    c.mode = FocusMode::Grid(GridFocus {
                        lane,
                        step,
                        grab: false,
                    });
                }
                Some(field)
            }
            other => {
                c.mode = other;
                None
            }
        }
    }

    /// Closes the open field, if one is open, with no change. The control
    /// keeps the focus.
    pub(super) fn close_typing(&mut self) {
        let _ = self.take_typing();
    }

    /// True while a choice list or a field is open over the canvas. Hover
    /// text waits for it to close.
    pub(super) fn has_overlay(&self) -> bool {
        matches!(self.mode(), Some(FocusMode::Popup(_) | FocusMode::Typing(_)))
    }
}

impl CanvasModel<'_> {
    /// Brings a mode that no longer fits its control back to browsing. This
    /// runs on every event, redraws too, so a control hidden and shown again
    /// between two key presses does not keep its list, field, or grab.
    ///
    /// - Inside a range ends when the range has gone or been hidden, or its
    ///   module is no longer the one selected (panel-widgets.md, rule 4).
    /// - A choice list closes when its control has gone or been hidden. The
    ///   event that found it goes on to normal handling, so a stale list
    ///   never swallows it. A canvas that has grown can show more rows, so
    ///   the scroll comes back too, or the list would end in blank rows that
    ///   pick a wrong value.
    /// - A typed field closes, with no change, when its control has gone or
    ///   been hidden, its module is no longer the one selected, or MIDI
    ///   learn starts. A step grid's cell field stays open in learn mode,
    ///   as the grid's keys work there, and closes onto its cell when the
    ///   lane no longer draws it; the rule for inside the grid then
    ///   applies.
    /// - Inside a step grid ends when the grid has gone or been hidden, its
    ///   module is no longer the one selected, or its lane draws no cell. A
    ///   cell past a lane made shorter moves to the lane's last drawn cell,
    ///   and lets go of its grab.
    pub(super) fn reconcile_focus(&self, state: &mut CanvasInput) {
        let height = state.size.height;
        let FocusState::Control(focused) = &mut state.focus else {
            return;
        };
        if let FocusMode::Typing(field) = &focused.mode
            && let Some((lane, step)) = field.cell
            && self.crossings_of(focused.module, focused.widget).is_none()
            && step >= self.grid_drawn(focused.module, focused.widget, lane)
        {
            focused.mode = FocusMode::Grid(GridFocus {
                lane,
                step,
                grab: false,
            });
        }
        let widget = self
            .scene
            .module(focused.module)
            .and_then(|module| module.panel.widgets.get(focused.widget))
            .filter(|widget| !widget.hidden);
        let selected = self.selection.len() == 1 && self.selection.contains(&focused.module);
        // A handle a mode hides hands its focus, and its grab, to the
        // handle that takes its place, where it has one (module-faces.md,
        // The taps face, The handles).
        if let FocusMode::Face(face) = &mut focused.mode
            && selected
            && !self.handle_shown(focused.module, focused.widget, face.handle)
            && let Some(alternate) = self
                .scene
                .module(focused.module)
                .and_then(|module| module.panel.widgets.get(focused.widget)?.face())
                .and_then(|view| view.handles.get(face.handle)?.alternate)
                .filter(|&alternate| self.handle_shown(focused.module, focused.widget, alternate))
        {
            face.handle = alternate;
        }
        let fits = match &focused.mode {
            FocusMode::Browse => true,
            FocusMode::RangePart(_) => {
                selected && widget.is_some_and(|widget| matches!(widget.kind, WidgetViewKind::Range { .. }))
            }
            FocusMode::Popup(_) => widget.is_some_and(|widget| matches!(widget.kind, WidgetViewKind::Select { .. })),
            FocusMode::Typing(field) if field.cell.is_some() => {
                selected
                    && widget.is_some_and(|widget| {
                        matches!(widget.kind, WidgetViewKind::Grid(_) | WidgetViewKind::Crossings(_))
                    })
            }
            FocusMode::Typing(_) => {
                self.learn.is_none() && selected && widget.is_some_and(|widget| widget.number_steps().is_some())
            }
            // A handle a mode hides hands its focus to the face
            // (module-faces.md, A face as a focus stop).
            FocusMode::Face(face) => selected && self.handle_shown(focused.module, focused.widget, face.handle),
            // A cell stays inside while its grid shows on the selected tile,
            // in learn mode too: a lane made shorter moves it below.
            FocusMode::Grid(cell) => {
                selected
                    && widget.is_some_and(|widget| match &widget.kind {
                        WidgetViewKind::Grid(_) => self.grid_drawn(focused.module, focused.widget, cell.lane) > 0,
                        // A crossing grid's cursor: its lane is the row.
                        WidgetViewKind::Crossings(view) => {
                            cell.lane < view.rows.len() && cell.step < view.columns.len()
                        }
                        _ => false,
                    })
            }
            FocusMode::AddStep => selected && self.add_step_at(focused.module, focused.widget).is_some(),
            FocusMode::Keys(_) => {
                widget.is_some_and(|widget| matches!(widget.kind, WidgetViewKind::Keys | WidgetViewKind::Cases))
            }
            // A part stays selected while its curve shows on the selected
            // tile with data: one moved past the end moves below.
            FocusMode::Curve(_) => {
                selected
                    && widget.is_some_and(|widget| matches!(widget.kind, WidgetViewKind::Curve(_)))
                    && self.curve_points(focused.module, focused.widget) >= 2
            }
        };
        if !fits {
            focused.mode = FocusMode::Browse;
        }
        // A lane made shorter by an edit or an undo ends a grab on a cell it
        // no longer draws, and the keyboard moves to its last drawn cell
        // (panel-widgets.md, Step grid, Keyboard). A crossing grid's cells
        // never shorten.
        if let FocusMode::Grid(cell) = &mut focused.mode
            && self.crossings_of(focused.module, focused.widget).is_none()
        {
            let drawn = self.grid_drawn(focused.module, focused.widget, cell.lane);
            if cell.step >= drawn {
                cell.step = drawn - 1;
                cell.grab = false;
            }
        }
        // A point removed, or an undo, may leave the part past the curve's
        // end: it moves to the last part of its kind and lets go of its
        // grab.
        if let FocusMode::Curve(focus) = &mut focused.mode {
            let points = self.curve_points(focused.module, focused.widget);
            let last = match focus.part {
                CurvePart::Point(i) if i >= points => Some(CurvePart::Point(points - 1)),
                CurvePart::Segment(i) if i + 1 >= points => Some(CurvePart::Segment(points - 2)),
                _ => None,
            };
            if let Some(last) = last {
                focus.part = last;
                focus.grab = false;
            }
        }
        if let FocusMode::Popup(popup) = &mut focused.mode {
            let count = self.list_rows(focused.module, focused.widget, popup.kept).len();
            popup.scroll = popup.scroll.min(count.saturating_sub(select_rows(height, count)));
        }
    }
    /// Moves focus within the selected tile when a mode hides its control.
    /// Ties favour the next control in panel order.
    pub(super) fn relocate_hidden_focus(&self, state: &mut CanvasInput) -> bool {
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let Some(tile) = self
            .scene
            .module(module)
            .filter(|_| self.selection.len() == 1 && self.selection.contains(&module))
        else {
            return false;
        };
        if !tile.panel.widgets.get(widget).is_some_and(|w| w.hidden) {
            return false;
        }
        let next = super::panel_input::focusable(&tile.panel)
            .into_iter()
            .min_by_key(|&other| (other.abs_diff(widget), other < widget));
        state.focus.clear();
        if let Some(next) = next {
            state.focus.set(module, next, true);
            state.focus_first = true;
        }
        true
    }
}

#[cfg(test)]
mod tests;
