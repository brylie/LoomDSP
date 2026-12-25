//! The widget of a grid on a missing module, set aside while the patch is
//! open, through the edits that copy or remove its sub-patch: a copy keeps
//! a widget of its own, and Dissolve drops it, until Undo brings it back
//! (panels.md, A crossing grid on a designed panel).

use super::app_tests::app_of;
use super::grid_tests::designed_grid;
use crate::App;
use kudelma_modules::route::MATRIX;
use kudelma_patch::{PanelKind, Patch};

/// [`designed_grid`] saved once with its Matrix there, so its panel has the
/// grid's widget, and then with the Matrix's kind one this build does not
/// have: the widget is held.
fn held_file() -> String {
    let app = app_of(&designed_grid());
    let saved = app.current_patch().to_ron().expect("the patch saves");
    saved.replace(&MATRIX.kind(), "acme.future.router@1")
}

/// Each sub-patch of the saved patch that exposes Routing, with where its
/// panel has Routing's grid widget, if it has one.
fn routing_widgets(app: &App) -> Vec<(String, Option<(i64, i64)>)> {
    let saved = Patch::from_ron(&app.current_patch().to_ron().expect("the patch saves")).expect("it reads");
    saved
        .subpatches
        .iter()
        .filter(|(_, sub)| sub.exposed.iter().any(|e| e.name == "Routing"))
        .map(|(key, sub)| {
            let widget = sub.panel.as_ref().and_then(|panel| {
                panel
                    .widgets
                    .iter()
                    .find(|w| w.bind == "Routing" && w.kind == PanelKind::Crossings)
            });
            (key.clone(), widget.map(|w| w.at))
        })
        .collect()
}

/// The held file has its grid's widget, at one place, as the tests start.
fn written_place() -> (i64, i64) {
    let app = app_of(&held_file());
    let widgets = routing_widgets(&app);
    assert_eq!(widgets.len(), 1, "{widgets:?}");
    widgets[0].1.expect("the held widget is written back")
}

/// A copy of a sub-patch whose grid is held keeps the grid's widget too,
/// at the same place: the copy is written with it, and the pasted
/// definition sets it aside under its own key.
#[test]
fn a_copied_sub_patch_keeps_its_held_grids_widget() {
    let place = written_place();
    let mut app = app_of(&held_file());
    app.session.selection = std::collections::BTreeSet::from([1]);
    let text = app.copy().expect("the tile copies");
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    app.paste(
        kudelma_ui_core::Point::new(600.0, 0.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    let widgets = routing_widgets(&app);
    assert!(!widgets.is_empty(), "the tiles still expose Routing");
    for (key, at) in &widgets {
        assert_eq!(*at, Some(place), "{key}: {widgets:?}");
    }
}

/// Dissolve takes the held widget away with its sub-patch, and Undo brings
/// the widget back at its place: a held widget is kept by its definition
/// for as long as an Undo can bring that definition back.
#[test]
fn dissolve_drops_a_held_grids_widget_and_undo_brings_it_back() {
    let place = written_place();
    let mut app = app_of(&held_file());
    let _ = app.send(crate::Message::DissolveSubPatch(1));
    assert_eq!(routing_widgets(&app), Vec::new(), "no sub-patch exposes Routing");
    let saved = app.current_patch().to_ron().expect("the patch saves");
    assert!(!saved.contains("Crossings"), "no grid widget is written: {saved}");
    let _ = app.send(crate::Message::Undo);
    let widgets = routing_widgets(&app);
    assert_eq!(widgets.len(), 1, "{widgets:?}");
    assert_eq!(widgets[0].1, Some(place), "{widgets:?}");
}
