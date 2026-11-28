//! Tests for the accessibility tree: UI IDs and node IDs, the tree, and
//! actions. None needs a window or a screen reader, so they run on every OS.

use super::tree::{WidgetIds, WidgetKey, canvas_id, tile_id, window_id};
use super::*;
use loom_ui_core::{Key, Modifiers, Point, Rect, Size, UiId};

use crate::places::Places;
use crate::{App, Message};
use accesskit::{Action, ActionData, Node, NodeId, Role, TreeId};
use loom_canvas::{CanvasEvent, ControlPart};
use loom_core::ModuleNames as _;

/// A screen reader's action at `at`, and the turn after it, where its
/// messages run. True when it sent any.
fn act(app: &mut App, request: &ActionRequest, at: std::time::Instant) -> bool {
    let sent = app.a11y_act(request, at);
    app.run_posted();
    sent
}

/// [`act`] in the `Ui` harness.
fn ui_act(ui: &mut crate::ui_test::Ui, request: &ActionRequest, at: std::time::Instant) -> bool {
    let sent = ui.app_mut().a11y_act(request, at);
    for message in ui.app_mut().take_posted() {
        let _ = ui.deliver(message);
    }
    sent
}

/// An app with one filter, its module ID, and the panel index of its Cutoff knob.
fn app_with_filter() -> (App, u32, usize) {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module("loom.filter.svf").unwrap();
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
    let mut log = ui.accessibility(loom_ui::AccessEvent::Action(request));
    log.extend(ui.redraw());
    log
}

/// The canvas's nodes as its element gives them for `snapshot` and `ids`
/// (`App::canvas_test_update_with`).
fn canvas_update(app: &mut App, snapshot: &crate::snapshot::UiSnapshot, ids: &WidgetIds) -> TreeUpdate {
    app.canvas_test_update_with(snapshot, ids)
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

/// The node ID the table gives `id`.
fn node_of(app: &mut App, id: &UiId) -> NodeId {
    NodeId(app.a11y.ids.number(id))
}

/// The node ID of a panel widget, after a tree was built.
fn widget_node(app: &mut App, module: u32, widget: usize) -> NodeId {
    let snapshot = app.ui_snapshot();
    let id = app
        .a11y_widget_ids(&snapshot)
        .get(module, widget)
        .expect("the widget has a UI ID")
        .clone();
    node_of(app, &id)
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

/// The canvas events a request becomes, with the app as it is now.
fn events(app: &App, request: &ActionRequest) -> Vec<CanvasEvent> {
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    events_with(app, &snapshot, &ids, request)
}

/// The UI ID a request's node names, its action, and its number, as the
/// canvas hands a request on (`actions::CanvasRequest`).
fn asked(app: &App, request: &ActionRequest) -> (UiId, Action, Option<f64>) {
    let id = app
        .a11y
        .ids
        .id(request.target_node.0)
        .cloned()
        .unwrap_or_else(|| UiId::panel("gone"));
    let number = match request.data {
        Some(ActionData::NumericValue(number)) => Some(number),
        _ => None,
    };
    (id, request.action, number)
}

/// The canvas events `request` becomes with `ids`.
fn events_with(
    app: &App,
    snapshot: &crate::snapshot::UiSnapshot,
    ids: &WidgetIds,
    request: &ActionRequest,
) -> Vec<CanvasEvent> {
    let (id, action, number) = asked(app, request);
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

/// The messages `request` becomes with `ids`.
fn messages_with(
    app: &App,
    snapshot: &crate::snapshot::UiSnapshot,
    ids: &WidgetIds,
    request: &ActionRequest,
) -> Vec<Message> {
    let (id, action, number) = asked(app, request);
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
            (WidgetKey::Display, Some("out".to_string())),
            (WidgetKey::Param, None),
        ],
    );
    ids.add_tile(9, &tile_id(9), [(WidgetKey::Exposed, Some("Cutoff".to_string()))]);

    assert_eq!(ids.get(3, 0), Some(&tile_id(3).with("param").with("gain")));
    assert_eq!(ids.get(3, 1), Some(&tile_id(3).with("display").with("out")));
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
    use loom_ui_core::IdKey;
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
            // `11:display:out` or `11:display:out:2` for a display, however
            // `locate` would write it: the name and the count must match.
            let located = targets::name(graph, hierarchy, Part::Display(tile.id, index)).unwrap();
            let bound = name(&keys[1]);
            match keys.get(2) {
                Some(count) => {
                    counted += 1;
                    assert_eq!(located, format!("{}:display:{bound}:{}", tile.id, name(count)));
                }
                None => assert!(
                    located == format!("{}:{bound}", tile.id) || located == format!("{}:display:{bound}", tile.id),
                    "{located} for {id}"
                ),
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
        "a tile shows the same value twice, as a meter and its history do"
    );
}

/// Two widgets that show the same value get different IDs: the later ones
/// are counted from 2. A parameter and a display of the same name differ by
/// kind.
#[test]
fn widgets_bound_to_the_same_name_get_different_ids() {
    let mut ids = WidgetIds::default();
    ids.add_tile(
        11,
        &tile_id(11),
        [
            (WidgetKey::Display, Some("out".to_string())),
            (WidgetKey::Display, Some("out".to_string())),
            (WidgetKey::Display, Some("out".to_string())),
            (WidgetKey::Param, Some("out".to_string())),
        ],
    );
    let display = tile_id(11).with("display").with("out");
    assert_eq!(ids.get(11, 0), Some(&display));
    assert_eq!(ids.get(11, 1), Some(&display.clone().with(2u32)));
    assert_eq!(ids.get(11, 2), Some(&display.clone().with(3u32)));
    assert_eq!(ids.get(11, 3), Some(&tile_id(11).with("param").with("out")));
    assert_eq!(ids.find(&display.with(2u32)), Some((11, 1)));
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

    let root = node_of(ui.app_mut(), &window_id());
    let tile_node = node_of(ui.app_mut(), &tile_id(module));
    assert_eq!(update.tree.as_ref().unwrap().root, root);
    assert_eq!(update.focus, root);
    assert_eq!(node(&update, root).role(), Role::Window);
    // The tiles are in the canvas's own group, "Patch canvas" (Brylie's
    // decision, 2026-11-28), which is the window's child.
    let canvas = node_of(ui.app_mut(), &canvas_id());
    assert!(node(&update, root).children().contains(&canvas));
    assert_eq!(node(&update, canvas).role(), Role::Group);
    assert_eq!(node(&update, canvas).label(), Some("Patch canvas"));
    assert!(node(&update, canvas).children().contains(&tile_node));
    assert_eq!(node(&update, tile_node).label(), Some(tile.title.as_str()));

    let cutoff_node = widget_node(ui.app_mut(), module, knob);
    assert!(node(&update, tile_node).children().contains(&cutoff_node));
    let cutoff = node(&update, cutoff_node);
    assert_eq!(cutoff.role(), Role::Slider);
    assert_eq!(cutoff.label(), Some(shown.label.as_str()));
    // The value is the parameter's own number, in its own range.
    let spec = ui.app().control_target(module, knob, ControlPart::Main).unwrap().spec;
    assert_eq!(
        cutoff.numeric_value(),
        Some(f64::from(spec.denormalize(shown.position)))
    );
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

/// Every node in the tree has a different node ID, and every child a node
/// names is in the tree.
#[test]
fn node_ids_are_unique_and_children_exist() {
    let (mut app, _, _) = app_with_filter();
    let update = app.a11y_tree(&Places::default());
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
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let id = tree::piece_id(
        ids.get(module, widget).unwrap(),
        &ids.detail(module, widget).unwrap().kind,
        piece,
    );
    node_of(app, &id)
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
        ("number", Role::Slider),
        ("toggle", Role::Switch),
        ("button", Role::Button),
        ("radio", Role::RadioGroup),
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
        let found = node(&update, widget_node(ui.app_mut(), module, index));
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
                assert!(!found.supports_action(Action::Expand), "it does not open until phase 3");
            }
            "radio" => {
                let options = found.children();
                assert!(options.len() > 1);
                let chosen = options
                    .iter()
                    .filter(|option| node(&update, **option).toggled() == Some(accesskit::Toggled::True))
                    .count();
                assert_eq!(chosen, 1, "one option is chosen");
                for option in options {
                    let option = node(&update, *option);
                    assert_eq!(option.role(), Role::RadioButton);
                    assert!(option.label().is_some_and(|name| !name.is_empty()));
                    assert!(option.supports_action(Action::Click));
                }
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
            // At rest its text is "below -60 dB": words, so no number.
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
    assert!(events_with(&app, &snapshot, &bare, &up).is_empty());

    let mut travel = WidgetIds::default();
    named(&mut travel);
    let kind = loom_canvas::WidgetViewKind::Knob { steps: 0 };
    travel.set_detail(
        module,
        knob,
        tree::Detail {
            kind: kind.clone(),
            name: "Cutoff".into(),
            main: None,
            second: None,
            reading: None,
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
        events_with(&app, &snapshot, &travel, &set),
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
    let found = node(&update, widget_node(&mut app, module, index));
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
    assert_eq!(spec(&ui, knob).options.mapping, loom_core::ParamMapping::Logarithmic);
    assert_eq!(
        node(&update, widget_node(ui.app_mut(), module, knob)).numeric_value_step(),
        None
    );
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
    let linear = (0..tile.widgets.len())
        .find(|i| {
            tile.widgets[*i].kind == "knob"
                && ui.app().control_target(module, *i, ControlPart::Main).is_some_and(|t| {
                    t.spec.options.mapping == loom_core::ParamMapping::Linear && !t.spec.options.integer
                })
        })
        .expect("the filter has a linear knob");
    let s = spec(&ui, linear);
    let step = node(&update, widget_node(ui.app_mut(), module, linear))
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
    let update = tree::tree(
        &snapshot,
        &app.a11y_frames(),
        &ids,
        &Places::of_canvas(None),
        &loom_ui::AccessNodes::default(),
        1.0,
        &mut app.a11y.ids,
    );
    assert!(
        update
            .nodes
            .iter()
            .all(|(_, n)| n.label() != Some("Cutoff") || n.role() != Role::Slider)
    );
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
    let cutoff = widget_node(ui.app_mut(), module, knob);
    let logical = node(&once, cutoff).bounds().unwrap();
    assert!((logical.x0 - f64::from(top_left.x)).abs() < 1e-3);
    assert!((logical.y0 - f64::from(top_left.y)).abs() < 1e-3);
    assert!((logical.x1 - f64::from(bottom_right.x)).abs() < 1e-3);
    assert!((logical.y1 - f64::from(bottom_right.y)).abs() < 1e-3);
    assert!(logical.x1 > logical.x0 && logical.y1 > logical.y0);

    // The window moves to a display at twice the scale: the canvas keeps
    // its place in logical pixels, and the tree says twice as many.
    let _ = ui.window_event(loom_ui::WindowEvent::ScaleChanged(2.0));
    assert_eq!(ui.canvas().bounds, view.bounds, "the canvas stays where it is");
    let twice = tree(&mut ui);
    let physical = node(&twice, cutoff).bounds().unwrap();
    assert!((physical.x0 - logical.x0 * 2.0).abs() < 1e-3);
    assert!((physical.y0 - logical.y0 * 2.0).abs() < 1e-3);
    assert!((physical.x1 - logical.x1 * 2.0).abs() < 1e-3);
    assert!((physical.y1 - logical.y1 * 2.0).abs() < 1e-3);
    let tile_node = node_of(ui.app_mut(), &tile_id(module));
    assert!(node(&twice, tile_node).bounds().is_some(), "the tile has bounds too");
}

/// A node keeps its ID from one build to the next, and a control keeps it
/// while another module is added.
#[test]
fn node_ids_are_stable_across_builds() {
    let (mut app, module, knob) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let root = node_of(&mut app, &window_id());
    let cutoff = widget_node(&mut app, module, knob);

    app.session.controller.add_module("loom.filter.svf").unwrap();
    app.commit();
    let _ = app.a11y_tree(&Places::default());

    assert_eq!(node_of(&mut app, &window_id()), root);
    assert_eq!(widget_node(&mut app, module, knob), cutoff);
}

/// When a module is removed, the table drops its tile and controls, and an
/// action on one of their old node IDs does nothing.
#[test]
fn a_removed_module_leaves_the_table() {
    let (mut app, module, knob) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let cutoff = widget_node(&mut app, module, knob);
    let _ = app.a11y_tree(&Places::default());
    let before = app.a11y.ids.len();

    app.session
        .controller
        .remove_module(loom_core::ModuleId(module))
        .unwrap();
    app.commit();
    let update = app.a11y_tree(&Places::default());

    assert!(app.a11y.ids.len() < before);
    assert_eq!(app.a11y.ids.id(cutoff.0), None);
    assert!(update.nodes.iter().all(|(id, _)| *id != cutoff));
    assert!(events(&app, &request(Action::Increment, cutoff, None)).is_empty());
}

/// When the patch is replaced, its tiles get new node IDs even where a
/// module ID repeats, and the window keeps its own.
#[test]
fn a_replaced_patch_gets_new_node_ids() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let before = tree(&mut ui);
    let root = node_of(ui.app_mut(), &window_id());
    let canvas = node_of(ui.app_mut(), &canvas_id());
    let tile = node_of(ui.app_mut(), &tile_id(4));
    let cutoff = node_of(ui.app_mut(), &tile_id(4).with("param").with("cutoff"));
    assert!(
        before.nodes.iter().any(|(id, _)| *id == tile),
        "the tile is in the tree"
    );

    // The same patch opened again: every tile is a new element, though its
    // module ID and keys repeat (section 4, rule 4).
    assert!(ui.app_mut().open_path(&crate::ui_test::example_copy("subtractive.ron")));
    let after = tree(&mut ui);

    assert_eq!(node_of(ui.app_mut(), &window_id()), root);
    assert_eq!(
        node_of(ui.app_mut(), &canvas_id()),
        canvas,
        "the canvas stays, with its ID"
    );
    let new_tile = node_of(ui.app_mut(), &tile_id(4));
    assert_ne!(new_tile, tile);
    assert!(
        after.nodes.iter().any(|(id, _)| *id == new_tile),
        "the new tile is in the tree"
    );
    assert_eq!(ui.app().a11y.ids.id(cutoff.0), None, "the old ID names nothing now");
    assert_eq!(ui.app().a11y.ids.id(tile.0), None);
}

/// Opening another patch through the app drops the old tiles' node IDs,
/// and leaves the window's ID and the listening screen reader alone.
#[test]
fn replacing_the_patch_through_the_app_drops_tile_ids() {
    let (mut app, module, _) = app_with_filter();
    app.a11y_event(Event::Activated);
    let _ = app.a11y_tree(&Places::default());
    let root = node_of(&mut app, &window_id());
    let tile = node_of(&mut app, &tile_id(module));
    let _ = app.a11y_tree(&Places::default());

    assert!(app.replace(crate::Source::Empty));

    assert!(app.a11y.active, "the screen reader still listens");
    assert_eq!(app.a11y.ids.id(tile.0), None);
    assert_eq!(app.a11y.ids.id(root.0), Some(&window_id()));
}

/// Increment turns the knob one step, through the canvas, and Undo can
/// take it back at once.
#[test]
fn increment_turns_the_knob_and_can_be_undone() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(ui.app_mut(), module, knob);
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
    let (mut app, module, knob) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let cutoff = widget_node(&mut app, module, knob);
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let messages = messages_with(
        &app,
        &snapshot,
        &ids,
        &request(Action::SetValue, cutoff, Some(ActionData::NumericValue(500.0))),
    );
    assert!(matches!(
        messages.as_slice(),
        [Message::Canvas(CanvasEvent::SetControl { .. })]
    ));
    let none = messages_with(&app, &snapshot, &ids, &request(Action::Click, cutoff, None));
    assert!(none.is_empty(), "a knob cannot be clicked");

    let mut app = app_with_every_widget();
    let _ = app.a11y_tree(&Places::default());
    let (module, toggle) = first_of(&app, "toggle");
    let target = widget_node(&mut app, module, toggle);
    let snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let messages = messages_with(&app, &snapshot, &ids, &request(Action::Click, target, None));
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
    let cutoff = widget_node(ui.app_mut(), module, knob);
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
    let cutoff = widget_node(ui.app_mut(), module, knob);
    let other_knob = {
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == module).unwrap();
        (0..tile.widgets.len())
            .find(|i| *i != knob && tile.widgets[*i].kind == "knob")
            .expect("the filter has a second knob")
    };
    let other = widget_node(ui.app_mut(), module, other_knob);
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
    let cutoff = widget_node(ui.app_mut(), module, knob);
    let t = ui.now();
    act_at(&mut ui, request(Action::Increment, cutoff, None), t);
    assert_eq!(
        ui.app().session.edits.reader_group().due(),
        Some(t + crate::edits::ARROW_GROUP)
    );
}

/// SetValue takes a number in the parameter's own range and moves the
/// knob to it, kept within the range.
#[test]
fn set_value_is_in_the_parameters_range_and_clamped() {
    let (mut app, module, knob) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let cutoff = widget_node(&mut app, module, knob);
    let spec = app.control_target(module, knob, ControlPart::Main).unwrap().spec;
    let set = |app: &App, value| events(app, &request(Action::SetValue, cutoff, Some(value)));
    let at = |events: Vec<CanvasEvent>| match events.as_slice() {
        [
            CanvasEvent::SetControl {
                module: m,
                widget,
                position,
                part: ControlPart::Main,
            },
        ] if *m == module && *widget == knob => *position,
        other => panic!("expected one set, got {other:?}"),
    };
    let middle = spec.denormalize(0.5);
    assert!((at(set(&app, ActionData::NumericValue(f64::from(middle)))) - 0.5).abs() < 1e-4);
    assert_eq!(at(set(&app, ActionData::NumericValue(f64::from(spec.max) * 4.0))), 1.0);
    assert_eq!(at(set(&app, ActionData::NumericValue(f64::INFINITY))), 1.0);
    assert_eq!(at(set(&app, ActionData::NumericValue(f64::NEG_INFINITY))), 0.0);
    assert_eq!(at(set(&app, ActionData::NumericValue(-2.0))), 0.0);
    assert!(
        set(&app, ActionData::Value("loud".into())).is_empty(),
        "a knob takes a number"
    );
    assert!(
        set(&app, ActionData::NumericValue(f64::NAN)).is_empty(),
        "NaN is not a value"
    );
}

/// A click turns a toggle over, and presses a button.
#[test]
fn click_works_a_toggle_and_a_button() {
    let mut app = app_with_every_widget();
    let _ = app.a11y_tree(&Places::default());
    let (module, toggle) = first_of(&app, "toggle");
    let target = widget_node(&mut app, module, toggle);
    let before = position(&app, module, toggle);
    assert_eq!(
        events(&app, &request(Action::Click, target, None)),
        vec![CanvasEvent::SetControl {
            module,
            widget: toggle,
            position: if before >= 0.5 { 0.0 } else { 1.0 },
            part: ControlPart::Main,
        }]
    );
    let (module, button) = first_of(&app, "button");
    let target = widget_node(&mut app, module, button);
    assert_eq!(
        events(&app, &request(Action::Click, target, None)),
        vec![CanvasEvent::ButtonPressed { module, widget: button }]
    );
    assert!(
        events(&app, &request(Action::Increment, target, None)).is_empty(),
        "a button has no value to step"
    );
}

/// Increment and Decrement move a control by what an arrow key moves it,
/// from the one function the keyboard uses (ui-layer.md, section 7, rule
/// 5): a knob by its step, a select by one option.
#[test]
fn increment_and_decrement_take_the_arrow_keys_step() {
    let mut app = app_with_every_widget();
    let _ = app.a11y_tree(&Places::default());
    for kind in ["knob", "fader", "number", "select"] {
        let (module, index) = first_of(&app, kind);
        let target = widget_node(&mut app, module, index);
        let snapshot = app.ui_snapshot();
        let ids = app.a11y_widget_ids(&snapshot);
        let drawn = &ids.detail(module, index).unwrap().kind;
        let before = position(&app, module, index);
        for (action, up) in [(Action::Increment, true), (Action::Decrement, false)] {
            let (next, _) = loom_canvas::arrow_step(drawn, ControlPart::Main, before, 0.0, up, false).unwrap();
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
            assert_eq!(events(&app, &request(action, target, None)), expected, "{kind}");
        }
    }
}

/// A click on a radio option chooses it, and a click on the chosen one
/// does nothing.
#[test]
fn click_on_an_option_chooses_it() {
    let mut app = app_with_every_widget();
    let _ = app.a11y_tree(&Places::default());
    let (module, radio) = first_of(&app, "radio");
    let chosen = position(&app, module, radio).round() as usize;
    let other = if chosen == 0 { 1 } else { 0 };
    let option = piece_node(&mut app, module, radio, tree::Piece::Option(other));
    assert_eq!(
        events(&app, &request(Action::Click, option, None)),
        vec![CanvasEvent::SetControl {
            module,
            widget: radio,
            position: other as f32,
            part: ControlPart::Main,
        }]
    );
    let same = piece_node(&mut app, module, radio, tree::Piece::Option(chosen));
    assert!(events(&app, &request(Action::Click, same, None)).is_empty());
    let whole = widget_node(&mut app, module, radio);
    assert!(events(&app, &request(Action::Click, whole, None)).is_empty());
}

/// Each value of an XY pad and of a range is its own slider. Increment
/// moves that value alone, and a range's handle set past the other handle
/// stops at it.
#[test]
fn each_value_of_a_two_value_control_is_its_own_slider() {
    let mut app = app_with_every_widget();
    let _ = app.a11y_tree(&Places::default());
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
    let (part, at) = part_of(events(&app, &request(Action::Decrement, y, None)));
    assert_eq!(part, ControlPart::Second);
    assert!((at - (before - 0.01)).abs() < 1e-6);
    let x = piece_node(&mut app, module, pad, tree::Piece::Main);
    let x_before = position(&app, module, pad);
    let (part, at) = part_of(events(&app, &request(Action::Increment, x, None)));
    assert_eq!(part, ControlPart::Main);
    assert!((at - (x_before + 0.01)).abs() < 1e-6);

    let (module, range) = first_of(&app, "range");
    let low = piece_node(&mut app, module, range, tree::Piece::Main);
    let high_at = second_at(&app, module, range);
    let low_at = position(&app, module, range);
    assert!(low_at < high_at, "the test patch's range is open");
    let spec = app.control_target(module, range, ControlPart::Main).unwrap().spec;
    let top = Some(ActionData::NumericValue(f64::from(spec.max) * 2.0));
    let (part, at) = part_of(events(&app, &request(Action::SetValue, low, top)));
    assert_eq!(part, ControlPart::Main);
    assert_eq!(at, high_at, "low stops at high");
    let high = piece_node(&mut app, module, range, tree::Piece::Second);
    let bottom = Some(ActionData::NumericValue(f64::NEG_INFINITY));
    let (part, at) = part_of(events(&app, &request(Action::SetValue, high, bottom)));
    assert_eq!(part, ControlPart::Second);
    assert_eq!(at, low_at, "high stops at low");
}

/// Focus on a tile changes nothing, and Focus on a control changes
/// nothing by itself: the canvas moves the focus and selects the tile
/// when it next draws (ui-layer.md, section 7, rules 9 and 20).
#[test]
fn focus_does_not_change_the_selection() {
    let (mut app, module, knob) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let tile = node_of(&mut app, &tile_id(module));
    let cutoff = widget_node(&mut app, module, knob);
    let before = app.ui_snapshot().selection;

    assert!(events(&app, &request(Action::Focus, tile, None)).is_empty());
    assert!(events(&app, &request(Action::Focus, cutoff, None)).is_empty());
    let _ = app.send(Message::A11y(Event::Action(request(Action::Focus, tile, None))));

    assert_eq!(app.ui_snapshot().selection, before);
    assert!(!app.unsaved(), "no edit was made");
}

/// Click on a tile selects its module, through the same message as a
/// pointer selection, so the inspector follows. It is not an edit.
#[test]
fn click_on_a_tile_selects_it() {
    let (mut ui, module, knob) = ui_with_filter();
    let other = ui.app_mut().session.controller.add_module("loom.filter.svf").unwrap().0;
    ui.app_mut().commit();
    let update = tree(&mut ui);
    let tile = node_of(ui.app_mut(), &tile_id(module));
    assert!(node(&update, tile).supports_action(Action::Click));
    assert!(node(&update, tile).supports_action(Action::Focus));
    assert_ne!(ui.app().ui_snapshot().selection, vec![module]);

    assert_eq!(
        events(ui.app(), &request(Action::Click, tile, None)),
        vec![CanvasEvent::Select(vec![module])]
    );
    let _ = reader(&mut ui, request(Action::Click, tile, None));
    assert_eq!(ui.app().ui_snapshot().selection, vec![module]);

    let second = node_of(ui.app_mut(), &tile_id(other));
    let _ = reader(&mut ui, request(Action::Click, second, None));
    assert_eq!(
        ui.app().ui_snapshot().selection,
        vec![other],
        "the selection moves, as a click moves it"
    );
    assert!(ui.app().ui_snapshot().undo.is_none(), "selecting is not an undo step");

    // A tile has no value to step, and a control's ID is not a tile's.
    assert!(events(ui.app(), &request(Action::Increment, tile, None)).is_empty());
    let cutoff = widget_node(ui.app_mut(), module, knob);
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
    let _ = app.a11y_tree(&Places::default());
    let tile = node_of(&mut app, &tile_id(module));
    let mut snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    snapshot.tiles.retain(|t| t.id != module);
    let events = events_with(&app, &snapshot, &ids, &request(Action::Click, tile, None));
    assert!(events.is_empty());
}

/// Actions on nodes that are not controls, or that name nothing, do nothing.
#[test]
fn unknown_targets_do_nothing() {
    let (mut app, module, _) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let root = node_of(&mut app, &window_id());
    let tile = node_of(&mut app, &tile_id(module));
    assert!(events(&app, &request(Action::Increment, root, None)).is_empty());
    assert!(events(&app, &request(Action::Increment, tile, None)).is_empty());
    assert!(events(&app, &request(Action::Increment, NodeId(u64::MAX), None)).is_empty());
}

/// A hidden control cannot be changed, though its ID still exists.
#[test]
fn hidden_widgets_ignore_actions() {
    let (mut app, module, knob) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let cutoff = widget_node(&mut app, module, knob);
    let mut snapshot = app.ui_snapshot();
    let ids = app.a11y_widget_ids(&snapshot);
    let tile = snapshot.tiles.iter_mut().find(|t| t.id == module).unwrap();
    tile.widgets[knob].hidden = true;
    let events = events_with(&app, &snapshot, &ids, &request(Action::Increment, cutoff, None));
    assert!(events.is_empty());
}

/// While a panel owns input, a screen reader action leaves the patch alone.
#[test]
fn actions_wait_while_a_panel_owns_input() {
    let (mut app, module, knob) = app_with_filter();
    let _ = app.a11y_tree(&Places::default());
    let cutoff = widget_node(&mut app, module, knob);
    app.overlays.open(crate::overlays::Overlay::RecentList(Vec::new()));
    assert!(!app.no_overlay(), "the recent list owns input");
    let before = position(&app, module, knob);
    let _ = app.send(Message::A11y(Event::Action(request(Action::Increment, cutoff, None))));
    assert_eq!(before, position(&app, module, knob));
    assert!(!app.unsaved(), "no edit was made");
}

/// Nothing is built until a screen reader listens, and the events that
/// only set up the layer change nothing in the patch.
#[test]
fn a_screen_reader_turns_the_layer_on() {
    let (mut app, _, _) = app_with_filter();
    assert!(!app.a11y.active);
    let _ = app.send_scaled(Message::WindowRescaled, 2.0);
    assert!(!app.a11y.active, "a window rescale does not activate the tree");
    app.a11y_event(Event::Located(Places::default()));
    assert!(app.a11y.ids.is_empty(), "no tree without a screen reader");
    app.a11y_after(Touch::Changed);
    assert!(!app.a11y.locating, "and no rebuild is asked for");

    app.a11y_event(Event::Activated);
    assert!(app.a11y.active);
    assert!(app.a11y.locating, "the first tree is on its way");
    app.a11y_event(Event::Located(Places::default()));
    assert!(!app.a11y.locating);
    assert!(!app.a11y.ids.is_empty(), "locating the canvas built the tree");
    assert!(!app.unsaved(), "no edit was made");
}

/// Makes a screen reader listen, and takes the first whole tree.
fn listen(app: &mut App) {
    app.a11y_event(Event::Activated);
    app.a11y_event(Event::Located(Places::default()));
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
    let _ = ui.deliver(Message::A11y(Event::Activated));
    let first = sent(&mut ui);
    let whole = ui.take_sent_trees().pop().expect("the whole tree goes with it");
    let first = first.first().expect("the first update is sent").clone();
    assert!(first.tree.is_some(), "it names the root");
    assert_eq!(sent_ids(&first), sent_ids(&whole));

    assert!(sent(&mut ui).is_empty(), "nothing changed, so nothing is sent");

    let cutoff = widget_node(ui.app_mut(), module, knob);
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
        .filter(|node| ui.app().a11y.ids.id(node.0).is_some_and(|id| id.is_under(&canvas_id())))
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
    ui.app_mut().a11y_event(Event::Activated);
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

/// One rebuild at a time: messages that arrive while one waits for the
/// canvas start no second at once. However many there are, they ask for
/// exactly one more once the one on its way is built, which sees what
/// they changed.
#[test]
fn one_rebuild_at_a_time() {
    let (mut app, _, _) = app_with_filter();
    listen(&mut app);
    app.a11y_after(Touch::Changed);
    assert!(app.a11y.locating);
    app.a11y_after(Touch::Changed);
    app.a11y_after(Touch::Own);
    assert!(app.a11y.locating);
    app.a11y_event(Event::Located(Places::default()));
    assert!(app.a11y.locating, "one more, for what arrived meanwhile");
    app.a11y_event(Event::Located(Places::default()));
    assert!(!app.a11y.locating, "and only one");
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

/// The nodes of widgets that only show a value, among `ids`.
fn live_among(app: &App, ids: &[NodeId]) -> Vec<NodeId> {
    let snapshot = app.ui_snapshot();
    let widgets = app.a11y_widget_ids(&snapshot);
    ids.iter()
        .copied()
        .filter(|node| app.a11y.ids.id(node.0).is_some_and(|id| widgets.is_live(id)))
        .collect()
}

/// A node that shows a live value is sent at most every 250 ms: after a
/// quiet spell its first change goes at once, a change inside the quarter
/// second waits until it ends, and the last value is sent after the values
/// stop moving, with nothing waiting then (ui-layer.md, section 7, rule 7).
#[test]
fn live_values_wait_for_the_timer() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    // The window is open, so the app's timers run, the live timer too.
    ui.send(Message::StartWatching);
    let _ = ui.deliver(Message::A11y(Event::Activated));
    let _ = sent(&mut ui);
    assert_eq!(sent(&mut ui), Vec::new(), "at rest nothing is sent");

    // The engine runs: meters and lights move. After a quiet spell the
    // first change goes at once; another inside the quarter second waits.
    move_live_values_in(&mut ui);
    let first: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert!(!live_among(ui.app(), &first).is_empty(), "the first change goes");
    move_live_values_in(&mut ui);
    let soon: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert_eq!(live_among(ui.app(), &soon), Vec::new(), "the next inside the cap waits");

    // A quarter second later the moved values go, once.
    let _ = ui.wake_after(crate::a11y::LIVE_INTERVAL);
    let later: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert!(!live_among(ui.app(), &later).is_empty(), "the moved values are sent");

    // The engine has stopped. What the meters show still falls for a while
    // (their peak holds and readings follow the clock), each step at most
    // every 250 ms, and then nothing more is sent and nothing waits.
    // A meter falls in steps further apart than the cap, so quiet is two
    // seconds with nothing sent.
    let mut empty = 0;
    for _ in 0..200 {
        let _ = ui.wake_after(crate::a11y::LIVE_INTERVAL);
        empty = if sent(&mut ui).is_empty() { empty + 1 } else { 0 };
        if empty == 8 {
            break;
        }
    }
    assert_eq!(empty, 8, "the meters settle");
    assert!(!ui.app().a11y.live_waits(), "nothing waits once they settle");
    let _ = ui.wake_after(crate::a11y::LIVE_INTERVAL);
    assert_eq!(sent(&mut ui), Vec::new(), "nothing more once they stop");
}

/// A new scale factor sends every node that has bounds again, and the
/// same one asks for nothing (ui-layer.md, section 7, rule 8).
#[test]
fn a_new_scale_factor_resends_bounds() {
    let (mut ui, module, knob) = ui_with_filter();
    let scope = ui
        .app_mut()
        .session
        .controller
        .add_module("loom.display.scope")
        .unwrap()
        .0;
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
    let _ = ui.deliver(Message::A11y(Event::Activated));
    let _ = sent(&mut ui);

    let _ = ui.window_event(loom_ui::WindowEvent::ScaleChanged(1.0));
    assert_eq!(sent(&mut ui), Vec::new(), "the same scale factor sends nothing");
    let _ = ui.window_event(loom_ui::WindowEvent::ScaleChanged(2.0));
    let after = size(&ui);
    assert_eq!((after.width, after.height), (before.width * 2, before.height * 2));
    let changed: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    assert!(
        changed.contains(&node_of(ui.app_mut(), &tile_id(module))),
        "bounds changed"
    );
    assert!(changed.contains(&widget_node(ui.app_mut(), module, knob)));
}

/// When the screen reader leaves, nothing is built, and one that comes
/// back gets the whole tree again.
#[test]
fn a_screen_reader_that_leaves_stops_the_tree() {
    let (mut app, _, _) = app_with_filter();
    listen(&mut app);
    app.a11y_event(Event::Deactivated);
    assert!(!app.a11y.is_active());
    app.a11y_after(Touch::Changed);
    app.a11y_after(Touch::Live);
    assert!(!app.a11y.locating && !app.a11y.live_waits());

    app.a11y_event(Event::Activated);
    let (whole, first) = app.a11y_changes(&Places::default());
    assert_eq!(sent_ids(&first.expect("the whole tree again")), sent_ids(&whole));
}

/// The window event that carries a new scale factor becomes the layer's
/// event, and other window events do not.
#[test]
fn a_rescaled_window_reports_its_scale_factor() {
    use loom_ui::App as _;
    let app = app_with_filter().0;
    assert!(matches!(
        app.window_event(&loom_ui::WindowEvent::ScaleChanged(2.0)),
        Some(Message::WindowRescaled)
    ));
    assert!(app.window_event(&loom_ui::WindowEvent::Focused(true)).is_none());
}

/// The tree reports focus on the control the canvas says has it, and on
/// the window when no control has it (ui-layer.md, section 7, rule 7).
#[test]
fn focus_is_reported_on_the_focused_control() {
    let (mut app, module, knob) = app_with_filter();
    app.a11y_event(Event::Activated);
    let (whole, _) = app.a11y_changes(&Places::default());
    let root = node_of(&mut app, &window_id());
    assert_eq!(whole.focus, root);

    let _ = app.send(Message::Canvas(CanvasEvent::FocusChanged(Some((module, knob)))));
    let cutoff = widget_node(&mut app, module, knob);
    let (whole, changes) = app.a11y_changes(&Places::default());
    assert_eq!(whole.focus, cutoff);
    assert_eq!(changes.expect("the focus moved, so an update goes").focus, cutoff);

    let (_, again) = app.a11y_changes(&Places::default());
    assert!(again.is_none(), "the same focus sends nothing");

    let _ = app.send(Message::Canvas(CanvasEvent::FocusChanged(None)));
    let (whole, changes) = app.a11y_changes(&Places::default());
    assert_eq!(whole.focus, root);
    assert!(changes.is_some());
}

/// A control and its pieces offer Focus, and a widget that only shows a
/// value does not.
#[test]
fn controls_offer_focus_and_displays_do_not() {
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    let update = tree(&mut ui);
    for kind in ["knob", "toggle", "button", "select", "radio", "xy_pad"] {
        let (module, index) = first_of(ui.app(), kind);
        let found = node(&update, widget_node(ui.app_mut(), module, index));
        assert!(found.supports_action(Action::Focus), "{kind}");
        for piece in found.children() {
            assert!(node(&update, *piece).supports_action(Action::Focus), "{kind} piece");
        }
    }
    for kind in ["meter", "light", "readout", "scope"] {
        let (module, index) = first_of(ui.app(), kind);
        let found = node(&update, widget_node(ui.app_mut(), module, index));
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
    let _ = app.a11y_tree(&Places::default());
    let t = std::time::Instant::now();
    let (module, knob) = first_of(&app, "knob");
    let selection = app.session.selection.clone();
    let (key, _) = app.a11y.focus_request();

    let target = widget_node(&mut app, module, knob);
    act(&mut app, &request(Action::Focus, target, None), t);
    assert_eq!(app.a11y.focus_request(), (key + 1, Some((module, knob))));
    assert_eq!(app.session.selection, selection, "the canvas selects, when it draws");
    assert!(!app.unsaved(), "focus is not an edit");

    let (pad_module, pad) = first_of(&app, "xy_pad");
    let y = piece_node(&mut app, pad_module, pad, tree::Piece::Second);
    act(&mut app, &request(Action::Focus, y, None), t);
    assert_eq!(app.a11y.focus_request(), (key + 2, Some((pad_module, pad))));

    let (light_module, light) = first_of(&app, "light");
    let display = widget_node(&mut app, light_module, light);
    act(&mut app, &request(Action::Focus, display, None), t);
    assert_eq!(app.a11y.focus_request().0, key + 2, "a display takes no focus");
    let tile = node_of(&mut app, &tile_id(module));
    act(&mut app, &request(Action::Focus, tile, None), t);
    assert_eq!(app.a11y.focus_request().0, key + 2, "a tile takes no focus");
}

/// Focus moving to another control ends a screen reader's undo group, and
/// a replaced patch forgets the focus, since its module IDs mean nothing
/// in the new one.
#[test]
fn focus_ends_the_group_and_a_new_patch_forgets_it() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = tree(&mut ui);
    let cutoff = widget_node(ui.app_mut(), module, knob);
    let steps = ui.app().session.edits.history.len();
    let now = ui.now();
    act_at(&mut ui, request(Action::Increment, cutoff, None), now);
    ui.send(Message::Canvas(CanvasEvent::FocusChanged(Some((module, knob)))));
    assert_eq!(ui.app().session.edits.reader_group(), crate::edits::ReaderGroup::Closed);
    assert_eq!(ui.app().session.edits.history.len(), steps + 1);

    let now = ui.now();
    act_at(&mut ui, request(Action::Focus, cutoff, None), now);
    assert!(ui.app().a11y.focus_request().1.is_some());
    ui.app_mut().a11y.patch_replaced();
    assert_eq!(ui.app().a11y.focus_request().1, None);
    let update = tree(&mut ui);
    assert_eq!(update.focus, node_of(ui.app_mut(), &window_id()));
}

/// While a panel owns the input, the tiles are hidden from a screen
/// reader, focus is not reported inside them, and what is inside a tile
/// keeps the value last sent. When the panel closes, the tiles show again
/// with their current values (ui-layer.md, section 7, rule 7).
#[test]
fn tiles_below_a_panel_are_hidden_and_keep_their_values() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = ui.deliver(Message::A11y(Event::Activated));
    let _ = sent(&mut ui);
    let whole = ui.take_sent_trees().pop().expect("the whole tree is sent");
    let tile = node_of(ui.app_mut(), &tile_id(module));
    let cutoff = widget_node(ui.app_mut(), module, knob);
    assert!(!node(&whole, tile).is_hidden());
    ui.send(Message::Canvas(CanvasEvent::FocusChanged(Some((module, knob)))));
    let _ = sent(&mut ui);

    ui.app_mut()
        .overlays
        .open(crate::overlays::Overlay::RecentList(Vec::new()));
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
        node_of(ui.app_mut(), &crate::menus::recent_id()),
        "no focus inside a hidden tile: it is on the open list"
    );
    let sent_now: Vec<NodeId> = changes.iter().flat_map(sent_ids).collect();
    assert!(sent_now.contains(&tile), "the tile is sent, hidden");
    assert!(!sent_now.contains(&cutoff), "the knob keeps the value last sent");

    // Escape closes the list, as a screen reader user would.
    ui.send(Message::Recent(crate::recent::Message::Close));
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
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    // The window is open, so the app's timers run, the live timer too.
    ui.send(Message::StartWatching);
    let _ = ui.deliver(Message::A11y(Event::Activated));
    let _ = sent(&mut ui);
    // The window shrinks until the canvas is a sliver: the tiles' live
    // values are off screen.
    ui.resize(240.0, 120.0);
    let _ = sent(&mut ui);
    let _ = ui.wake_after(crate::a11y::LIVE_INTERVAL);
    let _ = sent(&mut ui);
    move_live_values_in(&mut ui);
    let _ = ui.wake_after(crate::a11y::LIVE_INTERVAL);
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
    let off: Vec<NodeId> = live_among(ui.app(), &away)
        .into_iter()
        .filter(|node| !shown(node))
        .collect();
    assert_eq!(off, Vec::new(), "off screen, nothing is sent");

    // On screen again: the values go, within the cap.
    ui.resize(1440.0, 900.0);
    let mut back: Vec<NodeId> = sent(&mut ui).iter().flat_map(sent_ids).collect();
    for _ in 0..2 {
        let _ = ui.wake_after(crate::a11y::LIVE_INTERVAL);
        back.extend(sent(&mut ui).iter().flat_map(sent_ids));
    }
    assert!(
        !live_among(ui.app(), &back).is_empty(),
        "on screen, the values are sent"
    );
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
    let id = widget_node(ui.app_mut(), module, widget);
    // A meter is a live value: the tree has each change within a quarter
    // second (ui-layer.md, section 7, rule 7).
    let _ = tree(&mut ui);
    let _ = ui.wake_after(loom_ui::LIVE_INTERVAL);
    let update = tree(&mut ui);
    assert!(node(&update, id).description().unwrap().ends_with("clipped"));
    ui.app_mut().reset_clip((module, widget), false);
    let _ = tree(&mut ui);
    let _ = ui.wake_after(loom_ui::LIVE_INTERVAL);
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
            let found = node(&update, widget_node(ui.app_mut(), tile.id, index));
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
    use loom_ui_core::Key;
    let (mut app, module, knob) = app_with_filter();
    let other = app.session.controller.add_module("loom.filter.svf").unwrap().0;
    app.commit();
    let _ = app.send(Message::Canvas(CanvasEvent::Select(vec![other])));
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.a11y_update();
    let cutoff = widget_node(ui.app_mut(), module, knob);
    let steps = ui.app().session.edits.history.len();

    let drawn = ui.accessibility_turn(loom_ui::AccessEvent::Action(request(Action::Focus, cutoff, None)));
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

/// `--measure-tree` runs the layer as if a screen reader listened from the
/// start, and times each build. A normal run does neither.
#[test]
fn a_measured_layer_builds_and_times_the_tree() {
    assert!(!Access::default().is_active());
    let (mut app, _, _) = app_with_filter();
    app.a11y = Access::measured();
    assert!(app.a11y.is_active());

    let before = BuildTimes::process();
    app.a11y_event(Event::Located(Places::default()));
    let after = BuildTimes::process();
    // Other tests build trees too, but only a measured layer counts them.
    assert!(after.count > before.count);
    assert!(after.total >= before.total && after.worst >= before.worst);
    assert!(after.average() <= after.worst);
    assert_eq!(BuildTimes::default().average(), Duration::ZERO);
}

/// A timer's poll that changes nothing builds no tree, however many come.
/// One that changes the status line asks for one build. With no screen
/// reader, a poll takes no key at all (ui-layer.md, section 7, rule 7).
#[test]
fn a_poll_that_changes_nothing_builds_no_tree() {
    let (mut app, _, _) = app_with_filter();
    app.a11y = Access::measured();
    app.a11y.locating = false;

    let before = app.a11y_poll_key();
    for _ in 0..20 {
        for poll in [
            Message::AudioPoll,
            Message::MidiPoll,
            Message::Autosave,
            Message::MidiGhosts,
        ] {
            let _ = app.send(poll);
            assert!(!app.a11y.locating, "a poll that changed nothing asks for no build");
        }
    }
    assert_eq!(app.a11y_poll_key(), before);

    // The same poll, after something it reports changed underneath it.
    app.a11y_after(Touch::Poll(Some(before)));
    assert!(!app.a11y.locating);
    app.alerts.say("The audio device is gone");
    assert_ne!(app.a11y_poll_key(), before);
    app.a11y_after(Touch::Poll(Some(before)));
    assert!(app.a11y.locating, "a changed status asks for one build");
    app.a11y_after(Touch::Poll(Some(before)));
    assert!(app.a11y.locating, "and one build is on its way, not two");

    // Each part of the key is something the tree reports.
    let key = app.a11y_poll_key();
    app.a11y.set_focus(Some((1, 0)));
    assert_ne!(app.a11y_poll_key(), key);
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
    use actions::stop_at;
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
/// chosen, still ends an open undo group, as a pointer press does. A
/// request for a node that is gone ends nothing.
#[test]
fn a_click_that_changes_nothing_ends_the_group() {
    use crate::edits::ReaderGroup;
    let mut ui = crate::ui_test::Ui::with_app(app_with_every_widget());
    let _ = tree(&mut ui);
    let (module, knob) = first_of(ui.app(), "knob");
    let (radio_module, radio) = first_of(ui.app(), "radio");
    let now = std::time::Instant::now();
    let knob_node = widget_node(ui.app_mut(), module, knob);
    let steps = ui.app().session.edits.history.len();

    // Whichever way the knob can still move.
    let step = [Action::Increment, Action::Decrement]
        .into_iter()
        .find(|action| !events(ui.app(), &request(*action, knob_node, None)).is_empty())
        .expect("the knob can move one way");
    act_at(&mut ui, request(step, knob_node, None), now);
    assert_ne!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
    // A node the window does not show leaves the group open.
    let gone = request(Action::Click, NodeId(u64::MAX), None);
    assert!(!act_at(&mut ui, gone, now));
    assert_ne!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);

    let chosen = position(ui.app(), radio_module, radio).round() as usize;
    let option = piece_node(ui.app_mut(), radio_module, radio, tree::Piece::Option(chosen));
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
    let cutoff = widget_node(ui.app_mut(), module, knob);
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
/// asks which field has focus once. The layer's own messages do not ask
/// again, so the tree is not rebuilt in a loop.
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
    ui.app_mut().a11y_event(Event::Activated);
    // Its rebuild is not asked for here: this test counts the ones that
    // one message makes.
    ui.app_mut().posted.clear();
    ui.app_mut().a11y.locating = false;

    let log = ui.deliver(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let rebuilds = log
        .iter()
        .filter(|message| matches!(message, Message::A11y(Event::Located(_))))
        .count();
    let asked = log
        .iter()
        .filter(|message| matches!(message, Message::FocusMoved(_)))
        .count();
    assert!(rebuilds <= 2, "{rebuilds} rebuilds for one message");
    assert!(asked <= 1, "focus was asked {asked} times");
}

/// A screen reader focuses a control on one tile and then clicks another
/// tile. The focus does not stay on the first tile: the tree reports it on
/// the window again, and an arrow key then moves the selected tile, not a
/// control the tree still claimed was focused.
#[test]
fn a_click_on_another_tile_drops_focus_from_the_first() {
    let (mut ui, module, knob) = ui_with_filter();
    let other = ui.app_mut().session.controller.add_module("loom.filter.svf").unwrap().0;
    ui.app_mut().commit();
    let _ = ui.redraw();
    let _ = tree(&mut ui);
    let cutoff = widget_node(ui.app_mut(), module, knob);
    let other_tile = node_of(ui.app_mut(), &tile_id(other));
    let window = node_of(ui.app_mut(), &window_id());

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
    assert_eq!(ui.a11y_update().focus, window);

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
    let undo = node_of(ui.app_mut(), &tree::toolbar_id().with("undo"));
    assert!(
        ui.app_mut()
            .a11y_frame_message(&request(Action::Click, undo, None))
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
    let cutoff = widget_node(ui.app_mut(), module, knob);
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
        ui.app_mut().a11y_frame_message(&request(Action::Click, undo, None)),
        Some(Message::Undo)
    ));
    assert!(
        ui.app_mut()
            .a11y_frame_message(&request(Action::Focus, undo, None))
            .is_none()
    );
    assert!(
        ui.app_mut()
            .a11y_frame_message(&request(Action::Click, cutoff, None))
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

    let learn = node_of(ui.app_mut(), &tree::toolbar_id().with("midi_learn"));
    act_at(&mut ui, request(Action::Click, learn, None), now);
    assert!(ui.app().ui_snapshot().learning);
    // The node says it is on: the toolbar's nodes come from `loom-ui`'s
    // layout, checked with the `Ui` harness (`toolbar/tests.rs`).
}

/// What a UI ID names among the tabs: a tab, or nothing. The toolbar's,
/// the breadcrumb's, and the stats bar's parts are `loom-ui`'s and act
/// through their own clicks (`toolbar/tests.rs`, `stats_bar/tests.rs`).
#[test]
fn tabs_are_told_by_their_ids() {
    use crate::tabs::tab_of;
    let id = |text: &str| tree::fixed_id(text);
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
/// nothing. The toolbar's nodes come from `loom-ui`'s layout, so this
/// runs on the `Ui` harness.
#[test]
fn frame_nodes_are_hidden_below_a_panel() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let add = node_of(ui.app_mut(), &tree::toolbar_id().with("add_module"));
    ui.app_mut()
        .overlays
        .open(crate::overlays::Overlay::RecentList(Vec::new()));
    ui.redraw();
    assert!(!ui.app().no_overlay());
    ui.read_runtime_nodes();
    let update = ui.a11y_update();
    for id in [tree::toolbar_id(), tree::tabs_id(), tree::toolbar_id().with("undo")] {
        assert!(node(&update, node_of(ui.app_mut(), &id)).is_hidden(), "{id}");
    }
    let ui_now = ui.now();
    assert!(!act_at(&mut ui, request(Action::Click, add, None), ui_now));
}

/// The audio watcher's reading is a live value: it asks for no build, and
/// waits for the live timer. A change of the toolbar changes the key a
/// poll is compared by.
#[test]
fn bar_readings_are_live_and_the_frame_is_in_the_poll_key() {
    let (mut app, _, _) = app_with_filter();
    app.a11y = Access::measured();
    app.a11y.locating = false;
    let _ = app.send(Message::Audio(crate::audio_watch::Event::Stats {
        dropouts: 0,
        at: std::time::Instant::now(),
        peak: 0.1,
        max: 0.2,
        silenced: false,
        clipped: false,
    }));
    assert!(!app.a11y.locating, "a reading asks for no build");
    assert!(app.a11y.live_waits(), "it waits for the live timer");

    let key = app.a11y_poll_key();
    let _ = app.send(Message::Learn(crate::learn::Message::Toggle));
    assert_ne!(app.a11y_poll_key(), key, "the toolbar and the bar changed");
    let key = app.a11y_poll_key();
    let _ = app.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Matrix)));
    assert_ne!(app.a11y_poll_key(), key, "the open tab changed");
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
        open(&|app, module| app.overlays.open(Overlay::Menu(ContextMenu::Tile { module, at }))),
        open(&|app, module| {
            let output = loom_canvas::PortRef {
                module,
                output: true,
                index: 0,
            };
            let area = Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0));
            let menu = crate::probe_menu::ProbeMenu::open(output, at, at, area);
            app.overlays.open(Overlay::Menu(ContextMenu::Probe(menu)));
        }),
        open(&|app, _| app.overlays.open(Overlay::RecentList(Vec::new()))),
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
        InputOwner::RecentList,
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
        // toolbar is `loom-ui`'s: its nodes come from the runtime's layout.
        ui.read_runtime_nodes();
        let panic_id = tree::toolbar_id().with("panic");
        assert!(ui.runtime().bounds(&panic_id).is_some(), "Panic is drawn");
        let update = ui.a11y_update();
        let panic_node = node_of(ui.app_mut(), &panic_id);
        let click = ui.app().a11y_frame_message(&request(Action::Click, panic_node, None));
        assert_eq!(
            matches!(click, Some(Message::Panic)),
            open,
            "{owner:?}: a Click on Panic"
        );
        assert_eq!(node(&update, panic_node).is_hidden(), !open, "{owner:?}: Panic's node");
        for group in [tree::toolbar_id(), tree::tabs_id(), tile_id(module)] {
            let group_node = node_of(ui.app_mut(), &group);
            assert_eq!(node(&update, group_node).is_hidden(), !open, "{owner:?}: {group}");
        }
        let knob_node = widget_node(ui.app_mut(), module, knob);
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
        let shortcuts_node = node_of(ui.app_mut(), &shortcuts);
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
            .bounds(&tree::toolbar_id().with("panic"))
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
/// `select` selected: the places the window gives, the tree, and the items.
fn inspector_of(ui: &mut crate::ui_test::Ui, select: &[u32]) -> (Places, TreeUpdate, Vec<super::items::Item>) {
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
    use super::items::Kind;
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let (_, update, items) = inspector_of(&mut ui, &[module]);
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
    let slider_id = crate::inspector::ids::part(&row, "value");
    let slider = super::items::find(&items, &slider_id).expect("the cutoff row has a slider");
    assert_eq!(slider.kind, Kind::Slider);
    let found = node(&update, node_of(ui.app_mut(), &slider_id));
    assert_eq!(found.role(), Role::Slider);
    let spec = ui.app().control_target(module, 0, ControlPart::Main).unwrap().spec;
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

    let index = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .parameter_index("cutoff")
        .unwrap();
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
    let node_id = node_of(ui.app_mut(), &slider_id);
    let at = ui.now();
    // The runtime's slider carries out Increment, 1% of its travel, as an
    // arrow key does and as the tile knob does (the decisions row of
    // 2026-11-11, done in row 4d), and steps in quick turn are one group.
    ui.app_mut().a11y_event(Event::Activated);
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
    ui_act(
        &mut ui,
        &request(Action::SetValue, node_id, Some(ActionData::NumericValue(1000.0))),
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

/// A row's value field takes text as typing and Enter would, offers Focus,
/// and is reported as focused while it has keyboard focus.
#[test]
fn an_inspector_field_takes_text_and_focus() {
    let (app, module, _) = app_with_filter();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let (_, update, _) = inspector_of(&mut ui, &[module]);
    let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
    let field_id = crate::inspector::ids::part(&row, "field");
    let field = node_of(ui.app_mut(), &field_id);
    let found = node(&update, field);
    assert_eq!(found.role(), Role::TextInput);
    assert!(found.label().is_some_and(|name| name.contains("value")));
    assert!(found.supports_action(Action::Focus) && found.supports_action(Action::SetValue));

    let _ = ui.deliver(Message::A11y(Event::Action(request(
        Action::SetValue,
        field,
        Some(ActionData::Value("640".into())),
    ))));
    let index = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .parameter_index("cutoff")
        .unwrap();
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
    let _ = ui.deliver(Message::A11y(Event::Action(request(Action::Focus, field, None))));
    assert_eq!(ui.focused_field(), ui.app().value_field_part(module, index));
    assert_eq!(
        ui.app().focus,
        ui.app().value_field_part(module, index),
        "the app heard of it"
    );
    ui.read_runtime_nodes();
    assert_eq!(ui.a11y_update().focus, field);
}

/// A row whose choices are shown at once is a set of options, one chosen,
/// and a Click on another option chooses it.
#[test]
fn an_inspector_option_click_chooses_it() {
    use super::items::Kind;
    let app = app_with_every_widget();
    let modules: Vec<u32> = app.ui_snapshot().tiles.iter().map(|tile| tile.id).collect();
    let mut ui = crate::ui_test::Ui::with_app(app);
    // The first module whose inspector shows a choice as options.
    let (module, options) = modules
        .into_iter()
        .find_map(|module| {
            let (_, _, items) = inspector_of(&mut ui, &[module]);
            let options = items
                .first()?
                .walk()
                .into_iter()
                .find(|item| item.kind == Kind::Options)?
                .clone();
            Some((module, options))
        })
        .expect("a module shows a choice as options");
    let (_, update, _) = inspector_of(&mut ui, &[module]);
    assert_eq!(
        node(&update, node_of(ui.app_mut(), &options.id)).role(),
        Role::RadioGroup
    );
    let chosen = options.children.iter().filter(|o| o.on == Some(true)).count();
    assert_eq!(chosen, 1);
    let other = options
        .children
        .iter()
        .find(|o| o.on == Some(false))
        .expect("another option")
        .clone();
    let target = node_of(ui.app_mut(), &other.id);
    assert_eq!(node(&update, target).role(), Role::RadioButton);
    let ui_now = ui.now();
    act_at(&mut ui, request(Action::Click, target, None), ui_now);
    let (_, update, _) = inspector_of(&mut ui, &[module]);
    assert_eq!(node(&update, target).toggled(), Some(accesskit::Toggled::True));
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
    let number = ui.app_mut().a11y.ids.number(&row);

    let other = ui.app_mut().session.controller.add_module("loom.filter.svf").unwrap().0;
    ui.app_mut().commit();
    let _ = inspector_of(&mut ui, &[module]);
    assert_eq!(ui.app_mut().a11y.ids.number(&row), number, "another module came");
    let _ = ui.app_mut().session.controller.remove_module(ModuleId(other));
    ui.app_mut().commit();
    let _ = inspector_of(&mut ui, &[module]);
    assert_eq!(ui.app_mut().a11y.ids.number(&row), number, "and went");

    // Nothing selected: the rows are gone from the table. Asking for the
    // row's number above marked it as seen once more, so the first build
    // keeps it and the next drops it.
    let _ = inspector_of(&mut ui, &[]);
    let _ = inspector_of(&mut ui, &[]);
    assert_eq!(ui.app().a11y.ids.id(number), None);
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
        super::items::find(&items, &exposed).is_some(),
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
            Some(super::items::SetNumber::Param { module, .. }) if item.id.is_under(&exposed) => Some(*module),
            _ => None,
        })
        .expect("the exposed row edits an inner module");
    ui.send(Message::OpenTile(2));
    let (places, _, items) = inspector_of(&mut ui, &[inner]);
    let own = crate::inspector::ids::row(inner, crate::inspector::ids::Kind::Param, "cutoff");
    assert_ne!(own, exposed);
    assert!(super::items::find(&items, &own).is_some(), "the inner module's own row");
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
    let field = node_of(ui.app_mut(), &crate::inspector::ids::part(&row, "field"));
    let _ = ui.deliver(Message::A11y(Event::Action(request(Action::Focus, field, None))));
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
    let lfo = app.session.controller.add_module("loom.mod.lfo").unwrap();
    app.commit();
    let graph = app.session.controller.graph();
    let cutoff = graph.node(ModuleId(filter)).unwrap().parameter_index("cutoff").unwrap();
    let resonance = graph
        .node(ModuleId(filter))
        .unwrap()
        .parameter_index("resonance")
        .unwrap();
    let out = loom_core::OutputRef { module: lfo, port: 0 };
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
        super::items::find(&items, &drives)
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
    let number = ui.app_mut().a11y.ids.number(&kept);
    let _ = ui.app_mut().session.controller.remove_assignment(first).unwrap();
    ui.app_mut().commit();
    assert_eq!(lines(&mut ui), vec![kept.clone()]);
    assert_eq!(ui.app_mut().a11y.ids.number(&kept), number);
}

/// One Increment on the inspector's Cutoff slider moves as far as one on
/// the tile's Cutoff knob: 1% of travel. Each steps as its own arrow key
/// does (section 7, rule 5). Brylie chose 1% for both (2026-11-11); Iced's
/// slider shared one step between its keys and a drag, so it kept 0.1%
/// until our own slider separated them, in plan 3.2, row 4d.2.
#[test]
fn the_inspector_slider_steps_as_the_tile_knob() {
    let (mut ui, module, knob) = ui_with_filter();
    let _ = inspector_of(&mut ui, &[module]);
    let index = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(module))
        .unwrap()
        .parameter_index("cutoff")
        .unwrap();
    let spec = ui.app().control_target(module, knob, ControlPart::Main).unwrap().spec;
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
            node_of(ui.app_mut(), &crate::inspector::ids::part(&row, "value"))
        } else {
            widget_node(ui.app_mut(), module, knob)
        };
        let before = position(&ui);
        if target == "inspector" {
            // The runtime's slider carries out a screen reader's Increment.
            let row = crate::inspector::ids::row(module, crate::inspector::ids::Kind::Param, "cutoff");
            ui.app_mut().a11y_event(Event::Activated);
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
fn first_assignment(app: &App) -> loom_core::AssignmentId {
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
            .map(|r| crate::matrix::access::row(loom_core::AssignmentId(r.id)))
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
    ui.app_mut().a11y_event(Event::Activated);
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
    let kept_node = node_of(ui.app_mut(), &kept_cell);
    let gone_node = node_of(ui.app_mut(), &gone_cell);
    ui.send(Message::Matrix(crate::matrix::Event::Remove(gone)));
    let _ = ui.redraw();
    let _ = ui.a11y_tree();
    let _ = ui.a11y_tree();
    assert_eq!(
        ui.app().a11y.ids.id(kept_node.0),
        Some(&kept_cell),
        "the kept row's node stays"
    );
    assert_eq!(
        ui.app().a11y.ids.id(gone_node.0),
        None,
        "the removed row's entries are gone"
    );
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
    use loom_core::ModuleNames as _;
    use loom_patch::ModulePath;
    let mut ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    let (svf, cutoff) = {
        let graph = ui.app().session.controller.graph();
        let (svf, node) = graph
            .nodes()
            .find(|(_, n)| n.descriptor.id == "loom.filter.svf")
            .expect("the filter two levels down");
        (svf, node.parameter_index("cutoff").unwrap())
    };
    let note_pitch = loom_core::OutputRef {
        module: ModuleId(1),
        port: 0,
    };
    let scope = ModuleId(11);
    let window = {
        let graph = ui.app().session.controller.graph();
        graph.node(scope).unwrap().parameter_index("window").unwrap()
    };
    ui.app_mut().assign(note_pitch, scope, window);
    let outer = ui.app().session.controller.graph().assignments().next().unwrap().0;
    // An LFO inside the Voice onto the same cutoff, so the inner
    // assignment comes first in the file's order.
    ui.app_mut().show_level(&ModulePath::top(2));
    let lfo = ui
        .app()
        .modules
        .iter()
        .copied()
        .find(|d| d.id == "loom.mod.lfo")
        .unwrap();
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
        .assign(loom_core::OutputRef { module: inner, port: 0 }, svf, cutoff);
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
    let option = UiId::panel("loom-ui.select-list")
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
    ui.app_mut().a11y_event(Event::Activated);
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
        super::items::find(&items, &depth_id).is_some(),
        "the card's depth is reported"
    );
    let slider = node_of(ui.app_mut(), &depth_id);
    let depth = |app: &App| app.session.controller.graph().assignment(id).unwrap().depth;
    // The runtime's slider carries out Increment (plan 3.2, row 4d.2), and
    // the app keeps the depth on the percent grid.
    ui.app_mut().a11y_event(Event::Activated);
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
            open(&|app| app.overlays.open(Overlay::Menu(ContextMenu::Tile { module: 4, at }))),
        ),
        (
            "probe menu",
            open(&|app| {
                let output = loom_canvas::PortRef {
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
                app.overlays.open(Overlay::RecentList(rows));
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
    use super::items::Kind;
    for (name, mut ui) in with_each_small_overlay() {
        ui.read_runtime_nodes();
        let update = ui.a11y_update();
        let frames = ui.app().a11y_frames();
        // The probe menu and Recent are the runtime's (row 3b): their nodes
        // come from their panels, placed by the runtime's layout.
        if let Some((role, label, id)) = frames.ours_overlay.clone() {
            assert!(frames.overlay.is_empty(), "{name}: reported once");
            let root_node = node(&update, node_of(ui.app_mut(), &id));
            assert!(!root_node.is_hidden(), "{name}: the overlay is not hidden");
            assert!(root_node.is_modal(), "{name}: it owns the input");
            assert_eq!(root_node.role(), role, "{name}");
            assert!(!label.is_empty(), "{name}: it has a name");
            let stops = ui.app().our_stops();
            let items: Vec<_> = stops.iter().filter(|stop| stop.is_under(&id)).collect();
            assert!(!items.is_empty(), "{name}: something acts");
            for item in items {
                let found = node(&update, node_of(ui.app_mut(), item));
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
            let panic = node(&update, node_of(ui.app_mut(), &tree::toolbar_id().with("panic")));
            assert!(panic.is_hidden(), "{name}: what it covers stays hidden");
            continue;
        }
        assert_eq!(frames.overlay.len(), 1, "{name}: one overlay is reported");
        let root = &frames.overlay[0];
        let root_node = node(&update, node_of(ui.app_mut(), &root.id));
        assert!(!root_node.is_hidden(), "{name}: the overlay is not hidden");
        assert!(root_node.is_modal(), "{name}: it owns the input");
        assert!(root.label.as_deref().is_some_and(|label| !label.is_empty()), "{name}");
        let role = root_node.role();
        assert!(
            matches!(role, Role::Menu | Role::Dialog | Role::AlertDialog),
            "{name}: {role:?}"
        );
        assert!(
            ui.runtime().bounds(&root.id).is_some(),
            "{name}: the window drew {}",
            root.id
        );
        let mut acting = 0;
        for item in root.walk() {
            let found = node(&update, node_of(ui.app_mut(), &item.id));
            assert!(!found.is_hidden(), "{name}: {} is not hidden", item.id);
            if item.kind == Kind::Text {
                assert!(found.value().is_some_and(|text| !text.is_empty()), "{}", item.id);
                continue;
            }
            assert!(
                item.label.as_deref().is_some_and(|label| !label.is_empty()),
                "{name}: {} has a name",
                item.id
            );
            if item.click.is_none() {
                continue;
            }
            acting += 1;
            let place = ui
                .runtime()
                .bounds(&item.id)
                .unwrap_or_else(|| panic!("{name}: the window drew no `{}`", item.id));
            assert!(place.width > 0.0 && place.height > 0.0, "{}", item.id);
            assert!(found.bounds().is_some(), "{} has bounds", item.id);
        }
        assert!(acting > 0, "{name}: something acts");
        let panic = node(&update, node_of(ui.app_mut(), &tree::toolbar_id().with("panic")));
        assert!(panic.is_hidden(), "{name}: what it covers stays hidden");
    }
}

/// A menu's keys move its highlight, and the tree reports the highlighted
/// item as focus. With no highlight, focus is on the menu. Enter picks the
/// highlighted item and Escape closes the menu.
#[test]
fn a_menu_highlight_is_moved_by_keys_and_reported_as_focus() {
    use loom_ui_core::{Key, Modifiers};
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
        ui.app().a11y.ids.id(update.focus.0).cloned()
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
    let meter = node_of(ui.app_mut(), &crate::menus::probe_id().with("meter"));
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
        app.session.controller.add_module("loom.osc.sine").unwrap();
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
    let cancel = node_of(ui.app_mut(), &crate::overlays::access::answer_id("cancel"));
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
        ui.app().a11y_frames().focused_item.is_some(),
        "a row has the panel's focus"
    );
    ui.app_mut().edit(|app| {
        app.session.controller.add_module("loom.osc.sine").unwrap();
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
                    app.session.controller.add_module("loom.osc.sine").unwrap();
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
            let node = node_of(ui.app_mut(), &model.items[0].id);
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
        module: 4,
        at: Point::new(300.0, 300.0),
    }));
    ui.app_mut().overlays.help = Some(crate::help::Help::shortcuts());
    let _ = ui.redraw();
    let frames = ui.app().a11y_frames();
    // Help is the runtime's (row 6): its nodes come from its panel, and the
    // menu under it gives none.
    assert!(frames.overlay.is_empty(), "no overlay of Iced's is reported");
    assert_eq!(
        frames.ours_overlay.map(|(_, _, id)| id),
        Some(crate::overlays::access::help_id())
    );
}

/// The menu key opens the selected tile's menu with the pointer anywhere,
/// but never under an overlay that owns the input, such as help.
#[test]
fn the_menu_key_opens_no_tile_menu_under_help() {
    use loom_ui_core::{Key, Modifiers};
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
    use loom_ui_core::{Key, Modifiers};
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
    let tile = node_of(ui.app_mut(), &tile_id(4));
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
            module: 4,
            at: Point::new(100.0, 100.0),
            area: Rect::new(Point::new(0.0, 0.0), Size::new(800.0, 600.0)),
            by_key,
        }));
        let _ = ui.redraw();
        // The tile menu is the runtime's (row 3d): its focus is in the
        // runtime's nodes.
        ui.read_runtime_nodes();
        let update = ui.a11y_update();
        let focus = ui.app().a11y.ids.id(update.focus.0).cloned();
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
    let tile = node_of(ui.app_mut(), &tile_id(4));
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
    let target = widget_node(ui.app_mut(), filter, knob);
    let index = {
        let node = ui.app().session.controller.graph().node(ModuleId(filter)).unwrap();
        loom_core::ModuleNames::parameter_index(node, "cutoff").unwrap()
    };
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
    let index = {
        let node = ui.app().session.controller.graph().node(ModuleId(module)).unwrap();
        loom_core::ModuleNames::parameter_index(node, "cutoff").unwrap()
    };
    let field = ui.value_field(module, index);
    let _ = ui.move_to(field);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.typewrite("1234");
    assert!(ui.app().session.value_draft.is_some(), "a draft is typed");
    assert!(ui.app().focus.is_some());
    let cutoff = |app: &App| app.session.controller.graph().node(ModuleId(module)).unwrap().params[index];

    let _ = ui.a11y_update();
    let target = widget_node(ui.app_mut(), module, knob);
    let _ = reader(&mut ui, request(Action::Focus, target, None));
    let _ = ui.redraw();
    assert!(!ui.app().focus.is_some(), "the field is closed");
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
    use super::items::{Kind, messages};
    use crate::inspector::Inspector;
    // Every item of the panel shown now, after a redraw.
    let check = |ui: &mut crate::ui_test::Ui, name: &str, want: fn(&Inspector) -> bool| {
        let _ = ui.redraw();
        assert!(
            want(&ui.app().inspector_model()),
            "{name}: the inspector shows the state"
        );
        // A variant the runtime draws gives its own nodes, whose names the
        // runtime checks as it lays them out (section 7, rule 2); its items
        // still say what each part sends (`inspector/panel/routes.rs`).
        if ui.app().inspector_ours() {
            let shown = match ui.app().inspector_model() {
                Inspector::Several(_) => Some(loom_ui_core::UiId::panel("inspector").with("several")),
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
            assert!(ui.app().a11y_frames().panel.is_empty(), "{name}: no Iced items too");
        }
        let items = crate::inspector::access::items(&ui.app().inspector_model());
        assert!(!items.is_empty(), "{name}: the panel is reported");
        let mut acting = 0;
        for item in items.iter().flat_map(super::items::Item::walk) {
            if item.kind != Kind::Text {
                assert!(
                    item.label.as_deref().is_some_and(|label| !label.is_empty()),
                    "{name}: {} has a name",
                    item.id
                );
            }
            let sends = [Action::Click, Action::Increment, Action::Decrement]
                .into_iter()
                .any(|action| !messages(item, action, None).is_empty())
                || !messages(item, Action::SetValue, Some(&ActionData::NumericValue(0.5))).is_empty()
                || !messages(item, Action::SetValue, Some(&ActionData::Value("1".into()))).is_empty();
            if item.click.is_some() || item.set_number.is_some() || item.set_text.is_some() {
                assert!(sends || !item.enabled, "{name}: {} sends something", item.id);
                acting += 1;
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
            loom_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: std::collections::BTreeMap::from([("amount".into(), 0.5)]),
                ranges: std::collections::BTreeMap::new(),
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
    let cutoff = {
        let node = ui.app().session.controller.graph().node(ModuleId(4)).unwrap();
        node.parameter_index("cutoff").unwrap()
    };
    ui.app_mut()
        .session
        .controller
        .map_midi_named(
            loom_core::MidiControl {
                channel: 0,
                controller: 74,
            },
            ModuleId(4),
            "cutoff",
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
            .flat_map(super::items::Item::walk)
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
            .flat_map(super::items::Item::walk)
            .any(|item| item.id.to_string().ends_with("midi/settings/encoding")),
        "the Relative mode shows its encoding"
    );
    ui.send(Message::Modulation(crate::modulation::Message::AddModulation {
        module: 4,
        index: cutoff,
    }));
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
        .find(|(_, node)| node.descriptor.id == "loom.filter.svf")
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
        role: "loom.role.filter".to_string(),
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
        mode: loom_patch::modes::Mode::Stack,
    }));
    ui.send(Message::Mode(crate::modes::Message::SetCopies { tile: 2, copies: 3 }));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    check(&mut ui, "stack", |m| matches!(m, Inspector::SubPatch(_)));
    // A layer, which lists its members.
    ui.send(Message::Mode(crate::modes::Message::SetMode {
        tile: 2,
        mode: loom_patch::modes::Mode::Layer,
    }));
    check(&mut ui, "layer", |m| matches!(m, Inspector::SubPatch(_)));
    assert!(
        crate::inspector::access::items(&ui.app().inspector_model())
            .iter()
            .flat_map(super::items::Item::walk)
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
    node_of(ui.app_mut(), &id)
}

/// The tree as the window sends it, with the runtime's own nodes read first.
fn tree_with_ours(ui: &mut crate::ui_test::Ui) -> TreeUpdate {
    ui.read_runtime_nodes();
    ui.a11y_update()
}

/// The module browser in the tree: a modal dialog whose search field has
/// the focus, with the highlighted row as its active descendant and as the
/// list box's selected option. Up and Down move the selection and leave
/// the focus in the field. Every part that acts is where the window drew
/// it.
#[test]
fn the_module_browser_is_reported_with_the_focus_in_its_field() {
    let dir = crate::recovery::tests::TempDir::new("a11y-browser");
    let mut ui = browser_ui(&dir.0);
    let update = tree_with_ours(&mut ui);
    let dialog = node(&update, node_of(ui.app_mut(), &crate::browser::browser_id()));
    assert_eq!(dialog.role(), Role::Dialog);
    assert!(dialog.is_modal());
    let field = node_of(ui.app_mut(), &crate::browser::search_id());
    assert_eq!(update.focus, field, "the search field has the focus");
    let first = browser_option(&mut ui, 0);
    assert_eq!(node(&update, field).active_descendant(), Some(first));
    assert_eq!(node(&update, first).is_selected(), Some(true));
    assert_eq!(node(&update, first).role(), Role::ListBoxOption);
    let list = node(&update, node_of(ui.app_mut(), &crate::browser::list_id()));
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
    let update = tree_with_ours(&mut ui);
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
    let dir = crate::recovery::tests::TempDir::new("a11y-browser-click");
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
    let dir = crate::recovery::tests::TempDir::new("a11y-browser-menu");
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
    let update = tree_with_ours(&mut ui);
    let module = browser_option(&mut ui, 0);
    assert!(!node(&update, module).supports_action(Action::ShowContextMenu));
    let option = browser_option(&mut ui, row);
    assert!(node(&update, option).supports_action(Action::ShowContextMenu));
    let id = ui.app().overlays.browser().unwrap().model().rows[row].id.clone();
    ui.a11y_action(&id, Action::ShowContextMenu);
    let update = tree_with_ours(&mut ui);
    let item = node_of(ui.app_mut(), &crate::browser::insert_linked_id(&id));
    let field = node_of(ui.app_mut(), &crate::browser::search_id());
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
    let dir = crate::recovery::tests::TempDir::new("a11y-browser-help");
    let mut ui = browser_ui(&dir.0);
    let _ = ui.places();
    let option = browser_option(&mut ui, 0);
    ui.send(Message::ShowHelp);
    let _ = ui.redraw();
    assert!(ui.app().overlays.help.is_some());
    let update = tree_with_ours(&mut ui);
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
    let library = crate::recovery::tests::TempDir::new("a11y-patches-library");
    let source = crate::recovery::tests::TempDir::new("a11y-patches-rows");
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
    let update = tree_with_ours(&mut ui);
    let field = node_of(ui.app_mut(), &crate::patches::part_id("search"));
    assert_eq!(update.focus, field);

    let paths = crate::patches::patch_files(&source.0, &std::sync::atomic::AtomicBool::new(false));
    let mut selected: Option<(UiId, NodeId)> = None;
    for batch in paths.chunks(3) {
        let rows = batch.iter().map(|path| crate::patches::Row::read(path)).collect();
        ui.send(Message::Patches(crate::patches::Message::Found { open, rows }));
        let _ = ui.redraw();
        let update = tree_with_ours(&mut ui);
        assert_eq!(update.focus, field, "the focus stays in the field");
        let model = ui.app().overlays.patches().unwrap().model().clone();
        let list = node(&update, node_of(ui.app_mut(), &crate::patches::part_id("list")));
        assert_eq!(list.size_of_set(), Some(model.rows.len()));
        let highlighted = model.rows[model.highlight.unwrap()].id.clone();
        let number = node_of(ui.app_mut(), &highlighted);
        assert_eq!(node(&update, number).is_selected(), Some(true));
        if let Some((id, before)) = &selected {
            assert_eq!(id, &highlighted, "the highlight stays on its patch");
            assert_eq!(*before, number, "and keeps its node");
        }
        selected = Some((highlighted, number));
    }
    // Every part that acts has its place, from the runtime's layout.
    let update = tree_with_ours(&mut ui);
    for id in [
        crate::patches::part_id("close"),
        crate::patches::part_id("search"),
        crate::patches::part_id("author"),
    ] {
        let number = node_of(ui.app_mut(), &id);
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
                    ui.app().a11y.ids.id(id.0),
                    node.role()
                );
                assert!(
                    node.label().is_some_and(|label| !label.is_empty()),
                    "{name}: {:?} {:?} has a name",
                    ui.app().a11y.ids.id(id.0),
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
                    ui.app().a11y.ids.id(id.0)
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
        let _ = ui.deliver(Message::A11y(Event::Activated));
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
    let activity = node_of(ui.app_mut(), &part_id("activity"));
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
        Some(&question_id("changes").with("yes")),
        "the first question has the focus"
    );
    let before = ui.app().rig.store.saved().show_activity;
    let _ = reader(&mut ui, request(Action::Click, activity, None));
    assert_eq!(ui.app().rig.store.saved().show_activity, before, "Preferences is inert");

    for part in [question_id("changes").with("give-up"), button_id("use")] {
        ui.a11y_action(&part, Action::Click);
    }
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

/// The chooser opened from the patch's details sets the patch's licence
/// and marks the patch unsaved. Patch details are not undo steps
/// (patch-metadata.md), and a default licence is a preference, so neither
/// adds one.
#[test]
fn a_licence_from_the_chooser_adds_no_undo_step() {
    use crate::licence_chooser::panel::{button_id, question_id};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let before = ui.app().session.document.info().license.clone();
    let steps = ui.app().session.edits.history.len();
    let _ = ui
        .app_mut()
        .send(Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
    let _ = ui.redraw();
    for part in [
        question_id("changes").with("no"),
        question_id("commercial").with("yes"),
        button_id("use"),
    ] {
        ui.a11y_action(&part, Action::Click);
    }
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
    let dir = crate::recovery::tests::TempDir::new("a11y-browser-undo");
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
/// others. Turning activity on changes its check box, and the status line
/// says so.
#[test]
fn one_change_in_preferences_sends_only_what_changed() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.app_mut().send(Message::Preferences(crate::settings::Message::Open));
    let _ = ui.redraw();
    ui.app_mut().a11y_event(Event::Activated);
    ui.read_runtime_nodes();
    let _ = ui.a11y_update();
    let on = ui.app().rig.store.saved().show_activity;
    let _ = ui
        .app_mut()
        .send(Message::Preferences(crate::settings::Message::Activity(!on)));
    let _ = ui.redraw();
    ui.read_runtime_nodes();
    let places = ui.places();
    let (_, changes) = ui.app_mut().a11y_changes(&places);
    let changes = changes.expect("the check box changed");
    let activity = node_of(ui.app_mut(), &crate::settings::panel::part_id("activity"));
    let status = node_of(ui.app_mut(), &crate::stats_bar::stats_id().with("status"));
    let mut sent = sent_ids(&changes);
    sent.sort_by_key(|id| id.0);
    let mut expected = vec![activity, status];
    expected.sort_by_key(|id| id.0);
    assert_eq!(
        sent, expected,
        "the check box, and the status line that says what changed"
    );
}

/// A message posted with `App::post` runs on the next turn, before the
/// window's answer to a question that turn asked, as the bridge orders
/// them (no nested updates, section 2): a screen reader's Click on the
/// Outline tab, which Iced still draws, posts the tab's message, and the
/// tree then asks where the parts are. The posted message comes first.
#[test]
fn a_posted_message_runs_before_the_window_answers() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(Message::A11y(Event::Activated));
    let _ = ui.redraw();
    let _ = ui.a11y_update();
    let tab = node_of(ui.app_mut(), &crate::tabs::tab_id(crate::matrix::Tab::Outline));
    let log = ui.deliver(Message::A11y(Event::Action(request(Action::Click, tab, None))));
    let item = format!(
        "{:?}",
        Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline))
    );
    let posted = log.iter().position(|message| format!("{message:?}") == item);
    let located = log
        .iter()
        .position(|message| matches!(message, Message::A11y(Event::Located(_))));
    assert!(
        matches!((posted, located), (Some(posted), Some(located)) if posted < located),
        "the posted message, then the answer: {posted:?}, {located:?}"
    );
    assert_eq!(
        ui.app().right_tab,
        crate::matrix::Tab::Outline,
        "the Click chose the tab"
    );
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
                PatchModule(id: 1, kind: "loom.struct.input@1", label: Some("in")),
                PatchModule(id: 4, kind: "loom.struct.output@1", label: Some("out")),
                PatchModule(id: 9, kind: "loom.struct.slot@1", slot: Some(Slot(role: "loom.role.filter@1"))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (9, "in")),
                PatchCable(from: (9, "out"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 9, param: "cutoff")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "loom.osc.sine@1"),
        PatchModule(id: 2, kind: "loom.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 3, kind: "loom.io.audio-out@1"),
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
    let found = node(&update, widget_node(ui.app_mut(), 2, 0));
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
    ui.app_mut().a11y.set_focus(Some((2, 0)));
    let tile = node_of(ui.app_mut(), &tile_id(2));
    assert_eq!(tree(&mut ui).focus, tile);
}

/// An inert control keeps the role a live control of its kind has, so
/// the role does not change under a screen reader's focus when its slot
/// fills: a toggle is a switch, a select a combo box (sub-patches.md,
/// Empty slots).
#[test]
fn an_inert_control_keeps_the_role_of_its_kind() {
    use loom_canvas::WidgetViewKind;
    use loom_ui::access::Role;
    let role = crate::canvas::access::control_role;
    assert_eq!(role(&WidgetViewKind::Knob { steps: 0 }), Role::Slider);
    assert_eq!(role(&WidgetViewKind::Toggle), Role::Switch);
    assert_eq!(role(&WidgetViewKind::Button), Role::Button);
    assert_eq!(role(&WidgetViewKind::Select { options: Vec::new() }), Role::ComboBox);
    assert_eq!(role(&WidgetViewKind::Radio { options: Vec::new() }), Role::RadioGroup);
}

/// The tree goes to the shell as an effect, the whole tree with its
/// changes, and only while a screen reader listens.
#[test]
fn the_tree_goes_out_as_an_effect() {
    let (mut app, _, _) = app_with_filter();
    let accessibility = |app: &mut App| {
        std::mem::take(&mut app.effects)
            .into_iter()
            .filter_map(|effect| match effect {
                loom_ui::Effect::Accessibility { whole, changes } => Some((whole, changes)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    app.a11y_event(Event::Located(Places::default()));
    assert!(accessibility(&mut app).is_empty(), "no screen reader, no tree");
    listen(&mut app);
    let sent = accessibility(&mut app);
    let [(whole, Some(changes))] = sent.as_slice() else {
        panic!("one tree with its changes: {} sent", sent.len());
    };
    assert!(whole.tree.is_some(), "the whole tree has its root");
    assert!(!changes.nodes.is_empty(), "the first changes are every node");
}

/// A screen reader that starts takes the window's scale, so the first
/// tree's bounds are in the window's physical pixels (rule 8).
#[test]
fn a_screen_reader_takes_the_windows_scale() {
    let (mut app, _, _) = app_with_filter();
    let (sender, _inbox) = std::sync::mpsc::channel();
    let waker = loom_ui::Waker::new(sender, std::sync::Arc::new(|| {}));
    let mut window = loom_ui::WindowState::new(loom_ui_core::Size::new(1440.0, 900.0));
    window.scale = 2.0;
    let cx = loom_ui::Context::new(std::time::Instant::now(), &waker, None, window);
    let _ = app.update(Message::A11y(Event::Activated), &cx);
    assert!(app.a11y.is_active());
    assert_eq!(app.window_scale, 2.0);
}

/// A lights message counts as its own frame cause, apart from the meters,
/// and a telemetry message counts as meters. A lights message is still a
/// live reading: it marks the tree's live values as waiting and asks no
/// focus question, as a meters message does (frame-meter.md, Causes).
#[test]
fn a_lights_message_is_a_live_reading_of_its_own() {
    use loom_canvas::stats::{FrameCause, requests_this_thread};
    let mut app = app_with_every_widget();
    listen(&mut app);
    let _ = app.send(Message::FocusMoved(Some(UiId::panel("inspector"))));
    assert!(!app.a11y.live_waits());

    let (lights, meters) = (
        requests_this_thread(FrameCause::Lights),
        requests_this_thread(FrameCause::Meters),
    );
    let _ = app.send(Message::Lights(Vec::new()));
    assert_eq!(requests_this_thread(FrameCause::Lights), lights + 1);
    assert_eq!(requests_this_thread(FrameCause::Meters), meters, "not meters");
    assert!(app.a11y.live_waits(), "a live reading");

    // The live timer sends what waited, so the telemetry message below
    // must mark the live values again.
    app.a11y_event(Event::LiveTick);
    let _ = app.a11y_changes(&Places::default());
    assert!(!app.a11y.live_waits(), "nothing waits after the timer");

    let _ = app.send(Message::Telemetry(crate::monitor::Update::default()));
    assert_eq!(requests_this_thread(FrameCause::Meters), meters + 1);
    assert_eq!(requests_this_thread(FrameCause::Lights), lights + 1);
    assert!(app.a11y.live_waits(), "a telemetry message is a live reading too");
}

/// A change while a rebuild is in flight (an autosave's warning, say) is
/// not dropped: the in-flight build is sent, then exactly one more is asked
/// for, which sees the change; and nothing more after it.
#[test]
fn a_change_during_a_rebuild_asks_for_one_more() {
    let (mut app, _, _) = app_with_filter();
    listen(&mut app);
    app.a11y_after(Touch::Changed);
    assert!(app.a11y.locating, "a rebuild is in flight");
    app.alerts.warn("Autosave failed");
    app.a11y_after(Touch::Changed);
    app.a11y_event(Event::Located(Places::default()));
    assert!(app.a11y.locating, "one more build was asked for");
    app.a11y_event(Event::Located(Places::default()));
    assert!(!app.a11y.locating, "and no third");
    assert!(!app.a11y.again);
}

/// The canvas's open editor owns accessibility focus and reports its current draft and caret.
#[test]
fn typed_value_field_reports_its_draft_selection_and_returns_focus_to_the_knob() {
    use crate::ui_test::key_press;
    use loom_ui_core::{Key, Modifiers};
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

/// Places measured before a resize are superseded before the reader sees
/// them. A part placed from what Iced reports, since the matrix moved
/// (plan 3.2, row 4e): the patch map, in the canvas's corner, which the
/// window's new size moves.
#[test]
fn a_stale_located_answer_is_read_again_after_resize() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.deliver(Message::A11y(Event::Activated));
    for _ in 0..3 {
        ui.redraw();
    }
    let old = ui.places();
    let id = tree::canvas_id().with("patch-map");
    let node_id = crate::a11y::tests::node_of(ui.app_mut(), &id);
    let x0 = |trees: &[TreeUpdate]| {
        trees
            .iter()
            .rev()
            .find_map(|tree| tree.nodes.iter().find(|(n, _)| *n == node_id))
            .and_then(|(_, node)| node.bounds())
            .map(|bounds| bounds.x0)
    };
    let before = x0(&ui.take_sent_trees()).or_else(|| {
        let tree = ui.a11y_update();
        node(&tree, node_id).bounds().map(|b| b.x0)
    });
    ui.resize(1360.0, 810.0);
    ui.deliver(Message::A11y(Event::Located(old)));
    for _ in 0..4 {
        ui.redraw();
    }
    let trees = ui.take_sent_trees();
    assert!(!trees.is_empty());
    let after = x0(&trees).expect("the patch map was sent again");
    assert_ne!(Some(after), before, "with its new place");
    let tree = ui.a11y_update();
    assert_eq!(
        node(&tree, node_id).bounds().map(|b| b.x0),
        Some(after),
        "the last one sent is current"
    );
}

/// The canvas describes the same neighbours as the outline and links outputs to their inputs.
#[test]
fn canvas_ports_and_tiles_report_the_outline_connections() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let tree_update = ui.a11y_update();
    let filter = node_of(ui.app_mut(), &tile_id(4));
    let lowpass = node_of(ui.app_mut(), &tile_id(4).with("output").with("lowpass"));
    let multiply = node_of(ui.app_mut(), &tile_id(8).with("input").with("a"));
    let scope = node_of(ui.app_mut(), &tile_id(11).with("input").with("in"));
    let words = node(&tree_update, filter).description().unwrap();
    assert!(
        ui.app()
            .outline_rows()
            .iter()
            .any(|row| row.name == format!("SVF. {words}"))
    );
    let port = node(&tree_update, lowpass);
    assert_eq!(port.controls(), [multiply, scope]);
    assert!(port.description().unwrap().contains("To Multiply 8 A and Scope In"));
    assert!(node(&tree_update, multiply).controls().is_empty());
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
                .any(|(node, _)| ui.app().a11y_ui_id(*node).as_ref() == Some(&slider)),
            "build {build}: the slider's node has no UI ID"
        );
    }
}

/// A screen reader that starts before there is a window still gets its
/// tree: the read waits, with none in flight, and the first update with a
/// window starts it, so the reader is not left with no tree.
#[test]
fn a_reader_that_starts_before_the_window_gets_its_tree() {
    let mut app = crate::tests::app();
    let _ = app.send(Message::A11y(Event::Activated));
    assert!(app.a11y.waiting_window, "no window yet: the read waits");
    assert!(app.a11y.locating, "and it stays in flight, so later asks queue");
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.redraw();
    let _ = ui.deliver(Message::Tick);
    let _ = ui.redraw();
    assert!(
        !ui.take_sent_trees().is_empty(),
        "the tree was sent once the window was up"
    );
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
