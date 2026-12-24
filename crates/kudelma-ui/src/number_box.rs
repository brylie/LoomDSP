//! The runtime's number box (panel-widgets.md, Number, and Typing a
//! value): a value shown as text in a box, which a drag up or down, the
//! keys, a screen reader's steps, or typing change.
//!
//! A number box is the slider's twin with no track. It keeps a position
//! from 0 to 1, as a slider does, which the app maps to its value, and
//! every move reaches the app as [`App::slid`](crate::App::slid), in the
//! same phases. So an app that takes a slider's reports takes a box's.
//!
//! - **A drag** runs up for more and down for less, relative: a press
//!   moves nothing, and the drag starts once the pointer moves 4 px.
//!   Shift is ten times finer. The whole travel takes the box's throw in
//!   pixels.
//! - **A still click** (down and up within 4 px) opens the box for
//!   typing, through [`App::typing`](crate::App::typing). On a box with a
//!   default it opens once a second press can no longer come, since a
//!   double-click resets it and leaves no field open.
//! - **Keys** follow the WAI-ARIA spin button and slider patterns. The
//!   arrows step, with Shift finer; Page Up and Page Down take a big step,
//!   Home and End go to the ends. A compact keyboard has no Page or Home
//!   keys without fn, so the shortcut key (Command on a Mac, Control
//!   elsewhere) with Up and Down takes the big step, and with Left and
//!   Right goes to the ends. Keys group as a slider's do.
//! - **Typing**: a digit, a minus sign, or a decimal point (or a comma)
//!   opens it for typing, starting with that character, and Enter opens it
//!   holding its value. The app shows a field with the same UI ID in its
//!   place, so the focus stays.
//!
//! The wheel never moves it (ui-layer.md, section 5, rule 16).

use crate::slider::{Drag, Grip, unit};
use crate::widget::{Cx, Effect, KeyPress};
use kudelma_ui_core::{Key, Modifiers, Point, Rect};

/// How much a number box shows and how keys and a drag move it, for
/// [`Element::number_box`](crate::Element::number_box).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberBox {
    position: f32,
    key_step: f32,
    fine_key_step: f32,
    page_step: f32,
    drag: Drag,
    default: Option<f32>,
    throw: f32,
}

/// How many steps a big step takes on a whole-number box: Page Up and
/// Page Down move a value by 4 (panel-widgets.md, Number, Whole numbers).
const WHOLE_PAGE: f32 = 4.0;

impl NumberBox {
    /// A box at `position`, from 0 to 1, clamped there, whose whole travel
    /// takes `throw` logical pixels of drag. Its arrow keys move 1% of the
    /// travel, 0.1% with Shift, and its big step is 10%, as a continuous
    /// knob's (ui-layer.md, section 6, rule 10). It has no default until
    /// [`NumberBox::default`] gives one.
    pub fn new(position: f32, throw: f32) -> Self {
        Self {
            position: unit(position),
            key_step: 0.01,
            fine_key_step: 0.001,
            page_step: 0.1,
            drag: Drag::Continuous,
            default: None,
            throw: throw.max(0.0),
        }
    }

    /// Steps one whole value of `step`, a share of the travel, by key and
    /// by drag, with no finer step for Shift and a big step of 4 values:
    /// a whole-number parameter's box, a spin button.
    #[must_use]
    pub fn whole(mut self, step: f32) -> Self {
        let step = step.abs();
        self.key_step = step;
        self.fine_key_step = step;
        self.page_step = step * WHOLE_PAGE;
        self.drag = Drag::Step(step);
        self
    }

    /// How far an arrow key, and a screen reader's Increment and
    /// Decrement, move it, as a share of the travel.
    #[must_use]
    pub fn key_step(mut self, step: f32) -> Self {
        self.key_step = step.abs();
        self
    }

    /// How far an arrow key with Shift moves it, as a share of the travel.
    #[must_use]
    pub fn fine_key_step(mut self, step: f32) -> Self {
        self.fine_key_step = step.abs();
        self
    }

    /// How far Page Up and Page Down, and the shortcut key with Up and Down,
    /// move it, as a share of the travel: the big step.
    #[must_use]
    pub fn page_step(mut self, step: f32) -> Self {
        self.page_step = step.abs();
        self
    }

    /// The position a double-click resets it to, the default's place on
    /// the travel.
    #[must_use]
    pub fn default(mut self, position: f32) -> Self {
        self.default = Some(unit(position));
        self
    }

    /// The position it shows, from 0 to 1.
    pub fn position(&self) -> f32 {
        self.position
    }

    /// Where `key` with `modifiers` moves it from `from`: Up and Right up
    /// by its key step, Down and Left down, both by the fine step with
    /// Shift; Page Up and Page Down by its big step, Home and End to the
    /// ends. With the shortcut key alone (`shortcut`), Up and Down take the
    /// big step and Left and Right go to the ends. `None` for a key it does
    /// not take, or with another modifier.
    pub(crate) fn after_key(&self, from: f32, key: Key, modifiers: Modifiers, shortcut: Modifiers) -> Option<f32> {
        let to = if modifiers.none() {
            match key {
                Key::Right | Key::Up => from + self.key_step,
                Key::Left | Key::Down => from - self.key_step,
                Key::PageUp => from + self.page_step,
                Key::PageDown => from - self.page_step,
                Key::Home => 0.0,
                Key::End => 1.0,
                _ => return None,
            }
        } else if modifiers == Modifiers::SHIFT {
            match key {
                Key::Right | Key::Up => from + self.fine_key_step,
                Key::Left | Key::Down => from - self.fine_key_step,
                _ => return None,
            }
        } else if modifiers == shortcut {
            match key {
                Key::Up => from + self.page_step,
                Key::Down => from - self.page_step,
                Key::Left => 0.0,
                Key::Right => 1.0,
                _ => return None,
            }
        } else {
            return None;
        };
        Some(unit(to))
    }

    /// Where a screen reader's Increment (`up`) or Decrement moves it from
    /// `from`: one key step, as an arrow key does.
    fn after_step(&self, from: f32, up: bool) -> f32 {
        unit(if up { from + self.key_step } else { from - self.key_step })
    }

    /// What a press takes hold of: a drag up and down over its throw, with
    /// no jump, which waits for the pointer to move.
    fn grip(&self) -> Grip {
        Grip {
            position: self.position,
            reset: self.default,
            drag: self.drag,
            length: self.throw,
            vertical: true,
            jump: None,
            waits: true,
        }
    }
}

/// The text a key types that starts typing in a box: a digit, a minus sign
/// (the hyphen or the true minus), or a decimal point or comma. `None` for
/// any other key, or one with a modifier other than Shift held.
fn starts_typing(press: &KeyPress<'_>) -> Option<String> {
    let modifiers = press.modifiers;
    if modifiers.control || modifiers.alt || modifiers.meta {
        return None;
    }
    let text = press.text?;
    let mut chars = text.chars();
    let first = chars.next()?;
    let starts = chars.next().is_none() && (first.is_ascii_digit() || matches!(first, '-' | '\u{2212}' | '.' | ','));
    starts.then(|| text.to_string())
}

// The number box's parts in the runtime's widget list (`crate::widget`).

/// Paints nothing of its own: its text is a child, and its box is the
/// element's background, which the app gives.
pub(crate) fn paint(
    _number: &NumberBox,
    _bounds: Rect,
    _clip: Rect,
    _painter: &mut dyn crate::paint::TextPainter,
    _style: &crate::paint::PanelStyle,
) {
}

/// Typing at the early step of the key route, before the keys an element
/// around it takes first: a digit, a minus sign, or a decimal point opens
/// it for typing with that character, and Enter opens it holding its
/// value. A group of keys open on it closes first, so its undo step ends.
/// With the box turned off or under a raised layer it takes nothing.
pub(crate) fn key_first(_number: &NumberBox, cx: &mut Cx<'_>, press: &KeyPress<'_>) -> bool {
    if !cx.live() {
        return false;
    }
    let start = if press.key == Key::Enter && press.modifiers.none() {
        None
    } else {
        match starts_typing(press) {
            Some(text) => Some(text),
            None => return false,
        }
    };
    cx.lasting.slide.forget_still(cx.id);
    let closed = cx.lasting.slide.close_keys();
    cx.effects.extend(closed.into_iter().map(Effect::Slid));
    cx.effects.push(Effect::Type(cx.id.clone(), start));
    true
}

/// The stepping keys on a focused box, at the later step: as
/// [`NumberBox::after_key`] says, each joining a group of keys that closes
/// 500 ms after its last, as a slider's. A key it takes at an end moves
/// nothing and is still taken. With no moment known it takes nothing.
pub(crate) fn key(number: &NumberBox, cx: &mut Cx<'_>, press: &KeyPress<'_>) -> bool {
    let (true, Some(now)) = (cx.live(), cx.now) else {
        return false;
    };
    let from = cx.lasting.slide.key_base(cx.id, number.position());
    let Some(to) = number.after_key(from, press.key, press.modifiers, Modifiers::platform_shortcut()) else {
        return false;
    };
    cx.lasting.slide.forget_still(cx.id);
    let reports = cx.lasting.slide.key(cx.id, from, to, number.position(), now);
    cx.effects.extend(reports.into_iter().map(Effect::Slid));
    true
}

/// A screen reader's Increment or Decrement: one key step, joining the
/// group of its steps in quick turn, as a slider's. Taken even when not
/// live, where it does nothing.
pub(crate) fn step(number: &NumberBox, cx: &mut Cx<'_>, up: bool) -> bool {
    if let (true, Some(now)) = (cx.live(), cx.now) {
        let from = cx.lasting.slide.key_base(cx.id, number.position());
        let reports = cx
            .lasting
            .slide
            .step(cx.id, from, number.after_step(from, up), number.position(), now);
        cx.effects.extend(reports.into_iter().map(Effect::Slid));
    }
    true
}

/// A left press on it: a drag once the pointer moves, a still click, or a
/// reset on a double-click. Taken unless turned off.
pub(crate) fn press(number: &NumberBox, cx: &mut Cx<'_>, _bounds: Rect, point: Point) -> bool {
    if cx.gate.off {
        return false;
    }
    let reports = cx.lasting.slide.grab(cx.id, number.grip(), point, cx.shift, cx.now);
    cx.effects.extend(reports.into_iter().map(Effect::Slid));
    true
}

/// True: a press on a box is its own, never a drag source's.
pub(crate) fn grabs(_number: &NumberBox) -> bool {
    true
}

/// A row: its text, centred in it.
pub(crate) fn arrange(_number: &NumberBox) -> crate::layout::Arrange {
    crate::layout::Arrange::Row
}

/// A box for the tests that check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> NumberBox {
    NumberBox::new(0.25, 200.0)
}

#[cfg(test)]
mod tests;
