//! Toggles that a cable decides over: what they show, and which tiles hold one
//! (panel-widgets.md, A toggle a cable drives).

use kudelma_canvas::ModuleView;
use kudelma_core::{Controller, Graph, InputRef, ModuleId, Widget, display};
use kudelma_modules::transport;
use kudelma_patch::Hierarchy;

/// For a toggle that an input decides over, while a cable is in that input:
/// the state now, 1 or 0, from the display value the widget names, and why
/// it takes no press. `None` while the player sets it (panel-widgets.md, A
/// toggle a cable drives).
pub(crate) fn driven_toggle(controller: &Controller, id: ModuleId, w: &Widget) -> Option<(f32, String)> {
    let (display, port) = driven_ports(controller.graph(), id, w)?;
    let on = controller.display(id, display).is_some_and(|state| state >= 0.5);
    let node = controller.graph().node(id)?;
    let label = node.descriptor.input_label(port, &node.params);
    Some((f32::from(u8::from(on)), format!("Set by the cable in {label}")))
}

/// The display value a driven toggle shows and the input that decides over
/// it, while a cable is in that input.
pub(crate) fn driven_ports(graph: &Graph, id: ModuleId, w: &Widget) -> Option<(usize, usize)> {
    let driven = w.driven?;
    let d = graph.node(id)?.descriptor;
    let port = d.input_index(driven.input)?;
    graph.source_of(InputRef { module: id, port })?;
    Some((d.display_index(driven.shows)?, port))
}

/// For the Transport's Run toggle while a cable drives its `run` input:
/// 1 or 0, from the module's `running` display value. `None` otherwise.
pub(super) fn driven_run(controller: &Controller, id: ModuleId, w: &Widget) -> Option<f32> {
    if controller.transport_module() != Some(id) || !w.binds(crate::TRANSPORT_RUN.name()) {
        return None;
    }
    let driven = controller
        .graph()
        .cables()
        .any(|(_, to)| to == InputRef { module: id, port: 0 });
    if !driven && !controller.follows_midi_clock() {
        return None;
    }
    let running = controller.display(
        id,
        controller
            .display_slot(id, display!(transport::TRANSPORT, "running"))
            .ok()?,
    )?;
    Some(if running >= 0.5 { 1.0 } else { 0.0 })
}

/// The tiles of `tiles` with a toggle that a cable decides over now, so the
/// canvas reports them as ones that move.
pub(super) fn driven_tiles(graph: &Graph, hierarchy: &Hierarchy, tiles: &[ModuleView]) -> Vec<u32> {
    tiles
        .iter()
        .filter(|tile| has_driven(graph, hierarchy, tile))
        .map(|tile| tile.id)
        .collect()
}

/// True for a tile with a toggle that a cable decides over now, its own or
/// one a sub-patch shows (panel-widgets.md, A toggle a cable drives).
fn has_driven(graph: &Graph, hierarchy: &Hierarchy, tile: &ModuleView) -> bool {
    (0..tile.panel.widgets.len()).any(|widget| {
        let widget = crate::surface::WidgetIndex(widget);
        let part = kudelma_canvas::ControlPart::Main;
        crate::surface::control_target(graph, hierarchy, tile.id, widget, part)
            .and_then(|target| {
                let toggle = crate::surface::driven_widget(graph.node(target.module)?, target.index)?;
                driven_ports(graph, target.module, toggle)
            })
            .is_some()
    })
}
