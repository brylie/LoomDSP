//! Hover text (ui-layer.md, section 5, rule 11): the text an element sets
//! with [`Element::hover_text`](crate::Element::hover_text), shown by the
//! runtime itself, since hover runs no update and no panel of the app's
//! hears it.
//!
//! - **Which shows.** The hovered element's, or the focused element's,
//!   whichever input moved last (Brylie's decision, 2026-11-17), at once.
//! - **Escape** hides it until what it belongs to changes.
//! - **It stays while the pointer is on it**, or between it and its
//!   element, so it can be read.
//! - **Where.** Above its element, its left edge at the element's, moved in
//!   to stay in the window; below the element when there is no room above.
//!
//! It is laid out with the window, after the panels, with its own
//! [`Layout`], and painted last in the Overlays layer. It has no node: it
//! is its element's description (section 7, rule 23), set from the same
//! string when the element's [`Access`](crate::access::Access) has none.

use crate::element::{Element, Length};
use crate::layout::Layout;
use kudelma_ui_core::{Color, Point, Rect, Size, TextMeasure, TextStyle, UiId};

/// How hover text looks: the app fills it from its style tokens
/// ([`App::hint_style`](crate::App::hint_style)), as it fills
/// [`PanelStyle`](crate::paint::PanelStyle).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HintStyle {
    /// The text's size and weight.
    pub text: TextStyle,
    /// The text's colour.
    pub colour: Color,
    /// The box's fill.
    pub background: Color,
    /// The box's border colour.
    pub border: Color,
    /// The border's width, in logical pixels.
    pub border_width: f32,
    /// The box's corner radius.
    pub radius: f32,
    /// The room between the border and the text, on every side.
    pub padding: f32,
    /// The widest the box grows before its text wraps.
    pub max_width: f32,
    /// The room between the box and its element.
    pub gap: f32,
    /// The least room between the box and each edge of the window, so its
    /// border is never cut there.
    pub margin: f32,
}

/// What the runtime keeps between frames to choose the hover text. Which
/// input moved last is told by the focus's move count ([`Focus`]): the
/// pointer records the count when it moves over an element of ours, so a
/// focus move after that, even in the same frame, raises the count past
/// it, and a pointer move after a focus move records the new count.
///
/// [`Focus`]: crate::focus::Focus
#[derive(Debug, Default)]
pub(crate) struct Chooser {
    /// The focus's move count when the pointer last moved over an element.
    /// `None` until it has: the focus then decides alone.
    pointer_at: Option<u64>,
    /// The element whose text Escape hid, with the focus's move count and
    /// the hover's move count then: it shows again once either changes.
    hidden: Option<(UiId, u64, u64)>,
}

impl Chooser {
    /// The pointer moved over one of the runtime's elements, with the
    /// focus moved `moves` times so far: the pointer is the latest input.
    pub(crate) fn pointer_moved(&mut self, moves: u64) {
        self.pointer_at = Some(moves);
    }

    /// Whether the pointer moved at least as recently as focus.
    pub(crate) fn pointer_last(&self, moves: u64) -> bool {
        self.pointer_at.is_some_and(|at| at >= moves)
    }

    /// The element whose hover text shows, of the `hovered` element and
    /// the `focused` one, each with its text if it has any: the one whose
    /// input moved last, or the other when it has none (Brylie's decision,
    /// 2026-11-17). `hover` is the hovered element, with text or not, and
    /// `moves` the focus's move count. An Escape is forgotten once the
    /// focus moved or the hover changed since it.
    pub(crate) fn choose(
        &mut self,
        hovered: Option<(UiId, String)>,
        focused: Option<(UiId, String)>,
        hover: u64,
        moves: u64,
    ) -> Option<(UiId, String)> {
        let pick = if self.pointer_last(moves) {
            hovered.or(focused)
        } else {
            focused.or(hovered)
        };
        if let Some((_, at, over)) = &self.hidden
            && (*at != moves || *over != hover)
        {
            self.hidden = None;
        }
        pick.filter(|(id, _)| self.hidden.as_ref().map(|(hid, _, _)| hid) != Some(id))
    }

    /// Hides the hover text of `shown` until the focus moves past `moves`
    /// or the hover leaves `hover`. Returns true when something was hidden.
    pub(crate) fn hide(&mut self, shown: Option<&UiId>, hover: u64, moves: u64) -> bool {
        let Some(id) = shown else {
            return false;
        };
        if self.hidden.as_ref().is_some_and(|(hid, _, _)| hid == id) {
            return false;
        }
        self.hidden = Some((id.clone(), moves, hover));
        true
    }
}

/// The hover text the window shows, laid out.
pub(crate) struct Shown {
    /// The element it belongs to.
    pub(crate) source: UiId,
    /// The layer it is painted in: the overlays, or the question when its
    /// element is in one.
    pub(crate) layer: crate::view::Layer,
    /// Its text.
    text: String,
    /// Its box and text, laid out alone.
    pub(crate) layout: Layout,
    /// Where its box is in the window.
    pub(crate) rect: Rect,
}

impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shown")
            .field("source", &self.source)
            .field("text", &self.text)
            .field("rect", &self.rect)
            .finish_non_exhaustive()
    }
}

/// Lays out `text`, the hover text of the element at `anchor`, in a window
/// of `window` size, with `style`, and places it above the element, or
/// below it when there is no room above. The box stays inside the window
/// with the style's margin to spare at every edge, so its border is never
/// cut (section 5, rule 11).
pub(crate) fn place(
    source: UiId,
    text: String,
    anchor: Rect,
    window: Size,
    style: &HintStyle,
    measure: &mut dyn TextMeasure,
    layer: crate::view::Layer,
) -> Shown {
    let mut layout = Layout::new(UiId::panel("kudelma-ui-hover-text"));
    layout.rebuild(
        Element::text(text.clone(), style.text)
            .wrap()
            .colour(style.colour)
            .padding(style.padding)
            .max_width(style.max_width.min(window.width - 2.0 * style.margin).max(0.0))
            .width(Length::Shrink)
            .background(style.background)
            .border(style.border_width, style.border)
            .radius(style.radius),
    );
    layout.compute(window, measure);
    let size = layout.size();
    let margin = style.margin;
    let x = anchor.x.min(window.width - margin - size.width).max(margin);
    let above = anchor.y - style.gap - size.height;
    let y = if above >= margin {
        above
    } else {
        (anchor.y + anchor.height + style.gap)
            .min(window.height - margin - size.height)
            .max(margin)
    };
    let rect = Rect::new(Point::new(x, y), size);
    Shown {
        source,
        layer,
        text,
        layout,
        rect,
    }
}

impl Shown {
    /// The box, the current anchor, and the narrow strip linking them keep the hint.
    pub(crate) fn keeps(&self, point: Point, anchor: Rect) -> bool {
        hint_keeps(point, self.rect, anchor)
    }
}

/// True when a pointer at `point` keeps hover text open: it is on the text's
/// box `text_box`, on its element `anchor`, or on the strip between the two
/// where they line up (section 5, rule 11; WCAG 2.2, SC 1.4.13, Hoverable).
/// All three are in the same coordinates. *Why one function:* the runtime's
/// panels and the patch canvas keep their hover text by the same rule, so
/// the two cannot drift apart.
pub fn hint_keeps(point: Point, text_box: Rect, anchor: Rect) -> bool {
    text_box.contains(point) || anchor.contains(point) || strip(text_box, anchor).contains(point)
}

/// The strip between the box `hint` and its element `anchor`, one above
/// the other, across the width they share: the way from one to the other.
/// Empty when they share no width.
fn strip(hint: Rect, anchor: Rect) -> Rect {
    let left = hint.x.max(anchor.x);
    let right = (hint.x + hint.width).min(anchor.x + anchor.width);
    let (top, bottom) = if hint.y + hint.height <= anchor.y {
        (hint.y + hint.height, anchor.y)
    } else {
        (anchor.y + anchor.height, hint.y)
    };
    if right <= left || bottom < top {
        return Rect::new(Point::new(left, top), Size::ZERO);
    }
    Rect::new(Point::new(left, top), Size::new(right - left, bottom - top))
}

#[cfg(test)]
mod tests;
