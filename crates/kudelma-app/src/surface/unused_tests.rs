//! A control on a designed sub-patch panel that the inner mode does not
//! use is dimmed, says why, and still takes edits (panels.md, Designed
//! panels, A control the mode does not use).

use crate::ui_test::Ui;
use accesskit::Action;

/// The path to a control on the Scale melody tile in `scale-melody.ron`.
fn on_tile(label: &'static str) -> [&'static str; 2] {
    ["Scale melody, Sub-patch", label]
}

/// The Walk control's accessible description.
fn walk(ui: &mut Ui) -> String {
    let tree = ui.a11y_tree();
    tree.path(&on_tile("Walk"))
        .description()
        .unwrap_or_default()
        .to_string()
}

/// The `unused` reason the snapshot gives Walk, which is what draws it
/// under the veil.
fn walk_unused(ui: &Ui) -> Option<String> {
    let json = ui.snapshot_json();
    let modules = json["tiles"].as_array().expect("tiles");
    let tile = modules.iter().find(|m| m["id"] == 1).expect("the tile");
    let widgets = tile["widgets"].as_array().expect("widgets");
    let walk = widgets.iter().find(|w| w["label"] == "Walk").expect("Walk");
    walk["unused"].as_str().map(str::to_string)
}

/// In Jump, Scale melody's Walk is unused: it is drawn dimmed, says "Not
/// used in Jump", and an Increment still changes it, so it can be set
/// ahead of time. Once Move is Walk, it is in use again.
#[test]
fn an_unused_control_says_why_and_still_takes_edits() {
    let mut ui = Ui::open("scale-melody.ron");
    let before = walk(&mut ui);
    assert!(before.ends_with("Not used in Jump"), "{before}");
    assert_eq!(walk_unused(&ui).as_deref(), Some("Not used in Jump"), "drawn dimmed");
    ui.a11y_action(&on_tile("Walk")[..], Action::Increment);
    let after = walk(&mut ui);
    assert_ne!(after, before, "it took the edit");
    assert!(after.ends_with("Not used in Jump"), "{after}");
    ui.a11y_action(&on_tile("Move: Jump")[..], Action::Click);
    let walking = walk(&mut ui);
    assert!(!walking.contains("Not used"), "{walking}");
    assert_eq!(walk_unused(&ui), None, "no longer dimmed");
}
