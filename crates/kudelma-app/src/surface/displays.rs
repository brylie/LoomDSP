//! The lights, readouts, meters, and scopes of a tile, and what each reads.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use super::*;

/// A display on a tile, with the module it reads.
pub struct TileDisplay<'a> {
    /// The tile that owns it (a slot's part, not the slot) and its widget
    /// index.
    pub key: (u32, usize),
    /// The module it reads, and what that module is.
    pub module: ModuleId,
    /// The module's node.
    pub node: &'a kudelma_core::Node,
    /// What it is, bound to the module's own display value or output.
    pub widget: Widget,
}

impl TileDisplay<'_> {
    /// The display value it reads, by its index and its spec, for a light, a
    /// readout, or a meter on one.
    pub fn value(&self) -> Option<(usize, &'static kudelma_core::DisplaySpec)> {
        let d = self.node.descriptor;
        let index = d.display_index(self.widget.bind())?;
        Some((index, &d.displays[index]))
    }

    /// The output it reads, for a meter or a scope on one.
    pub fn output(&self) -> Option<kudelma_core::OutputRef> {
        let name = self.widget.bind();
        let port = self.node.descriptor.outputs.iter().position(|p| p.name == name)?;
        Some(kudelma_core::OutputRef {
            module: self.module,
            port,
        })
    }

    /// What a meter reads: its output, or for a meter in the row of an audio
    /// output module's input, what that module plays. `None` for a meter on
    /// a display value.
    pub fn metered(&self) -> Option<kudelma_core::ProbeTarget> {
        let plays = self.widget.beside.is_some() && self.node.descriptor.input_index(self.widget.bind()).is_some();
        match self.output() {
            Some(output) => Some(output.into()),
            None => plays.then_some(kudelma_core::ProbeTarget::Played(self.module)),
        }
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
                        .filter(|(_, w)| w.reads_display())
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

/// The display at `widget` on `tile`, or `None` for a control, a data
/// widget, and a widget that is no more.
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
            shown.reads_display().then_some(TileDisplay {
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

/// Marks each widget of `panel`, the panel of the module `module`, that is
/// exposed on the sub-patch around it or on the front panel. Its hover text
/// says so (sub-patches.md, Exposing).
pub fn mark_exposed(
    graph: &Graph,
    hierarchy: &Hierarchy,
    module: ModuleId,
    descriptor: &ModuleDescriptor,
    panel: &mut PanelView,
) {
    let widgets = descriptor.panel.widgets.iter().zip(panel.widgets.iter_mut());
    for (index, (widget, view)) in widgets.enumerate() {
        let item = if widget.crossing_spec().is_some() {
            // A crossing grid is exposed whole, never as the first level
            // it is bound to (sub-patches.md, Exposing a whole crossing
            // grid).
            None
        } else if widget.is_control() {
            Some(ItemRef::param(widget.bind()))
        } else {
            kudelma_patch::shown_item(descriptor, widget)
        };
        if let Some((_, name)) = item.and_then(|item| hierarchy.exposure_of(module, &item)) {
            view.exposed = true;
            view.hover.note = Some(match front_limit(graph, hierarchy, module, WidgetIndex(index)) {
                Some(limit) => format!("Exposed as {name}. {}", limited_by_front_panel(&limit)),
                None => format!("Exposed as {name}"),
            });
        }
    }
}

/// The range the front panel keeps the control `widget` of `tile` in, as
/// text ("100 Hz to 1.0 kHz"), when that cuts the control's own range. Every
/// write to the parameter obeys it, so the control says so (panels.md, Values
/// on the front panel). `None` on the front panel itself, whose controls span
/// their range.
pub fn front_limit(graph: &Graph, hierarchy: &Hierarchy, tile: ModuleId, widget: WidgetIndex) -> Option<String> {
    let spec = control_target(graph, hierarchy, tile.0, widget, ControlPart::Main)?.spec;
    front_limit_of(
        hierarchy,
        tile,
        &widget_name(graph, hierarchy, tile.0, widget.0)?,
        &spec,
    )
}

/// [`front_limit`] of the parameter `name` of `tile`, whose control maps it
/// by `spec`.
pub(super) fn front_limit_of(hierarchy: &Hierarchy, tile: ModuleId, name: &str, spec: &ParamSpec) -> Option<String> {
    let (surface, item) = hierarchy.outermost_surface(tile, name)?;
    if surface != FRONT_PANEL || hierarchy.exposed_item(surface, item)?.range.is_none() {
        return None;
    }
    let (min, max) = hierarchy.exposed_target(surface, item)?.range?;
    let cuts = min > spec.min || max < spec.max;
    cuts.then(|| {
        let text = |value| crate::param::range_end(spec, value);
        format!("{} to {}", text(min), text(max))
    })
}

/// What a control that the front panel keeps in the range `limit` says.
pub fn limited_by_front_panel(limit: &str) -> String {
    format!("The front panel limits it to {limit}")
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
    item_text(d, &shown).map_or_else(String::new, |(_, description)| description.to_string())
}

/// A display widget, by its tile and its place there.
pub type DisplayWidget = (u32, usize);

/// What a display widget on a sub-patch's surface shows: the member it names
/// inside its sub-patch, the item, and the name it is exposed as.
pub type SurfaceShown = ((u32, ItemRef), String);

/// What each display widget on a sub-patch's surface shows.
pub type SurfaceDisplays = BTreeMap<DisplayWidget, SurfaceShown>;

/// Every display on every sub-patch's surface.
pub fn surface_displays(graph: &Graph, hierarchy: &Hierarchy) -> SurfaceDisplays {
    let mut displays = BTreeMap::new();
    for instance in instances(hierarchy) {
        for (index, item) in surface_widgets(hierarchy, instance) {
            if let Some(display) = surface_display(graph, hierarchy, instance, index, item)
                && let Some(exposed) = hierarchy.exposed_item(instance, item)
            {
                let shows = (exposed.module, exposed.item.clone());
                displays.insert(display.key, (shows, exposed.name.clone()));
            }
        }
    }
    displays
}

/// Where each display widget of the surfaces `before` is on the surfaces
/// `now`. A widget's place is no name for it: exposing or removing another
/// item moves the ones after it. One item can be exposed under several names,
/// each with a widget of its own, so the name tells them apart; a widget
/// whose name is gone is the first that shows its item under a new one.
/// `None` for one that is gone. One that is on no surface is a module's, and
/// stays.
pub fn moves(
    before: &SurfaceDisplays,
    now: &SurfaceDisplays,
) -> impl Fn(DisplayWidget) -> Option<DisplayWidget> + use<> {
    let mut places: BTreeMap<_, _> = now.iter().map(|(&widget, shows)| ((widget.0, shows), widget)).collect();
    let mut moved: BTreeMap<_, _> = before
        .iter()
        .map(|(&widget, shows)| (widget, places.remove(&(widget.0, shows))))
        .collect();
    let mut left: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for ((tile, (item, _)), widget) in places.into_iter().rev() {
        left.entry((tile, item)).or_default().push(widget);
    }
    for (widget, (item, _)) in before {
        let place = moved.entry(*widget).or_default();
        if place.is_none() {
            *place = left.get_mut(&(widget.0, item)).and_then(Vec::pop);
        }
    }
    move |widget| moved.get(&widget).copied().unwrap_or(Some(widget))
}

/// The own text of the module's readout bound to `display`, if it has one.
fn own_readout_text(d: &kudelma_core::ModuleDescriptor, display: &str) -> Option<kudelma_core::PanelText> {
    // The display value's own words first, so they reach a surface even
    // when no readout on the module's panel shows them (module-faces.md,
    // The taps face).
    let own = d
        .displays
        .iter()
        .find(|spec| spec.name == display)
        .and_then(|spec| spec.text);
    own.or_else(|| {
        d.panel.widgets.iter().find_map(|widget| match widget.kind {
            WidgetKind::Readout { text: Some(text), .. } if widget.bind() == display => Some(text),
            _ => None,
        })
    })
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
        ItemKind::Param | ItemKind::Control => return None,
    };
    let widget = match hierarchy.shown_kind(graph, instance, item) {
        WidgetKind::Light => Widget::light(0, 0, name),
        // A readout keeps the module's own text, as on its own tile
        // (panel-widgets.md, Readout).
        WidgetKind::Readout { width, height, .. } => match own_readout_text(d, name) {
            Some(text) => Widget::readout_text(0, 0, width, name, text).tall(height),
            None => Widget::readout(0, 0, width, name).tall(height),
        },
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

/// The signal a scope on the item `item` of `instance` shows: the one the
/// inner scope shows, or audio for a module this build does not have.
pub(super) fn shown_signal(
    graph: &Graph,
    hierarchy: &Hierarchy,
    instance: ModuleId,
    item: ItemIndex,
) -> kudelma_style::SignalRole {
    hierarchy
        .exposed_display(instance, item)
        .and_then(|(module, shown)| {
            let d = graph.node(module)?.descriptor;
            Some(crate::scene::scope_signal(graph, module, d, &shown.name))
        })
        .unwrap_or(kudelma_style::SignalRole::Audio)
}

/// The display value the item `item` of `instance` shows, or `None` for an
/// output, a parameter, and a module this build does not have.
pub(super) fn display_value<'a>(
    graph: &'a Graph,
    hierarchy: &Hierarchy,
    instance: ModuleId,
    item: ItemIndex,
) -> Option<&'a kudelma_core::DisplaySpec> {
    let (module, shown) = hierarchy.exposed_display(instance, item)?;
    let descriptor = graph.node(module)?.descriptor;
    (shown.kind == ItemKind::Display)
        .then(|| descriptor.displays.iter().find(|d| d.name == shown.name))
        .flatten()
}
