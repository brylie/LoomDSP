//! The field for typing an exact value on a one-number control. The canvas
//! draws it and takes every key while it is open, as it does for the select
//! list, so Backspace never deletes the module behind it. Spec:
//! `docs/design/panel-widgets.md`, Typing a value.

use super::*;
use crate::data_view::LaneForm;

/// Width of the field, in screen pixels.
pub(crate) const FIELD_WIDTH_PX: f32 = kudelma_style::DARK.canvas.typed_field.width;
/// Height of the field, in screen pixels: a pointer target.
pub(crate) const FIELD_HEIGHT_PX: f32 = kudelma_style::DARK.canvas.typed_field.height;
/// Text inside the field starts this far in, in screen pixels.
pub(crate) const FIELD_PADDING_PX: f32 = kudelma_style::DARK.canvas.typed_field.padding;
/// Size of the field's text, in screen pixels.
pub(crate) const FIELD_TEXT_PX: f32 = kudelma_style::DARK.canvas.typed_field.text;

/// The open field, on the focused control.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TypedField {
    /// The text and why it is not a value yet, as the inspector keeps it too.
    pub(crate) draft: TypedDraft,
    /// Where the caret is, as a byte index on a character boundary.
    pub(crate) caret: usize,
    /// Where the selection began, as a byte index.
    pub(crate) anchor: usize,
    /// The value text it opened with. Enter with this text changes nothing,
    /// because the text shown is rounded (panel-widgets.md, Typing a value).
    unchanged: Option<String>,
    /// The step grid's cell it sets, as lane and step, or `None` on a
    /// one-number control. Closing it puts the keys back on the cell.
    pub(crate) cell: Option<(usize, usize)>,
}

impl TypedField {
    /// A field opened by typing `text`: the caret after it, nothing
    /// selected. `check` says why a text is not a value.
    pub(super) fn typing(text: &str, check: impl FnOnce(&str) -> Result<(), String>) -> Self {
        Self {
            draft: TypedDraft::new(text.to_string(), check),
            caret: text.len(),
            anchor: text.len(),
            unchanged: None,
            cell: None,
        }
    }

    /// A field opened by Enter on a control showing `shown`: all of it
    /// selected, so a typed number replaces it, and Enter on it unchanged
    /// changes nothing. The text is checked at once, so a shown value that
    /// does not parse shows its reason as soon as the field opens.
    pub(super) fn opened(shown: String, check: impl FnOnce(&str) -> Result<(), String>) -> Self {
        Self {
            caret: shown.len(),
            anchor: 0,
            unchanged: Some(shown.clone()),
            draft: TypedDraft::new(shown, check),
            cell: None,
        }
    }

    /// The field set to a step grid's cell, as lane and step.
    fn on_cell(mut self, cell: (usize, usize)) -> Self {
        self.cell = Some(cell);
        self
    }

    /// Inserts typed text at the caret, or in place of the selected text.
    fn insert(&mut self, typed: &str) {
        self.clear_selected();
        self.draft.text.insert_str(self.caret, typed);
        self.caret += typed.len();
        self.anchor = self.caret;
    }

    /// The caret position one character before the caret.
    fn before(&self) -> usize {
        self.draft.text[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(at, _)| at)
    }

    /// The caret position one character after the caret.
    fn after(&self) -> usize {
        self.draft.text[self.caret..]
            .chars()
            .next()
            .map_or(self.caret, |c| self.caret + c.len_utf8())
    }

    /// The byte range covered by the selection.
    pub(crate) fn selection(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    /// Clears the selected text, if any. Returns true if it did.
    fn clear_selected(&mut self) -> bool {
        let range = self.selection();
        if range.is_empty() {
            return false;
        }
        self.caret = range.start;
        self.anchor = range.start;
        self.draft.text.replace_range(range, "");
        true
    }

    /// Moves the caret and ends the selection.
    fn move_to(&mut self, position: usize) {
        self.caret = position;
        self.anchor = position;
    }
}

/// True for the first character of a typed number: a digit, a minus sign, or
/// a decimal point, which a comma also is (panel-widgets.md, Typing a value).
pub(super) fn starts_a_number(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | ','))
}

/// Why text typed on a step grid's cell is not a value. It names the cell's
/// range, where a parameter's field says "Type a number" (panel-widgets.md,
/// Step grid, Context menu).
pub const CELL_NOT_A_NUMBER: &str = "Type a number from 0 to 1.";

/// The value text typed on a step grid's cell sets: a number from 0 to 1,
/// with a comma read as a decimal point, rounded to 1% and kept from 0 to 1
/// (panel-widgets.md, Step grid, Context menu).
pub fn cell_value(text: &str) -> Result<f32, &'static str> {
    let value: f32 = text.trim().replace(',', ".").parse().map_err(|_| CELL_NOT_A_NUMBER)?;
    if !value.is_finite() {
        return Err(CELL_NOT_A_NUMBER);
    }
    Ok(((value * 100.0).round() / 100.0).clamp(0.0, 1.0))
}

/// A cell's value as its field opens with it, and as a screen reader and
/// the hover text say it: two decimals.
pub fn cell_value_text(value: f32) -> String {
    format!("{value:.2}")
}

/// Why text typed on a cell in the Repeat view is not a repeat.
pub const REPEAT_NOT_A_NUMBER: &str = "Type a whole number from 1 to 4.";

/// The text a cell's field opens with in the view `shows`, from the cell's
/// `value` as that view reads it: a repeat as its whole number, anything
/// else with two decimals (panel-widgets.md, Step grid, Step attributes).
pub fn cell_field_text(shows: crate::GridAttribute, value: f32) -> String {
    match shows {
        crate::GridAttribute::Repeat => crate::repeat_of(value).to_string(),
        _ => cell_value_text(value),
    }
}

/// The value from 0 to 1 that text typed on a cell in the view `shows`
/// sets: a repeat from 1 to 4, rounded to a whole number and kept in that
/// range, or else a number from 0 to 1 ([`cell_value`]).
pub fn cell_field_value(shows: crate::GridAttribute, text: &str) -> Result<f32, &'static str> {
    if shows != crate::GridAttribute::Repeat {
        return cell_value(text);
    }
    let typed: f32 = text.trim().replace(',', ".").parse().map_err(|_| REPEAT_NOT_A_NUMBER)?;
    if !typed.is_finite() {
        return Err(REPEAT_NOT_A_NUMBER);
    }
    let repeat = typed.round().clamp(1.0, f32::from(crate::MOST_REPEAT)) as u8;
    Ok(crate::repeat_value(repeat))
}

/// Where the line with the reason for bad text goes: below the field, or above
/// it when there is no room below, and inside the canvas. `width` is what the
/// reason needs. A wider reason than the canvas is cut at its edge.
pub(crate) fn typed_reason_bounds(field: Rect, width: f32, bounds: Rect) -> Rect {
    let width = width.min(bounds.width);
    let below = field.y + FIELD_HEIGHT_PX + 2.0;
    let y = if below + FIELD_HEIGHT_PX <= bounds.y + bounds.height {
        below
    } else {
        field.y - FIELD_HEIGHT_PX - 2.0
    };
    let x = field.x.clamp(bounds.x, (bounds.x + bounds.width - width).max(bounds.x));
    Rect::new(Point::new(x, y), Size::new(width, FIELD_HEIGHT_PX))
}

impl CanvasModel<'_> {
    /// Applies a text request to the same editor the canvas keys edit.
    pub(super) fn edit_typed_request(&self, state: &mut CanvasInput, out: &mut Reaction) {
        let (key, request) = self.typed_request;
        if key == std::mem::replace(&mut state.typed_key, key) {
            return;
        }
        let Some(request) = request else { return };
        let (module, widget) = request.control;
        if state.focus.control() != Some(request.control) {
            return;
        }
        let Some(mut field) = state.focus.take_typing() else {
            return;
        };
        if request.text == field.draft.text {
            match &request.edit {
                super::TypedEdit::Select { anchor, caret }
                    if field.draft.text.is_char_boundary(*anchor) && field.draft.text.is_char_boundary(*caret) =>
                {
                    field.anchor = *anchor;
                    field.caret = *caret;
                }
                super::TypedEdit::Replace(text) if !text.chars().any(char::is_control) => {
                    field.insert(text);
                    field
                        .draft
                        .recheck(self.draft_check(module, widget, field.cell.is_some()));
                }
                _ => {}
            }
            out.redraw();
        }
        state.focus.open_typing(field);
    }

    /// The check for text typed on `widget` of `module`: why it is not a
    /// value, if it is not. Only the app knows the parameter, so it is the
    /// app's check (see [`CanvasModel::typed_check`]). On a step grid's
    /// `cell` it is the canvas's own: a number ([`cell_value`]). A crossing
    /// grid's cell takes a level, which the app checks.
    pub(super) fn draft_check(
        &self,
        module: u32,
        widget: usize,
        cell: bool,
    ) -> impl Fn(&str) -> Result<(), String> + '_ {
        let cell = cell && self.crossings_of(module, widget).is_none();
        move |text| {
            if cell && self.grid_bars(module, widget) {
                return crate::bar_field_value(text).map(|_| ()).map_err(str::to_string);
            }
            if cell {
                return cell_field_value(self.grid_shows(module, widget), text)
                    .map(|_| ())
                    .map_err(str::to_string);
            }
            self.typed_check
                .as_ref()
                .map_or(Ok(()), |check| check(module, widget, text))
        }
    }

    /// Opens the field on cell `(lane, step)` of the step grid at `widget`
    /// of `module`, holding its value, selected, as Enter on a knob opens
    /// it: the cell menu's "Set value…". Only a value or both cell that the
    /// lane draws has one. The keyboard is inside the grid on the cell.
    pub(super) fn open_cell_field(
        &self,
        state: &mut CanvasInput,
        (module, widget): (u32, usize),
        (lane, step): (usize, usize),
    ) {
        // A crossing's field takes its level, in its knob's words
        // (panel-widgets.md, Crossing grid, Context menu).
        if let Some((view, _)) = self.crossings_of(module, widget) {
            let cell = u16::try_from(view.cell(lane, step)).unwrap_or(u16::MAX);
            let Some(shown) = self.crossing_cell(module, widget, cell) else {
                return;
            };
            let field = TypedField::opened(shown.text.clone(), self.draft_check(module, widget, true));
            state.focus.open_typing(field.on_cell((lane, step)));
            return;
        }
        if !matches!(
            self.lane_form(module, widget, lane),
            Some(LaneForm::Values | LaneForm::Both)
        ) || step >= self.grid_drawn(module, widget, lane)
        {
            return;
        }
        let Some(cell) = self.shown_cell(module, widget, lane, step) else {
            return;
        };
        let gain = self
            .grid_parts(module, widget)
            .and_then(|(.., data)| data.gains.get(step).copied());
        let text = match gain {
            Some(gain) => crate::bar_field_text(gain),
            None => cell_field_text(self.grid_shows(module, widget), cell.value),
        };
        let field = TypedField::opened(text, self.draft_check(module, widget, true));
        state.focus.open_typing(field.on_cell((lane, step)));
    }

    /// Screen rectangle of the open field: at a fixed size, centred on its
    /// widget, or on its step grid's cell, and inside the canvas.
    pub(crate) fn typed_field_bounds(&self, state: &CanvasInput, bounds: Rect) -> Option<Rect> {
        let field = state.focus.typed()?;
        let (module, widget) = state.focus.control()?;
        let rect = match field.cell {
            Some((row, column)) if let Some((view, _)) = self.crossings_of(module, widget) => {
                self.crossing_rect(module, widget, view.cell(row, column))?
            }
            Some((lane, step)) => {
                let (view, origin, _) = self.grid_parts(module, widget)?;
                view.cell_rect(origin, lane, step)
            }
            None => self.scene.module(module)?.widget_bounds(widget)?,
        };
        let centre = state.camera.to_screen(rect.center());
        let x = (centre.x - FIELD_WIDTH_PX * 0.5).clamp(0.0, (bounds.width - FIELD_WIDTH_PX).max(0.0));
        let y = (centre.y - FIELD_HEIGHT_PX * 0.5).clamp(0.0, (bounds.height - FIELD_HEIGHT_PX).max(0.0));
        Some(Rect::new(Point::new(x, y), Size::new(FIELD_WIDTH_PX, FIELD_HEIGHT_PX)))
    }

    /// Opens the field on the focused control, holding its value, selected:
    /// Enter on any one-number control, and a click on a number. The focus
    /// must be on the control already.
    pub(super) fn open_shown_value(&self, state: &mut CanvasInput, module: u32, widget: usize) {
        let shown = self
            .values
            .and_then(|values| values.get(module, widget))
            .map_or_else(String::new, |value| value.text.clone());
        state
            .focus
            .open_typing(TypedField::opened(shown, self.draft_check(module, widget, false)));
    }

    /// Opens the field if this key starts one on the focused control: Enter,
    /// holding the value text, or the first character of a number. Not in MIDI
    /// learn mode, where digits do nothing and Enter arms, not with Command,
    /// Ctrl, or Alt, so those shortcuts keep their meaning, and not during a
    /// drag, whose next move would overwrite the typed value. Returns true if
    /// the key was used.
    pub(super) fn open_typed_field(
        &self,
        state: &mut CanvasInput,
        key: &Key,
        modifiers: Modifiers,
        text: Option<&str>,
        repeat: bool,
    ) -> bool {
        if self.learn.is_some()
            || modifiers.shortcut()
            || modifiers.control
            || modifiers.alt
            || !matches!(state.interaction, Interaction::Idle)
        {
            return false;
        }
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let is_number = self
            .scene
            .module(module)
            .and_then(|m| m.panel.widgets.get(widget))
            .is_some_and(|w| w.accepts_typed_value());
        if !is_number {
            return false;
        }
        if matches!(*key, Key::Enter) {
            // A held Enter must not open the field again after a commit.
            if !repeat {
                self.open_shown_value(state, module, widget);
            }
            return true;
        }
        match text.filter(|text| starts_a_number(text)) {
            Some(text) => {
                state
                    .focus
                    .open_typing(TypedField::typing(text, self.draft_check(module, widget, false)));
                true
            }
            None => false,
        }
    }

    /// A key while the field is open. It takes every key, so none acts behind
    /// it, except Tab, which closes the field and then moves focus as usual,
    /// and the keys that step, which close a field nothing was typed in and
    /// then step the control, as a spin button's do.
    /// The panic shortcut still works: it listens whatever has the keys.
    /// Returns true if the field used the key.
    pub(super) fn typed_field_key(
        &self,
        state: &mut CanvasInput,
        key: &Key,
        modifiers: Modifiers,
        text: Option<&str>,
        repeat: bool,
        out: &mut Reaction,
    ) -> bool {
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let Some(mut field) = state.focus.take_typing() else {
            return false;
        };
        match *key {
            Key::Tab => return false,
            Key::Up | Key::Down | Key::PageUp | Key::PageDown
                if field.cell.is_none() && field.unchanged.as_ref() == Some(&field.draft.text) =>
            {
                out.redraw();
                return false;
            }
            Key::Escape => {}
            Key::Enter if repeat => state.focus.open_typing(field),
            Key::Enter => match field.draft.submit(field.unchanged.as_deref()) {
                // Nothing was typed, so nothing changes.
                DraftSubmit::Unchanged => {}
                DraftSubmit::Blocked => state.focus.open_typing(field),
                DraftSubmit::Commit => match field.cell {
                    // A crossing's level, which the app reads.
                    Some((row, column)) if let Some((view, _)) = self.crossings_of(module, widget) => {
                        let cell = u16::try_from(view.cell(row, column)).unwrap_or(u16::MAX);
                        self.end_edit_group(out, true);
                        let (part, text) = (ControlPart::Level(cell), field.draft.text);
                        self.emit(
                            out,
                            CanvasEvent::TypedPart {
                                module,
                                widget,
                                part,
                                text,
                            },
                        );
                    }
                    // A cell's value is one step of its own
                    // (panel-widgets.md, Step grid, Context menu).
                    Some((lane, step)) => {
                        let shows = self.grid_shows(module, widget);
                        let typed = if self.grid_bars(module, widget) {
                            crate::bar_field_value(&field.draft.text)
                        } else {
                            cell_field_value(shows, &field.draft.text)
                        };
                        if let Ok(value) = typed {
                            self.end_edit_group(out, true);
                            self.emit(
                                out,
                                CanvasEvent::GridEdit {
                                    module,
                                    widget,
                                    edit: GridEdit::Value { lane, step, value },
                                    moving: false,
                                    shows,
                                },
                            );
                        }
                    }
                    None => self.emit(
                        out,
                        CanvasEvent::TypedValue {
                            module,
                            widget,
                            text: field.draft.text,
                        },
                    ),
                },
            },
            named_key => {
                match named_key {
                    Key::Backspace => {
                        if !field.clear_selected() && field.caret > 0 {
                            let at = field.before();
                            field.draft.text.remove(at);
                            field.move_to(at);
                        }
                    }
                    Key::Delete => {
                        if !field.clear_selected() && field.caret < field.draft.text.len() {
                            field.draft.text.remove(field.caret);
                        }
                    }
                    Key::Left => {
                        let range = field.selection();
                        field.move_to(if range.is_empty() { field.before() } else { range.start });
                    }
                    Key::Right => {
                        let range = field.selection();
                        field.move_to(if range.is_empty() { field.after() } else { range.end });
                    }
                    Key::Home => field.move_to(0),
                    Key::End => field.move_to(field.draft.text.len()),
                    _ if modifiers.shortcut() || modifiers.control || modifiers.alt => {}
                    _ => {
                        if let Some(typed) = text.filter(|typed| !typed.chars().any(char::is_control)) {
                            field.insert(typed);
                        }
                    }
                }
                field
                    .draft
                    .recheck(self.draft_check(module, widget, field.cell.is_some()));
                state.focus.open_typing(field);
            }
        }
        out.redraw();
        out.take();
        true
    }

    /// The pointer and window events that close the field. A press outside it,
    /// the wheel, and the window losing focus each close it with no change,
    /// and still do their normal work. A press on it is used up. Returns true
    /// if the field used the event.
    pub(super) fn typed_field_event(
        &self,
        state: &mut CanvasInput,
        event: &Event,
        bounds: Rect,
        screen: Option<Point>,
        out: &mut Reaction,
    ) -> bool {
        if state.focus.typed().is_none() {
            return false;
        }
        match event {
            Event::Pointer(PointerEvent::Pressed(_)) => {
                let inside = self
                    .typed_field_bounds(state, bounds)
                    .zip(screen)
                    .is_some_and(|(rect, at)| rect.contains(at));
                if inside {
                    out.take();
                    return true;
                }
                state.focus.close_typing();
                out.redraw();
                false
            }
            Event::Pointer(PointerEvent::Scrolled(_)) | Event::WindowUnfocused => {
                state.focus.close_typing();
                out.redraw();
                false
            }
            _ => false,
        }
    }
}
