//! Tests for a step grid's attribute picker: one choice per grid, kept as
//! view state, and written into the panel values for the canvas
//! (panel-widgets.md, Step grid, Step attributes, and App list).

use super::*;
use kudelma_canvas::{GridAttribute, WidgetViewKind};
use kudelma_core::{EngineConfig, ModuleId};
use kudelma_modules::test_modules;
use kudelma_modules::test_modules::SEQUENCE;

/// A controller with one `test.sequence`, and its module ID.
fn sequence() -> (Controller, ModuleId) {
    let parts = kudelma_core::create_engine(crate::registry(true), EngineConfig::with_sample_rate(48_000.0));
    let mut controller = parts.controller;
    let module = controller.add_module(&test_modules::SEQUENCE).unwrap();
    controller.commit().unwrap();
    (controller, module)
}

/// The widget index of `test.sequence`'s widget that `pick` finds.
fn index(pick: impl Fn(&kudelma_core::Widget) -> bool) -> usize {
    SEQUENCE.panel.widgets.iter().position(pick).expect("the widget")
}

/// The picker offers the four attributes in order, and a double-click
/// resets it to Value. Its caption is "Show", and its hover text says the
/// choice changes what each cell shows and edits, and that Value is the
/// normal view.
#[test]
fn the_picker_is_an_app_list_of_the_attributes() {
    let WidgetViewKind::Select { options, app, .. } = picker_view() else {
        panic!("a select list");
    };
    assert_eq!(options, ["Value", "Chance", "Repeat", "Accent"]);
    assert_eq!(app.map(|app| app.reset), Some(Some(GridAttribute::Value.index())));
    let (caption, hover) = picker_words();
    assert_eq!(caption, SHOW);
    assert_eq!(hover.description, SHOW_HOW);
    assert!(SHOW_HOW.contains("what each cell shows and edits"), "{SHOW_HOW}");
    assert!(SHOW_HOW.contains("Value is the normal view"), "{SHOW_HOW}");
}

/// Each grid keeps a choice of its own, Value until picked, and a pick of
/// the same choice changes nothing.
#[test]
fn each_grid_keeps_its_own_choice() {
    let mut widgets = DataWidgets::default();
    assert_eq!(widgets.shown(1, 1), GridAttribute::Value);
    assert!(widgets.show(1, 1, GridAttribute::Chance));
    assert!(!widgets.show(1, 1, GridAttribute::Chance), "no change");
    assert_eq!(widgets.shown(1, 1), GridAttribute::Chance);
    assert_eq!(widgets.shown(1, 2), GridAttribute::Value, "another grid");
    assert_eq!(widgets.shown(2, 1), GridAttribute::Value, "another tile");
    assert!(widgets.show(1, 1, GridAttribute::Value));
    assert!(widgets.shows.is_empty(), "Value is kept as no entry");
}

/// The picker's value is its grid's choice: its place in the list and its
/// name, under the picker's own widget index.
#[test]
fn the_panel_values_show_the_choice() {
    let (controller, module) = sequence();
    let hierarchy = Hierarchy::default();
    let picker = index(|w| w.shows_grid() == Some("pattern"));
    let grid = index(|w| w.data_slot() == Some("pattern"));
    let mut widgets = DataWidgets::new(&controller, &hierarchy);
    let mut values = PanelValues::default();
    widgets.fill_pickers(&mut values, &controller, &hierarchy);
    let shown = values.get(module.0, picker).expect("a value");
    assert_eq!((shown.position, shown.text.as_str()), (0.0, "Value"));
    widgets.show(module.0, grid, GridAttribute::Repeat);
    widgets.fill_pickers(&mut values, &controller, &hierarchy);
    let shown = values.get(module.0, picker).expect("a value");
    assert_eq!((shown.position, shown.text.as_str()), (2.0, "Repeat"));
}
