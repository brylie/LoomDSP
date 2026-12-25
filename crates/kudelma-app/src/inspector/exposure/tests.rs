//! The Expose and Unexpose items of a widget's canvas menu (panels.md,
//! Canvas context menu).

use crate::surface::app_tests::app_of;
use crate::{App, Message};
use kudelma_canvas::CanvasEvent;
use kudelma_core::{ModuleId, WidgetKind, param};
use kudelma_modules::{env, eq, rand};
use kudelma_patch::ModulePath;
use kudelma_ui_core::{Point, Rect, Size};

/// A Voice sub-patch with a Random (a range widget and knobs), an
/// envelope (a face that stands for its Level light), and an EQ (a face),
/// and nothing exposed.
const VOICE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Menus"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.mod.random@1", position: Some((0.0, 0.0))),
                PatchModule(id: 2, kind: "core.mod.envelope@1", position: Some((300.0, 0.0))),
                PatchModule(id: 3, kind: "core.filter.eq@1", position: Some((600.0, 0.0))),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0))),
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
        cell: None,
        point: None,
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
    let random = module_of(&app, rand::RANDOM.id);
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
    assert_eq!(exposed(&app), ["Low", "High"], "one step puts both back");
    open_menu(&mut app, random, Some(range));
    assert_eq!(items(&app)[0].0, "Unexpose on Voice");
    pick(&mut app, "Unexpose on Voice");
    assert!(exposed(&app).is_empty());
    assert_eq!(app.alerts.status(), "Low and High are no longer exposed on Voice");
    let _ = app.send(Message::Undo);
    assert_eq!(exposed(&app), ["Low", "High"], "both come back, in order");
    let _ = app.send(Message::Redo);
    assert!(exposed(&app).is_empty(), "and go again in one step");
}

/// Where one value of a range widget is exposed, the menu has an item for
/// each half, which names it: Expose for the other, Unexpose for the one
/// that is there, each one step.
#[test]
fn a_range_widget_with_one_value_exposed_has_an_item_for_each_half() {
    let mut app = app_of(VOICE);
    let random = module_of(&app, rand::RANDOM.id);
    let range = widget_of(&app, random, |kind| matches!(kind, WidgetKind::Range { .. }));
    let low = param!(rand::RANDOM, "low").index();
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
/// does: the Envelope's face stands for its Level display, so its menu
/// exposes the level (module-faces.md, The contour form, The level).
#[test]
fn a_light_can_be_exposed_from_its_menu() {
    let mut app = app_of(VOICE);
    let envelope = module_of(&app, env::ENVELOPE.id);
    let light = widget_of(&app, envelope, |kind| matches!(kind, WidgetKind::Face { .. }));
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
    let random = module_of(&app, rand::RANDOM.id);
    let step = param!(rand::RANDOM, "walk_size").index();
    let _ = app.send(Message::Inspector(crate::inspector::Message::Expose {
        module: random,
        index: step,
    }));
    let hierarchy = &app.session.hierarchy;
    let widget = crate::surface::widget_named(hierarchy, ModuleId(VOICE_TILE), "Walk size").unwrap();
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
    let envelope = module_of(&app, env::ENVELOPE.id);
    let light = widget_of(&app, envelope, |kind| matches!(kind, WidgetKind::Face { .. }));
    let _ = app.send(Message::MakeSlot {
        module: envelope,
        role: "core.role.envelope".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(ModuleId(envelope)).unwrap().0;
    open_menu(&mut app, slot, Some(light));
    let menu = app.menu_model().unwrap();
    let first = &menu.items[0];
    assert_eq!(first.label, "Expose on Voice");
    assert!(first.message.is_none(), "dimmed");
    assert_eq!(
        first.description.as_deref(),
        Some(kudelma_patch::hierarchy::DISPLAY_IN_SLOT)
    );
}

/// A face and the tile itself have no Expose item, and no line: the menu
/// is the tile's alone.
#[test]
fn a_face_or_the_tile_has_no_expose_item() {
    let mut app = app_of(VOICE);
    let eq = module_of(&app, eq::EQ.id);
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

/// A dimmed item's reason wraps inside the menu: none of it runs past the
/// edge of its row.
#[test]
fn a_dimmed_items_reason_stays_inside_the_menu() {
    let mut app = app_of(VOICE);
    app.show_level(&ModulePath::top(VOICE_TILE));
    let envelope = module_of(&app, env::ENVELOPE.id);
    let light = widget_of(&app, envelope, |kind| matches!(kind, WidgetKind::Face { .. }));
    let _ = app.send(Message::MakeSlot {
        module: envelope,
        role: "core.role.envelope".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(ModuleId(envelope)).unwrap().0;
    let mut ui = crate::ui_test::Ui::with_app(app);
    open_menu(ui.app_mut(), slot, Some(light));
    let item = crate::menus::tile_id(slot).with("expose").with("enclosing");
    let row = ui.box_of(&item);
    let texts = ui.inked_texts(kudelma_ui::Layer::Overlays);
    let reason = kudelma_patch::hierarchy::DISPLAY_IN_SLOT;
    let (_, at) = texts.iter().find(|(text, _)| text == reason).expect("the reason shows");
    assert!(
        at.x + at.width <= row.x + row.width,
        "the reason {at:?} runs past its row {row:?}"
    );
}

/// Gives the keyboard focus to `module`'s widget `widget` on the canvas, as
/// a screen reader's Focus does, and returns the control's node.
fn focus_control(ui: &mut crate::ui_test::Ui, module: u32, widget: usize) -> kudelma_ui_core::UiId {
    let ids = ui.app().a11y_widget_ids(&ui.app().ui_snapshot());
    let node = ids.get(module, widget).expect("the control has a node").clone();
    ui.a11y_action(&node, accesskit::Action::Focus);
    assert_eq!(
        ui.a11y_tree().focused().ui_id(),
        Some(&node),
        "the control has the focus"
    );
    node
}

/// The index of Multimode Filter 4's Cutoff knob in subtractive.ron.
fn cutoff_knob(ui: &crate::ui_test::Ui) -> usize {
    let node = ui.app().session.controller.graph().node(ModuleId(4)).unwrap();
    node.descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.bind() == "cutoff")
        .unwrap()
}

/// Escape closes a control's menu, and the focus goes back to the control
/// it was opened from.
#[test]
fn escape_closes_the_menu_and_the_focus_returns_to_the_control() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let knob = cutoff_knob(&ui);
    let control = focus_control(&mut ui, 4, knob);
    let _ = ui.tap(Key::ContextMenu, Modifiers::NONE);
    assert_eq!(ui.a11y_tree().focused().name(), Some("Expose on front panel"));
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    assert!(ui.app().menu_model().is_none(), "the menu closed");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&control));
}

/// An expose picked by keys leaves the focus on the control, and what it
/// did is spoken once.
#[test]
fn an_expose_by_the_menu_key_keeps_the_focus_and_is_spoken_once() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let knob = cutoff_knob(&ui);
    let control = focus_control(&mut ui, 4, knob);
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    let _ = ui.tap(Key::ContextMenu, Modifiers::NONE);
    let _ = listener.hears(&mut ui);
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(listener.hears(&mut ui), ["Cutoff added to the panel"]);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&control));
}

/// Unexpose on a sub-patch tile's own surface takes away the control that
/// has the focus, so the focus goes to the tile (panels.md, Canvas context
/// menu).
#[test]
fn unexposing_the_focused_control_from_its_tile_leaves_the_focus_on_the_tile() {
    use kudelma_ui_core::{Key, Modifiers};
    let patch = VOICE.replace(
        "            ],\n        ),\n    },",
        "            ],\n            exposed: [Exposed(name: \"Walk size\", module: 1, param: \"walk_size\")],\n        ),\n    },",
    );
    let mut ui = crate::ui_test::Ui::with_app(app_of(&patch));
    let step = crate::surface::widget_named(&ui.app().session.hierarchy, ModuleId(VOICE_TILE), "Walk size");
    let _ = focus_control(&mut ui, VOICE_TILE, step.expect("Voice shows Walk size").0);
    let _ = ui.tap(Key::ContextMenu, Modifiers::NONE);
    let _ = ui.tap(Key::Down, Modifiers::NONE);
    assert_eq!(ui.a11y_tree().focused().name(), Some("Unexpose on Voice"));
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert!(exposed(ui.app()).is_empty(), "Walk size is off the tile");
    let tile = crate::a11y::tree::tile_id(VOICE_TILE);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&tile), "the tile has the focus");
    assert_eq!(ui.app().a11y.focus(), None, "no control keeps the focus");
    assert_eq!(ui.canvas_focused_control(), None, "nor does the canvas");
}

/// Unexpose on the tile's own surface, from the menu of another control
/// of the tile, leaves the focus where it is: on the control after it,
/// which is still on the tile (panels.md, Canvas context menu).
#[test]
fn unexposing_another_control_of_the_tile_keeps_the_focus() {
    let patch = VOICE.replace(
        "            ],\n        ),\n    },",
        "            ],\n            exposed: [\n                Exposed(name: \"Walk size\", module: 1, param: \"walk_size\"),\n                Exposed(name: \"Glide\", module: 1, param: \"glide\"),\n            ],\n        ),\n    },",
    );
    let mut ui = crate::ui_test::Ui::with_app(app_of(&patch));
    let hierarchy = &ui.app().session.hierarchy;
    let step =
        crate::surface::widget_named(hierarchy, ModuleId(VOICE_TILE), "Walk size").expect("Voice shows Walk size");
    let glide = crate::surface::widget_named(hierarchy, ModuleId(VOICE_TILE), "Glide").expect("Voice shows Glide");
    assert!(step.0 < glide.0, "Walk size comes before Glide");
    let _ = focus_control(&mut ui, VOICE_TILE, glide.0);
    open_menu(ui.app_mut(), VOICE_TILE, Some(step.0));
    pick(ui.app_mut(), "Unexpose on Voice");
    let _ = ui.redraw();
    assert_eq!(exposed(ui.app()), ["Glide"], "Walk size is off the tile");
    let glide = crate::surface::widget_named(&ui.app().session.hierarchy, ModuleId(VOICE_TILE), "Glide");
    let glide = glide.expect("Voice still shows Glide").0;
    assert_eq!(
        ui.app().a11y.focus(),
        Some((VOICE_TILE, glide)),
        "Glide keeps the focus"
    );
    let ids = ui.app().a11y_widget_ids(&ui.app().ui_snapshot());
    let node = ids.get(VOICE_TILE, glide).expect("Glide has a node").clone();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&node));
}

/// A Voice sub-patch inside a sub-patch also named Voice. The inner one
/// exposes its filter's Cutoff, so the outer level shows a Voice tile with
/// a Cutoff knob.
const NESTED: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Nested"),
    subpatches: {
        "inner": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}, position: Some((0.0, 0.0)))],
            exposed: [Exposed(name: "Cutoff", module: 1, param: "cutoff")],
        ),
        "outer": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("inner"), position: Some((0.0, 0.0)))],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("outer"), position: Some((0.0, 0.0))),
    ],
)"#;

/// Where the tile's surface and the one around it have one name, the menu
/// tells them apart with "(outer)" and "(this tile)", and each item acts on
/// its own surface.
#[test]
fn this_tile_and_outer_each_act_on_their_own_surface() {
    let mut app = app_of(NESTED);
    app.show_level(&ModulePath::top(1));
    let hierarchy = &app.session.hierarchy;
    let inner = crate::surface::instances(hierarchy)
        .into_iter()
        .find(|tile| hierarchy.exposed_items(*tile).next().is_some())
        .expect("the inner Voice tile");
    let cutoff = crate::surface::widget_named(hierarchy, inner, "Cutoff").unwrap().0;
    let (outer, inner_level) = (ModulePath::top(1), ModulePath::top(1).child(1));
    let names = |app: &App, path: &ModulePath| -> Vec<String> {
        let definition = app.session.hierarchy.definition_at(path).unwrap();
        definition.exposed.iter().map(|e| e.name.clone()).collect()
    };
    open_menu(&mut app, inner.0, Some(cutoff));
    let shown = items(&app);
    let labels: Vec<&str> = shown.iter().take(2).map(|(label, ..)| label.as_str()).collect();
    assert_eq!(labels, ["Expose on Voice (outer)", "Unexpose on Voice (this tile)"]);
    pick(&mut app, "Expose on Voice (outer)");
    assert_eq!(names(&app, &outer), ["Cutoff"], "on the outer Voice");
    assert_eq!(names(&app, &inner_level), ["Cutoff"], "the inner Voice keeps it");
    let _ = app.send(Message::Undo);
    open_menu(&mut app, inner.0, Some(cutoff));
    pick(&mut app, "Unexpose on Voice (this tile)");
    assert!(names(&app, &inner_level).is_empty(), "off the inner Voice");
    assert!(names(&app, &outer).is_empty(), "the outer Voice has nothing");
}

/// A sub-patch a patch file gave no name is "this sub-patch" on the item,
/// so the item never ends in "on" with nothing after it.
#[test]
fn a_sub_patch_with_no_name_is_this_sub_patch() {
    let mut app = app_of(&VOICE.replace("Metadata(name: \"Voice\")", "Metadata(name: \"\")"));
    let random = module_of(&app, rand::RANDOM.id);
    let range = widget_of(&app, random, |kind| matches!(kind, WidgetKind::Range { .. }));
    open_menu(&mut app, random, Some(range));
    assert_eq!(items(&app)[0].0, "Expose on this sub-patch");
    pick(&mut app, "Expose on this sub-patch");
    assert_eq!(app.alerts.status(), "Low and High are exposed on this sub-patch");
}
