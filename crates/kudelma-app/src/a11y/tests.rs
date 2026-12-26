//! Tests for the accessibility tree: UI IDs and node IDs, the tree, and
//! actions. None needs a window or a screen reader, so they run on every OS.

use super::tree::{WidgetIds, WidgetKey, canvas_id, tile_id};
use super::*;
use crate::chrome::window_id;
use kudelma_ui_core::{Key, Modifiers, Point, Rect, Size, UiId};

use crate::places::Places;
use crate::{App, Message};
use accesskit::{Action, ActionData, Node, NodeId, Role, TreeId, TreeUpdate};
use kudelma_canvas::{CanvasEvent, ControlPart};
use kudelma_core::{data_index, input, output, param};
use kudelma_modules::{clock, display, distort, eq, filter, fx, gate, io, lfo, mix, osc, test_modules, transport, ui};

mod additive;
mod announced;
mod bars_grid;
mod cases;
mod curve;
mod empty_canvas;
mod grid;
mod grid_attributes;
mod grid_scroll;
mod keys;
mod keys_grid;
mod ring;
mod scale_list;
mod tab_walk;

/// An app with one filter, its module ID, and the panel index of its Cutoff knob.
fn app_with_filter() -> (App, u32, usize) {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == id.0).unwrap();
    let knob = tile
        .widgets
        .iter()
        .position(|w| w.label.eq_ignore_ascii_case("cutoff"))
        .expect("the filter tile has a Cutoff control");
    (app, id.0, knob)
}

/// [`app_with_filter`] in the `Ui` harness, laid out, with the canvas's
/// nodes built.
fn ui_with_filter() -> (crate::ui_test::Ui, u32, usize) {
    let (app, module, knob) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.a11y_update();
    (ui, module, knob)
}

/// The tree as the harness's runtime builds it now.
fn tree(ui: &mut crate::ui_test::Ui) -> TreeUpdate {
    ui.a11y_update()
}

/// A screen reader's `request`, as the adapter hands it to the window:
/// through the runtime, which gives a request on a canvas part to the
/// canvas, then the turns its messages run in, and the next frame.
fn reader(ui: &mut crate::ui_test::Ui, request: ActionRequest) -> Vec<Message> {
    let mut log = ui.accessibility(kudelma_ui::AccessEvent::Action(request));
    log.extend(ui.redraw());
    log
}

/// A screen reader's `request` that arrives at `at` on the harness's
/// clock, through the runtime as [`reader`] sends one. True when it sent a
/// message beyond the canvas's hand-on itself.
fn act_at(ui: &mut crate::ui_test::Ui, request: ActionRequest, at: std::time::Instant) -> bool {
    ui.app().clock.advance_to(at);
    reader(ui, request)
        .iter()
        .any(|message| !matches!(message, Message::A11y(_) | Message::Tick))
}

/// A screen reader's request for `action` on `node`.
fn request(action: Action, node: NodeId, data: Option<ActionData>) -> ActionRequest {
    ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: node,
        data,
    }
}

std::thread_local! {
    /// The table a test with no runtime numbers nodes from: a stand-in for
    /// the runtime's, for a test of how the app maps a request or what the
    /// canvas's builder gives.
    static TABLE: std::cell::RefCell<kudelma_ui_core::IdTable> = std::cell::RefCell::new(kudelma_ui_core::IdTable::new());
}

/// The node ID the stand-in table gives `id`, for a test with no runtime.
fn node_of(_app: &mut App, id: &UiId) -> NodeId {
    TABLE.with(|table| NodeId(table.borrow_mut().number(id)))
}

/// The UI ID the stand-in table gives `node`.
fn bare_id_of(node: NodeId) -> Option<UiId> {
    TABLE.with(|table| table.borrow().id(node.0).cloned())
}

/// The UI ID of a panel widget.
fn widget_id(app: &App, module: u32, widget: usize) -> UiId {
    let snapshot = app.ui_snapshot();
    app.a11y_widget_ids(&snapshot)
        .get(module, widget)
        .expect("the widget has a UI ID")
        .clone()
}

/// The node ID the runtime's tree gives a panel widget.
fn widget_node(ui: &mut crate::ui_test::Ui, module: u32, widget: usize) -> NodeId {
    let id = widget_id(ui.app(), module, widget);
    ui.node_of(&id)
}

/// The node ID the stand-in table gives a panel widget, for a test with no
/// runtime.
fn bare_widget_node(app: &App, module: u32, widget: usize) -> NodeId {
    let id = widget_id(app, module, widget);
    TABLE.with(|table| NodeId(table.borrow_mut().number(&id)))
}

/// The node with `id` in an update.
fn node(update: &TreeUpdate, id: NodeId) -> &Node {
    &update
        .nodes
        .iter()
        .find(|(n, _)| *n == id)
        .expect("the node is in the tree")
        .1
}

/// The position of a panel widget.
fn position(app: &App, module: u32, widget: usize) -> f32 {
    app.ui_snapshot().tiles.iter().find(|t| t.id == module).unwrap().widgets[widget].position
}

/// The request as the canvas hands it on: the UI ID `id_of` gives its
/// node, its action, and its number.
fn asked(id_of: Option<UiId>, request: &ActionRequest) -> (UiId, Action, Option<f64>) {
    let id = id_of.unwrap_or_else(|| UiId::panel("gone"));
    let number = match request.data {
        Some(ActionData::NumericValue(number)) => Some(number),
        _ => None,
    };
    (id, request.action, number)
}

/// The canvas events `request` becomes with `ids`, its node named by the
/// runtime's tree in `ui`.
fn events_with(
    ui: &crate::ui_test::Ui,
    snapshot: &crate::snapshot::UiSnapshot,
    ids: &WidgetIds,
    request: &ActionRequest,
) -> Vec<CanvasEvent> {
    let (id, action, number) = asked(ui.runtime().node_ui_id(request.target_node), request);
    actions::canvas_events(
        snapshot,
        ids,
        actions::CanvasRequest {
            id: &id,
            action,
            number,
        },
    )
}

/// The canvas events `request` becomes with `ids`, its node named by the
/// stand-in table.
fn bare_events_with(
    _app: &App,
    snapshot: &crate::snapshot::UiSnapshot,
    ids: &WidgetIds,
    request: &ActionRequest,
) -> Vec<CanvasEvent> {
    let (id, action, number) = asked(bare_id_of(request.target_node), request);
    actions::canvas_events(
        snapshot,
        ids,
        actions::CanvasRequest {
            id: &id,
            action,
            number,
        },
    )
}

/// The messages `request` becomes with `ids`, its node named by the
/// stand-in table.
fn bare_messages_with(
    _app: &App,
    snapshot: &crate::snapshot::UiSnapshot,
    ids: &WidgetIds,
    request: &ActionRequest,
) -> Vec<Message> {
    let (id, action, number) = asked(bare_id_of(request.target_node), request);
    actions::messages(
        snapshot,
        ids,
        actions::CanvasRequest {
            id: &id,
            action,
            number,
        },
    )
}

/// The canvas events a request becomes, with the app in `ui` as it is now.
fn events(ui: &crate::ui_test::Ui, request: &ActionRequest) -> Vec<CanvasEvent> {
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    events_with(ui, &snapshot, &ids, request)
}

/// The canvas events a request becomes, with `app` as it is now and the
/// stand-in table.
fn bare_events(app: &App, request: &ActionRequest) -> Vec<CanvasEvent> {
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    bare_events_with(app, &snapshot, &ids, request)
}

/// The canvas's nodes for `app` as it is now, numbered from the stand-in
/// table: what its builder gives (`canvas/access.rs`).
fn bare_tree(app: &mut App) -> TreeUpdate {
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    canvas_update(app, &snapshot, &ids)
}

/// The canvas's nodes as its element gives them for `snapshot` and `ids`,
/// numbered from the stand-in table (`App::canvas_test_update_with`).
fn canvas_update(app: &mut App, snapshot: &crate::snapshot::UiSnapshot, ids: &WidgetIds) -> TreeUpdate {
    TABLE.with(|table| app.canvas_test_update_with(snapshot, ids, &mut table.borrow_mut()))
}

/// A screen reader's `request` as the app hears it from the runtime, its
/// node named by the stand-in table, for a test with no runtime.
fn bare_action(request: ActionRequest) -> Message {
    let target = bare_id_of(request.target_node).expect("the stand-in table holds the node");
    Message::A11y(Event::Action { request, target })
}

/// A control's UI ID is the canvas, its module, its kind, and the name of
/// the parameter it is bound to, not its place in the panel.
#[test]
fn a_control_is_keyed_by_its_module_kind_and_name() {
    let (app, module, knob) = app_with_filter();
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let id = ids.get(module, knob).unwrap();
    assert_eq!(*id, tile_id(module).with("param").with("cutoff"));
    assert!(id.is_under(&canvas_id()));
    assert_eq!(ids.find(id), Some((module, knob)));
}

/// A widget that only shows a value has the kind `display`; a control on a
/// sub-patch tile has the kind `exposed`; a widget with no name has no ID.
#[test]
fn widget_kinds_and_missing_names() {
    let mut ids = WidgetIds::default();
    ids.add_tile(
        3,
        &tile_id(3),
        [
            (WidgetKey::Param, Some("gain".to_string())),
            (WidgetKey::Display("meter"), Some("out".to_string())),
            (WidgetKey::Param, None),
        ],
    );
    ids.add_tile(9, &tile_id(9), [(WidgetKey::Exposed, Some("Cutoff".to_string()))]);

    assert_eq!(ids.get(3, 0), Some(&tile_id(3).with("param").with("gain")));
    assert_eq!(
        ids.get(3, 1),
        Some(&tile_id(3).with("display").with("meter").with("out")),
        "a display names its kind"
    );
    assert_eq!(ids.get(3, 2), None);
    assert_eq!(ids.get(9, 0), Some(&tile_id(9).with("exposed").with("Cutoff")));
    assert_eq!(ids.get(3, 7), None, "no such widget");
    assert_eq!(ids.get(4, 0), None, "no such tile");
    assert_eq!(ids.find(&tile_id(3)), None, "a tile is not a widget");
}

/// On every tile of the patch that shows every panel widget, a widget's kind
/// word is `display` exactly when the panel's description says it is not a
/// control, whatever it is drawn as, and its ID agrees with the name the
/// control channel's `locate` takes for it (ui-layer.md, section 4, rule 1).
#[test]
fn kinds_come_from_the_panel_and_agree_with_locate() {
    use crate::targets::{self, Part};
    use kudelma_ui_core::IdKey;
    let patch = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/dev/test-widgets.ron");
    let app = App::new(crate::Args {
        patch: Some(patch),
        test_modules: true,
        ..crate::tests::app_args()
    });
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let graph = app.session.controller.graph();
    let hierarchy = &app.session.hierarchy;
    let name = |key: &IdKey| match key {
        IdKey::Name(name) => name.to_string(),
        IdKey::Number(number) => number.to_string(),
    };
    let (mut displays, mut counted, mut drawn) = (0, 0, std::collections::BTreeSet::new());
    for tile in &snapshot.tiles {
        for (index, widget) in tile.widgets.iter().enumerate() {
            let Some(id) = ids.get(tile.id, index) else { continue };
            drawn.insert(widget.kind);
            let control = crate::surface::is_control(graph, hierarchy, tile.id, index);
            // The kind and what follows it: a slot's part comes before them.
            let keys = &id.keys()[2..];
            // A face is a part of its own kind, `canvas/<tile>/face`, which
            // the face tests check (module-faces.md, Its accessibility
            // nodes).
            if keys[0] == IdKey::from("face") {
                continue;
            }
            assert_eq!(
                keys[0] == IdKey::from("display"),
                !control,
                "{} on tile {}: {id}",
                widget.kind,
                tile.id
            );
            if control {
                continue;
            }
            displays += 1;
            // `display/meter/out` in the ID; `11:out`, `11:display:out`, or
            // `11:display:level_history:out` for `locate`, as the kind is
            // needed: the kind and the name must match.
            let located = targets::name(graph, hierarchy, Part::Display(tile.id, index)).unwrap();
            let (word, bound) = (name(&keys[1]), name(&keys[2]));
            assert_eq!(word, widget.kind, "the ID's kind word is the drawn kind");
            assert!(keys.get(3).is_none(), "no counter on this patch: {id}");
            if located == format!("{}:display:{word}:{bound}", tile.id) {
                counted += 1;
            } else {
                assert!(
                    located == format!("{}:{bound}", tile.id) || located == format!("{}:display:{bound}", tile.id),
                    "{located} for {id}"
                );
            }
        }
    }
    assert!(displays > 0, "the patch has displays");
    // The kinds a list of drawn kinds once missed: a display that is not a
    // light, a readout, a meter, or a scope.
    for kind in ["level_history", "meter", "light"] {
        assert!(drawn.contains(kind), "the patch shows a {kind}: {drawn:?}");
    }
    assert!(
        counted > 0,
        "a tile shows the same value twice, as a meter and its history do, and the kind tells them apart"
    );
}

/// Two widgets that show the same value get different IDs: displays of
/// different kinds differ by their kind word, and later ones of the same
/// kind are counted from 2. A parameter and a display of the same name
/// differ by kind.
#[test]
fn widgets_bound_to_the_same_name_get_different_ids() {
    let mut ids = WidgetIds::default();
    ids.add_tile(
        11,
        &tile_id(11),
        [
            (WidgetKey::Display("meter"), Some("out".to_string())),
            (WidgetKey::Display("level_history"), Some("out".to_string())),
            (WidgetKey::Display("meter"), Some("out".to_string())),
            (WidgetKey::Param, Some("out".to_string())),
        ],
    );
    let meter = tile_id(11).with("display").with("meter").with("out");
    assert_eq!(ids.get(11, 0), Some(&meter));
    assert_eq!(
        ids.get(11, 1),
        Some(&tile_id(11).with("display").with("level_history").with("out")),
        "another kind needs no counter"
    );
    assert_eq!(ids.get(11, 2), Some(&meter.clone().with(2u32)));
    assert_eq!(ids.get(11, 3), Some(&tile_id(11).with("param").with("out")));
    assert_eq!(ids.find(&meter.with(2u32)), Some((11, 2)));
}

/// The tree names each tile, and gives a knob the slider role, a number for
/// its value, and the text the screen shows, with its unit, as its
/// description (ui-layer.md, section 7, rules 3 and 4).
#[test]
fn tree_shows_tiles_and_controls() {
    let (mut ui, module, knob) = ui_with_filter();
    let snapshot = ui.app().ui_snapshot();
    let update = tree(&mut ui);
    let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
    let shown = &tile.widgets[knob];

    let root = ui.node_of(&window_id());
    let tile_node = ui.node_of(&tile_id(module));
    assert_eq!(update.tree.as_ref().unwrap().root, root);
    assert_eq!(update.focus, root);
    assert_eq!(node(&update, root).role(), Role::Window);
    // The tiles are in the canvas's own group, "Patch canvas" (Brylie's
    // decision, 2026-11-28), which is the window's child.
    let canvas = ui.node_of(&canvas_id());
    assert!(node(&update, root).children().contains(&canvas));
    assert_eq!(node(&update, canvas).role(), Role::Group);
    assert_eq!(node(&update, canvas).label(), Some("Patch canvas"));
    assert!(node(&update, canvas).children().contains(&tile_node));
    // The family word follows the title, since the header's icon is
    // decorative (visual-system.md, Family icons).
    let named = format!("{}, {}", tile.title, tile.family.expect("a family"));
    assert_eq!(node(&update, tile_node).label(), Some(named.as_str()));

    let cutoff_node = widget_node(&mut ui, module, knob);
    assert!(node(&update, tile_node).children().contains(&cutoff_node));
    let cutoff = node(&update, cutoff_node);
    assert_eq!(cutoff.role(), Role::Slider);
    assert_eq!(cutoff.label(), Some(shown.label.as_str()));
    // The value is the parameter's own number, in its own range: a new module's
    // default, to the last bit, with no trip through the knob's position.
    let spec = ui
        .app()
        .control_target(module, crate::surface::WidgetIndex(knob), ControlPart::Main)
        .unwrap()
        .spec;
    assert_eq!(cutoff.numeric_value(), Some(f64::from(spec.default)));
    assert_eq!(cutoff.min_numeric_value(), Some(f64::from(spec.min)));
    assert_eq!(cutoff.max_numeric_value(), Some(f64::from(spec.max)));
    assert_eq!(cutoff.value(), None, "the value is a number, so it can be stepped");
    assert!(!shown.text.is_empty());
    assert_eq!(cutoff.description(), Some(shown.text.as_str()));
    assert!(cutoff.supports_action(Action::Increment));
    assert!(cutoff.supports_action(Action::Decrement));
    assert!(cutoff.supports_action(Action::SetValue));
    // The canvas is laid out, so the knob has bounds.
    assert!(cutoff.bounds().is_some());
}

/// A drive that reads in dB shows "+9 dB" at its default everywhere the
/// app shows it: on the knob, in the inspector, and to a screen reader
/// (shapers.md, Parameters).
#[test]
fn the_shaper_s_drive_reads_in_db_everywhere() {
    let mut app = crate::tests::app();
    let shaper = app.session.controller.add_module(&distort::shaper::SHAPER).unwrap();
    app.commit();
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(shaper.0)));
    let crate::inspector::Inspector::Module(rows) = app.inspector_model() else {
        panic!("the Wave Shaper's rows");
    };
    let row = rows.params.iter().find(|p| p.label == "Drive").unwrap();
    assert_eq!(row.value, "+9 dB");
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == shaper.0).unwrap();
    let knob = tile.widgets.iter().position(|w| w.label == "Drive").unwrap();
    assert_eq!(tile.widgets[knob].text, "+9 dB");
    let mut ui = crate::ui_test::Ui::with_app(app);
    let update = tree(&mut ui);
    let drive = node(&update, widget_node(&mut ui, shaper.0, knob));
    assert_eq!(drive.description(), Some("+9 dB"));
    assert_eq!(drive.numeric_value(), Some(0.25));
}

/// Drive's drive reads in dB with the span of the mode it holds,
/// everywhere the app shows it: in Fuzz, +48 dB at 1, 0.4 reads "+19 dB" on
/// the knob and "+19.2 dB" in the inspector's exact field, and typed
/// "+24 dB" sets 0.5, which a screen reader hears (shapers.md, Drive). Every path here formats the value from the
/// module's values: one that did not would stop this debug build.
#[test]
fn drive_s_drive_reads_in_its_mode_s_span_everywhere() {
    let mut app = crate::tests::app();
    let drive = app.session.controller.add_module(&distort::drive::DRIVE).unwrap();
    app.commit();
    let descriptor = app.session.controller.graph().node(drive).unwrap().descriptor;
    let (mode, index) = (
        param!(distort::drive::DRIVE, "mode").index(),
        param!(distort::drive::DRIVE, "drive").index(),
    );
    app.set_param(drive.0, mode, 5.0);
    let _ = app.send(Message::Inspector(crate::inspector::Message::SelectModule(drive.0)));
    let value = |app: &App| {
        let crate::inspector::Inspector::Module(rows) = app.inspector_model() else {
            panic!("Drive's rows");
        };
        rows.params.iter().find(|p| p.label == "Drive").unwrap().value.clone()
    };
    assert_eq!(value(&app), "+19.2 dB");
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == drive.0).unwrap();
    let knob = tile.widgets.iter().position(|w| w.label == "Drive").unwrap();
    assert_eq!(tile.widgets[knob].text, "+19 dB");

    let _ = app.send(Message::Inspector(crate::inspector::Message::ValueText {
        module: drive.0,
        index,
        text: "+24 dB".to_string(),
    }));
    let _ = app.send(Message::Inspector(crate::inspector::Message::ValueSubmit {
        module: drive.0,
        index,
    }));
    let set = app.session.controller.graph().node(drive).unwrap().params[index];
    assert!((set - 0.5).abs() < 1e-6, "{set}");
    assert_eq!(value(&app), "+24 dB");

    // Typed on the canvas knob, as `typed_target` reads it.
    app.set_param(drive.0, index, 0.0);
    let widget = descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.bind() == "drive")
        .unwrap();
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::TypedValue {
        module: drive.0,
        widget,
        text: "+24 dB".to_string(),
    }));
    let set = app.session.controller.graph().node(drive).unwrap().params[index];
    assert!((set - 0.5).abs() < 1e-6, "typed on the knob: {set}");

    let mut ui = crate::ui_test::Ui::with_app(app);
    let update = tree(&mut ui);
    let node = node(&update, widget_node(&mut ui, drive.0, knob));
    assert_eq!(node.description(), Some("+24 dB"));
    assert_eq!(node.numeric_value(), Some(0.5));
}

/// Every node in the tree has a different node ID, and every child a node
/// names is in the tree.
#[test]
fn node_ids_are_unique_and_children_exist() {
    let (mut app, _, _) = app_with_filter();
    let update = bare_tree(&mut app);
    let mut ids: Vec<u64> = update.nodes.iter().map(|(id, _)| id.0).collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count);
    for (_, parent) in &update.nodes {
        for child in parent.children() {
            assert!(ids.contains(&child.0));
        }
    }
}

/// The app with the patch that shows every panel widget kind.
fn app_with_every_widget() -> App {
    let patch = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/dev/test-widgets.ron");
    App::new(crate::Args {
        patch: Some(patch),
        test_modules: true,
        ..crate::tests::app_args()
    })
}

/// A number of whole steps is one spin button: named in full, though its
/// row draws no name, with its value and range, stepped by Increment and
/// Decrement, and with no nodes for its arrows (panel-widgets.md, Number).
#[test]
fn a_number_of_whole_steps_is_one_spin_button() {
    let patch = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches/polymeter.ron");
    let mut ui = crate::ui_test::Ui::with_app(App::new(crate::Args {
        patch: Some(patch),
        ..crate::tests::app_args()
    }));
    // The patch's Multi-Lane Sequencer.
    let module = 2;
    let widget = kudelma_modules::seq::LANES
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("steps1"))
        .unwrap();
    let update = tree(&mut ui);
    let found = node(&update, widget_node(&mut ui, module, widget));
    assert_eq!(found.role(), Role::SpinButton);
    assert_eq!(found.label(), Some("Steps 1"));
    assert_eq!(found.numeric_value(), Some(16.0));
    assert_eq!(
        (found.min_numeric_value(), found.max_numeric_value()),
        (Some(1.0), Some(64.0))
    );
    for action in [Action::Increment, Action::Decrement, Action::SetValue] {
        assert!(found.supports_action(action));
    }
    assert!(found.children().is_empty(), "the arrows have no nodes");
}

/// The first visible widget drawn as `kind` that has a node: its tile and
/// its panel index.
fn first_of(app: &App, kind: &str) -> (u32, usize) {
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    snapshot
        .tiles
        .iter()
        .find_map(|tile| {
            let index = tile
                .widgets
                .iter()
                .enumerate()
                .position(|(i, w)| w.kind == kind && !w.hidden && ids.get(tile.id, i).is_some())?;
            Some((tile.id, index))
        })
        .unwrap_or_else(|| panic!("the patch shows a {kind}"))
}

/// The node ID of one piece of a widget.
fn piece_node(app: &mut App, module: u32, widget: usize, piece: tree::Piece) -> NodeId {
    let id = piece_ui_id(app, module, widget, piece);
    node_of(app, &id)
}

/// The UI ID of a piece of a panel widget.
fn piece_ui_id(app: &App, module: u32, widget: usize, piece: tree::Piece) -> UiId {
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    tree::piece_id(
        ids.get(module, widget).unwrap(),
        &ids.detail(module, widget).unwrap().kind,
        piece,
    )
}

/// Every kind of widget a tile draws has the role the specification's
/// table gives it, a name, and a value or state. A control can be operated,
/// and a control that holds a number says its unit in the description
/// (ui-layer.md, section 7, rule 2).
#[test]
fn every_widget_kind_has_its_role_a_name_and_a_value() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    let update = tree(&mut ui);
    let roles = [
        ("knob", Role::Slider),
        ("fader", Role::Slider),
        ("number", Role::SpinButton),
        ("toggle", Role::Switch),
        ("button", Role::Button),
        ("select", Role::ComboBox),
        ("xy_pad", Role::Group),
        ("range", Role::Group),
        ("meter", Role::Meter),
        ("light", Role::Image),
        ("readout", Role::Label),
        ("scope", Role::Image),
    ];
    for (kind, role) in roles {
        let (module, index) = first_of(ui.app(), kind);
        let found = node(&update, widget_node(&mut ui, module, index));
        assert_eq!(found.role(), role, "{kind}");
        // A label's text is its value, name and all, and it has no label.
        if kind != "readout" {
            assert!(found.label().is_some_and(|name| !name.is_empty()), "{kind} has a name");
        }
        match kind {
            "knob" | "fader" | "number" => {
                assert!(found.numeric_value().is_some(), "{kind}");
                assert!(found.min_numeric_value() < found.max_numeric_value(), "{kind}");
                assert!(found.description().is_some_and(|text| !text.is_empty()), "{kind}");
                for action in [Action::Increment, Action::Decrement, Action::SetValue] {
                    assert!(found.supports_action(action), "{kind}");
                }
            }
            "toggle" => {
                assert!(found.toggled().is_some());
                assert!(found.supports_action(Action::Click));
            }
            "button" => assert!(found.supports_action(Action::Click)),
            "select" => {
                assert!(found.value().is_some_and(|option| !option.is_empty()));
                assert!(found.supports_action(Action::Increment));
                assert!(found.supports_action(Action::Decrement));
                assert!(found.supports_action(Action::Expand));
                assert_eq!(found.is_expanded(), Some(false), "its list is closed");
                assert!(found.children().is_empty(), "a closed list gives no options");
            }
            "xy_pad" | "range" => {
                let values = found.children();
                assert_eq!(values.len(), 2, "{kind}: one slider per value");
                for value in values {
                    let value = node(&update, *value);
                    assert_eq!(value.role(), Role::Slider, "{kind}");
                    assert!(value.label().is_some_and(|name| !name.is_empty()), "{kind}");
                    assert!(value.numeric_value().is_some(), "{kind}");
                    assert!(value.description().is_some_and(|text| !text.is_empty()), "{kind}");
                    assert!(value.supports_action(Action::Increment), "{kind}");
                }
            }
            // At rest its text is "below −60 dB": words, so no number.
            "meter" => {
                assert_eq!(found.numeric_value(), None);
                assert!(found.description().is_some_and(|text| text.contains("below")));
            }
            "readout" => {
                let snapshot = ui.app().ui_snapshot();
                let shown = &snapshot.tiles.iter().find(|t| t.id == module).unwrap().widgets[index];
                let said = found.value().expect("a readout says its reading");
                assert!(said.ends_with(shown.text.as_str()), "{said}");
                assert!(said.len() > shown.text.len() + 2, "{said} names what it reads");
                assert_eq!(found.label(), None);
            }
            "light" => assert!(found.description().is_some_and(|text| !text.is_empty())),
            _ => {}
        }
    }
}

/// A widget the app says nothing of is a plain label with its text. One
/// with a kind but no parameter is a slider over the control's travel,
/// from 0 to 1, and still takes a value and a step.
#[test]
fn a_widget_without_a_detail_or_a_parameter() {
    let (mut app, module, knob) = app_with_filter();
    let snapshot = app.ui_snapshot();
    let count = snapshot.tiles.iter().find(|t| t.id == module).unwrap().widgets.len();
    let named = |ids: &mut WidgetIds| {
        ids.add_tile(
            module,
            &tile_id(module),
            (0..count).map(|i| (WidgetKey::Param, (i == knob).then(|| "cutoff".to_string()))),
        );
    };
    let mut bare = WidgetIds::default();
    named(&mut bare);
    let id = bare.get(module, knob).unwrap().clone();
    let update = canvas_update(&mut app, &snapshot, &bare);
    let target = node_of(&mut app, &id);
    let found = node(&update, target);
    // A label is read by its text, which says its caption and what it
    // shows, as a readout's does (section 7, rule 17).
    assert_eq!(found.role(), Role::Label);
    assert!(
        found.value().is_some_and(|text| text.contains(':')),
        "{:?}",
        found.value()
    );
    assert_eq!(found.label(), None);
    let up = request(Action::Increment, target, None);
    assert!(bare_events_with(&app, &snapshot, &bare, &up).is_empty());

    let mut travel = WidgetIds::default();
    named(&mut travel);
    let kind = kudelma_canvas::WidgetViewKind::Knob { steps: 0 };
    travel.set_detail(
        module,
        knob,
        tree::Detail {
            kind: kind.clone(),
            name: "Cutoff".into(),
            main: None,
            second: None,
            values: [None, None],
            reading: None,
            limit: None,
            resets_clip: false,
            grid: None,
            curve: None,
            about: None,
            keys: None,
            crossings: None,
        },
    );
    assert_eq!(tree::piece_id(&id, &kind, tree::Piece::Whole), id);
    let update = canvas_update(&mut app, &snapshot, &travel);
    let found = node(&update, target);
    assert_eq!(found.role(), Role::Slider);
    assert_eq!(found.min_numeric_value(), Some(0.0));
    assert_eq!(found.max_numeric_value(), Some(1.0));
    let set = request(Action::SetValue, target, Some(ActionData::NumericValue(3.0)));
    assert_eq!(
        bare_events_with(&app, &snapshot, &travel, &set),
        vec![CanvasEvent::SetControl {
            module,
            widget: knob,
            position: 1.0,
            part: ControlPart::Main,
        }]
    );
}

/// A scope is an image that says its trace's lowest and highest points in
/// words, once it has a trace.
#[test]
fn a_scope_says_its_trace_in_words() {
    let mut app = app_with_every_widget();
    let (module, index) = first_of(&app, "scope");
    let mut snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let scope = &mut snapshot.tiles.iter_mut().find(|t| t.id == module).unwrap().widgets[index];
    scope.trace = Some(crate::snapshot::TraceShown {
        invalid: false,
        points: 100,
        low: -0.5,
        high: 0.25,
        level: 0.5,
    });
    let update = canvas_update(&mut app, &snapshot, &ids);
    let found = node(&update, bare_widget_node(&app, module, index));
    assert_eq!(found.role(), Role::Image);
    assert_eq!(found.description(), Some("Lowest -0.50, highest 0.25"));
}

/// A slider on a linear parameter declares the step an arrow key takes, in
/// the parameter's own units. One on a logarithmic parameter declares none:
/// an arrow key moves it by a different amount at each place.
#[test]
fn a_step_is_declared_only_where_it_is_one_number() {
    let (mut ui, module, knob) = ui_with_filter();
    let update = tree(&mut ui);
    let spec =
        |ui: &crate::ui_test::Ui, widget| ui.app().control_target(module, widget, ControlPart::Main).unwrap().spec;
    assert_eq!(
        spec(&ui, crate::surface::WidgetIndex(knob)).options.mapping,
        kudelma_core::ParamMapping::Logarithmic
    );
    assert_eq!(
        node(&update, widget_node(&mut ui, module, knob)).numeric_value_step(),
        None
    );
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
    let linear = (0..tile.widgets.len())
        .find(|i| {
            tile.widgets[*i].kind == "knob"
                && ui
                    .app()
                    .control_target(module, crate::surface::WidgetIndex(*i), ControlPart::Main)
                    .is_some_and(|t| {
                        t.spec.options.mapping == kudelma_core::ParamMapping::Linear && !t.spec.options.integer
                    })
        })
        .expect("the filter has a linear knob");
    let s = spec(&ui, crate::surface::WidgetIndex(linear));
    let step = node(&update, widget_node(&mut ui, module, linear))
        .numeric_value_step()
        .unwrap();
    assert!((step - f64::from(0.01 * (s.max - s.min))).abs() < 1e-6);
}

/// A hidden widget is not in the tree, and its tile does not name it.
#[test]
fn hidden_widgets_are_left_out() {
    let (mut app, module, knob) = app_with_filter();
    let mut snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    snapshot.tiles.iter_mut().find(|t| t.id == module).unwrap().widgets[knob].hidden = true;
    let update = canvas_update(&mut app, &snapshot, &ids);
    assert!(
        update
            .nodes
            .iter()
            .all(|(_, n)| n.label() != Some("Cutoff") || n.role() != Role::Slider)
    );
}

/// Gate Shaper's times (p2-modules.md, Gate shaper): a knob that its mode does
/// not use is no node and no focus stop, and the shown ones have their whole
/// names, not the short captions of the tile. When a mode changes from
/// elsewhere while a knob it hides has the focus, the focus goes to the closest
/// control that shows, and the later one of two as close (panels.md, Hidden
/// focus).
#[test]
fn gate_shapers_hidden_times_are_not_reached() {
    let mut app = crate::tests::app();
    let shaper = app.session.controller.add_module(&gate::SHAPER).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.a11y_update();
    let index = |bind: &str| {
        gate::SHAPER
            .panel
            .widgets
            .iter()
            .position(|w| w.bind() == bind)
            .unwrap()
    };
    // The controls a screen reader can focus on the tile, in order.
    let stops = |ui: &mut crate::ui_test::Ui| -> Vec<String> {
        let tree = ui.a11y_tree();
        let tile = tree.node_by_id(&tile_id(shaper.0));
        let names = ["Length", "Delay", "Note length", "Note delay", "Length percent"];
        let inside: Vec<_> = tile.children();
        inside
            .iter()
            .filter(|node| node.role() == Role::Slider && node.offers(Action::Focus))
            .filter_map(|node| node.name())
            .filter(|name| names.contains(name))
            .map(str::to_string)
            .collect()
    };
    let focused = |ui: &mut crate::ui_test::Ui| ui.a11y_tree().focused().name().map(str::to_string);
    // Picks a choice of a mode. A whole number's position is its value.
    let pick = |ui: &mut crate::ui_test::Ui, mode: &str, position: f32| {
        ui.send(Message::Canvas(CanvasEvent::SetControl {
            module: shaper.0,
            widget: index(mode),
            part: ControlPart::Main,
            position,
        }));
        let _ = ui.redraw();
    };
    const SECONDS: f32 = 0.0;
    const NOTES: f32 = 1.0;
    const FROM_INPUT: f32 = 2.0;
    const PERCENT: f32 = 3.0;
    let focus = |ui: &mut crate::ui_test::Ui, bind: &str| {
        let node = widget_node(ui, shaper.0, index(bind));
        let _ = reader(ui, request(Action::Focus, node, None));
    };
    assert_eq!(stops(&mut ui), ["Length", "Delay"]);
    focus(&mut ui, "delay");
    assert_eq!(focused(&mut ui).as_deref(), Some("Delay"));

    pick(&mut ui, "delay_mode", NOTES);
    assert_eq!(stops(&mut ui), ["Length", "Note delay"]);
    assert_eq!(focused(&mut ui).as_deref(), Some("Note delay"), "the closest to Delay");

    pick(&mut ui, "length_mode", NOTES);
    assert_eq!(stops(&mut ui), ["Note length", "Note delay"]);
    assert_eq!(
        focused(&mut ui).as_deref(),
        Some("Note delay"),
        "its own mode is the same"
    );
    let _ = ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&mut ui).as_deref(), Some("Note length"));

    pick(&mut ui, "length_mode", FROM_INPUT);
    assert_eq!(stops(&mut ui), ["Note delay"], "the input sets the length");
    assert_eq!(
        focused(&mut ui).as_deref(),
        Some("Note delay"),
        "the closest to Note length"
    );

    pick(&mut ui, "length_mode", PERCENT);
    assert_eq!(stops(&mut ui), ["Length percent", "Note delay"]);

    pick(&mut ui, "length_mode", SECONDS);
    pick(&mut ui, "delay_mode", SECONDS);
    assert_eq!(stops(&mut ui), ["Length", "Delay"]);
    assert_eq!(focused(&mut ui).as_deref(), Some("Delay"), "the closest to Note delay");
}

/// A control with a short caption is named by its whole label when that has the
/// caption in it, and by the caption when it does not (ui-layer.md, section 7,
/// rule 18; WCAG 2.2, 2.5.3 Label in Name). A control with no caption is named
/// by its label.
#[test]
fn a_short_caption_is_not_a_controls_whole_name() {
    assert_eq!(whole_name("Thresh".into(), "Threshold"), "Threshold");
    assert_eq!(whole_name("Length".into(), "Note length"), "Note length");
    assert_eq!(whole_name("Gate".into(), "On"), "Gate", "not in the label");
    assert_eq!(whole_name(String::new(), "Mute 1"), "", "no caption at all");

    let mut app = crate::tests::app();
    app.session.controller.add_module(&mix::MIXER).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let names = ui.a11y_tree().names();
    let faders: Vec<_> = names.iter().filter(|name| name.starts_with("Level ")).collect();
    assert_eq!(faders, ["Level 1", "Level 2", "Level 3", "Level 4"]);
    // A mute has no caption, so its parameter's label names it, not its ID.
    let mutes: Vec<_> = names.iter().filter(|name| name.starts_with("Mute ")).collect();
    assert_eq!(mutes, ["Mute 1", "Mute 2", "Mute 3", "Mute 4"]);
    assert!(!names.iter().any(|name| name.starts_with("mute")), "{names:?}");
    assert!(!names.iter().any(|name| name == "M"), "never its letter: {names:?}");
    // A mute is a toggle button, a button with a pressed state, never a
    // switch (APG, Button pattern, toggle button; ADR-0093).
    let tree = ui.a11y_tree();
    let mute = tree.node("Mute 1");
    assert_eq!(mute.role(), accesskit::Role::Button);
    assert_eq!(mute.toggled(), Some(accesskit::Toggled::False));
}

/// The Stereo Mixer's pan knobs, captioned "Pan", and its mutes, with no
/// caption, are each named with their strip: "Pan 1" to "Pan 4" and "Mute 1"
/// to "Mute 4", so a screen reader says which strip a control is on.
#[test]
fn the_stereo_mixers_pans_and_mutes_name_their_strip() {
    let mut app = crate::tests::app();
    app.session.controller.add_module(&mix::STEREO_MIXER).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let names = ui.a11y_tree().names();
    let named = |word: &str| -> Vec<String> {
        names
            .iter()
            .filter(|name| name.starts_with(word))
            .map(|name| name.to_string())
            .collect()
    };
    assert_eq!(named("Pan "), ["Pan 1", "Pan 2", "Pan 3", "Pan 4"]);
    assert_eq!(named("Mute "), ["Mute 1", "Mute 2", "Mute 3", "Mute 4"]);
}

/// A widget with no name has no UI ID, so it gets no node, and the other
/// widgets of its tile keep theirs.
#[test]
fn a_widget_with_no_name_is_left_out() {
    let (mut app, module, knob) = app_with_filter();
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
    let named = app.a11y_widget_ids(&snapshot);
    // The same IDs, but with this tile's knob given no name.
    let mut ids = named.clone();
    ids.add_tile(
        module,
        &tile_id(module),
        (0..tile.widgets.len()).map(|index| (WidgetKey::Param, (index != knob).then(|| format!("w{index}")))),
    );
    let all = canvas_update(&mut app, &snapshot, &named);
    let without = canvas_update(&mut app, &snapshot, &ids);
    assert_eq!(without.nodes.len() + 1, all.nodes.len());
    assert!(
        without
            .nodes
            .iter()
            .all(|(_, n)| n.role() != Role::Slider || n.label() != Some(tile.widgets[knob].label.as_str()))
    );
}

/// Bounds are in the window and in physical pixels: at scale factor 2 they
/// are twice the logical layout (ui-layer.md, section 7, rule 8).
#[test]
fn bounds_are_in_physical_pixels() {
    let (mut ui, module, knob) = ui_with_filter();
    let view = ui.canvas();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
    let world = tile.widgets[knob].bounds.expect("the knob is drawn");
    let top_left = view.to_window(Point::new(world.x, world.y));
    let bottom_right = view.to_window(Point::new(world.x + world.width, world.y + world.height));

    let once = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let logical = node(&once, cutoff).bounds().unwrap();
    assert!((logical.x0 - f64::from(top_left.x)).abs() < 1e-3);
    assert!((logical.y0 - f64::from(top_left.y)).abs() < 1e-3);
    assert!((logical.x1 - f64::from(bottom_right.x)).abs() < 1e-3);
    assert!((logical.y1 - f64::from(bottom_right.y)).abs() < 1e-3);
    assert!(logical.x1 > logical.x0 && logical.y1 > logical.y0);

    // The window moves to a display at twice the scale: the canvas keeps
    // its place in logical pixels, and the tree says twice as many.
    let _ = ui.window_event(kudelma_ui::WindowEvent::ScaleChanged(2.0));
    assert_eq!(ui.canvas().bounds, view.bounds, "the canvas stays where it is");
    let twice = tree(&mut ui);
    let physical = node(&twice, cutoff).bounds().unwrap();
    assert!((physical.x0 - logical.x0 * 2.0).abs() < 1e-3);
    assert!((physical.y0 - logical.y0 * 2.0).abs() < 1e-3);
    assert!((physical.x1 - logical.x1 * 2.0).abs() < 1e-3);
    assert!((physical.y1 - logical.y1 * 2.0).abs() < 1e-3);
    let tile_node = ui.node_of(&tile_id(module));
    assert!(node(&twice, tile_node).bounds().is_some(), "the tile has bounds too");
}

/// A node keeps its ID from one build to the next, and a control keeps it
/// while another module is added.
#[test]
fn node_ids_are_stable_across_builds() {
    let (mut ui, module, knob) = ui_with_filter();
    let root = ui.node_of(&window_id());
    let cutoff = widget_node(&mut ui, module, knob);

    ui.app_mut().session.controller.add_module(&filter::SVF).unwrap();
    ui.app_mut().commit();
    let update = tree(&mut ui);

    assert_eq!(update.tree.as_ref().map(|info| info.root), Some(root));
    assert_eq!(widget_node(&mut ui, module, knob), cutoff);
    assert!(update.nodes.iter().any(|(id, _)| *id == cutoff));
}

/// When a module is removed, the table drops its tile and controls, and an
/// action on one of their old node IDs does nothing.
#[test]
fn a_removed_module_leaves_the_table() {
    let (mut ui, module, knob) = ui_with_filter();
    let cutoff = widget_node(&mut ui, module, knob);
    let before = position(ui.app(), module, knob);

    ui.app_mut()
        .session
        .controller
        .remove_module(kudelma_core::ModuleId(module))
        .unwrap();
    ui.app_mut().commit();
    let update = tree(&mut ui);

    assert_eq!(ui.ui_id_of(cutoff), None, "the table forgot the knob");
    assert!(update.nodes.iter().all(|(id, _)| *id != cutoff));
    let log = reader(&mut ui, request(Action::Increment, cutoff, None));
    assert!(
        !log.iter().any(|message| matches!(message, Message::Canvas(_))),
        "{log:?}"
    );
    let _ = before;
}

/// When the patch is replaced, its tiles get new node IDs even where a
/// module ID repeats, and the window keeps its own.
#[test]
fn a_replaced_patch_gets_new_node_ids() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let before = tree(&mut ui);
    let root = ui.node_of(&window_id());
    let canvas = ui.node_of(&canvas_id());
    let tile = ui.node_of(&tile_id(4));
    let cutoff = ui.node_of(&tile_id(4).with("param").with("cutoff"));
    assert!(
        before.nodes.iter().any(|(id, _)| *id == tile),
        "the tile is in the tree"
    );

    // The same patch opened again: every tile is a new element, though its
    // module ID and keys repeat (section 4, rule 4).
    assert!(ui.app_mut().open_path(&crate::ui_test::example_copy("subtractive.ron")));
    let after = tree(&mut ui);

    assert_eq!(ui.node_of(&window_id()), root);
    assert_eq!(ui.node_of(&canvas_id()), canvas, "the canvas stays, with its ID");
    let new_tile = ui.node_of(&tile_id(4));
    assert_ne!(new_tile, tile);
    assert!(
        after.nodes.iter().any(|(id, _)| *id == new_tile),
        "the new tile is in the tree"
    );
    assert_eq!(ui.ui_id_of(cutoff), None, "the old ID names nothing now");
    assert_eq!(ui.ui_id_of(tile), None);
}

/// Opening another patch through the app drops the old tiles' node IDs,
/// and leaves the window's ID and the listening screen reader alone.
#[test]
fn replacing_the_patch_through_the_app_drops_tile_ids() {
    let (mut ui, module, _) = ui_with_filter();
    ui.reader_starts();
    let root = ui.node_of(&window_id());
    let tile = ui.node_of(&tile_id(module));

    assert!(ui.app_mut().replace(crate::Source::Empty));
    let _ = tree(&mut ui);

    assert!(ui.app().a11y.active, "the screen reader still listens");
    assert!(ui.runtime().reader_active());
    assert_eq!(ui.ui_id_of(tile), None);
    assert_eq!(ui.ui_id_of(root), Some(window_id()));
}

/// Increment turns the knob one step, through the canvas, and Undo can
/// take it back at once.
#[test]
fn increment_turns_the_knob_and_can_be_undone() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let before = position(ui.app(), module, knob);

    let _ = reader(&mut ui, request(Action::Increment, cutoff, None));

    let after = position(ui.app(), module, knob);
    assert!((after - (before + 0.01).min(1.0)).abs() < 1e-4, "{before} -> {after}");
    // The turn is in an open group, and Undo closes the group and takes it.
    assert_eq!(ui.app().undo_hint().unwrap(), "Undo: the screen reader edit");

    let _ = reader(&mut ui, request(Action::Decrement, cutoff, None));
    assert!((position(ui.app(), module, knob) - before).abs() < 1e-4);
}

/// A SetValue gives only its change, since the app groups it with the
/// ones that follow. A Click is one step of its own: its change, then the
/// release that ends the step.
#[test]
fn a_set_is_a_change_and_a_click_is_a_change_and_a_release() {
    let (app, module, knob) = app_with_filter();
    let cutoff = bare_widget_node(&app, module, knob);
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let messages = bare_messages_with(
        &app,
        &snapshot,
        &ids,
        &request(Action::SetValue, cutoff, Some(ActionData::NumericValue(500.0))),
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Canvas(CanvasEvent::SetValue { .. })]
    ));
    let none = bare_messages_with(&app, &snapshot, &ids, &request(Action::Click, cutoff, None));
    assert!(none.is_empty(), "a knob cannot be clicked");

    let app = app_with_every_widget();
    let (module, toggle) = first_of(&app, "toggle");
    let target = bare_widget_node(&app, module, toggle);
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let messages = bare_messages_with(&app, &snapshot, &ids, &request(Action::Click, target, None));
    assert!(matches!(
        messages.as_slice(),
        [Message::Canvas(CanvasEvent::SetControl { .. }), Message::SliderReleased]
    ));
}

/// Screen reader SetValues on one control, each within 500 ms of the last,
/// make one undo step, and Undo is enabled while the group is open
/// (ui-layer.md, section 7, rule 6).
#[test]
fn quick_sets_on_one_control_are_one_undo_step() {
    use std::time::Duration;
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let before = position(ui.app(), module, knob);
    let steps = ui.app().session.edits.history.len();
    let t = ui.now();
    for (i, hz) in [200.0, 400.0, 800.0].into_iter().enumerate() {
        let set = request(Action::SetValue, cutoff, Some(ActionData::NumericValue(hz)));
        act_at(&mut ui, set, t + Duration::from_millis(300 * i as u64));
        assert!(ui.app().undo_hint().is_ok(), "Undo is enabled while the group is open");
    }
    assert_eq!(ui.app().session.edits.history.len(), steps, "the group is still open");
    assert_eq!(ui.app().undo_hint().unwrap(), "Undo: the screen reader edit");

    // Undo closes the group first, then takes it back as one step.
    ui.send(Message::Undo);
    assert!((position(ui.app(), module, knob) - before).abs() < 1e-6);
    assert_eq!(ui.app().session.edits.reader_group(), crate::edits::ReaderGroup::Closed);
}

/// The group ends at its deadline, on an action on another control, on a
/// Click, and on a key press, and each end is one undo step.
#[test]
fn a_screen_reader_group_ends_as_the_rule_says() {
    use crate::edits::ReaderGroup;
    use std::time::Duration;
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let other_knob = {
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
        (0..tile.widgets.len())
            .find(|i| *i != knob && tile.widgets[*i].kind == "knob")
            .expect("the filter has a second knob")
    };
    let other = widget_node(&mut ui, module, other_knob);
    let t = ui.now();
    let ms = Duration::from_millis;
    let up = |node| request(Action::Increment, node, None);
    let steps = |ui: &crate::ui_test::Ui| ui.app().session.edits.history.len();
    let start = steps(&ui);

    // The deadline: the canvas wakes once and reports it.
    act_at(&mut ui, up(cutoff), t);
    ui.send(Message::Canvas(CanvasEvent::EditGroupDue { at: t + ms(499) }));
    assert_ne!(
        ui.app().session.edits.reader_group(),
        ReaderGroup::Closed,
        "not yet due"
    );
    ui.send(Message::Canvas(CanvasEvent::EditGroupDue { at: t + ms(500) }));
    assert_eq!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
    assert_eq!(steps(&ui), start + 1);

    // Another control: the first group ends, and a new one opens.
    act_at(&mut ui, up(cutoff), t + ms(1000));
    act_at(&mut ui, up(other), t + ms(1100));
    assert_eq!(steps(&ui), start + 2);
    assert_ne!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);

    // A late action on the same control is a new group too.
    act_at(&mut ui, up(other), t + ms(1700));
    assert_eq!(steps(&ui), start + 3);

    // A key press or a pointer press on the canvas ends it.
    ui.send(Message::Canvas(CanvasEvent::EditGroupEnd));
    assert_eq!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
    assert_eq!(steps(&ui), start + 4);

    // An arrow key press does too, before its own group opens.
    act_at(&mut ui, up(cutoff), t + ms(3000));
    ui.send(Message::Canvas(CanvasEvent::ArrowPressed { at: t + ms(3100) }));
    assert_eq!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
    assert_eq!(steps(&ui), start + 5);
}

/// While a screen reader's group is open, the canvas is shown a released
/// arrow group with the same deadline, so it wakes once then. With no
/// group open it is shown none, so nothing wakes at rest.
#[test]
fn the_canvas_wakes_once_for_an_open_group() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    assert_eq!(ui.app().session.edits.reader_group().due(), None);
    let cutoff = widget_node(&mut ui, module, knob);
    let t = ui.now();
    act_at(&mut ui, request(Action::Increment, cutoff, None), t);
    assert_eq!(
        ui.app().session.edits.reader_group().due(),
        Some(t + crate::edits::ARROW_GROUP)
    );
}

/// SetValue takes a number in the parameter's own range and sets it as it is,
/// kept within the range.
#[test]
fn set_value_is_in_the_parameters_range_and_clamped() {
    let (app, module, knob) = app_with_filter();
    let cutoff = bare_widget_node(&app, module, knob);
    let spec = app
        .control_target(module, crate::surface::WidgetIndex(knob), ControlPart::Main)
        .unwrap()
        .spec;
    let set = |app: &App, value| bare_events(app, &request(Action::SetValue, cutoff, Some(value)));
    let at = |events: Vec<CanvasEvent>| match events.as_slice() {
        [
            CanvasEvent::SetValue {
                module: m,
                widget,
                value,
                part: ControlPart::Main,
            },
        ] if *m == module && *widget == knob => *value,
        other => panic!("expected one set, got {other:?}"),
    };
    assert_eq!(at(set(&app, ActionData::NumericValue(1_234.5))), 1_234.5);
    assert_eq!(
        at(set(&app, ActionData::NumericValue(f64::from(spec.max) * 4.0))),
        spec.max
    );
    assert_eq!(at(set(&app, ActionData::NumericValue(f64::INFINITY))), spec.max);
    assert_eq!(at(set(&app, ActionData::NumericValue(f64::NEG_INFINITY))), spec.min);
    assert_eq!(at(set(&app, ActionData::NumericValue(-2.0))), spec.min);
    assert!(
        set(&app, ActionData::Value("loud".into())).is_empty(),
        "a knob takes a number"
    );
    assert!(
        set(&app, ActionData::NumericValue(f64::NAN)).is_empty(),
        "NaN is not a value"
    );
}

/// The values a player is likely to set. Several do not come back from their
/// place on a logarithmic control to the last bit.
const EXACT_HZ: [f32; 10] = [
    50.0,
    100.0,
    440.0,
    500.0,
    800.0,
    1_000.0,
    2_000.0,
    5_000.0,
    8_000.0,
    12_000.0,
];

/// A screen reader's SetValue keeps the number it sent, to the last bit, on a
/// tile's knob. It is told the same number back, and undo and redo keep it.
#[test]
fn set_value_on_a_tile_keeps_the_exact_number() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let index = ui
        .app()
        .control_target(module, crate::surface::WidgetIndex(knob), ControlPart::Main)
        .unwrap()
        .index;
    let stored = |ui: &crate::ui_test::Ui| {
        let graph = ui.app().session.controller.graph();
        graph.node(kudelma_core::ModuleId(module)).unwrap().params[index]
    };
    for hz in EXACT_HZ {
        let set = request(Action::SetValue, cutoff, Some(ActionData::NumericValue(f64::from(hz))));
        let now = ui.now();
        act_at(&mut ui, set, now);
        assert_eq!(stored(&ui), hz);
        let update = tree(&mut ui);
        assert_eq!(node(&update, cutoff).numeric_value(), Some(f64::from(hz)), "told {hz}");
        ui.send(Message::Undo);
        ui.send(Message::Redo);
        assert_eq!(stored(&ui), hz, "after undo and redo");
    }
}

/// One module in the harness, its tile's control `label`, and the node of it.
fn ui_with_control(
    kind: &'static kudelma_core::ModuleDescriptor,
    label: &str,
) -> (crate::ui_test::Ui, u32, usize, NodeId) {
    let mut app = crate::tests::app();
    let module = app.session.controller.add_module(kind).unwrap().0;
    app.commit();
    let widget = app
        .ui_snapshot()
        .tiles
        .iter()
        .find(|tile| tile.id == module)
        .and_then(|tile| tile.widgets.iter().position(|w| w.label == label))
        .expect("the control");
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = tree(&mut ui);
    let id = widget_node(&mut ui, module, widget);
    (ui, module, widget, id)
}

/// A value too long for its knob is cut on the tile only: the Clock's Rate
/// node says the whole name, so a triplet is never heard as a dotted rate
/// (ui-layer.md, section 7, rules 3 and 4).
#[test]
fn a_value_cut_on_the_tile_is_whole_for_a_screen_reader() {
    let (mut ui, _, _, rate) = ui_with_control(&clock::CLOCK, "Note");
    let names = clock::CLOCK.params[0].options.choices;
    let triplet = names.iter().position(|name| *name == "1/32 triplet").unwrap();
    let set = request(Action::SetValue, rate, Some(ActionData::NumericValue(triplet as f64)));
    let now = ui.now();
    act_at(&mut ui, set, now);
    let update = tree(&mut ui);
    let node = node(&update, rate);
    assert_eq!(node.label(), Some("Note length"), "the full label, not the caption");
    assert_eq!(node.description(), Some("1/32 triplet"));
    assert_eq!(node.numeric_value(), Some(triplet as f64));
}

/// A level's node has the tile's own text and the number in that text, so
/// the words and the number agree (ui-layer.md, section 7, rules 1, 3, and
/// 4). The stored value keeps the number a screen reader sent, and the value
/// field shows it exactly (rule 5; control-ranges.md, Showing the value).
#[test]
fn a_level_is_spoken_as_its_tile_shows_it() {
    // The first of the three "Gain" captions is the low band's.
    let (mut ui, module, widget, gain) = ui_with_control(&eq::EQ, "Gain");
    let set = request(Action::SetValue, gain, Some(ActionData::NumericValue(-0.938)));
    let now = ui.now();
    act_at(&mut ui, set, now);
    let update = tree(&mut ui);
    let node = node(&update, gain);
    assert_eq!(node.description(), Some("−0.9 dB"));
    assert_eq!(node.numeric_value(), Some(-0.9));
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == module).unwrap();
    assert_eq!(tile.widgets[widget].text, "−0.9 dB", "the same words");
    let target = ui
        .app()
        .control_target(module, crate::surface::WidgetIndex(widget), ControlPart::Main)
        .unwrap();
    let graph = ui.app().session.controller.graph();
    let stored = graph.node(kudelma_core::ModuleId(module)).unwrap().params[target.index];
    assert_eq!(stored, -0.938);
    assert_eq!(crate::param::format_exact(&target.spec, stored), "\u{2212}0.938 dB");
}

/// SetValue at the ends of a range, at the default, and on each side of a whole
/// number gives exactly that, on every one-number control of a tile: linear,
/// logarithmic, and stepped.
#[test]
fn set_value_is_exact_at_the_ends_and_on_whole_numbers() {
    let mut app = app_with_every_widget();
    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let (mut logarithmic, mut whole) = (0, 0);
    let tiles = app.ui_snapshot().tiles;
    for tile in &tiles {
        for (index, widget) in tile.widgets.iter().enumerate() {
            if widget.hidden || !["knob", "fader", "number"].contains(&widget.kind) {
                continue;
            }
            let Some(target) = app.control_target(tile.id, crate::surface::WidgetIndex(index), ControlPart::Main)
            else {
                continue;
            };
            let spec = target.spec;
            let node = bare_widget_node(&app, tile.id, index);
            let mut values = vec![(spec.min, spec.min), (spec.max, spec.max), (spec.default, spec.default)];
            if spec.options.integer {
                whole += 1;
                let next = (spec.min + 1.0).min(spec.max);
                values.extend([(next, next), (next + 0.2, next), (next - 0.2, next)]);
            }
            logarithmic += usize::from(spec.options.mapping == kudelma_core::ParamMapping::Logarithmic);
            for (sent, expected) in values {
                let set = request(Action::SetValue, node, Some(ActionData::NumericValue(f64::from(sent))));
                for event in bare_events(&app, &set) {
                    let _ = app.send(Message::Canvas(event));
                }
                let graph = app.session.controller.graph();
                let stored = graph.node(target.module).unwrap().params[target.index];
                let name = format!("tile {} {}", tile.id, widget.label);
                assert_eq!(stored, spec.clamp(expected), "{name}: sent {sent}");
            }
        }
    }
    assert!(tiles.iter().any(|t| t.id == filter.0), "the filter is on the canvas");
    assert!(logarithmic > 0 && whole > 0, "{logarithmic} logarithmic, {whole} whole");
}

/// The same from the inspector's slider.
#[test]
fn set_value_in_the_inspector_keeps_the_exact_number() {
    let (mut app, module, knob) = app_with_filter();
    let target = app
        .control_target(module, crate::surface::WidgetIndex(knob), ControlPart::Main)
        .unwrap();
    let set = crate::panel_actions::SetNumber::Param {
        module,
        index: target.index,
        spec: Box::new(target.spec),
    };
    for hz in EXACT_HZ {
        for message in set.messages(f64::from(hz)) {
            let _ = app.send(message);
        }
        let graph = app.session.controller.graph();
        assert_eq!(graph.node(target.module).unwrap().params[target.index], hz);
    }
    let _ = app.send(Message::SliderReleased);
}

/// A click turns a toggle over, and presses a button.
#[test]
fn click_works_a_toggle_and_a_button() {
    let app = app_with_every_widget();
    let (module, toggle) = first_of(&app, "toggle");
    let target = bare_widget_node(&app, module, toggle);
    let before = position(&app, module, toggle);
    assert_eq!(
        bare_events(&app, &request(Action::Click, target, None)),
        vec![CanvasEvent::SetControl {
            module,
            widget: toggle,
            position: if before >= 0.5 { 0.0 } else { 1.0 },
            part: ControlPart::Main,
        }]
    );
    let (module, button) = first_of(&app, "button");
    let target = bare_widget_node(&app, module, button);
    assert_eq!(
        bare_events(&app, &request(Action::Click, target, None)),
        vec![CanvasEvent::ButtonPressed { module, widget: button }]
    );
    assert!(
        bare_events(&app, &request(Action::Increment, target, None)).is_empty(),
        "a button has no value to step"
    );
}

/// Increment and Decrement move a control by what an arrow key moves it,
/// from the one function the keyboard uses (ui-layer.md, section 7, rule
/// 5): a knob by its step, a select by one option.
#[test]
fn increment_and_decrement_take_the_arrow_keys_step() {
    let app = app_with_every_widget();
    for kind in ["knob", "fader", "number", "select"] {
        let (module, index) = first_of(&app, kind);
        let target = bare_widget_node(&app, module, index);
        let snapshot = app.ui_snapshot();
        let ids = app.a11y_widget_ids(&snapshot);
        let drawn = &ids.detail(module, index).unwrap().kind;
        let before = position(&app, module, index);
        for (action, up) in [(Action::Increment, true), (Action::Decrement, false)] {
            let (next, _) = kudelma_canvas::arrow_step(drawn, ControlPart::Main, before, 0.0, up, false).unwrap();
            let expected = if next == before {
                Vec::new()
            } else {
                vec![CanvasEvent::SetControl {
                    module,
                    widget: index,
                    position: next,
                    part: ControlPart::Main,
                }]
            };
            assert_eq!(bare_events(&app, &request(action, target, None)), expected, "{kind}");
        }
    }
}

/// Each value of an XY pad and of a range is its own slider. Increment
/// moves that value alone, and a range's handle set past the other handle
/// stops at it.
#[test]
fn each_value_of_a_two_value_control_is_its_own_slider() {
    let mut app = app_with_every_widget();
    let second_at = |app: &App, module: u32, index: usize| {
        let snapshot = app.ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
        tile.widgets[index].second.as_ref().unwrap().position
    };
    let part_of = |events: Vec<CanvasEvent>| match events.as_slice() {
        [CanvasEvent::SetControl { part, position, .. }] => (*part, *position),
        other => panic!("expected one set, got {other:?}"),
    };

    let (module, pad) = first_of(&app, "xy_pad");
    let y = piece_node(&mut app, module, pad, tree::Piece::Second);
    let before = second_at(&app, module, pad);
    let (part, at) = part_of(bare_events(&app, &request(Action::Decrement, y, None)));
    assert_eq!(part, ControlPart::Second);
    assert!((at - (before - 0.01)).abs() < 1e-6);
    let x = piece_node(&mut app, module, pad, tree::Piece::Main);
    let x_before = position(&app, module, pad);
    let (part, at) = part_of(bare_events(&app, &request(Action::Increment, x, None)));
    assert_eq!(part, ControlPart::Main);
    assert!((at - (x_before + 0.01)).abs() < 1e-6);

    let (module, range) = first_of(&app, "range");
    let low = piece_node(&mut app, module, range, tree::Piece::Main);
    let high = piece_node(&mut app, module, range, tree::Piece::Second);
    let spec = app
        .control_target(module, crate::surface::WidgetIndex(range), ControlPart::Main)
        .unwrap()
        .spec;
    assert!(stored(&app, module, range, ControlPart::Main) < stored(&app, module, range, ControlPart::Second));
    let top = f64::from(spec.max) * 2.0;
    set_number(&mut app, low, top);
    assert_eq!(
        stored(&app, module, range, ControlPart::Main),
        stored(&app, module, range, ControlPart::Second),
        "low stops at high"
    );
    let low_at = -0.3;
    set_number(&mut app, low, f64::from(low_at));
    set_number(&mut app, high, f64::NEG_INFINITY);
    assert_eq!(
        stored(&app, module, range, ControlPart::Second),
        low_at,
        "high stops at low"
    );
}

/// The stored value of one part of a panel control.
fn stored(app: &App, module: u32, widget: usize, part: ControlPart) -> f32 {
    let target = app
        .control_target(module, crate::surface::WidgetIndex(widget), part)
        .unwrap();
    app.session.controller.graph().node(target.module).unwrap().params[target.index]
}

/// Stores `value` in one part of a panel control, with no trip through a place.
fn store(app: &mut App, module: u32, widget: usize, part: ControlPart, value: f32) {
    let target = app
        .control_target(module, crate::surface::WidgetIndex(widget), part)
        .unwrap();
    app.set_param(target.module.0, target.index, value);
}

/// A screen reader sets `node` to `number`, and the app takes it.
fn set_number(app: &mut App, node: NodeId, number: f64) {
    let set = request(Action::SetValue, node, Some(ActionData::NumericValue(number)));
    for event in bare_events(app, &set) {
        let _ = app.send(Message::Canvas(event));
    }
}

/// A range handle that stops at the other takes the other's exact value, also
/// where its own value or its default shares the place. It never passes the
/// other by a rounding step, and a number short of the other stays as sent.
#[test]
fn a_range_handle_takes_the_other_handles_exact_value() {
    let mut app = app_with_every_widget();
    let (module, range) = first_of(&app, "range");
    let spec = app
        .control_target(module, crate::surface::WidgetIndex(range), ControlPart::Main)
        .unwrap()
        .spec;
    let low_node = piece_node(&mut app, module, range, tree::Piece::Main);
    let high_node = piece_node(&mut app, module, range, tree::Piece::Second);
    let (low, high) = (ControlPart::Main, ControlPart::Second);
    // A drag, an arrow key, and the control channel send a place.
    let place = |app: &mut App, part, position| {
        let _ = app.send(Message::Canvas(CanvasEvent::SetControl {
            module,
            widget: range,
            position,
            part,
        }));
    };

    // A value that a place does not give back, and one that shares its place.
    let other = (1..1_000)
        .map(|i| i as f32 * 1e-3)
        .find(|&v| spec.denormalize(spec.normalize(v)) != v && spec.normalize(v.next_down()) == spec.normalize(v))
        .expect("a value that rounds");
    let shares = other.next_down();

    store(&mut app, module, range, high, other);
    for own in [-0.5, shares] {
        store(&mut app, module, range, low, own);
        place(&mut app, low, spec.normalize(other));
        assert_eq!(stored(&app, module, range, low), other, "a place, from {own}");
        store(&mut app, module, range, low, own);
        set_number(&mut app, low_node, 5.0);
        assert_eq!(stored(&app, module, range, low), other, "a number, from {own}");
    }
    // Just short of the other, at its place: as sent.
    store(&mut app, module, range, low, -0.5);
    set_number(&mut app, low_node, f64::from(shares));
    assert_eq!(stored(&app, module, range, low), shares);

    // From the other side.
    store(&mut app, module, range, low, other);
    store(&mut app, module, range, high, 0.999);
    set_number(&mut app, high_node, f64::from(shares));
    assert_eq!(stored(&app, module, range, high), other);
    store(&mut app, module, range, high, 0.999);
    place(&mut app, high, spec.normalize(other));
    assert_eq!(stored(&app, module, range, high), other);

    // The default shares the other's place. A handle that stops there takes the
    // other's value, and a reset and a number both give the default itself.
    let near = spec.default + 1e-9;
    assert!(near != spec.default && spec.normalize(near) == spec.normalize(spec.default));
    store(&mut app, module, range, high, near);
    store(&mut app, module, range, low, -0.5);
    place(&mut app, low, spec.normalize(near));
    assert_eq!(stored(&app, module, range, low), near);
    let _ = app.send(Message::Canvas(CanvasEvent::ResetControl {
        module,
        widget: range,
        part: low,
    }));
    assert_eq!(stored(&app, module, range, low), spec.default);
    store(&mut app, module, range, low, -0.5);
    set_number(&mut app, low_node, f64::from(spec.default));
    assert_eq!(stored(&app, module, range, low), spec.default);
}

/// SetValue keeps the exact number on both values of an XY pad, and on each
/// axis of a face's handle, linear and logarithmic.
#[test]
fn set_value_is_exact_on_an_xy_pad_and_a_face_axis() {
    let mut app = app_with_every_widget();
    let (module, pad) = first_of(&app, "xy_pad");
    let x = piece_node(&mut app, module, pad, tree::Piece::Main);
    let y = piece_node(&mut app, module, pad, tree::Piece::Second);
    for hz in EXACT_HZ {
        set_number(&mut app, y, f64::from(hz));
        assert_eq!(stored(&app, module, pad, ControlPart::Second), hz);
        let level = hz / 13_000.0;
        set_number(&mut app, x, f64::from(level));
        assert_eq!(stored(&app, module, pad, ControlPart::Main), level);
    }

    let filter = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let tile = app.ui_snapshot().tiles.into_iter().find(|t| t.id == filter.0).unwrap();
    let face = tile.widgets.iter().position(|w| !w.handles.is_empty()).unwrap();
    let param = |app: &App, key: kudelma_core::ParamKey| {
        app.session.controller.graph().node(filter).unwrap().params[key.index()]
    };
    let cutoff = piece_node(&mut app, filter.0, face, tree::Piece::Axis(0));
    let resonance = piece_node(&mut app, filter.0, face, tree::Piece::Axis(1));
    for hz in EXACT_HZ {
        set_number(&mut app, cutoff, f64::from(hz));
        assert_eq!(param(&app, param!(filter::SVF, "cutoff")), hz);
        let amount = hz / 13_000.0;
        set_number(&mut app, resonance, f64::from(amount));
        assert_eq!(param(&app, param!(filter::SVF, "resonance")), amount);
    }
}

/// Focus on a tile changes nothing, and Focus on a control changes
/// nothing by itself: the canvas moves the focus and selects the tile
/// when it next draws (ui-layer.md, section 7, rules 9 and 20).
#[test]
fn focus_does_not_change_the_selection() {
    let (mut app, module, knob) = app_with_filter();
    let tile = node_of(&mut app, &tile_id(module));
    let cutoff = bare_widget_node(&app, module, knob);
    let before = app.ui_snapshot().selection;

    assert!(bare_events(&app, &request(Action::Focus, tile, None)).is_empty());
    assert!(bare_events(&app, &request(Action::Focus, cutoff, None)).is_empty());
    let _ = app.send(bare_action(request(Action::Focus, tile, None)));

    assert_eq!(app.ui_snapshot().selection, before);
    assert!(!app.unsaved(), "no edit was made");
}

/// Click on a tile selects its module, through the same message as a
/// pointer selection, so the inspector follows. It is not an edit.
#[test]
fn click_on_a_tile_selects_it() {
    let (mut ui, module, knob) = ui_with_filter();
    let other = ui.app_mut().session.controller.add_module(&filter::SVF).unwrap().0;
    ui.app_mut().commit();
    let update = tree(&mut ui);
    let tile = ui.node_of(&tile_id(module));
    assert!(node(&update, tile).supports_action(Action::Click));
    assert!(node(&update, tile).supports_action(Action::Focus));
    assert_ne!(ui.app().ui_snapshot().selection, vec![module]);

    assert_eq!(
        events(&ui, &request(Action::Click, tile, None)),
        vec![CanvasEvent::Select(vec![module])]
    );
    let _ = reader(&mut ui, request(Action::Click, tile, None));
    assert_eq!(ui.app().ui_snapshot().selection, vec![module]);

    let second = ui.node_of(&tile_id(other));
    let _ = reader(&mut ui, request(Action::Click, second, None));
    assert_eq!(
        ui.app().ui_snapshot().selection,
        vec![other],
        "the selection moves, as a click moves it"
    );
    assert!(ui.app().ui_snapshot().undo.is_none(), "selecting is not an undo step");

    // A tile has no value to step, and a control's ID is not a tile's.
    assert!(events(&ui, &request(Action::Increment, tile, None)).is_empty());
    let cutoff = widget_node(&mut ui, module, knob);
    assert_ne!(cutoff, tile);
    assert_eq!(tree::tile_of(&tile_id(module)), Some(module));
    assert_eq!(tree::tile_of(&tile_id(module).with("param").with("cutoff")), None);
    assert_eq!(tree::tile_of(&window_id()), None);
    assert_eq!(tree::tile_of(&UiId::panel("inspector").with(module)), None);
}

/// Click on a tile that has left the canvas selects nothing.
#[test]
fn click_on_a_removed_tile_does_nothing() {
    let (mut app, module, _) = app_with_filter();
    let tile = node_of(&mut app, &tile_id(module));
    let mut snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    snapshot.tiles.retain(|t| t.id != module);
    let events = bare_events_with(&app, &snapshot, &ids, &request(Action::Click, tile, None));
    assert!(events.is_empty());
}

/// Actions on nodes that are not controls, or that name nothing, do nothing.
#[test]
fn unknown_targets_do_nothing() {
    let (mut app, module, _) = app_with_filter();
    let root = node_of(&mut app, &window_id());
    let tile = node_of(&mut app, &tile_id(module));
    assert!(bare_events(&app, &request(Action::Increment, root, None)).is_empty());
    assert!(bare_events(&app, &request(Action::Increment, tile, None)).is_empty());
    assert!(bare_events(&app, &request(Action::Increment, NodeId(u64::MAX), None)).is_empty());
}

/// A hidden control cannot be changed, though its ID still exists.
#[test]
fn hidden_widgets_ignore_actions() {
    let (app, module, knob) = app_with_filter();
    let cutoff = bare_widget_node(&app, module, knob);
    let mut snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let tile = snapshot.tiles.iter_mut().find(|t| t.id == module).unwrap();
    tile.widgets[knob].hidden = true;
    let events = bare_events_with(&app, &snapshot, &ids, &request(Action::Increment, cutoff, None));
    assert!(events.is_empty());
}

/// While a panel owns input, a screen reader action leaves the patch alone.
#[test]
fn actions_wait_while_a_panel_owns_input() {
    let (mut app, module, knob) = app_with_filter();
    let cutoff = bare_widget_node(&app, module, knob);
    app.overlays.open_file_with_recent(Vec::new());
    assert!(!app.no_overlay(), "the recent list owns input");
    let before = position(&app, module, knob);
    let _ = app.send(bare_action(request(Action::Increment, cutoff, None)));
    assert_eq!(before, position(&app, module, knob));
    assert!(!app.unsaved(), "no edit was made");
}

/// A screen reader's `request`, arriving at `at`, as the app hears it from
/// the runtime, for a test with no runtime.
fn act(app: &mut App, request: &ActionRequest, at: std::time::Instant) {
    app.clock.advance_to(at);
    let _ = app.send(bare_action(request.clone()));
}

/// What the window sends a screen reader as it draws now, after the
/// turns a change asks for: the updates of changed nodes, oldest first.
/// The whole trees sent with them stay in the harness for the test.
fn sent(ui: &mut crate::ui_test::Ui) -> Vec<TreeUpdate> {
    let _ = ui.redraw();
    let _ = ui.redraw();
    ui.take_sent_changes()
}

/// The node IDs in an update, sorted.
fn sent_ids(update: &TreeUpdate) -> Vec<NodeId> {
    let mut ids: Vec<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();
    ids.sort_unstable_by_key(|id| id.0);
    ids
}

/// The first update is the whole tree with its root. After that, a build
/// with nothing changed sends nothing, and a turned knob sends that knob's
/// node alone (ui-layer.md, section 7, rule 7).
#[test]
fn only_changed_nodes_are_sent() {
    let (mut ui, module, knob) = ui_with_filter();
    ui.reader_starts();
    let first = sent(&mut ui);
    let whole = ui.take_sent_trees().pop().expect("the whole tree goes with it");
    let first = first.first().expect("the first update is sent").clone();
    assert!(first.tree.is_some(), "it names the root");
    assert_eq!(sent_ids(&first), sent_ids(&whole));

    assert!(sent(&mut ui).is_empty(), "nothing changed, so nothing is sent");

    let cutoff = widget_node(&mut ui, module, knob);
    ui.send(Message::Canvas(CanvasEvent::SetControl {
        module,
        widget: knob,
        position: 0.25,
        part: ControlPart::Main,
    }));
    ui.send(Message::SliderReleased);
    let changes = sent(&mut ui);
    assert!(!changes.is_empty(), "the knob changed");
    assert!(
        changes.iter().all(|update| update.tree.is_none()),
        "the root is named once"
    );
    let changed: Vec<NodeId> = changes.iter().flat_map(sent_ids).collect();
    assert!(changed.contains(&cutoff));
    // On the canvas, the knob, and at most what shows the same value beside
    // it. The toolbar's Undo and Redo, which now have a step to name, are
    // sent too (`toolbar/tests.rs`).
    let on_canvas: Vec<&NodeId> = changed
        .iter()
        .filter(|node| ui.ui_id_of(**node).is_some_and(|id| id.is_under(&canvas_id())))
        .collect();
    assert!(on_canvas.len() <= 4, "{on_canvas:?}");
    assert!(changed.len() < whole.nodes.len());
}

/// A message that changes nothing the tree reports sends nothing. A new
/// selection changes the inspector, which the tree reports; the same
/// selection again changes nothing.
#[test]
fn a_message_that_changes_nothing_sends_nothing() {
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.reader_starts();
    // What the window sends the screen reader, as it draws: the module's
    // rows are the runtime's nodes (plan 3.2, row 4d.2).
    let sent = |ui: &mut crate::ui_test::Ui| {
        let _ = ui.redraw();
        let _ = ui.redraw();
        let _ = ui.take_sent_trees();
        ui.take_sent_changes()
            .into_iter()
            .map(|update| update.nodes.len())
            .sum::<usize>()
    };
    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let _ = sent(&mut ui);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
    assert!(sent(&mut ui) > 0, "the inspector now shows the module");

    ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
    assert_eq!(sent(&mut ui), 0, "the same selection again sends nothing");
}

/// Runs the engine and hands the app the lights and meters that moved, as
/// the watcher thread does.
fn move_live_values(app: &mut App) {
    let tiles: Vec<u32> = app.ui_snapshot().tiles.iter().map(|t| t.id).collect();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(tiles)));
    let watch = app.watched_lights().expect("the patch shows lights");
    app.process(4_800);
    let _ = app.send(Message::Lights(watch.read()));
}

/// [`move_live_values`] in the `Ui` harness: the engine runs, and the
/// lights it lit reach the app as the window's watcher brings them.
fn move_live_values_in(ui: &mut crate::ui_test::Ui) {
    let tiles: Vec<u32> = ui.app().ui_snapshot().tiles.iter().map(|t| t.id).collect();
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(tiles)));
    let watch = ui.app().watched_lights().expect("the patch shows lights");
    ui.app_mut().process(4_800);
    ui.send(Message::Lights(watch.read()));
}

/// The nodes of widgets that only show a value, among `ids`, as the
/// runtime's tree in `ui` names them.
fn live_among(ui: &crate::ui_test::Ui, ids: &[NodeId]) -> Vec<NodeId> {
    let snapshot = ui.app().ui_snapshot();
    let widgets = ui.app().a11y_widget_ids(&snapshot);
    ids.iter()
        .copied()
        .filter(|node| ui.ui_id_of(*node).is_some_and(|id| widgets.is_live(&id)))
        .collect()
}

/// A node that shows a live value is sent at most every 250 ms: after a
/// quiet spell its first change goes at once, a change inside the quarter
/// second waits until it ends, and the last value is sent after the values
/// stop moving, with nothing waiting then (ui-layer.md, section 7, rule 7).
#[test]
fn live_values_wait_for_the_timer() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    // Drive the readings here. The runtime's accessibility deadline uses the
    // harness clock, while a background telemetry watcher reads wall time.
    ui.reader_starts();
    let _ = sent(&mut ui);
    assert_eq!(sent(&mut ui), Vec::new(), "at rest nothing is sent");

    // The engine runs: meters and lights move. After a quiet spell the
    // first change goes at once; another inside the quarter second waits.
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    assert_eq!(sent(&mut ui), Vec::new(), "a quiet spell sends nothing");
    move_live_values_in(&mut ui);
    let first: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert!(!live_among(&ui, &first).is_empty(), "the first change goes");
    move_live_values_in(&mut ui);
    let soon: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert_eq!(live_among(&ui, &soon), Vec::new(), "the next inside the cap waits");

    // A quarter second later the moved values go, once.
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    let later: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert!(!live_among(&ui, &later).is_empty(), "the moved values are sent");

    // The final value has been delivered. With no new readings, another
    // interval must not send it again.
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    assert_eq!(sent(&mut ui), Vec::new(), "nothing more once they stop");
}

/// A modulated knob's live dot is a live value: when it moves with the
/// lights, the canvas's nodes still wait for the 250 ms, and are built once
/// (ui-layer.md, section 9, rule 3).
#[test]
fn a_moved_live_dot_does_not_build_nodes_sooner() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    ui.reader_starts();
    let _ = sent(&mut ui);
    let dots = |ui: &crate::ui_test::Ui| {
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == 2).unwrap();
        tile.widgets.iter().map(|w| w.live).collect::<Vec<_>>()
    };

    let (builds, rest) = (ui.runtime().counts().custom_node_builds, dots(&ui));
    move_live_values_in(&mut ui);
    let _ = sent(&mut ui);
    assert_ne!(dots(&ui), rest, "the dots move");
    assert_eq!(ui.runtime().counts().custom_node_builds, builds, "the nodes wait");

    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    let _ = sent(&mut ui);
    assert_eq!(
        ui.runtime().counts().custom_node_builds,
        builds + 1,
        "they are built once"
    );
}

/// A new scale factor sends every node that has bounds again, and the
/// same one asks for nothing (ui-layer.md, section 7, rule 8).
#[test]
fn a_new_scale_factor_resends_bounds() {
    let (mut ui, module, knob) = ui_with_filter();
    let scope = ui.app_mut().session.controller.add_module(&display::SCOPE).unwrap().0;
    ui.app_mut().commit();
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![scope])));
    let size = |ui: &crate::ui_test::Ui| {
        ui.app()
            .session
            .engine
            .monitor
            .watched()
            .scopes
            .values()
            .next()
            .unwrap()
            .drawn
            .unwrap()
    };
    let before = size(&ui);
    ui.reader_starts();
    let _ = sent(&mut ui);

    let _ = ui.window_event(kudelma_ui::WindowEvent::ScaleChanged(1.0));
    assert_eq!(sent(&mut ui), Vec::new(), "the same scale factor sends nothing");
    let _ = ui.window_event(kudelma_ui::WindowEvent::ScaleChanged(2.0));
    let after = size(&ui);
    // Each side is rounded to whole pixels, so doubling may round once more.
    assert!(after.width.abs_diff(before.width * 2) <= 1, "{after:?} from {before:?}");
    assert!(
        after.height.abs_diff(before.height * 2) <= 1,
        "{after:?} from {before:?}"
    );
    let changed: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert!(changed.contains(&ui.node_of(&tile_id(module))), "bounds changed");
    assert!(changed.contains(&widget_node(&mut ui, module, knob)));
}

/// The window event that carries a new scale factor becomes the layer's
/// event, and other window events do not.
#[test]
fn a_rescaled_window_reports_its_scale_factor() {
    use kudelma_ui::App as _;
    let app = app_with_filter().0;
    assert!(matches!(
        app.window_event(&kudelma_ui::WindowEvent::ScaleChanged(2.0)),
        Some(Message::WindowRescaled)
    ));
    assert!(app.window_event(&kudelma_ui::WindowEvent::Focused(true)).is_none());
}

/// The tree reports focus on the control the canvas says has it, and on
/// the window when no control has it and no tile is selected: the canvas
/// has no part to hold the keys, so it lets the runtime's focus go
/// (ui-layer.md, section 7, rule 7).
#[test]
fn focus_is_reported_on_the_focused_control() {
    let (mut ui, module, knob) = ui_with_filter();
    ui.reader_starts();
    let _ = sent(&mut ui);
    let root = ui.node_of(&window_id());
    assert_eq!(tree(&mut ui).focus, root);

    ui.send(Message::Canvas(CanvasEvent::FocusChanged(Some((module, knob)))));
    let cutoff = widget_node(&mut ui, module, knob);
    let changes = sent(&mut ui);
    assert_eq!(tree(&mut ui).focus, cutoff);
    assert!(
        changes.iter().any(|update| update.focus == cutoff),
        "the focus moved, so an update goes"
    );
    assert_eq!(sent(&mut ui), Vec::new(), "the same focus sends nothing");

    ui.send(Message::Canvas(CanvasEvent::FocusChanged(None)));
    let changes = sent(&mut ui);
    assert_eq!(tree(&mut ui).focus, root);
    assert!(!changes.is_empty());
}

/// A control and its pieces offer Focus, and a widget that only shows a
/// value does not.
#[test]
fn controls_offer_focus_and_displays_do_not() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    let update = tree(&mut ui);
    for kind in ["knob", "toggle", "button", "select", "xy_pad"] {
        let (module, index) = first_of(ui.app(), kind);
        let found = node(&update, widget_node(&mut ui, module, index));
        assert!(found.supports_action(Action::Focus), "{kind}");
        for piece in found.children() {
            assert!(node(&update, *piece).supports_action(Action::Focus), "{kind} piece");
        }
    }
    for kind in ["meter", "light", "readout", "scope"] {
        let (module, index) = first_of(ui.app(), kind);
        let found = node(&update, widget_node(&mut ui, module, index));
        assert!(!found.supports_action(Action::Focus), "{kind}");
    }
}

/// The Focus action on a control asks the canvas to move keyboard focus
/// there, with a new key each time. It changes nothing in the patch, and
/// the canvas selects the tile. Focus on a piece asks for its control. Focus
/// on a display, or on a hidden control, asks for nothing.
#[test]
fn the_focus_action_asks_the_canvas_for_focus() {
    let mut app = app_with_every_widget();
    let t = std::time::Instant::now();
    let (module, knob) = first_of(&app, "knob");
    let selection = app.session.selection.clone();
    let (key, _) = app.a11y.focus_request(View::Canvas);

    let target = bare_widget_node(&app, module, knob);
    act(&mut app, &request(Action::Focus, target, None), t);
    assert_eq!(app.a11y.focus_request(View::Canvas), (key + 1, Some((module, knob))));
    assert_eq!(app.session.selection, selection, "the canvas selects, when it draws");
    assert!(!app.unsaved(), "focus is not an edit");

    let (pad_module, pad) = first_of(&app, "xy_pad");
    let y = piece_node(&mut app, pad_module, pad, tree::Piece::Second);
    act(&mut app, &request(Action::Focus, y, None), t);
    assert_eq!(app.a11y.focus_request(View::Canvas), (key + 2, Some((pad_module, pad))));

    let (light_module, light) = first_of(&app, "light");
    let display = bare_widget_node(&app, light_module, light);
    act(&mut app, &request(Action::Focus, display, None), t);
    assert_eq!(
        app.a11y.focus_request(View::Canvas).0,
        key + 2,
        "a display takes no focus"
    );
    let tile = node_of(&mut app, &tile_id(module));
    act(&mut app, &request(Action::Focus, tile, None), t);
    assert_eq!(app.a11y.focus_request(View::Canvas).0, key + 2, "a tile takes no focus");
}

/// Focus moving to another control ends a screen reader's undo group, and
/// a replaced patch forgets the focus, since its module IDs mean nothing
/// in the new one.
#[test]
fn focus_ends_the_group_and_a_new_patch_forgets_it() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let steps = ui.app().session.edits.history.len();
    let now = ui.now();
    act_at(&mut ui, request(Action::Increment, cutoff, None), now);
    ui.send(Message::Canvas(CanvasEvent::FocusChanged(Some((module, knob)))));
    assert_eq!(ui.app().session.edits.reader_group(), crate::edits::ReaderGroup::Closed);
    assert_eq!(ui.app().session.edits.history.len(), steps + 1);

    let now = ui.now();
    act_at(&mut ui, request(Action::Focus, cutoff, None), now);
    assert!(ui.app().a11y.focus_request(View::Canvas).1.is_some());
    ui.app_mut().a11y.patch_replaced();
    assert_eq!(ui.app().a11y.focus_request(View::Canvas).1, None);
    let update = tree(&mut ui);
    assert_ne!(update.focus, cutoff, "the old control's focus is gone");
}

/// While a panel owns the input, the tiles are hidden from a screen
/// reader, focus is not reported inside them, and what is inside a tile
/// keeps the value last sent. When the panel closes, the tiles show again
/// with their current values (ui-layer.md, section 7, rule 7).
#[test]
fn tiles_below_a_panel_are_hidden_and_keep_their_values() {
    let (mut ui, module, knob) = ui_with_filter();
    ui.reader_starts();
    let _ = sent(&mut ui);
    let whole = ui.take_sent_trees().pop().expect("the whole tree is sent");
    let tile = ui.node_of(&tile_id(module));
    let cutoff = widget_node(&mut ui, module, knob);
    assert!(!node(&whole, tile).is_hidden());
    ui.send(Message::Canvas(CanvasEvent::FocusChanged(Some((module, knob)))));
    let _ = sent(&mut ui);

    ui.app_mut().overlays.open_file_with_recent(Vec::new());
    // The patch changes behind the panel, as MIDI or a script can do.
    ui.app_mut().set_param(module, 0, 0.5);
    ui.send(Message::Canvas(CanvasEvent::SetControl {
        module,
        widget: knob,
        position: 0.1,
        part: ControlPart::Main,
    }));
    ui.send(Message::SliderReleased);
    let changes = sent(&mut ui);
    let whole = ui.take_sent_trees().pop().expect("the whole tree is sent");
    assert!(node(&whole, tile).is_hidden());
    assert_eq!(
        whole.focus,
        ui.node_of(&crate::toolbar::menu::menu_id(crate::toolbar::BarMenu::File)),
        "no focus inside a hidden tile: it is on the open menu"
    );
    let sent_now: Vec<NodeId> = changes.iter().flat_map(sent_ids).collect();
    assert!(sent_now.contains(&tile), "the tile is sent, hidden");
    assert!(!sent_now.contains(&cutoff), "the knob keeps the value last sent");

    // Escape closes the menu, as a screen reader user would.
    ui.send(Message::CloseTileMenu);
    let changes = sent(&mut ui);
    let whole = ui.take_sent_trees().pop().expect("the whole tree is sent");
    assert!(!node(&whole, tile).is_hidden());
    let sent_now: Vec<NodeId> = changes.iter().flat_map(sent_ids).collect();
    assert!(
        sent_now.contains(&tile) && sent_now.contains(&cutoff),
        "the tiles show again"
    );
}

/// A live value off screen keeps the value last sent, and nothing waits
/// for it, so the live timer does not run for a meter nobody can see. When
/// it comes on screen it is sent again.
#[test]
fn live_values_off_screen_are_not_sent() {
    let mut app = app_with_every_widget();
    // The window is open, so the app's timers run, but no watcher thread:
    // the test hands in every reading at the harness's time, so none lands
    // on a thread's own clock (as `live_values_wait_for_the_timer` does).
    app.no_watcher_threads = true;
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(Message::StartWatching);
    ui.reader_starts();
    let _ = sent(&mut ui);
    // The window shrinks until the canvas is a sliver: the tiles' live
    // values are off screen.
    ui.resize(240.0, 120.0);
    let _ = sent(&mut ui);
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    let _ = sent(&mut ui);
    move_live_values_in(&mut ui);
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    let away: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    let tree = ui.a11y_update();
    let shown = |node: &NodeId| {
        let bounds = tree
            .nodes
            .iter()
            .find(|(id, _)| id == node)
            .and_then(|(_, n)| n.bounds());
        bounds.is_some_and(|b| b.x1 > b.x0 && b.y1 > b.y0)
    };
    let off: Vec<NodeId> = live_among(&ui, &away).into_iter().filter(|node| !shown(node)).collect();
    assert_eq!(off, Vec::new(), "off screen, nothing is sent");

    // On screen again: the values go, within the cap.
    ui.resize(1440.0, 900.0);
    let mut back: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    for _ in 0..2 {
        let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
        back.extend(sent(&mut ui).iter().flat_map(sent_ids));
    }
    assert!(!live_among(&ui, &back).is_empty(), "on screen, the values are sent");
}

/// A held clip is part of a meter's description until the player resets it.
#[test]
fn a_meter_says_clipped_until_reset() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    let (module, widget) = first_of(ui.app(), "meter");
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![module])));
    let (probe, after) = ui.app_mut().peak_resets()[&(module, widget)];
    ui.app_mut().take_peaks(vec![(
        (module, widget),
        crate::clip::PeakNews {
            peak: 1.2,
            probe: Some(probe),
            after,
            ..Default::default()
        },
    )]);
    let id = widget_node(&mut ui, module, widget);
    // A meter is a live value: the tree has each change within a quarter
    // second (ui-layer.md, section 7, rule 7).
    let _ = tree(&mut ui);
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    let update = tree(&mut ui);
    assert!(node(&update, id).description().unwrap().ends_with("clipped"));
    ui.app_mut().reset_clip((module, widget), false);
    let _ = tree(&mut ui);
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    let update = tree(&mut ui);
    assert!(!node(&update, id).description().unwrap_or_default().contains("clipped"));
}

/// A meter reports the number its text shows, in dB, with the range the
/// meter draws, never the stored level from 0 to 1. The tree reads the
/// number the text was written from (ui-layer.md, section 7, rule 6).
#[test]
fn a_meter_reports_the_number_its_text_shows() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    move_live_values(ui.app_mut());
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    let update = tree(&mut ui);
    let mut numbered = 0;
    for tile in &snapshot.tiles {
        for (index, widget) in tile.widgets.iter().enumerate() {
            if widget.kind != "meter" {
                continue;
            }
            let reading = ids.detail(tile.id, index).unwrap().reading;
            let found = node(&update, widget_node(&mut ui, tile.id, index));
            assert_eq!(found.numeric_value(), reading.map(|reading| f64::from(reading.value)));
            assert_eq!(found.description(), Some(widget.text.as_str()));
            let Some(reading) = reading else { continue };
            numbered += 1;
            assert_eq!(found.min_numeric_value(), Some(f64::from(reading.min)));
            assert_eq!(found.max_numeric_value(), Some(f64::from(reading.max)));
            assert!(
                widget.text.contains(&format!("{:.1}", reading.value)),
                "{} says {}",
                widget.text,
                reading.value
            );
            assert!(
                (reading.value - widget.position).abs() > f32::EPSILON,
                "the stored level is not the number"
            );
        }
    }
    assert!(numbered > 0, "a meter moved and shows a number");
}

/// A Focus action that arrives while nothing else happens still moves the
/// focus on the frame requested by the action. An arrow key then changes
/// that control and keeps its focus (ui-layer.md, section 7, rule 20).
#[test]
fn focus_on_a_control_selects_its_tile_and_arrow_keys_reach_it() {
    use kudelma_ui_core::Key;
    let (mut app, module, knob) = app_with_filter();
    let other = app.session.controller.add_module(&filter::SVF).unwrap().0;
    app.commit();
    let _ = app.send(Message::Canvas(CanvasEvent::Select(vec![other])));
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.a11y_update();
    let cutoff = widget_node(&mut ui, module, knob);
    let steps = ui.app().session.edits.history.len();

    let drawn = ui.accessibility_turn(kudelma_ui::AccessEvent::Action(request(Action::Focus, cutoff, None)));
    assert!(drawn.iter().any(
        |message| matches!(message, Message::Canvas(CanvasEvent::FocusChanged(Some(at))) if *at == (module, knob))
    ));
    assert_eq!(ui.app().ui_snapshot().selection, vec![module]);
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps,
        "selecting is not an undo step"
    );
    assert!(!ui.app().unsaved(), "nor an edit");
    assert_eq!(ui.a11y_update().focus, cutoff);

    let before = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find(|t| t.id == module)
        .unwrap()
        .widgets[knob]
        .position;
    let _ = ui.key_down(Key::Up, false);
    let _ = ui.key_up(Key::Up);
    let after = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find(|t| t.id == module)
        .unwrap()
        .widgets[knob]
        .position;
    assert!(after > before, "the arrow key moved the focused control");
    assert_eq!(ui.a11y_update().focus, cutoff, "and the focus stayed");
}

/// A label node never has both a label and a value. An adapter gives a
/// label node's label in place of its value (`accesskit_macos` 0.27.2,
/// `label_is_exposed_in_value`), so the value would not be read.
#[test]
fn a_label_node_never_hides_its_value() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    let update = tree(&mut ui);
    let mut labels = 0;
    for (_, found) in &update.nodes {
        if found.role() == Role::Label {
            labels += 1;
            assert!(
                found.label().is_none() || found.value().is_none(),
                "{:?} would hide {:?}",
                found.label(),
                found.value()
            );
        }
    }
    assert!(labels > 1, "the status line and a readout");
}

/// A range handle set by a screen reader stops at the other handle from
/// the side it is on. A typed value can leave low above high, and then low
/// moves freely above and stops when it comes down to high.
#[test]
fn a_range_handle_stops_on_its_own_side() {
    use actions::Stop;
    // Values and places are the same here.
    let stop_at = |sent: f32, own: f32, other: f32, high: bool| Stop::at(other, own, other, high).limit(sent);
    // Low below high, the usual way round. The last argument says which
    // handle moves: false for low, true for high.
    assert_eq!(stop_at(0.9, 0.2, 0.8, false), 0.8, "low stops at high");
    assert_eq!(stop_at(0.5, 0.2, 0.8, false), 0.5);
    assert_eq!(stop_at(0.1, 0.8, 0.2, true), 0.2, "high stops at low");
    // Low above high.
    assert_eq!(stop_at(0.9, 0.8, 0.2, false), 0.9, "low moves away from high");
    assert_eq!(stop_at(0.1, 0.8, 0.2, false), 0.2);
    assert_eq!(stop_at(0.1, 0.2, 0.8, true), 0.1, "high moves away from low");
    // Together: low is the one below and high the one above, so low can
    // go down and high can go up, and neither crosses.
    assert_eq!(stop_at(0.3, 0.5, 0.5, false), 0.3);
    assert_eq!(stop_at(0.8, 0.5, 0.5, false), 0.5);
    assert_eq!(stop_at(0.8, 0.5, 0.5, true), 0.8);
    assert_eq!(stop_at(0.3, 0.5, 0.5, true), 0.5);
}

/// A Click that changes nothing, such as one on the option already
/// chosen in an open list, still ends an open undo group, as a pointer
/// press does. A
/// request for a node that is gone ends nothing.
#[test]
fn a_click_that_changes_nothing_ends_the_group() {
    use crate::edits::ReaderGroup;
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    let _ = tree(&mut ui);
    let (module, knob) = first_of(ui.app(), "knob");
    let (list_module, list) = first_of(ui.app(), "select");
    let now = std::time::Instant::now();
    // The list opens first: opening it is no edit, but ends a group.
    let list_node = widget_node(&mut ui, list_module, list);
    let _ = act_at(&mut ui, request(Action::Expand, list_node, None), now);
    let knob_node = widget_node(&mut ui, module, knob);
    let steps = ui.app().session.edits.history.len();

    // Whichever way the knob can still move.
    let step = [Action::Increment, Action::Decrement]
        .into_iter()
        .find(|action| !events(&ui, &request(*action, knob_node, None)).is_empty())
        .expect("the knob can move one way");
    act_at(&mut ui, request(step, knob_node, None), now);
    assert_ne!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
    // A node the window does not show leaves the group open.
    let gone = request(Action::Click, NodeId(u64::MAX), None);
    assert!(!act_at(&mut ui, gone, now));
    assert_ne!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);

    let chosen = position(ui.app(), list_module, list).round() as usize;
    let option = ui.node_of(&piece_ui_id(ui.app(), list_module, list, tree::Piece::Option(chosen)));
    assert!(!act_at(&mut ui, request(Action::Click, option, None), now));
    assert_eq!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps + 1,
        "the knob's step is recorded"
    );

    // The next edit on the knob is a step of its own, though it is in time.
    act_at(&mut ui, request(step, knob_node, None), now);
    ui.app_mut().reader_event(crate::edits::ReaderEvent::Close);
    assert_eq!(ui.app().session.edits.history.len(), steps + 2);
}

/// While an arrow key is held, its group owns the edit in progress, so a
/// screen reader's action does nothing, as Undo does nothing then.
#[test]
fn an_action_waits_while_an_arrow_key_is_held() {
    use crate::edits::{ArrowEvent, ArrowGroup, ReaderGroup};
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let now = std::time::Instant::now();
    ui.app_mut().arrow_event(ArrowEvent::Step(now));
    assert_eq!(ui.app().session.edits.arrow_group(), ArrowGroup::Held);
    let before = position(ui.app(), module, knob);

    assert!(!act_at(&mut ui, request(Action::Increment, cutoff, None), now));
    assert_eq!(position(ui.app(), module, knob), before);
    assert_eq!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
    assert_eq!(
        ui.app().session.edits.arrow_group(),
        ArrowGroup::Held,
        "the key still owns the edit"
    );

    // The key comes up: the action works again.
    ui.app_mut().arrow_event(ArrowEvent::Released(now));
    assert!(act_at(&mut ui, request(Action::Increment, cutoff, None), now));
    assert!(position(ui.app(), module, knob) > before);
}

/// With a text field in focus and a screen reader listening, one message
/// asks which field has focus at most once, and once the window has drawn
/// what it changed, frames with nothing new build no tree: the tree never
/// keeps the window drawing (the idle loop P6 removed).
#[test]
fn a_focused_field_does_not_rebuild_the_tree_in_a_loop() {
    let (app, _, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.redraw();
    // A real field with real focus, so each time the app asks, the
    // answer is that a field has it.
    ui.focus(&crate::patch_info::tags_part());
    assert!(ui.text_field_focused(), "the tag field took focus");
    let _ = ui.deliver(Message::Tick);
    assert!(ui.app().focus.is_some(), "the app heard of it");
    ui.reader_starts();

    let log = ui.deliver(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let asked = log
        .iter()
        .filter(|message| matches!(message, Message::FocusMoved(_)))
        .count();
    assert!(asked <= 1, "focus was asked {asked} times");
    let _ = ui.redraw();
    let _ = ui.take_sent_trees();
    for _ in 0..4 {
        let _ = ui.redraw();
    }
    assert_eq!(ui.take_sent_trees().len(), 0, "frames at rest build no tree");
}

/// A screen reader focuses a control on one tile and then clicks another
/// tile. The focus does not stay on the first tile: the tree reports it on
/// the window again, and an arrow key then moves the selected tile, not a
/// control the tree still claimed was focused.
#[test]
fn a_click_on_another_tile_drops_focus_from_the_first() {
    let (mut ui, module, knob) = ui_with_filter();
    let other = ui.app_mut().session.controller.add_module(&filter::SVF).unwrap().0;
    ui.app_mut().commit();
    let _ = ui.redraw();
    let _ = tree(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let other_tile = ui.node_of(&tile_id(other));

    let _ = reader(&mut ui, request(Action::Focus, cutoff, None));
    let _ = ui.redraw();
    assert_eq!(ui.a11y_update().focus, cutoff);

    // The canvas syncs after each update, in the same turn, so its answer
    // comes with the Click's messages, not on a later frame.
    let mut drawn = reader(&mut ui, request(Action::Click, other_tile, None));
    drawn.extend(ui.redraw());
    assert!(
        drawn
            .iter()
            .any(|message| matches!(message, Message::Canvas(CanvasEvent::FocusChanged(None))))
    );
    assert_eq!(ui.app().ui_snapshot().selection, vec![other]);
    // The focus is the newly selected tile's, not the window's: the canvas
    // keeps the runtime's focus.
    assert_eq!(ui.a11y_update().focus, other_tile);

    let before = position(ui.app(), module, knob);
    let _ = ui.key_down(Key::Up, false);
    let _ = ui.key_up(Key::Up);
    assert_eq!(
        position(ui.app(), module, knob),
        before,
        "the first tile's knob is left alone"
    );
}

/// A Click on a toolbar button sends the message its press sends. A
/// disabled button, another action, and a node that is no button send
/// nothing.
#[test]
fn a_click_on_a_toolbar_button_presses_it() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let undo_id = crate::toolbar::toolbar_id().with("undo");
    let undo = ui.node_of(&undo_id);
    assert!(
        ui.app_mut()
            .a11y_frame_message(&request(Action::Click, undo, None), &undo_id)
            .is_none(),
        "nothing to undo yet"
    );

    let before = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find(|t| t.id == module)
        .unwrap()
        .widgets[knob]
        .position;
    let cutoff = widget_node(&mut ui, module, knob);
    let cutoff_id = widget_id(ui.app(), module, knob);
    let now = std::time::Instant::now();
    act_at(&mut ui, request(Action::Increment, cutoff, None), now);
    let moved = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find(|t| t.id == module)
        .unwrap()
        .widgets[knob]
        .position;
    assert!(moved > before);

    assert!(matches!(
        ui.app_mut()
            .a11y_frame_message(&request(Action::Click, undo, None), &undo_id),
        Some(Message::Undo)
    ));
    assert!(
        ui.app_mut()
            .a11y_frame_message(&request(Action::Focus, undo, None), &undo_id)
            .is_none()
    );
    assert!(
        ui.app_mut()
            .a11y_frame_message(&request(Action::Click, cutoff, None), &cutoff_id)
            .is_none()
    );
    act_at(&mut ui, request(Action::Click, undo, None), now);
    let back = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find(|t| t.id == module)
        .unwrap()
        .widgets[knob]
        .position;
    assert!((back - before).abs() < 1e-6, "Undo took the screen reader's edit back");

    let learn = ui.node_of(&crate::toolbar::toolbar_id().with("midi_learn"));
    act_at(&mut ui, request(Action::Click, learn, None), now);
    assert!(ui.app().ui_snapshot().learning);
    // The node says it is on: the toolbar's nodes come from `kudelma-ui`'s
    // layout, checked with the `Ui` harness (`toolbar/tests.rs`).
}

/// What a UI ID names among the tabs: a tab, or nothing. The toolbar's,
/// the breadcrumb's, and the stats bar's parts are `kudelma-ui`'s and act
/// through their own clicks (`toolbar/tests.rs`, `stats_bar/tests.rs`).
#[test]
fn tabs_are_told_by_their_ids() {
    use crate::tabs::tab_of;
    let id = |text: &str| text.parse::<UiId>().expect("a UI ID");
    assert_eq!(tab_of(&id("panel/matrix")), Some(crate::matrix::Tab::Matrix));
    assert_eq!(tab_of(&id("panel/inspector")), Some(crate::matrix::Tab::Inspector));
    assert_eq!(tab_of(&id("panel/outline")), Some(crate::matrix::Tab::Outline));
    for nothing in [
        "toolbar/undo",
        "stats/load",
        "stats/status/dismiss",
        "stats/measure",
        "toolbar",
        "panel",
        "canvas/4",
        "panel/other",
        "panel/content",
    ] {
        assert_eq!(tab_of(&id(nothing)), None, "{nothing}");
    }
}

/// While a panel owns the input, the toolbar, the tabs, and the bar are
/// hidden with the tiles, and a Click on a button behind the panel does
/// nothing. The toolbar's nodes come from `kudelma-ui`'s layout, so this
/// runs on the `Ui` harness.
#[test]
fn frame_nodes_are_hidden_below_a_panel() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let add = ui.node_of(&crate::toolbar::toolbar_id().with("add_module"));
    ui.app_mut().overlays.open_file_with_recent(Vec::new());
    ui.redraw();
    assert!(!ui.app().no_overlay());
    ui.read_runtime_nodes();
    let update = ui.a11y_update();
    for id in [
        crate::toolbar::toolbar_id(),
        crate::tabs::tabs_id(),
        crate::toolbar::toolbar_id().with("undo"),
    ] {
        assert!(node(&update, ui.node_of(&id)).is_hidden(), "{id}");
    }
    let ui_now = ui.now();
    assert!(!act_at(&mut ui, request(Action::Click, add, None), ui_now));
}

/// Each state of the window that can have a panel open, by who has the
/// input then.
fn with_each_panel() -> Vec<(crate::input_owner::InputOwner, crate::ui_test::Ui)> {
    use crate::input_owner::InputOwner;
    use crate::overlays::{ContextMenu, Overlay};
    let open = |change: &dyn Fn(&mut App, u32)| {
        let (mut app, module, _) = app_with_filter();
        change(&mut app, module);
        let mut ui = crate::ui_test::Ui::with_app(app);
        let _ = ui.redraw();
        ui
    };
    let at = Point::new(300.0, 300.0);
    let mut all = vec![
        open(&|_, _| {}),
        open(&|app, module| {
            app.overlays.open(Overlay::Menu(ContextMenu::Tile {
                module,
                widget: None,
                cell: None,
                point: None,
                at,
            }))
        }),
        open(&|app, module| {
            let output = kudelma_canvas::PortRef {
                module,
                output: true,
                index: 0,
            };
            let area = Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0));
            let menu = crate::probe_menu::ProbeMenu::open(output, at, at, area);
            app.overlays.open(Overlay::Menu(ContextMenu::Probe(menu)));
        }),
        open(&|app, _| app.overlays.open_file_with_recent(Vec::new())),
        open(&|app, _| {
            let _ = app.send(Message::Preferences(crate::settings::Message::Open));
        }),
        open(&|app, _| {
            let browser = crate::patches::PatchBrowser::new(1, std::path::PathBuf::from("unread"));
            app.overlays.open(Overlay::Patches(browser));
        }),
        open(&|app, _| app.overlays.help = Some(crate::help::Help::shortcuts())),
        open(&|app, _| {
            let target = crate::licence_chooser::Target::Patch;
            app.overlays.chooser = Some(crate::licence_chooser::Chooser::open(target, None));
        }),
        open(&|app, _| app.overlays.question = Some(crate::question::Question::error("No".to_string()))),
    ];
    // The module browser opens from the canvas, on the redraw after the
    // request.
    let (app, _, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.redraw();
    ui.send(Message::OpenBrowser);
    let _ = ui.redraw();
    all.push(ui);
    let all: Vec<_> = all.into_iter().map(|ui| (ui.app().input_owner(), ui)).collect();
    for owner in [
        InputOwner::Canvas,
        InputOwner::TileMenu,
        InputOwner::ProbeMenu,
        InputOwner::Preferences,
        InputOwner::Patches,
        InputOwner::Help,
        InputOwner::Chooser,
        InputOwner::Question,
        InputOwner::Browser,
    ] {
        assert!(all.iter().any(|(found, _)| *found == owner), "{owner:?} did not open");
    }
    all
}

/// The tree follows the pointer. With nothing open, a pointer press on
/// Panic presses it and a drag on a tile's knob turns it, and a screen
/// reader's Click and Increment do the same. With any panel or menu open,
/// the press reaches neither, so the nodes are hidden and the actions do
/// nothing: the panic shortcut is what works then (ui-layer.md, section 6,
/// rule 6, and section 7, rule 24). The pointer and the tree are checked
/// against each other for every panel, so they cannot drift.
#[test]
fn the_tree_follows_the_pointer_under_every_panel() {
    use crate::input_owner::InputOwner;
    for (owner, mut ui) in with_each_panel() {
        let open = owner == InputOwner::Canvas;
        assert_eq!(ui.app().pointer_reaches_window(), open, "{owner:?}");
        let snapshot = ui.app().ui_snapshot();
        let (module, knob) = snapshot
            .tiles
            .iter()
            .find_map(|tile| {
                let knob = tile
                    .widgets
                    .iter()
                    .position(|w| w.label.eq_ignore_ascii_case("cutoff"))?;
                Some((tile.id, knob))
            })
            .expect("the patch has a filter");
        let cutoff = |ui: &crate::ui_test::Ui| {
            let tile = ui
                .app()
                .ui_snapshot()
                .tiles
                .into_iter()
                .find(|t| t.id == module)
                .unwrap();
            tile.widgets[knob].position
        };

        // What a screen reader is told, and what its actions would do. The
        // toolbar is `kudelma-ui`'s: its nodes come from the runtime's layout.
        ui.read_runtime_nodes();
        let panic_id = crate::toolbar::toolbar_id().with("panic");
        assert!(ui.runtime().bounds(&panic_id).is_some(), "Panic is drawn");
        let update = ui.a11y_update();
        let panic_node = ui.node_of(&panic_id);
        let click = ui
            .app()
            .a11y_frame_message(&request(Action::Click, panic_node, None), &panic_id);
        assert_eq!(
            matches!(click, Some(Message::Panic)),
            open,
            "{owner:?}: a Click on Panic"
        );
        assert_eq!(node(&update, panic_node).is_hidden(), !open, "{owner:?}: Panic's node");
        for group in [crate::toolbar::toolbar_id(), crate::tabs::tabs_id(), tile_id(module)] {
            let group_node = ui.node_of(&group);
            assert_eq!(node(&update, group_node).is_hidden(), !open, "{owner:?}: {group}");
        }
        let knob_node = widget_node(&mut ui, module, knob);
        let before = cutoff(&ui);
        let now = ui.now();
        let sent = act_at(&mut ui, request(Action::Increment, knob_node, None), now);
        assert_eq!(sent, open, "{owner:?}: Increment on a tile's knob");
        assert_eq!(
            (cutoff(&ui) - before).abs() > 1e-6,
            open,
            "{owner:?}: the knob after Increment"
        );

        // The inspector follows the same rule (rule 24): its Keyboard
        // shortcuts button, shown while nothing is selected.
        let shortcuts = crate::inspector::ids::part(&crate::inspector::ids::patch(), "shortcuts");
        let shortcuts_node = ui.node_of(&shortcuts);
        assert_eq!(
            node(&update, shortcuts_node).is_hidden(),
            !open,
            "{owner:?}: the inspector"
        );
        let now = ui.now();
        let clicked = act_at(&mut ui, request(Action::Click, shortcuts_node, None), now);
        assert_eq!(clicked, open, "{owner:?}: a Click in the inspector");
        if open {
            // The overlay it opened is closed again, so the knob below is
            // pressed with nothing open.
            ui.app_mut().overlays.help = None;
        }

        // What the pointer reaches, in the same state. The knob first: a
        // press outside a menu closes it, which would change the state.
        let before = cutoff(&ui);
        let at = ui.control(module, "cutoff");
        let _ = ui.drag(at, Point::new(at.x, at.y - 40.0), 5);
        assert_eq!(
            (cutoff(&ui) - before).abs() > 1e-6,
            open,
            "{owner:?}: a drag on the knob"
        );
    }
    for (owner, mut ui) in with_each_panel() {
        let open = owner == InputOwner::Canvas;
        ui.lay_out_panels();
        let panic = ui
            .runtime()
            .bounds(&crate::toolbar::toolbar_id().with("panic"))
            .expect("Panic is drawn");
        let mut messages = ui.move_to(panic.center());
        messages.extend(ui.press());
        messages.extend(ui.release());
        let reached = messages.iter().any(|message| matches!(message, Message::Panic));
        assert_eq!(reached, open, "{owner:?}: a press on Panic");
    }
    for (owner, mut ui) in with_each_panel() {
        let open = owner == InputOwner::Canvas;
        let shortcuts = crate::inspector::ids::part(&crate::inspector::ids::patch(), "shortcuts");
        ui.lay_out_panels();
        let place = ui
            .runtime()
            .bounds(&shortcuts)
            .expect("the inspector's button is drawn");
        let mut messages = ui.move_to(place.center());
        messages.extend(ui.press());
        messages.extend(ui.release());
        let reached = messages.iter().any(|message| matches!(message, Message::ShowShortcuts));
        assert_eq!(reached, open, "{owner:?}: a press in the inspector");
    }
}

/// The inspector's parts, after the window has drawn the app with
/// `select` selected: the places the window gives, the tree, and what each part does.
fn inspector_of(ui: &mut crate::ui_test::Ui, select: &[u32]) -> (Places, TreeUpdate, Vec<crate::panel_actions::Item>) {
    ui.send(Message::Canvas(CanvasEvent::Select(select.to_vec())));
    let _ = ui.redraw();
    // The runtime's nodes, where it draws the column (plan 3.2, row 4d),
    // then the window's places.
    ui.read_runtime_nodes();
    let update = ui.a11y_update();
    // What the column shows, from the model both toolkits draw from.
    let items = crate::inspector::access::items(&ui.app().inspector_model());
    (ui.places(), update, items)
}

/// A slider in the inspector reports the parameter's own value and range,
/// with the value and unit the row shows as its description. Increment
/// moves one of its own arrow-key steps, and screen reader steps on it in
/// quick turn are one undo step.
#[test]
fn an_inspector_slider_steps_as_its_own_arrow_key_and_groups() {
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let (_, update, items) = inspector_of(&mut ui, &[module]);
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
    let slider_id = crate::inspector::ids::part(&row, "value");
    let slider = crate::panel_actions::find(&items, &slider_id).expect("the cutoff row has a slider");
    assert!(
        slider.set_number.is_some() && slider.groups,
        "its SetValue joins the group"
    );
    let found = node(&update, ui.node_of(&slider_id));
    assert_eq!(found.role(), Role::Slider);
    let cutoff = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(module))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("cutoff"))
        .unwrap();
    let spec = ui
        .app()
        .control_target(module, crate::surface::WidgetIndex(cutoff), ControlPart::Main)
        .unwrap()
        .spec;
    assert_eq!(found.min_numeric_value(), Some(f64::from(spec.min)));
    assert_eq!(found.max_numeric_value(), Some(f64::from(spec.max)));
    assert!(
        found.description().is_some_and(|text| text.contains("Hz")),
        "{:?}",
        found.description()
    );
    assert!(found.supports_action(Action::Increment) && found.supports_action(Action::SetValue));
    assert!(
        found.supports_action(Action::Focus),
        "the runtime's slider is a stop and offers Focus (rule 22, from row 4d)"
    );

    let index = param!(filter::SVF, "cutoff").index();
    let position = |app: &App| {
        let node = app.session.controller.graph().node(ModuleId(module)).unwrap();
        spec.normalize(node.params[index])
    };
    // From a place on the slider's grid, so each step is a whole step.
    ui.send(Message::Inspector(crate::inspector::Message::Param {
        module,
        index,
        position: 0.5,
    }));
    ui.send(Message::SliderReleased);
    let steps = ui.app().session.edits.history.len();
    let before = position(ui.app());
    let node_id = ui.node_of(&slider_id);
    let at = ui.now();
    // The runtime's slider carries out Increment, 1% of its travel, as an
    // arrow key does and as the tile knob does (the decisions row of
    // 2026-11-11, done in row 4d), and steps in quick turn are one group.
    ui.reader_starts();
    ui.a11y_action(&slider_id, Action::Increment);
    ui.a11y_action(&slider_id, Action::Increment);
    assert!(
        (position(ui.app()) - (before + 0.02)).abs() < 1e-4,
        "two steps of 1%: {} from {before}",
        position(ui.app())
    );
    // The group ends 500 ms after the last step, at a redraw past that.
    // A turn of the runtime's past that, as its deadline's wake gives one.
    ui.wait(std::time::Duration::from_millis(600));
    ui.send(Message::Tick);
    ui.send(Message::Tick);
    ui.app_mut().reader_event(crate::edits::ReaderEvent::Close);
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");

    // SetValue in the parameter's own units.
    act_at(
        &mut ui,
        request(Action::SetValue, node_id, Some(ActionData::NumericValue(1000.0))),
        at,
    );
    let value = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .params[index];
    assert!((value - 1000.0).abs() < 1.0, "{value}");
}

/// A row's value box takes text as typing and Enter would, offers Focus,
/// and is reported as focused while it has keyboard focus: a continuous
/// parameter's box is a slider that still takes a typed value
/// (panel-widgets.md, Typing a value, Inspector).
#[test]
fn an_inspector_field_takes_text_and_focus() {
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let (_, update, _) = inspector_of(&mut ui, &[module]);
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
    let field_id = crate::inspector::ids::part(&row, "value");
    let field = ui.node_of(&field_id);
    let found = node(&update, field);
    assert_eq!(found.role(), Role::Slider);
    assert!(found.label().is_some_and(|name| name.contains("Cutoff")));
    assert!(found.supports_action(Action::Focus) && found.supports_action(Action::SetValue));

    let _ = reader(
        &mut ui,
        request(Action::SetValue, field, Some(ActionData::Value("640".into()))),
    );
    let index = param!(filter::SVF, "cutoff").index();
    let value = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .params[index];
    assert!((value - 640.0).abs() < 0.5, "{value}");

    // Focus moves keyboard focus to the field, and the tree says so.
    let _ = reader(&mut ui, request(Action::Focus, field, None));
    assert_eq!(
        ui.runtime().focused().cloned(),
        ui.app().value_field_part(module, index)
    );
    assert_eq!(
        ui.app().focus,
        ui.app().value_field_part(module, index),
        "the app heard of it"
    );
    ui.read_runtime_nodes();
    assert_eq!(ui.a11y_update().focus, field);
}

/// An inspector row with named choices is a select list: Expand opens it, a
/// Click on an option chooses it, and the list closes.
#[test]
fn an_inspector_option_click_chooses_it() {
    use crate::inspector::ids::{Kind, part, row};
    let mut app = App::new(crate::tests::app_args());
    let button = app.session.controller.add_module(&ui::BUTTON).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = inspector_of(&mut ui, &[button.0]);
    let select = part(&row(button.0, Kind::Param, "mode"), "value");
    assert_eq!(ui.a11y_tree().node_by_id(&select).value(), Some("Toggle"));
    ui.a11y_action(&select, Action::Expand);
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&select).expanded(), Some(true));
    let list = tree.node_by_id(&select).controls()[0].clone();
    let option = tree.node_by_id(&list).node("Momentary");
    assert_eq!(option.role(), accesskit::Role::ListBoxOption);
    let option = option.ui_id().expect("the option has a UI ID").clone();
    ui.a11y_action(&option, Action::Click);
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&select).value(), Some("Momentary"));
    assert_eq!(tree.node_by_id(&select).expanded(), Some(false));
}

/// A parameter whose names are exactly Off and On is a switch in the
/// inspector, named by its label, and a Click turns it. Names that are only
/// partly so, such as EQ's Off, 12, and 24, are a select list (panels.md,
/// Choice names).
#[test]
fn an_off_and_on_parameter_is_a_switch_in_the_inspector() {
    use crate::inspector::ids::{Kind, part, row};
    let mut app = App::new(crate::tests::app_args());
    let envelope = app
        .session
        .controller
        .add_module(&kudelma_modules::env::ENVELOPE)
        .unwrap();
    let eq = app.session.controller.add_module(&eq::EQ).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = inspector_of(&mut ui, &[envelope.0]);
    let switch = part(&row(envelope.0, Kind::Param, "loop"), "value");
    let before = {
        let tree = ui.a11y_tree();
        let node = tree.node_by_id(&switch);
        assert_eq!(node.role(), accesskit::Role::Switch);
        assert_eq!(node.name(), Some("Loop"));
        node.toggled()
    };
    ui.a11y_action(&switch, Action::Click);
    let tree = ui.a11y_tree();
    assert_ne!(tree.node_by_id(&switch).toggled(), before, "a Click turns it");
    let _ = inspector_of(&mut ui, &[eq.0]);
    let slope = part(&row(eq.0, Kind::Param, "low_slope"), "value");
    assert_eq!(ui.a11y_tree().node_by_id(&slope).role(), accesskit::Role::ComboBox);
}

/// An inspector row keeps its node ID while other modules come and go, and
/// the table forgets the rows of a module no longer shown (ui-layer.md,
/// section 4, rule 4).
#[test]
fn inspector_node_ids_survive_other_modules_and_are_dropped_when_gone() {
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
    let _ = inspector_of(&mut ui, &[module]);
    let number = ui.node_of(&row).0;

    let other = ui.app_mut().session.controller.add_module(&filter::SVF).unwrap().0;
    ui.app_mut().commit();
    let _ = inspector_of(&mut ui, &[module]);
    assert_eq!(ui.node_of(&row).0, number, "another module came");
    let _ = ui.app_mut().session.controller.remove_module(ModuleId(other));
    ui.app_mut().commit();
    let _ = inspector_of(&mut ui, &[module]);
    assert_eq!(ui.node_of(&row).0, number, "and went");

    // Nothing selected: the rows are gone from the table. Asking for the
    // row's number above marked it as seen once more, so the first build
    // keeps it and the next drops it.
    let _ = inspector_of(&mut ui, &[]);
    let _ = inspector_of(&mut ui, &[]);
    assert_eq!(ui.ui_id_of(NodeId(number)), None);
}

/// An exposed parameter on a sub-patch tile and the inner module's own row
/// for it have different UI IDs, and `locate` finds each where the window
/// drew it.
#[test]
fn an_exposed_row_and_the_inner_row_differ_and_are_both_found() {
    let mut ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    let (places, _, items) = inspector_of(&mut ui, &[2]);
    let exposed = crate::inspector::ids::row(2, crate::inspector::ids::Kind::Exposed, "cutoff");
    assert!(
        crate::panel_actions::find(&items, &exposed).is_some(),
        "the tile shows its exposed Cutoff"
    );
    ui.lay_out_panels();
    let found = crate::control::Found {
        canvas: places.canvas,
        places: places.clone(),
        ours: ui.runtime().bounds(&exposed),
    };
    let at = crate::control::locate(ui.app(), &exposed.to_string(), &found).expect("found");
    assert!(at.width > 0.0);

    // Inside the sub-patch, the inner filter's own row.
    let inner = items[0]
        .walk()
        .into_iter()
        .find_map(|item| match &item.set_number {
            Some(crate::panel_actions::SetNumber::Param { module, .. }) if item.id.is_under(&exposed) => Some(*module),
            _ => None,
        })
        .expect("the exposed row edits an inner module");
    ui.send(Message::OpenTile(2));
    let (places, _, items) = inspector_of(&mut ui, &[inner]);
    let own = crate::inspector::ids::row(inner, crate::inspector::ids::Kind::Param, "cutoff");
    assert_ne!(own, exposed);
    assert!(
        crate::panel_actions::find(&items, &own).is_some(),
        "the inner module's own row"
    );
    // A module's rows are the runtime's (plan 3.2, row 4d.2): its layout
    // answers, as the control channel's update reads it.
    ui.lay_out_panels();
    let found = crate::control::Found {
        canvas: places.canvas,
        places,
        ours: ui.runtime().bounds(&own),
    };
    let at = crate::control::locate(ui.app(), &own.to_string(), &found).expect("found");
    assert!(at.width > 0.0);
}

/// A field that has the keys is not reported as focused while a panel lies
/// over the window, even before the window says the keys have moved: it is
/// hidden, and a hidden node cannot have focus.
#[test]
fn a_covered_field_is_not_focused() {
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = inspector_of(&mut ui, &[module]);
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
    let field = ui.node_of(&crate::inspector::ids::part(&row, "value"));
    let _ = reader(&mut ui, request(Action::Focus, field, None));
    ui.read_runtime_nodes();
    assert_eq!(ui.a11y_update().focus, field, "focused while open");

    let _ = ui.app_mut().send(Message::ShowShortcuts);
    let _ = ui.redraw();
    ui.read_runtime_nodes();
    let update = ui.a11y_update();
    assert!(node(&update, field).is_hidden());
    assert_ne!(update.focus, field, "not focused while covered");
}

/// A line under Drives keeps its node while a line before it is removed:
/// it is keyed by its assignment, not its place (section 4, rule 4).
#[test]
fn a_drives_line_keeps_its_node_when_one_before_it_goes() {
    let (mut app, filter, _) = app_with_filter();
    let lfo = app.session.controller.add_module(&lfo::LFO).unwrap();
    app.commit();
    let cutoff = param!(filter::SVF, "cutoff").index();
    let resonance = param!(filter::SVF, "resonance").index();
    let out = kudelma_core::OutputRef { module: lfo, port: 0 };
    let first = app
        .session
        .controller
        .add_assignment(out, ModuleId(filter), cutoff, 0.5)
        .unwrap();
    let second = app
        .session
        .controller
        .add_assignment(out, ModuleId(filter), resonance, 0.5)
        .unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let lines = |ui: &mut crate::ui_test::Ui| -> Vec<UiId> {
        let (_, _, items) = inspector_of(ui, &[lfo.0]);
        let drives = crate::inspector::ids::part(&crate::inspector::ids::panel(lfo.0), "drives");
        crate::panel_actions::find(&items, &drives)
            .expect("the Drives list")
            .children
            .iter()
            .map(|line| line.id.clone())
            .collect()
    };
    let before = lines(&mut ui);
    assert_eq!(before.len(), 2);
    let kept = before
        .iter()
        .find(|id| id.to_string().ends_with(&format!("/{}", second.0)))
        .expect("the second line is keyed by its assignment")
        .clone();
    let number = ui.node_of(&kept).0;
    let _ = ui.app_mut().session.controller.remove_assignment(first).unwrap();
    ui.app_mut().commit();
    assert_eq!(lines(&mut ui), vec![kept.clone()]);
    assert_eq!(ui.node_of(&kept).0, number);
}

/// One Increment on the inspector's Cutoff slider moves as far as one on
/// the tile's Cutoff knob: 1% of travel. Each steps as its own arrow key
/// does (section 7, rule 5). Brylie chose 1% for both (2026-11-11). The
/// slider's key step is its own, apart from its drag step.
#[test]
fn the_inspector_slider_steps_as_the_tile_knob() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = inspector_of(&mut ui, &[module]);
    let index = param!(filter::SVF, "cutoff").index();
    let spec = ui
        .app()
        .control_target(module, crate::surface::WidgetIndex(knob), ControlPart::Main)
        .unwrap()
        .spec;
    let position = |ui: &crate::ui_test::Ui| {
        spec.normalize(
            ui.app()
                .session
                .controller
                .graph()
                .node(ModuleId(module))
                .unwrap()
                .params[index],
        )
    };
    let at = ui.now();
    let mut moved = Vec::new();
    for target in ["inspector", "tile"] {
        ui.send(Message::Inspector(crate::inspector::Message::Param {
            module,
            index,
            position: 0.5,
        }));
        ui.send(Message::SliderReleased);
        let _ = inspector_of(&mut ui, &[module]);
        let node_id = if target == "inspector" {
            let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
            ui.node_of(&crate::inspector::ids::part(&row, "value"))
        } else {
            widget_node(&mut ui, module, knob)
        };
        let before = position(&ui);
        if target == "inspector" {
            // The runtime's slider carries out a screen reader's Increment.
            let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
            ui.reader_starts();
            ui.a11y_action(&crate::inspector::ids::part(&row, "value"), Action::Increment);
            let _ = node_id;
        } else {
            act_at(&mut ui, request(Action::Increment, node_id, None), at);
        }
        ui.app_mut().reader_event(crate::edits::ReaderEvent::Close);
        moved.push(position(&ui) - before);
    }
    assert!((moved[0] - 0.01).abs() < 1e-4, "the inspector slider: {moved:?}");
    assert!((moved[1] - 0.01).abs() < 1e-4, "the tile knob: {moved:?}");
}

/// `modulation.ron` with the Matrix tab open, drawn, and its tree built.
/// Two assignments act on the filter's cutoff: from the LFO and from an
/// envelope.
fn matrix_ui() -> crate::ui_test::Ui {
    let mut ui = crate::ui_test::Ui::open("modulation.ron");
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Matrix)));
    let _ = ui.redraw();
    let _ = ui.a11y_tree();
    ui
}

/// The first assignment in the graph's order.
fn first_assignment(app: &App) -> kudelma_core::AssignmentId {
    app.session
        .controller
        .graph()
        .assignments()
        .next()
        .expect("an assignment")
        .0
}

/// Every part of the matrix that acts has a name and bounds inside the
/// right column, with a sort set and the Add form open, so the reverse
/// button and the form's parts are checked too. Its nodes are the
/// runtime's (plan 3.2, row 4e, commit 3).
#[test]
fn every_matrix_part_is_named_and_placed() {
    use crate::matrix::{Column, access};
    let mut ui = matrix_ui();
    ui.send(Message::Matrix(crate::matrix::Event::SortBy(Some(Column::Depth))));
    ui.send(Message::Matrix(crate::matrix::Event::AddOpen));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let panel = ui
        .runtime()
        .bounds(&crate::matrix::panel::matrix_id())
        .expect("the panel is laid out");
    let mut parts: Vec<UiId> = ["filter", "selected-only", "add", "sort", "reverse"]
        .into_iter()
        .chain(["new/source", "new/target", "new/create", "new/cancel"])
        .map(access::part)
        .collect();
    for (id, _) in ui.app().session.controller.graph().assignments() {
        parts.extend(Column::ALL.into_iter().map(|column| access::cell(id, column)));
        parts.push(access::remove(id));
    }
    assert_eq!(parts.len(), 9 + 2 * 6);
    for id in parts {
        let found = tree.node_by_id(&id);
        assert!(found.name().is_some_and(|name| !name.is_empty()), "{id} has a name");
        let place = ui.runtime().bounds(&id).unwrap_or_else(|| panic!("{id} is laid out"));
        assert!(place.width > 0.0 && place.height > 0.0, "{id}");
        assert!(found.bounds().is_some(), "{id} has bounds");
        assert!(
            place.x >= panel.x - 0.5 && place.x + place.width <= panel.x + panel.width + 0.5,
            "{id} lies in the panel"
        );
    }
}

/// The assignments are a list, not a table: the list says how many rows it
/// has, each row is a list item with its place in it, and the rows follow
/// the sort the panel shows.
#[test]
fn the_matrix_rows_are_a_list_in_the_order_shown() {
    let mut ui = matrix_ui();
    for reverse in [false, true] {
        ui.send(Message::Matrix(crate::matrix::Event::SortBy(Some(
            crate::matrix::Column::Source,
        ))));
        if reverse {
            ui.send(Message::Matrix(crate::matrix::Event::ReverseSort));
        }
        let _ = ui.redraw();
        let tree = ui.a11y_tree();
        let list = tree.node_by_id(&crate::matrix::panel::list_id());
        assert_eq!(list.role(), Role::List);
        assert_eq!(list.size_of_set(), Some(2));
        let shown: Vec<UiId> = ui
            .app()
            .matrix_model()
            .rows
            .iter()
            .map(|r| crate::matrix::access::row(kudelma_core::AssignmentId(r.id)))
            .collect();
        let children: Vec<UiId> = list
            .children()
            .iter()
            .filter_map(|child| child.ui_id().cloned())
            .collect();
        assert_eq!(children, shown, "reverse {reverse}: in the order shown");
        for (at, row) in shown.iter().enumerate() {
            let row = tree.node_by_id(row);
            assert_eq!(row.role(), Role::ListItem);
            assert_eq!(row.position_in_set(), Some(at));
            assert!(row.name().is_some_and(|name| name.starts_with("Modulation from ")));
        }
        ui.send(Message::Matrix(crate::matrix::Event::SortBy(None)));
    }
}

/// The matrix's parts are reported only while its tab is open.
#[test]
fn the_matrix_is_reported_only_while_its_tab_is_open() {
    let mut ui = matrix_ui();
    let matrix = crate::matrix::panel::matrix_id();
    assert!(ui.a11y_tree().has_part_under(&matrix));
    ui.send(Message::Matrix(crate::matrix::Event::Tab(
        crate::matrix::Tab::Inspector,
    )));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let row = crate::matrix::access::row(first_assignment(ui.app()));
    assert!(!tree.has_part_under(&row), "no row of the matrix is in the tree");
}

/// A row's depth is a slider in percent. SetValue sets what typing the
/// depth would, and a screen reader's set and steps on it are one undo
/// step, as on a tile.
#[test]
fn a_matrix_depth_is_a_slider_in_percent_that_groups() {
    let mut ui = matrix_ui();
    ui.reader_starts();
    let id = first_assignment(ui.app());
    let depth_id = crate::matrix::access::cell(id, crate::matrix::Column::Depth);
    let tree = ui.a11y_tree();
    let found = tree.node_by_id(&depth_id);
    assert_eq!(found.role(), Role::Slider);
    assert_eq!(found.numeric_step(), Some(1.0));
    let depth = |app: &App| app.session.controller.graph().assignment(id).unwrap().depth;
    let steps = ui.app().session.edits.history.len();
    ui.a11y_set_value(&depth_id, 40.0);
    assert!((depth(ui.app()) - 0.4).abs() < 1e-6, "{}", depth(ui.app()));
    ui.a11y_action(&depth_id, Action::Increment);
    ui.a11y_action(&depth_id, Action::Increment);
    assert!((depth(ui.app()) - 0.42).abs() < 1e-5, "{}", depth(ui.app()));
    ui.app_mut().reader_event(crate::edits::ReaderEvent::Close);
    let _ = ui.wake_after(std::time::Duration::from_millis(600));
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps + 1,
        "the set and the steps are one undo step"
    );
    // The runtime carries out the slider's steps where the screen reader
    // is, and moves no keyboard focus: it stays on the cell it was on, On
    // in the first row (the decisions row of 2026-11-27).
    let tree = ui.a11y_tree();
    assert!(!tree.node_by_id(&depth_id).is_focused());
    let on = crate::matrix::access::cell(id, crate::matrix::Column::On);
    assert!(tree.node_by_id(&on).is_focused(), "the keyboard focus stays put");
}

/// The filter is a field: SetValue filters as typing does.
#[test]
fn the_matrix_filter_takes_text() {
    let mut ui = matrix_ui();
    let filter = crate::matrix::access::part("filter");
    let tree = ui.a11y_tree();
    let found = tree.node_by_id(&filter);
    assert_eq!(found.role(), Role::TextInput);
    assert!(found.offers(Action::Focus) && found.offers(Action::SetValue));
    ui.a11y_set_value(&filter, "lfo");
    assert_eq!(ui.app().session.matrix.filter, "lfo");
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&crate::matrix::panel::list_id()).size_of_set(),
        Some(1),
        "one row is left"
    );
}

/// A row keeps its node ID while another row comes and goes, and the table
/// forgets the parts of a row that was removed (ui-layer.md, section 4,
/// rule 4).
#[test]
fn matrix_node_ids_survive_other_rows_and_are_dropped_when_gone() {
    let mut ui = matrix_ui();
    let ids: Vec<_> = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .map(|(id, _)| id)
        .collect();
    let (kept, gone) = (ids[0], ids[1]);
    let kept_cell = crate::matrix::access::cell(kept, crate::matrix::Column::Depth);
    let gone_cell = crate::matrix::access::cell(gone, crate::matrix::Column::Depth);
    let kept_node = ui.node_of(&kept_cell);
    let gone_node = ui.node_of(&gone_cell);
    ui.send(Message::Matrix(crate::matrix::Event::Remove(gone)));
    let _ = ui.redraw();
    let _ = ui.a11y_tree();
    let _ = ui.a11y_tree();
    assert_eq!(
        ui.ui_id_of(kept_node),
        Some(kept_cell.clone()),
        "the kept row's node stays"
    );
    assert_eq!(ui.ui_id_of(gone_node), None, "the removed row's entries are gone");
}

/// A screen reader opens an assignment's Target select and chooses a
/// parameter inside a sub-patch, where the retarget gives the row a new ID
/// (sub-patches.md, Editor model). The choice is one undo step, and the
/// reported focus follows the row to its new ID. With the runtime's select,
/// a screen reader opens it and chooses through its own actions (the
/// decisions row of 2026-11-27).
#[test]
fn a_screen_reader_target_choice_follows_a_renumbered_row_inside_a_sub_patch() {
    use crate::matrix::{Column, Event, Tab, access};
    use kudelma_patch::ModulePath;
    let mut ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    let (svf, cutoff) = {
        let graph = ui.app().session.controller.graph();
        let (svf, _) = graph
            .nodes()
            .find(|(_, n)| n.descriptor.id == filter::SVF.id)
            .expect("the filter two levels down");
        (svf, param!(filter::SVF, "cutoff").index())
    };
    let note_pitch = kudelma_core::OutputRef {
        module: ModuleId(1),
        port: 0,
    };
    let scope = ModuleId(11);
    let window = param!(display::SCOPE, "window").index();
    ui.app_mut().assign(note_pitch, scope, window);
    let outer = ui.app().session.controller.graph().assignments().next().unwrap().0;
    // An LFO inside the Voice onto the same cutoff, so the inner
    // assignment comes first in the file's order.
    ui.app_mut().show_level(&ModulePath::top(2));
    let lfo = ui.app().modules.iter().copied().find(|d| d.id == lfo::LFO.id).unwrap();
    ui.app_mut().add_module(lfo, Point::new(100.0, 300.0));
    let inner = ModuleId(
        *ui.app()
            .session
            .selection
            .iter()
            .next()
            .expect("the new module is selected"),
    );
    ui.app_mut()
        .assign(kudelma_core::OutputRef { module: inner, port: 0 }, svf, cutoff);
    ui.app_mut().show_level(&ModulePath::root());
    ui.send(Message::Matrix(Event::Tab(Tab::Matrix)));
    let _ = ui.redraw();

    let targets = crate::matrix::targets(
        ui.app().session.controller.graph(),
        &ui.app().session.hierarchy,
        &ui.app().session.level,
    );
    let goal = targets
        .iter()
        .position(|t| (t.module, t.param) == (svf, cutoff))
        .expect("the cutoff is a target");
    let history = ui.app().session.edits.history.len();
    let cell = access::cell(outer, Column::Target);
    ui.a11y_action(&cell, Action::Expand);
    let option = UiId::panel("kudelma-ui.select-list")
        .with("list")
        .with("options")
        .with(format!("o{goal}"));
    ui.a11y_action(&option, Action::Click);
    let _ = ui.redraw();
    assert_ne!(
        ui.app().alerts.severity(),
        crate::alerts::Severity::Warning,
        "the choice warned: {}",
        ui.app().alerts.status()
    );
    let graph = ui.app().session.controller.graph();
    assert!(graph.assignment(outer).is_none(), "the moved assignment got a new id");
    let (id, now) = graph
        .assignments()
        .find(|(_, a)| a.source == note_pitch)
        .map(|(id, a)| (id, *a))
        .expect("the same assignment, followed");
    assert_eq!((now.target, now.param), (svf, cutoff));
    assert!(id > outer);
    assert_eq!(ui.app().session.edits.history.len(), history + 1, "one undo step");
    let cell = access::cell(id, Column::Target);
    let tree = ui.a11y_tree();
    assert!(
        tree.node_by_id(&cell).is_focused(),
        "focus is on the renumbered row's target"
    );
}

/// A depth a drag left between two percents steps onto the percent grid:
/// the first step is shorter, and every step after lands on a whole
/// percent, so what is heard and what is set never drift apart.
#[test]
fn a_matrix_depth_steps_onto_the_percent_grid() {
    let mut ui = matrix_ui();
    let id = first_assignment(ui.app());
    ui.send(Message::Modulation(crate::modulation::Message::Depth {
        id,
        depth: 0.304,
    }));
    ui.send(Message::SliderReleased);
    let _ = ui.redraw();
    let depth_id = crate::matrix::access::cell(id, crate::matrix::Column::Depth);
    let depth = |app: &App| app.session.controller.graph().assignment(id).unwrap().depth;
    ui.reader_starts();
    ui.a11y_action(&depth_id, Action::Increment);
    assert!((depth(ui.app()) - 0.31).abs() < 1e-6, "{}", depth(ui.app()));
    for _ in 0..19 {
        ui.a11y_action(&depth_id, Action::Increment);
    }
    assert!((depth(ui.app()) - 0.50).abs() < 1e-6, "no drift: {}", depth(ui.app()));
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&depth_id).number(), Some(50.0));
    ui.a11y_action(&depth_id, Action::Decrement);
    assert!((depth(ui.app()) - 0.49).abs() < 1e-6);
}

/// A modulation card's depth a drag left between two percents steps onto
/// the percent grid: the first step is shorter, and every step after lands
/// on a whole percent, so what is heard and what is set never drift apart.
#[test]
fn an_inspector_depth_steps_onto_the_percent_grid() {
    let mut ui = crate::ui_test::Ui::open("modulation.ron");
    let filter = 4;
    let (id, _) = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .find(|(_, a)| a.target.0 == filter)
        .expect("an assignment on the filter");
    ui.send(Message::Modulation(crate::modulation::Message::Depth {
        id,
        depth: 0.304,
    }));
    ui.send(Message::SliderReleased);
    let row = crate::inspector::ids::row(filter, crate::inspector::ids::Kind::Param, "cutoff");
    let depth_id = crate::inspector::ids::part(&crate::inspector::ids::assignment(&row, id.0), "depth");
    let (_, _, items) = inspector_of(&mut ui, &[filter]);
    assert!(
        crate::panel_actions::find(&items, &depth_id).is_some(),
        "the card's depth is reported"
    );
    let slider = ui.node_of(&depth_id);
    let depth = |app: &App| app.session.controller.graph().assignment(id).unwrap().depth;
    // The runtime's slider carries out Increment (plan 3.2, row 4d.2), and
    // the app keeps the depth on the percent grid.
    ui.reader_starts();
    ui.a11y_action(&depth_id, Action::Increment);
    assert!((depth(ui.app()) - 0.31).abs() < 1e-6, "{}", depth(ui.app()));
    for _ in 0..19 {
        ui.a11y_action(&depth_id, Action::Increment);
    }
    assert!((depth(ui.app()) - 0.50).abs() < 1e-6, "no drift: {}", depth(ui.app()));
    let (_, update, _) = inspector_of(&mut ui, &[filter]);
    assert_eq!(node(&update, slider).numeric_value(), Some(50.0));
}

/// `subtractive.ron` with one of slice 4a's overlays open, drawn, and its
/// tree built: the tile menu, the probe menu, the Recent list with two
/// files, module help, the shortcuts page, and a question.
fn with_each_small_overlay() -> Vec<(&'static str, crate::ui_test::Ui)> {
    use crate::overlays::{ContextMenu, Overlay};
    let at = Point::new(300.0, 300.0);
    let open = |change: &dyn Fn(&mut App)| {
        let mut ui = crate::ui_test::Ui::open("subtractive.ron");
        change(ui.app_mut());
        let _ = ui.redraw();
        ui
    };
    let rows = |app: &App| {
        let _ = app;
        ["one.ron", "two.ron"]
            .into_iter()
            .map(|name| crate::recent::Row {
                path: std::path::PathBuf::from("/patches").join(name),
                name: name.to_string(),
                folder: "/patches".to_string(),
                missing: false,
            })
            .collect::<Vec<_>>()
    };
    vec![
        (
            "tile menu",
            open(&|app| {
                app.overlays.open(Overlay::Menu(ContextMenu::Tile {
                    module: 4,
                    widget: None,
                    cell: None,
                    point: None,
                    at,
                }))
            }),
        ),
        (
            "probe menu",
            open(&|app| {
                let output = kudelma_canvas::PortRef {
                    module: 4,
                    output: true,
                    index: 0,
                };
                let area = Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0));
                let menu = crate::probe_menu::ProbeMenu::open(output, at, at, area);
                app.overlays.open(Overlay::Menu(ContextMenu::Probe(menu)));
            }),
        ),
        (
            "recent",
            open(&|app| {
                let rows = rows(app);
                app.overlays.open_file_with_recent(rows);
            }),
        ),
        (
            "help",
            open(&|app| {
                let _ = app.send(Message::ShowModuleHelp(4));
            }),
        ),
        (
            "shortcuts",
            open(&|app| app.overlays.help = Some(crate::help::Help::shortcuts())),
        ),
        (
            "question",
            open(&|app| app.overlays.question = Some(crate::question::Question::error("No room".to_string()))),
        ),
    ]
}

/// Each small overlay is reported while it owns the input: a modal root
/// with its role and name, and inside it, every part but text has a name,
/// and every part that acts is where the window drew it, except a link in
/// help's text, which the toolkit draws inside one widget (a phase 1 gap).
/// What the overlay covers stays hidden.
#[test]
fn every_small_overlay_part_is_named_and_placed() {
    for (name, mut ui) in with_each_small_overlay() {
        ui.read_runtime_nodes();
        let update = ui.a11y_update();
        // The probe menu and Recent are the runtime's (row 3b): their nodes
        // come from their panels, placed by the runtime's layout.
        let (role, label, id) = ui
            .app()
            .ours_overlay()
            .unwrap_or_else(|| panic!("{name}: an overlay owns the input"));
        let root_node = node(&update, ui.node_of(&id));
        assert!(!root_node.is_hidden(), "{name}: the overlay is not hidden");
        assert!(root_node.is_modal(), "{name}: it owns the input");
        assert_eq!(root_node.role(), role, "{name}");
        assert!(!label.is_empty(), "{name}: it has a name");
        let stops = ui.app().our_stops();
        let items: Vec<_> = stops.iter().filter(|stop| stop.is_under(&id)).collect();
        assert!(!items.is_empty(), "{name}: something acts");
        for item in items {
            let found = node(&update, ui.node_of(item));
            assert!(!found.is_hidden(), "{name}: {item} is not hidden");
            assert!(
                found.label().is_some_and(|text| !text.is_empty()),
                "{name}: {item} has a name"
            );
            let at = ui
                .runtime()
                .bounds(item)
                .unwrap_or_else(|| panic!("{name}: {item} is laid out"));
            assert!(at.width > 0.0 && at.height > 0.0, "{item}");
            assert!(found.bounds().is_some(), "{item} has bounds");
        }
        let panic = node(&update, ui.node_of(&crate::toolbar::toolbar_id().with("panic")));
        assert!(panic.is_hidden(), "{name}: what it covers stays hidden");
    }
}

/// A menu's keys move its highlight, and the tree reports the highlighted
/// item as focus. With no highlight, focus is on the menu. Enter picks the
/// highlighted item and Escape closes the menu.
#[test]
fn a_menu_highlight_is_moved_by_keys_and_reported_as_focus() {
    use kudelma_ui_core::{Key, Modifiers};
    let (_, mut ui) = with_each_small_overlay()
        .into_iter()
        .find(|(name, _)| *name == "probe menu")
        .unwrap();
    let focus = |ui: &mut crate::ui_test::Ui| {
        let _ = ui.redraw();
        // The probe menu is the runtime's (row 3b): its focus is in the
        // runtime's nodes.
        ui.read_runtime_nodes();
        let update = ui.a11y_update();
        ui.ui_id_of(update.focus)
    };
    assert_eq!(focus(&mut ui), Some(crate::menus::probe_id()), "on the menu");
    let _ = ui.tap(Key::Down, Modifiers::NONE);
    assert_eq!(focus(&mut ui), Some(crate::menus::probe_id().with("scope")));
    let _ = ui.tap(Key::End, Modifiers::NONE);
    assert_eq!(focus(&mut ui), Some(crate::menus::probe_id().with("meter")));
    let _ = ui.tap(Key::Down, Modifiers::NONE);
    assert_eq!(focus(&mut ui), Some(crate::menus::probe_id().with("scope")), "it wraps");
    let modules = ui.app().session.controller.graph().nodes().count();
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert!(
        ui.app().overlays.probe_menu().is_none(),
        "Enter picked, and the menu closed"
    );
    assert_eq!(
        ui.app().session.controller.graph().nodes().count(),
        modules + 1,
        "a scope was added"
    );

    let (_, mut ui) = with_each_small_overlay()
        .into_iter()
        .find(|(name, _)| *name == "tile menu")
        .unwrap();
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    assert!(ui.app().overlays.tile_menu().is_none(), "Escape closed it");
}

/// A screen reader's Click on a menu item picks it, as a press does, while
/// the menu owns the input.
#[test]
fn a_menu_item_is_picked_by_a_screen_reader() {
    let (_, mut ui) = with_each_small_overlay()
        .into_iter()
        .find(|(name, _)| *name == "probe menu")
        .unwrap();
    let _ = ui.a11y_update();
    let meter = ui.node_of(&crate::menus::probe_id().with("meter"));
    let modules = ui.app().session.controller.graph().nodes().count();
    let _ = reader(&mut ui, request(Action::Click, meter, None));
    assert!(ui.app().overlays.probe_menu().is_none());
    assert_eq!(ui.app().session.controller.graph().nodes().count(), modules + 1);
}

/// The question reports its highlighted answer as focus, and a screen
/// reader's Click on an answer gives it, as a press does, though most
/// messages wait while a question is open.
#[test]
fn the_question_reports_its_highlight_and_takes_a_screen_reader_answer() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    // Opened as the app opens it, so it takes the focus to its safe
    // answer (row 3b): New with a change not saved.
    ui.app_mut().edit(|app| {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.commit();
    });
    ui.send(Message::File(crate::FileAction::New));
    let _ = ui.redraw();
    let model = ui.app().overlays.question.as_ref().expect("New asks").model();
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.focused().ui_id(),
        Some(&crate::overlays::access::answer_id(model.highlight)),
        "focus is on the highlighted answer"
    );
    let root = tree.node_by_id(&crate::overlays::access::question_id());
    assert_eq!(root.role(), Role::AlertDialog);
    assert_eq!(root.name(), Some(model.title.as_str()));
    // The sentence is heard as a text's value, not as a description a
    // screen reader may never say.
    assert_eq!(root.description(), None);
    let text = tree.node_by_id(&crate::overlays::access::question_id().with("text"));
    assert_eq!(text.value(), Some(model.text.as_str()));
    let cancel = ui.node_of(&crate::overlays::access::answer_id("cancel"));
    let _ = reader(&mut ui, request(Action::Click, cancel, None));
    assert!(ui.app().overlays.question.is_none(), "Cancel answered it");
}

/// A question that opens over a focused Outline row takes the focus a
/// screen reader hears: the row is covered, so the safe answer has it.
#[test]
fn the_question_has_focus_over_a_focused_outline_row() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline)));
    let _ = ui.redraw();
    assert!(
        ui.runtime()
            .focused()
            .is_some_and(|id| id.is_under(&crate::outline::tree_id())),
        "a row has the panel's focus"
    );
    ui.app_mut().edit(|app| {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.commit();
    });
    ui.send(Message::File(crate::FileAction::New));
    let _ = ui.redraw();
    let model = ui.app().overlays.question.as_ref().expect("New asks").model();
    assert_eq!(
        ui.a11y_tree().focused().ui_id(),
        Some(&crate::overlays::access::answer_id(model.highlight)),
        "focus is on the safe answer, not the covered row"
    );
}

/// A runtime menu under help or a question is covered: it is not reported,
/// and a screen reader's Click on one of its items does nothing, so the
/// menu stays open (picking an item would close it). Each menu: the tile
/// menu, the probe menu, and Recent.
#[test]
fn a_covered_runtime_menu_is_not_reported_and_refuses_a_click() {
    for menu in ["tile menu", "probe menu", "recent"] {
        for cover in ["help", "question"] {
            let (_, mut ui) = with_each_small_overlay()
                .into_iter()
                .find(|(name, _)| *name == menu)
                .unwrap();
            let model = ui.app().menu_model().expect("the menu is open");
            if cover == "help" {
                ui.app_mut().overlays.help = Some(crate::help::Help::shortcuts());
            } else {
                ui.app_mut().edit(|app| {
                    app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
                    app.commit();
                });
                ui.send(Message::File(crate::FileAction::New));
                assert!(ui.app().overlays.question.is_some(), "New asks");
            }
            let _ = ui.redraw();
            let tree = ui.a11y_tree();
            assert!(
                !tree.has_part_under(&model.id),
                "under {cover}, the {menu} is not in the tree"
            );
            let node = ui.node_of(&model.items[0].id);
            let modules = ui.app().session.controller.graph().nodes().count();
            let _ = reader(&mut ui, request(Action::Click, node, None));
            assert!(
                ui.app().menu_model().is_some(),
                "under {cover}, the {menu} refused the click and stays open"
            );
            assert_eq!(
                ui.app().session.controller.graph().nodes().count(),
                modules,
                "under {cover}, the click on the {menu} changed nothing"
            );
        }
    }
}

/// While help is open over a menu's level, only help is reported: an
/// overlay under the one that owns the input is not.
#[test]
fn only_the_overlay_that_owns_the_input_is_reported() {
    use crate::overlays::{ContextMenu, Overlay};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().overlays.open(Overlay::Menu(ContextMenu::Tile {
        widget: None,
        cell: None,
        point: None,
        module: 4,
        at: Point::new(300.0, 300.0),
    }));
    ui.app_mut().overlays.help = Some(crate::help::Help::shortcuts());
    let _ = ui.redraw();
    // Help owns the input: its nodes come from its panel, and the menu
    // under it gives none.
    assert_eq!(
        ui.app().ours_overlay().map(|(_, _, id)| id),
        Some(crate::overlays::access::help_id())
    );
    let update = ui.a11y_update();
    let help = node(&update, ui.node_of(&crate::overlays::access::help_id()));
    assert!(!help.is_hidden() && help.is_modal());
    assert!(
        update.nodes.iter().all(|(_, node)| node.role() != Role::Menu),
        "the menu under help is left out"
    );
}

/// The menu key opens the selected tile's menu with the pointer anywhere,
/// but never under an overlay that owns the input, such as help.
#[test]
fn the_menu_key_opens_no_tile_menu_under_help() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let _ = ui.tap(Key::ContextMenu, Modifiers::NONE);
    assert_eq!(ui.app().overlays.tile_menu().map(|(module, _)| module), Some(4));
    ui.app_mut().overlays.close_tile_menu();
    ui.app_mut().overlays.help = Some(crate::help::Help::shortcuts());
    let _ = ui.redraw();
    let _ = ui.tap(Key::ContextMenu, Modifiers::NONE);
    assert!(ui.app().overlays.tile_menu().is_none(), "help keeps the key");
    assert!(ui.app().overlays.help.is_some());
}

/// Alt+Enter (Option+Return) opens the selected tile's menu as the menu
/// key does, through the window's own key path, so a laptop with no menu
/// key and F10 behind fn reaches it (ui-layer.md, section 6, rule 13).
#[test]
fn alt_enter_opens_the_selected_tiles_menu() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let _ = ui.tap(Key::Enter, Modifiers::ALT);
    assert_eq!(ui.app().overlays.tile_menu().map(|(module, _)| module), Some(4));
}

/// A tile's node offers ShowContextMenu, which opens the tile's menu at the
/// tile's top-left corner, as the menu key does. Under an open panel it
/// does nothing, as a right-click there does nothing.
#[test]
fn show_context_menu_on_a_tile_opens_its_menu() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let places = ui.places();
    let whole = ui.a11y_update();
    let tile = ui.node_of(&tile_id(4));
    assert!(node(&whole, tile).supports_action(Action::ShowContextMenu));
    let _ = reader(&mut ui, request(Action::ShowContextMenu, tile, None));
    let (module, at) = ui.app().overlays.tile_menu().expect("the tile's menu opened");
    assert_eq!(module, 4);
    let view = places.canvas.unwrap();
    let corner = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find(|t| t.id == 4)
        .map(|t| (t.bounds.x, t.bounds.y))
        .unwrap();
    // At the corner, kept inside the canvas as every tile menu is.
    let screen = view.camera.to_screen(Point::new(corner.0, corner.1));
    let b = view.bounds;
    let x = (b.x + screen.x).min(b.x + b.width - 140.0).max(b.x);
    let y = (b.y + screen.y).min(b.y + b.height - 36.0).max(b.y);
    assert!(
        (at.x - x).abs() < 0.01 && (at.y - y).abs() < 0.01,
        "{at:?} against ({x}, {y})"
    );

    ui.app_mut().overlays.close_tile_menu();
    ui.app_mut().overlays.help = Some(crate::help::Help::shortcuts());
    let _ = reader(&mut ui, request(Action::ShowContextMenu, tile, None));
    assert!(ui.app().overlays.tile_menu().is_none(), "nothing opens under a panel");
}

/// A tile menu opened from the keyboard, or by ShowContextMenu, starts on
/// its first item, so Enter picks at once and focus is on that item. One
/// opened by the pointer starts on none, with focus on the menu.
#[test]
fn a_menu_opened_by_key_starts_on_its_first_item() {
    let opened = |by_key: bool| {
        let mut ui = crate::ui_test::Ui::open("subtractive.ron");
        ui.send(Message::Canvas(CanvasEvent::TileMenu {
            widget: None,
            module: 4,
            at: Point::new(100.0, 100.0),
            area: Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)),
            cell: None,
            point: None,
            by_key,
        }));
        let _ = ui.redraw();
        // The tile menu is the runtime's (row 3d): its focus is in the
        // runtime's nodes.
        ui.read_runtime_nodes();
        let update = ui.a11y_update();
        let focus = ui.ui_id_of(update.focus);
        (
            ui.app().overlays.menu_highlight(),
            focus,
            ui.app().menu_model().unwrap(),
        )
    };
    let (highlight, focus, menu) = opened(true);
    assert_eq!(highlight, Some(0));
    assert_eq!(focus.as_ref(), Some(&menu.items[0].id), "focus on the first item");
    let (highlight, focus, menu) = opened(false);
    assert_eq!(highlight, None);
    assert_eq!(focus, Some(menu.id), "focus on the menu");

    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let _ = ui.a11y_update();
    let tile = ui.node_of(&tile_id(4));
    let _ = reader(&mut ui, request(Action::ShowContextMenu, tile, None));
    assert_eq!(
        ui.app().overlays.menu_highlight(),
        Some(0),
        "ShowContextMenu opens it by key"
    );
}

/// With the matrix holding the keys, a screen reader's Focus on a knob
/// gives the keys to the canvas, as a press on the canvas does: the next
/// arrow key steps the knob, and the matrix's chosen row stays where it was.
#[test]
fn focus_on_a_knob_takes_the_keys_from_the_matrix() {
    let mut ui = crate::ui_test::Ui::open("modulation.ron");
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Matrix)));
    let first = ui.app().session.controller.graph().assignments().next().unwrap().0;
    ui.send(Message::Matrix(crate::matrix::Event::Select(
        first,
        crate::matrix::Column::On,
    )));
    let _ = ui.redraw();
    assert!(ui.app().focus_in_matrix());
    let _ = ui.a11y_update();
    let filter = 4;
    let knob = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find(|tile| tile.id == filter)
        .and_then(|tile| tile.widgets.iter().position(|w| w.label.eq_ignore_ascii_case("cutoff")))
        .expect("the filter's Cutoff knob");
    let target = widget_node(&mut ui, filter, knob);
    let index = { param!(filter::SVF, "cutoff").index() };
    let cutoff = |app: &App| app.session.controller.graph().node(ModuleId(filter)).unwrap().params[index];
    let before = cutoff(ui.app());

    let _ = reader(&mut ui, request(Action::Focus, target, None));
    let _ = ui.redraw();
    assert!(!ui.app().focus_in_matrix(), "the canvas has the keys now");
    let _ = ui.tap(Key::Up, Modifiers::NONE);
    assert_ne!(cutoff(ui.app()), before, "the arrow stepped the knob");
    assert_eq!(
        ui.app().session.matrix.selected,
        Some(first),
        "the matrix's row is left as it was"
    );
}

/// With an inspector value field open, a screen reader's Focus on a knob
/// closes the field as a press on the canvas does: focus leaving commits
/// its draft (Brylie's decision, 2026-11-25), and the next arrow key steps
/// the knob.
#[test]
fn focus_on_a_knob_closes_a_text_field_as_a_press_does() {
    let (app, module, knob) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
    let _ = ui.redraw();
    let index = { param!(filter::SVF, "cutoff").index() };
    let field = ui.value_field(module, index);
    let _ = ui.move_to(field);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.typewrite("1234");
    assert!(ui.app().session.value_draft.is_some(), "a draft is typed");
    assert!(ui.app().focus.is_some());
    let cutoff = |app: &App| app.session.controller.graph().node(ModuleId(module)).unwrap().params[index];

    let _ = ui.a11y_update();
    let target = widget_node(&mut ui, module, knob);
    let _ = reader(&mut ui, request(Action::Focus, target, None));
    let _ = ui.redraw();
    assert!(
        ui.app().canvas_has_focus(),
        "the field is closed, and the canvas has the focus"
    );
    assert!(ui.app().session.value_draft.is_none(), "its draft is done with");
    assert!((cutoff(ui.app()) - 1234.0).abs() < 1.0, "and committed");
    let before = cutoff(ui.app());
    let _ = ui.tap(Key::Up, Modifiers::NONE);
    assert_ne!(cutoff(ui.app()), before, "the arrow stepped the knob");
}

/// The inspector is reported in every state it can show, not only for a
/// plain module: an unknown module, several modules, a mapped parameter,
/// the sources offered while adding a modulation, a module inside a
/// sub-patch (with its expose buttons), a Patch port tile, a slot, and a
/// stack with copies and spreads. In each, the panel's items exist, every
/// part but text has a name, and every part that acts sends something.
#[test]
fn every_inspector_state_is_reported_with_named_parts() {
    use crate::inspector::Inspector;
    use crate::panel_actions::messages;
    // Every item of the panel shown now, after a redraw.
    let check = |ui: &mut crate::ui_test::Ui, name: &str, want: fn(&Inspector) -> bool| {
        let _ = ui.redraw();
        assert!(
            want(&ui.app().inspector_model()),
            "{name}: the inspector shows the state"
        );
        // A variant the runtime draws gives its own nodes, whose names the
        // runtime checks as it lays them out (section 7, rule 2); its items
        // say what each part sends (`inspector/panel/routes.rs`).
        let tree = ui.a11y_update();
        if ui.app().inspector_ours() {
            let shown = match ui.app().inspector_model() {
                Inspector::Several(_) => Some(kudelma_ui_core::UiId::panel("inspector").with("several")),
                Inspector::PanelItem(rows) => Some(kudelma_ui_core::UiId::panel("inspector").with(rows.key.as_str())),
                Inspector::Port(port) => Some(crate::inspector::ids::panel(port.id)),
                Inspector::Patch(_) => Some(crate::inspector::ids::patch()),
                Inspector::Module(m) => Some(crate::inspector::ids::panel(m.id)),
                Inspector::Unknown(m) => Some(crate::inspector::ids::panel(m.id)),
                Inspector::Slot(s) => Some(crate::inspector::ids::panel(s.id)),
                _ => None,
            };
            ui.lay_out_panels();
            if let Some(shown) = shown {
                assert!(ui.runtime().bounds(&shown).is_some(), "{name}: the runtime lays it out");
            }
        }
        let items = crate::inspector::access::items(&ui.app().inspector_model());
        assert!(!items.is_empty() || name == "several", "{name}: the panel acts");
        let mut acting = 0;
        for item in items.iter().flat_map(crate::panel_actions::Item::walk) {
            let sends = [Action::Click, Action::Increment, Action::Decrement]
                .into_iter()
                .any(|action| !messages(item, action, None).is_empty())
                || !messages(item, Action::SetValue, Some(&ActionData::NumericValue(0.5))).is_empty()
                || !messages(item, Action::SetValue, Some(&ActionData::Value("1".into()))).is_empty();
            if item.click.is_some() || item.set_number.is_some() || item.set_text.is_some() {
                assert!(sends || !item.enabled, "{name}: {} sends something", item.id);
                acting += 1;
                // A part that acts is a named node of the runtime's tree.
                let node_id = ui.node_of(&item.id);
                let (_, shown) = tree
                    .nodes
                    .iter()
                    .find(|(id, _)| *id == node_id)
                    .unwrap_or_else(|| panic!("{name}: {} is in the tree", item.id));
                assert!(
                    shown.label().is_some_and(|label| !label.is_empty()),
                    "{name}: {} has a name",
                    item.id
                );
            }
        }
        assert!(
            acting > 0 || matches!(name, "several" | "port"),
            "{name}: something acts"
        );
    };

    // An unknown module.
    let (mut app, filter, _) = app_with_filter();
    let missing = ModuleId(100);
    app.session
        .controller
        .add_unknown_with_id(
            missing,
            kudelma_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: std::collections::BTreeMap::from([("amount".into(), kudelma_core::SavedValue::Number(0.5))]),
                ranges: std::collections::BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: vec!["amount".into()],
            },
        )
        .unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![missing.0])));
    check(&mut ui, "unknown", |m| matches!(m, Inspector::Unknown(_)));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![missing.0, filter])));
    check(&mut ui, "several", |m| matches!(m, Inspector::Several(_)));

    // A mapped parameter, and the sources offered while adding a modulation.
    let mut ui = crate::ui_test::Ui::open("modulation.ron");
    let cutoff = { param!(filter::SVF, "cutoff").index() };
    ui.app_mut()
        .session
        .controller
        .map_midi_param(
            kudelma_core::MidiControl {
                channel: 0,
                controller: 74,
            },
            ModuleId(4),
            param!(filter::SVF, "cutoff"),
        )
        .unwrap();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    check(&mut ui, "mapped", |m| matches!(m, Inspector::Module(_)));
    // Its options rows, then the Relative mode's, reached by stepping the
    // mode choice as a screen reader would.
    ui.send(Message::Learn(crate::learn::Message::MidiOptionsRows {
        module: 4,
        index: cutoff,
    }));
    check(&mut ui, "options", |m| matches!(m, Inspector::Module(_)));
    for _ in 0..2 {
        let mode = crate::inspector::access::items(&ui.app().inspector_model())
            .iter()
            .flat_map(crate::panel_actions::Item::walk)
            .find(|item| item.id.to_string().ends_with("midi/settings/mode"))
            .cloned()
            .expect("the mapping's mode");
        for message in messages(&mode, Action::Increment, None) {
            ui.send(message);
        }
    }
    check(&mut ui, "relative", |m| matches!(m, Inspector::Module(_)));
    assert!(
        crate::inspector::access::items(&ui.app().inspector_model())
            .iter()
            .flat_map(crate::panel_actions::Item::walk)
            .any(|item| item.id.to_string().ends_with("midi/settings/encoding")),
        "the Relative mode shows its encoding"
    );
    ui.send(Message::Modulation(crate::modulation::Message::Chooser(
        crate::inspector::chooser::Message::Toggle { tile: 4 },
    )));
    check(&mut ui, "adding", |m| matches!(m, Inspector::Module(_)));

    // Inside a sub-patch: a module with its expose buttons, a port tile,
    // and a slot.
    let mut ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    let svf = ui
        .app()
        .session
        .controller
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == filter::SVF.id)
        .map(|(id, _)| id)
        .expect("a filter inside the sub-patches");
    let level = ui.app().session.hierarchy.level_of(svf);
    let svf = svf.0;
    ui.app_mut().show_level(&level);
    let _ = ui.redraw();
    let tiles: Vec<u32> = ui.app().ui_snapshot().tiles.iter().map(|tile| tile.id).collect();
    assert!(tiles.contains(&svf), "the filter's level is shown");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![svf])));
    check(&mut ui, "inside", |m| matches!(m, Inspector::Module(_)));
    let port = tiles
        .iter()
        .copied()
        .find(|&tile| {
            ui.app_mut().session.selection = std::collections::BTreeSet::from([tile]);
            matches!(ui.app().inspector_model(), Inspector::Port(_))
        })
        .expect("a Patch port tile inside the Voice");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![port])));
    check(&mut ui, "port", |m| matches!(m, Inspector::Port(_)));
    let _ = ui.app_mut().send(Message::MakeSlot {
        module: svf,
        role: "core.role.filter".to_string(),
    });
    let slot = ui
        .app()
        .session
        .hierarchy
        .slot_of_part(ModuleId(svf))
        .expect("the filter is a part now")
        .0;
    ui.send(Message::Canvas(CanvasEvent::Select(vec![slot])));
    check(&mut ui, "slot", |m| matches!(m, Inspector::Slot(_)));

    // A stack with copies, members, and spreads.
    let mut ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    ui.send(Message::Mode(crate::modes::Message::SetMode {
        tile: 2,
        mode: kudelma_patch::modes::Mode::Stack,
    }));
    ui.send(Message::Mode(crate::modes::Message::SetCopies { tile: 2, copies: 3 }));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    check(&mut ui, "stack", |m| matches!(m, Inspector::SubPatch(_)));
    // A layer, which lists its members.
    ui.send(Message::Mode(crate::modes::Message::SetMode {
        tile: 2,
        mode: kudelma_patch::modes::Mode::Layer,
    }));
    check(&mut ui, "layer", |m| matches!(m, Inspector::SubPatch(_)));
    assert!(
        crate::inspector::access::items(&ui.app().inspector_model())
            .iter()
            .flat_map(crate::panel_actions::Item::walk)
            .any(|item| item.id.to_string().contains("/members/")),
        "the layer's members are reported"
    );
}

/// The harness with the library preference at `dir`, which holds a
/// sub-patch at `Voices/Voice.ron`, and the module browser open over it.
fn browser_ui(dir: &std::path::Path) -> crate::ui_test::Ui {
    std::fs::create_dir_all(dir.join("Voices")).unwrap();
    std::fs::write(
        dir.join("Voices/Voice.ron"),
        r#"Patch(version: 1, metadata: Metadata(name: "Voice"))"#,
    )
    .unwrap();
    let mut app = crate::tests::app();
    let mut preferences = app.rig.store.saved().clone();
    preferences.library = Some(dir.to_path_buf());
    let _ = app.rig.store.save(preferences);
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(Message::OpenBrowser);
    let _ = ui.redraw();
    assert!(ui.app().overlays.browser().is_some(), "the browser is open");
    ui
}

/// The node of the option for the row at `row` in the open browser. The
/// browser is the runtime's (row 5), so its nodes are read first.
fn browser_option(ui: &mut crate::ui_test::Ui, row: usize) -> NodeId {
    ui.read_runtime_nodes();
    let id = ui.app().overlays.browser().unwrap().model().rows[row].id.clone();
    ui.node_of(&id)
}

/// The module browser in the tree: a modal dialog whose search field has
/// the focus, with the highlighted row as its active descendant and as the
/// list box's selected option. Up and Down move the selection and leave
/// the focus in the field. Every part that acts is where the window drew
/// it.
#[test]
fn the_module_browser_is_reported_with_the_focus_in_its_field() {
    let dir = kudelma_test::TempDir::new("a11y-browser");
    let mut ui = browser_ui(&dir.0);
    let update = tree(&mut ui);
    let dialog = node(&update, ui.node_of(&crate::browser::browser_id()));
    assert_eq!(dialog.role(), Role::Dialog);
    assert!(dialog.is_modal());
    let field = ui.node_of(&crate::browser::search_id());
    assert_eq!(update.focus, field, "the search field has the focus");
    let first = browser_option(&mut ui, 0);
    assert_eq!(node(&update, field).active_descendant(), Some(first));
    assert_eq!(node(&update, first).is_selected(), Some(true));
    assert_eq!(node(&update, first).role(), Role::ListBoxOption);
    let list = node(&update, ui.node_of(&crate::browser::list_id()));
    assert_eq!(list.role(), Role::ListBox);
    assert_eq!(
        list.size_of_set(),
        Some(ui.app().overlays.browser().unwrap().model().rows.len())
    );
    // The runtime cuts what its list scrolls away out of each row's bounds
    // (section 7, rule 28), and says how far the list scrolls.
    assert!(list.scroll_y_max().is_some());
    // Every part that acts has its place, from the runtime's layout.
    assert!(node(&update, field).bounds().is_some());
    assert!(node(&update, first).bounds().is_some());

    ui.send(Message::Browser(crate::browser::Message::Key(
        crate::browser::Nav::Down,
    )));
    let _ = ui.redraw();
    let update = tree(&mut ui);
    let second = browser_option(&mut ui, 1);
    assert_eq!(update.focus, field, "the focus stays in the field");
    assert_eq!(node(&update, field).active_descendant(), Some(second));
    assert_eq!(node(&update, second).is_selected(), Some(true));
    assert_ne!(
        node(&update, first).is_selected(),
        Some(true),
        "the first is no longer selected"
    );
}

/// A screen reader's Click on a module's option adds it, as a press does.
#[test]
fn a_click_on_a_browser_option_adds_its_module() {
    let dir = kudelma_test::TempDir::new("a11y-browser-click");
    let mut ui = browser_ui(&dir.0);
    let before = ui.app().ui_snapshot().tiles.len();
    let _ = ui.places();
    let option = browser_option(&mut ui, 0);
    let ui_now = ui.now();
    act_at(&mut ui, request(Action::Click, option, None), ui_now);
    assert!(ui.app().overlays.browser().is_none(), "the browser closed");
    assert_eq!(ui.app().ui_snapshot().tiles.len(), before + 1);
}

/// ShowContextMenu on a library row opens its menu as a menu, with Insert
/// linked as the search field's active descendant: the focus stays in the
/// field (ui-layer.md, section 6, rule 8). A Click there inserts the
/// sub-patch linked. A module's option offers no menu.
#[test]
fn show_context_menu_on_a_library_row_opens_its_menu() {
    let dir = kudelma_test::TempDir::new("a11y-browser-menu");
    let mut ui = browser_ui(&dir.0);
    let row = ui
        .app()
        .overlays
        .browser()
        .unwrap()
        .model()
        .rows
        .iter()
        .position(|row| row.library)
        .expect("the library row");
    let update = tree(&mut ui);
    let module = browser_option(&mut ui, 0);
    assert!(!node(&update, module).supports_action(Action::ShowContextMenu));
    let option = browser_option(&mut ui, row);
    assert!(node(&update, option).supports_action(Action::ShowContextMenu));
    let id = ui.app().overlays.browser().unwrap().model().rows[row].id.clone();
    ui.a11y_action(&id, Action::ShowContextMenu);
    let update = tree(&mut ui);
    let item = ui.node_of(&crate::browser::insert_linked_id(&id));
    let field = ui.node_of(&crate::browser::search_id());
    assert_eq!(update.focus, field, "the focus stays in the field");
    assert_eq!(node(&update, field).active_descendant(), Some(item));
    assert_eq!(node(&update, item).role(), Role::MenuItem);
    assert!(node(&update, item).bounds().is_some());

    let before = ui.app().ui_snapshot().tiles.len();
    let ui_now = ui.now();
    act_at(&mut ui, request(Action::Click, item, None), ui_now);
    assert_eq!(ui.app().ui_snapshot().tiles.len(), before + 1, "inserted");
    assert!(ui.app().overlays.browser().is_none());
}

/// Help opened over the browser owns the input, so the browser is not
/// reported, and its options do not act.
#[test]
fn help_over_the_browser_hides_it() {
    let dir = kudelma_test::TempDir::new("a11y-browser-help");
    let mut ui = browser_ui(&dir.0);
    let _ = ui.places();
    let option = browser_option(&mut ui, 0);
    ui.send(Message::ShowHelp);
    let _ = ui.redraw();
    assert!(ui.app().overlays.help.is_some());
    let update = tree(&mut ui);
    assert!(
        update.nodes.iter().all(|(id, node)| *id != option || node.is_hidden()),
        "not reported"
    );
    let tiles = ui.app().ui_snapshot().tiles.len();
    let ui_now = ui.now();
    act_at(&mut ui, request(Action::Click, option, None), ui_now);
    assert_eq!(ui.app().ui_snapshot().tiles.len(), tiles, "inert");
}

/// Your patches in the tree, as its rows stream in: after each batch the
/// focus is still the search field, with no new focus to announce, the
/// selected row keeps its node, and the list's size is the rows shown.
#[test]
fn your_patches_follows_each_batch_without_moving_the_focus() {
    let library = kudelma_test::TempDir::new("a11y-patches-library");
    let source = kudelma_test::TempDir::new("a11y-patches-rows");
    for i in 0..9 {
        std::fs::write(
            source.0.join(format!("{i}.ron")),
            format!(
                r#"Patch(version: 1, metadata: Metadata(name: "Patch {i}", tags: ["t{}"]))"#,
                i % 3
            ),
        )
        .unwrap();
    }
    let mut app = crate::tests::app();
    let mut preferences = app.rig.store.saved().clone();
    preferences.library = Some(library.0.clone());
    let _ = app.rig.store.save(preferences);
    let mut ui = crate::ui_test::Ui::with_app(app);
    // Run so the focus the opening asks for is reported back, as the
    // window would report it.
    let _ = ui.deliver(Message::File(crate::FileAction::Browse));
    let _ = ui.redraw();
    let open = ui.app().patches_open;
    // Your patches is the runtime's (row 5b): its nodes are read first.
    let update = tree(&mut ui);
    let field = ui.node_of(&crate::patches::part_id("search"));
    assert_eq!(update.focus, field);

    let paths = crate::patches::patch_files(&source.0, &std::sync::atomic::AtomicBool::new(false));
    let mut selected: Option<(UiId, NodeId)> = None;
    for batch in paths.chunks(3) {
        let rows = batch.iter().map(|path| crate::patches::Row::read(path)).collect();
        ui.send(Message::Patches(crate::patches::Message::Found { open, rows }));
        let _ = ui.redraw();
        let update = tree(&mut ui);
        assert_eq!(update.focus, field, "the focus stays in the field");
        let model = ui.app().overlays.patches().unwrap().model().clone();
        let list = node(&update, ui.node_of(&crate::patches::part_id("list")));
        assert_eq!(list.size_of_set(), Some(model.rows.len()));
        let highlighted = model.rows[model.highlight.unwrap()].id.clone();
        let number = ui.node_of(&highlighted);
        assert_eq!(node(&update, number).is_selected(), Some(true));
        if let Some((id, before)) = &selected {
            assert_eq!(id, &highlighted, "the highlight stays on its patch");
            assert_eq!(*before, number, "and keeps its node");
        }
        selected = Some((highlighted, number));
    }
    // Every part that acts has its place, from the runtime's layout.
    let update = tree(&mut ui);
    for id in [
        crate::patches::part_id("close"),
        crate::patches::part_id("search"),
        crate::patches::part_id("author"),
    ] {
        let number = ui.node_of(&id);
        assert!(node(&update, number).bounds().is_some(), "`{id}` has its place");
    }
}

/// Each view and overlay for task 6's sweep: every state of
/// [`with_each_panel`], the chooser over Preferences, and the right
/// panel's two tabs with a tile selected.
fn with_every_view() -> Vec<(String, crate::ui_test::Ui)> {
    let mut all: Vec<(String, crate::ui_test::Ui)> = with_each_panel()
        .into_iter()
        .map(|(owner, ui)| (format!("{owner:?}"), ui))
        .collect();
    let (mut app, module, _) = app_with_filter();
    let _ = app.send(Message::Preferences(crate::settings::Message::Open));
    let _ = app.send(Message::Preferences(crate::settings::Message::ChooseLicence));
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.redraw();
    all.push(("chooser over Preferences".to_string(), ui));
    for tab in [crate::matrix::Tab::Inspector, crate::matrix::Tab::Matrix] {
        let (mut app, _, _) = app_with_filter();
        let _ = app.send(Message::Canvas(CanvasEvent::Select(vec![module])));
        app.right_tab = tab;
        let mut ui = crate::ui_test::Ui::with_app(app);
        let _ = ui.redraw();
        all.push((format!("{tab:?} tab, a tile selected"), ui));
    }
    all
}

/// Task 6, in every view and overlay: every node that offers an action has
/// a role, a name, and a place, and every node with bounds lies inside the
/// window.
/// A part scrolled out of view keeps its real bounds, under a node that
/// cuts it off (section 7, rule 7), so what is checked is the part that
/// shows: its bounds cut by each such node above it.
#[test]
fn every_view_names_its_acting_parts_and_keeps_them_in_the_window() {
    let window = accesskit::Rect {
        x0: 0.0,
        y0: 0.0,
        x1: f64::from(crate::ui_test::WINDOW.width),
        y1: f64::from(crate::ui_test::WINDOW.height),
    };
    let cut = |a: accesskit::Rect, b: accesskit::Rect| accesskit::Rect {
        x0: a.x0.max(b.x0),
        y0: a.y0.max(b.y0),
        x1: a.x1.min(b.x1),
        y1: a.y1.min(b.y1),
    };
    for (name, mut ui) in with_every_view() {
        let update = ui.a11y_update();
        let parent: std::collections::HashMap<NodeId, NodeId> = update
            .nodes
            .iter()
            .flat_map(|(id, node)| node.children().iter().map(move |child| (*child, *id)))
            .collect();
        let of = |id: NodeId| update.nodes.iter().find(|(n, _)| *n == id).map(|(_, node)| node);
        for (id, node) in &update.nodes {
            let acts = [
                Action::Click,
                Action::Increment,
                Action::Decrement,
                Action::SetValue,
                Action::ShowContextMenu,
            ]
            .into_iter()
            .any(|action| node.supports_action(action));
            if acts && !node.is_hidden() {
                assert_ne!(node.role(), Role::Unknown, "{name}: node {id:?}");
                // A link in help's text is drawn inside one widget, so it
                // has no place of its own (a phase 1 gap).
                assert!(
                    node.bounds().is_some() || node.role() == Role::Link,
                    "{name}: {:?} {:?} has no place in the window",
                    ui.ui_id_of(*id),
                    node.role()
                );
                assert!(
                    node.label().is_some_and(|label| !label.is_empty()),
                    "{name}: {:?} {:?} has a name",
                    ui.ui_id_of(*id),
                    node.role()
                );
            }
            if let Some(mut bounds) = node.bounds()
                && !node.is_hidden()
            {
                let mut above = parent.get(id).copied();
                while let Some(up) = above {
                    if let Some(clip) = of(up).filter(|n| n.clips_children()).and_then(|n| n.bounds()) {
                        bounds = cut(bounds, clip);
                    }
                    above = parent.get(&up).copied();
                }
                if bounds.x0 >= bounds.x1 || bounds.y0 >= bounds.y1 {
                    continue; // scrolled out of view
                }
                let inside = bounds.x0 >= window.x0 - 0.5
                    && bounds.y0 >= window.y0 - 0.5
                    && bounds.x1 <= window.x1 + 0.5
                    && bounds.y1 <= window.y1 + 0.5;
                assert!(
                    inside,
                    "{name}: {:?} at {bounds:?} is outside the window",
                    ui.ui_id_of(*id)
                );
            }
        }
    }
}

/// Task 6, in every view and overlay: a build with nothing changed sends
/// nothing, after the first one sent the whole tree.
#[test]
fn every_view_sends_nothing_when_nothing_changed() {
    for (name, mut ui) in with_every_view() {
        ui.reader_starts();
        assert!(!sent(&mut ui).is_empty(), "{name}: the first build is sent");
        assert_eq!(sent(&mut ui), Vec::new(), "{name}: nothing changed, so nothing is sent");
    }
}

/// The licence chooser over Preferences is reported alone, as a dialog
/// named by its title with no description: Preferences is not reported,
/// and its parts do nothing. The focus is on the first question. After
/// Use, Preferences is reported again with the new default, and the focus
/// is back on Choose, which opened the chooser, though the Click never
/// moved the focus there (patch-metadata.md, Keys; the WAI-ARIA modal
/// dialog pattern).
#[test]
fn the_chooser_over_preferences_hides_it_until_it_closes() {
    use crate::licence_chooser::panel::{button_id, licence_id, question_id};
    use crate::settings::panel::part_id;
    use crate::settings::preferences_id;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.app_mut().send(Message::Preferences(crate::settings::Message::Open));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&preferences_id()).role(), accesskit::Role::Dialog);
    // Taken while Preferences is shown, for a screen reader that acts on
    // what it last read.
    let activity = ui.node_of(&part_id("activity"));
    let choose = part_id("licence").with("choose");
    // A screen reader's Click need not move the focus first: it stays on
    // Close, and the chooser still gives it back to Choose, which opened it.
    let close = crate::settings::panel::close_id();
    ui.a11y_action(&close, Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&close));
    ui.a11y_action(&choose, Action::Click);

    let tree = ui.a11y_tree();
    let dialog = tree.node_by_id(&licence_id());
    assert_eq!(dialog.role(), accesskit::Role::Dialog);
    assert_eq!(dialog.name(), Some("Default licence for new patches"));
    assert_eq!(dialog.description(), None, "nothing stands before the first question");
    assert!(!tree.has_part_under(&preferences_id()), "only the chooser");
    assert_eq!(
        tree.focused().ui_id(),
        Some(&question_id("changes")),
        "the first question has the focus"
    );
    let before = ui.app().rig.store.saved().show_activity;
    let _ = reader(&mut ui, request(Action::Click, activity, None));
    assert_eq!(ui.app().rig.store.saved().show_activity, before, "Preferences is inert");

    choose_in_chooser(&mut ui, "changes", 3);
    ui.a11y_action(&button_id("use"), Action::Click);
    assert!(ui.app().overlays.chooser.is_none(), "Use closed it");
    assert!(ui.app().rig.store.saved().licence.is_some(), "the default is set");
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&preferences_id()).role(),
        accesskit::Role::Dialog,
        "Preferences is back"
    );
    assert_eq!(tree.focused().ui_id(), Some(&choose), "the focus is back on Choose");
    assert_ne!(tree.node_by_id(&part_id("licence")).value(), Some("No default"));
}

/// Chooses answer `index` of the licence chooser's question `question`
/// from its select: Focus, then Down opens the list, on the chosen answer
/// if any, Home goes to the first, Down moves the highlight, and Enter
/// chooses.
fn choose_in_chooser(ui: &mut crate::ui_test::Ui, question: &str, index: usize) {
    use kudelma_ui_core::{Key, Modifiers};
    ui.a11y_action(&crate::licence_chooser::panel::question_id(question), Action::Focus);
    for key in std::iter::once(Key::Down)
        .chain(std::iter::once(Key::Home))
        .chain(std::iter::repeat_n(Key::Down, index))
    {
        ui.tap(key, Modifiers::NONE);
        let _ = ui.redraw();
    }
    ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
}

/// The chooser opened from the patch's details sets the patch's licence
/// and marks the patch unsaved. Patch details are not undo steps
/// (patch-metadata.md), and a default licence is a preference, so neither
/// adds one.
#[test]
fn a_licence_from_the_chooser_adds_no_undo_step() {
    use crate::licence_chooser::panel::button_id;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let before = ui.app().session.document.info().license.clone();
    let steps = ui.app().session.edits.history.len();
    let _ = ui
        .app_mut()
        .send(Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
    let _ = ui.redraw();
    choose_in_chooser(&mut ui, "changes", 2);
    choose_in_chooser(&mut ui, "commercial", 0);
    ui.a11y_action(&button_id("use"), Action::Click);
    assert_ne!(ui.app().session.document.info().license, before, "the licence is set");
    assert!(ui.app().session.document.info_unsaved());
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");

    let _ = ui.app_mut().send(Message::Preferences(crate::settings::Message::Open));
    let _ = ui
        .app_mut()
        .send(Message::Preferences(crate::settings::Message::ChooseLicence));
    let _ = ui
        .app_mut()
        .send(Message::Licence(crate::licence_chooser::Message::Answer(
            crate::licence_chooser::Answer::GiveUp,
        )));
    let _ = ui
        .app_mut()
        .send(Message::Licence(crate::licence_chooser::Message::Use));
    assert!(ui.app().rig.store.saved().licence.is_some());
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps,
        "a preference is not an undo step"
    );
}

/// Task 6's round trip: a screen reader's action on an overlay that edits
/// the patch goes through `App::update` as one undo step, which one Undo
/// takes back. Here, a Click on the module browser's first option.
#[test]
fn an_overlay_edit_is_one_undo_step() {
    let dir = kudelma_test::TempDir::new("a11y-browser-undo");
    let mut ui = browser_ui(&dir.0);
    let before = ui.app().ui_snapshot().tiles.len();
    let steps = ui.app().session.edits.history.len();
    let _ = ui.places();
    let option = browser_option(&mut ui, 0);
    let ui_now = ui.now();
    act_at(&mut ui, request(Action::Click, option, None), ui_now);
    assert_eq!(ui.app().ui_snapshot().tiles.len(), before + 1);
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one step");
    let _ = ui.app_mut().send(Message::Undo);
    assert_eq!(ui.app().ui_snapshot().tiles.len(), before, "one Undo takes it back");
}

/// Task 6 in Preferences: one change sends the nodes it changed and no
/// others. Turning activity on changes its check box. The status line
/// says so too, but it is under Preferences, so a screen reader does not get
/// the new words until Preferences closes (rule 7); only its new place may
/// go, hidden.
#[test]
fn one_change_in_preferences_sends_only_what_changed() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.app_mut().send(Message::Preferences(crate::settings::Message::Open));
    let _ = ui.redraw();
    ui.reader_starts();
    let _ = sent(&mut ui);
    let on = ui.app().rig.store.saved().show_activity;
    let last_sent = ui.app().alerts.status().to_string();
    let _ = ui
        .app_mut()
        .send(Message::Preferences(crate::settings::Message::Activity(!on)));
    assert_ne!(ui.app().alerts.status(), last_sent, "the status line changed");
    let changes = sent(&mut ui);
    assert_eq!(changes.len(), 1, "one update: {changes:?}");
    let changes = &changes[0];
    let activity = ui.node_of(&crate::settings::panel::part_id("activity"));
    let others: Vec<&accesskit::Node> = changes
        .nodes
        .iter()
        .filter(|(id, _)| *id != activity)
        .map(|(_, node)| node)
        .collect();
    assert!(sent_ids(changes).contains(&activity), "the check box");
    // The status line that says what changed is under Preferences: it goes
    // only for its new place in the bar, hidden, and nothing of it says the
    // new words.
    let now_says = ui.app().alerts.status();
    for node in others {
        assert!(node.is_hidden(), "only what is covered: {node:?}");
        let bar = node.role() == accesskit::Role::Group && node.label() == Some("Status bar");
        let line = matches!(node.role(), accesskit::Role::Status | accesskit::Role::Label);
        assert!(bar || line, "only the status line: {node:?}");
        for words in [node.label(), node.value()] {
            assert_ne!(words, Some(now_says), "it waits under cover: {node:?}");
        }
    }
}

/// A message posted with `App::post` runs on the next turn (no nested
/// updates, section 2): a screen reader's Click on the Outline tab posts
/// the tab's message, which runs after the request's turn.
#[test]
fn a_posted_message_runs_on_the_next_turn() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.reader_starts();
    let _ = ui.a11y_update();
    let tab = ui.node_of(&crate::tabs::tab_id(crate::matrix::Tab::Outline));
    let log = reader(&mut ui, request(Action::Click, tab, None));
    let item = format!(
        "{:?}",
        Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline))
    );
    let posted = log.iter().position(|message| format!("{message:?}") == item);
    assert!(posted.is_some(), "the tab's message ran: {log:?}");
}

/// A surface control bound to an empty slot is a disabled slider: its
/// label, the reason as its description, and no actions, so a screen
/// reader neither moves nor focuses it, and focus left on it goes to its
/// tile (sub-patches.md, Empty slots).
#[test]
fn a_control_bound_to_an_empty_slot_is_disabled_and_says_why() {
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app_with_text(
        r#"Patch(
    version: 1,
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1"))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 9, param: "cutoff")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)"#,
    ));
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == 2).expect("the Voice tile");
    let reason = tile.widgets[0].inert.clone().expect("the control is inert");
    let update = tree(&mut ui);
    let found = node(&update, widget_node(&mut ui, 2, 0));
    assert_eq!(found.role(), Role::Slider);
    assert_eq!(found.label(), Some("cutoff"));
    assert_eq!(found.description(), Some(reason.as_str()));
    assert!(found.is_disabled());
    for action in [
        Action::Focus,
        Action::Increment,
        Action::Decrement,
        Action::SetValue,
        Action::Click,
    ] {
        assert!(!found.supports_action(action), "{action:?}");
    }
    // Focus the canvas left on it goes to the tile.
    ui.send(Message::Canvas(CanvasEvent::FocusChanged(Some((2, 0)))));
    let tile = ui.node_of(&tile_id(2));
    assert_eq!(tree(&mut ui).focus, tile);
}

/// An inert control keeps the role a live control of its kind has, so
/// the role does not change under a screen reader's focus when its slot
/// fills: a toggle is a switch, a select a combo box (sub-patches.md,
/// Empty slots).
#[test]
fn an_inert_control_keeps_the_role_of_its_kind() {
    use kudelma_canvas::WidgetViewKind;
    use kudelma_ui::access::Role;
    let role = crate::canvas::access::control_role;
    assert_eq!(role(&WidgetViewKind::Knob { steps: 0 }), Role::Slider);
    assert_eq!(
        role(&WidgetViewKind::Toggle {
            letter: None,
            name: kudelma_canvas::NameSide::Above
        }),
        Role::Switch
    );
    assert_eq!(role(&WidgetViewKind::Button), Role::Button);
    assert_eq!(
        role(&WidgetViewKind::Select {
            icons: Vec::new(),
            held: &[],
            name: kudelma_canvas::NameSide::Above,
            options: Vec::new(),
            app: None
        }),
        Role::ComboBox
    );
}

/// A screen reader that starts takes the window's scale, so the first
/// tree's bounds are in the window's physical pixels (rule 8).
#[test]
fn a_screen_reader_takes_the_windows_scale() {
    let (mut app, _, _) = app_with_filter();
    let (sender, _inbox) = std::sync::mpsc::channel();
    let waker = kudelma_ui::Waker::new(sender, std::sync::Arc::new(|| {}));
    let mut window = kudelma_ui::WindowState::new(kudelma_ui_core::Size::new(1440.0, 900.0));
    window.scale = 2.0;
    let cx = kudelma_ui::Context::new(std::time::Instant::now(), &waker, None, window);
    let _ = app.update(Message::A11y(Event::Activated), &cx);
    assert!(app.a11y.is_active());
    assert_eq!(app.window_scale, 2.0);
}

/// The canvas's open editor owns accessibility focus and reports its current draft and caret.
#[test]
fn typed_value_field_reports_its_draft_selection_and_returns_focus_to_the_knob() {
    use crate::ui_test::key_press;
    use kudelma_ui_core::{Key, Modifiers};
    let (mut ui, module, _) = ui_with_filter();
    let point = ui.control(module, "cutoff");
    ui.move_to(point);
    ui.press();
    ui.release();
    let control = ui.a11y_tree().focused().node_id();
    ui.tap(Key::Enter, Modifiers::NONE);
    let tree = ui.a11y_update();
    let field = node(&tree, tree.focus);
    assert_eq!(field.role(), Role::TextInput);
    assert_eq!(field.label(), Some("Cutoff value"));
    let shown = field.value().unwrap();
    let selection = field.text_selection().unwrap();
    assert_eq!(selection.anchor.character_index, 0);
    assert_eq!(selection.focus.character_index, shown.chars().count());
    assert_eq!(node(&tree, selection.focus.node).role(), Role::TextRun);
    ui.step(&[key_press(Key::Character('6'), Modifiers::NONE, Some("6"), false)]);
    let tree = ui.a11y_update();
    let field = node(&tree, tree.focus);
    assert_eq!(field.value(), Some("6"));
    assert_eq!(field.text_selection().unwrap().focus.character_index, 1);
    ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(ui.a11y_tree().focused().node_id(), control);
    assert_eq!(ui.a11y_tree().focused().role(), Role::Slider);
}

/// The canvas describes the same neighbours as the outline and links outputs to their inputs.
#[test]
fn canvas_ports_and_tiles_report_the_outline_connections() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let tree_update = ui.a11y_update();
    let filter = ui.node_of(&tile_id(4));
    let lowpass = ui.node_of(&tile_id(4).with("output").with("low_pass"));
    let amplifier = ui.node_of(&tile_id(8).with("input").with("in"));
    let scope = ui.node_of(&tile_id(11).with("input").with("in"));
    let words = node(&tree_update, filter).description().unwrap();
    assert!(
        ui.app()
            .outline_rows()
            .iter()
            .any(|row| row.name == format!("Multimode Filter. {words}"))
    );
    let port = node(&tree_update, lowpass);
    assert_eq!(port.controls(), [amplifier, scope]);
    assert!(port.description().unwrap().contains("To Amplifier In and Scope In"));
    assert!(node(&tree_update, amplifier).controls().is_empty());
}

/// The Delay's face says its spoken line, named for its mode, and the
/// tile no longer repeats it after its neighbours; no decorative preview
/// is left (delay-effect.md, When the face is built).
#[test]
fn the_delays_face_says_its_line_and_its_tile_does_not() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.app_mut().process(4_800);
    pump_lights(&mut ui);
    let words = delay_face_words(&mut ui);
    let spoken = "469 ms, a dotted eighth. Feedback 55%, 12 echoes above minus 60 dB.";
    assert!(words.starts_with(spoken), "{words}");
    let tile = delay_words(&mut ui, 7);
    assert!(words.len() > spoken.len() && !tile.contains("12 echoes"), "{tile}");
    let tree_update = ui.a11y_update();
    assert!(
        !tree_update.nodes.iter().any(|(_, n)| n.label() == Some("Repeats")),
        "the decorative preview is gone"
    );
}

/// The Reverb's face says its settings and that it shows the left side,
/// and its tile still names its neighbours (reverb.md, Panel; module-faces.md,
/// The taps face, Stereo).
#[test]
fn a_reverb_face_says_its_settings_and_the_side_it_shows() {
    let mut ui = crate::ui_test::Ui::open("hall-pluck.ron");
    let tree_update = ui.a11y_update();
    let reverb = ui.node_of(&tile_id(9));
    let words = node(&tree_update, reverb).description().unwrap().to_string();
    assert!(words.contains("Amplifier"), "the neighbours: {words}");
    let tree = ui.a11y_tree();
    let face = tree.node("Reverb taps, Hall mode");
    let said = face.description().expect("a description").to_string();
    assert!(said.contains("Decay 3.5 s, pre-delay 30.0 ms, size 70%."), "{said}");
    assert!(said.contains("Left side shown."), "{said}");
}

/// The Bit Reducer's tile says its module's own spoken line, not its face's,
/// after its neighbours, with the Output at -3 dB left out as the
/// spec's line leaves it (shapers.md, rule 26).
#[test]
fn a_bit_reducer_tile_says_its_spoken_line_after_its_neighbours() {
    let mut ui = crate::ui_test::Ui::open("crushed-drums.ron");
    let tree_update = ui.a11y_update();
    let reducer = ui.node_of(&tile_id(18));
    let words = node(&tree_update, reducer).description().unwrap().to_string();
    let spoken = "Bit Reducer. 6 bits at 8 kHz, jitter 0%, mix 100%.";
    assert!(words.ends_with(spoken), "{words}");
    let line = words.find(spoken).expect("the spoken line is in the description");
    assert!(line > 0, "the neighbours come first: {words}");
    assert!(words[..line].contains("Mixer"), "{words}");
}

/// The Ring Modulator's tile, whose face is not built yet, says its
/// spoken line after its neighbours: the mix in words, then its own sine
/// (shapers.md, rule 34).
#[test]
fn a_ring_modulator_tile_says_its_spoken_line_after_its_neighbours() {
    let mut ui = crate::ui_test::Ui::open("ring-pad.ron");
    let tree_update = ui.a11y_update();
    for (id, spoken) in [
        (4, "Ring Modulator, AM mix. Own sine 5 Hz."),
        (5, "Ring Modulator, 40% ring mix. Own sine 740 Hz."),
    ] {
        let ring = ui.node_of(&tile_id(id));
        let words = node(&tree_update, ring).description().unwrap().to_string();
        assert!(words.ends_with(spoken), "{words}");
        let line = words.find(spoken).expect("the spoken line is in the description");
        assert!(line > 0, "the neighbours come first: {words}");
    }
}

/// A cabled module with nothing on its panel says its neighbours first,
/// then what it is, and never its name twice (module-faces.md, A module
/// with nothing to show; canvas-accessibility.md, rule 19).
#[test]
fn an_empty_panels_tile_says_its_neighbours_then_what_it_is() {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let lfo = c.add_module(&lfo::LFO).unwrap();
    let delay1 = c.add_module(&io::UNIT_DELAY).unwrap();
    c.connect_ports(lfo, output!(lfo::LFO, "out"), delay1, input!(io::UNIT_DELAY, "in"))
        .unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let tree = ui.a11y_tree();
    let tile = tree.node_by_id(&tile_id(delay1.0));
    let words = tile.description().expect("a description").to_string();
    let about = words.find(io::UNIT_DELAY.description).expect("what it is");
    let neighbour = words.find("LFO").expect("its neighbour");
    assert!(neighbour < about, "the neighbours come first: {words}");
    let name = tile.name().expect("its name").to_string();
    assert!(!words.contains(&name), "its name is not said again: {words}");
}

/// Sends the lights on screen as the light thread reads them now, draws,
/// and waits out the 250 ms a live value waits for its build: the display
/// values reach the panel values only this way.
fn pump_lights(ui: &mut crate::ui_test::Ui) {
    if let Some(watch) = ui.app().watched_lights() {
        ui.send(Message::Lights(watch.read()));
    }
    let _ = ui.redraw();
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
}

/// The Delay tile's description in the tree built now.
fn delay_words(ui: &mut crate::ui_test::Ui, tile: u32) -> String {
    let tree_update = ui.a11y_update();
    let delay = ui.node_of(&tile_id(tile));
    node(&tree_update, delay).description().unwrap().to_string()
}

/// The description of the Delay's face, "Delay taps, Tape mode", in the whole
/// tree, wherever its tile is.
fn delay_face_words(ui: &mut crate::ui_test::Ui) -> String {
    let tree = ui.a11y_tree();
    let face = tree.node("Delay taps, Tape mode");
    face.description().expect("a description").to_string()
}

/// The face says a new note at once: its words come from the time the
/// Delay moves to, the same function as its stems, not from a light
/// reading (module-faces.md, The stems).
#[test]
fn the_delays_face_says_a_new_note_at_once() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.reader_starts();
    ui.app_mut().process(4_800);
    pump_lights(&mut ui);
    let before = delay_face_words(&mut ui);
    assert!(before.contains("469 ms, a dotted eighth."), "{before}");
    let note = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(7))
        .map(|_| param!(fx::delay::DELAY, "note").index())
        .expect("the Delay's note");
    // "1/4", a quarter note: 625 ms at 96 BPM.
    ui.app_mut().set_param(7, note, 12.0);
    let _ = ui.redraw();
    let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
    let after = delay_face_words(&mut ui);
    assert!(after.contains("625 ms, a quarter."), "{after}");
}

/// A Delay whose tile is off screen still says its line with its time: its
/// face's node is in the tree wherever the tile is (module-faces.md, A face
/// on a tile).
#[test]
fn a_delay_off_screen_says_its_time() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    ui.app_mut().process(4_800);
    pump_lights(&mut ui);
    let words = delay_face_words(&mut ui);
    assert!(words.contains("469 ms, a dotted eighth."), "{words}");
}

/// A Delay in an Effect slot says its line on the slot's tile, which draws
/// its panel and so its face (canvas-accessibility.md, rule 19).
#[test]
fn a_delay_in_a_slot_says_its_spoken_line() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.send(Message::MakeSlot {
        module: 7,
        role: "core.role.effect".to_string(),
    });
    ui.app_mut().process(4_800);
    pump_lights(&mut ui);
    let words = delay_face_words(&mut ui);
    assert!(
        words.contains("469 ms, a dotted eighth. Feedback 55%, 12 echoes above minus 60 dB."),
        "{words}"
    );
}

/// The runtime's nodes keep their IDs through every tree built from one
/// reading of them. A build drops each ID it was not asked for, and the
/// runtime's are numbered only when its nodes are read, so a second build
/// before the next reading once lost them all: a screen reader's request
/// on an inspector part then found no part.
#[test]
fn the_runtimes_nodes_keep_their_ids_through_two_builds() {
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
    let _ = ui.redraw();
    ui.read_runtime_nodes();
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
    let slider = crate::inspector::ids::part(&row, "value");
    for build in 0..2 {
        let update = ui.a11y_update();
        assert!(
            update
                .nodes
                .iter()
                .any(|(node, _)| ui.ui_id_of(*node).as_ref() == Some(&slider)),
            "build {build}: the slider's node has no UI ID"
        );
    }
}

/// `locate` finds a canvas part with no screen reader listening: it builds
/// the canvas's nodes itself, with the builder the canvas uses
/// (`canvas/access.rs`), so a script finds a control where the screen reader
/// would, while the canvas gives the runtime no nodes at all.
#[test]
fn locate_finds_a_canvas_part_with_no_screen_reader() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    assert!(
        !ui.app().a11y.nodes_wanted(),
        "no screen reader, and no test read the tree"
    );
    // Where the canvas draws the knob, in the window.
    let world = ui.control_bounds(4, "cutoff");
    let drawn = ui.canvas().rect_to_window(world);
    let places = ui.places();
    let found = ui
        .app()
        .a11y_bounds(&tile_id(4).with("param").with("cutoff"), &places)
        .expect("locate finds the knob");
    assert!(
        (found.x - drawn.x).abs() < 0.5
            && (found.y - drawn.y).abs() < 0.5
            && (found.width - drawn.width).abs() < 0.5
            && (found.height - drawn.height).abs() < 0.5,
        "{found:?} against {drawn:?}"
    );
    assert_eq!(
        ui.app().a11y_bounds(&tile_id(4).with("param").with("nothing"), &places),
        None,
        "a name the canvas has no part for"
    );
}

/// The window narrowed so the filter's tile crosses the canvas's right
/// edge, as the recorder's view 32 shows it.
fn filter_past_the_edge() -> crate::ui_test::Ui {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.resize(900.0, 800.0);
    let _ = ui.redraw();
    ui
}

/// True when the tile `module` lies wholly inside the canvas on screen,
/// by the camera: its node's bounds are cut by the canvas, so they cannot
/// tell.
fn tile_shown(ui: &mut crate::ui_test::Ui, module: u32) -> bool {
    let view = ui.canvas();
    let world = ui.app().session.scene.module(module).expect("the tile").bounds();
    let start = view.camera.to_screen(world.position());
    let end = view
        .camera
        .to_screen(Point::new(world.x + world.width, world.y + world.height));
    start.x >= -0.5 && start.y >= -0.5 && end.x <= view.bounds.width + 0.5 && end.y <= view.bounds.height + 0.5
}

/// A screen reader's Focus on view 32's cut-off Cutoff knob pans the least
/// distance that shows the filter's whole tile, so the knob's node then
/// reports its real bounds, not cut by the canvas's edge, and the zoom
/// stays (canvas-accessibility.md, rule 38).
#[test]
fn focus_on_a_cut_knob_pans_its_tile_into_view() {
    let mut ui = filter_past_the_edge();
    assert!(!tile_shown(&mut ui, 4), "the tile crosses the edge");
    let before = ui.canvas().camera;
    let cutoff = tile_id(4).with("param").with("cutoff");
    ui.a11y_action(&cutoff, Action::Focus);
    let _ = ui.redraw();
    let after = ui.canvas().camera;
    assert_ne!(after.origin, before.origin, "the camera panned");
    assert_eq!(after.zoom, before.zoom, "and did not zoom");
    assert!(tile_shown(&mut ui, 4), "the whole tile shows");
    let knob = ui
        .a11y_tree()
        .node_by_id(&cutoff)
        .bounds()
        .expect("the knob has bounds");
    assert!(knob.x1 > knob.x0 && knob.y1 > knob.y0, "real bounds: {knob:?}");
}

/// Tab onto a tile past the canvas's edge pans it into view; a pointer
/// press on that tile's knob pans nothing (rules 38 and 39).
#[test]
fn tab_onto_a_cut_tile_pans_and_a_press_does_not() {
    let mut ui = filter_past_the_edge();
    let before = ui.canvas().camera;
    let point = ui.control(4, "cutoff");
    ui.move_to(point);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    assert_eq!(ui.canvas().camera, before, "a press pans nothing");

    let mut ui = filter_past_the_edge();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![3])));
    let _ = ui.redraw();
    ui.tap(Key::Tab, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), [4]);
    assert!(tile_shown(&mut ui, 4), "Tab brought the tile into view");
}

/// The canvas holds the runtime's focus exactly while it has a part to
/// hold the keys, and the tree reports the focus on that part: the tile
/// Tab selects, a control a screen reader focuses, the value field Enter
/// opens on it, and a port. The canvas rings its part itself, so the
/// runtime draws no ring around the whole canvas. With no part left, the
/// focus goes, so Shift+Tab from nothing reaches the runtime's last stop
/// (ui-layer.md, section 6, rule 2; section 9, rule 6).
#[test]
fn the_canvas_holds_the_focus_while_it_has_a_part() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let canvas = canvas_id();
    let reported = |ui: &mut crate::ui_test::Ui| ui.a11y_tree().focused().ui_id().cloned();

    ui.tap(Key::Tab, Modifiers::NONE);
    ui.redraw();
    let selected = *ui.app().session.selection.iter().next().expect("Tab selected a tile");
    assert_eq!(ui.runtime().focused(), Some(&canvas));
    assert_eq!(reported(&mut ui), Some(tile_id(selected)), "the tile, not the window");
    assert_eq!(ui.runtime().focus_ring(), None, "the canvas rings its tile itself");

    let cutoff = tile_id(4).with("param").with("cutoff");
    ui.a11y_action(&cutoff, Action::Focus);
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&canvas));
    assert_eq!(reported(&mut ui), Some(cutoff.clone()));

    ui.tap(Key::Enter, Modifiers::NONE);
    ui.redraw();
    assert_eq!(
        reported(&mut ui),
        Some(cutoff.clone().with("field")),
        "the open value field"
    );
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.redraw();

    let port = tile_id(4).with("input").with("in");
    ui.a11y_action(&port, Action::Focus);
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&canvas));
    assert_eq!(reported(&mut ui), Some(port));

    // Escape lets the control go, then the selection: no part is left.
    ui.a11y_action(&cutoff, Action::Focus);
    ui.redraw();
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.tap(Key::Escape, Modifiers::NONE);
    ui.redraw();
    assert!(ui.app().session.selection.is_empty());
    assert_eq!(ui.runtime().focused(), None, "the canvas let the focus go");
    assert_eq!(reported(&mut ui), Some(window_id()));
}

/// A listening screen reader is sent each move of the focus inside the
/// canvas, tile to tile and onto a control, though the app's copy of the
/// focus stays the canvas through them all (`canvas::focus_stop`).
#[test]
fn a_reader_is_sent_each_focus_move_inside_the_canvas() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.reader_starts();
    let _ = sent(&mut ui);
    let mut seen = Vec::new();
    for _ in 0..3 {
        ui.tap(Key::Tab, Modifiers::NONE);
        let module = *ui.app().session.selection.iter().next().expect("a tile");
        let tile = ui.node_of(&tile_id(module));
        let updates = sent(&mut ui);
        assert!(
            updates.iter().any(|update| update.focus == tile),
            "the move to tile {module} was sent"
        );
        seen.push(module);
    }
    seen.dedup();
    assert_eq!(seen.len(), 3, "three tiles: {seen:?}");
    let cutoff = tile_id(4).with("param").with("cutoff");
    ui.a11y_action(&cutoff, Action::Focus);
    let knob = ui.node_of(&cutoff);
    assert!(
        sent(&mut ui).iter().any(|update| update.focus == knob),
        "the control was sent"
    );
}

/// With several tiles selected the canvas keeps the focus and marks the
/// selection itself, so no ring goes around the whole canvas; the tree
/// reports the canvas, as no one part has the focus.
#[test]
fn several_selected_tiles_keep_the_focus_with_no_ring_around_the_canvas() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.tap(Key::Tab, Modifiers::NONE);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![3, 4])));
    ui.redraw();
    assert_eq!(ui.app().session.selection.len(), 2, "two selected");
    assert_eq!(ui.runtime().focused(), Some(&canvas_id()));
    assert_eq!(ui.runtime().focus_ring(), None);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&canvas_id()));
}

/// A screen reader's Focus on the canvas itself enters it as Tab from
/// nothing does: the first tile in reading order is selected, and the
/// canvas holds the focus with the tree on that tile.
#[test]
fn focus_on_the_canvas_enters_it_at_its_first_tile() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let first = ui.app().session.scene.reading_order()[0].id;
    ui.a11y_action(&canvas_id(), Action::Focus);
    ui.redraw();
    assert_eq!(
        ui.app().session.selection.iter().copied().collect::<Vec<_>>(),
        vec![first]
    );
    assert_eq!(ui.runtime().focused(), Some(&canvas_id()));
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&tile_id(first)));
}

/// Under the tile menu, Tab and Shift+Tab move no focus into the runtime's
/// stops below it: the canvas keeps the focus it had, as before P6 the
/// canvas kept the keys (ui-layer.md, section 6, rule 1). The parity
/// recorder caught this; this keeps it caught.
#[test]
fn tab_under_the_tile_menu_moves_no_focus_below_it() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.send(Message::Canvas(CanvasEvent::TileMenu {
        widget: None,
        module: 4,
        at: Point::new(100.0, 100.0),
        area: Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        cell: None,
        point: None,
        by_key: false,
    }));
    ui.redraw();
    for back in [false, true] {
        let modifiers = if back { Modifiers::SHIFT } else { Modifiers::NONE };
        ui.tap(Key::Tab, modifiers);
        ui.redraw();
        assert!(ui.app().overlays.menu_open(), "the menu stays open");
        assert_eq!(ui.runtime().focused(), Some(&canvas_id()), "back {back}");
    }
}

/// Tab on the cable picker closes it, and the step that follows goes on
/// from the canvas as from nothing: the canvas keeps the focus and its
/// tile, and the next Tab walks its tiles (section 6, rule 8).
#[test]
fn tab_on_the_cable_picker_gives_the_canvas_its_tab_again() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.redraw();
    ui.tap(Key::Character('c'), Modifiers::NONE);
    ui.redraw();
    assert!(
        ui.runtime()
            .focused()
            .is_some_and(|id| id.is_under(&UiId::panel("menu"))),
        "the picker"
    );
    ui.tap(Key::Tab, Modifiers::NONE);
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&canvas_id()));
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    ui.tap(Key::Tab, Modifiers::NONE);
    ui.redraw();
    assert_ne!(
        ui.app().session.selection.iter().copied().collect::<Vec<_>>(),
        vec![4],
        "it walks on"
    );
    assert_eq!(ui.runtime().focused(), Some(&canvas_id()));
}

/// A focus effect on a part of the canvas lands on it, as a screen
/// reader's Focus on its node does: on a control, the control's tile is
/// selected and the control has the keys; on a port, the canvas follows
/// it. A tile is no part a focus effect takes, and its effect is dropped
/// (ui-layer.md, section 9, rule 6).
#[test]
fn a_focus_effect_on_a_canvas_part_lands_on_it() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let cutoff = tile_id(4).with("param").with("cutoff");
    // `ToolbarFocus` carries out a plain focus effect on the ID it names.
    ui.send(Message::ToolbarFocus(Some(cutoff.clone())));
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&canvas_id()));
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&cutoff), "on Cutoff");
    let before = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(4))
        .unwrap()
        .params
        .clone();
    ui.tap(Key::Up, Modifiers::NONE);
    let after = &ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(4))
        .unwrap()
        .params;
    assert_ne!(&before, after, "the arrow steps the control");

    let port = tile_id(4).with("input").with("in");
    ui.send(Message::ToolbarFocus(Some(port.clone())));
    ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&port));

    let toolbar = crate::toolbar::toolbar_id().with("file");
    ui.send(Message::ToolbarFocus(Some(toolbar.clone())));
    ui.send(Message::ToolbarFocus(Some(tile_id(3))));
    ui.redraw();
    assert_eq!(
        ui.runtime().focused(),
        Some(&toolbar),
        "a tile's focus effect is dropped"
    );
}

/// The canvas's converted parts are reused between sends while the canvas
/// is untouched: a change to the stats bar alone sends no canvas node.
/// A pan moves every tile, so the next send carries the moved bounds; and
/// a tile keeps its node ID through both (ui-layer.md, section 7, rule 7).
/// A debug build also checks each reuse against a fresh conversion.
#[test]
fn the_canvas_parts_are_reused_until_the_canvas_changes() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.reader_starts();
    let _ = sent(&mut ui);
    let tile = tile_id(4);
    let node = ui.node_of(&tile);

    ui.app_mut().alerts.say("saved");
    let updates = sent(&mut ui);
    assert!(!updates.is_empty(), "the status was sent");
    for update in &updates {
        for (id, _) in &update.nodes {
            let ui_id = ui.ui_id_of(*id);
            assert!(
                !ui_id.as_ref().is_some_and(|id| id.is_under(&canvas_id())),
                "a canvas node was sent with the status: {ui_id:?}"
            );
        }
    }
    assert_eq!(ui.node_of(&tile), node, "the tile keeps its node ID");

    let bounds = |ui: &mut crate::ui_test::Ui| ui.a11y_tree().node_by_id(&tile).bounds();
    let before = bounds(&mut ui);
    let over = ui.canvas().bounds.center();
    ui.move_to(over);
    ui.step(&[kudelma_ui_core::Event::Pointer(
        kudelma_ui_core::PointerEvent::Scrolled(kudelma_ui_core::ScrollDelta::Pixels { x: 40.0, y: 0.0 }),
    )]);
    let updates = sent(&mut ui);
    let moved = updates
        .iter()
        .flat_map(|update| update.nodes.iter())
        .find(|(id, _)| *id == node)
        .and_then(|(_, sent)| sent.bounds());
    assert!(moved.is_some(), "the pan sent the tile's new bounds");
    assert_ne!(moved, before, "they moved");
    assert_eq!(ui.node_of(&tile), node, "and it keeps its node ID");
}

/// With help open over the canvas, a screen reader's Increment on a tile's
/// knob and a Click on a port, sent with the node IDs the tree gave before
/// help opened, change nothing: what the owner covers is inert, the
/// canvas's own parts included (ui-layer.md, section 7, rules 24 and 27).
/// Three checks refuse them (the runtime's reader gate, the canvas's own
/// action handling, and `App::pointer_reaches_window`), so this passes with
/// any one of them gone: it guards the three together against a regression.
#[test]
fn canvas_parts_under_help_do_nothing() {
    let (mut ui, module, knob) = ui_with_filter();
    ui.reader_starts();
    let _ = sent(&mut ui);
    let cutoff = widget_node(&mut ui, module, knob);
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_canvas_ids(&snapshot, None);
    let port = ids.ports.values().next().expect("a port on the canvas").id.clone();
    let port = ui.node_of(&port);
    let shown = |ui: &crate::ui_test::Ui| {
        let app = ui.app();
        format!(
            "{:?} {:?} {:?} {:?}",
            app.session
                .controller
                .graph()
                .node(kudelma_core::ModuleId(module))
                .map(|n| n.params.clone()),
            app.session.selection,
            app.a11y_canvas_ids(&app.ui_snapshot(), None).focused_port,
            ui.runtime().focused(),
        )
    };
    ui.tap(kudelma_ui_core::Key::F1, kudelma_ui_core::Modifiers::NONE);
    let _ = ui.redraw();
    assert!(ui.app().overlays.help.is_some(), "F1 opened help");
    let before = shown(&ui);
    for (action, node) in [
        (Action::Increment, cutoff),
        (Action::Click, port),
        (Action::Focus, port),
    ] {
        let _ = ui.accessibility_turn(kudelma_ui::AccessEvent::Action(request(action, node, None)));
        let _ = ui.redraw();
    }
    assert_eq!(shown(&ui), before, "nothing behind help changed");
    assert!(ui.app().overlays.help.is_some(), "help is still open");
}

/// A port's accessible name is its label and what it is, its type and side
/// ("In, audio input"); its description still names the far end, or says
/// it is not connected and, for an input, what it reads; and its hover text
/// says the same in one line ("Audio input. Not connected, reads 0."), so a
/// screen reader and the pointer get the facts the jack's shape and fill
/// show (canvas-accessibility.md, rule 20; visual-system.md, Jacks). An
/// unconnected output reads nothing, and an unknown module's port says
/// only its side ("in, input").
#[test]
fn a_port_says_its_type_and_whether_it_is_connected() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.redraw();
    let scene = ui.app().session.scene.clone();
    let (phase, pitch, normal) = {
        let graph = ui.app().session.controller.graph();
        let spec = graph.node(kudelma_core::ModuleId(3)).unwrap().descriptor;
        let phase = spec.inputs.iter().position(|p| p.name == "phase").unwrap();
        let pitch = spec.inputs.iter().position(|p| p.name == "pitch").unwrap();
        (phase, pitch, spec.inputs[phase].default.text())
    };
    let tree = ui.a11y_tree();
    let saw = scene.module(3).unwrap();
    let svf = scene.module(4).unwrap();

    let node = |module: u32, side: &str, name: &str| tree.node_by_id(&tile_id(module).with(side).with(name));
    let svf_in = node(4, "input", "in");
    assert_eq!(
        svf_in.name(),
        Some(format!("{}, audio input", svf.inputs[0].label).as_str())
    );
    assert_eq!(
        node(4, "output", "low_pass").name(),
        Some(format!("{}, audio output", svf.outputs[0].label).as_str())
    );
    let saw_phase = node(3, "input", "phase");
    assert_eq!(
        saw_phase.name(),
        Some(format!("{}, phase input", saw.inputs[phase].label).as_str())
    );
    assert!(
        saw_phase
            .description()
            .is_some_and(|d| d.starts_with("Not connected") && d.contains(&normal)),
        "{:?}",
        saw_phase.description()
    );

    assert_eq!(
        saw.inputs[phase].hover.connection.as_deref(),
        Some(format!("Phase input. Not connected, reads {normal}.").as_str())
    );
    assert_eq!(
        saw.inputs[pitch].hover.connection.as_deref(),
        Some("Pitch input. Connected.")
    );
    assert_eq!(
        svf.outputs[0].hover.connection.as_deref(),
        Some("Audio output. Connected.")
    );
    let notch = svf
        .outputs
        .iter()
        .position(|p| p.label.eq_ignore_ascii_case("notch"))
        .unwrap();
    assert_eq!(
        svf.outputs[notch].hover.connection.as_deref(),
        Some("Audio output. Not connected.")
    );
    // An unconnected output says so, and reads nothing.
    let notch_name = svf.outputs[notch].label.to_lowercase();
    let unplugged = node(4, "output", &notch_name);
    assert!(
        unplugged
            .description()
            .is_some_and(|d| d.starts_with("Not connected") && !d.contains("reads")),
        "{:?}",
        unplugged.description()
    );

    // A module this build does not know has no types: its ports say only
    // their side.
    let missing = kudelma_core::ModuleId(100);
    ui.app_mut()
        .session
        .controller
        .add_unknown_with_id(
            missing,
            kudelma_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: std::collections::BTreeMap::new(),
                ranges: std::collections::BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: Vec::new(),
            },
        )
        .unwrap();
    ui.app_mut().commit();
    ui.redraw();
    let tree = ui.a11y_tree();
    let unknown = |side: &str, name: &str| tree.node_by_id(&tile_id(missing.0).with(side).with(name));
    assert_eq!(unknown("input", "in").name(), Some("in, input"));
    assert_eq!(unknown("output", "out").name(), Some("out, output"));
}

/// The tile the canvas draws the focus ring round, as the canvas model
/// carries it, and as the app works it out: the two must agree, so a model
/// that drops `.focused_tile(..)` fails here.
fn ring_on(ui: &crate::ui_test::Ui) -> Option<u32> {
    let model = ui.app().canvas_model().tile_with_ring();
    assert_eq!(
        model,
        ui.app().focused_tile(),
        "the canvas model carries the app's tile"
    );
    model
}

/// A tile the keys reach shows the focus ring outside its white edge, as
/// `:focus-visible` works: Tab onto the canvas selects the first tile and
/// shows it; a pointer press on a tile shows its edge and no ring; Enter
/// then Escape from that tile, keys, bring the ring back; a pointer
/// re-select through the outline takes it away again (visual-system.md,
/// Selection and focus, When each shows).
#[test]
fn a_key_reached_tile_shows_the_ring_and_a_press_takes_it_away() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.tap(Key::Tab, Modifiers::default());
    ui.redraw();
    assert!(ui.app().canvas_has_focus(), "Tab reaches the canvas");
    let first = ui
        .app()
        .session
        .selection
        .iter()
        .copied()
        .next()
        .expect("Tab selects a tile");
    assert_eq!(ring_on(&ui), Some(first), "a tile Tab reached shows the ring");

    // A press on the Multimode Filter's header selects it by the pointer: no ring.
    let header = {
        let svf = ui.app().session.scene.module(4).unwrap();
        Point::new(
            svf.position.x + svf.width() * 0.5,
            svf.position.y + kudelma_canvas::HEADER * 0.5,
        )
    };
    let at = ui.canvas().to_window(header);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.redraw();
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    assert_eq!(ring_on(&ui), None, "a pointer selection shows no ring");

    // A press on the Multimode Filter's first knob gives it the focus by the pointer:
    // still no ring. Escape then comes back to the tile, a key: the ring.
    let knob = ui
        .app()
        .session
        .scene
        .module(4)
        .unwrap()
        // The Cutoff knob: the face is widget 0.
        .widget_bounds(1)
        .unwrap()
        .center();
    let at = ui.canvas().to_window(knob);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.redraw();
    assert!(!ui.app().focus_by_key, "the knob was reached by the pointer");
    assert_eq!(ring_on(&ui), None);
    ui.tap(Key::Escape, Modifiers::default());
    ui.redraw();
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    assert_eq!(ring_on(&ui), Some(4), "Escape back to the tile brings the ring");

    // The outline's row re-selects the Multimode Filter with the pointer: the ring goes.
    // The tab opens by a message, which is no input, so the ring holds.
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline)));
    ui.redraw();
    assert!(ui.app().focus_by_key);
    let row = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text.starts_with("Multimode Filter"))
        .map(|(_, rect)| rect)
        .expect("the outline lists the Multimode Filter");
    ui.move_to(row.center());
    ui.press();
    ui.release();
    ui.redraw();
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    assert!(
        !ui.app().focus_by_key,
        "a pointer press anywhere makes it the pointer's"
    );
    assert_eq!(ring_on(&ui), None);
}

/// Selects the Multimode Filter with a pointer press on its header, then gives the focus
/// to its outline row with another press: the selection and the focus are
/// both the pointer's, and the focus is outside the canvas.
fn select_svf_then_press_its_outline_row(ui: &mut crate::ui_test::Ui) {
    let header = {
        let svf = ui.app().session.scene.module(4).unwrap();
        Point::new(
            svf.position.x + svf.width() * 0.5,
            svf.position.y + kudelma_canvas::HEADER * 0.5,
        )
    };
    let at = ui.canvas().to_window(header);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline)));
    ui.redraw();
    let row = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text.starts_with("Multimode Filter"))
        .map(|(_, rect)| rect)
        .expect("the outline lists the Multimode Filter");
    ui.move_to(row.center());
    ui.press();
    ui.release();
    ui.redraw();
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    assert!(!ui.app().canvas_has_focus(), "the row has the focus");
    assert!(!ui.app().focus_by_key);
    assert_eq!(ring_on(ui), None);
}

/// Escape from an outline row the pointer picked brings the focus back to
/// the canvas by a key, so the tile shows the ring (visual-system.md,
/// When each shows).
#[test]
fn escape_out_of_the_outline_shows_the_ring() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    select_svf_then_press_its_outline_row(&mut ui);
    ui.tap(Key::Escape, Modifiers::default());
    ui.redraw();
    assert!(ui.app().canvas_has_focus(), "Escape goes back to the canvas");
    assert_eq!(ring_on(&ui), Some(4));
}

/// A selection an app shortcut makes after a pointer press shows no ring:
/// paste selects the pasted tile, but moves no focus, so the pointer's
/// press still decides (visual-system.md, When each shows).
#[test]
fn a_paste_after_a_pointer_select_shows_no_ring() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let header = {
        let svf = ui.app().session.scene.module(4).unwrap();
        Point::new(
            svf.position.x + svf.width() * 0.5,
            svf.position.y + kudelma_canvas::HEADER * 0.5,
        )
    };
    let at = ui.canvas().to_window(header);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.tap(Key::Character('c'), Modifiers::platform_shortcut());
    ui.tap(Key::Character('v'), Modifiers::platform_shortcut());
    ui.redraw();
    let selected: Vec<u32> = ui.app().session.selection.iter().copied().collect();
    assert_eq!(selected.len(), 1);
    assert_ne!(selected, vec![4], "the pasted tile is selected");
    assert_eq!(ring_on(&ui), None);
}

/// A paste after a pointer press on empty canvas, where nothing had the
/// focus, selects the pasted tile and gives the canvas the keys, but shows
/// no ring: the canvas took the focus for the shortcut's selection, which
/// moves no focus (visual-system.md, When each shows). So does redo after
/// undo, after another such press.
#[test]
fn a_paste_into_an_unfocused_canvas_shows_no_ring() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let header = {
        let svf = ui.app().session.scene.module(4).unwrap();
        Point::new(
            svf.position.x + svf.width() * 0.5,
            svf.position.y + kudelma_canvas::HEADER * 0.5,
        )
    };
    let at = ui.canvas().to_window(header);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.tap(Key::Character('c'), Modifiers::platform_shortcut());
    let canvas = ui.canvas();
    ui.move_to(Point::new(canvas.bounds.x + 4.0, canvas.bounds.y + 4.0));
    ui.press();
    ui.release();
    ui.redraw();
    assert!(ui.app().session.selection.is_empty());
    assert_eq!(ui.app().focus, None, "nothing has the focus");
    ui.tap(Key::Character('v'), Modifiers::platform_shortcut());
    ui.redraw();
    assert!(ui.app().canvas_has_focus(), "the canvas takes the keys");
    assert_eq!(ui.app().session.selection.len(), 1, "the pasted tile");
    assert_eq!(ring_on(&ui), None);

    // Undo, then another press on empty canvas, late enough not to be a
    // double-click, then redo: the same.
    ui.wait(std::time::Duration::from_secs(2));
    let canvas = ui.canvas();
    ui.move_to(Point::new(canvas.bounds.x + 4.0, canvas.bounds.y + 4.0));
    ui.press();
    ui.release();
    ui.redraw();
    assert_eq!(ui.app().focus, None, "nothing has the focus");
    ui.tap(Key::Character('z'), Modifiers::platform_shortcut());
    ui.redraw();
    assert!(ui.app().session.selection.is_empty(), "undo took the tile away");
    ui.tap(Key::Character('z'), Modifiers::platform_shortcut() | Modifiers::SHIFT);
    ui.redraw();
    assert!(ui.app().canvas_has_focus(), "the canvas takes the keys");
    assert_eq!(ui.app().session.selection.len(), 1, "redo brought it back");
    assert_eq!(ring_on(&ui), None);
}

/// Escape out of the outline with no tile selected leaves nothing focused,
/// and the canvas takes no keys. A pointer press then decides, even one on
/// a label that moves no focus: a paste after it shows no ring, though the
/// Escape left a stop by a key.
#[test]
fn a_press_after_escape_from_the_outline_keeps_a_paste_ringless() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let header = {
        let svf = ui.app().session.scene.module(4).unwrap();
        Point::new(
            svf.position.x + svf.width() * 0.5,
            svf.position.y + kudelma_canvas::HEADER * 0.5,
        )
    };
    let at = ui.canvas().to_window(header);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.tap(Key::Character('c'), Modifiers::platform_shortcut());
    let canvas = ui.canvas();
    let empty = Point::new(canvas.bounds.x + 4.0, canvas.bounds.y + 4.0);
    ui.move_to(empty);
    ui.press();
    ui.release();
    ui.redraw();
    assert!(ui.app().session.selection.is_empty());

    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline)));
    ui.redraw();
    let row = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text.starts_with("Multimode Filter"))
        .map(|(_, rect)| rect)
        .expect("the outline lists the Multimode Filter");
    ui.move_to(row.center());
    ui.press();
    ui.release();
    ui.redraw();
    assert!(ui.app().session.selection.is_empty(), "a row press selects nothing");
    ui.tap(Key::Escape, Modifiers::default());
    ui.redraw();
    assert_eq!(ui.app().focus, None, "with no tile, the canvas takes no keys");

    // A press on a label that is no stop moves no focus, so only the press
    // itself can say the pointer decides now.
    let label = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text == "10 modules, 10 cables")
        .map(|(_, rect)| rect)
        .expect("the stats bar's counts");
    ui.move_to(label.center());
    ui.press();
    ui.release();
    ui.redraw();
    ui.tap(Key::Character('v'), Modifiers::platform_shortcut());
    ui.redraw();
    assert!(ui.app().canvas_has_focus(), "the canvas takes the keys");
    assert_eq!(ui.app().session.selection.len(), 1, "the pasted tile");
    assert_eq!(ring_on(&ui), None);
}

/// Escape from an inspector field the pointer picked takes the focus back
/// to the canvas by a key, so the selected tile shows the ring: the field
/// drops the focus, and the canvas takes it on a later turn.
#[test]
fn escape_out_of_an_inspector_field_shows_the_ring() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let header = {
        let svf = ui.app().session.scene.module(4).unwrap();
        Point::new(
            svf.position.x + svf.width() * 0.5,
            svf.position.y + kudelma_canvas::HEADER * 0.5,
        )
    };
    let at = ui.canvas().to_window(header);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.redraw();
    let field = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text == "300.0 Hz")
        .map(|(_, rect)| rect)
        .expect("the cutoff's field");
    ui.move_to(field.center());
    ui.press();
    ui.release();
    ui.redraw();
    assert!(
        ui.app()
            .focus
            .as_ref()
            .is_some_and(|f| f.is_under(&UiId::panel("inspector"))),
        "the field has the focus"
    );
    assert!(!ui.app().focus_by_key);
    ui.tap(Key::Escape, Modifiers::default());
    ui.redraw();
    assert!(ui.app().canvas_has_focus(), "Escape goes back to the canvas");
    assert_eq!(ring_on(&ui), Some(4));
}

/// Enter on the outline row of a tile with no controls takes the focus to
/// the tile on the canvas by a key, so it shows the ring, though the row
/// was picked with the pointer.
#[test]
fn enter_on_an_outline_row_with_no_controls_shows_the_ring() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let (bare, title) = ui
        .app()
        .session
        .scene
        .modules()
        .iter()
        .find(|tile| tile.panel.widgets.iter().all(|w| !w.is_control()))
        .map(|tile| (tile.id, tile.title.clone()))
        .expect("a tile with no controls");
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline)));
    ui.redraw();
    let row = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text.starts_with(title.as_str()))
        .map(|(_, rect)| rect)
        .expect("the outline lists the tile");
    ui.move_to(row.center());
    ui.press();
    ui.release();
    ui.redraw();
    assert!(!ui.app().canvas_has_focus(), "the row has the focus");
    assert!(!ui.app().focus_by_key);
    ui.tap(Key::Enter, Modifiers::default());
    ui.redraw();
    assert!(ui.app().canvas_has_focus(), "Enter goes to the tile");
    assert_eq!(
        ui.app().session.selection.iter().copied().collect::<Vec<_>>(),
        vec![bare]
    );
    assert_eq!(ring_on(&ui), Some(bare));
}

/// A screen reader's Focus on the canvas shows the ring on the tile already
/// selected, as on one it selects: the selection here came from the
/// pointer, and the focus from outside the canvas.
#[test]
fn a_screen_reader_focus_shows_the_ring_on_a_selected_tile() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    select_svf_then_press_its_outline_row(&mut ui);
    ui.a11y_action(&canvas_id(), Action::Focus);
    ui.redraw();
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    assert_eq!(ring_on(&ui), Some(4));
}

/// A screen reader's Focus on the canvas, and its Click on a tile, count as
/// the keyboard: the tile they select shows the focus ring.
#[test]
fn a_screen_reader_reaching_a_tile_shows_the_ring() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::InputKind { key: false });
    ui.a11y_action(&canvas_id(), Action::Focus);
    ui.redraw();
    let first = ui
        .app()
        .session
        .selection
        .iter()
        .copied()
        .next()
        .expect("Focus selects a tile");
    assert_eq!(ring_on(&ui), Some(first), "Focus counts as the keyboard");

    ui.send(Message::InputKind { key: false });
    ui.a11y_action(&tile_id(4), Action::Click);
    ui.redraw();
    assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
    assert_eq!(ring_on(&ui), Some(4), "Click counts as the keyboard");
}

/// A screen reader meets a tile's parts in the anatomy's order: the
/// header, which is the tile's own node, then its ports, inputs before
/// outputs, then its panel's widgets (visual-system.md, Module anatomy,
/// The layout). Each port's node is its row, a row high.
#[test]
fn a_tiles_nodes_follow_its_anatomy() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let tree = ui.a11y_tree();
    let tile = tree.node_by_id(&tile_id(4));
    let kinds: Vec<&str> = tile
        .children()
        .iter()
        .map(|child| {
            let id = child.ui_id().expect("a part with a UI ID");
            match id.keys().get(tile_id(4).keys().len()).map(|key| key.to_string()) {
                Some(key) if key.contains("input") => "input",
                Some(key) if key.contains("output") => "output",
                _ => "widget",
            }
        })
        .collect();
    let first_widget = kinds.iter().position(|&k| k == "widget").expect("a widget");
    let last_input = kinds.iter().rposition(|&k| k == "input").expect("an input");
    let first_output = kinds.iter().position(|&k| k == "output").expect("an output");
    assert!(last_input < first_output && first_output < first_widget, "{kinds:?}");
    assert!(kinds[first_widget..].iter().all(|&k| k == "widget"), "{kinds:?}");
    let row = tree
        .node_by_id(&tile_id(4).with("input").with("in"))
        .bounds()
        .expect("the port's bounds");
    let zoom = f64::from(ui.canvas().camera.zoom) * f64::from(ui.app().window_scale);
    assert!(
        (row.height() - f64::from(kudelma_canvas::ROW) * zoom).abs() < 1.0,
        "{row:?}"
    );
}

/// A tile that runs as more than one voice says how many, as its POLY
/// badge shows (visual-system.md, Module anatomy).
#[test]
fn a_poly_tile_says_its_voices() {
    let mut ui = crate::ui_test::Ui::open("polysynth.ron");
    let poly = ui
        .app()
        .session
        .scene
        .modules()
        .iter()
        .find(|m| m.is_poly())
        .map(|m| (m.id, m.voices))
        .expect("a tile that runs as more than one voice");
    let tree = ui.a11y_tree();
    let description = tree.node_by_id(&tile_id(poly.0)).description().unwrap_or_default();
    assert!(description.starts_with(&format!("{} voices.", poly.1)), "{description}");
}

/// A step grid of more than one lane draws no caption, so a screen reader
/// hears it named by its slot's label, as its hover text's title is, never
/// by the slot's ID. A grid of one lane is named by its caption, its lane's
/// name, as the label it shows (WCAG 2.5.3).
#[test]
fn a_step_grid_is_named_by_its_slots_label_or_its_caption() {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap().0;
    app.commit();
    let descriptor = &test_modules::SEQUENCE;
    let on = |slot| {
        descriptor
            .panel
            .widgets
            .iter()
            .position(|w| w.data_slot() == Some(slot))
            .unwrap()
    };
    let pattern = &descriptor.data[data_index!(test_modules::SEQUENCE, "pattern")];
    assert_ne!(pattern.label, pattern.name, "a label that differs from the ID");
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let update = canvas_update(&mut app, &snapshot, &ids);
    let name = |index| {
        node(&update, bare_widget_node(&app, id, index))
            .label()
            .map(str::to_string)
    };
    assert_eq!(name(on("pattern")).as_deref(), Some(pattern.label));
    assert_eq!(name(on("scale")).as_deref(), Some("Scale"), "its caption");
}

/// A curve is a group named by its slot's label, and its points read in its
/// axis words with two decimals, alike in the UI snapshot and in the screen
/// reader's description (panel-widgets.md, Curve, Screen reader).
#[test]
fn a_curve_reads_its_points_in_its_axis_words() {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    let descriptor = &test_modules::SEQUENCE;
    let slot = data_index!(test_modules::SEQUENCE, "curve");
    let places = [0.0, 0.1, 0.25, 0.25, 0.5, 0.75, 1.0];
    let points = places
        .iter()
        .zip([0.0, 0.5, 0.8, 0.1, 0.3, 0.9, 1.0])
        .map(|(&x, y)| kudelma_core::CurvePoint::new(x, y))
        .collect();
    let (curve, _) = kudelma_core::Curve::new(points, []);
    app.session
        .controller
        .set_data(id, slot, kudelma_core::SlotData::Curve(std::sync::Arc::new(curve)))
        .unwrap();
    app.commit();
    app.refresh_values();
    let index = descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.data_slot() == Some("curve"))
        .unwrap();
    let snapshot = app.ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == id.0).unwrap();
    let widget = &tile.widgets[index];
    assert_eq!(widget.kind, "curve");
    assert!(
        widget
            .text
            .contains("; point 3 of 7, time 0.25, level 0.80; point 4 of 7, time 0.25, level 0.10;"),
        "{}",
        widget.text
    );
    assert!(
        widget.text.starts_with(
            "7 points, time 0.00 to 1.00, level 0.00 to 1.00, highest at time 1.00: \
             point 1 of 7, time 0.00, level 0.00;"
        ),
        "{}",
        widget.text
    );
    let ids = app.a11y_widget_ids(&snapshot);
    let update = canvas_update(&mut app, &snapshot, &ids);
    let node = node(&update, bare_widget_node(&app, id.0, index));
    // A group the keys edit, so a Tab stop (panel-widgets.md, Curve,
    // Screen reader).
    assert_eq!(node.role(), Role::Group);
    assert!(node.supports_action(Action::Focus), "a Tab stop");
    assert_eq!(node.label(), Some("Curve"), "its slot's label, not its name");
    // Its summary, then the keys that open its larger view.
    let description = node.description().expect("a description");
    assert!(description.starts_with(widget.text.as_str()), "{description}");
    assert!(description.ends_with("opens a larger view."), "{description}");
}

/// The Delay's face description in tape-echo.ron, read each 33 ms frame
/// for two seconds while an LFO at 8 Hz moves `param` on `module`, with
/// `notes` choosing its time mode: each change, in ms from the start, with
/// the words, and the readout's words for its time at that frame.
fn delay_words_under_lfo(module: u32, param: kudelma_core::ParamKey, notes: bool) -> Vec<(u64, String, String)> {
    use std::time::Duration;
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.reader_starts();
    {
        let app = ui.app_mut();
        let c = &mut app.session.controller;
        let delay = kudelma_core::ModuleId(7);
        c.set(
            delay,
            param!(fx::delay::DELAY, "time_mode"),
            if notes { 1.0 } else { 0.0 },
        )
        .unwrap();
        let lfo = c.add_module(&lfo::LFO).unwrap();
        c.set(lfo, param!(lfo::LFO, "rate"), 8.0).unwrap();
        c.assign(
            lfo,
            output!(lfo::LFO, "out"),
            kudelma_core::ModuleId(module),
            param,
            0.2,
        )
        .unwrap();
        app.commit();
    }
    let index = fx::delay::DELAY
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    let mut tracker = crate::lights::Tracker::default();
    let mut changes: Vec<(u64, String, String)> = Vec::new();
    for n in 0..60_u64 {
        ui.app_mut().process(1_584);
        if let Some(watch) = ui.app().watched_lights() {
            let readings: Vec<f32> = watch.read().iter().map(|&(_, r)| r).collect();
            let now = ui.now();
            if let Some(change) = tracker.read(&watch.lights, &readings, now) {
                tracker.sent(&change);
                ui.send(Message::Lights(change.snapshot));
            }
        }
        let _ = ui.redraw();
        let _ = ui.wake_after(Duration::from_millis(33));
        let words = delay_face_words(&mut ui);
        let readout = ui
            .app()
            .session
            .values
            .get(7, index)
            .and_then(|v| v.face.as_ref())
            .and_then(|face| face.readouts.first().map(|(_, words)| words.clone()))
            .unwrap_or_default();
        if changes.last().is_none_or(|(_, last, _)| *last != words) {
            changes.push((n * 33, words, readout));
        }
    }
    changes
}

/// The time words in a readout: "1/8 dotted, 469 ms" gives "469 ms", and
/// "469 ms" itself.
fn readout_time(readout: &str) -> &str {
    readout.rsplit(", ").next().unwrap_or(readout)
}

/// Driven by a tempo ramp in Notes mode, and by an assignment on the time
/// in Seconds, the Delay face's line follows the time it moves to, agrees
/// with the readout, and changes at most every 250 ms (module-faces.md,
/// The taps face, Acceptance criteria; `ui.a11y_tree()` test).
#[test]
fn the_delays_line_follows_a_ramp_and_an_assignment_at_most_every_250_ms() {
    for (module, param, notes) in [
        (7, param!(fx::delay::DELAY, "time"), false),
        (1, param!(transport::TRANSPORT, "tempo"), true),
    ] {
        let changes = delay_words_under_lfo(module, param, notes);
        let at: Vec<u64> = changes.iter().map(|(ms, ..)| *ms).collect();
        assert!(changes.len() >= 3, "{param}: the line moves: {at:?}");
        assert!(
            at[1..].windows(2).all(|pair| pair[1] - pair[0] >= 250 - 33),
            "{param}: at most every 250 ms: {at:?}"
        );
        for (ms, words, readout) in &changes[1..] {
            let time = readout_time(readout);
            assert!(
                words.contains(time),
                "{param} at {ms} ms: the line says the readout's {time}: {words}"
            );
        }
    }
}

/// Every built face's node is in the tree at every zoom step that draws
/// tiles, with its name and a description; and the 1-Sample Delay's tile
/// node has its name and description at every zoom, icons view included,
/// where it is the module's icon (module-faces.md, The taps face,
/// Acceptance criteria; zoom-to-icons.md, rule 18; one table-driven tree
/// test).
#[test]
fn every_built_faces_node_is_in_the_tree_at_every_zoom_step() {
    let mut app = crate::tests::app();
    let mut faces = Vec::new();
    for d in kudelma_modules::registry().iter() {
        let Some((_, face)) = d.face() else { continue };
        // A patch has one Transport, which the new patch already holds.
        let c = &mut app.session.controller;
        let id = match c.transport_module().filter(|_| d.role.is_transport()) {
            Some(transport) => transport,
            None => c.add_module(d).unwrap(),
        };
        let node = app.session.controller.graph().node(id).unwrap();
        let (index, _) = node.descriptor.face().unwrap();
        let (w, h) = d.widget_size(&d.panel.widgets[index]);
        faces.push(crate::faces::view(d, face, w, h, &node.params).name);
    }
    let delay1 = app.session.controller.add_module(&io::UNIT_DELAY).unwrap();
    app.commit();
    assert!(faces.len() >= 29, "{} faces", faces.len());
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.reader_starts();
    let zooms = kudelma_style::DARK.detail_zooms();
    for zoom in [zooms.full, zooms.reduced, zooms.reduced * 0.8] {
        ui.zoom_canvas(zoom);
        let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
        let icons = ui.app().session.icons.shown;
        assert_eq!(
            icons,
            zoom < zooms.reduced,
            "icons view only past the Reduced step at {zoom}"
        );
        let tree = ui.a11y_tree();
        for name in faces.iter().filter(|_| !icons) {
            let node = tree.node(name);
            assert!(
                node.description().is_some_and(|words| !words.is_empty()),
                "{name} at {zoom}: no description"
            );
        }
        let tile = tree.node_by_id(&tile_id(delay1.0));
        assert!(
            tile.name().is_some_and(|name| !name.is_empty()),
            "the 1-Sample Delay's name at {zoom}"
        );
        assert!(
            tile.description()
                .is_some_and(|words| words.contains(io::UNIT_DELAY.description)),
            "the 1-Sample Delay says what it is at {zoom}: {:?}",
            tile.description()
        );
    }
}

/// A Mixer strip with no cable keeps its controls in the tree, quietly under
/// the veil, and its fader says "Not patched"; a patched strip is not veiled
/// and says its signal. With a solo on, the tile says which channel
/// (module-faces.md, The Levels face).
#[test]
fn an_unpatched_mixer_strip_is_veiled_and_still_reachable() {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let source = c.add_module(&osc::OSCILLATOR).unwrap();
    let mixer = c.add_module(&mix::MIXER).unwrap();
    c.connect_ports(
        source,
        output!(osc::OSCILLATOR, "out"),
        mixer,
        input!(mix::MIXER, "in1"),
    )
    .unwrap();
    c.set(mixer, param!(mix::MIXER, "solo2"), 1.0).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.app_mut().refresh_values();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == mixer.0).expect("the mixer");
    let widget = |param: &str| {
        let index = mix::MIXER
            .panel
            .widgets
            .iter()
            .position(|w| w.binds(param))
            .expect("a widget");
        &tile.widgets[index]
    };
    assert!(!widget("level1").quiet, "a patched strip is not veiled");
    assert!(!widget("mute1").quiet);
    assert!(widget("level2").quiet, "an unpatched strip is veiled");
    assert!(widget("mute2").quiet);
    assert!(widget("solo2").quiet);
    assert_eq!(widget("level2").slot.as_deref(), Some("Not patched"));
    assert_eq!(widget("level1").slot.as_deref(), Some("Not heard"), "solo 2 is on");
    let tree = ui.a11y_tree();
    for name in ["Level 2", "Mute 2", "Solo 2"] {
        assert!(tree.names().iter().any(|n| n == name), "{name} stays reachable");
    }
    assert!(
        tree.node("Level 2")
            .description()
            .is_some_and(|d| d.contains("Not patched"))
    );
    let solo = tree.node("Solo 2");
    assert_eq!(solo.role(), accesskit::Role::Button);
    assert_eq!(solo.toggled(), Some(accesskit::Toggled::True));
    assert!(tile.spoken.as_deref() == Some("Channel 2 soloed."), "{:?}", tile.spoken);
}
