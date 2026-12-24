//! A UI runtime: the loop that takes events, calls the app, runs what the
//! app asks for, and decides when to draw.
//!
//! This crate is the middle of Kudelma's own UI layer (ADR-0041,
//! `docs/design/ui-layer.md`, section 2). It sits on [`kudelma_ui_core`] and
//! knows nothing about patches, so another tool can use it.
//!
//! The ideas behind it, and why each is shaped as it is, are in the
//! explainer `docs/learn/how-the-ui-layer-works.md`.
//!
//! # The shape
//!
//! - **The app** is one message type and one `update` that applies one
//!   message and returns its effects. No other path changes app state.
//! - **Effects** are plain values: focus a field, write the clipboard, open
//!   a dialog, run work on another thread, quit. A test can read each one,
//!   run it, or refuse it.
//! - **A driver** feeds the runtime events and carries out its effects: a
//!   window shell, or the headless driver tests use. The runtime names no
//!   window toolkit, so a third driver, such as a plugin host's window, can
//!   be added without changing it.
//! - **The window shell** ([`shell`], the `shell` feature, on by default)
//!   is the driver for a desktop window: `winit` and `wgpu`, in that one
//!   module. The app's side draws each frame through [`shell::Layers`].
//! - **Layout** ([`Element`], [`Layout`], [`Layout::hit`]): a panel builds
//!   a tree of elements keyed by UI ID, and the layout places it, gives each
//!   keyed element's bounds by UI ID, and finds the element under a point.
//!   Sizes follow flexbox's defaults. It needs no GPU, and names no taffy
//!   type in its API. See `examples/layout.rs`. Panels compose through
//!   slots ([`Element::slot`]): the runtime keeps each panel's layout, and
//!   the driver calls [`Runtime::lay_out`] before it draws.
//! - **Drawing panels** ([`Runtime::paint`]): each element's box and text,
//!   in the look it sets, cut to its clips and its slot, which
//!   hit-testing cuts the same way. A shell layer lays out and paints
//!   through [`Panels`], lent with the app in [`shell::Parts`].
//! - **Focus and the accessibility tree** ([`Element::focusable`],
//!   [`Element::access`], [`access`]): a keyed element can be a focus stop
//!   and say what it is to a screen reader. The runtime keeps the focus
//!   among its own elements, moves it with Tab and Shift+Tab in reading
//!   order ([`Runtime::focus_step`]), and builds the window's whole
//!   accessibility tree from the elements' nodes and the custom elements'
//!   parts, keeping the one table of node IDs and sending only what
//!   changed. See `examples/focus.rs`.
//! - **Custom elements** ([`Element::custom`], [`Custom`]): an element
//!   whose state, input, drawing, and nodes the app gives, such as a patch
//!   canvas. The runtime keeps its state by UI ID, hands it the app on
//!   every call, and routes, focuses, and wakes it as any element. See
//!   `examples/custom.rs` and `examples/xy_pad`.
//! - **Live values** ([`Effects::live_text`]): values that move while
//!   audio plays are kept in a table by the UI ID of the element that
//!   shows them, so a new value repaints it and rebuilds no panel, and a
//!   screen reader hears them at most every [`LIVE_INTERVAL`].
//! - **Painting** ([`paint`]): text set with Parley and rounded boxes, in
//!   layers cut to their clips, drawn by [`paint::PaintRenderer`] (the
//!   `gpu` feature, which `shell` turns on) from one glyph atlas. It needs
//!   no window, so a crate that only paints, such as Kudelma's canvas,
//!   takes `gpu` without `shell`.
//! - **Time comes from the driver.** Every call takes the current moment,
//!   and the runtime never reads the clock, so a test decides what time it
//!   is.
//!
//! # Rules
//!
//! - **One message gives one `update`.** Effects run after it returns. A
//!   message an effect produces waits for the next turn.
//! - **Nothing redraws while nothing visible changes.** The runtime asks
//!   for a redraw only when a panel's model changed or an effect asks for
//!   one.
//! - **The loop sleeps** when nothing is queued, nothing animates, and no
//!   deadline is near.

pub mod access;
mod access_tree;
pub use access_tree::{tree_builds, tree_nodes};
pub use runtime::panel_builds;
mod app;
mod check;
#[cfg(feature = "clipboard")]
pub mod clipboard;
mod custom;
mod drag_source;
mod draw;
mod drawing;
mod driver;
pub mod effect;
mod element;
mod event;
mod field;
mod flow;
mod focus;
mod glyph;
pub mod headless;
mod hint;
mod hit;
mod icon;
mod kind;
mod layout;
mod live;
mod number_box;
pub mod paint;
mod pointer;
mod runtime;
mod select;
#[cfg(feature = "shell")]
pub mod shell;
mod slider;
mod slot;
mod still;
mod submenu;
mod text;
mod view;
mod waker;
mod widget;
mod window;

pub use app::{App, Context, Deadline, InputState, TabStep, WindowSpec};
pub use custom::{
    AccessRequest, AccessValue, Custom, CustomEvent, CustomKind, CustomNode, CustomNodes, FramePlan, FrameStep,
    FrameTime, LIVE_INTERVAL, Moment, Out, Used,
};
#[cfg(feature = "gpu")]
pub use custom::{CustomGpu, Gpu, GpuFrame, Pass};
pub use drag_source::DragPhase;
pub use draw::Panels;
pub use driver::{Driver, Paste, Written};
pub use effect::{ClipboardText, ClipboardWritten, Effect, Effects};
pub use element::{
    Align, Element, IconLook, Inline, Length, Looks, MarkSize, Padding, Placement, ScrollStyle, ShadowStyle, StateLook,
};
pub use event::{AccessEvent, Contrast, DriverEvent, Graphics, Ime, Motion, WindowEvent, WindowState};
pub use field::FieldEvent;
pub use focus::{AccessNodes, FocusStep, RingStyle};
pub use hint::{HintStyle, hint_keeps};
pub use hit::Hit;
pub use layout::Layout;
pub use number_box::NumberBox;
pub use pointer::Heard;
pub use runtime::{Counts, Next, Runtime};
pub use select::{Select, SelectStyle};
pub use slider::{Drag, Fill, SlidePhase, Slider, SliderLook};
pub use still::Still;
pub use view::{Layer, View};
pub use waker::{Wake, Waker};
