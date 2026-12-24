//! Each step grid's playing step, from its lanes' playing displays, as the
//! light thread last read them, into the panel values for the canvas's
//! overlay (panel-widgets.md, Step grid, Playing step). A playing display
//! counts from 1, and 0 says nothing plays yet. Each curve's live
//! position comes the same way, as a reading from 0 to 1.

use crate::lights::Light;
use kudelma_canvas::{GridPlaying, PanelValues};
use kudelma_core::{Controller, WidgetKind};
use kudelma_patch::Hierarchy;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// The step a playing display's `reading` says, from 0: `None` for 0,
/// before the first step, or for a reading that is no step.
pub(crate) fn step_of(reading: f32) -> Option<usize> {
    let step = reading.round();
    (step.is_finite() && step >= 1.0).then(|| step as usize - 1)
}

/// Writes every step grid's playing steps into `values`, from `lights`,
/// keyed by tile, grid widget, and lane. A light is keyed by its owner,
/// the module, and the marks by the tile that draws them, a slot's for its
/// part. A grid with no playing display has none.
pub(crate) fn fill_playing(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    lights: &BTreeMap<Light, f32>,
) {
    for (id, node) in controller.graph().nodes() {
        let tile = crate::surface::drawn_tile(hierarchy, id.0);
        for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
            let WidgetKind::Grid { spec } = w.kind else {
                continue;
            };
            let displays: Vec<Option<&str>> = spec.lanes.iter().map(|lane| lane.playing).collect();
            let playing = displays.iter().any(Option::is_some).then(|| GridPlaying {
                steps: (0..displays.len())
                    .map(|lane| {
                        displays[lane]?;
                        lights.get(&(id.0, widget, lane)).copied().and_then(step_of)
                    })
                    .collect(),
                // One display for every lane of more than one marks the
                // column as one.
                column: displays.len() > 1 && displays.iter().all(|d| d.is_some() && *d == displays[0]),
            });
            values.set_grid_playing(tile, widget, playing);
        }
    }
}

/// Writes every curve's live position into `values`, from `lights`, keyed
/// by tile and curve widget, kept from 0 to 1. A curve with no position
/// display, or whose light has no reading yet, has none (panel-widgets.md,
/// Curve, Live position).
pub(crate) fn fill_positions(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    lights: &BTreeMap<Light, f32>,
) {
    for (id, node) in controller.graph().nodes() {
        let tile = crate::surface::drawn_tile(hierarchy, id.0);
        for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
            let WidgetKind::Curve { spec } = w.kind else {
                continue;
            };
            let position = spec
                .position
                .and_then(|_| lights.get(&(id.0, widget, 0)).copied())
                .filter(|x| x.is_finite())
                .map(|x| x.clamp(0.0, 1.0));
            values.set_curve_position(tile, widget, position);
        }
    }
}
