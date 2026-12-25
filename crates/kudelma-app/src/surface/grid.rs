//! A whole crossing grid on a surface: one widget, drawn from the grid of
//! the module inside, whose cells move the instance's parameters through
//! the grid's parts (panel-widgets.md, Crossing grid, Exposed on a
//! surface).

use super::*;
use kudelma_canvas::ControlPart;

/// The parameter a cell's level or mute moves, on the grid that the item
/// `item` of `instance` draws: the part that stands for it, as a knob or
/// a toggle. `None` for a part that names no one cell.
pub(super) fn cell_target(
    graph: &Graph,
    hierarchy: &Hierarchy,
    instance: ModuleId,
    item: ItemIndex,
    part: ControlPart,
) -> Option<ControlTarget> {
    let (cell, mute, kind) = match part {
        ControlPart::Level(cell) => (cell, false, WidgetKind::Knob),
        ControlPart::Mute(cell) => (cell, true, WidgetKind::Toggle),
        ControlPart::Main | ControlPart::Second | ControlPart::Both => return None,
    };
    let part = hierarchy.grid_cell(graph, instance, item, usize::from(cell), mute)?;
    let target = item_target(graph, hierarchy, instance, part)?;
    Some(ControlTarget { kind, ..target })
}

/// The view of the grid that the item `item` of `instance` draws, as the
/// module inside draws it on its own tile.
pub(super) fn grid_view(
    graph: &Graph,
    hierarchy: &Hierarchy,
    instance: ModuleId,
    item: ItemIndex,
) -> Option<WidgetViewKind> {
    let (module, spec) = hierarchy.grid_at(graph, instance, item)?;
    let node = graph.node(module)?;
    let view = kudelma_canvas::CrossingsView {
        on_surface: true,
        ..crate::crossings::view(node.descriptor, spec)
    };
    Some(WidgetViewKind::Crossings(Box::new(view)))
}

/// The value of the grid that the item `item` of `instance` draws: the
/// cells of the module inside, as its own tile shows them.
pub(super) fn grid_value(
    controller: &Controller,
    hierarchy: &Hierarchy,
    (instance, item): (ModuleId, ItemIndex),
    reaches: &BTreeMap<(ModuleId, usize), Vec<Reach>>,
    source: &mut crate::scene::LiveSource<'_>,
) -> Option<WidgetValue> {
    let (module, spec) = hierarchy.grid_at(controller.graph(), instance, item)?;
    let node = controller.graph().node(module)?;
    Some(crate::crossings::grid_value(
        controller,
        reaches,
        source,
        (module, node),
        spec,
    ))
}
