//! What the controls on a surface show now.

use super::*;

/// Fills the values of every surface control from the inner parameter it
/// moves: position and text in the exposed range, the modulation mark of
/// the inner parameter's assignments (only `dragged` while its arc is
/// dragged), and the live value while an assignment is on, as
/// `scene::update_panel_values` does for module controls. Live positions come
/// from `source`.
#[expect(
    clippy::too_many_arguments,
    reason = "reads each source of a panel value; a struct would hold borrows only for this call"
)]
pub fn surface_values(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    reaches: &BTreeMap<(ModuleId, usize), Vec<Reach>>,
    dragged: Option<&((ModuleId, usize), Reach)>,
    shown: &crate::scene::ShownValues,
    texts: &crate::scene::TextValues,
    holds: &crate::clip::ClipHolds,
    source: &mut crate::scene::LiveSource<'_>,
) {
    let graph = controller.graph();
    for instance in instances(hierarchy) {
        let slot = hierarchy.slot_of_part(instance);
        for (WidgetIndex(index), item) in surface_widgets(hierarchy, instance) {
            if let Some(display) = surface_display(graph, hierarchy, instance, WidgetIndex(index), item) {
                let value = crate::scene::display_value(&display, controller, shown, texts, holds);
                for tile in slot.into_iter().chain([instance]) {
                    values.set_live(tile.0, index, value.clone());
                }
                continue;
            }
            if let Some(value) = super::grid::grid_value(controller, hierarchy, (instance, item), reaches, source) {
                for tile in slot.into_iter().chain([instance]) {
                    values.refresh(tile.0, index, value.clone());
                }
                continue;
            }
            let Some(target) = item_target(graph, hierarchy, instance, item) else {
                // Bound to an empty slot: drawn dimmed (sub-patches.md,
                // Empty slots).
                let nothing = WidgetValue {
                    dimmed: hierarchy.exposed_empty_slot(instance, item).is_some(),
                    ..WidgetValue::default()
                };
                values.set(instance.0, index, nothing.clone());
                if let Some(slot) = slot {
                    values.set(slot.0, index, nothing);
                }
                continue;
            };
            let Some(node) = graph.node(target.module) else {
                continue;
            };
            let value = node.params[target.index];
            // As on the inner module's own tile (panel-widgets.md, A toggle
            // a cable drives).
            let driven = driven_widget(node, target.index)
                .and_then(|w| crate::scene::driven_toggle(controller, target.module, w));
            let value = driven.as_ref().map_or(value, |(state, _)| *state);
            let key = (target.module, target.index);
            let all = reaches.get(&key).map_or(&[][..], Vec::as_slice);
            let assigned = match dragged {
                Some((dragged_key, reach)) if *dragged_key == key => std::slice::from_ref(reach),
                _ => all,
            };
            let live = (target.kind.shows_reach() && all.iter().any(|r| r.enabled))
                .then(|| source.position(controller, target.module, target.index))
                .flatten();
            let widget_value = WidgetValue {
                position: crate::scene::control_position(target.kind, &target.spec, value),
                text: crate::param::format(&target.spec, value),
                modulation: crate::modulation::mark(target.kind, &target.spec, value, assigned),
                live,
                driven: driven.map(|(_, why)| why),
                beyond: beyond(&target.spec, value),
                origin: crate::scene::arc_origin(&target.spec),
                ..WidgetValue::default()
            };
            // A sub-patch part's surface is drawn on its slot's tile too.
            if let Some(slot) = slot {
                values.refresh(slot.0, index, widget_value.clone());
            }
            values.refresh(instance.0, index, widget_value);
        }
    }
}

/// The toggle on `node`'s own panel for parameter `index`, when an input
/// can decide over it.
pub(crate) fn driven_widget(node: &kudelma_core::Node, index: usize) -> Option<&'static kudelma_core::Widget> {
    let name = node.descriptor.params[index].name;
    node.descriptor
        .panel
        .widgets
        .iter()
        .find(|w| w.driven.is_some() && w.binds(name))
}

/// The end of the control's range `value` is past. Only a front-panel
/// control meets one: a sub-patch's value is kept in its surface's range
/// when the patch is read (panels.md, Values on the front panel).
fn beyond(spec: &ParamSpec, value: f32) -> Option<Beyond> {
    if value < spec.min {
        Some(Beyond::Below)
    } else if value > spec.max {
        Some(Beyond::Above)
    } else {
        None
    }
}

/// Updates the live dots of the surface controls that stand for the
/// parameter `target`, at every level above it, as `scene::update_live_values`
/// does for module controls.
pub fn surface_live_values(
    values: &mut PanelValues,
    hierarchy: &Hierarchy,
    target: (ModuleId, &str),
    live: Option<f32>,
    scope: &crate::scene::LiveScope<'_>,
) {
    let mut at = (target.0, target.1.to_string());
    while let Some((instance, name)) = hierarchy.exposure_of(at.0, &ItemRef::param(&at.1)) {
        if !scope.takes(instance, hierarchy) {
            at = (instance, name);
            continue;
        }
        if let Some(WidgetIndex(index)) = widget_named(hierarchy, instance, &name)
            && let Some(value) = values.get(instance.0, index).filter(|value| value.live != live)
        {
            // The live dot moves while audio plays: a live value.
            let next = WidgetValue { live, ..value.clone() };
            if let Some(slot) = hierarchy.slot_of_part(instance) {
                values.set_live(slot.0, index, next.clone());
            }
            values.set_live(instance.0, index, next);
        }
        at = (instance, name);
    }
}

/// True when a surface control that stands for the parameter `target`, at
/// any level above it, is on a tile in `scope`, so its live dot moves.
pub fn surface_in_scope(hierarchy: &Hierarchy, target: (ModuleId, &str), scope: &crate::scene::LiveScope<'_>) -> bool {
    let mut at = (target.0, target.1.to_string());
    while let Some((instance, name)) = hierarchy.exposure_of(at.0, &ItemRef::param(&at.1)) {
        if scope.takes(instance, hierarchy) {
            return true;
        }
        at = (instance, name);
    }
    false
}
