//! The lights, readouts, meters, and scopes of a tile, and what each reads.

use super::*;

/// A display on a tile, with the module it reads.
pub struct TileDisplay<'a> {
    /// The tile that owns it (a slot's part, not the slot) and its widget
    /// index.
    pub key: (u32, usize),
    /// The module it reads, and what that module is.
    pub module: ModuleId,
    /// The module's node.
    pub node: &'a loom_core::Node,
    /// What it is, bound to the module's own display value or output.
    pub widget: Widget,
}

impl TileDisplay<'_> {
    /// The display value it reads, by its index and its spec, for a light, a
    /// readout, or a meter on one.
    pub fn value(&self) -> Option<(usize, &'static loom_core::DisplaySpec)> {
        let d = self.node.descriptor;
        let index = d.display_index(self.widget.bind())?;
        Some((index, &d.displays[index]))
    }

    /// The output it reads, for a meter or a scope on one.
    pub fn output(&self) -> Option<loom_core::OutputRef> {
        let name = self.widget.bind();
        let port = self.node.descriptor.outputs.iter().position(|p| p.name == name)?;
        Some(loom_core::OutputRef {
            module: self.module,
            port,
        })
    }
}

/// The displays on the panels of `tiles`: a module's own, and the ones on a
/// sub-patch's surface, each with the module it reads however deep that is
/// (panels.md, Exposed controls in a sub-patch, One reading, several
/// widgets). In a stack that is copy 0.
pub fn tile_displays<'a>(
    graph: &'a Graph,
    hierarchy: &'a Hierarchy,
    tiles: &'a [u32],
) -> impl Iterator<Item = TileDisplay<'a>> + 'a {
    tiles
        .iter()
        .flat_map(move |&tile| -> Box<dyn Iterator<Item = TileDisplay<'a>> + 'a> {
            let id = ModuleId(tile);
            match graph.node(id) {
                Some(node) => Box::new(
                    node.descriptor
                        .panel
                        .widgets
                        .iter()
                        .enumerate()
                        .filter(|(_, w)| !w.is_control())
                        .map(move |(index, &widget)| TileDisplay {
                            key: (tile, index),
                            module: id,
                            node,
                            widget,
                        }),
                ),
                None => Box::new(
                    surface_widgets(hierarchy, id)
                        .filter_map(move |(index, item)| surface_display(graph, hierarchy, id, index, item)),
                ),
            }
        })
}

/// The display at `widget` on `tile`, or `None` for a control and for a
/// widget that is no more.
pub fn tile_display<'a>(
    graph: &'a Graph,
    hierarchy: &'a Hierarchy,
    tile: u32,
    widget: usize,
) -> Option<TileDisplay<'a>> {
    let id = ModuleId(tile);
    match graph.node(id) {
        Some(node) => {
            let shown = *node.descriptor.panel.widgets.get(widget)?;
            (!shown.is_control()).then_some(TileDisplay {
                key: (tile, widget),
                module: id,
                node,
                widget: shown,
            })
        }
        None => surface_display(
            graph,
            hierarchy,
            id,
            WidgetIndex(widget),
            item_of(hierarchy, id, WidgetIndex(widget))?,
        ),
    }
}

/// Marks `view`, the widget `widget` of the module `module`, when it is
/// exposed on the sub-patch around it, and says so in its hover text
/// (sub-patches.md, Exposing).
pub fn mark_exposed(
    hierarchy: &Hierarchy,
    module: ModuleId,
    descriptor: &ModuleDescriptor,
    widget: &Widget,
    view: &mut WidgetView,
) {
    let item = if widget.is_control() {
        Some(ItemRef::param(widget.bind()))
    } else {
        loom_patch::shown_item(descriptor, widget)
    };
    if let Some((_, name)) = item.and_then(|item| hierarchy.exposure_of(module, &item)) {
        view.exposed = true;
        view.hover.note = Some(format!("Exposed as {name}"));
    }
}

/// What the display `item` on the sub-patch tile `instance` shows, in the
/// words of the module inside.
pub fn display_description(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId, item: ItemIndex) -> String {
    let Some((module, shown)) = hierarchy.exposed_display(instance, item) else {
        return String::new();
    };
    let Some(d) = graph.node(module).map(|node| node.descriptor) else {
        return String::new();
    };
    display_texts(d, &shown).map_or_else(String::new, |(_, description)| description.to_string())
}

/// The label and the description of the display value or the output `item`
/// of a module.
pub fn display_texts(d: &ModuleDescriptor, item: &ItemRef) -> Option<(&'static str, &'static str)> {
    match item.kind {
        ItemKind::Display => {
            let value = d.displays.iter().find(|v| v.name == item.name)?;
            Some((value.label, value.description))
        }
        ItemKind::Output => {
            let port = d.outputs.iter().find(|p| p.name == item.name)?;
            Some((port.label, port.description))
        }
        ItemKind::Param => None,
    }
}

/// What a meter on a sub-patch's surface shows, for the clip lights that
/// follow it: the member it names inside its sub-patch, and the item.
pub type SurfaceMeter = (u32, ItemRef);

/// The meters on outputs on every sub-patch's surface, by sub-patch tile and
/// widget.
pub fn surface_meters(graph: &Graph, hierarchy: &Hierarchy) -> BTreeMap<(u32, usize), SurfaceMeter> {
    let mut meters = BTreeMap::new();
    for instance in instances(hierarchy) {
        for (index, item) in surface_widgets(hierarchy, instance) {
            let shown = surface_display(graph, hierarchy, instance, index, item);
            if shown.is_some_and(|d| d.widget.kind == WidgetKind::Meter && d.output().is_some())
                && let Some(exposed) = hierarchy.exposed_item(instance, item)
            {
                meters.insert((instance.0, index.0), (exposed.module, exposed.item.clone()));
            }
        }
    }
    meters
}

/// The display widget `index` of the sub-patch tile `instance` shows `item`
/// with, or `None` for a control and for a module this build does not have.
pub fn surface_display<'a>(
    graph: &'a Graph,
    hierarchy: &Hierarchy,
    instance: ModuleId,
    index: WidgetIndex,
    item: ItemIndex,
) -> Option<TileDisplay<'a>> {
    let (module, shown) = hierarchy.exposed_display(instance, item)?;
    let node = graph.node(module)?;
    let d = node.descriptor;
    let name = match shown.kind {
        ItemKind::Display => d.displays.iter().map(|v| v.name).find(|name| *name == shown.name)?,
        ItemKind::Output => d.outputs.iter().map(|p| p.name).find(|name| *name == shown.name)?,
        ItemKind::Param => return None,
    };
    let widget = match surface_kind(graph, hierarchy, instance, item) {
        WidgetKind::Light => Widget::light(0, 0, name),
        WidgetKind::Readout { width } => Widget::readout(0, 0, width, name),
        WidgetKind::Meter => Widget::meter(0, 0, name),
        WidgetKind::Scope => Widget::scope(0, 0, name),
        _ => return None,
    };
    Some(TileDisplay {
        key: (instance.0, index.0),
        module,
        node,
        widget,
    })
}

/// The display value the item `item` of `instance` shows, or `None` for an
/// output, a parameter, and a module this build does not have.
pub(super) fn display_value<'a>(
    graph: &'a Graph,
    hierarchy: &Hierarchy,
    instance: ModuleId,
    item: ItemIndex,
) -> Option<&'a loom_core::DisplaySpec> {
    let (module, shown) = hierarchy.exposed_display(instance, item)?;
    let descriptor = graph.node(module)?.descriptor;
    (shown.kind == ItemKind::Display)
        .then(|| descriptor.displays.iter().find(|d| d.name == shown.name))
        .flatten()
}
