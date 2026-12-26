//! The pointer and the keys on a Rule squares widget (panel-widgets.md,
//! Rule squares).
//!
//! A click flips one square at its release. The widget is one Tab stop
//! after the WAI-ARIA APG toolbar pattern, as the Keys widget: Left and
//! Right move a roving square, which the focus keeps as it keeps a Keys
//! widget's key, and Space or Enter flips it.

use super::overlay::marks;
use super::panel_input::KeyPress;
use super::*;
use crate::cases;
use crate::scene::{HoverText, WidgetViewKind};
use std::borrow::Cow;

/// What the status line says over a square.
pub const CASE_HINT: &str = "Click to flip this case of the rule.";

impl CanvasModel<'_> {
    /// True when `widget` on tile `module` is rule squares.
    pub(super) fn is_cases(&self, module: u32, widget: usize) -> bool {
        matches!(self.widget_kind(module, widget), Some(WidgetViewKind::Cases))
    }

    /// The square of a Rule squares widget under a world point, by its place
    /// from the left.
    pub(super) fn case_under(&self, module: u32, widget: usize, world: Point) -> Option<usize> {
        if !self.is_cases(module, widget) {
            return None;
        }
        cases::case_at(self.scene.module(module)?.widget_bounds(widget)?, world, self.style)
    }

    /// The rule the squares show and flip: the one that is set, whatever a
    /// cable makes of it.
    fn rule_of(&self, module: u32, widget: usize) -> u8 {
        cases::rule_at(self.position(module, widget))
    }

    /// A press on a square: the focus goes there, and the release flips it.
    /// It never moves the tile, and two fast clicks flip twice: a player who
    /// tries a square on and off would lose the rule to a reset.
    pub(super) fn press_case(
        &self,
        state: &mut CanvasInput,
        (module, widget): (u32, usize),
        world: Point,
        out: &mut Reaction,
    ) {
        self.select_for_edit(module, out);
        state.focus.set(module, widget, false);
        state.last_click = None;
        let Some(place) = self.case_under(module, widget, world) else {
            return;
        };
        self.rove_to(state, (module, widget), place);
        let next = cases::case_flipped(self.rule_of(module, widget), place);
        self.begin(
            state,
            Interaction::Moving {
                ids: Vec::new(),
                start: world,
                applied: Vector::ZERO,
                click: Some(ChoiceClick::Set(module, widget, next)),
            },
            out,
        );
        out.redraw();
    }

    /// Puts the keyboard on the square at `place`.
    fn rove_to(&self, state: &mut CanvasInput, (module, widget): (u32, usize), place: usize) {
        let place = place as u8;
        state.focus.set_piano_key(place);
        state.keys_last.insert((module, widget), place);
    }

    /// A key on focused rule squares. True if the widget used it.
    pub(super) fn case_keys(&self, state: &mut CanvasInput, press: KeyPress<'_>, out: &mut Reaction) -> bool {
        let KeyPress {
            key, modifiers, repeat, ..
        } = press;
        let Some(at) = state.focus.control().filter(|&(m, w)| self.is_cases(m, w)) else {
            return false;
        };
        if modifiers.alt {
            return false;
        }
        let place = usize::from(self.roving_key(state, at.0, at.1));
        // The compact keyboard's Home and End (Cmd on a Mac).
        let (key, command) = match (key, modifiers.shortcut()) {
            (Key::Left, true) => (&Key::Home, false),
            (Key::Right, true) => (&Key::End, false),
            (key, command) => (key, command),
        };
        let to = match *key {
            _ if command => return false,
            Key::Left => cases::step(place, false),
            Key::Right => cases::step(place, true),
            Key::Home => 0,
            Key::End => cases::CASES - 1,
            // An arrow on the squares never moves the tile.
            Key::Up | Key::Down => place,
            // In learn mode these are learn's, which arms the parameter.
            Key::Space | Key::Enter if self.learn.is_none() => {
                self.rove_to(state, at, place);
                if !repeat {
                    self.set_control(out, at.0, at.1, cases::case_flipped(self.rule_of(at.0, at.1), place));
                }
                return true;
            }
            _ => return false,
        };
        self.rove_to(state, at, to);
        // The hover text goes to the focused square, until the pointer
        // moves: one square is described at a time.
        state.focus_first = true;
        true
    }

    /// The ring round the focused square, in the text colour inside the
    /// widget's own ring; none at the reduced zoom step. `rect` is the
    /// widget's place, and `px` one pixel there.
    pub(super) fn case_ring(
        &self,
        state: &CanvasInput,
        (module, widget): (u32, usize),
        rect: Rect,
        px: f32,
    ) -> Option<Shape> {
        if !self.is_cases(module, widget) || self.steps(state).of(module) != Detail::Full {
            return None;
        }
        let place = usize::from(self.roving_key(state, module, widget));
        let canvas = &self.style.canvas;
        let width = canvas.part_focus_ring_width * px;
        Some(marks::ring(
            cases::case_square(rect, place, self.style).expand(width),
            canvas.controls.button_radius + width,
            width,
            canvas.part_focus_ring,
        ))
    }

    /// A square's hover text: the cells of its case, and what it gives now.
    pub(super) fn case_hover(
        &self,
        module: u32,
        widget: usize,
        place: usize,
    ) -> Option<(&str, &HoverText, Option<Cow<'_, str>>, Rect)> {
        let tile = self.scene.module(module)?;
        let hover = &tile.panel.widgets.get(widget)?.hover;
        let mut words = cases::case_gives(self.rule_of(module, widget), place).to_owned();
        // In learn mode, the controller mapped to the rule.
        if let Some(label) = self.part_label(module, widget, ControlPart::Main) {
            words.push_str(&format!(", {label}"));
        }
        let square = cases::case_square(tile.widget_bounds(widget)?, place, self.style);
        Some((cases::case_name(place), hover, Some(words.into()), square))
    }
}

#[cfg(test)]
mod tests;
