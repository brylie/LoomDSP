//! The Expose and Unexpose items of a widget's canvas menu (panels.md,
//! Canvas context menu).

use crate::surface::app_tests::app_of;
use crate::{App, Message};
use loom_canvas::CanvasEvent;
use loom_core::{ModuleId, WidgetKind};
use loom_patch::ModulePath;
use loom_ui_core::{Point, Rect, Size};

/// A Voice sub-patch with a Random (a range widget and knobs), an
/// envelope (a light), and an EQ (a face), and nothing exposed.
const VOICE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Menus"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "loom.rand.random@1", position: Some((0.0, 0.0))),
                PatchModule(id: 2, kind: "loom.env.envelope@1", position: Some((300.0, 0.0))),
                PatchModule(id: 3, kind: "loom.eq.eq@1", position: Some((600.0, 0.0))),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "loom.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0))),
    ],
)"#;

/// The Voice tile's flat id: its top-level id.
const VOICE_TILE: u32 = 1;

/// The flat id of the one module of type `kind`.
fn module_of(app: &App, kind: &str) -> u32 {
    let graph = app.session.controller.graph();
    let found = graph.nodes().find(|(_, node)| node.descriptor.id == kind);
    found.expect("the module is there").0.0
}

/// The index of the first widget on `module`'s panel that `test` picks.
fn widget_of(app: &App, module: u32, test: impl Fn(&WidgetKind) -> bool) -> usize {
    let node = app.session.controller.graph().node(ModuleId(module)).unwrap();
    let widgets = node.descriptor.panel.widgets;
    widgets.iter().position(|w| test(&w.kind)).expect("the widget is there")
}

/// Opens the menu of tile `module`, for `widget`, as the menu key does.
fn open_menu(app: &mut App, module: u32, widget: Option<usize>) {
    let area = Rect::new(Point::ORIGIN, Size::new(1200.0, 800.0));
    let _ = app.send(Message::Canvas(CanvasEvent::TileMenu {
        module,
        widget,
        at: Point::new(100.0, 100.0),
        area,
        by_key: true,
    }));
}

/// The open menu's items: what each says, whether it can act, and whether
/// a line parts it from the items before.
fn items(app: &App) -> Vec<(String, bool, bool)> {
    let menu = app.menu_model().expect("a menu is open");
    let items = menu.items.into_iter();
    items
        .map(|item| (item.label, item.message.is_some(), item.parted))
        .collect()
}

/// Picks the item that says `label` from the open menu.
fn pick(app: &mut App, label: &str) {
    let menu = app.menu_model().expect("a menu is open");
    let item = menu.items.into_iter().find(|item| item.label == label);
    let message = item.and_then(|item| item.message).expect("an item that acts");
    let _ = app.send(message);
}

/// The names on Voice's surface, in order.
fn exposed(app: &App) -> Vec<String> {
    let voice = app.session.hierarchy.definition_at(&ModulePath::top(VOICE_TILE));
    voice.unwrap().exposed.iter().map(|e| e.name.clone()).collect()
}

/// A range widget's menu starts with one Expose for both its values, then a
/// line, then the tile's items. Picking it exposes both in one undo step,
/// and then the item takes both off.
#[test]
fn a_range_widget_exposes_both_values_in_one_step() {
    let mut app = app_of(VOICE);
    let random = module_of(&app, "loom.rand.random");
    let range = widget_of(&app, random, |kind| matches!(kind, WidgetKind::Range { .. }));
    open_menu(&mut app, random, Some(range));
    let shown = items(&app);
    assert_eq!(shown[0], ("Expose on Voice".to_string(), true, false));
    assert!(shown[1].2, "a line before the tile's items: {shown:?}");
    pick(&mut app, "Expose on Voice");
    assert_eq!(exposed(&app), ["Low", "High"]);
    assert_eq!(app.alerts.status(), "Low and High are exposed on Voice");
    let _ = app.send(Message::Undo);
    assert!(exposed(&app).is_empty(), "one step takes both back");
    let _ = app.send(Message::Redo);
    open_menu(&mut app, random, Some(range));
    assert_eq!(items(&app)[0].0, "Unexpose on Voice");
    pick(&mut app, "Unexpose on Voice");
    assert!(exposed(&app).is_empty());
    assert_eq!(app.alerts.status(), "Low and High are no longer exposed");
}

/// Where one value of a range widget is exposed, the menu has an item for
/// each half, which names it: Expose for the other, Unexpose for the one
/// that is there, each one step.
#[test]
fn a_range_widget_with_one_value_exposed_has_an_item_for_each_half() {
    let mut app = app_of(VOICE);
    let random = module_of(&app, "loom.rand.random");
    let range = widget_of(&app, random, |kind| matches!(kind, WidgetKind::Range { .. }));
    let low = app.session.controller.graph().node(ModuleId(random)).unwrap();
    let low = low.descriptor.param_index("low").unwrap();
    let _ = app.send(Message::Inspector(crate::inspector::Message::Expose {
        module: random,
        index: low,
    }));
    assert_eq!(exposed(&app), ["Low"]);
    open_menu(&mut app, random, Some(range));
    let shown = items(&app);
    let labels: Vec<&str> = shown.iter().take(3).map(|(label, ..)| label.as_str()).collect();
    assert_eq!(labels[..2], ["Expose High on Voice", "Unexpose Low on Voice"]);
    assert!(shown[2].2, "a line before the tile's items");
    pick(&mut app, "Expose High on Voice");
    assert_eq!(exposed(&app), ["Low", "High"]);
    let _ = app.send(Message::Undo);
    assert_eq!(exposed(&app), ["Low"], "one step");
    open_menu(&mut app, random, Some(range));
    pick(&mut app, "Unexpose Low on Voice");
    assert!(exposed(&app).is_empty());
}

/// A display's menu exposes it too, as its Expose button in the inspector
/// does.
#[test]
fn a_light_can_be_exposed_from_its_menu() {
    let mut app = app_of(VOICE);
    let envelope = module_of(&app, "loom.env.envelope");
    let light = widget_of(&app, envelope, |kind| *kind == WidgetKind::Light);
    open_menu(&mut app, envelope, Some(light));
    assert_eq!(items(&app)[0].0, "Expose on Voice");
    pick(&mut app, "Expose on Voice");
    assert_eq!(exposed(&app).len(), 1, "the light is on the surface");
}

/// A control on a sub-patch tile's surface has Expose for the surface
/// further out, then Unexpose for its own.
#[test]
fn a_surface_control_has_expose_further_out_and_unexpose_on_its_own_surface() {
    let mut app = app_of(VOICE);
    let random = module_of(&app, "loom.rand.random");
    let step = app.session.controller.graph().node(ModuleId(random)).unwrap();
    let step = step.descriptor.param_index("step").unwrap();
    let _ = app.send(Message::Inspector(crate::inspector::Message::Expose {
        module: random,
        index: step,
    }));
    let hierarchy = &app.session.hierarchy;
    let widget = crate::surface::widget_named(hierarchy, ModuleId(VOICE_TILE), "Step").unwrap();
    open_menu(&mut app, VOICE_TILE, Some(widget.0));
    let shown = items(&app);
    let labels: Vec<&str> = shown.iter().take(2).map(|(label, ..)| label.as_str()).collect();
    assert_eq!(labels, ["Expose on front panel", "Unexpose on Voice"]);
    pick(&mut app, "Unexpose on Voice");
    assert!(exposed(&app).is_empty());
}

/// A display inside a slot cannot be exposed yet: its item is there,
/// dimmed, with the inspector button's reason, and it does nothing.
#[test]
fn a_display_in_a_slot_is_dimmed_with_its_reason() {
    let mut app = app_of(VOICE);
    app.show_level(&ModulePath::top(VOICE_TILE));
    let envelope = module_of(&app, "loom.env.envelope");
    let light = widget_of(&app, envelope, |kind| *kind == WidgetKind::Light);
    let _ = app.send(Message::MakeSlot {
        module: envelope,
        role: "loom.role.envelope".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(ModuleId(envelope)).unwrap().0;
    open_menu(&mut app, slot, Some(light));
    let menu = app.menu_model().unwrap();
    let first = &menu.items[0];
    assert_eq!(first.label, "Expose on Voice");
    assert!(first.message.is_none(), "dimmed");
    assert_eq!(
        first.description.as_deref(),
        Some(loom_patch::hierarchy::DISPLAY_IN_SLOT)
    );
}

/// A face and the tile itself have no Expose item, and no line: the menu
/// is the tile's alone.
#[test]
fn a_face_or_the_tile_has_no_expose_item() {
    let mut app = app_of(VOICE);
    let eq = module_of(&app, "loom.eq.eq");
    open_menu(&mut app, eq, None);
    let alone = items(&app);
    assert!(alone.iter().all(|(label, ..)| !label.contains("xpose")), "{alone:?}");
    assert!(alone.iter().all(|(.., parted)| !parted));
    let face = widget_of(&app, eq, |kind| matches!(kind, WidgetKind::Face { .. }));
    open_menu(&mut app, eq, Some(face));
    assert_eq!(items(&app), alone);
}

/// At the top level the item puts a control on the front panel, and a
/// screen reader's ShowContextMenu on the control opens the same menu.
#[test]
fn a_top_level_control_goes_on_the_front_panel_and_a_reader_opens_its_menu() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let svf = 4;
    let ids = ui.app().a11y_widget_ids(&ui.app().ui_snapshot());
    let cutoff = ui.app().session.controller.graph().node(ModuleId(svf)).unwrap();
    let d = cutoff.descriptor;
    let knob = d.panel.widgets.iter().position(|w| w.bind() == "cutoff").unwrap();
    let node = ids.get(svf, knob).unwrap().clone();
    ui.a11y_action(&node, accesskit::Action::ShowContextMenu);
    assert_eq!(ui.app().overlays.tile_menu().map(|(module, _)| module), Some(svf));
    assert_eq!(ui.app().overlays.tile_menu_widget(), Some(knob));
    assert_eq!(items(ui.app())[0].0, "Expose on front panel");
    pick(ui.app_mut(), "Expose on front panel");
    let front = ui.app().session.hierarchy.surface_items(&ModulePath::root());
    assert_eq!(front.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Cutoff"]);
}
