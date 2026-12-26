//! The surface of a sub-patch tile: the parameters its inside exposes,
//! shown as the widgets they have inside, and the one place that says
//! which parameter a control on any tile moves
//! (`docs/design/sub-patches.md`, Exposing; `docs/design/panels.md`,
//! Exposed controls in a sub-patch).
//!
//! Every control on the canvas is named by its tile id and widget index.
//! On a module tile that pair leads to the module's own parameter through
//! its descriptor. On a sub-patch tile it leads through the hierarchy to
//! an inner module's parameter, as [`ControlTarget`] says. Every path that
//! moves, types into, resets, assigns to, or arms a control resolves the
//! pair here, so a surface control and the inner control it stands for
//! are one parameter with two controls (FR-PANEL-03).

use crate::App;
use crate::modulation::Reach;
use kudelma_canvas::{
    Beyond, ControlPart, FrameView, HoverText, LabelView, PanelValues, PanelView, WidgetValue, WidgetView,
    WidgetViewKind,
};
use kudelma_core::{
    Controller, Graph, ModuleDescriptor, ModuleId, ModuleNames, ParamRange, ParamSpec, Widget, WidgetKind,
};
use kudelma_patch::{
    DesignedPanel, Exposed, FRONT_PANEL, Hierarchy, ItemIndex, ItemKind, ItemRef, LEAST_PANEL, ModulePath, PanelItem,
    flow_places,
};
use std::collections::BTreeMap;

mod displays;
mod grid;
mod layout;
mod values;
mod widgets;

pub use displays::*;
pub use layout::*;
pub use values::*;
pub use widgets::*;

#[cfg(test)]
pub(crate) mod app_tests;
#[cfg(test)]
mod front_tests;
#[cfg(test)]
mod grid_access_tests;
#[cfg(test)]
mod grid_held_tests;
#[cfg(test)]
mod grid_table_tests;
#[cfg(test)]
pub(crate) mod grid_tests;
#[cfg(test)]
mod grid_turn_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unused_tests;
