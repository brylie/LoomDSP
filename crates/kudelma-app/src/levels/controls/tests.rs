//! Exposing and unexposing a whole crossing grid from the app, by the
//! inner inspector's row and the grid's menu, by keys alone, and the
//! takeover of a crossing exposed singly through Undo, Redo, save and load
//! (sub-patches.md, Exposing a whole crossing grid).

use super::exposed_text;
use crate::Message;
use crate::crossings::tests::{GRID, steps, value, with_matrix};
use crate::inspector::ids;
use crate::ui_test::Ui;
use kudelma_canvas::CanvasEvent;
use kudelma_core::param;
use kudelma_modules::route::MATRIX;
use kudelma_patch::{ExposedControl, ModulePath};
use kudelma_ui_core::{Key, Modifiers};

/// The names on the front panel's surface.
fn front(ui: &Ui) -> Vec<String> {
    let items = ui.app().session.hierarchy.surface_items(&ModulePath::root());
    items.iter().map(|item| item.name.clone()).collect()
}

/// The status line.
fn status(ui: &Ui) -> String {
    ui.app().alerts.status().to_string()
}

/// The Matrix on the canvas, selected, with its inspector laid out.
fn selected() -> (Ui, u32) {
    let (mut ui, matrix) = with_matrix();
    ui.resize(1400.0, 6000.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![matrix])));
    let _ = ui.redraw();
    ui.lay_out_panels();
    (ui, matrix)
}

/// The Expose pin of the inner inspector's Crossings row.
fn grid_pin(matrix: u32) -> kudelma_ui_core::UiId {
    ids::expose(&ids::grid_row(&ids::panel(matrix), "crossings"), false)
}

/// The inner inspector's Crossings row exposes the whole grid by keys, as
/// one item of 32 parts, and the same pin takes it off again, each in one
/// step, and the status line says so.
#[test]
fn the_crossings_row_exposes_and_unexposes_the_whole_grid_by_keys() {
    let (mut ui, matrix) = selected();
    let before = steps(&ui);
    crate::surface::app_tests::press(&mut ui, &grid_pin(matrix));
    let parts = front(&ui);
    assert_eq!(parts.len(), 32, "{parts:?}");
    assert!(parts.iter().all(|name| name.starts_with("Crossings ")), "{parts:?}");
    assert_eq!(status(&ui), "Crossings added to the panel");
    assert_eq!(steps(&ui), before + 1);
    ui.lay_out_panels();
    crate::surface::app_tests::press(&mut ui, &grid_pin(matrix));
    assert!(front(&ui).is_empty());
    assert_eq!(status(&ui), "Crossings removed from the panel");
    assert_eq!(steps(&ui), before + 2);
}

/// The grid's menu, opened by keys, has Expose Crossings first; Enter
/// exposes the whole grid, and the menu then has Unexpose Crossings.
#[test]
fn the_grids_menu_exposes_and_unexposes_the_whole_grid_by_keys() {
    let (mut ui, matrix) = with_matrix();
    let open = |ui: &mut Ui| {
        ui.send(Message::Canvas(CanvasEvent::TileMenu {
            module: matrix,
            widget: Some(GRID),
            at: kudelma_ui_core::Point::new(100.0, 100.0),
            area: kudelma_ui_core::Rect::new(
                kudelma_ui_core::Point::ORIGIN,
                kudelma_ui_core::Size::new(1200.0, 800.0),
            ),
            cell: None,
            point: None,
            by_key: true,
        }));
        let _ = ui.redraw();
    };
    open(&mut ui);
    assert_eq!(ui.a11y_tree().focused().name(), Some("Expose Crossings on front panel"));
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(front(&ui).len(), 32);
    assert_eq!(status(&ui), "Crossings added to the panel");
    open(&mut ui);
    assert_eq!(
        ui.a11y_tree().focused().name(),
        Some("Unexpose Crossings on front panel")
    );
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert!(front(&ui).is_empty());
}

/// A crossing exposed singly, then the whole grid: the grid takes it over
/// in one step, and the value that plays stays. Undo brings the single
/// back, Redo the grid, and the saved file has one grid entry, which opens
/// with the same value.
#[test]
fn a_takeover_goes_through_undo_redo_save_and_load() {
    let (mut ui, matrix) = selected();
    let key = param!(MATRIX, "in1_to_out2");
    ui.app_mut()
        .session
        .controller
        .set(kudelma_core::ModuleId(matrix), key, 0.25)
        .expect("the Matrix");
    let single = ids::expose(&ids::row(matrix, ids::Kind::Param, "in1_to_out2"), false);
    crate::surface::app_tests::press(&mut ui, &single);
    assert_eq!(front(&ui), ["In 1 to out 2"]);
    let before = steps(&ui);
    ui.lay_out_panels();
    crate::surface::app_tests::press(&mut ui, &grid_pin(matrix));
    assert_eq!(status(&ui), "Crossings added to the panel, with In 1 to out 2");
    assert_eq!(steps(&ui), before + 1, "one step");
    assert_eq!(front(&ui).len(), 32);
    assert_eq!(value(&ui, matrix, key), 0.25, "the value that plays stays");
    ui.send(Message::Undo);
    assert_eq!(front(&ui), ["In 1 to out 2"], "Undo brings the single back");
    ui.send(Message::Redo);
    assert_eq!(front(&ui).len(), 32, "Redo the grid");
    let saved = ui.app().current_patch().to_ron().expect("the patch saves");
    assert_eq!(saved.matches(r#"control: "crossings""#).count(), 1, "{saved}");
    assert!(!saved.contains(r#"param: "in1_to_out2""#), "{saved}");
    let ui = Ui::with_app(crate::surface::app_tests::app_of(&saved));
    assert_eq!(front(&ui).len(), 32);
    assert_eq!(value(&ui, matrix, key), 0.25);
}

/// The status line names the first crossing taken over and how many more,
/// and one dropped range or spread by name, several by number.
#[test]
fn the_status_line_says_what_was_taken_over_and_dropped() {
    let names = |names: &[&str]| names.iter().map(ToString::to_string).collect();
    let done = |taken: &[&str], ranges: &[&str]| ExposedControl {
        name: "Crossings".to_string(),
        taken: names(taken),
        ranges_dropped: names(ranges),
        spreads_dropped: Vec::new(),
    };
    let one = done(&["In 1 to out 2", "Mute 3", "Mute 4"], &["In 1 to out 2"]);
    assert_eq!(
        exposed_text(&one, Some("Voice")),
        "Crossings is exposed on Voice, with In 1 to out 2 and 2 more. In 1 to out 2's range was dropped"
    );
    let three = done(&["A", "B", "C"], &["A", "B", "C"]);
    assert_eq!(
        exposed_text(&three, Some("Voice")),
        "Crossings is exposed on Voice, with A and 2 more. 3 ranges were dropped"
    );
    assert_eq!(exposed_text(&done(&[], &[]), None), "Crossings added to the panel");
    let spread = ExposedControl {
        spreads_dropped: names(&["In 1 to out 2"]),
        ..done(&["In 1 to out 2"], &[])
    };
    assert_eq!(
        exposed_text(&spread, Some("Voice")),
        "Crossings is exposed on Voice, with In 1 to out 2. In 1 to out 2's spread was dropped"
    );
    let spreads = ExposedControl {
        spreads_dropped: names(&["A", "B", "C"]),
        ..done(&["A", "B", "C"], &["A"])
    };
    assert_eq!(
        exposed_text(&spreads, Some("Voice")),
        "Crossings is exposed on Voice, with A and 2 more. A's range was dropped. 3 spreads were dropped"
    );
}

/// On a stack, the tile's inspector has a spread slider for an ordinary
/// exposed parameter, and none for a part of a whole grid.
#[test]
fn a_grid_part_has_no_spread_slider() {
    let text = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Stack"),
    modules: [
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0))),
    ],
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"), mode: Stack, copies: 2,
            modules: [
                PatchModule(id: 3, kind: "core.route.matrix@1"),
                PatchModule(id: 4, kind: "core.filter.multimode@2"),
            ],
            exposed: [
                Exposed(name: "Routing", module: 3, control: "crossings"),
                Exposed(name: "Cutoff", module: 4, param: "cutoff"),
            ],
        ),
    },
)"#;
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(text));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let crate::inspector::Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("the Voice tile's inspector");
    };
    let names: Vec<&str> = rows.spread.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Cutoff"]);
}
