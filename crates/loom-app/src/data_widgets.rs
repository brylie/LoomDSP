//! What each data widget on a module's panel shows (panel-widgets.md, Step
//! grid): a step grid's lanes from the descriptor, and its cells from the
//! node's pattern, for the canvas's [`DataViews`].
//!
//! The canvas keeps each grid's picture until its data changes, so the app
//! works the data out on every refresh and hands it over; only a grid whose
//! cells differ builds again.

use loom_canvas::{DataViews, GridCell, GridData, GridLaneView, GridView, LaneForm};
use loom_core::{Controller, DataKind, GridSpec, LaneKind, ModuleDescriptor, Node, Pattern, SlotData, Widget};
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

/// What a lane of kind `kind` draws.
fn form(kind: LaneKind) -> LaneForm {
    match kind {
        LaneKind::Gates => LaneForm::Gates,
        LaneKind::Values => LaneForm::Values,
        LaneKind::Both => LaneForm::Both,
        LaneKind::Chords => LaneForm::Chords,
    }
}

/// The lane kinds of the pattern slot the step grid `widget` of `d` is on.
fn lane_kinds(d: &ModuleDescriptor, widget: &Widget) -> &'static [LaneKind] {
    let slot = widget.data_slot().and_then(|name| d.data_index(name));
    match slot.map(|index| d.data[index].kind) {
        Some(DataKind::Pattern(pattern)) => pattern.lanes,
        _ => &[],
    }
}

/// The canvas view of the step grid `widget`, `spec`, on `d`'s panel: each
/// lane's name and what it holds, the steps across, and whether it scrolls.
pub(crate) fn grid_view(d: &ModuleDescriptor, widget: &Widget, spec: &GridSpec) -> GridView {
    let kinds = lane_kinds(d, widget);
    GridView {
        lanes: spec
            .lanes
            .iter()
            .zip(kinds)
            .map(|(lane, kind)| GridLaneView {
                label: lane.label.to_string(),
                form: form(*kind),
            })
            .collect(),
        across: spec.across,
        scrolls: d.grid_scrolls(widget),
    }
}

/// What the step grid `widget`, `spec`, of `node` shows now: each lane's
/// cells up to its drawn length. A lane with a length parameter is as long
/// as the parameter's base value, from 1 to the steps its slot holds; a
/// modulated length moves no cells.
pub(crate) fn grid_data(node: &Node, widget: &Widget, spec: &GridSpec) -> GridData {
    let d = node.descriptor;
    let Some(index) = widget.data_slot().and_then(|name| d.data_index(name)) else {
        return GridData::default();
    };
    let DataKind::Pattern(slot) = d.data[index].kind else {
        return GridData::default();
    };
    // A slot at its default holds nothing, and plays its default: the grid
    // shows what plays.
    let default;
    let pattern = match node.data(index) {
        Some(SlotData::Pattern(pattern)) => &**pattern,
        _ => {
            default = match SlotData::played_default(&d.data[index]) {
                SlotData::Pattern(pattern) => pattern,
                _ => std::sync::Arc::new(Pattern::empty()),
            };
            &*default
        }
    };
    let lanes = spec
        .lanes
        .iter()
        .zip(slot.lanes)
        .enumerate()
        .map(|(lane, (shown, kind))| {
            let length = shown
                .length
                .and_then(|name| d.param_index(name))
                .and_then(|p| node.params.get(p))
                .map_or(slot.steps, |&value| (value.round().max(1.0) as usize).min(slot.steps));
            (0..length)
                .map(|step| match kind {
                    LaneKind::Chords => GridCell {
                        on: pattern.chord(lane, step).is_some(),
                        value: 0.0,
                    },
                    _ => {
                        let step = pattern.step(lane, step);
                        GridCell {
                            on: step.on,
                            value: step.value,
                        }
                    }
                })
                .collect()
        })
        .collect();
    GridData { lanes }
}

/// Gives `views` the cells of every step grid in the graph, by module and
/// widget index, and forgets the grids that are gone. Only a grid whose
/// cells changed moves the views' generation.
pub(crate) fn refresh(views: &mut DataViews, controller: &Controller) {
    let mut seen = BTreeSet::new();
    for (id, node) in controller.graph().nodes() {
        for (index, widget) in node.descriptor.panel.widgets.iter().enumerate() {
            if let loom_core::WidgetKind::Grid { spec } = widget.kind {
                views.set(id.0, index, grid_data(node, widget, spec));
                seen.insert((id.0, index));
            }
        }
    }
    views.retain(|module, widget| seen.contains(&(module, widget)));
}
