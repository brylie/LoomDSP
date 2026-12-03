//! The widgets of a tile and the items or parameters behind them, each
//! found by the other.

use super::*;

/// The place of a widget on its tile's panel, as the canvas counts them. On
/// a sub-patch tile it is not the place of the item the widget shows
/// ([`ItemIndex`]): [`item_of`] and [`widget_of`] lead from one to the
/// other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WidgetIndex(pub usize);

/// Every widget on the surface of the sub-patch tile `instance`, with the
/// item each shows. The one place that says which widget shows which item.
/// A designed panel lists its widgets in focus order
/// ([`loom_patch::DesignedPanel`]); a surface that lays itself out has one
/// for each exposed item, in the order exposed.
pub fn surface_widgets(hierarchy: &Hierarchy, instance: ModuleId) -> impl Iterator<Item = (WidgetIndex, ItemIndex)> {
    let panel = hierarchy.panel_of(instance);
    let designed = panel
        .into_iter()
        .flat_map(|panel| &panel.widgets)
        .enumerate()
        .filter_map(move |(widget, w)| Some((WidgetIndex(widget), hierarchy.exposed_index(instance, &w.bind)?)));
    let derived = hierarchy
        .exposed_items(instance)
        .filter(move |_| panel.is_none())
        .map(|(item, _)| (WidgetIndex(item.0), item));
    designed.chain(derived)
}

/// The item the widget `widget` of the sub-patch tile `instance` shows.
pub fn item_of(hierarchy: &Hierarchy, instance: ModuleId, widget: WidgetIndex) -> Option<ItemIndex> {
    surface_widgets(hierarchy, instance)
        .find(|(w, _)| *w == widget)
        .map(|(_, item)| item)
}

/// The first widget of the sub-patch tile `instance` that shows `item`.
pub fn widget_of(hierarchy: &Hierarchy, instance: ModuleId, item: ItemIndex) -> Option<WidgetIndex> {
    surface_widgets(hierarchy, instance)
        .find(|(_, i)| *i == item)
        .map(|(widget, _)| widget)
}

/// What a control on a tile moves: a flat module's parameter, and the
/// widget kind and spec the control works in.
#[derive(Debug, Clone)]
pub struct ControlTarget {
    /// The flat module whose parameter the control moves.
    pub module: ModuleId,
    /// The parameter's index on that module.
    pub index: usize,
    /// The kind of widget the control is.
    pub kind: WidgetKind,
    /// The parameter as the control maps it: within its selected control
    /// range on a module tile (control-ranges.md, rule 4), and within the
    /// exposed range on a sub-patch surface (sub-patches.md, Exposing).
    pub spec: ParamSpec,
}

/// The parameter the control `widget` of tile `tile` moves, or `None` when
/// the tile or widget is gone, or `part` names no one parameter.
/// [`ControlPart::Second`] is the second parameter of an XY pad or a range,
/// which only a module tile has.
pub fn control_target(
    graph: &Graph,
    hierarchy: &Hierarchy,
    tile: u32,
    widget: WidgetIndex,
    part: ControlPart,
) -> Option<ControlTarget> {
    let tile = part_tile(hierarchy, tile);
    if let Some(node) = graph.node(ModuleId(tile)) {
        let d = node.descriptor;
        let w = d.panel.widgets.get(widget.0)?;
        let index = match part {
            // A button in momentary mode is bound to its hold, and
            // otherwise to its latch (clock.md, Button details).
            ControlPart::Main => d.control_param(w, &node.params)?,
            ControlPart::Second => d.param_index(w.second()?)?,
            ControlPart::Both => return None,
        };
        return Some(ControlTarget {
            module: ModuleId(tile),
            index,
            kind: w.kind,
            spec: node.control_spec(index)?,
        });
    }
    if part != ControlPart::Main {
        return None;
    }
    item_target(
        graph,
        hierarchy,
        ModuleId(tile),
        item_of(hierarchy, ModuleId(tile), widget)?,
    )
}

/// The parameter the exposed item `item` of the sub-patch tile `instance`
/// stands for, as a surface control of it moves it.
pub fn item_target(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId, item: ItemIndex) -> Option<ControlTarget> {
    let exposed = hierarchy.exposed_target(instance, item)?;
    let node = graph.node(exposed.module)?;
    let kind = surface_kind(graph, hierarchy, instance, item);
    let index = match kind {
        WidgetKind::Button { mode, hold }
            if node.descriptor.button_mode_for(mode, &node.params)? == loom_core::ButtonMode::Momentary =>
        {
            node.descriptor.param_index(hold)?
        }
        _ => node.parameter_index(&exposed.param)?,
    };
    let spec = node.control_spec(index)?;
    let spec = match exposed.range {
        Some((min, max)) => spec.in_range(ParamRange::new(min, max)),
        None => spec,
    };
    Some(ControlTarget {
        module: exposed.module,
        index,
        kind,
        spec,
    })
}

/// The widget index of the control bound to `name` on tile `tile`: a
/// parameter name on a module tile, an exposed name on a sub-patch tile.
pub fn find_control(graph: &Graph, hierarchy: &Hierarchy, tile: u32, name: &str) -> Option<usize> {
    let tile = part_tile(hierarchy, tile);
    if let Some(node) = graph.node(ModuleId(tile)) {
        return node
            .descriptor
            .panel
            .widgets
            .iter()
            .position(|w| w.is_control() && w.binds(name));
    }
    let item = hierarchy.exposed_index(ModuleId(tile), name)?;
    let exposed = hierarchy.exposed_item(ModuleId(tile), item)?;
    exposed.item.as_param()?;
    widget_of(hierarchy, ModuleId(tile), item).map(|widget| widget.0)
}

/// How many widget places the tile `tile` has.
pub fn widget_count(graph: &Graph, hierarchy: &Hierarchy, tile: u32) -> usize {
    let tile = ModuleId(part_tile(hierarchy, tile));
    match graph.node(tile) {
        Some(node) => node.descriptor.panel.widgets.len(),
        None => surface_widgets(hierarchy, tile)
            .map(|(widget, _)| widget.0 + 1)
            .max()
            .unwrap_or(0),
    }
}

/// True when widget `widget` of tile `tile` is a light or another display. A
/// control bound to an empty slot is not one.
pub fn is_display(graph: &Graph, hierarchy: &Hierarchy, tile: u32, widget: usize) -> bool {
    let tile = part_tile(hierarchy, tile);
    match graph.node(ModuleId(tile)) {
        Some(node) => node
            .descriptor
            .panel
            .widgets
            .get(widget)
            .is_some_and(|w| !w.is_control()),
        None => widget_item(hierarchy, ModuleId(tile), widget).is_some_and(|e| e.item.as_param().is_none()),
    }
}

/// True when widget `widget` of tile `tile` is a control, not a light or a
/// display.
pub fn is_control(graph: &Graph, hierarchy: &Hierarchy, tile: u32, widget: usize) -> bool {
    let tile = part_tile(hierarchy, tile);
    match graph.node(ModuleId(tile)) {
        Some(node) => node
            .descriptor
            .panel
            .widgets
            .get(widget)
            .is_some_and(|w| w.is_control()),
        None => item_of(hierarchy, ModuleId(tile), WidgetIndex(widget))
            .is_some_and(|item| hierarchy.exposed_target(ModuleId(tile), item).is_some()),
    }
}

/// True when widget `widget` of tile `tile` is bound to `name`: a parameter
/// or display value on a module tile, an exposed name on a sub-patch tile.
pub fn widget_binds(graph: &Graph, hierarchy: &Hierarchy, tile: u32, widget: usize, name: &str) -> bool {
    let tile = part_tile(hierarchy, tile);
    match graph.node(ModuleId(tile)) {
        Some(node) => node.descriptor.panel.widgets.get(widget).is_some_and(|w| w.binds(name)),
        None => widget_item(hierarchy, ModuleId(tile), widget).is_some_and(|e| e.name == name),
    }
}

/// The name that finds widget `widget` of tile `tile` again: the bound
/// parameter or display value on a module tile, the exposed name on a
/// sub-patch tile.
pub fn widget_name(graph: &Graph, hierarchy: &Hierarchy, tile: u32, widget: usize) -> Option<String> {
    let tile = part_tile(hierarchy, tile);
    match graph.node(ModuleId(tile)) {
        // A face binds no name: the control channel names it `face`, as its
        // UI ID does (module-faces.md, A face as a panel widget).
        Some(node) => {
            let w = node.descriptor.panel.widgets.get(widget)?;
            Some(if w.face_spec().is_some() { FACE } else { w.bind() }.to_string())
        }
        None => Some(widget_item(hierarchy, ModuleId(tile), widget)?.name.clone()),
    }
}

/// The exposed item widget `widget` of the sub-patch tile `instance` shows.
fn widget_item(hierarchy: &Hierarchy, instance: ModuleId, widget: usize) -> Option<&Exposed> {
    hierarchy.exposed_item(instance, item_of(hierarchy, instance, WidgetIndex(widget))?)
}

/// The name the control channel gives a module's face, one per panel.
pub const FACE: &str = "face";

/// The word for the kind of the display widget at `widget` on `tile`
/// (`targets::display_word`): `value` for one that is no more.
pub fn display_word(graph: &Graph, hierarchy: &Hierarchy, tile: u32, widget: usize) -> &'static str {
    let tile = part_tile(hierarchy, tile);
    let kind = match graph.node(ModuleId(tile)) {
        Some(node) => node.descriptor.panel.widgets.get(widget).map(|w| w.kind),
        None => item_of(hierarchy, ModuleId(tile), WidgetIndex(widget))
            .map(|item| surface_kind(graph, hierarchy, ModuleId(tile), item)),
    };
    kind.map_or("value", |kind| crate::targets::display_word(&kind))
}

/// A slot tile shows its part's panel, so a control on it is the part's:
/// the part's id for a slot tile, else the tile itself (sub-patches.md,
/// Slots).
pub fn part_tile(hierarchy: &Hierarchy, tile: u32) -> u32 {
    hierarchy.part_of_slot(ModuleId(tile)).map_or(tile, |part| part.0)
}

/// The tile that draws the panel of `owner`: the slot's for a slot's part,
/// else its own. The other way from [`part_tile`].
pub fn drawn_tile(hierarchy: &Hierarchy, owner: u32) -> u32 {
    hierarchy.slot_of_part(ModuleId(owner)).map_or(owner, |slot| slot.0)
}

/// The widget an item has on the surface of `instance`: the one its
/// designed panel gives it, or the one the inner tile shows for it
/// ([`Hierarchy::item_facts`]; panels.md, The same widget on both sides). A
/// member that cannot be found gets a knob; its control then moves nothing.
pub fn surface_kind(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId, item: ItemIndex) -> WidgetKind {
    let Some(exposed) = hierarchy.exposed_item(instance, item) else {
        return WidgetKind::Knob;
    };
    let facts = hierarchy.item_facts(graph, &hierarchy.path_of(instance), exposed);
    hierarchy
        .panel_of(instance)
        .and_then(|panel| panel.widget(&exposed.name))
        .map_or(facts.own, |widget| widget.shown(&facts))
}

/// True when widget `widget` of the sub-patch tile `tile` is a surface
/// control bound to an empty slot: drawn, but with nothing behind it
/// (sub-patches.md, Empty slots). It keeps the key of a control, so its UI
/// ID does not change while the slot is empty.
pub fn is_inert(hierarchy: &Hierarchy, tile: u32, widget: usize) -> bool {
    let instance = ModuleId(part_tile(hierarchy, tile));
    item_of(hierarchy, instance, WidgetIndex(widget))
        .is_some_and(|item| hierarchy.exposed_empty_slot(instance, item).is_some())
}

/// Every widget of the sub-patch tile `instance` that shows the item called
/// `name`.
pub fn widgets_of<'a>(
    hierarchy: &'a Hierarchy,
    instance: ModuleId,
    name: &str,
) -> impl Iterator<Item = WidgetIndex> + use<'a> {
    let item = hierarchy.exposed_index(instance, name);
    surface_widgets(hierarchy, instance)
        .filter(move |(_, i)| Some(*i) == item)
        .map(|(widget, _)| widget)
}

/// Every sub-patch tile in the patch, in path order.
pub(crate) fn instances(hierarchy: &Hierarchy) -> Vec<ModuleId> {
    hierarchy
        .ids()
        .paths()
        .filter(|(path, _)| hierarchy.definition_at(path).is_some())
        .map(|(_, id)| id)
        .collect()
}
