//! A crossing grid under the keys (panel-widgets.md, Crossing grid,
//! Keyboard): one focus stop, with a cell cursor inside it, as a step
//! grid's. The cursor uses the step grid's cell focus: its lane is the
//! row, and its step the column.

use super::focus::GridFocus;
use super::overlay::playing::Marks;
use super::panel_input::KeyPress;
use super::*;

/// What the status line says over a crossing grid's cell.
pub const POINTER_HINT: &str = "Click to mute. Drag up or down to change the level. Double-click to reset.";
/// What it says over the grid in MIDI learn mode, where a press arms
/// nothing (panel-widgets.md, Crossing grid, MIDI learn).
pub const LEARN_HINT: &str = "Each crossing has a level and a mute. Arm each one in the inspector.";
/// What it says on the focused cell, inside the grid.
pub const KEYS_HINT: &str = "Space mutes. Enter changes the level. Delete resets.";
/// What it says while the focused cell's level is grabbed.
pub const GRAB_HINT: &str = "Arrows change the level, Shift for finer. Enter or Escape lets go.";

/// The status line over a crossing grid, by whether learn mode is on.
pub(super) fn pointer_hint(learning: bool) -> &'static str {
    if learning { LEARN_HINT } else { POINTER_HINT }
}

/// The status line on the focused cell, by whether its level is grabbed.
/// In learn mode the keys arm nothing, so it says what the pointer's hint
/// says: arm each crossing in the inspector.
pub(super) fn keys_hint(grab: bool, learning: bool) -> &'static str {
    match (learning, grab) {
        (true, _) => LEARN_HINT,
        (false, true) => GRAB_HINT,
        (false, false) => KEYS_HINT,
    }
}

impl CanvasModel<'_> {
    /// Handles a key on the focused crossing grid. Returns true when the
    /// grid took the key.
    pub(super) fn crossing_keys(
        &self,
        state: &mut CanvasInput,
        press: KeyPress<'_>,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        let KeyPress {
            key, modifiers, repeat, ..
        } = press;
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let Some((view, _)) = self.crossings_of(module, widget) else {
            return false;
        };
        let (rows, columns) = (view.rows.len(), view.columns.len());
        // The focus is on a crossing, and stays on it when the grid turns.
        // The keys move on screen, from where its cell is drawn now
        // (panel-widgets.md, Crossing grid, Keyboard).
        let turned = self.crossing_rotation(module, widget) % columns.max(1);
        let crossing_column = |screen: usize| (screen + columns - turned) % columns;
        let command = modifiers.shortcut();
        if modifiers.alt || rows == 0 || columns == 0 {
            return false;
        }
        // In learn mode Space and Enter are learn's, which arms nothing on
        // the grid and says to use the inspector (panel-widgets.md,
        // Crossing grid, MIDI learn).
        if self.learn.is_some() && matches!(key, Key::Space | Key::Enter) {
            return false;
        }
        let Some(cell) = state.focus.grid_cell() else {
            return match *key {
                Key::Enter if !command => {
                    if !repeat {
                        // Back on the cell the keyboard left, or the first.
                        let (row, column) = state
                            .grid_moved
                            .filter(|(m, w, ..)| (*m, *w) == (module, widget))
                            .map(|(_, _, lane, step)| (lane, step))
                            .or_else(|| self.current_cell(module, widget))
                            .unwrap_or((0, crossing_column(0)));
                        let (lane, step) = (row.min(rows - 1), column.min(columns - 1));
                        state.focus.set(module, widget, true);
                        state.focus.set_grid_cell(Some(GridFocus {
                            lane,
                            step,
                            grab: false,
                        }));
                        state.grid_moved = Some((module, widget, lane, step));
                    }
                    true
                }
                // An arrow on the grid never moves the tile.
                Key::Up | Key::Down | Key::Left | Key::Right if !command => true,
                _ => false,
            };
        };
        let index = u16::try_from(view.cell(cell.lane, cell.step)).unwrap_or(u16::MAX);
        if cell.grab {
            return self.crossing_grab_keys(state, (module, widget, index), cell, press, now, out);
        }
        let go = |state: &mut CanvasInput, out: &mut Reaction, lane: usize, step: usize| {
            if (lane, step) != (cell.lane, cell.step) {
                // Edits on two cells are two undo steps.
                self.end_edit_group(out, true);
                state.focus.set_grid_cell(Some(GridFocus {
                    lane,
                    step,
                    grab: false,
                }));
            }
        };
        // The compact keyboard's Home, End, and Page keys (Cmd on a Mac).
        let (key, command) = match *key {
            Key::Left if command => (&Key::Home, false),
            Key::Right if command => (&Key::End, false),
            Key::Up if command => (&Key::PageUp, false),
            Key::Down if command => (&Key::PageDown, false),
            _ => (key, command),
        };
        let (row, column) = (cell.lane, (cell.step + turned) % columns);
        // The arrows stop at the ends: they do not wrap.
        let target = match *key {
            Key::Up => Some((row.saturating_sub(1), column)),
            Key::Down => Some(((row + 1).min(rows - 1), column)),
            Key::Left => Some((row, column.saturating_sub(1))),
            Key::Right => Some((row, (column + 1).min(columns - 1))),
            Key::Home if command => Some((0, 0)),
            Key::End if command => Some((rows - 1, columns - 1)),
            Key::Home => Some((row, 0)),
            Key::End => Some((row, columns - 1)),
            Key::PageUp => Some((0, column)),
            Key::PageDown => Some((rows - 1, column)),
            _ => None,
        };
        if let Some((lane, step)) = target {
            go(state, out, lane, crossing_column(step));
            return true;
        }
        match *key {
            Key::Tab => {
                state.focus.set_grid_cell(None);
                false
            }
            // A held Escape's repeats do nothing, so the press that let go
            // of a grab does not leave the grid too.
            Key::Escape if !command => {
                if !repeat {
                    state.focus.set_grid_cell(None);
                }
                true
            }
            // Space mutes, once a press.
            Key::Space if !command => {
                if !repeat {
                    self.end_edit_group(out, true);
                    let muted = self.part_position(module, widget, ControlPart::Mute(index)) >= 0.5;
                    let position = if muted { 0.0 } else { 1.0 };
                    self.set_part(out, module, widget, ControlPart::Mute(index), position);
                }
                true
            }
            // Enter grabs the level.
            Key::Enter if !command => {
                if !repeat {
                    self.end_edit_group(out, true);
                    state.focus.set_grid_cell(Some(GridFocus { grab: true, ..cell }));
                }
                true
            }
            // Delete resets the cell, as a double-click does; it never
            // reaches the canvas, so it never deletes the module.
            Key::Delete | Key::Backspace if !command => {
                if !repeat {
                    self.end_edit_group(out, true);
                    let part = ControlPart::Level(index);
                    self.emit(out, CanvasEvent::ResetControl { module, widget, part });
                }
                true
            }
            // Taken while inside, as on a step grid, so they never reach
            // the canvas.
            Key::Character(c) if !command && matches!(c.to_ascii_lowercase(), '+' | '=' | 'g') => true,
            _ => false,
        }
    }

    /// The keys on a grabbed cell: the arrows step its level as its knob's
    /// do, 1% a press and 0.1% with Shift, and Enter or Escape lets go.
    /// The presses are one undo step.
    fn crossing_grab_keys(
        &self,
        state: &mut CanvasInput,
        (module, widget, index): (u32, usize, u16),
        cell: GridFocus,
        press: KeyPress<'_>,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        match *press.key {
            // A held key's repeats are taken and do nothing, so holding
            // Enter does not grab and let go at once, and holding Escape
            // lets go without leaving the grid as well.
            Key::Enter | Key::Escape if !press.modifiers.shortcut() => {
                if !press.repeat {
                    self.end_edit_group(out, true);
                    state.focus.set_grid_cell(Some(GridFocus { grab: false, ..cell }));
                }
                true
            }
            named @ (Key::Up | Key::Down | Key::Left | Key::Right) if !press.modifiers.shortcut() => {
                let part = ControlPart::Level(index);
                let position = self.part_position(module, widget, part);
                let up = matches!(named, Key::Up | Key::Right);
                let next = crate::controls::knob_step(position, up, press.modifiers.shift, 0);
                self.arrow_step(now, out);
                if next != position {
                    self.set_part(out, module, widget, part, next);
                }
                true
            }
            // Tab lets go and leaves.
            Key::Tab => {
                self.end_edit_group(out, true);
                state.focus.set_grid_cell(None);
                false
            }
            // A shortcut passes, so undo and save still answer during a
            // grab. A plain key is taken, so it never reaches the canvas:
            // Delete never deletes the module.
            _ => !press.modifiers.shortcut(),
        }
    }
}

impl CanvasModel<'_> {
    /// The focus ring of the cell the keyboard is on, just outside the
    /// cell's edge, so the cell's number keeps its room, and twice as wide
    /// during a grab. `px` is one screen pixel in world units.
    pub(super) fn crossing_focus(
        &self,
        (view, rect, rotation): (&crate::CrossingsView, Rect, usize),
        cell: GridFocus,
        px: f32,
    ) -> Marks {
        let p = self.style;
        let width = p.canvas.part_focus_ring_width * px * if cell.grab { 2.0 } else { 1.0 };
        let radius = p.canvas.controls.cell_radius;
        let bound = crate::crossings::cell_rect(rect, view, view.cell(cell.lane, cell.step), rotation, p);
        Marks {
            shapes: vec![super::overlay::marks::ring(
                bound.expand(width),
                radius + width,
                width,
                p.canvas.part_focus_ring,
            )],
            ..Marks::default()
        }
    }
}

#[cfg(test)]
mod tests;
