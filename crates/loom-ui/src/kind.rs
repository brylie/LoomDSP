//! Every kind of element, in one registry (ADR-0073).
//!
//! This is the one place that lists what an element can be. Each line
//! names a kind, the data it holds, and the module that holds everything
//! else about it: its configuration, its layout, its drawing, its keys,
//! and its lasting state. To see all the kinds, read the [`kinds!`] call
//! below; to see everything about one kind, open its module.
//!
//! The kinds come in two families, because they do different jobs:
//!
//! - **Widgets** (`widget.rs`): kinds the runtime runs itself, such as the
//!   slider, the select, and the radio. Their parts are listed in
//!   `widget.rs`: `paint`, the two key steps, `step`, `press`, `grabs`.
//! - **Blocks**: kinds that lay out or hold others: the flows (row,
//!   column, stack, space, and a check box's row), a text, a text field, a
//!   scroll container, a slot for another panel, and a custom element.
//!   Their part is `grow`: the node the layout adds for them, and what the
//!   layout keeps of them. A field's keys, a scroll container's, and a
//!   custom element's still run at their own places in the runtime's key
//!   route, which is the next thing to put in one table.
//!
//! Every kind, in either family, gives `arrange` (how it arranges its
//! children) and `sample` (one of it, for the tests that check every
//! kind). The macro builds, from the one list:
//!
//! - [`Kind`], what an [`Element`](crate::Element) is, which its
//!   constructors in `element.rs` fill in;
//! - [`Widget`] and [`Block`], each with one forwarding `match` per part
//!   of its family;
//! - [`Kind::arrange`], for every kind; and
//! - [`Kind::split`], which hands a kind's data to its family as the
//!   layout adds it, with no copy.
//!
//! A module that lacks a part fails to compile, and there is no wildcard
//! arm anywhere in the generated code, so a new kind is its module and one
//! line here.

use crate::layout::{Arrange, Grow, Leaf};
use crate::paint::{PanelStyle, TextPainter};
use crate::widget::{Cx, KeyPress};
use loom_ui_core::{Point, Rect};

/// Declares every kind: a section for each family, and in each a line per
/// kind with its variant, its data, and the module that holds its parts.
macro_rules! kinds {
    (
        widgets {
            $( $(#[$wdoc:meta])* $wvariant:ident($wdata:ty) => $($wmodule:ident)::+, )*
        }
        blocks {
            $( $(#[$bdoc:meta])* $bvariant:ident($bdata:ty) => $($bmodule:ident)::+, )*
        }
    ) => {
        /// What kind of element it is, with its configuration.
        #[derive(Debug, Clone, PartialEq)]
        pub(crate) enum Kind {
            $( $(#[$wdoc])* $wvariant($wdata), )*
            $( $(#[$bdoc])* $bvariant($bdata), )*
        }

        impl Kind {
            /// How it arranges its children.
            pub(crate) fn arrange(&self) -> Arrange {
                match self {
                    $( Self::$wvariant(data) => crate::$($wmodule)::+::arrange(data), )*
                    $( Self::$bvariant(data) => crate::$($bmodule)::+::arrange(data), )*
                }
            }

            /// Its family, holding its data, as the layout adds it.
            pub(crate) fn split(self) -> Part {
                match self {
                    $( Self::$wvariant(data) => Part::Widget(Widget::$wvariant(data)), )*
                    $( Self::$bvariant(data) => Part::Block(Block::$bvariant(data)), )*
                }
            }

            /// One of each kind, for the tests that check every kind.
            #[cfg(test)]
            pub(crate) fn samples() -> Vec<Self> {
                vec![
                    $( Self::$wvariant(crate::$($wmodule)::+::sample()), )*
                    $( Self::$bvariant(crate::$($bmodule)::+::sample()), )*
                ]
            }
        }

        /// One of the runtime's own widgets, with what it shows, as a
        /// laid-out element holds it.
        #[derive(Debug, Clone, PartialEq)]
        pub(crate) enum Widget {
            $( $(#[$wdoc])* $wvariant($wdata), )*
        }

        impl Widget {
            /// Draws it in `bounds`, cut to `clip`.
            pub(crate) fn paint(&self, bounds: Rect, clip: Rect, painter: &mut dyn TextPainter, style: &PanelStyle) {
                match self {
                    $( Self::$wvariant(data) => crate::$($wmodule)::+::paint(data, bounds, clip, painter, style), )*
                }
            }

            /// A key while it has the focus, at the key route's early step.
            /// True when it took the key.
            pub(crate) fn key_first(&self, cx: &mut Cx<'_>, press: &KeyPress<'_>) -> bool {
                match self {
                    $( Self::$wvariant(data) => crate::$($wmodule)::+::key_first(data, cx, press), )*
                }
            }

            /// A key while it has the focus, at the key route's later step.
            /// True when it took the key.
            pub(crate) fn key(&self, cx: &mut Cx<'_>, press: &KeyPress<'_>) -> bool {
                match self {
                    $( Self::$wvariant(data) => crate::$($wmodule)::+::key(data, cx, press), )*
                }
            }

            /// A screen reader's Increment (`up`) or Decrement. True when
            /// the kind takes these actions.
            pub(crate) fn step(&self, cx: &mut Cx<'_>, up: bool) -> bool {
                match self {
                    $( Self::$wvariant(data) => crate::$($wmodule)::+::step(data, cx, up), )*
                }
            }

            /// A left press at `point` on it, laid out in `bounds`. True
            /// when it took the press.
            pub(crate) fn press(&self, cx: &mut Cx<'_>, bounds: Rect, point: Point) -> bool {
                match self {
                    $( Self::$wvariant(data) => crate::$($wmodule)::+::press(data, cx, bounds, point), )*
                }
            }

            /// True when a left press on it is its own, never a drag
            /// source's drag.
            pub(crate) fn grabs(&self) -> bool {
                match self {
                    $( Self::$wvariant(data) => crate::$($wmodule)::+::grabs(data), )*
                }
            }

            /// One of each widget kind, for the tests that check them.
            #[cfg(test)]
            pub(crate) fn samples() -> Vec<Self> {
                vec![$( Self::$wvariant(crate::$($wmodule)::+::sample()), )*]
            }
        }

        /// One of the kinds that lay out or hold others, with what it
        /// holds, as the layout adds it.
        #[derive(Debug, Clone, PartialEq)]
        pub(crate) enum Block {
            $( $(#[$bdoc])* $bvariant($bdata), )*
        }

        impl Block {
            /// Its node's content, as the layout adds it, with what the
            /// layout keeps of it written to `grow`.
            pub(crate) fn grow(self, grow: &mut Grow<'_>) -> Option<Leaf> {
                match self {
                    $( Self::$bvariant(data) => crate::$($bmodule)::+::grow(data, grow), )*
                }
            }

            /// One of each block kind, for the tests that check them.
            #[cfg(test)]
            pub(crate) fn samples() -> Vec<Self> {
                vec![$( Self::$bvariant(crate::$($bmodule)::+::sample()), )*]
            }
        }
    };
}

kinds! {
    widgets {
        /// A slider's track and thumb (ui-layer.md, section 5, rule 16).
        Slider(crate::slider::Slider) => slider,
        /// A select: a closed list of named choices, its chosen label, then
        /// its V (section 5, rule 18).
        Select(Box<crate::select::Select>) => select,
        /// A radio group, or one radio: its mark, then its label and its
        /// note (section 6, rule 9).
        Radio(crate::radio::RadioPart) => radio,
        /// A check box's box, with its check mark when on.
        CheckMark(bool) => check,
        /// A radio's round mark, filled when the radio is chosen.
        RadioMark(bool) => radio_mark,
        /// A drawn mark: a select's V, or a chosen option's tick.
        Glyph(crate::glyph::Glyph) => glyph,
        /// One of the host's vector icons.
        Icon(crate::element::IconLook) => icon,
        /// Boxes the app places by hand, which the host draws.
        Drawing(Vec<crate::paint::Quad>) => drawing,
    }
    blocks {
        /// A row, a column, a stack, empty space, or a check box's row.
        Flow(crate::flow::Flow) => flow,
        /// A piece of text (section 5).
        Text(crate::text::TextBlock) => text,
        /// A text field: the app's text, edited in place, on one line, or
        /// on many for a text area (section 6, rule 13).
        Field(crate::field::FieldBlock) => field::block,
        /// A window onto its one child, which scrolls up and down inside it
        /// (section 5, rule 12).
        Scroll(crate::element::ScrollStyle) => layout::scroll,
        /// The place of another panel, named by its key.
        Slot(loom_ui_core::UiId) => slot,
        /// A custom element: its state, drawing, and input are the app's
        /// (section 9).
        Custom(crate::CustomKind) => custom::block,
    }
}

/// What an element is, by its family, as the layout adds it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Part {
    /// One of the runtime's own widgets.
    Widget(Widget),
    /// One that lays out or holds others.
    Block(Block),
}

#[cfg(test)]
mod tests;
