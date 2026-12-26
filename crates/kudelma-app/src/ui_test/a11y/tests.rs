//! Tests for the harness view of the accessibility tree: reading nodes by
//! name, scoping a name that repeats, and acting on a node as a screen
//! reader does.

use super::*;
use kudelma_core::ParamKey;
use kudelma_core::{ModuleId, param};
use kudelma_modules::filter;

/// The value of a parameter in the patch, by name.
fn param(ui: &Ui, module: u32, key: ParamKey) -> f32 {
    let node = ui.app().session.controller.graph().node(ModuleId(module)).unwrap();
    assert!(key.is_of(node.descriptor), "{key} is not on {}", node.descriptor.id);
    node.params[key.index()]
}

/// The ID of the cutoff control, which shares its label with an input port.
fn cutoff_id() -> UiId {
    crate::a11y::tree::tile_id(4).with("param").with("cutoff")
}

/// A knob reads by its name, inside the tile named above it, with its role
/// and number; the same knob is found by its UI ID.
#[test]
fn a_knob_reads_by_name_role_and_number() {
    let mut ui = Ui::open("subtractive.ron");
    let tree = ui.a11y_tree();
    let cutoff = tree.node_by_id(&cutoff_id());
    assert_eq!(cutoff.role(), Role::Slider);
    assert_eq!(cutoff.number(), Some(300.0));
    assert!(cutoff.offers(Action::Increment));
    assert_eq!(cutoff.name(), Some("Cutoff"));
    let id = cutoff.ui_id().expect("every node has a UI ID").clone();
    assert_eq!(tree.node_by_id(&id).name(), Some("Cutoff"));

    // Two Envelope tiles: one found by its UI ID scopes the name inside it.
    let second = tree.node_by_id(&crate::a11y::tree::tile_id(7));
    assert_eq!(second.name(), Some("Envelope 7, Modulation"));
    let attack = second.node("Attack").number().expect("a knob has a number");
    assert!((attack - 0.005).abs() < 1e-6, "the second envelope's Attack: {attack}");
    assert!(tree.names().iter().filter(|name| *name == "Attack").count() == 2);
}

/// A name that repeats panics, saying how many matched and where each is,
/// so the test can scope it.
#[test]
#[should_panic(expected = r#"2 shown nodes are named "Attack" inside "subtractive.ron - Kudelma""#)]
fn a_name_that_repeats_panics_and_lists_the_matches() {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.a11y_tree().node("Attack");
}

/// A name no shown node has panics, listing the names there are.
#[test]
#[should_panic(expected = r#"no shown node named "Wobble""#)]
fn a_missing_name_panics() {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui
        .a11y_tree()
        .path(&["Multimode Filter, Filters and effects", "Wobble"]);
}

/// Increment on a knob moves its parameter, and the tree reads the new
/// value, as a screen reader hears it after its request.
#[test]
fn increment_moves_a_knob_and_the_tree_follows() {
    let mut ui = Ui::open("subtractive.ron");
    let before = param(&ui, 4, param!(filter::SVF, "cutoff"));
    ui.a11y_action(&cutoff_id(), Action::Increment);
    let after = param(&ui, 4, param!(filter::SVF, "cutoff"));
    assert!(after > before, "{before} -> {after}");
    let tree = ui.a11y_tree();
    let cutoff = tree.node_by_id(&cutoff_id());
    let words = cutoff.description().unwrap();
    let shown: f64 = match words.strip_suffix(" kHz") {
        Some(khz) => khz.parse::<f64>().unwrap() * 1_000.0,
        None => words.strip_suffix(" Hz").unwrap().parse().unwrap(),
    };
    assert!(
        (cutoff.number().unwrap() - shown).abs() < 1e-6,
        "{words} against {:?}",
        cutoff.number()
    );
}

/// SetValue with a number sets a knob on its tile, and with text sets the
/// inspector's value field, once a Click on the tile has selected it.
#[test]
fn set_value_sets_a_knob_and_a_field() {
    let mut ui = Ui::open("subtractive.ron");
    ui.a11y_set_value(&cutoff_id(), 1000.0);
    assert_eq!(param(&ui, 4, param!(filter::SVF, "cutoff")), 1000.0);
    ui.a11y_action("Multimode Filter, Filters and effects", Action::Click);
    // The inspector's value box takes a typed value too.
    let row = crate::inspector::ids::row(4, crate::inspector::ids::Kind::Param, "cutoff");
    ui.a11y_set_value(&crate::inspector::ids::part(&row, "value"), "2000");
    assert_eq!(param(&ui, 4, param!(filter::SVF, "cutoff")), 2000.0);
}

/// Click on a toolbar button opens the module browser, which owns the
/// input: the tiles below it are hidden, so their names are not found.
#[test]
fn click_opens_the_browser_and_hides_the_tiles() {
    let mut ui = Ui::open("subtractive.ron");
    assert!(ui.a11y_tree().names().iter().any(|name| name == "Cutoff"));
    ui.a11y_action("Add module", Action::Click);
    let names = ui.a11y_tree().names();
    assert!(!names.iter().any(|name| name == "Cutoff"), "{names:?}");
    assert!(ui.app().ui_snapshot().browser.is_some(), "the browser is open");
}

/// A covered tile is found by its UI ID, but nothing inside it is: the
/// tile is the only node marked hidden, and its controls are hidden with it.
#[test]
fn nothing_inside_a_covered_tile_is_found() {
    let mut ui = Ui::open("subtractive.ron");
    ui.a11y_action("Add module", Action::Click);
    let tree = ui.a11y_tree();
    let tile = tree.node_by_id(&crate::a11y::tree::tile_id(4));
    assert_eq!(tile.name(), Some("Multimode Filter, Filters and effects"));
    assert!(tile.children().is_empty(), "the tile's knobs are covered too");
}

/// ShowContextMenu on a tile opens its menu in a fresh harness: the tree
/// the request was found in placed the canvas the menu is placed on.
#[test]
fn show_context_menu_opens_a_tiles_menu() {
    let mut ui = Ui::open("subtractive.ron");
    ui.a11y_action("Multimode Filter, Filters and effects", Action::ShowContextMenu);
    assert_eq!(ui.app().overlays.tile_menu().map(|(module, _)| module), Some(4));
}

/// A tile's accessible name ends with its family word, since the header's
/// icon is decorative and has no node: "Multimode Filter, Filters and effects"; a
/// sub-patch's says "Sub-patch" (visual-system.md, Family icons;
/// criterion 953).
#[test]
fn a_tiles_name_says_its_family() {
    let mut ui = Ui::open("subtractive.ron");
    let tree = ui.a11y_tree();
    let svf = tree.node_by_id(&crate::a11y::tree::tile_id(4));
    assert_eq!(svf.name(), Some("Multimode Filter, Filters and effects"));
    let saw = tree.node_by_id(&crate::a11y::tree::tile_id(3));
    assert_eq!(saw.name(), Some("Oscillator, Sources"));
    let mut nested = Ui::open("nested-subtractive.ron");
    let tree = nested.a11y_tree();
    let sub = tree.node_by_id(&crate::a11y::tree::tile_id(2));
    assert!(
        sub.name().is_some_and(|name| name.ends_with(", Sub-patch")),
        "{:?}",
        sub.name()
    );
}

/// A tile with no family is named by its title alone: an empty slot,
/// which holds no part, and a module this build does not know. Neither
/// shows an icon, so there is no family word to read (visual-system.md,
/// Family icons; the #944 plan's answer 2).
#[test]
fn a_tile_with_no_family_is_named_by_its_title() {
    let mut ui = Ui::open("subtractive.ron");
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
    let before: Vec<u32> = ui.app().session.scene.modules().iter().map(|tile| tile.id).collect();
    let role = kudelma_modules::registry()
        .role("core.role.effect")
        .expect("the Effect role");
    ui.app_mut().add_empty_slot(
        role,
        kudelma_canvas::BrowserPlacement::Pointer(kudelma_ui_core::Point::new(600.0, 400.0)),
    );
    let scene = &ui.app().session.scene;
    let slot = scene
        .modules()
        .iter()
        .find(|tile| !before.contains(&tile.id))
        .expect("the new slot's tile")
        .clone();
    let unknown = scene.module(missing.0).expect("the unknown module's tile").clone();
    let tree = ui.a11y_tree();
    for tile in [slot, unknown] {
        assert_eq!(tile.icon, None, "{}", tile.title);
        let node = tree.node_by_id(&crate::a11y::tree::tile_id(tile.id));
        assert_eq!(node.name(), Some(tile.title.as_str()), "named by its title alone");
    }
}
