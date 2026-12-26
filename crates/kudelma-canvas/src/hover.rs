//! When and where hover text shows (panels.md, Labels and hover text).
//!
//! Kept apart from the widget, so the timing and placement rules can be
//! tested without a window.

use crate::scene::PortRef;
use kudelma_style::Style;
use kudelma_ui_core::{Point, Rect, Size};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// How long the pointer or keyboard focus must rest on one port or control
/// before its hover text shows. *Why:* while wiring, the pointer passes over
/// many ports, and text that flashed up under every one would get in the way.
pub const HOVER_DELAY: Duration = Duration::from_millis(500);

/// The line that says what a patch file calls something, in the hover text
/// of the canvas and of the inspector alike: "In the patch file: read"
/// (panels.md, Labels and hover text).
pub fn in_patch_file(name: &str) -> String {
    format!("In the patch file: {name}")
}

/// What hover text is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverTarget {
    /// A port.
    Port(PortRef),
    /// A control on a panel: module ID and widget index.
    Control(u32, usize),
    /// The second value of an XY pad or a range: module ID and widget index.
    Second(u32, usize),
    /// A tile's header, by module ID: its family and description.
    Title(u32),
    /// A face's handle: module ID, the face's widget index, and the
    /// handle's index. Its text is its knob twin's, with the value, as a
    /// knob's (module-faces.md, A face as a focus stop).
    Handle(u32, usize, usize),
    /// A growable tile's resize grip, by module ID (visual-system.md,
    /// Module anatomy, the resize grip).
    Grip(u32),
    /// A lane's name in a step grid's column of lane names: module ID, the
    /// grid's widget index, the lane, and the block of the larger view the
    /// name is in, 0 on a tile. Its text gives the whole name, which the
    /// column may cut (panel-widgets.md, Step grid).
    Lane(u32, usize, usize, usize),
    /// A step grid's drawn cell: module ID, the grid's widget index, the
    /// lane, and the step. Its text gives the lane, the step, and what the
    /// cell holds (panel-widgets.md, Step grid, Hover text).
    Cell(u32, usize, usize, usize),
    /// A step grid's scrollbar thumb: module ID and the grid's widget
    /// index (panel-widgets.md, Step grid, Scrolling).
    Thumb(u32, usize),
    /// A step grid's "+" cell: module ID and the grid's widget index
    /// (panel-widgets.md, Step grid, The + cell).
    AddStep(u32, usize),
}

/// The resize grip's hover text (visual-system.md, Module anatomy, the
/// resize grip).
pub const GRIP_TEXT: &str = "Drag to resize.";

/// The "+" cell's hover text, and its name for a screen reader
/// (panel-widgets.md, Step grid, The + cell).
pub const ADD_STEP: &str = "Add chord";

/// The resize grip's hover text has no more lines than its one.
pub(crate) static GRIP_HOVER: crate::scene::HoverText = crate::scene::HoverText {
    title: String::new(),
    description: String::new(),
    name: None,
    note: None,
    connection: None,
};

/// Where shown hover text was last painted, in the host's logical pixels:
/// its target, its box, and its target's place then. The pointer keeps the
/// text by these (panels.md, Hover text; ui-layer.md, section 5, rule 11).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Painted {
    /// What the text is about.
    pub target: HoverTarget,
    /// The text's box.
    pub text_box: Rect,
    /// The place of its port, control, or other part when it was painted.
    pub anchor: Rect,
}

/// Times hover text: it shows once the same target has rested for
/// [`HOVER_DELAY`], and hides at once when the target changes, except
/// while the pointer moves onto the text ([`HoverTimer::keeps`]).
#[derive(Debug, Default)]
pub struct HoverTimer {
    /// The current target, and when it started resting.
    target: Option<(HoverTarget, Instant)>,
    shown: bool,
    /// True when Escape hid the text: it stays hidden until the target
    /// changes (ui-layer.md, section 5, rule 11).
    dismissed: bool,
    /// True when the pointer chose the target, false when keyboard focus
    /// did. Text shown for the focus keeps nothing.
    from_pointer: bool,
    /// Where the text was last painted. Painting records it, so a `Cell`:
    /// painting reads the state and changes nothing else.
    painted: Cell<Option<Painted>>,
}

impl HoverTimer {
    /// Sets the current target. A different target hides the text and
    /// starts the wait again; the same target changes nothing. Returns true
    /// if text that was shown is now hidden.
    pub fn rest(&mut self, target: Option<HoverTarget>, now: Instant) -> bool {
        if self.target.map(|(current, _)| current) == target {
            return false;
        }
        self.target = target.map(|target| (target, now));
        self.dismissed = false;
        self.hide()
    }

    /// Notes whether the pointer chose the current target, rather than
    /// keyboard focus.
    pub fn set_from_pointer(&mut self, from_pointer: bool) {
        self.from_pointer = from_pointer;
    }

    /// Hides the text and starts the wait again on the same target, for a
    /// pan or zoom. Returns true if text that was shown is now hidden.
    pub fn restart(&mut self, now: Instant) -> bool {
        if let Some((_, since)) = &mut self.target {
            *since = now;
        }
        self.hide()
    }

    /// Hides the shown text for Escape. It stays hidden until the target
    /// changes, even while the same target's text would show again
    /// (ui-layer.md, section 5, rule 11). Returns true if text was shown.
    pub fn dismiss(&mut self) -> bool {
        let shown = self.hide();
        self.dismissed |= shown;
        shown
    }

    /// True while the shown text was shown for the pointer, not the focus.
    pub fn shown_for_pointer(&self) -> bool {
        self.from_pointer && self.shown().is_some()
    }

    /// Hides the text and forgets where it was painted. Returns true if it
    /// was shown.
    fn hide(&mut self) -> bool {
        self.painted.set(None);
        std::mem::take(&mut self.shown)
    }

    /// Records where the shown text was painted.
    pub fn painted(&self, painted: Painted) {
        self.painted.set(Some(painted));
    }

    /// True when the pointer at `point` keeps the shown text, whatever is
    /// under it now: the text was shown for the pointer, and the point is
    /// on its box, on its target, or on the strip between them
    /// ([`kudelma_ui::hint_keeps`], the runtime's rule for panels). `anchor`
    /// is the target's place now. If it moved since the text was painted,
    /// the box is not where it was drawn, so nothing keeps it.
    pub fn keeps(&self, point: Point, anchor: Rect) -> bool {
        let Some(painted) = self.painted.get() else {
            return false;
        };
        self.from_pointer
            && self.shown() == Some(painted.target)
            && painted.anchor == anchor
            && kudelma_ui::hint_keeps(point, painted.text_box, anchor)
    }

    /// When the waiting text is due, or `None` if nothing is waiting. A
    /// shown or dismissed text is not waiting, so it asks for no more
    /// frames.
    pub fn due(&self) -> Option<Instant> {
        match self.target {
            Some((_, since)) if !self.shown && !self.dismissed => Some(since + HOVER_DELAY),
            _ => None,
        }
    }

    /// Shows the text if it is due at `now`. Returns true if it just
    /// appeared.
    pub fn tick(&mut self, now: Instant) -> bool {
        if self.due().is_some_and(|due| now >= due) {
            self.shown = true;
            return true;
        }
        false
    }

    /// The target whose text is showing.
    pub fn shown(&self) -> Option<HoverTarget> {
        self.target.filter(|_| self.shown).map(|(target, _)| target)
    }
}

/// Widest a line of hover text may be, in screen pixels, on a canvas
/// `canvas_width` wide. Usually the style's widest box less its padding,
/// but less on a narrow canvas, so the box always fits beside the inspector
/// and text wraps instead of being clipped.
pub fn text_width(canvas_width: f32, style: &Style) -> f32 {
    let hover = &style.canvas.hover;
    let room = hover.max_width.min(canvas_width - 2.0 * hover.gap);
    (room - 2.0 * hover.padding).max(1.0)
}

/// Where a hover text box of `size` goes: centred above `anchor`, or below
/// it when there is no room above, and always inside `bounds`. All in
/// screen coordinates. Returns the box's top-left corner.
pub fn place(size: Size, anchor: Rect, bounds: Rect, style: &Style) -> Point {
    let gap = style.canvas.hover.gap;
    let above = anchor.y - gap - size.height;
    let y = if above >= bounds.y + gap {
        above
    } else {
        anchor.y + anchor.height + gap
    };
    let x = anchor.center_x() - size.width * 0.5;
    let clamp = |value: f32, low: f32, high: f32| value.min(high).max(low);
    Point::new(
        clamp(x, bounds.x + gap, bounds.x + bounds.width - gap - size.width),
        clamp(y, bounds.y + gap, bounds.y + bounds.height - gap - size.height),
    )
}

/// Where a hover text box of `size` goes when it must not cover what is
/// above `anchor`: centred below it, or above it when there is no room
/// below, and always inside `bounds`. All in screen coordinates. Returns
/// the box's top-left corner.
pub fn place_below(size: Size, anchor: Rect, bounds: Rect, style: &Style) -> Point {
    let gap = style.canvas.hover.gap;
    let below = anchor.y + anchor.height + gap;
    let y = if below + size.height <= bounds.y + bounds.height - gap {
        below
    } else {
        anchor.y - gap - size.height
    };
    let x = anchor.center_x() - size.width * 0.5;
    let clamp = |value: f32, low: f32, high: f32| value.min(high).max(low);
    Point::new(
        clamp(x, bounds.x + gap, bounds.x + bounds.width - gap - size.width),
        clamp(y, bounds.y + gap, bounds.y + bounds.height - gap - size.height),
    )
}

#[cfg(test)]
mod tests;
