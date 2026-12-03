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
use loom_canvas::{
    ControlPart, FrameView, HoverText, LabelView, PanelValues, PanelView, WidgetValue, WidgetView, WidgetViewKind,
};
use loom_core::{
    Controller, Graph, ModuleDescriptor, ModuleId, ModuleNames, ParamRange, ParamSpec, Widget, WidgetKind,
};
use loom_patch::{DesignedPanel, Exposed, FLOW_WIDTH, Hierarchy, ItemIndex, ItemKind, ItemRef, ModulePath, PanelItem};
use std::collections::BTreeMap;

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

/// The surface of the sub-patch tile `instance`: its designed panel, or one
/// widget per exposed item in the order exposed, flowing left to right on
/// the panel grid and wrapping at 12 units (panels.md, Default panels,
/// Layout). Each widget has its surface name or its caption, and hover text
/// that names the inner module and parameter it controls (panels.md, Exposed
/// controls in a sub-patch). With nothing exposed the panel says so.
pub fn surface_panel(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId) -> PanelView {
    if hierarchy.definition_of(instance).is_none() {
        return empty_surface();
    }
    let path = hierarchy.path_of(instance);
    let widgets: Vec<WidgetView> = surface_widgets(hierarchy, instance)
        .filter_map(|(_, item)| Some((item, hierarchy.exposed_item(instance, item)?)))
        .map(|(item, exposed)| surface_widget(graph, hierarchy, instance, &path, item, exposed))
        .collect();
    match hierarchy.panel_of(instance) {
        Some(panel) => designed_layout(panel, hierarchy.item_facts_at(graph, &path), widgets),
        None => flow_layout(widgets),
    }
}

/// The widget that shows `exposed`, the item `item` of `instance`, with no
/// place yet.
fn surface_widget(
    graph: &Graph,
    hierarchy: &Hierarchy,
    instance: ModuleId,
    path: &ModulePath,
    item: ItemIndex,
    exposed: &Exposed,
) -> WidgetView {
    let kind = surface_kind(graph, hierarchy, instance, item);
    let (description, inner) = inner_text(graph, hierarchy, path, instance, item, exposed);
    let does = match exposed.param() {
        Some(_) => "Controls",
        None => "Shows",
    };
    // A surface item the enclosing sub-patch exposes again is exposed too,
    // with the mark and the note.
    let further = hierarchy
        .exposure_of(instance, &exposed.outward())
        .map(|(_, name)| name);
    let note = match &further {
        Some(name) => format!("{does} {inner}. Exposed as {name}"),
        None => format!("{does} {inner}"),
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
    let display = display_value(graph, hierarchy, instance, item);
    let kind = match kind {
        WidgetKind::Light => WidgetViewKind::Light,
        WidgetKind::Readout { width } => WidgetViewKind::Readout { width },
        WidgetKind::Scope => WidgetViewKind::Scope,
        WidgetKind::Meter => WidgetViewKind::Meter {
            zero: display.map_or(0.0, |display| display.range.zero()),
            clips: exposed.item.kind == ItemKind::Output,
        },
        kind => {
            let target = item_target(graph, hierarchy, instance, item);
            view_kind(kind, target.as_ref().map(|t| &t.spec))
        }
    };
    WidgetView {
        // The peak hold readout of a meter on an output takes its caption's
        // row, and a scope's frame fills the widget, as on the inner tile.
        label: match kind {
            WidgetViewKind::Meter { clips: true, .. } | WidgetViewKind::Scope => String::new(),
            _ => exposed.name.clone(),
        },
        kind,
        x: 0,
        y: 0,
        hover: HoverText {
            description,
            name: None,
            note,
            connection: None,
        },
        hidden: false,
        exposed: further.is_some(),
        inert: empty.is_some(),
        given_size: None,
    }
}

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
fn display_value<'a>(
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

/// True when widget `widget` of the sub-patch tile `tile` is a surface
/// control bound to an empty slot: drawn, but with nothing behind it
/// (sub-patches.md, Empty slots). It keeps the key of a control, so its UI
/// ID does not change while the slot is empty.
pub fn is_inert(hierarchy: &Hierarchy, tile: u32, widget: usize) -> bool {
    let instance = ModuleId(part_tile(hierarchy, tile));
    item_of(hierarchy, instance, WidgetIndex(widget))
        .is_some_and(|item| hierarchy.exposed_empty_slot(instance, item).is_some())
}

/// What a surface with nothing on it says, on the tile and to a screen
/// reader.
pub const NOTHING_EXPOSED: &str = "Nothing exposed";

/// The size of a surface with nothing on it, and the least of any.
const LEAST: (u8, u8) = (10, 2);

/// A surface with nothing on it: the tile says so.
fn empty_surface() -> PanelView {
    PanelView {
        width: LEAST.0,
        height: LEAST.1,
        labels: vec![LabelView {
            x: 0,
            y: 0,
            width: LEAST.0,
            text: NOTHING_EXPOSED.to_string(),
            before: 0,
            frame: None,
        }],
        ..PanelView::default()
    }
}

/// Places `widgets` as the designed panel `panel` does, with its labels and
/// frames. `items` is what the surface exposes. The tile is at least as
/// large as an empty surface, so its name and ports fit.
fn designed_layout(panel: &DesignedPanel, items: Vec<PanelItem>, mut widgets: Vec<WidgetView>) -> PanelView {
    if panel.widgets.is_empty() && panel.labels.is_empty() && panel.frames.is_empty() {
        return empty_surface();
    }
    let reading = panel.reading(&items);
    let unit = |n: i64| u8::try_from(n).unwrap_or(u8::MAX);
    for ((view, saved), area) in widgets.iter_mut().zip(&panel.widgets).zip(&reading.widgets) {
        (view.x, view.y) = (unit(area.x), unit(area.y));
        let size = (unit(area.w), unit(area.h));
        if view.size() != size {
            view.given_size = Some(size);
        }
        if let Some(caption) = saved.caption.as_ref().filter(|text| !text.is_empty())
            && !view.label.is_empty()
        {
            view.label.clone_from(caption);
        }
    }
    let labels = panel
        .labels
        .iter()
        .zip(reading.labels)
        .map(|(label, (before, frame))| LabelView {
            x: unit(label.at.0),
            y: unit(label.at.1),
            width: label.size().0,
            text: label.text.clone(),
            before,
            frame,
        })
        .collect();
    let frames = panel
        .frames
        .iter()
        .zip(reading.frames)
        .map(|(frame, widgets)| FrameView {
            x: unit(frame.at.0),
            y: unit(frame.at.1),
            width: unit(frame.size.0),
            height: unit(frame.size.1),
            title: frame.title.clone().unwrap_or_default(),
            widgets,
        })
        .collect();
    PanelView {
        width: unit(panel.size.0).max(LEAST.0),
        height: unit(panel.size.1).max(LEAST.1),
        widgets,
        labels,
        frames,
        designed: true,
    }
}

/// Places `widgets` on the panel grid in order, left to right, wrapping at
/// [`FLOW_WIDTH`] units; each row is as tall as its tallest widget, and the
/// panel is as wide as its widest row, at least as wide as an empty surface
/// (panels.md, Default panels, Layout).
///
/// A surface that would be taller than a tile can be wraps at two, three, or
/// more times that width, the least that makes it fit. On one that no width
/// fits, the widgets past the end are not drawn.
fn flow_layout(mut widgets: Vec<WidgetView>) -> PanelView {
    if widgets.is_empty() {
        return empty_surface();
    }
    let sizes: Vec<(u16, u16)> = (widgets.iter().map(WidgetView::size))
        .map(|(w, h)| (u16::from(w), u16::from(h)))
        .collect();
    let most = u16::from(u8::MAX);
    let wraps = (1..=most / u16::from(FLOW_WIDTH)).map(|times| times * u16::from(FLOW_WIDTH));
    let flows = wraps.map(|wrap| flow(&sizes, wrap));
    let mut last = None;
    for places in flows {
        let fits = places.len() == sizes.len();
        last = Some(places);
        if fits {
            break;
        }
    }
    let places = last.unwrap_or_default();
    let (mut width, mut height) = (u16::from(LEAST.0), 0);
    let unit = |n: u16| u8::try_from(n).unwrap_or(u8::MAX);
    for (index, widget) in widgets.iter_mut().enumerate() {
        let Some(&(x, y)) = places.get(index) else {
            widget.hidden = true;
            continue;
        };
        (widget.x, widget.y) = (unit(x), unit(y));
        width = width.max(x + sizes[index].0);
        height = height.max(y + sizes[index].1);
    }
    PanelView {
        width: unit(width),
        height: unit(height),
        widgets,
        ..PanelView::default()
    }
}

/// Where things of these sizes go in rows `wrap` wide, up to the last one
/// that ends where a tile can.
fn flow(sizes: &[(u16, u16)], wrap: u16) -> Vec<(u16, u16)> {
    let most = u16::from(u8::MAX);
    let (mut x, mut y, mut row_height) = (0, 0, 0);
    let mut places = Vec::new();
    for &(w, h) in sizes {
        if x > 0 && x + w > wrap {
            x = 0;
            y += row_height;
            row_height = 0;
        }
        if x + w > most || y + h > most {
            break;
        }
        places.push((x, y));
        x += w;
        row_height = row_height.max(h);
    }
    places
}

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

/// The description a surface widget shows, and what it stands for: the
/// member's name and the label of its parameter, display value, or output,
/// such as "Filter › Cutoff", naming the nested sub-patch and its surface
/// item when the member is one.
fn inner_text(
    graph: &Graph,
    hierarchy: &Hierarchy,
    path: &ModulePath,
    instance: ModuleId,
    item: ItemIndex,
    exposed: &Exposed,
) -> (String, String) {
    let behind = match exposed.param() {
        Some(_) => hierarchy
            .resolve_exposed(path, exposed)
            .map(|(id, param)| (id, ItemRef::param(param))),
        None => hierarchy.exposed_display(instance, item),
    };
    let description = behind
        .and_then(|(id, item)| Some(item_text(graph.node(id)?.descriptor, &item)?.1))
        .unwrap_or_default();
    let unnamed = || (format!("module {}", exposed.module), exposed.item.name.clone());
    let (member, label) = match hierarchy.ids().get(&path.child(exposed.module)) {
        Some(id) if hierarchy.definition_of(id).is_some() => {
            (hierarchy.tile_name(id).unwrap_or_default(), exposed.item.name.clone())
        }
        Some(id) => graph.node(id).map_or_else(unnamed, |node| {
            let label =
                item_text(node.descriptor, &exposed.item).map_or(exposed.item.name.as_str(), |(label, _)| label);
            (node.descriptor.name.to_string(), label.to_string())
        }),
        None => unnamed(),
    };
    (description.to_string(), format!("{member} › {label}"))
}

/// The label and description of a module's parameter, display value, or
/// output.
fn item_text(descriptor: &ModuleDescriptor, item: &ItemRef) -> Option<(&'static str, &'static str)> {
    match item.kind {
        ItemKind::Param => descriptor
            .param_index(&item.name)
            .map(|i| (descriptor.params[i].label, descriptor.params[i].description)),
        ItemKind::Display => descriptor
            .displays
            .iter()
            .find(|d| d.name == item.name)
            .map(|d| (d.label, d.description)),
        ItemKind::Output => descriptor
            .outputs
            .iter()
            .find(|port| port.name == item.name)
            .map(|port| (port.label, port.description)),
    }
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
    shown: &crate::scene::ShownValues,
    holds: &crate::clip::ClipHolds,
) {
    let graph = controller.graph();
    for instance in instances(hierarchy) {
        for (WidgetIndex(index), item) in surface_widgets(hierarchy, instance) {
            let slot = hierarchy.slot_of_part(instance);
            if let Some(display) = surface_display(graph, hierarchy, instance, WidgetIndex(index), item) {
                let value = crate::scene::display_value(&display, shown, holds);
                for tile in slot.into_iter().chain([instance]) {
                    values.set_live(tile.0, index, value.clone());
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
pub(crate) fn instances(hierarchy: &Hierarchy) -> Vec<ModuleId> {
    hierarchy
        .ids()
        .paths()
        .filter(|(path, _)| hierarchy.definition_at(path).is_some())
        .map(|(_, id)| id)
        .collect()
}

#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod tests;
