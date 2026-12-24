//! Plain geometry, colour, input event, and identity types for a UI layer.
//!
//! This crate is the bottom of Kudelma's own UI layer (ADR-0041,
//! `docs/design/ui-layer.md`). It holds the values every other part passes
//! around: where something is, how big it is, what colour it has, what the
//! pointer and the keys did, which shape the pointer takes ([`Cursor`]),
//! which element is which ([`UiId`]), and how
//! large a piece of text is ([`TextMeasure`]). It depends on no UI toolkit and on no
//! Kudelma crate, so a tool that has nothing to do with patches can use it.
//!
//! # Units
//!
//! Every length is an `f32`. The crate does not say what one unit is. A
//! caller that lays out a window uses logical pixels; a caller that draws a
//! zoomable canvas may use its own world units.
//!
//! The Y axis points down, as on a screen: a larger `y` is lower.
//!
//! # Rules
//!
//! The types follow a few rules, chosen for hit-testing and layout:
//!
//! - **A rectangle is half-open.** It holds its left and top edges, and not
//!   its right and bottom edges. Two rectangles side by side then never both
//!   claim the point on their shared edge.
//! - **Rectangles that only touch do not overlap.** An overlap with no area
//!   is no overlap, for the same reason.
//! - **An element is named by what it shows.** A [`UiId`] is built from the
//!   app's own names and numbers, never from a position on screen, so it
//!   stays the same when the things around it change.
//! - **A colour is four channels as given.** The crate does no colour space
//!   conversion. What a renderer does with the channels is its own concern.
//!
//! # Example
//!
//! ```
//! use kudelma_ui_core::{Point, Rect, Size};
//!
//! let button = Rect::new(Point::new(10.0, 10.0), Size::new(80.0, 24.0));
//! assert!(button.contains(Point::new(10.0, 10.0)));
//! assert!(!button.contains(Point::new(90.0, 10.0)));
//! ```

mod color;
mod cursor;
mod geometry;
mod input;
mod text;
mod ui_id;

pub use color::Color;
pub use cursor::Cursor;
pub use geometry::{Point, Rect, Size, Vector};
pub use input::{Code, Event, ImeEvent, Key, KeyEvent, Modifiers, Platform, PointerButton, PointerEvent, ScrollDelta};
pub use text::{Face, Span, TextMeasure, TextStyle, Weight};
pub use ui_id::{IdKey, IdTable, ParseUiIdError, UiId};
