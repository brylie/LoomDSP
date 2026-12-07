//! The runtime's own widget kinds, as one closed list (ADR-0073).
//!
//! A widget kind keeps its data and its behaviour in its own module. That
//! module gives the same set of parts, as functions:
//!
//! - `paint(data, bounds, clip, painter, style)`: draws it in `bounds`,
//!   cut to `clip`.
//! - `key(data, cx, key, modifiers) -> bool`: a key while it has the focus.
//!   True when it took the key.
//! - `step(data, cx, up) -> bool`: a screen reader's Increment (`up`) or
//!   Decrement. True when the kind takes these actions at all.
//! - `press(data, cx, bounds, point) -> bool`: a left press on it. True
//!   when it took the press, so the press is no click and no drag start.
//! - `grabs(data) -> bool`: true when a left press on it is always its
//!   own, so it is never the start of a drag from a drag source.
//! - `sample() -> data`: one of it, for the test that checks every kind.
//!
//! The [`widgets!`] list below names each kind once, with its data type
//! and its module. The macro builds the [`Widget`] enum and one forwarding
//! `match` per part from that list. So a kind whose module lacks a part
//! fails to compile, and a new kind is one module and one line here. A kind
//! that has nothing to do for a part says so in its own module: there are
//! no default parts. A kind that only draws says so with one line,
//! `draws_only!(Data)`, which writes its key, step, press, and grabs parts
//! as ones that take nothing.
//!
//! What a widget does not decide is here too: the order in which the
//! runtime offers a key to a widget, a field, a radio group, and a scroll
//! container is the runtime's key route, not any one kind's.

use crate::paint::{PanelStyle, TextPainter};
use crate::slider::{Slid, Sliding};
use loom_ui_core::{Key, Modifiers, Point, Rect, UiId};
use std::time::Instant;

/// What a widget's parts may use and change while they run: the element's
/// UI ID, the moment, the widgets' lasting state, and the reports for the
/// app. The runtime makes one for each event and sends the reports after.
pub(crate) struct Cx<'a> {
    /// The UI ID of the widget's element.
    pub(crate) id: &'a UiId,
    /// The moment of the event, when the runtime knows it.
    pub(crate) now: Option<Instant>,
    /// Shift held, as last reported.
    pub(crate) shift: bool,
    /// False when the element is turned off, or, for a key or an action,
    /// below the input layer. A part still says whether its kind takes the
    /// event, but changes nothing.
    pub(crate) live: bool,
    /// The sliders' lasting state: the drag, the group of keys, and the
    /// last press (`Pointer::slide`).
    pub(crate) slide: &'a mut Sliding,
    /// What a slider reports to the app through `App::slid`.
    pub(crate) slid: Vec<Slid>,
}

impl<'a> Cx<'a> {
    /// A context for the widget `id` at `now`, with `shift` held or not,
    /// `live` or not.
    pub(crate) fn new(id: &'a UiId, now: Option<Instant>, shift: bool, live: bool, slide: &'a mut Sliding) -> Self {
        Self {
            id,
            now,
            shift,
            live,
            slide,
            slid: Vec::new(),
        }
    }
}

/// Declares the widget kinds: each line is the variant, its data, and the
/// module that holds its parts.
macro_rules! widgets {
    ($( $(#[$doc:meta])* $variant:ident($data:ty) => $module:ident, )*) => {
        /// One of the runtime's own widget kinds, with what it shows, as a
        /// laid-out element holds it.
        #[derive(Debug, Clone, PartialEq)]
        pub(crate) enum Widget {
            $( $(#[$doc])* $variant($data), )*
        }

        impl Widget {
            /// Draws it in `bounds`, cut to `clip`.
            pub(crate) fn paint(&self, bounds: Rect, clip: Rect, painter: &mut dyn TextPainter, style: &PanelStyle) {
                match self {
                    $( Self::$variant(data) => crate::$module::paint(data, bounds, clip, painter, style), )*
                }
            }

            /// A key while it has the focus. True when it took the key.
            pub(crate) fn key(&self, cx: &mut Cx<'_>, key: Key, modifiers: Modifiers) -> bool {
                match self {
                    $( Self::$variant(data) => crate::$module::key(data, cx, key, modifiers), )*
                }
            }

            /// A screen reader's Increment (`up`) or Decrement. True when
            /// the kind takes these actions.
            pub(crate) fn step(&self, cx: &mut Cx<'_>, up: bool) -> bool {
                match self {
                    $( Self::$variant(data) => crate::$module::step(data, cx, up), )*
                }
            }

            /// A left press at `point` on it, laid out in `bounds`. True
            /// when it took the press.
            pub(crate) fn press(&self, cx: &mut Cx<'_>, bounds: Rect, point: Point) -> bool {
                match self {
                    $( Self::$variant(data) => crate::$module::press(data, cx, bounds, point), )*
                }
            }

            /// True when a left press on it is its own, never a drag
            /// source's drag.
            pub(crate) fn grabs(&self) -> bool {
                match self {
                    $( Self::$variant(data) => crate::$module::grabs(data), )*
                }
            }

            /// One of each kind, for the tests that check every kind.
            #[cfg(test)]
            pub(crate) fn samples() -> Vec<Self> {
                vec![$( Self::$variant(crate::$module::sample()), )*]
            }
        }
    };
}

widgets! {
    /// A slider (ui-layer.md, section 5, rule 16).
    Slider(crate::slider::Slider) => slider,
    /// A check box's box, on or off.
    CheckMark(bool) => check,
    /// A radio's mark, chosen or not.
    RadioMark(bool) => radio_mark,
    /// A select's V, or a chosen option's tick.
    Glyph(crate::glyph::Glyph) => glyph,
    /// One of the host's vector icons.
    Icon(crate::element::IconLook) => icon,
    /// Boxes the app places by hand.
    Drawing(Vec<crate::paint::Quad>) => drawing,
}

/// Writes the key, step, press, and grabs parts of a kind that only draws:
/// each takes nothing. Its module calls it with its data type, so the
/// choice is written in the kind's own module, never assumed.
macro_rules! draws_only {
    ($data:ty) => {
        /// Takes no key: this kind only draws.
        pub(crate) fn key(
            _data: &$data,
            _cx: &mut crate::widget::Cx<'_>,
            _key: loom_ui_core::Key,
            _modifiers: loom_ui_core::Modifiers,
        ) -> bool {
            false
        }

        /// Takes no Increment or Decrement: this kind only draws.
        pub(crate) fn step(_data: &$data, _cx: &mut crate::widget::Cx<'_>, _up: bool) -> bool {
            false
        }

        /// Takes no press: a press on it is the element's around it.
        pub(crate) fn press(
            _data: &$data,
            _cx: &mut crate::widget::Cx<'_>,
            _bounds: loom_ui_core::Rect,
            _point: loom_ui_core::Point,
        ) -> bool {
            false
        }

        /// False: a press on it never stops a drag source's drag.
        pub(crate) fn grabs(_data: &$data) -> bool {
            false
        }
    };
}
pub(crate) use draws_only;

impl Widget {
    /// The widget an element of `kind` shows, if it is one. Every kind of
    /// element is named, so a new one needs a decision here.
    pub(crate) fn of_kind(kind: &crate::element::Kind) -> Option<Self> {
        use crate::element::Kind;
        match kind {
            Kind::Slider(slider) => Some(Self::Slider(*slider)),
            Kind::CheckMark { on } => Some(Self::CheckMark(*on)),
            Kind::RadioMark { selected } => Some(Self::RadioMark(*selected)),
            Kind::Glyph(glyph) => Some(Self::Glyph(*glyph)),
            Kind::Icon(look) => Some(Self::Icon(*look)),
            Kind::Drawing(quads) => Some(Self::Drawing(quads.clone())),
            Kind::Row
            | Kind::Column
            | Kind::Stack
            | Kind::Text { .. }
            | Kind::Field { .. }
            | Kind::Scroll(_)
            | Kind::RadioGroup
            | Kind::Radio
            | Kind::CheckBox
            | Kind::Select(_)
            | Kind::Space
            | Kind::Slot(_)
            | Kind::Custom(_) => None,
        }
    }
}

#[cfg(test)]
mod tests;
