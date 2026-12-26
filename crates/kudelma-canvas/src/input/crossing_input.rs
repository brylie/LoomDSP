//! A crossing grid under the pointer (panel-widgets.md, Crossing grid,
//! Pointer): a click flips a cell's mute, a drag up or down moves its
//! level, a double-click resets both, and Escape puts a drag back.

use super::*;
use crate::scene::WidgetViewKind;

/// How far the pointer travels, on screen, to move a level over its whole
/// mapping. Shift makes it ten times finer, as on a knob.
const TRAVEL: f32 = 200.0;

/// A press on a crossing grid's cell, from the press to the release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossingPress {
    /// Module ID of the tile.
    pub module: u32,
    /// The grid's index in the module's panel widgets.
    pub widget: usize,
    /// The pressed cell, counted row by row.
    pub cell: u16,
    /// Where the press was, on screen.
    pub start: Point,
    /// The pointer's height on screen at the last move.
    pub last: f32,
    /// True once the pointer has gone past the click slop: a drag of the
    /// level, not a click on the mute.
    pub moved: bool,
    /// The level's value at the press, which Escape puts back exactly.
    pub before: f32,
    /// The level's position on its mapping now, from 0 to 1.
    pub position: f32,
}

impl CanvasModel<'_> {
    /// The crossing grid `widget` of tile `module`, and where it is drawn.
    pub(super) fn crossings_of(&self, module: u32, widget: usize) -> Option<(&crate::CrossingsView, Rect)> {
        let tile = self.scene.module(module)?;
        let WidgetViewKind::Crossings(view) = &tile.panel.widgets.get(widget)?.kind else {
            return None;
        };
        Some((view, tile.widget_bounds(widget)?))
    }

    /// The rotation the crossing grid `widget` of tile `module` draws at:
    /// its pointer and keys go by the layout drawn (panel-widgets.md,
    /// Crossing grid, Rotation).
    pub(super) fn crossing_rotation(&self, module: u32, widget: usize) -> usize {
        crate::crossings::rotation(self.values.and_then(|values| values.get(module, widget)))
    }

    /// Where crossing `crossing` of the grid `widget` of tile `module` is
    /// drawn now.
    pub(super) fn crossing_rect(&self, module: u32, widget: usize, crossing: usize) -> Option<Rect> {
        let (view, rect) = self.crossings_of(module, widget)?;
        let rotation = self.crossing_rotation(module, widget);
        Some(crate::crossings::cell_rect(rect, view, crossing, rotation, self.style))
    }

    /// The crossing drawn under `world` on the grid `widget` of tile
    /// `module`, if any.
    pub(super) fn crossing_under(&self, module: u32, widget: usize, world: Point) -> Option<usize> {
        let (view, rect) = self.crossings_of(module, widget)?;
        let rotation = self.crossing_rotation(module, widget);
        crate::crossings::cell_at(rect, view, world, rotation, self.style)
    }

    /// The state of cell `cell` of the crossing grid `widget`, as drawn.
    pub(super) fn crossing_cell(&self, module: u32, widget: usize, cell: u16) -> Option<&crate::CrossingCell> {
        let value = self.values?.get(module, widget)?.crossings.as_ref()?;
        value.cells.get(usize::from(cell))
    }

    /// Starts a press on the crossing grid `widget` at `screen`. A press
    /// between cells only selects the tile. A second press on the same
    /// cell within the double-click time resets its level and mute.
    pub(super) fn press_crossing(
        &self,
        state: &mut CanvasInput,
        (module, widget): (u32, usize),
        screen: Point,
        now: Instant,
        out: &mut Reaction,
    ) {
        self.select_for_edit(module, out);
        state.focus.set(module, widget, false);
        let world = state.camera.to_world(screen);
        let Some(cell) = self.crossing_under(module, widget, world) else {
            return;
        };
        let cell = u16::try_from(cell).unwrap_or(u16::MAX);
        let part = ControlPart::Level(cell);
        let double = state
            .last_click
            .is_some_and(|(at, m, w, p)| (m, w, p) == (module, widget, part) && now - at < DOUBLE_CLICK);
        if double {
            state.last_click = None;
            self.emit(out, CanvasEvent::ResetControl { module, widget, part });
            return;
        }
        state.last_click = Some((now, module, widget, part));
        let (before, position) = self
            .crossing_cell(module, widget, cell)
            .map_or((0.0, 0.0), |state| (state.value, state.position));
        let press = CrossingPress {
            module,
            widget,
            cell,
            start: screen,
            last: screen.y,
            moved: false,
            before,
            position,
        };
        self.begin(state, Interaction::Crossing(press), out);
        out.redraw();
    }

    /// Follows the pointer to `screen` during a press: past the click slop,
    /// each move up raises the level and each move down lowers it.
    pub(super) fn drag_crossing(&self, state: &mut CanvasInput, screen: Point, out: &mut Reaction) {
        let fine = state.modifiers.shift;
        let Interaction::Crossing(press) = &mut state.interaction else {
            return;
        };
        if !press.moved {
            if press.start.distance(screen) <= CLICK_SLOP {
                return;
            }
            press.moved = true;
            // A drag is no click, so a press after it is no double-click.
            state.last_click = None;
            out.redraw();
        }
        let Interaction::Crossing(press) = &mut state.interaction else {
            return;
        };
        let scale = if fine { 0.1 } else { 1.0 } / TRAVEL;
        let next = (press.position + (press.last - screen.y) * scale).clamp(0.0, 1.0);
        press.last = screen.y;
        if next == press.position {
            return;
        }
        press.position = next;
        let (module, widget, part) = (press.module, press.widget, ControlPart::Level(press.cell));
        self.emit(
            out,
            CanvasEvent::SetControl {
                module,
                widget,
                position: next,
                part,
            },
        );
    }

    /// Ends a press: one that never moved flips the cell's mute.
    pub(super) fn release_crossing(&self, press: CrossingPress, out: &mut Reaction) {
        if press.moved {
            return;
        }
        let muted = self
            .crossing_cell(press.module, press.widget, press.cell)
            .is_some_and(|cell| cell.muted);
        self.emit(
            out,
            CanvasEvent::SetControl {
                module: press.module,
                widget: press.widget,
                position: if muted { 0.0 } else { 1.0 },
                part: ControlPart::Mute(press.cell),
            },
        );
    }

    /// Escape during a press: a drag puts the level back as it was, so the
    /// gesture leaves no undo step, and a click flips nothing.
    pub(super) fn cancel_crossing(&self, state: &mut CanvasInput, out: &mut Reaction) {
        let Interaction::Crossing(press) = std::mem::take(&mut state.interaction) else {
            return;
        };
        if press.moved {
            let (module, widget, part) = (press.module, press.widget, ControlPart::Level(press.cell));
            self.emit(
                out,
                CanvasEvent::SetValue {
                    module,
                    widget,
                    value: press.before,
                    part,
                },
            );
        }
        state.last_click = None;
        self.emit(out, CanvasEvent::GestureEnd);
    }

    /// The pressed look of a cell while its press may still be a click: a
    /// fill in `cell_pressed` along the cell's top. None once it is a drag.
    pub(super) fn crossing_pressed_fill(&self, state: &CanvasInput) -> Option<Shape> {
        let Interaction::Crossing(press) = &state.interaction else {
            return None;
        };
        if press.moved {
            return None;
        }
        let cell = self.crossing_rect(press.module, press.widget, usize::from(press.cell))?;
        let controls = &self.style.canvas.controls;
        let fill = Rect::new(cell.position(), Size::new(cell.width, controls.cell_strip));
        let radius = controls.cell_radius.min(controls.cell_strip * 0.5);
        Some(Shape::new(
            fill,
            radius,
            controls.cell_pressed,
            controls.cell_pressed,
            0.0,
        ))
    }
}

impl CanvasModel<'_> {
    /// The crossing cell under `world` on `widget`, as row and column, for
    /// its menu; `None` off a crossing grid's cells.
    pub(super) fn crossing_menu_cell(&self, module: u32, widget: usize, world: Point) -> Option<(usize, usize)> {
        let (view, _) = self.crossings_of(module, widget)?;
        Some(view.place(self.crossing_under(module, widget, world)?))
    }

    /// The cell the keyboard is on inside a step grid or a crossing grid,
    /// as lane and step (or row and column), and its place in the world,
    /// where a menu the keys ask for opens. A chord cell has menu items of
    /// its own only in a lane that can change its number of steps
    /// (panel-widgets.md, Step grid, Context menu).
    pub(super) fn menu_cell(
        &self,
        state: &CanvasInput,
        (module, widget): (u32, usize),
    ) -> Option<((usize, usize), Rect)> {
        let cell = state.focus.grid_cell()?;
        if let Some((view, _)) = self.crossings_of(module, widget) {
            let at = self.crossing_rect(module, widget, view.cell(cell.lane, cell.step))?;
            return Some(((cell.lane, cell.step), at));
        }
        let form = self.lane_form(module, widget, cell.lane)?;
        let (view, origin, _) = self.grid_parts(module, widget)?;
        (form != crate::LaneForm::Chords || view.adds)
            .then(|| ((cell.lane, cell.step), view.cell_rect(origin, cell.lane, cell.step)))
    }

    /// Where a crossing's hover text goes, on screen, so it never covers
    /// a heading: below its cell, or above the whole grid for a cell of the
    /// last row. The rect, and true for below. `None` for any other
    /// target (panel-widgets.md, Crossing grid, Hover text).
    pub(super) fn crossing_hover_place(
        &self,
        state: &CanvasInput,
        target: crate::hover::HoverTarget,
        bounds: Rect,
    ) -> Option<(Rect, bool)> {
        let crate::hover::HoverTarget::Cell(module, widget, row, column) = target else {
            return None;
        };
        let (view, rect) = self.crossings_of(module, widget)?;
        let screen = |world: Rect| super::hover_text::anchor_on_screen(state, world, bounds);
        if row + 1 < view.rows.len() {
            let cell = self.crossing_rect(module, widget, view.cell(row, column))?;
            Some((screen(cell), true))
        } else {
            Some((screen(rect), false))
        }
    }

    /// A crossing cell's hover text: its crossing's name, and its level as
    /// its knob says it, then "Muted" while it is muted and "Modulated" while an
    /// assignment moves it, and in learn mode
    /// the controllers mapped to its level and its mute
    /// (panel-widgets.md, Crossing grid, Hover text).
    pub(super) fn crossing_hover(
        &self,
        module: u32,
        widget: usize,
        row: usize,
        column: usize,
    ) -> Option<(&str, &crate::scene::HoverText, Option<std::borrow::Cow<'_, str>>, Rect)> {
        let (view, rect) = self.crossings_of(module, widget)?;
        let hover = &self.scene.module(module)?.panel.widgets.get(widget)?.hover;
        let index = view.cell(row, column);
        let part = u16::try_from(index).ok()?;
        let state = self.crossing_cell(module, widget, part);
        let mut words = state.map_or_else(String::new, |state| state.text.clone());
        if state.is_some_and(|state| state.muted) {
            words.push_str(". Muted");
        }
        if state.is_some_and(|state| state.modulated) {
            words.push_str(". Modulated");
        }
        if let Some(feeds) = crate::crossings::feeds_now(view, index, self.crossing_rotation(module, widget)) {
            words.push_str(&format!(". {feeds}"));
        }
        for (name, part) in [("level", ControlPart::Level(part)), ("mute", ControlPart::Mute(part))] {
            if let Some(label) = self.part_label(module, widget, part) {
                words.push_str(&format!(", {name} {label}"));
            }
        }
        let anchor = crate::crossings::cell_rect(rect, view, index, self.crossing_rotation(module, widget), self.style);
        Some((view.names.get(index)?.as_str(), hover, Some(words.into()), anchor))
    }
}

#[cfg(test)]
pub(super) mod tests;

impl CanvasInput {
    /// A crossing press cut off is no click: it holds nothing for a
    /// double-click, as `cancel_crossing` has it. Called before the press
    /// ends without its release.
    pub(super) fn forget_cut_crossing(&mut self) {
        if matches!(self.interaction, Interaction::Crossing(_)) {
            self.last_click = None;
        }
    }
}
