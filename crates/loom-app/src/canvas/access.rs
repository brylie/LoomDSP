//! The canvas's nodes for a screen reader, given as a custom element's
//! nodes (ui-layer.md, section 9, rule 3).
//!
//! The canvas's own node is a group named "Patch canvas" (Brylie's
//! decision, 2026-11-28; the WAI-ARIA pattern for a labelled set of
//! controls). Inside it, one group per tile, and inside each tile its
//! widgets, the pieces of a widget that holds several values or options,
//! its ports, and the typed value field or the choice list while one is
//! open; last, the
//! patch map's image. Each node's UI ID is the one the tree always used
//! (`canvas/4/param/cutoff`), so the control channel and the screen reader
//! keep their names.
//!
//! Everything is built from the same plain data the window draws
//! (`UiSnapshot`, the scene, the panel values), so the tree cannot say what
//! the screen does not show (section 7, rule 1). Bounds are in window
//! logical pixels; the runtime turns them into physical ones and cuts them
//! by the canvas's clip.

use super::{View, canvas_id};
use crate::a11y::tree::{Detail, Piece, WidgetIds, list_id, piece_id, pieces, tile_id};
use crate::clip::Hold;
use crate::snapshot::{Rect as WorldRect, UiSnapshot, Widget};
use loom_canvas::{
    CanvasList, CanvasTyped, CanvasView, ControlPart, WidgetViewKind, arrow_share, option_bounds, part_bounds,
};
use loom_core::ParamSpec;
use loom_ui::CustomNodes;
use loom_ui::access::{Access, Action, Role, States, Value};
use loom_ui_core::{Point, Rect, Size, UiId};

/// The canvas's own node: a group named "Patch canvas". Inside a
/// sub-patch, its description names the level shown, as the breadcrumb's
/// current entry does.
pub(crate) fn canvas_access(level: Option<&str>) -> Access {
    let access = Access::new(Role::Group, "Patch canvas");
    match level {
        Some(level) => access.description(level),
        None => access,
    }
}

/// Adds every node inside the view `shown` to `nodes`. On the canvas: the
/// tiles of the level shown in `snapshot`, with what is inside them, then
/// the patch map. In the Panel pane: its panel's widgets. `view` places it
/// in the window; `typed` is its open value field and `list` its open
/// choice list, if one is open. `ids` names each widget and port
/// (`App::a11y_canvas_ids`).
pub(crate) fn canvas_nodes(
    shown: View,
    snapshot: &UiSnapshot,
    view: &CanvasView,
    typed: Option<&CanvasTyped>,
    list: Option<&CanvasList>,
    ids: &WidgetIds,
    nodes: &mut CustomNodes,
) {
    let window = |world: WorldRect| {
        view.rect_to_window(Rect::new(
            Point::new(world.x, world.y),
            Size::new(world.width, world.height),
        ))
    };
    if shown == View::Pane {
        // The pane's one tile has no node: its widgets sit in the pane.
        if let Some(pane) = &snapshot.pane {
            panel_nodes(&pane.tile, false, typed, list, ids, &window, nodes);
        }
        return;
    }
    for tile in &snapshot.tiles {
        let tile_rect = window(tile.bounds);
        // The family word is in the name, since the header's icon is
        // decorative: "SVF, Filters and effects" (visual-system.md, Family
        // icons).
        let name = match tile.family {
            Some(family) => format!("{}, {family}", tile.title),
            None => tile.title.clone(),
        };
        let mut node = Access::new(Role::Group, name)
            // Click selects the tile's module, so the inspector follows.
            .action(Action::Click)
            // ShowContextMenu opens the tile's menu, as a right-click does.
            // AccessKit's macOS adapter (0.27.2) does not pass it on.
            .action(Action::ShowContextMenu);
        let neighbours = ids.neighbours.get(&tile.id).filter(|text| !text.is_empty());
        // A tile that runs as more than one voice says how many, as its
        // header's POLY shows (visual-system.md, Module anatomy).
        let voices = tile.voices.map(|voices| format!("{voices} voices."));
        // A module whose face is not built yet says its spoken line after
        // its neighbours (canvas-accessibility.md, rule 19).
        let description = [
            voices.as_ref(),
            neighbours.or(tile.description.as_ref()),
            tile.spoken.as_ref(),
        ]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
        if !description.is_empty() {
            node = node.description(description);
        }
        // Focus on a tile changes nothing (section 7, rule 9), but the
        // tile offers it, so a screen reader can put its cursor there.
        add(nodes, &tile_id(tile.id), node, tile_rect).focusable();
        // A screen reader meets a tile's parts in the anatomy's order: the
        // header (the tile's own node), the ports, then the panel's widgets
        // (visual-system.md, Module anatomy, The layout).
        for (&(_, output, _), port) in ids.ports.range((tile.id, false, 0)..=(tile.id, true, usize::MAX)) {
            let mut access = Access::new(Role::Button, port.label.clone()).description(port.description.clone());
            if output {
                for to in &port.controls {
                    if let Some(peer) = ids.ports.get(&(to.module, to.output, to.index)) {
                        access = access.controlling(peer.id.clone());
                    }
                }
            }
            // The port's row, its pointer target (visual-system.md, Jacks).
            let world = WorldRect {
                x: port.row.x,
                y: port.row.y,
                width: port.row.width,
                height: port.row.height,
            };
            add(nodes, &port.id, access, window(world)).focusable();
        }
        panel_nodes(tile, true, typed, list, ids, &window, nodes);
    }
    if let Some(map) = ids.map {
        let image = Access::new(Role::Image, "Patch map")
            .description("Overview of this level. Open Outline for a text description.");
        add(nodes, &canvas_id().with("patch-map"), image, map);
    }
}

/// Adds the nodes of a tile's panel: its widgets, the pieces of a widget
/// that holds several values or options, the typed value field or the choice
/// list while one is open, and a designed panel's frames and labels, in reading order.
/// `window` places the panel in the window. With `menu`, each widget offers
/// ShowContextMenu, which opens its tile's menu for it, as a right-click
/// does (panels.md, Canvas context menu); the Panel pane's widgets have none.
fn panel_nodes(
    tile: &crate::snapshot::Tile,
    menu: bool,
    typed: Option<&CanvasTyped>,
    list: Option<&CanvasList>,
    ids: &WidgetIds,
    window: &dyn Fn(WorldRect) -> Rect,
    nodes: &mut CustomNodes,
) {
    let corner = window(tile.bounds).position();
    let mut designed = Designed::new(tile, ids.under(tile.id));
    for (index, widget) in tile.widgets.iter().enumerate() {
        designed.add_before(index, nodes, window);
        // A note's text is the tile's description, read once there.
        if widget.hidden || widget.kind == "note" {
            continue;
        }
        let Some(widget_id) = ids.get(tile.id, index) else {
            continue;
        };
        let detail = ids.detail(tile.id, index);
        // A shape that is decoration only says nothing (delay-effect.md, Panel).
        if matches!(
            detail.map(|detail| &detail.kind),
            Some(WidgetViewKind::Shape { decorative: true, .. })
        ) {
            continue;
        }
        let bounds = widget.bounds.map_or(Rect::new(corner, Size::ZERO), window);
        // The typed value field takes the control's place while open
        // (section 7, rule 10), unless a panel covers the canvas.
        if let Some(typed) = typed.filter(|typed| !ids.is_covered() && (typed.module, typed.widget) == (tile.id, index))
        {
            let name = detail.map_or(widget.label.as_str(), |detail| &detail.name);
            let field = Access::new(Role::TextInput, format!("{name} value"))
                .value(Value::Text(typed.text.clone()))
                .action(Action::SetTextSelection)
                .action(Action::ReplaceSelectedText);
            let built = add(nodes, &widget_id.clone().with("field"), field, typed.bounds);
            built
                .text_field(typed.text.clone(), typed.anchor, typed.caret)
                .stands_in_for(inside(widget_id));
            designed.hold(index, built);
            continue;
        }
        // A control with nothing behind it is shown disabled, says why,
        // and offers no actions (sub-patches.md, Empty slots).
        if let Some(reason) = &widget.inert {
            let built = add(nodes, widget_id, inert(widget, detail, reason), bounds);
            designed.hold(index, built);
            continue;
        }
        // A control can take keyboard focus, and so can each of its
        // pieces, which focus the control.
        let control = !ids.is_live(widget_id);
        let access = widget_access(widget, detail);
        let access = if control { access } else { access.live() };
        let access = if menu {
            access.action(Action::ShowContextMenu)
        } else {
            access
        };
        // Its open list, unless a panel covers the canvas (section 7, rules
        // 15 and 32).
        let open = list.filter(|list| !ids.is_covered() && list.control == (tile.id, index));
        let access = match detail.map(|detail| &detail.kind) {
            Some(WidgetViewKind::Select { .. }) => select_access(access, widget_id, open),
            _ => access,
        };
        let built = add(nodes, widget_id, access, bounds);
        if control {
            built.focusable();
        }
        designed.hold(index, built);
        let Some(detail) = detail else { continue };
        if let WidgetViewKind::Select { options } = &detail.kind {
            if let Some(open) = open {
                add_list(widget_id, &detail.name, options, open, &designed, index, nodes);
            }
            continue;
        }
        for piece in pieces(&detail.kind) {
            // A handle's axis is where its handle is: its target.
            let handle_rect = match piece {
                Piece::Axis(n) => crate::a11y::tree::face_handle_of_axis(&detail.kind, n)
                    .and_then(|h| widget.handles.get(h))
                    .copied(),
                _ => None,
            };
            let piece_rect = handle_rect
                .or_else(|| widget.bounds.and_then(|rect| piece_bounds(widget, detail, piece, rect)))
                .map_or(bounds, window);
            // A handle's axis is a slider named "Cutoff handle", with
            // its twin's value, range, and step, so what it says and
            // what an arrow does cannot differ (module-faces.md, Its
            // accessibility nodes). An axis whose twin a mode hides is
            // not there.
            let access = match piece {
                Piece::Axis(n) => {
                    let Some(axis) = crate::a11y::tree::face_axes(&detail.kind).get(n).copied() else {
                        continue;
                    };
                    let Some(twin) = tile.widgets.get(axis.twin).filter(|twin| !twin.hidden) else {
                        continue;
                    };
                    let twin_detail = ids.detail(tile.id, axis.twin);
                    let kind = twin_detail.map_or(&detail.kind, |d| &d.kind);
                    let spec = twin_detail.and_then(|d| d.main.as_ref());
                    let access = slider(format!("{} handle", axis.label), kind, spec, twin.position);
                    if twin.text.is_empty() {
                        access
                    } else {
                        access.description(twin.text.clone())
                    }
                }
                _ => piece_access(widget, detail, piece),
            };
            let built = add(nodes, &piece_id(widget_id, &detail.kind, piece), access, piece_rect);
            if control {
                built.focusable();
            }
        }
    }
    designed.add_before(tile.widgets.len(), nodes, window);
}

/// Adds the node of the part with UI ID `id`, under its view's, and
/// gives it for more settings.
fn add<'a>(nodes: &'a mut CustomNodes, id: &UiId, access: Access, bounds: Rect) -> &'a mut loom_ui::CustomNode {
    nodes.add(inside(id), access, bounds)
}

/// The path of the part `id` under the UI ID of its view.
fn inside(id: &UiId) -> Vec<loom_ui_core::IdKey> {
    let view = View::of(id).unwrap_or(View::Canvas);
    id.keys()[view.id().keys().len()..].to_vec()
}

/// The parts of a tile's designed panel that are no widgets: its frames and
/// labels, in reading order with the widgets (panels.md, Groups and Focus
/// order).
struct Designed<'a> {
    tile: &'a crate::snapshot::Tile,
    /// The ID the tile's widgets sit in.
    under: UiId,
    /// Each frame's group, by index. A frame with no title has none.
    groups: Vec<Option<UiId>>,
    /// The ID of each group and label so far, to count those that say the
    /// same.
    taken: std::collections::BTreeMap<UiId, u64>,
}

impl<'a> Designed<'a> {
    /// Nothing added yet.
    fn new(tile: &'a crate::snapshot::Tile, under: UiId) -> Self {
        Self {
            tile,
            under,
            groups: vec![None; tile.frames.len()],
            taken: Default::default(),
        }
    }

    /// The ID of the part of kind `kind` that says `text`. A later one that
    /// says the same is counted, from 2.
    fn id(&mut self, kind: &'static str, text: &str) -> UiId {
        let id = self.under.clone().with(kind).with(text);
        let count = self.taken.entry(id.clone()).or_default();
        *count += 1;
        if *count == 1 { id } else { id.with(*count) }
    }

    /// Adds what is read before widget `index`, in reading order: each group
    /// that starts here with its labels, and the labels between them.
    fn add_before(&mut self, index: usize, nodes: &mut CustomNodes, window: &dyn Fn(WorldRect) -> Rect) {
        let tile = self.tile;
        let starts = |frame: usize| tile.frames[frame].widgets.0 == index;
        let labels = || tile.labels.iter().filter(|label| label.before == index);
        let mut loose = labels().filter(|label| !label.frame.is_some_and(starts)).peekable();
        for (at, frame) in tile.frames.iter().enumerate().filter(|(at, _)| starts(*at)) {
            while let Some(label) = loose.next_if(|label| label.frames_before <= at) {
                self.add_label(label, nodes, window);
            }
            if !frame.title.trim().is_empty() {
                let id = self.id("frame", &frame.title);
                let group = Access::new(Role::Group, frame.title.clone());
                add(nodes, &id, group, window(frame.bounds));
                self.groups[at] = Some(id);
            }
            for label in labels().filter(|label| label.frame == Some(at)) {
                self.add_label(label, nodes, window);
            }
        }
        for label in loose {
            self.add_label(label, nodes, window);
        }
    }

    /// Adds the node of one label, in its frame's group.
    fn add_label(
        &mut self,
        label: &crate::snapshot::LabelShown,
        nodes: &mut CustomNodes,
        window: &dyn Fn(WorldRect) -> Rect,
    ) {
        if label.text.trim().is_empty() {
            return;
        }
        let id = self.id("label", &label.text);
        let built = add(nodes, &id, Access::label(label.text.clone()), window(label.bounds));
        if let Some(group) = label.frame.and_then(|frame| self.groups[frame].as_ref()) {
            built.held_in(inside(group));
        }
    }

    /// Puts the node of widget `index` in its frame's group.
    fn hold(&self, index: usize, node: &mut loom_ui::CustomNode) {
        let frame = (self.tile.frames.iter()).position(|f| (f.widgets.0..f.widgets.1).contains(&index));
        if let Some(group) = frame.and_then(|frame| self.groups[frame].as_ref()) {
            node.held_in(inside(group));
        }
    }
}

/// The number, range, and step of a slider on the parameter `spec`, at
/// `position` of its travel. The value is the parameter's own number, in
/// its own range (ui-layer.md, section 7, rule 14). A step is given only
/// where equal steps of the control are equal steps of the value. With no
/// parameter to ask, the control's travel, from 0 to 1.
fn slider_value(kind: &WidgetViewKind, spec: Option<&ParamSpec>, position: f32) -> Value {
    match spec {
        Some(spec) => {
            let number = crate::param::SliderNumber::parameter(spec, position, arrow_share(kind));
            Value::Number {
                value: number.value,
                min: number.min,
                max: number.max,
                step: number.step,
            }
        }
        None => Value::Number {
            value: crate::param::decimal(position),
            min: 0.0,
            max: 1.0,
            step: None,
        },
    }
}

/// A slider that a screen reader can step and set.
fn slider(name: impl Into<String>, kind: &WidgetViewKind, spec: Option<&ParamSpec>, position: f32) -> Access {
    Access::new(Role::Slider, name)
        .value(slider_value(kind, spec, position))
        .action(Action::Increment)
        .action(Action::Decrement)
        .action(Action::SetValue)
}

/// The node of a control with nothing behind it: the role its kind gives a
/// live control, so the role does not change under the focus when the
/// slot fills, turned off, with the reason as its description.
fn inert(widget: &Widget, detail: Option<&Detail>, reason: &str) -> Access {
    let role = detail.map_or(Role::Slider, |d| control_role(&d.kind));
    let off = States {
        disabled: true,
        ..States::default()
    };
    let access = Access::new(role, widget.label.clone()).states(off);
    match role {
        Role::Slider => {
            // With no parameter to ask, the control's travel, so the node
            // still has the number a slider must have (rule 2).
            let value = match detail {
                Some(detail) => slider_value(&detail.kind, detail.main.as_ref(), widget.position),
                None => Value::Number {
                    value: crate::param::decimal(widget.position),
                    min: 0.0,
                    max: 1.0,
                    step: None,
                },
            };
            let description = if widget.text.is_empty() {
                reason.to_string()
            } else {
                format!("{reason}. {}", widget.text)
            };
            access.value(value).description(description)
        }
        // A switch says whether it is on, as a live one does.
        Role::Switch => access.value(Value::On(widget.position >= 0.5)).description(reason),
        _ if !widget.text.is_empty() => access.value(Value::Text(widget.text.clone())).description(reason),
        _ => access.description(reason),
    }
}

/// The role a control of `kind` has: what [`widget_access`] gives it, and
/// what an inert control of that kind keeps while it is turned off. A kind
/// that is not a control is an image.
pub(crate) fn control_role(kind: &WidgetViewKind) -> Role {
    match kind {
        WidgetViewKind::Knob { .. } | WidgetViewKind::Fader { .. } | WidgetViewKind::Number { .. } => Role::Slider,
        WidgetViewKind::Toggle => Role::Switch,
        WidgetViewKind::Button => Role::Button,
        WidgetViewKind::Radio { .. } | WidgetViewKind::Segmented { .. } => Role::RadioGroup,
        WidgetViewKind::Select { .. } => Role::ComboBox,
        WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. } => Role::Group,
        _ => Role::Image,
    }
}

/// What a scope's trace shows, in words: its lowest and highest points,
/// from -1 at the bottom of the frame to 1 at the top.
fn trace_words(widget: &Widget) -> Option<String> {
    let trace = widget.trace.filter(|trace| trace.points > 0)?;
    Some(format!("Lowest {:.2}, highest {:.2}", trace.low, trace.high))
}

/// The node for one panel widget: its role, name, value, and actions, by
/// the kind of widget drawn (ui-layer.md, section 7, the role table).
///
/// The name goes in the label. A control's value is a number, and the
/// text the screen shows for it, with its unit, goes in the description
/// (rules 3 and 4). Without a `detail` the widget is a label that says
/// its caption and its text.
fn widget_access(widget: &Widget, detail: Option<&Detail>) -> Access {
    let Some(detail) = detail else {
        let text = if widget.text.is_empty() {
            widget.label.clone()
        } else {
            format!("{}: {}", widget.label, widget.text)
        };
        return Access::label(text);
    };
    let mut description = (!widget.text.is_empty()).then(|| widget.text.clone());
    if let (Some(text), Some(beyond)) = (&mut description, widget.beyond) {
        text.push_str(", ");
        text.push_str(beyond);
    }
    let role = control_role(&detail.kind);
    let access = match &detail.kind {
        // A face is a group named by its module, its kind, and its mode,
        // a name that does not move; its settings and live values are its
        // description, kept current at most every 250 ms, never through a
        // live region (module-faces.md, rule 2). It is a focus stop, as
        // `canvas_nodes` makes every control.
        WidgetViewKind::Face(face) => {
            return Access::new(Role::Group, face.name.clone())
                .description(widget.text.clone())
                .live();
        }
        WidgetViewKind::Knob { .. } | WidgetViewKind::Fader { .. } | WidgetViewKind::Number { .. } => {
            slider(detail.name.clone(), &detail.kind, detail.main.as_ref(), widget.position)
        }
        WidgetViewKind::Toggle => Access::new(role, detail.name.clone())
            .value(Value::On(widget.position >= 0.5))
            .action(Action::Click),
        WidgetViewKind::Button => Access::new(role, detail.name.clone()).action(Action::Click),
        // One radio button per option, inside.
        WidgetViewKind::Radio { .. } | WidgetViewKind::Segmented { .. } => Access::new(role, detail.name.clone()),
        // It says its chosen option, steps one option at a time, and opens
        // its list ([`select_access`]).
        WidgetViewKind::Select { .. } => {
            description = None;
            Access::new(role, detail.name.clone())
                .value(Value::Text(widget.text.clone()))
                .action(Action::Increment)
                .action(Action::Decrement)
        }
        // One slider per value, inside.
        WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. } => Access::new(role, detail.name.clone()),
        WidgetViewKind::Meter { .. } => {
            // The number its text says, never the stored level: the tree
            // does not work the mapping out a second time. Text with no
            // single number in it is said as words only (rule 21).
            if widget.clip {
                description =
                    Some(description.map_or_else(|| "clipped".to_string(), |level| format!("{level}, clipped")));
            }
            let mut access = Access::new(Role::Meter, detail.name.clone());
            // With its light off and no peak there is nothing to reset.
            if detail.resets_clip && (widget.clip || widget.hold != Hold::NO_PEAK) {
                access = access.action(Action::Click);
            }
            match detail.reading.filter(|reading| reading.value.is_finite()) {
                Some(reading) => access.value(Value::Number {
                    value: f64::from(reading.value),
                    min: f64::from(reading.min),
                    max: f64::from(reading.max),
                    step: None,
                }),
                None => access,
            }
        }
        // A readout's text is its value, and it has no label of its own: an
        // adapter gives a label node's label in place of its value
        // (`accesskit_macos` 0.27.2, `label_is_exposed_in_value`), so the
        // value says both, as "Cents: 12.5 cents" (rule 17).
        WidgetViewKind::Readout { .. } => return Access::label(format!("{}: {}", detail.name, widget.text)),
        WidgetViewKind::Scope { .. } | WidgetViewKind::XyScope => {
            if widget.trace.is_some_and(|trace| trace.invalid) {
                let mark = loom_canvas::Trace::INVALID_LABEL;
                description = Some(description.map_or_else(|| mark.to_string(), |axes| format!("{axes}. {mark}")));
            } else if matches!(detail.kind, WidgetViewKind::Scope { .. }) {
                description = trace_words(widget);
            }
            Access::new(Role::Image, detail.name.clone())
        }
        // A light, and the other drawings: named, with what the screen
        // says of them in words.
        _ => Access::new(Role::Image, detail.name.clone()),
    };
    // The control's own ends are wider than where its value can go, so the
    // range is said too (panels.md, Values on the front panel).
    if let Some(limit) = &detail.limit {
        let says = crate::surface::limited_by_front_panel(limit);
        description = Some(description.map_or(says.clone(), |text| format!("{text}. {says}")));
    }
    // A still snapshot says its age and why after its values, so a player
    // who does not point learns why it is still and where to change it; a
    // face says them in its own words (module-faces.md, Reduced motion).
    if let Some(age) = widget
        .age
        .as_ref()
        .filter(|_| !matches!(detail.kind, WidgetViewKind::Face(_)))
    {
        let why = format!("{age}. {}", loom_canvas::Trace::REDUCED_MOTION);
        description = Some(match description {
            Some(values) if values.ends_with('.') => format!("{values} {why}"),
            Some(values) => format!("{values}. {why}"),
            None => why,
        });
    }
    match description {
        Some(description) => access.description(description),
        None => access,
    }
}

/// A select's node, with its list open or closed: a combo box that offers
/// Collapse or Expand, and while open controls its list, with the
/// highlighted option as its active descendant (ui-layer.md, section 7,
/// rules 15 and 32; the WAI-ARIA select-only combobox pattern,
/// <https://www.w3.org/WAI/ARIA/apg/patterns/combobox/>).
fn select_access(access: Access, id: &UiId, open: Option<&CanvasList>) -> Access {
    let states = States {
        expanded: Some(open.is_some()),
        ..States::default()
    };
    let access = access.states(states);
    match open {
        Some(list) => access
            .action(Action::Collapse)
            .active_descendant(list_id(id).with(list.highlight as u64))
            .controlling(list_id(id)),
        None => access.action(Action::Expand),
    }
}

/// Adds the open list of the select `id`, named `name`: a list box beside
/// the select in its tile or in the pane, as the pattern places it, and its
/// options, each named by its choice. Widget `index` of the tile is the
/// select.
fn add_list(
    id: &UiId,
    name: &str,
    options: &[String],
    open: &CanvasList,
    designed: &Designed<'_>,
    index: usize,
    nodes: &mut CustomNodes,
) {
    let list = list_id(id);
    let access = Access::new(Role::ListBox, name.to_owned()).size_of_set(options.len());
    let built = add(nodes, &list, access, open.bounds);
    // The pane's tile has no node: there the list is in the pane itself. On
    // the canvas it is in the tile, also when a slot's part is what `id` is
    // under: a part has no node of its own.
    let holder = match View::of(id) {
        Some(View::Pane) => Vec::new(),
        _ => inside(&tile_id(designed.tile.id)),
    };
    built.held_in(holder);
    designed.hold(index, built);
    for (at, option) in options.iter().enumerate() {
        let access = Access::new(Role::ListBoxOption, option.clone())
            .states(States {
                selected: at == open.highlight,
                ..States::default()
            })
            .position_in_set(at)
            .action(Action::Click);
        add(nodes, &list.clone().with(at as u64), access, open.option_bounds(at));
    }
}

/// The node of one piece inside a widget: a slider for one value of an XY
/// pad or a range, or a radio button for one option.
fn piece_access(widget: &Widget, detail: &Detail, piece: Piece) -> Access {
    match piece {
        Piece::Option(index) => {
            let options = match &detail.kind {
                WidgetViewKind::Radio { options } | WidgetViewKind::Segmented { options, .. } => options.as_slice(),
                _ => &[],
            };
            let chosen = widget.position.round() as usize == index;
            Access::new(Role::RadioButton, options.get(index).cloned().unwrap_or_default())
                .value(Value::On(chosen))
                .action(Action::Click)
        }
        Piece::Main | Piece::Whole => {
            // Named by its parameter, or by the widget when it has none.
            let name = detail
                .main
                .as_ref()
                .map_or(detail.name.clone(), |spec| spec.label.to_string());
            let access = slider(name, &detail.kind, detail.main.as_ref(), widget.position);
            match &detail.main {
                Some(spec) => access.description(crate::param::format(spec, spec.denormalize(widget.position))),
                None => access,
            }
        }
        // Built by `canvas_nodes` from the twin it moves.
        Piece::Axis(_) => Access::label(detail.name.clone()),
        Piece::Second => {
            let second = widget.second.as_ref();
            let position = second.map_or(0.0, |second| second.position);
            let name = detail
                .second
                .as_ref()
                .map_or(detail.name.clone(), |spec| spec.label.to_string());
            let access = slider(name, &detail.kind, detail.second.as_ref(), position);
            match second {
                Some(second) => access.description(second.text.clone()),
                None => access,
            }
        }
    }
}

/// Where one piece of a widget is drawn, in the world.
fn piece_bounds(widget: &Widget, detail: &Detail, piece: Piece, rect: WorldRect) -> Option<WorldRect> {
    let core = Rect::new(Point::new(rect.x, rect.y), Size::new(rect.width, rect.height));
    let found = match piece {
        Piece::Whole | Piece::Axis(_) => None,
        Piece::Option(index) => option_bounds(&detail.kind, core, index, crate::canvas::canvas_style()),
        Piece::Main => part_bounds(
            &detail.kind,
            core,
            widget.position,
            ControlPart::Main,
            crate::canvas::canvas_style(),
        ),
        Piece::Second => {
            let position = widget.second.as_ref().map_or(0.0, |second| second.position);
            part_bounds(
                &detail.kind,
                core,
                position,
                ControlPart::Second,
                crate::canvas::canvas_style(),
            )
        }
    }?;
    Some(WorldRect {
        x: found.x,
        y: found.y,
        width: found.width,
        height: found.height,
    })
}

#[cfg(test)]
impl crate::App {
    /// The canvas's nodes as its element gives them for `snapshot` and
    /// `ids`, under the canvas's group, as a tree update: the builder alone,
    /// with no runtime, numbered from `table`, at scale 1, in an 800
    /// by 600 canvas at the window's top-left with the camera at rest. For
    /// a test of what the canvas says, not of where the runtime puts it.
    pub(crate) fn canvas_test_update_with(
        &self,
        snapshot: &UiSnapshot,
        ids: &WidgetIds,
        table: &mut loom_ui_core::IdTable,
    ) -> accesskit::TreeUpdate {
        let view = CanvasView {
            bounds: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            camera: loom_canvas::Camera::default(),
        };
        let mut parts = CustomNodes::default();
        canvas_nodes(View::Canvas, snapshot, &view, None, None, ids, &mut parts);
        let (nodes, _) = parts.kit_nodes(&canvas_id(), table, 1.0);
        accesskit::TreeUpdate {
            nodes,
            tree: None,
            tree_id: accesskit::TreeId::ROOT,
            focus: accesskit::NodeId(table.number(&canvas_id())),
        }
    }

    /// [`App::canvas_test_update_with`] for the app as it is now, numbered
    /// from `table`.
    pub(crate) fn canvas_test_update(&self, table: &mut loom_ui_core::IdTable) -> accesskit::TreeUpdate {
        let snapshot = self.ui_snapshot();
        let ids = self.a11y_widget_ids(&snapshot);
        self.canvas_test_update_with(&snapshot, &ids, table)
    }
}
