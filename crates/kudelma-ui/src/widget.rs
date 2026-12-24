//! The widget family of the kind registry (`kind.rs`, ADR-0073): the
//! kinds the runtime runs itself, and what their parts share.
//!
//! A widget kind keeps its data and its behaviour in its own module. That
//! module gives the same set of parts, as functions:
//!
//! - `paint(data, bounds, clip, painter, style)`: draws it in `bounds`,
//!   cut to `clip`.
//! - `key_first(data, cx, press) -> bool`: a key while it has the focus,
//!   at the early step of the key route, before hover text, Tab, and the
//!   keys an element around it takes first. A select's keys come here.
//!   True when it took the key.
//! - `key(data, cx, press) -> bool`: a key while it has the focus, at the
//!   later step, after activation. A slider's and a number box's keys
//!   come here. True when it took the key.
//! - `step(data, cx, up) -> bool`: a screen reader's Increment (`up`) or
//!   Decrement. True when the kind takes these actions at all.
//! - `press(data, cx, bounds, point) -> bool`: a left press on it. True
//!   when it took the press, so the press is no click and no drag start.
//! - `grabs(data) -> bool`: true when a left press on it is always its
//!   own, so it is never the start of a drag from a drag source.
//! - `arrange(data) -> Arrange`: how it arranges the elements inside it,
//!   a part every kind in the registry has: a select sits beside its
//!   label.
//! - `sample() -> data`: one of it, for the test that checks every kind.
//!
//! The registry in `kind.rs` names each kind once, with its data type and
//! its module. Its macro builds the [`Widget`] enum and one forwarding
//! `match` per part from that list. So a kind whose module lacks a part
//! fails to compile, and a new kind is one module and one line in the
//! registry. A kind
//! that has nothing to do for a part says so in its own module: there are
//! no default parts. A kind that only draws says so with one line,
//! `draws_only!(Data)`, which writes its key, step, press, and grabs parts
//! as ones that take nothing.
//!
//! What a widget does not decide is here too: the order in which the
//! runtime offers a key to a widget, a field, and a scroll container is
//! the runtime's key route, not any one kind's.

pub(crate) use crate::kind::Widget;
use crate::select::{Open, Select, Typed};
use crate::slider::{Slid, Sliding};
use kudelma_ui_core::{Key, Modifiers, UiId};
use std::time::Instant;

/// A key press, as a widget's key parts hear it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct KeyPress<'a> {
    /// The key.
    pub(crate) key: Key,
    /// The modifiers held with it.
    pub(crate) modifiers: Modifiers,
    /// The text it types, if any.
    pub(crate) text: Option<&'a str>,
}

impl<'a> KeyPress<'a> {
    /// The press `event` is, if it is a key press.
    pub(crate) fn of(event: &'a kudelma_ui_core::Event) -> Option<Self> {
        let kudelma_ui_core::Event::Key(kudelma_ui_core::KeyEvent::Pressed {
            key, modifiers, text, ..
        }) = event
        else {
            return None;
        };
        Some(Self {
            key: *key,
            modifiers: *modifiers,
            text: text.as_deref(),
        })
    }
}

/// Whether an element hears an event: two facts, which each kind combines
/// as its rules say. A slider hears a key only when both allow it; a
/// select's keys ask only for the input layer, and a press only whether
/// it is turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gate {
    /// The element is turned off.
    pub(crate) off: bool,
    /// The element is in a layer that takes input.
    pub(crate) in_layer: bool,
}

/// The widgets' lasting state, which outlasts one layout: the runtime
/// keeps it, and a kind's part reaches it here.
pub(crate) struct Lasting<'a> {
    /// The sliders' drag, group of keys, and last press (`Pointer::slide`).
    pub(crate) slide: &'a mut Sliding,
    /// A select's type-ahead (`Window::typed`).
    pub(crate) typed: &'a mut Typed,
    /// The open list of a select, if one is open (`Window::select`).
    pub(crate) open: Option<&'a Open>,
}

/// What a part asks the runtime to do once it returns, in order. A part
/// never calls the runtime: it reads `Cx` and writes these.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Effect {
    /// Tell the app a slider moved (`App::slid`).
    Slid(Slid),
    /// Open the list of the select `id`, showing `select`, with the option
    /// at `at` highlighted.
    Open {
        /// The select.
        id: UiId,
        /// What it shows, boxed as in `Widget::Select` so this enum stays small.
        select: Box<Select>,
        /// The option to highlight.
        at: usize,
    },
    /// Move the open list's highlight to this option.
    Highlight(usize),
    /// Choose the open list's highlighted option, and close it.
    Choose,
    /// Close the open list with no choice.
    Close,
    /// Ask the app to open this number box for typing, starting with this
    /// text or holding its value (`App::typing`).
    Type(UiId, Option<String>),
}

/// What a widget's parts may use and change while they run: the element's
/// UI ID, the moment, whether it hears the event, the widgets' lasting
/// state, and the effects for the runtime. The runtime makes one for each
/// event and applies the effects after.
pub(crate) struct Cx<'a> {
    /// The UI ID of the widget's element.
    pub(crate) id: &'a UiId,
    /// The moment of the event, when the runtime knows it.
    pub(crate) now: Option<Instant>,
    /// Shift held, as last reported.
    pub(crate) shift: bool,
    /// Whether the element hears the event.
    pub(crate) gate: Gate,
    /// The widgets' lasting state.
    pub(crate) lasting: Lasting<'a>,
    /// What the runtime does after the part returns.
    pub(crate) effects: Vec<Effect>,
}

impl<'a> Cx<'a> {
    /// A context for the widget `id` at `now`, with `shift` held or not.
    pub(crate) fn new(id: &'a UiId, now: Option<Instant>, shift: bool, gate: Gate, lasting: Lasting<'a>) -> Self {
        Self {
            id,
            now,
            shift,
            gate,
            lasting,
            effects: Vec::new(),
        }
    }

    /// True when the element is on and in the layer that takes input.
    pub(crate) fn live(&self) -> bool {
        !self.gate.off && self.gate.in_layer
    }
}

/// Writes the key, step, press, and grabs parts of a kind that only draws:
/// each takes nothing. Its module calls it with its data type, so the
/// choice is written in the kind's own module, never assumed.
macro_rules! draws_only {
    ($data:ty) => {
        /// Takes no key at the early step: this kind only draws.
        pub(crate) fn key_first(
            _data: &$data,
            _cx: &mut crate::widget::Cx<'_>,
            _press: &crate::widget::KeyPress<'_>,
        ) -> bool {
            false
        }

        /// Takes no key: this kind only draws.
        pub(crate) fn key(
            _data: &$data,
            _cx: &mut crate::widget::Cx<'_>,
            _press: &crate::widget::KeyPress<'_>,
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
            _bounds: kudelma_ui_core::Rect,
            _point: kudelma_ui_core::Point,
        ) -> bool {
            false
        }

        /// False: a press on it never stops a drag source's drag.
        pub(crate) fn grabs(_data: &$data) -> bool {
            false
        }

        /// A leaf: it only draws.
        pub(crate) fn arrange(_data: &$data) -> crate::layout::Arrange {
            crate::layout::Arrange::Leaf
        }
    };
}
pub(crate) use draws_only;

impl<A: crate::App> crate::Panels<'_, A> {
    /// Carries out what a widget's part asked for, in order: a slider's
    /// reports go to the app together, as one batch.
    pub(crate) fn apply(&mut self, effects: Vec<Effect>) {
        let mut slid = Vec::new();
        for effect in effects {
            match effect {
                Effect::Slid(report) => slid.push(report),
                Effect::Open { id, select, at } => self.open_select(&id, *select, at),
                Effect::Highlight(index) => self.highlight_option(index),
                Effect::Choose => self.choose_highlighted(),
                Effect::Close => self.close_select(),
                Effect::Type(id, start) => {
                    if let Some(message) = self.app.typing(&id, start.as_deref()) {
                        self.waker.send(message);
                    }
                }
            }
        }
        self.report_slid(slid);
    }
}

#[cfg(test)]
mod tests;
