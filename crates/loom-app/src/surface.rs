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
use loom_canvas::{ControlPart, HoverText, PanelValues, PanelView, WidgetValue, WidgetView, WidgetViewKind};
use loom_core::{Controller, Graph, ModuleId, ModuleNames, ParamRange, ParamSpec, WidgetKind};
use loom_patch::{Exposed, Hierarchy, ItemIndex, ItemRef, ModulePath};
use std::collections::BTreeMap;

/// The place of a widget on its tile's panel, as the canvas counts them. On
/// a sub-patch tile it is not the place of the item the widget shows
/// ([`ItemIndex`]): [`item_of`] and [`widget_of`] lead from one to the
/// other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WidgetIndex(pub usize);

/// Every widget on the surface of the sub-patch tile `instance`, with the
/// item each shows. The one place that says which widget shows which item.
/// Until a surface has a designed panel, each exposed parameter has one
/// widget, in the order the items were exposed. An exposed display has none
/// yet.
pub fn surface_widgets(hierarchy: &Hierarchy, instance: ModuleId) -> impl Iterator<Item = (WidgetIndex, ItemIndex)> {
    hierarchy
        .exposed_items(instance)
        .filter(|(_, exposed)| exposed.param().is_some())
        .enumerate()
        .map(|(widget, (item, _))| (WidgetIndex(widget), item))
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
    widget_of(hierarchy, ModuleId(tile), item).map(|widget| widget.0)
}

/// True when widget `widget` of tile `tile` is a control, not a light or a
/// display. Every surface widget is a control until displays can be
/// exposed.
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
/// (`targets::display_word`): `value` for one with no module's panel to
/// read, which no sub-patch surface has today.
pub fn display_word(graph: &Graph, hierarchy: &Hierarchy, tile: u32, widget: usize) -> &'static str {
    let tile = part_tile(hierarchy, tile);
    graph
        .node(ModuleId(tile))
        .and_then(|node| node.descriptor.panel.widgets.get(widget))
        .map_or("value", |widget| crate::targets::display_word(&widget.kind))
}

/// A slot tile shows its part's panel, so a control on it is the part's:
/// the part's id for a slot tile, else the tile itself (sub-patches.md,
/// Slots).
pub fn part_tile(hierarchy: &Hierarchy, tile: u32) -> u32 {
    hierarchy.part_of_slot(ModuleId(tile)).map_or(tile, |part| part.0)
}

/// The widget a surface control takes: the one the inner tile shows for
/// that parameter, when a control there binds it alone (panels.md, The
/// same widget on both sides). A parameter with no such control, because it
/// is shown only in the inspector or bound through a widget with two
/// values, takes the widget its kind of value gets (panels.md, Default
/// panels, Which widget). An exposure of a nested sub-patch's surface item
/// takes that surface's widget. A member that cannot be found gets a knob;
/// its control then moves nothing.
pub fn surface_kind(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId, item: ItemIndex) -> WidgetKind {
    let Some(exposed) = hierarchy.exposed_item(instance, item) else {
        return WidgetKind::Knob;
    };
    let member = hierarchy.path_of(instance).child(exposed.module);
    let Some(member_id) = hierarchy.ids().get(&member) else {
        return WidgetKind::Knob;
    };
    if hierarchy.definition_of(member_id).is_some() {
        return match hierarchy.exposed_index(member_id, &exposed.item.name) {
            Some(inner) => surface_kind(graph, hierarchy, member_id, inner),
            None => WidgetKind::Knob,
        };
    }
    let (Some(node), Some(param)) = (graph.node(member_id), exposed.param()) else {
        return WidgetKind::Knob;
    };
    let d = node.descriptor;
    if let Some(w) = d
        .panel
        .widgets
        .iter()
        .find(|w| w.is_control() && w.binds(param) && w.params().count() == 1)
    {
        return w.kind;
    }
    node.parameter_index(param)
        .and_then(|index| d.params.get(index))
        .map_or(WidgetKind::Knob, derived_kind)
}

/// The widget a kind of value gets when nothing else says (panels.md,
/// Default panels, Which widget): a toggle for a whole number from 0 to 1
/// with no choice names, a segmented control for 2 to 4 names, radio
/// buttons for 5, a select list for more, and a knob for anything else.
fn derived_kind(spec: &ParamSpec) -> WidgetKind {
    if !spec.options.integer {
        return WidgetKind::Knob;
    }
    let choices = spec.options.choices.len();
    match choices {
        0 if spec.min == 0.0 && spec.max == 1.0 => WidgetKind::Toggle,
        0 => WidgetKind::Knob,
        2..=4 => WidgetKind::Segmented {
            width: (choices * 3) as u8,
        },
        5 => WidgetKind::Radio,
        _ => WidgetKind::Select,
    }
}

impl App {
    /// [`control_target`] for the open patch.
    pub(crate) fn control_target(&self, tile: u32, widget: WidgetIndex, part: ControlPart) -> Option<ControlTarget> {
        control_target(
            self.session.controller.graph(),
            &self.session.hierarchy,
            tile,
            widget,
            part,
        )
    }
}

/// The surface of the sub-patch tile `instance`: one widget per exposed
/// item, in the order the items were exposed, each the widget the item has
/// inside ([`surface_kind`]), labelled with its surface name, and with
/// hover text that names the inner module and parameter it controls
/// (panels.md, Exposed controls in a sub-patch). Widgets flow left to
/// right on the panel grid and wrap at 12 units; each row is as tall as
/// its tallest widget (panels.md, Default panels, Layout). With nothing
/// exposed the panel is empty.
pub fn surface_panel(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId) -> PanelView {
    if hierarchy.definition_of(instance).is_none() {
        return empty_surface();
    }
    let path = hierarchy.path_of(instance);
    let widgets: Vec<WidgetView> = surface_widgets(hierarchy, instance)
        .filter_map(|(_, item)| Some((item, hierarchy.exposed_item(instance, item)?)))
        .map(|(item, exposed)| {
            let target = item_target(graph, hierarchy, instance, item);
            let kind = surface_kind(graph, hierarchy, instance, item);
            let (description, controls) = inner_text(graph, hierarchy, &path, exposed);
            // A surface item the enclosing sub-patch exposes again is an
            // exposed control too, with the mark and the note.
            let further = hierarchy
                .exposure_of(instance, &exposed.outward())
                .map(|(_, name)| name);
            let note = match &further {
                Some(name) => format!("Controls {controls}. Exposed as {name}"),
                None => format!("Controls {controls}"),
            };
            // Bound to an empty slot's role parameter: it says why it does
            // nothing (sub-patches.md, Empty slots).
            let empty = hierarchy
                .exposed_empty_slot(instance, item)
                .and_then(|id| hierarchy.slot(id));
            let (description, note) = match empty {
                Some(slot) => (
                    format!("{} has no part. Swap one in from the tile's menu.", slot.name()),
                    None,
                ),
                None => (description, Some(note)),
            };
            WidgetView {
                kind: view_kind(kind, target.as_ref().map(|t| &t.spec)),
                x: 0,
                y: 0,
                label: exposed.name.clone(),
                hover: HoverText {
                    description,
                    name: None,
                    note,
                    connection: None,
                },
                hidden: false,
                exposed: further.is_some(),
                inert: empty.is_some(),
            }
        })
        .collect();
    flow_layout(widgets)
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

/// A surface with nothing on it: the tile shows its name and ports.
fn empty_surface() -> PanelView {
    PanelView {
        width: 10,
        height: 2,
        widgets: Vec::new(),
    }
}

/// Places `widgets` on the panel grid in order, left to right, wrapping
/// at [`SURFACE_WIDTH`] units; each row is as tall as its tallest widget,
/// and the panel is as wide as its widest row, at least as wide as an
/// empty surface (panels.md, Default panels, Layout).
fn flow_layout(mut widgets: Vec<WidgetView>) -> PanelView {
    let (mut x, mut y, mut row_height, mut width) = (0u8, 0u8, 0u8, 0u8);
    for widget in &mut widgets {
        let (w, h) = widget.size();
        if x > 0 && x + w > SURFACE_WIDTH {
            x = 0;
            y += row_height;
            row_height = 0;
        }
        widget.x = x;
        widget.y = y;
        x += w;
        row_height = row_height.max(h);
        width = width.max(x);
    }
    let empty = empty_surface();
    PanelView {
        width: width.max(empty.width),
        height: if widgets.is_empty() {
            empty.height
        } else {
            y + row_height
        },
        widgets,
    }
}

/// Where a surface row wraps, in grid units: four knobs wide (panels.md,
/// Default panels, Layout).
const SURFACE_WIDTH: u8 = 12;

/// The canvas widget for a surface control of kind `kind` whose parameter
/// is `spec`: a knob, fader, or number steps through a whole number's
/// values, and a choice widget shows the parameter's choice names
/// (panels.md, Choice names). A kind the surface cannot show yet gets a
/// knob.
pub(crate) fn view_kind(kind: WidgetKind, spec: Option<&ParamSpec>) -> WidgetViewKind {
    let steps = spec
        .filter(|spec| spec.options.integer)
        .map_or(0, |spec| (spec.max - spec.min) as u32);
    let choices = || {
        spec.map_or_else(Vec::new, |spec| {
            spec.options.choices.iter().map(ToString::to_string).collect()
        })
    };
    match kind {
        WidgetKind::Knob => WidgetViewKind::Knob { steps },
        WidgetKind::Fader { vertical } => WidgetViewKind::Fader { vertical, steps },
        WidgetKind::Number => WidgetViewKind::Number {
            steps,
            key_step: spec
                .and_then(|spec| Some(spec.options.key_step? / (spec.max - spec.min)))
                .unwrap_or(0.0),
        },
        WidgetKind::Button { .. } => WidgetViewKind::Button,
        WidgetKind::Toggle => WidgetViewKind::Toggle,
        WidgetKind::Radio => WidgetViewKind::Radio { options: choices() },
        WidgetKind::Select => WidgetViewKind::Select {
            options: spec.map_or_else(Vec::new, ParamSpec::value_names),
        },
        WidgetKind::Segmented { width } => WidgetViewKind::Segmented {
            options: choices(),
            width,
        },
        _ => WidgetViewKind::Knob { steps },
    }
}

/// The description a surface control shows, and what it controls: the
/// member's name and the parameter's label, such as "Filter › Cutoff",
/// naming the nested sub-patch and its surface item when the member is
/// one.
fn inner_text(graph: &Graph, hierarchy: &Hierarchy, instance: &ModulePath, exposed: &Exposed) -> (String, String) {
    let member = instance.child(exposed.module);
    let member_id = hierarchy.ids().get(&member);
    let description = hierarchy
        .resolve_exposed(instance, exposed)
        .and_then(|(id, param)| {
            let node = graph.node(id)?;
            let index = node.parameter_index(&param)?;
            Some(node.descriptor.params[index].description.to_string())
        })
        .unwrap_or_default();
    let (member_name, param_label) = match member_id {
        Some(id) if hierarchy.definition_of(id).is_some() => {
            (hierarchy.tile_name(id).unwrap_or_default(), exposed.item.name.clone())
        }
        Some(id) => match graph.node(id) {
            Some(node) => (
                node.descriptor.name.to_string(),
                node.parameter_index(&exposed.item.name)
                    .map_or(exposed.item.name.clone(), |i| {
                        node.descriptor.params[i].label.to_string()
                    }),
            ),
            None => (format!("module {}", exposed.module), exposed.item.name.clone()),
        },
        None => (format!("module {}", exposed.module), exposed.item.name.clone()),
    };
    (description, format!("{member_name} › {param_label}"))
}

/// Fills the values of every surface control from the inner parameter it
/// moves: position and text in the exposed range, the modulation mark of
/// the inner parameter's assignments (only `dragged` while its arc is
/// dragged), and the live value while an assignment is on, as
/// `scene::update_panel_values` does for module controls.
pub fn surface_values(
    values: &mut PanelValues,
    controller: &Controller,
    hierarchy: &Hierarchy,
    reaches: &BTreeMap<(ModuleId, usize), Vec<Reach>>,
    dragged: Option<&((ModuleId, usize), Reach)>,
) {
    let graph = controller.graph();
    for instance in instances(hierarchy) {
        for (WidgetIndex(index), item) in surface_widgets(hierarchy, instance) {
            let slot = hierarchy.slot_of_part(instance);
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
            let key = (target.module, target.index);
            let all = reaches.get(&key).map_or(&[][..], Vec::as_slice);
            let assigned = match dragged {
                Some((dragged_key, reach)) if *dragged_key == key => std::slice::from_ref(reach),
                _ => all,
            };
            let live = (target.kind.has_range() && all.iter().any(|r| r.enabled))
                .then(|| controller.modulated(target.module, target.index))
                .flatten();
            let widget_value = WidgetValue {
                position: crate::scene::control_position(target.kind, &target.spec, value),
                text: crate::param::format(&target.spec, value),
                modulation: crate::modulation::mark(target.kind, &target.spec, value, assigned),
                live,
                ..WidgetValue::default()
            };
            // A sub-patch part's surface is drawn on its slot's tile too.
            if let Some(slot) = slot {
                values.set(slot.0, index, widget_value.clone());
            }
            values.set(instance.0, index, widget_value);
        }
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
        for WidgetIndex(index) in widgets_of(hierarchy, instance, &name) {
            let Some(value) = values.get(instance.0, index).filter(|value| value.live != live) else {
                continue;
            };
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
fn instances(hierarchy: &Hierarchy) -> Vec<ModuleId> {
    hierarchy
        .ids()
        .paths()
        .filter(|(path, _)| hierarchy.definition_at(path).is_some())
        .map(|(_, id)| id)
        .collect()
}

#[cfg(test)]
mod tests;
