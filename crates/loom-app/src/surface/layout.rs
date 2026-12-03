//! Where the widgets of a surface go on its tile, and what each looks like.

use super::*;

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

/// The surface of the sub-patch tile `instance`, or of the front panel: its
/// designed panel, or one
/// widget per exposed item in the order exposed, flowing left to right on
/// the panel grid and wrapping at 12 units (panels.md, Default panels,
/// Layout). Each widget has its surface name or its caption, and hover text
/// that names the inner module and parameter it controls (panels.md, Exposed
/// controls in a sub-patch). With nothing exposed the panel says so.
pub fn surface_panel(graph: &Graph, hierarchy: &Hierarchy, instance: ModuleId) -> PanelView {
    let Some(path) = hierarchy.surface_path(instance).cloned() else {
        return empty_surface();
    };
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
    let kind = hierarchy.shown_kind(graph, instance, item);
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
    let target = item_target(graph, hierarchy, instance, item);
    let limit = target
        .as_ref()
        .and_then(|target| front_limit_of(hierarchy, instance, &exposed.name, &target.spec));
    let note = match (&further, limit) {
        (Some(name), Some(limit)) => {
            format!("{does} {inner}. Exposed as {name}. {}", limited_by_front_panel(&limit))
        }
        (Some(name), None) => format!("{does} {inner}. Exposed as {name}"),
        (None, _) => format!("{does} {inner}"),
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
        WidgetKind::Scope => WidgetViewKind::Scope {
            signal: shown_signal(graph, hierarchy, instance, item),
        },
        WidgetKind::Meter => WidgetViewKind::Meter {
            zero: display.map_or(0.0, |display| display.range.zero()),
            clips: exposed.item.kind == ItemKind::Output,
        },
        kind => view_kind(kind, target.as_ref().map(|t| &t.spec)),
    };
    // The peak hold readout of a meter on an output takes its caption's row,
    // and a scope's frame fills the widget, as on the inner tile. Hover text
    // then has the name first.
    let captioned = !matches!(
        kind,
        WidgetViewKind::Meter { clips: true, .. } | WidgetViewKind::Scope { .. }
    );
    WidgetView {
        label: if captioned { exposed.name.clone() } else { String::new() },
        kind,
        x: 0,
        y: 0,
        hover: HoverText {
            title: if captioned { String::new() } else { exposed.name.clone() },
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
            frames_before: 0,
            frame: None,
        }],
        ..PanelView::default()
    }
}

/// True for the panel of a surface that shows nothing.
pub(crate) fn shows_nothing(panel: &PanelView) -> bool {
    *panel == empty_surface()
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
        .map(|(label, place)| LabelView {
            x: unit(label.at.0),
            y: unit(label.at.1),
            width: label.size().0,
            text: label.text.clone(),
            before: place.before,
            frames_before: place.frames_before,
            frame: place.frame,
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
pub(super) fn flow_layout(mut widgets: Vec<WidgetView>) -> PanelView {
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
pub fn item_text(descriptor: &ModuleDescriptor, item: &ItemRef) -> Option<(&'static str, &'static str)> {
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
