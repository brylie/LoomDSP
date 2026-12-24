//! A step grid scrolls sideways (panel-widgets.md, Step grid, Scrolling):
//! its scrollbar's arrows, track, and thumb, Shift with the wheel, and the
//! autoscroll of a paint or a draw held past the grid's edge. All lanes
//! scroll together. The canvas reports each scroll as
//! [`CanvasEvent::GridScrolled`]; the app keeps the place, so a new or
//! opened patch starts at the first step.
//!
//! A scroll the pointer makes keeps the keyboard's cell in view: the focus
//! moves to the nearest cell in view in the same lane, a grab lets go, and
//! a cell's field closes. A key move scrolls to its cell instead
//! (`reveal_grid_cell`).

use super::*;
use crate::data_view::{BarPart, GridData, GridPlace, GridView};
use event::GridEdit;
use focus::GridFocus;
use grid_input::GridDrag;

/// What the status line says over a grid's scrollbar row and its column of
/// lane names, on a grid that has somewhere to scroll.
pub const SCROLL_HINT: &str = "Shift and the wheel scrolls the steps.";

/// What a cell's status line adds on a grid that has somewhere to scroll.
pub const SCROLLS_TAIL: &str = "Shift and the wheel scrolls.";

/// The hover text of a scrollbar's thumb.
pub const THUMB_HOVER: &str = "Scroll to see more steps. The arrow keys reach every step.";

/// How long a step arrow held down waits before it repeats, as a
/// platform's scrollbar arrow does.
pub const ARROW_WAIT: Duration = Duration::from_millis(400);

/// How often autoscroll and a held step arrow step: one step each time.
pub const SCROLL_STEP: Duration = Duration::from_millis(100);

/// How often they step with reduced motion on: the reduced-motion step
/// (module-faces.md, Reduced motion), so a held pointer never makes the
/// grid flicker past.
pub const REDUCED_SCROLL_STEP: Duration = Duration::from_millis(250);

/// A press on a step grid's scrollbar, held until the release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BarPress {
    /// The tile and the grid.
    pub module: u32,
    pub widget: usize,
    /// The part pressed.
    pub part: BarPart,
    /// For the thumb: where the press was, in canvas units along the bar,
    /// and the first step in view then.
    pub start: (f32, usize),
    /// For an arrow: when it steps again while held.
    pub due: Option<Instant>,
}

impl CanvasModel<'_> {
    /// How often autoscroll and a held arrow step, by the reduced-motion
    /// setting.
    pub(super) fn scroll_step(&self) -> Duration {
        if self.reduced_motion {
            REDUCED_SCROLL_STEP
        } else {
            SCROLL_STEP
        }
    }

    /// The first step in view of the grid at widget `widget` of tile
    /// `module`: a scroll this reaction made, which the app has not given
    /// back yet, or the app's.
    pub(super) fn shown_first(&self, state: &CanvasInput, module: u32, widget: usize) -> usize {
        state
            .scrolled
            .get(&(module, widget))
            .copied()
            .unwrap_or_else(|| self.data.map_or(0, |views| views.first(module, widget)))
    }

    /// The grid at widget `widget` of tile `module` as it is in view now,
    /// with a scroll this reaction made: its view, its place, and its data.
    pub(super) fn grid_now(
        &self,
        state: &CanvasInput,
        module: u32,
        widget: usize,
    ) -> Option<(&GridView, GridPlace, &GridData)> {
        let (view, place, data) = self.grid_parts(module, widget)?;
        let first = self.shown_first(state, module, widget);
        Some((view, GridPlace { first, ..place }, data))
    }

    /// Scrolls the grid at widget `widget` of tile `module` to show step
    /// `first` first, kept between the first step and the last place it can
    /// show. True when it moved. A scroll `by_pointer` keeps the keyboard's
    /// cell in view, as the module says.
    pub(super) fn scroll_grid(
        &self,
        state: &mut CanvasInput,
        (module, widget): (u32, usize),
        first: usize,
        by_pointer: bool,
        out: &mut Reaction,
    ) -> bool {
        let Some((view, _, data)) = self.grid_parts(module, widget) else {
            return false;
        };
        let first = first.min(view.last_first(data));
        if first == self.shown_first(state, module, widget) {
            return false;
        }
        state.scrolled.insert((module, widget), first);
        self.emit(out, CanvasEvent::GridScrolled { module, widget, first });
        out.redraw();
        if by_pointer {
            self.keep_cell_in_view(state, (module, widget), out);
        }
        true
    }

    /// Scrolls the grid by `steps`, back when negative, from where it shows
    /// now.
    fn scroll_grid_by(
        &self,
        state: &mut CanvasInput,
        grid: (u32, usize),
        steps: isize,
        by_pointer: bool,
        out: &mut Reaction,
    ) -> bool {
        let now = self.shown_first(state, grid.0, grid.1);
        let first = now.saturating_add_signed(steps);
        self.scroll_grid(state, grid, first, by_pointer, out)
    }

    /// After a scroll the pointer made, the keyboard's cell in the grid
    /// stays in view: it moves to the nearest cell in view in its lane,
    /// with nothing said. When its lane has no cell in view, it moves to
    /// the nearest lane that has, the upper one of two as near, and with no
    /// lane in view the keys leave the cells for the grid. A grab on it
    /// lets go, and says so; a field open on it closes with no edit. A cell
    /// that comes back into view later keeps the focus where it went
    /// (panel-widgets.md, Step grid, Scrolling).
    fn keep_cell_in_view(&self, state: &mut CanvasInput, (module, widget): (u32, usize), out: &mut Reaction) {
        if state.focus.control() != Some((module, widget)) {
            return;
        }
        let Some((view, place, data)) = self.grid_now(state, module, widget) else {
            return;
        };
        let field = state.focus.typed().and_then(|field| field.cell);
        let Some((lane, step, grab)) = state
            .focus
            .grid_cell()
            .map(|cell| (cell.lane, cell.step, cell.grab))
            .or(field.map(|(lane, step)| (lane, step, false)))
        else {
            return;
        };
        if view.in_view(place, data, lane).contains(&step) {
            return;
        }
        // The lane itself first, then the lanes above and below it, nearest
        // first: the first with a cell in view.
        let lanes = view.lanes.len();
        let target = (0..lanes)
            .flat_map(|by| [lane.checked_sub(by), (by > 0).then_some(lane + by)])
            .flatten()
            .filter(|&other| other < lanes)
            .map(|other| (other, view.in_view(place, data, other)))
            .find(|(_, shown)| !shown.is_empty());
        if field.is_some() {
            state.focus.close_typing();
        }
        if grab {
            self.end_edit_group(out, true);
            state.let_go = true;
        }
        match target {
            Some((lane, shown)) => {
                let nearest = step.clamp(shown.start, shown.end - 1);
                state.focus.set_grid_cell(Some(GridFocus {
                    lane,
                    step: nearest,
                    grab: false,
                }));
                // The grid's current cell moves with it, so Enter comes
                // back to it.
                state.grid_moved = Some((module, widget, lane, nearest));
            }
            // No cell is in view: the keys leave the cells for the grid.
            None => state.focus.set_grid_cell(None),
        }
        out.redraw();
    }

    /// Keeps the keyboard's cell and the view together. When a key, a
    /// screen reader's Focus, or a shorter lane moved the cell out of view,
    /// the grid scrolls the least that shows it, with no easing. When the
    /// view moved under a cell that stayed, as a screen reader's scroll
    /// does, the cell comes along to the nearest cell in view, as after a
    /// pointer's scroll (panel-widgets.md, Step grid, Scrolling). An open
    /// Set value… field stands for its cell: a scroll that hides the cell
    /// closes it, as [`Self::keep_cell_in_view`] does.
    pub(super) fn reveal_grid_cell(&self, state: &mut CanvasInput, out: &mut Reaction) {
        let (Some((module, widget)), Some((lane, step))) = (state.focus.control(), Self::keys_cell(state)) else {
            state.revealed_cell = None;
            return;
        };
        let key = (module, widget, lane, step);
        let moved = state.revealed_cell != Some(key);
        if let Some((view, place, _)) = self.grid_now(state, module, widget) {
            let across = usize::from(view.across);
            let first = if step < place.first {
                Some(step)
            } else if step >= place.first + across {
                Some(step + 1 - across)
            } else {
                None
            };
            match first {
                Some(first) if moved => {
                    self.scroll_grid(state, (module, widget), first, false, out);
                }
                Some(_) => self.keep_cell_in_view(state, (module, widget), out),
                None => {}
            }
        }
        state.revealed_cell = Self::keys_cell(state).map(|(lane, step)| (module, widget, lane, step));
    }

    /// Pans the larger view up or down the least that shows the keys' cell
    /// whole, with its marks ([`crate::GridView::with_marks`]): after a key or a focus request moved the keys to it, after any
    /// key the grid took and any focus request, even on the same cell, and
    /// after the view changed size or zoom. So no key acts on a cell out of
    /// sight, and a smaller window hides no focused cell (WCAG 2.2, SC
    /// 2.4.11). A press, a wheel, and playback pan nothing, so the cell
    /// being edited stays where it is (panel-widgets.md, Step grid, In the
    /// larger view).
    pub(super) fn show_larger_cell(&self, state: &mut CanvasInput, size: Size, out: &mut Reaction) {
        let shown = state
            .focus
            .control()
            .zip(Self::keys_cell(state))
            .filter(|_| self.larger)
            .map(|((module, widget), (lane, step))| (module, widget, lane, step));
        let room = Some((size, state.camera.zoom));
        let resized = state.larger_room != room;
        state.larger_room = room;
        let asked = std::mem::take(&mut state.show_cell);
        let moved = state.larger_cell != shown && state.keyed;
        state.larger_cell = shown;
        let Some((module, widget, lane, step)) = shown.filter(|_| asked || moved || resized) else {
            return;
        };
        let Some((view, place, _)) = self.grid_parts(module, widget).filter(|(view, ..)| view.larger) else {
            return;
        };
        let cell = view.with_marks(place, lane, step);
        let top = (cell.y - state.camera.origin.y) * state.camera.zoom;
        let bottom = (cell.y + cell.height - state.camera.origin.y) * state.camera.zoom;
        // The room round the grid stays in view beside a cell at its edge.
        let room = self.style.canvas.panel_edit.larger_margin;
        let by = if top < room {
            top - room
        } else if bottom > size.height - room {
            bottom + room - size.height
        } else {
            return;
        };
        self.scroll_panel_by(state, Vector::new(0.0, by), size, out);
    }

    /// The cell the keys are on, as (lane, step): the focused cell, or the
    /// cell of an open Set value… field.
    fn keys_cell(state: &CanvasInput) -> Option<(usize, usize)> {
        state
            .focus
            .grid_cell()
            .map(|cell| (cell.lane, cell.step))
            .or_else(|| state.focus.typed().and_then(|field| field.cell))
    }

    /// Shift and the wheel over a grid that has somewhere to scroll
    /// scrolls it, a step a notch, or a cell's width of a trackpad's
    /// pixels. True when the wheel was the grid's; over a grid that cannot
    /// scroll it falls through to the canvas, as before.
    pub(super) fn grid_wheel(
        &self,
        state: &mut CanvasInput,
        delta: ScrollDelta,
        world: Point,
        out: &mut Reaction,
    ) -> bool {
        if !state.modifiers.shift {
            return false;
        }
        let Hit::Grid { module, widget, .. } = self.hit(state, world) else {
            return false;
        };
        let Some((view, _, data)) = self.grid_parts(module, widget) else {
            return false;
        };
        if !view.can_scroll(data) {
            return false;
        }
        // Down, or right, goes on to later steps. Shift turns a wheel's
        // steps sideways on some systems, so either axis counts. A
        // negative delta on either axis reveals what is below or to the
        // right, as in the Panel pane's scrolling (`panel_host.rs`).
        let (along, cell) = match delta {
            ScrollDelta::Lines { x, y } => (if y != 0.0 { -y } else { -x }, 1.0),
            ScrollDelta::Pixels { x, y } => {
                let side = f32::from(crate::CELL_UNITS) * crate::scene::GRID * state.camera.zoom;
                (if y != 0.0 { -y } else { -x }, side.max(1.0))
            }
        };
        state.grid_wheel += along / cell;
        let steps = state.grid_wheel.trunc();
        state.grid_wheel -= steps;
        if steps != 0.0 {
            self.scroll_grid_by(state, (module, widget), steps as isize, true, out);
        }
        out.take();
        true
    }

    /// A press on a grid's scrollbar, at `world`: an arrow steps once and
    /// then repeats while held, the track pages by the steps across, and
    /// the thumb drags. True when the press was on the bar.
    pub(super) fn press_grid_bar(
        &self,
        state: &mut CanvasInput,
        (module, widget): (u32, usize),
        world: Point,
        now: Instant,
        out: &mut Reaction,
    ) -> bool {
        let Some((view, place, data)) = self.grid_parts(module, widget) else {
            return false;
        };
        let scroll = &self.style.chrome.scroll;
        let Some(part) = view.bar_at(place, data, (scroll.width, scroll.min_thumb), world) else {
            return false;
        };
        let across = isize::from(view.across);
        let mut press = BarPress {
            module,
            widget,
            part,
            start: (world.x, place.first),
            due: None,
        };
        let grid = (module, widget);
        match part {
            BarPart::Back | BarPart::Forward => {
                let step = if part == BarPart::Back { -1 } else { 1 };
                self.scroll_grid_by(state, grid, step, true, out);
                press.due = Some(now + ARROW_WAIT);
            }
            BarPart::PageBack => {
                self.scroll_grid_by(state, grid, -across, true, out);
            }
            BarPart::PageForward => {
                self.scroll_grid_by(state, grid, across, true, out);
            }
            BarPart::Thumb => {}
        }
        state.interaction = Interaction::GridBar(press);
        true
    }

    /// The pointer moved to `world` while a grid's thumb is held: the grid
    /// scrolls in proportion, as a scroll container's thumb does.
    pub(super) fn drag_bar(&self, state: &mut CanvasInput, world: Point, out: &mut Reaction) {
        let Interaction::GridBar(press) = state.interaction else {
            return;
        };
        if press.part != BarPart::Thumb {
            return;
        }
        let Some((view, place, data)) = self.grid_parts(press.module, press.widget) else {
            return;
        };
        let scroll = &self.style.chrome.scroll;
        let Some(parts) = view.bar_parts(place, data, scroll.width, scroll.min_thumb) else {
            return;
        };
        let room = (parts.track.width - parts.thumb.width).max(f32::EPSILON);
        let last = view.last_first(data) as f32;
        let (from, first) = press.start;
        let moved = ((world.x - from) / room * last).round();
        let first = (first as f32 + moved).clamp(0.0, last) as usize;
        self.scroll_grid(state, (press.module, press.widget), first, true, out);
    }

    /// Steps what is due at `now`: a held arrow's repeat, and a paint or a
    /// draw's autoscroll while the pointer is past the cells.
    pub(super) fn grid_tick(&self, state: &mut CanvasInput, now: Instant, out: &mut Reaction) {
        match state.interaction {
            Interaction::GridBar(BarPress {
                module,
                widget,
                part,
                due: Some(due),
                ..
            }) if now >= due => {
                let step = if part == BarPart::Back { -1 } else { 1 };
                self.scroll_grid_by(state, (module, widget), step, true, out);
                if let Interaction::GridBar(press) = &mut state.interaction {
                    press.due = Some(now + self.scroll_step());
                }
            }
            Interaction::Grid { due: Some(due), .. } if now >= due => self.autoscroll(state, now, out),
            _ => {}
        }
    }

    /// When a held arrow or an autoscroll next steps.
    pub(super) fn grid_due(state: &CanvasInput) -> Option<Instant> {
        match state.interaction {
            Interaction::GridBar(press) => press.due,
            Interaction::Grid { due, .. } => due,
            _ => None,
        }
    }

    /// Starts or stops a paint or a draw's autoscroll by where the pointer
    /// is: it steps while the pointer is past the cells, to the left or the
    /// right, and the grid can scroll that way (panel-widgets.md, Step grid,
    /// Scrolling). The first step comes one step's time after the pointer
    /// leaves the cells.
    pub(super) fn arm_autoscroll(&self, state: &mut CanvasInput, now: Instant) {
        let world = state.cursor;
        let step = self.scroll_step();
        let Interaction::Grid {
            module,
            widget,
            drag,
            due,
            ..
        } = &state.interaction
        else {
            return;
        };
        let (module, widget) = (*module, *widget);
        let painting = matches!(drag, GridDrag::Paint { .. } | GridDrag::Draw { .. });
        let side = match (self.grid_now(state, module, widget), world) {
            (Some((view, place, data)), Some(world)) if painting && view.can_scroll(data) => {
                let side = view.beside(place, world.x);
                let first = place.first;
                let room = (side < 0 && first > 0) || (side > 0 && first < view.last_first(data));
                if room { side } else { 0 }
            }
            _ => 0,
        };
        let next = match (side, *due) {
            (0, _) => None,
            (_, Some(due)) => Some(due),
            (_, None) => Some(now + step),
        };
        if let Interaction::Grid { due, .. } = &mut state.interaction {
            *due = next;
        }
    }

    /// One autoscroll step: the grid scrolls a step toward the pointer, and
    /// the paint or the draw reaches the cell now at that edge, filling any
    /// gap, so a held pointer keeps painting.
    fn autoscroll(&self, state: &mut CanvasInput, now: Instant, out: &mut Reaction) {
        let Some(world) = state.cursor else {
            return;
        };
        let Interaction::Grid {
            module, widget, lane, ..
        } = state.interaction
        else {
            return;
        };
        let Some((view, place, _)) = self.grid_now(state, module, widget) else {
            return;
        };
        let side = view.beside(place, world.x);
        if side == 0 || !self.scroll_grid_by(state, (module, widget), isize::from(side), false, out) {
            if let Interaction::Grid { due, .. } = &mut state.interaction {
                *due = None;
            }
            return;
        }
        let Some((view, place, data)) = self.grid_now(state, module, widget) else {
            return;
        };
        let inset = self.style.canvas.controls.cell_inset;
        let edge = view.step_along(place, data, (lane, place.first), world);
        let value = view.value_at(place, (lane, place.first), world.y, inset);
        let next = now + self.scroll_step();
        let Interaction::Grid { drag, due, shows, .. } = &mut state.interaction else {
            return;
        };
        let shows = *shows;
        *due = Some(next);
        let Some(edge) = edge else {
            return;
        };
        let edit = match drag {
            GridDrag::Paint { on, last, .. } if *last != edge => {
                let edit = GridEdit::Set {
                    lane,
                    steps: edge.min(*last)..=edge.max(*last),
                    on: *on,
                };
                *last = edge;
                edit
            }
            GridDrag::Draw { last } if *last != (edge, value) => {
                let edit = GridEdit::Draw {
                    lane,
                    from: *last,
                    to: (edge, value),
                };
                *last = (edge, value);
                edit
            }
            _ => return,
        };
        self.emit(
            out,
            CanvasEvent::GridEdit {
                module,
                widget,
                edit,
                moving: true,
                shows,
            },
        );
    }

    /// The status line's words over a grid's scrollbar row or its column of
    /// lane names, at `world`, on a grid that has somewhere to scroll.
    pub(super) fn scroll_hint_at(&self, module: u32, widget: usize, world: Point) -> Option<&'static str> {
        let (view, place, data) = self.grid_parts(module, widget)?;
        if !view.can_scroll(data) {
            return None;
        }
        let over_bar = view.bar_row(place.origin).is_some_and(|row| row.contains(world));
        let over_name = view.name_at(place.origin, world).is_some();
        (over_bar || over_name).then_some(SCROLL_HINT)
    }

    /// True when the grid at widget `widget` of tile `module` has somewhere
    /// to scroll, so its cells' hints end with [`SCROLLS_TAIL`].
    pub(super) fn grid_can_scroll(&self, module: u32, widget: usize) -> bool {
        self.grid_parts(module, widget)
            .is_some_and(|(view, _, data)| view.can_scroll(data))
    }

    /// The part of a scrollbar at `world` on the grid at widget `widget` of
    /// tile `module`, if any.
    pub(super) fn bar_part_at(&self, module: u32, widget: usize, world: Point) -> Option<BarPart> {
        let (view, place, data) = self.grid_parts(module, widget)?;
        let scroll = &self.style.chrome.scroll;
        view.bar_at(place, data, (scroll.width, scroll.min_thumb), world)
    }
}

#[cfg(test)]
mod tests;
