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
use crate::a11y::tree::{Detail, GridCells, Piece, WidgetIds, list_id, piece_id, pieces, tile_id};
use crate::clip::Hold;
use crate::snapshot::{Rect as WorldRect, UiSnapshot, Widget};
use kudelma_canvas::{
    CanvasList, CanvasTyped, CanvasView, ControlPart, FocusedCell, GridAttribute, GridView, LaneForm, WidgetViewKind,
    arrow_share, part_bounds,
};
use kudelma_core::ParamSpec;
use kudelma_ui::CustomNodes;
use kudelma_ui::access::{Access, Action, Role, States, Value};
use kudelma_ui_core::{Point, Rect, Size, UiId};

/// What an empty level shows on the canvas, and what its node says: the
/// first thing to do (visual-system.md, The empty patch).
pub(crate) const EMPTY_HINT: &str = "Press A, or choose Add module, to add one.";

/// The canvas's own node: a group named "Patch canvas". Inside a
/// sub-patch, its description names the level shown, as the breadcrumb's
/// current entry does. While the level is `empty`, it says the hint the
/// canvas shows, so a screen reader hears it too.
pub(crate) fn canvas_access(level: Option<&str>, empty: bool) -> Access {
    let access = Access::new(Role::Group, "Patch canvas");
    let words = match (level, empty) {
        (Some(level), true) => Some(format!("{level}. {EMPTY_HINT}")),
        (Some(level), false) => Some(level.to_string()),
        (None, true) => Some(EMPTY_HINT.to_string()),
        (None, false) => None,
    };
    match words {
        Some(words) => access.description(words),
        None => access,
    }
}

/// Adds every node inside the view `shown` to `nodes`. On the canvas: the
/// tiles of the level shown in `snapshot`, with what is inside them, then
/// the patch map. In the Panel pane: its panel's widgets. `view` places it
/// in the window; `typed` is its open value field and `list` its open
/// choice list, if one is open. `ids` names each widget and port
/// (`App::a11y_canvas_ids`). In icons view, `icons` is the map shown: each
/// tile's node is its icon, with no ports or widgets inside, since none is
/// drawn, and the small map is hidden (zoom-to-icons.md, rules 18 to 24).
#[expect(
    clippy::too_many_arguments,
    reason = "reads each part of the canvas a screen reader is told about"
)]
pub(crate) fn canvas_nodes(
    shown: View,
    snapshot: &UiSnapshot,
    view: &CanvasView,
    icons: Option<&kudelma_canvas::IconMap>,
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
    // The tile a larger view shows is covered by it, and its widgets'
    // nodes are the larger view's.
    let covered = |id: u32| snapshot.larger.as_ref().is_some_and(|larger| larger.tile.id == id);
    if shown == View::Pane {
        // The pane's one tile has no node: its widgets sit in the pane.
        if let Some(pane) = snapshot.pane.as_ref().filter(|pane| !covered(pane.tile.id)) {
            panel_nodes(&pane.tile, false, typed, list, ids, &window, nodes);
        }
        return;
    }
    if shown == View::Larger {
        // Nor has the larger view's: its one widget sits in the dialog.
        if let Some(larger) = &snapshot.larger {
            panel_nodes(&larger.tile, false, typed, list, ids, &window, nodes);
        }
        return;
    }
    let icons = icons.filter(|_| view.icons.is_some());
    for tile in snapshot.tiles.iter().filter(|tile| !covered(tile.id)) {
        let icon = icons.map(|map| map.icon(tile.id).and_then(|icon| view.icon_to_window(icon.square)));
        let tile_rect = match icon {
            Some(Some(icon)) => icon,
            // A tile with no icon is not drawn in icons view.
            Some(None) => continue,
            None => window(tile.bounds),
        };
        // The family word is in the name, since the header's icon is
        // decorative: "Multimode Filter, Filters and effects" (visual-system.md, Family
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
        // its neighbours (canvas-accessibility.md, rule 19), and a module
        // with nothing to show says what it is (module-faces.md, A module
        // with nothing to show).
        let description = [
            voices.as_ref(),
            neighbours.or(tile.description.as_ref()),
            tile.about.as_ref(),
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
        if icons.is_some() {
            continue;
        }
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
    if let Some(map) = ids.map.filter(|_| icons.is_none()) {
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
    // With several marks on one panel, each says whose larger view it opens.
    let marks = (tile.widgets.iter().enumerate())
        .filter(|(index, widget)| !widget.hidden && ids.detail(tile.id, *index).is_some_and(has_mark))
        .count();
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
        // (section 7, rule 10), unless a panel covers the canvas. A step
        // grid's cell field takes only its cell's place, below.
        let typed = typed.filter(|typed| !ids.is_covered() && (typed.module, typed.widget) == (tile.id, index));
        if let Some(typed) = typed.filter(|typed| typed.cell.is_none()) {
            let name = detail.map_or(widget.label.as_str(), |detail| &detail.name);
            let built = add(
                nodes,
                &widget_id.clone().with("field"),
                typed_access(name, typed),
                typed.bounds,
            );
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
        // An app list with nothing to choose keeps its place in Tab order,
        // so it is read-only, not turned off: a reader reaches it and hears
        // why as its value (panel-widgets.md, App list).
        if let Some(Detail {
            kind:
                WidgetViewKind::Select {
                    app: Some(kudelma_canvas::AppList { inert: Some(why), .. }),
                    ..
                },
            ..
        }) = detail
        {
            let built = add(nodes, widget_id, read_only_list(widget, detail, why), bounds);
            if !ids.is_live(widget_id) {
                built.focusable();
            }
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
            Some(kind @ WidgetViewKind::Select { .. }) => select_access(access, widget_id, kind, open),
            _ => access,
        };
        let built = add(nodes, widget_id, access, bounds);
        if control {
            built.focusable();
        }
        designed.hold(index, built);
        let Some(detail) = detail else { continue };
        // A curve's points and segments are sliders inside its group
        // (panel-widgets.md, Curve, Screen reader).
        if let (WidgetViewKind::Curve(view), Some(data), Some(rect)) = (&detail.kind, &detail.curve, widget.bounds) {
            let grabbed = ids
                .focus_curve
                .filter(|focused| focused.grab && ids.focus_of() == Some((tile.id, index)) && control)
                .map(|focused| focused.part);
            curve_nodes(
                (widget_id, &detail.kind, view, &mark_name(&detail.name, marks)),
                data,
                rect,
                grabbed,
                control,
                window,
                nodes,
            );
            continue;
        }
        if crossings::add(
            nodes,
            (widget_id, detail, widget.bounds),
            (control, menu, typed),
            (window, bounds),
        ) {
            continue;
        }
        if let (WidgetViewKind::Grid(view), Some(cells)) = (&detail.kind, &detail.grid) {
            let focused = ids
                .focus_cell
                .filter(|_| ids.focus_of() == Some((tile.id, index)) && control);
            let grid = GridNodes {
                id: widget_id,
                name: &detail.name,
                kind: &detail.kind,
                view,
                cells,
                origin: widget.bounds.map(|rect| Point::new(rect.x, rect.y)),
                expand: widget.bounds.and_then(|rect| {
                    let rect = Rect::new(Point::new(rect.x, rect.y), Size::new(rect.width, rect.height));
                    view.expand_target(rect, crate::canvas::canvas_style())
                }),
                mark: mark_name(&detail.name, marks),
                focused,
                focusable: control,
                // The larger view has no tile, so no tile's menu, but its
                // cells keep theirs.
                menu: menu || view.larger,
                field: typed,
            };
            grid.add(nodes, window, bounds);
            continue;
        }
        if let WidgetViewKind::Select { options, .. } = &detail.kind {
            if let Some(open) = open {
                let list = SelectList {
                    id: widget_id,
                    kind: &detail.kind,
                    name: &detail.name,
                    options,
                };
                add_list(&list, open, &designed, index, nodes);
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
                    let Some(access) = axis::access(tile, ids, (widget, detail), n) else {
                        continue;
                    };
                    access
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

/// A step grid cell's name: its lane, its step, and the lane's length,
/// "Pitch, step 3 of 16". A note has its name instead: "Scale, E flat".
fn cell_name(label: &str, data: &kudelma_canvas::GridData, lane: usize, step: usize) -> String {
    let (number, played) = (data.number(step), data.drawn(lane));
    if let Some(note) = data.notes.as_ref().and_then(|notes| notes.names.get(step)) {
        format!("{}, {note}", data.lane_name(label))
    } else {
        format!("{label}, {} {number} of {played}", data.unit.one())
    }
}

/// True when cell `step` of a keys grid showing `cells` is its root.
fn is_root(cells: &GridCells, step: usize) -> bool {
    cells.data.notes.as_ref().is_some_and(|notes| notes.root == Some(step))
}

/// What a root's cell says after its name and state: its bar is a shape, so
/// a reader needs the word.
const ROOT_NOTE: &str = "Root.";

/// What the larger view's readout says of cell `(lane, step)`: its name
/// and what it holds, then each attribute that is not its default,
/// "Snare, step 5 of 16, on, chance 50%, repeat 4 times, accent on"
/// (panel-widgets.md, Step grid, In the larger view). `None` for a cell the
/// grid does not draw.
pub(crate) fn cell_readout(view: &GridView, cells: &GridCells, lane: usize, step: usize) -> Option<String> {
    let lane_view = view.lanes.get(lane)?;
    let cell = *cells.data.lanes.get(lane)?.get(step)?;
    let gate = if cell.on { "on" } else { "off" };
    let value = level::words(cells, step, cell.value);
    let holds = match lane_view.form {
        LaneForm::Gates => gate.to_owned(),
        LaneForm::Values => value,
        LaneForm::Both => format!("{gate}, {value}"),
        LaneForm::Chords => (cells.spoken.get(lane))
            .and_then(|chords| chords.get(step)?.clone())
            .unwrap_or_else(|| "no chord".to_owned()),
    };
    let mut words = vec![cell_name(&lane_view.label, &cells.data, lane, step), holds];
    // The gate is said already, so each attribute is said as a value
    // lane's is, with no "gate off" after it.
    let attributes = [GridAttribute::Chance, GridAttribute::Repeat, GridAttribute::Accent];
    words.extend(
        (attributes.into_iter())
            .filter(|shows| lane_view.form != LaneForm::Chords && !cell.shows_default(*shows))
            .filter_map(|shows| shows.words(LaneForm::Values, cell)),
    );
    if is_root(cells, step) {
        words.push(kudelma_canvas::ROOT_WORD.to_owned());
    }
    Some(words.join(", "))
}

/// The open value field's node, named for what it sets: "Cutoff value".
pub(super) fn typed_access(name: &str, typed: &CanvasTyped) -> Access {
    Access::new(Role::TextInput, format!("{name} value"))
        .value(Value::Text(typed.text.clone()))
        .action(Action::SetTextSelection)
        .action(Action::ReplaceSelectedText)
}

/// Adds the node of the part with UI ID `id`, under its view's, and
/// gives it for more settings.
fn add<'a>(nodes: &'a mut CustomNodes, id: &UiId, access: Access, bounds: Rect) -> &'a mut kudelma_ui::CustomNode {
    nodes.add(inside(id), access, bounds)
}

/// The path of the part `id` under the UI ID of its view.
pub(super) fn inside(id: &UiId) -> Vec<kudelma_ui_core::IdKey> {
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
    fn hold(&self, index: usize, node: &mut kudelma_ui::CustomNode) {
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

/// How many options a choice control has, whose position is the index of
/// its option; `None` for every other kind.
fn choice_count(kind: &WidgetViewKind) -> Option<usize> {
    match kind {
        WidgetViewKind::Select { options, .. } => Some(options.len()),
        _ => None,
    }
}

/// A slider that a screen reader can step and set, or a spin button for a
/// whole number. Each value of an XY pad or a range is a
/// slider too.
fn slider(name: impl Into<String>, kind: &WidgetViewKind, spec: Option<&ParamSpec>, position: f32) -> Access {
    let role = match kind {
        WidgetViewKind::Number { steps: 1.., .. } => Role::SpinButton,
        _ => Role::Slider,
    };
    Access::new(role, name)
        .value(slider_value(kind, spec, position))
        .action(Action::Increment)
        .action(Action::Decrement)
        .action(Action::SetValue)
}

/// The node of an app list with nothing to choose: a combo box that is
/// read-only, named as it is while in use, whose value is its box's text
/// ("Not used") and whose description is why ("A rest has no shape"). It
/// offers nothing to open or step, so it reports no expanded state, and
/// stays a focus stop, as a turned-off node would not.
fn read_only_list(widget: &Widget, detail: Option<&Detail>, why: &str) -> Access {
    let name = detail.map_or(widget.label.as_str(), |detail| detail.name.as_str());
    let states = States {
        read_only: true,
        ..States::default()
    };
    Access::new(Role::ComboBox, name)
        .states(states)
        .value(Value::Text(widget.text.clone()))
        .description(why)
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
        Role::Slider | Role::SpinButton => {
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
        // A whole number is a spin button, a continuous one a slider
        // (panel-widgets.md, Number).
        WidgetViewKind::Number { steps: 1.., .. } => Role::SpinButton,
        WidgetViewKind::Knob { .. } | WidgetViewKind::Fader { .. } | WidgetViewKind::Number { .. } => Role::Slider,
        // A lettered toggle, such as a mixer's "M", is a two-state button:
        // a button with a pressed state, as the APG toggle button pattern
        // has it (ADR-0093). A setting such as Loop stays a switch.
        WidgetViewKind::Toggle { letter: Some(_), .. } => Role::Button,
        WidgetViewKind::Toggle { .. } => Role::Switch,
        WidgetViewKind::Button => Role::Button,
        WidgetViewKind::Select { .. } => Role::ComboBox,
        // A button whose name says the choice; a switch's label must not
        // change (panel-widgets.md, Two-way box).
        WidgetViewKind::TwoWay { .. } => Role::Button,
        // A crossing grid groups its rows (panel-widgets.md, Crossing grid).
        WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. } | WidgetViewKind::Crossings(_) => Role::Group,
        WidgetViewKind::Keys => Role::Toolbar,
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
    // A mixer strip's fader says its signal after its value, or why it
    // shows none (module-faces.md, The Levels face).
    if let Some(slot) = &widget.slot {
        description = Some(description.map_or_else(|| slot.clone(), |text| format!("{text}. {slot}")));
    }
    // A control its inner mode does not use says so after its value, and
    // still takes edits (panels.md, Designed panels).
    if let Some(why) = &widget.unused {
        description = Some(description.map_or_else(|| why.clone(), |text| format!("{text}. {why}")));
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
        // A step grid is a group of groups, not a grid: its lanes and
        // cells are inside it (`GridNodes`; panel-widgets.md, Step grid,
        // Screen reader).
        WidgetViewKind::Grid(view) => {
            let cells = detail.grid.as_ref();
            let name = cells.map_or(detail.name.as_str(), |cells| cells.data.lane_name(&detail.name));
            return grid_access(name, view, cells);
        }
        // A curve is a picture named by its slot, its summary and points
        // read in its axis words as its description (panel-widgets.md,
        // Curve, Screen reader).
        // One that opens a larger view says how the keys open it.
        WidgetViewKind::Curve(view) => {
            let text = if view.expands {
                format!("{} {LARGER_KEYS}", widget.text)
            } else {
                widget.text.clone()
            };
            return Access::new(Role::Group, detail.name.clone()).description(text);
        }
        // A toolbar of toggle buttons, one per key, inside; it says how
        // many keys are held (panel-widgets.md, Keys).
        WidgetViewKind::Keys => {
            let access = Access::new(Role::Toolbar, detail.name.clone());
            return match &detail.keys {
                Some(keys) => access.description(keys.held_words()),
                None => access,
            };
        }
        WidgetViewKind::Knob { .. } | WidgetViewKind::Fader { .. } | WidgetViewKind::Number { .. } => {
            slider(detail.name.clone(), &detail.kind, detail.main.as_ref(), widget.position)
        }
        // One a cable decides over is read-only: it says its state and which
        // cable sets it, stays a focus stop, and offers no press
        // (panel-widgets.md, A toggle a cable drives).
        WidgetViewKind::Toggle { .. } if widget.driven.is_some() => {
            description.clone_from(&widget.driven);
            Access::new(role, detail.name.clone())
                .states(States {
                    read_only: true,
                    ..States::default()
                })
                .value(Value::On(widget.position >= 0.5))
        }
        WidgetViewKind::Toggle { .. } => Access::new(role, detail.name.clone())
            .value(Value::On(widget.position >= 0.5))
            .action(Action::Click),
        WidgetViewKind::Button => Access::new(role, detail.name.clone()).action(Action::Click),
        // "Time mode: Seconds", "Press for Notes.", and no pressed state.
        WidgetViewKind::TwoWay { .. } => {
            let (now, other) = detail.kind.two_way_names(widget.position).unwrap_or_default();
            description = Some(format!("Press for {other}."));
            Access::new(role, format!("{}: {now}", detail.name)).action(Action::Click)
        }
        // It says its chosen option, steps one option at a time, and opens
        // its list ([`select_access`]).
        WidgetViewKind::Select { .. } => {
            description = detail.about.clone();
            Access::new(role, detail.name.clone())
                .value(Value::Text(widget.text.clone()))
                .action(Action::Increment)
                .action(Action::Decrement)
        }
        // One slider per value, inside, or a crossing grid's rows.
        WidgetViewKind::XyPad { .. } | WidgetViewKind::Range { .. } | WidgetViewKind::Crossings(_) => {
            Access::new(role, detail.name.clone())
        }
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
        // Its status line follows, so both are heard: "Name: drums. No
        // Send with this name" (panel-widgets.md, Readout).
        WidgetViewKind::Readout { .. } if !widget.status.is_empty() => {
            return Access::label(format!("{}: {}. {}", detail.name, widget.text, widget.status));
        }
        WidgetViewKind::Readout { .. } => return Access::label(format!("{}: {}", detail.name, widget.text)),
        // A ring is a picture of its cycle, whose value says the step out
        // of the length: "step 5 of 12" (panel-widgets.md, Ring).
        WidgetViewKind::Ring { .. } => {
            return Access::new(Role::Image, detail.name.clone()).value(Value::Text(widget.text.clone()));
        }
        WidgetViewKind::Scope { .. } | WidgetViewKind::XyScope { .. } => {
            if widget.trace.is_some_and(|trace| trace.invalid) {
                let mark = kudelma_canvas::Trace::INVALID_LABEL;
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
        let why = format!("{age}. {}", kudelma_canvas::Trace::REDUCED_MOTION);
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

/// A step grid's own node: a group named by its caption or its slot's
/// label, whose description says that Enter goes inside. A grid of one lane
/// has no lane group, so its description gives the lane's summary first,
/// and the lane's name before that when the group is named by the slot's
/// label (panel-widgets.md, Step grid, Screen reader).
fn grid_access(name: &str, view: &GridView, cells: Option<&GridCells>) -> Access {
    let access = Access::new(Role::Group, name);
    // Several lanes in the larger view leave nothing to say: each lane's
    // group gives its own summary.
    let description = grid_description(name, view, cells);
    let access = if description.is_empty() {
        access
    } else {
        access.description(description)
    };
    // A grid of one lane holds its cells itself, so it says how many.
    match (view.lanes.len(), cells) {
        (1, Some(cells)) => access.size_of_set(cells.drawn(0)),
        _ => access,
    }
}

/// The description of the step grid named `name`: for a grid of one lane,
/// the lane's name when `name` is not it, and the lane's summary, and on an
/// empty lane with chord lists, that a chord is chosen there; then, on a
/// tile, that Enter goes inside.
fn grid_description(name: &str, view: &GridView, cells: Option<&GridCells>) -> String {
    let mut words = Vec::new();
    if let ([lane], Some(cells)) = (view.lanes.as_slice(), cells) {
        if cells.data.lane_name(&lane.label) != name {
            words.push(lane.label.clone());
        }
        words.push(lane_summary(lane.form, cells, 0));
        words.extend(showing(cells, view.across, 0));
        words.extend(attribute_note(lane.form, cells.data.shows));
        // An empty lane whose chords the lists below set says where. The
        // larger view holds no lists to Tab to.
        if view.picker && !view.larger && cells.data.chords_empty(0) {
            words.push(kudelma_canvas::CHORD_LISTS_HINT.to_owned());
        }
    }
    // The larger view opens with the keys inside, and a tile's grid says how
    // they open its larger view.
    if !view.larger {
        words.push(GRID_INSIDE.to_owned());
        words.push(LARGER_KEYS.to_owned());
    }
    sentences(&words)
}

/// What a step grid's description ends with: how to reach its cells.
pub(crate) const GRID_INSIDE: &str = "Enter goes inside.";

/// What a cell of both lanes says it does beside its value: its Click
/// flips the gate.
pub(crate) const BOTH_CELL_TEXT: &str = "Press to turn the gate on or off.";

/// What a grabbed cell says before the keys that change it.
const GRABBED: &str = "Grabbed.";

/// What a screen reader hears when Enter or Space grabs a cell's value:
/// "Grabbed." and the keys that change it, the grabbed hint the status line
/// shows, so the line keeps every word of it.
pub(crate) fn grab_words(shows: GridAttribute) -> String {
    sentences(&[GRABBED.to_owned(), kudelma_canvas::grab_hint(shows).to_owned()])
}

/// [`grab_words`] for the cell `cell`: on a crossing grid, its level's
/// grab line (panel-widgets.md, Crossing grid, Status line).
pub(crate) fn cell_grab_words(cell: kudelma_canvas::FocusedCell) -> String {
    if cell.crossing {
        sentences(&[GRABBED.to_owned(), kudelma_canvas::CROSSING_GRAB_HINT.to_owned()])
    } else {
        grab_words(cell.shows)
    }
}

/// The markers point `point` of `data` holds, as a screen reader says
/// them, one short sentence each in its label: "Hold marker here.", or
/// "Loop start marker here. Loop end marker here.", or nothing when it
/// holds none (panel-widgets.md, Curve, Screen reader).
pub(crate) fn marker_words(data: &kudelma_canvas::CurveData, point: usize) -> String {
    let said: Vec<String> = (data.flags.iter())
        .filter(|flag| flag.point == point)
        .map(|flag| marker_here(&flag.label))
        .collect();
    said.join(" ")
}

/// "Hold marker here.": what a screen reader and the status line say of a
/// marker on a point, in its label as the module declares it.
pub(crate) fn marker_here(label: &str) -> String {
    format!("{label} marker here.")
}

/// What the status line announces as a curve's selected part moves from
/// `before` to `after`: a grab, with what its keys do, or a let-go on the
/// same part. Nothing when the selection moves or ends, since the reader
/// then says where the focus went.
pub(crate) fn curve_grab_said(
    before: Option<kudelma_canvas::FocusedCurve>,
    after: Option<kudelma_canvas::FocusedCurve>,
) -> Option<String> {
    let (before, after) = (before?, after?);
    let [let_go, point, segment] = curve_said();
    match (before.grab, after.grab) {
        (false, true) => Some(match after.part {
            kudelma_canvas::CurvePart::Segment(_) => segment,
            _ => point,
        }),
        (true, false) if before.part == after.part => Some(let_go),
        _ => None,
    }
}

/// Every line a curve's grab or let-go announces: the let-go, a point's
/// grab, and a segment's grab, so the keys can take each back.
pub(crate) fn curve_said() -> [String; 3] {
    [
        LET_GO_SAID.to_owned(),
        sentences(&[GRABBED.to_owned(), kudelma_canvas::POINT_GRAB_HINT.to_owned()]),
        sentences(&[GRABBED.to_owned(), kudelma_canvas::SEGMENT_GRAB_HINT.to_owned()]),
    ]
}

/// The name of a curve's or a step grid's expand mark, as a screen reader says it.
pub(crate) const LARGER_NAME: &str = "Larger view";

/// True for a widget that draws an expand mark: a curve or a step grid on a
/// tile.
fn has_mark(detail: &Detail) -> bool {
    match &detail.kind {
        WidgetViewKind::Curve(view) => view.expands,
        WidgetViewKind::Grid(view) => !view.larger,
        _ => false,
    }
}

/// The name of the expand mark of the widget `name`, on a panel with
/// `marks` of them: "Larger view", or with several, "Larger view, Rows", so
/// a list of buttons tells them apart.
fn mark_name(name: &str, marks: usize) -> String {
    if marks > 1 {
        format!("{LARGER_NAME}, {name}")
    } else {
        LARGER_NAME.to_owned()
    }
}

/// What a curve or a step grid that opens a larger view adds to its
/// description: the keys that open it.
pub(crate) const LARGER_KEYS: &str = if cfg!(target_os = "macos") {
    "Cmd+Return opens a larger view."
} else {
    "Ctrl+Enter opens a larger view."
};

/// Adds a curve's sliders inside its group: for each point one of its
/// place across and one of its height, read in the curve's axis words
/// ("Point 2 time", "Point 2 level"), and for each segment one of its
/// bend. An end point's place across cannot change, so its slider is
/// read-only. Each slider sits on its point, or on its segment's middle,
/// at the size of the point's target. The grabbed part says so in its
/// description.
fn curve_nodes(
    (id, kind, view, mark): (&UiId, &WidgetViewKind, &kudelma_canvas::CurveView, &str),
    data: &kudelma_canvas::CurveData,
    rect: WorldRect,
    grabbed: Option<kudelma_canvas::CurvePart>,
    focusable: bool,
    window: &dyn Fn(WorldRect) -> Rect,
    nodes: &mut CustomNodes,
) {
    let style = crate::canvas::canvas_style();
    let layout = kudelma_canvas::CurveLayout::new(
        Rect::new(Point::new(rect.x, rect.y), Size::new(rect.width, rect.height)),
        style,
    );
    let side = style.canvas.controls.curve_point_target;
    let around = |at: [f32; 2]| {
        let centre = layout.to_world(at);
        window(WorldRect {
            x: centre.x - side * 0.5,
            y: centre.y - side * 0.5,
            width: side,
            height: side,
        })
    };
    let count = data.points.len();
    let number = |value: f32, min: f64| Value::Number {
        value: f64::from(value),
        min,
        max: 1.0,
        step: Some(f64::from(kudelma_canvas::CURVE_POINT_STEP)),
    };
    // A point's sliders say the markers it holds, then whether it is
    // grabbed, so a screen reader hears what a flag shows.
    let describe = |access: Access, part, holds: &str| {
        let grab = (grabbed == Some(part)).then_some(GRABBED);
        match (holds.is_empty(), grab) {
            (true, None) => access,
            (true, Some(grab)) => access.description(grab),
            (false, None) => access.description(holds.to_owned()),
            (false, Some(grab)) => access.description(format!("{holds} {grab}")),
        }
    };
    let grab = |access: Access, part| describe(access, part, "");
    for (point, &[x, y]) in data.points.iter().enumerate() {
        let holds = marker_words(data, point);
        let end = point == 0 || point + 1 == count;
        let part = kudelma_canvas::CurvePart::Point(point);
        let time = Access::new(Role::Slider, format!("Point {} {}", point + 1, view.x_word)).value(number(x, 0.0));
        let time = if end {
            time.states(kudelma_ui::access::States {
                read_only: true,
                ..kudelma_ui::access::States::default()
            })
        } else {
            time.action(Action::Increment)
                .action(Action::Decrement)
                .action(Action::SetValue)
        };
        let level = Access::new(Role::Slider, format!("Point {} {}", point + 1, view.y_word))
            .value(number(y, 0.0))
            .action(Action::Increment)
            .action(Action::Decrement)
            .action(Action::SetValue);
        // Each opens the point's menu, which moves a marker to it.
        for (level, access) in [(false, time), (true, level)] {
            let access = access.action(Action::ShowContextMenu);
            let piece = Piece::CurvePoint { point, level };
            let built = add(
                nodes,
                &piece_id(id, kind, piece),
                describe(access, part, &holds),
                around([x, y]),
            );
            if focusable {
                built.focusable();
            }
        }
    }
    for segment in 0..count.saturating_sub(1) {
        let (from, to) = (data.points[segment], data.points[segment + 1]);
        let middle = [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5];
        let bend = data.bends.get(segment).copied().unwrap_or(0.0);
        let access = Access::new(Role::Slider, format!("Segment {} bend", segment + 1)).value(Value::Number {
            value: f64::from(bend),
            min: -1.0,
            max: 1.0,
            step: Some(f64::from(kudelma_canvas::CURVE_BEND_STEP)),
        });
        // A jump and a flat segment show no bend, so theirs is only read.
        let access = if data.bends_at(segment) {
            access
                .action(Action::Increment)
                .action(Action::Decrement)
                .action(Action::SetValue)
        } else {
            access.states(kudelma_ui::access::States {
                read_only: true,
                ..kudelma_ui::access::States::default()
            })
        };
        let part = kudelma_canvas::CurvePart::Segment(segment);
        let piece = Piece::CurveSegment(segment);
        let built = add(nodes, &piece_id(id, kind, piece), grab(access, part), around(middle));
        if focusable {
            built.focusable();
        }
    }
    // The expand mark, a button that opens the larger view, after the
    // curve's points and segments.
    let target = layout.expand_target(style.canvas.controls.curve_expand_target);
    if let Some(target) = target.filter(|_| view.expands) {
        let access = Access::new(Role::Button, mark.to_owned()).action(Action::Click);
        let built = add(
            nodes,
            &piece_id(id, kind, Piece::Expand),
            access,
            window(WorldRect {
                x: target.x,
                y: target.y,
                width: target.width,
                height: target.height,
            }),
        );
        if focusable {
            built.focusable();
        }
    }
}

/// What a screen reader hears when Enter or Escape lets a cell's value go.
pub(crate) const LET_GO_SAID: &str = "Let go.";

/// What the status line announces as the keys' cell moves from `before`
/// to `after`: a grab ([`grab_words`]), or a let-go on the same cell. Nothing when the keys
/// move to another cell or leave the grid, since the reader then says
/// where the focus went.
pub(crate) fn grab_said(
    before: Option<kudelma_canvas::FocusedCell>,
    after: Option<kudelma_canvas::FocusedCell>,
) -> Option<String> {
    let (before, after) = (before?, after?);
    let same = (before.lane, before.step) == (after.lane, after.step);
    match (before.grab, after.grab) {
        (false, true) => Some(cell_grab_words(after)),
        (true, false) if same => Some(LET_GO_SAID.to_owned()),
        _ => None,
    }
}

/// The most steps on that a gate lane lists one by one; above it, a count.
const LISTED_STEPS: usize = 8;

/// `words` as sentences: each ends with a full stop, one space apart.
fn sentences(words: &[String]) -> String {
    words
        .iter()
        .map(|said| {
            if said.ends_with('.') {
                said.clone()
            } else {
                format!("{said}.")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A lane's summary, out of the steps it plays: a gate lane's steps that
/// are on ("Steps on: 1, 5 of 16"), or how many above 8 ("12 of 64 steps
/// on"); a value, both, or chord lane's count of steps with a value above
/// 0 or a chord ("Values set on 7 of 16 steps").
fn lane_summary(form: LaneForm, cells: &GridCells, lane: usize) -> String {
    let drawn = cells.drawn(lane);
    let shown = cells.data.lanes.get(lane).map_or(&[][..], |cells| &cells[..drawn]);
    let (many, first) = (cells.data.unit.many(), cells.data.unit.many_first());
    match form {
        LaneForm::Gates => {
            let on: Vec<usize> = (0..drawn).filter(|&step| shown[step].on).collect();
            if let Some(notes) = &cells.data.notes {
                if on.is_empty() || on.len() > LISTED_STEPS {
                    return format!("{} of {drawn} notes on", on.len());
                }
                if notes.numbered {
                    return format!("Notes on: steps {}", numbers(cells, &on));
                }
                let names: Vec<&str> = on
                    .iter()
                    .filter_map(|&note| Some(notes.names.get(note)?.as_str()))
                    .collect();
                return format!("Notes on: {}", names.join(", "));
            }
            if on.is_empty() || on.len() > LISTED_STEPS {
                format!("{} of {drawn} {many} on", on.len())
            } else {
                format!("{first} on: {} of {drawn}", numbers(cells, &on))
            }
        }
        LaneForm::Values | LaneForm::Both => {
            let set = shown.iter().filter(|cell| cell.value > 0.0).count();
            format!("Values set on {set} of {drawn} {many}")
        }
        LaneForm::Chords => {
            let set = shown.iter().filter(|cell| cell.on).count();
            // A Rest says the table's word; an empty cell says what it plays.
            let spoken = cells
                .spoken
                .get(lane)
                .map_or(&[][..], |words| &words[..drawn.min(words.len())]);
            let rests = spoken
                .iter()
                .filter(|words| words.as_deref() == Some(crate::chord_words::REST.spoken))
                .count();
            format!("Chords set on {set}, rests on {rests} of {drawn} {many}")
        }
    }
}

/// The numbers of `steps` on the grid showing `cells`, in a list: "1, 5".
fn numbers(cells: &GridCells, steps: &[usize]) -> String {
    let numbers: Vec<String> = (steps.iter().map(|&step| cells.data.number(step).to_string())).collect();
    numbers.join(", ")
}

/// A step grid's value as text, for the UI snapshot: each lane's name and
/// summary, as its node's description starts ("Gate: Steps on: 1, 5 of
/// 16. Pitch: Values set on 7 of 16 steps.").
pub(crate) fn grid_text(view: &GridView, cells: &GridCells) -> String {
    let lanes: Vec<String> = (view.lanes.iter().enumerate())
        .map(|(lane, lane_view)| format!("{}: {}", lane_view.label, lane_summary(lane_view.form, cells, lane)))
        .collect();
    sentences(&lanes)
}

/// Which of lane `lane`'s steps are in view, when not all are: "Showing
/// steps 17 to 32 of 64", or "No steps in view" for a lane shorter than
/// where the grid is scrolled to. Its cells' names and its set size count
/// every step (panel-widgets.md, Step grid, Screen reader).
fn showing(cells: &GridCells, across: u8, lane: usize) -> Option<String> {
    let drawn = cells.drawn(lane);
    let shown = cells.in_view(across, lane);
    if shown.len() == drawn {
        return None;
    }
    Some(if shown.is_empty() {
        format!("No {} in view", cells.data.unit.many())
    } else {
        let number = |step| cells.data.number(step);
        let (first, last) = (number(shown.start), number(shown.end - 1));
        if cells.data.notes.is_some() {
            // "0 to 6 of 19" would sound as if the last step is 19.
            let (low, high) = (number(0), number(drawn - 1));
            format!("Showing steps {first} to {last}. The tuning has {drawn} steps, {low} to {high}")
        } else {
            format!("Showing {} {first} to {last} of {drawn}", cells.data.unit.many())
        }
    })
}

/// The words of a step grid's scrollbar: the steps in view of the longest
/// lane, "Steps 17 to 32 of 64". Its slider's number is the first of them.
pub(crate) fn bar_words(cells: &GridCells, across: u8) -> String {
    let extent = kudelma_canvas::GridView::extent(&cells.data);
    let last = extent.min(cells.first + usize::from(across)).saturating_sub(1);
    let (first, last) = (cells.data.number(cells.first), cells.data.number(last));
    if cells.data.notes.is_some() {
        format!("Steps {first} to {last}, {extent} in all")
    } else {
        format!("{} {first} to {last} of {extent}", cells.data.unit.many_first())
    }
}

/// The name of the scrollbar of the step grid named `grid`, whose cells are
/// `unit`: "Rows steps".
pub(crate) fn bar_name(grid: &str, unit: kudelma_canvas::GridUnit) -> String {
    format!("{grid} {}", unit.many())
}

/// A step grid's lanes and cells, as nodes inside its own: a group per lane
/// when it has more than one, a node per drawn cell in view, and the
/// scrollbar's slider while it has somewhere to scroll.
struct GridNodes<'a> {
    /// The grid's UI ID.
    id: &'a UiId,
    /// The grid's name, which names its scrollbar.
    name: &'a str,
    /// The grid as the canvas draws it, which names its pieces.
    kind: &'a WidgetViewKind,
    /// Its lanes' names and forms, and the steps it draws across.
    view: &'a GridView,
    /// Its cells.
    cells: &'a GridCells,
    /// The grid's top left corner in the world, where it is drawn.
    origin: Option<Point>,
    /// The square that takes a press of its expand mark, on a tile.
    expand: Option<Rect>,
    /// What its expand mark is called ([`mark_name`]).
    mark: String,
    /// The cell the keys are on, while the grid has the focus.
    focused: Option<FocusedCell>,
    /// True when the grid can hold the focus, and so can its cells.
    focusable: bool,
    /// True when a cell with items of its own offers ShowContextMenu,
    /// which opens its menu as a right-click does: on a tile and in the
    /// larger view, not in the Panel pane.
    menu: bool,
    /// The open value field over this grid, which takes the place of the
    /// cell it sets while the grid, its lanes, and its other cells stay
    /// (the APG grid pattern's edit mode).
    field: Option<&'a CanvasTyped>,
}

impl GridNodes<'_> {
    /// Adds the lanes and the cells, in reading order: each lane's group,
    /// then its cells. `window` places a world rectangle in the window, and
    /// `bounds` is the grid's, for a grid with no place.
    fn add(&self, nodes: &mut CustomNodes, window: &dyn Fn(WorldRect) -> Rect, bounds: Rect) {
        let side = f32::from(kudelma_canvas::CELL_UNITS) * kudelma_canvas::GRID;
        let world = |rect: Rect| WorldRect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        };
        let one_lane = self.view.lanes.len() == 1;
        let place = |origin: Point| kudelma_canvas::GridPlace::new(origin, self.cells.first);
        for (lane, lane_view) in self.view.lanes.iter().enumerate() {
            let played = self.cells.drawn(lane);
            let shown = self.cells.in_view(self.view.across, lane);
            // A grid of one lane is its lane's group: its cells sit in the
            // grid's node, which says its summary.
            if !one_lane {
                // The lane's row covers its name and its cells in view, from
                // the first block to the last in the larger view.
                let row = self.origin.map_or(bounds, |origin| {
                    if self.view.layout == kudelma_canvas::GridLayout::Ring {
                        return window(world(self.view.ring_rect(origin, lane)));
                    }
                    let start = self.view.lane_origin(origin, lane, 0);
                    let last = self.view.lane_origin(origin, lane, self.view.blocks() - 1);
                    let across = shown.len().min(self.view.columns());
                    window(world(Rect::new(
                        Point::new(origin.x, start.y),
                        Size::new(start.x - origin.x + across as f32 * side, last.y + side - start.y),
                    )))
                });
                let mut words = vec![lane_summary(lane_view.form, self.cells, lane)];
                words.extend(showing(self.cells, self.view.across, lane));
                words.extend(attribute_note(lane_view.form, self.cells.data.shows));
                let group = Access::new(Role::Group, lane_view.label.clone())
                    .description(sentences(&words))
                    .size_of_set(played);
                add(nodes, &piece_id(self.id, self.kind, Piece::Lane(lane)), group, row);
            }
            // A step out of view has no node: it has no place to report.
            // The keys still reach it, and the grid scrolls to show it.
            for step in shown {
                let place = self.origin.map_or(bounds, |origin| {
                    window(world(self.view.cell_rect(place(origin), lane, step)))
                });
                let id = piece_id(self.id, self.kind, Piece::Cell { lane, step });
                if let Some(typed) = self.field.filter(|typed| typed.cell == Some((lane, step))) {
                    let name = cell_name(&lane_view.label, &self.cells.data, lane, step);
                    add(
                        nodes,
                        &id.clone().with("field"),
                        typed_access(&name, typed),
                        typed.bounds,
                    )
                    .text_field(typed.text.clone(), typed.anchor, typed.caret)
                    .stands_in_for(inside(&id));
                    continue;
                }
                let grab = self
                    .focused
                    .is_some_and(|cell| (cell.lane, cell.step) == (lane, step) && cell.grab);
                let mut access = self.cell_access(lane, step, grab).position_in_set(step);
                if self.menu && lane_view.form != LaneForm::Chords {
                    access = access.action(Action::ShowContextMenu);
                }
                let built = add(nodes, &id, access, place);
                if self.focusable {
                    built.focusable();
                }
            }
        }
        self.add_bar(nodes, window, bounds);
        self.add_expand(nodes, window);
    }

    /// The expand mark's node, last: a button that opens the larger view,
    /// as a curve's is (panel-widgets.md, Larger view).
    fn add_expand(&self, nodes: &mut CustomNodes, window: &dyn Fn(WorldRect) -> Rect) {
        let Some(target) = self.expand else {
            return;
        };
        let access = Access::new(Role::Button, self.mark.clone()).action(Action::Click);
        let place = window(WorldRect {
            x: target.x,
            y: target.y,
            width: target.width,
            height: target.height,
        });
        let built = add(nodes, &piece_id(self.id, self.kind, Piece::Expand), access, place);
        if self.focusable {
            built.focusable();
        }
    }

    /// The scrollbar's node, after the lanes, while the grid has steps out
    /// of view: a slider of the first step in view, from 1, named for the
    /// grid's steps, whose description gives the steps in view. Increment
    /// and Decrement move one step, ScrollLeft and ScrollRight a page, and
    /// SetValue shows the step it names first. It is no focus stop: the
    /// keys reach every step through the cells, which scroll to the focus
    /// (panel-widgets.md, Step grid, Screen reader).
    fn add_bar(&self, nodes: &mut CustomNodes, window: &dyn Fn(WorldRect) -> Rect, bounds: Rect) {
        let most = self.cells.last_first(self.view.across);
        if !self.view.scrolls || most == 0 {
            return;
        }
        let place = self
            .origin
            .and_then(|origin| self.view.bar_row(origin))
            .map_or(bounds, |rect| {
                window(WorldRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                })
            });
        let access = Access::new(Role::Slider, bar_name(self.name, self.cells.data.unit))
            .value(Value::Number {
                value: self.cells.data.number(self.cells.first) as f64,
                min: self.cells.data.number(0) as f64,
                max: self.cells.data.number(most) as f64,
                step: Some(1.0),
            })
            .description(sentences(&[bar_words(self.cells, self.view.across)]))
            .action(Action::Increment)
            .action(Action::Decrement)
            .action(Action::SetValue)
            .action(Action::ScrollLeft)
            .action(Action::ScrollRight);
        add(nodes, &piece_id(self.id, self.kind, Piece::Bar), access, place);
    }

    /// One cell's node, named with its lane and its place: a gate cell is
    /// a switch, a value cell a slider from 0 to 1 in steps of 1%, a cell
    /// of both lanes a slider that says its gate first and flips it on a
    /// Click, and a chord cell a read-only text input whose value is its
    /// chord. A grabbed cell says so, with the keys that change it. In an
    /// attribute view the cell is its attribute ([`attribute_access`]).
    fn cell_access(&self, lane: usize, step: usize, grab: bool) -> Access {
        let access = self.cell_node(lane, step, grab);
        if is_root(self.cells, step) {
            access.note(ROOT_NOTE)
        } else {
            access
        }
    }

    /// [`Self::cell_access`] without the note of a root.
    fn cell_node(&self, lane: usize, step: usize, grab: bool) -> Access {
        let lane_view = &self.view.lanes[lane];
        let name = cell_name(&lane_view.label, &self.cells.data, lane, step);
        let cell = self.cells.data.lanes[lane][step];
        let shows = self.cells.data.shows;
        if let Some(words) = shows.words(lane_view.form, cell) {
            return attribute_access(name, shows, cell, words, grab);
        }
        let (number, hint) = level::slider_value(self.cells, step, cell.value);
        let slider = |text: String| {
            let said = if grab {
                sentences(&[text, GRABBED.to_owned(), hint.to_owned()])
            } else {
                text
            };
            Access::new(Role::Slider, name.clone())
                .value(number.clone())
                .action(Action::Increment)
                .action(Action::Decrement)
                .action(Action::SetValue)
                .description(said)
        };
        let value = level::words(self.cells, step, cell.value);
        match lane_view.form {
            LaneForm::Gates => Access::new(Role::Switch, name)
                .value(Value::On(cell.on))
                .action(Action::Click),
            // The value's text goes in the description, as for every
            // slider (ui-layer.md, section 7, rule 4).
            LaneForm::Values => slider(value),
            LaneForm::Both => {
                let gate = if cell.on { "on" } else { "off" };
                slider(sentences(&[format!("{gate}, {value}"), BOTH_CELL_TEXT.to_owned()])).action(Action::Click)
            }
            LaneForm::Chords => {
                let words = self
                    .cells
                    .spoken
                    .get(lane)
                    .and_then(|chords| chords.get(step)?.clone())
                    .unwrap_or_else(|| "no chord".to_owned());
                // A read-only text input, not a label: every adapter reads a
                // label's value as its name, which would lose the lane and
                // the step.
                Access::new(Role::TextInput, name)
                    .value(Value::Text(words))
                    .states(States {
                        read_only: true,
                        ..States::default()
                    })
            }
        }
    }
}

/// A cell's node in an attribute view, named `name`: a chance is a slider
/// from 0 to 1 in steps of 1%, a repeat a slider from 1 to 4 in steps of 1,
/// and an accent a switch. Its `words` ("chance 50%, gate off") go in the
/// description, as every slider's value does (ui-layer.md, section 7, rule
/// 4), and a grabbed cell adds the keys that change it (panel-widgets.md,
/// Step grid, Step attributes).
fn attribute_access(
    name: String,
    shows: GridAttribute,
    cell: kudelma_canvas::GridCell,
    words: String,
    grab: bool,
) -> Access {
    let said = if grab {
        sentences(&[words, GRABBED.to_owned(), kudelma_canvas::grab_hint(shows).to_owned()])
    } else {
        words
    };
    let number = match shows {
        GridAttribute::Repeat => Value::Number {
            value: f64::from(cell.repeat),
            min: 1.0,
            max: f64::from(kudelma_canvas::MOST_REPEAT),
            step: Some(1.0),
        },
        GridAttribute::Accent => {
            return Access::new(Role::Switch, name)
                .value(Value::On(cell.accent))
                .action(Action::Click)
                .description(said);
        }
        GridAttribute::Chance | GridAttribute::Value => Value::Number {
            value: crate::param::decimal(cell.chance),
            min: 0.0,
            max: 1.0,
            step: Some(0.01),
        },
    };
    Access::new(Role::Slider, name)
        .value(number)
        .action(Action::Increment)
        .action(Action::Decrement)
        .action(Action::SetValue)
        .description(said)
}

/// What a chord lane's description adds in an attribute view: its cells
/// show and take chords there too (panel-widgets.md, Step grid, Step
/// attributes).
pub(crate) const CHORDS_HAVE_NO_ATTRIBUTES: &str = "Chords have no chance, repeat or accent.";

/// What lane `lane` of a grid of `form` adds to its description in the view
/// `shows`: a chord lane in an attribute view says it has none.
fn attribute_note(form: LaneForm, shows: GridAttribute) -> Option<String> {
    (form == LaneForm::Chords && shows != GridAttribute::Value).then(|| CHORDS_HAVE_NO_ATTRIBUTES.to_owned())
}

/// A select's node, with its list open or closed: a combo box that offers
/// Collapse or Expand, and while open controls its list, with the
/// highlighted option as its active descendant (ui-layer.md, section 7,
/// rules 15 and 32; the WAI-ARIA select-only combobox pattern,
/// <https://www.w3.org/WAI/ARIA/apg/patterns/combobox/>).
fn select_access(access: Access, id: &UiId, kind: &WidgetViewKind, open: Option<&CanvasList>) -> Access {
    let states = States {
        expanded: Some(open.is_some()),
        ..States::default()
    };
    let access = access.states(states);
    match open {
        Some(list) => access
            .action(Action::Collapse)
            .active_descendant(piece_id(id, kind, Piece::Option(list.option())))
            .controlling(list_id(id)),
        None => access.action(Action::Expand),
    }
}

/// A select whose list is open, as [`add_list`] reads it.
struct SelectList<'a> {
    /// The select's ID.
    id: &'a UiId,
    /// Its kind, which keys its options' IDs ([`piece_id`]).
    kind: &'a WidgetViewKind,
    /// The name its list box takes.
    name: &'a str,
    /// Its choices, in order.
    options: &'a [String],
}

/// Adds the open list of `select`: a list box beside the select in its
/// tile or in the pane, as the pattern places it, and its options, each
/// named by its choice. Widget `index` of the tile is the select.
fn add_list(
    select: &SelectList<'_>,
    open: &CanvasList,
    designed: &Designed<'_>,
    index: usize,
    nodes: &mut CustomNodes,
) {
    let SelectList {
        id,
        kind,
        name,
        options,
    } = *select;
    let list = list_id(id);
    let access = Access::new(Role::ListBox, name.to_owned()).size_of_set(open.rows.len());
    let built = add(nodes, &list, access, open.bounds);
    // The pane's tile has no node: there the list is in the pane itself. On
    // the canvas it is in the tile, also when a slot's part is what `id` is
    // under: a part has no node of its own.
    let holder = match View::of(id) {
        Some(View::Pane | View::Larger) => Vec::new(),
        _ => inside(&tile_id(designed.tile.id)),
    };
    built.held_in(holder);
    designed.hold(index, built);
    for (at, &place) in open.rows.iter().enumerate() {
        let Some(option) = options.get(place) else {
            continue;
        };
        let access = Access::new(Role::ListBoxOption, option.clone())
            .states(States {
                selected: at == open.highlight,
                ..States::default()
            })
            .position_in_set(at)
            .action(Action::Click);
        add(
            nodes,
            &piece_id(id, kind, Piece::Option(place)),
            access,
            open.row_bounds(at),
        );
    }
}

/// The node of one piece inside a widget: a slider for one value of an XY
/// pad or a range.
fn piece_access(widget: &Widget, detail: &Detail, piece: Piece) -> Access {
    match piece {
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
        // Built by `canvas_nodes` from the twin it moves, a grid's lanes,
        // cells, and scrollbar by `GridNodes`, a curve's sliders by
        // `curve_nodes`, a select's options by `add_list`, and a crossing
        // grid's by `CrossingNodes`.
        Piece::Option(_)
        | Piece::Crossing { .. }
        | Piece::Axis(_)
        | Piece::Lane(_)
        | Piece::Cell { .. }
        | Piece::Bar
        | Piece::CurvePoint { .. }
        | Piece::CurveSegment(_)
        | Piece::Expand => Access::label(detail.name.clone()),
        // A key is a toggle button with a pressed state. A click latches
        // it, as Enter does, because a click cannot hold
        // (panel-widgets.md, Keys).
        Piece::Key(key) => {
            let keys = detail.keys.clone().unwrap_or_default();
            Access::new(Role::Button, keys.key_words(key))
                .value(Value::On(keys.is_held(key)))
                .action(Action::Click)
        }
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
        Piece::Whole
        | Piece::Option(_)
        | Piece::Axis(_)
        | Piece::Lane(_)
        | Piece::Cell { .. }
        | Piece::Bar
        | Piece::CurvePoint { .. }
        | Piece::CurveSegment(_)
        | Piece::Crossing { .. }
        | Piece::Expand => None,
        Piece::Key(key) => Some(kudelma_canvas::key_rect(core, key, crate::canvas::canvas_style())),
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

mod axis;
mod crossings;
mod level;

#[cfg(test)]
mod tests;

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
        table: &mut kudelma_ui_core::IdTable,
    ) -> accesskit::TreeUpdate {
        let view = CanvasView {
            bounds: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            camera: kudelma_canvas::Camera::default(),
            icons: None,
        };
        let mut parts = CustomNodes::default();
        canvas_nodes(View::Canvas, snapshot, &view, None, None, None, ids, &mut parts);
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
    pub(crate) fn canvas_test_update(&self, table: &mut kudelma_ui_core::IdTable) -> accesskit::TreeUpdate {
        let snapshot = self.ui_snapshot();
        let ids = self.a11y_widget_ids(&snapshot);
        self.canvas_test_update_with(&snapshot, &ids, table)
    }
}
