//! Tests for Expose by drag from the inspector: a plain drag of a row's
//! label onto the Panel pane (panels.md, Expose by drag, From the
//! inspector).

use super::*;
use crate::inspector::{Inspector, ids};
use crate::pane::edit::expose::{CANCELLED, NOT_ADDED, OPEN_THE_PANEL, ROW_TIP};
use crate::ui_test::announced::Listener;
use kudelma_core::ModuleId;
use kudelma_patch::ModulePath;
use kudelma_patch::arrange::PanelPart;
use kudelma_ui_core::Cursor;

/// The Multimode Filter tile: its Cutoff and Resonance are exposed.
const SVF: u32 = 2;
/// The button tile: its On is exposed, and its Mode and Hold have no
/// widget on its tile.
const BUTTON: u32 = 3;

/// Selects tile `module`, so the inspector shows its rows.
fn select(ui: &mut Ui, module: u32) {
    ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
    let _ = ui.redraw();
    ui.lay_out_panels();
}

/// The UI ID of the label of parameter `name`'s row on tile `module`.
fn param_label(module: u32, name: &str) -> UiId {
    ids::part(&ids::row(module, ids::Kind::Param, name), ids::LABEL)
}

/// The first parameter of tile `module` that the inspector can expose and
/// that has no widget on its tile: its name in the descriptor and its
/// label.
fn free_param(ui: &Ui, module: u32) -> (&'static str, &'static str) {
    let graph = ui.app().session.controller.graph();
    let d = graph.node(ModuleId(module)).expect("the module").descriptor;
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's rows")
    };
    let exposable = |name: &str| {
        (rows.params.iter()).any(|p| {
            p.ui == ids::row(module, ids::Kind::Param, name)
                && p.exposure.as_ref().is_some_and(|e| e.name.is_none() && e.off.is_none())
        })
    };
    (d.params.iter())
        .find(|spec| !d.panel.widgets.iter().any(|w| w.binds(spec.name)) && exposable(spec.name))
        .map(|spec| (spec.name, spec.label))
        .expect("a parameter with no widget")
}

/// The middle of the part `id` in the window.
fn centre(ui: &mut Ui, id: &UiId) -> Point {
    ui.lay_out_panels();
    let at = ui.runtime().bounds(id).unwrap_or_else(|| panic!("no part {id}"));
    Point::new(at.x + at.width / 2.0, at.y + at.height / 2.0)
}

/// The window point of the front panel's cell `cell`, in grid units.
fn in_pane(ui: &mut Ui, cell: (f32, f32)) -> Point {
    let origin = (ui.app().session.pane.scene.modules().first())
        .expect("the panel's tile")
        .panel_origin();
    let view = ui.pane().expect("the pane is open");
    let world = Point::new(
        origin.x + cell.0 * kudelma_canvas::GRID,
        origin.y + cell.1 * kudelma_canvas::GRID,
    );
    let at = view.camera.to_screen(world);
    Point::new(view.bounds.x + at.x, view.bounds.y + at.y)
}

/// Where the item `name` is on the front panel, or `None`.
fn on_panel(ui: &Ui, name: &str) -> Option<(i64, i64, i64, i64)> {
    let session = &ui.app().session;
    let arranging = session
        .hierarchy
        .arranging(session.controller.graph(), &ModulePath::root())?;
    let part = PanelPart::Widget(name.to_string());
    let area = arranging.panel().area_of(&part, arranging.items())?;
    Some((area.x, area.y, area.w, area.h))
}

/// Presses on `from` with no key held and moves to `to` in two steps, so
/// the drag has begun and is held there.
fn begin(ui: &mut Ui, from: Point, to: Point) {
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0));
    ui.move_to(to);
    let _ = ui.redraw();
}

/// Lets go at `to`.
fn release_at(ui: &mut Ui, to: Point) {
    ui.move_to(to);
    ui.release();
    let _ = ui.redraw();
}

/// A plain drag from `from` to `to`.
fn row_drag(ui: &mut Ui, from: Point, to: Point) {
    begin(ui, from, to);
    release_at(ui, to);
}

/// The lines of the hover text shown with the pointer over the part `id`,
/// or `None` when it shows none.
fn hover_text(ui: &mut Ui, id: &UiId) -> Option<Vec<String>> {
    let at = centre(ui, id);
    ui.move_to(at);
    ui.lay_out_panels();
    let (shown, rect) = ui.runtime().hover_text()?;
    assert_eq!(shown, id, "the hover text is the label's");
    let lines = (ui.shown_texts(kudelma_ui::Layer::Overlays).into_iter())
        .filter(|(_, at)| rect.contains(at.center()))
        .flat_map(|(text, _)| text.lines().map(str::to_string).collect::<Vec<_>>())
        .collect();
    Some(lines)
}

/// A parameter's row dropped on the pane exposes its item where it lands,
/// as one step of Undo, and says so as the tile's drag does. The
/// parameter has no widget on its tile, so the row is the only source.
#[test]
fn a_parameter_row_dropped_on_the_pane_is_exposed_in_one_step() {
    let mut ui = open(&patch(false));
    select(&mut ui, BUTTON);
    let (name, label) = free_param(&ui, BUTTON);
    let steps_before = steps(&ui);
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let to = in_pane(&mut ui, (1.0, 1.0));
    row_drag(&mut ui, from, to);
    assert!(on_panel(&ui, label).is_some(), "{label} is exposed");
    assert_eq!(steps(&ui), steps_before + 1);
    assert_eq!(
        status(&ui),
        format!("{label} added to the panel. Panel is now arranged by hand.")
    );
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(on_panel(&ui, label), None);
}

/// While the pane is open, the label of a row whose drag would expose its
/// item ends its hover text with the tip, and the pointer over it is the
/// grab hand. The tip is not in the accessibility tree. One exposed already
/// gets the grab hand and no tip. With the pane closed, neither.
#[test]
fn an_exposable_row_shows_the_tip_and_the_grab_hand() {
    let mut ui = open(&patch(false));
    select(&mut ui, BUTTON);
    let (name, _) = free_param(&ui, BUTTON);
    let label = param_label(BUTTON, name);
    let lines = hover_text(&mut ui, &label).expect("hover text");
    assert_eq!(lines.last().map(String::as_str), Some(ROW_TIP), "{lines:?}");
    assert_eq!(ui.runtime().cursor(), Some(Cursor::Grab));
    // The tip is for a pointer: no node of the inspector says it, so a
    // screen reader never hears of a drag it cannot make.
    let tree = ui.a11y_tree();
    let parts = tree.parts_under(&crate::inspector::panel::inspector_id());
    assert!(
        parts.contains(&ids::row(BUTTON, ids::Kind::Param, name)),
        "the row is in the tree"
    );
    for part in parts {
        let node = tree.node_by_id(&part);
        let said = [node.name(), node.description(), node.value()];
        assert!(
            !said.iter().flatten().any(|text| text.contains(ROW_TIP)),
            "{part} says the tip"
        );
    }
    // An item on the panel already: its drag shows it there, so the grab
    // hand, but the tip promises nothing new.
    select(&mut ui, SVF);
    let lines = hover_text(&mut ui, &param_label(SVF, "cutoff")).expect("hover text");
    assert!(!lines.iter().any(|line| line == ROW_TIP), "{lines:?}");
    assert_eq!(ui.runtime().cursor(), Some(Cursor::Grab));
    select(&mut ui, BUTTON);
    toggle(&mut ui);
    let lines = hover_text(&mut ui, &label).expect("hover text");
    assert!(!lines.iter().any(|line| line == ROW_TIP), "{lines:?}");
    assert_ne!(ui.runtime().cursor(), Some(Cursor::Grab));
}

/// [`patch`] with a meter at the top level, id 6, on nothing of the panel.
fn with_meter() -> String {
    let meter = r#"PatchModule(id: 6, kind: "core.display.meter@1", position: Some((600.0, 300.0))),
        PatchModule(id: 2, kind: "core.filter.multimode@2","#;
    patch(false).replacen(r#"PatchModule(id: 2, kind: "core.filter.multimode@2","#, meter, 1)
}

/// The meter of [`with_meter`].
const METER: u32 = 6;

/// The first row under **Displays** of the selected module that the
/// inspector can expose: its label's UI ID and its label.
fn free_display(ui: &Ui) -> (UiId, String) {
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's rows")
    };
    (rows.displays.iter())
        .find(|row| (row.exposure.as_ref()).is_some_and(|e| e.name.is_none() && e.off.is_none()))
        .map(|row| (ids::part(&row.ui, ids::LABEL), row.label.clone()))
        .expect("a display that can be exposed")
}

/// A row under **Displays** dropped on the pane exposes its display, as one
/// step of Undo.
#[test]
fn a_display_row_dropped_on_the_pane_is_exposed() {
    let mut ui = open(&with_meter());
    select(&mut ui, METER);
    let (label, name) = free_display(&ui);
    let steps_before = steps(&ui);
    let from = centre(&mut ui, &label);
    let to = in_pane(&mut ui, (1.0, 1.0));
    row_drag(&mut ui, from, to);
    assert!(on_panel(&ui, &name).is_some(), "{name} is exposed");
    assert_eq!(steps(&ui), steps_before + 1);
    assert!(
        status(&ui).starts_with(&format!("{name} added to the panel")),
        "{}",
        status(&ui)
    );
}

/// What has the focus: the View button, whose Panel item [`open`] picked.
/// A real focus stop, so a test sees whether a press moves it.
fn focus_before(ui: &mut Ui) -> UiId {
    let focus = ui.a11y_tree().focused().ui_id().cloned().expect("a focus");
    assert_eq!(focus, crate::pane::button_id(), "the View button has the focus");
    focus
}

/// A press and a release on a label with no move is no drag: nothing is
/// exposed and nothing is said. The click moves the focus off the Panel
/// button, to the canvas, which holds the keys for the selected tile. That
/// a click on a drag source moves the focus as one on plain text does is
/// kudelma-ui's test, `a_click_on_the_source_moves_the_focus_as_a_plain_click`.
#[test]
fn a_click_on_a_label_is_no_drag() {
    let mut ui = open(&patch(false));
    select(&mut ui, BUTTON);
    let (name, label) = free_param(&ui, BUTTON);
    let (steps_before, status_before) = (steps(&ui), status(&ui));
    let focus = focus_before(&mut ui);
    let at = centre(&mut ui, &param_label(BUTTON, name));
    ui.move_to(at);
    ui.press();
    ui.move_to(Point::new(at.x + 2.0, at.y));
    ui.release();
    let _ = ui.redraw();
    assert_eq!(on_panel(&ui, label), None);
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(status(&ui), status_before);
    assert!(ui.app().session.pane.expose.is_none(), "no drag");
    assert_ne!(ui.a11y_tree().focused().ui_id(), Some(&focus), "the click moves it");
    let tile = UiId::panel("canvas").with(BUTTON);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&tile));
}

/// While a row is dragged over the pane the ghost is at the pointer and
/// the outline shows, and the pointer is the closed hand. Escape cancels
/// it, a screen reader hears that once, and the release after it adds
/// nothing.
#[test]
fn a_row_drag_shows_the_ghost_and_escape_cancels_it() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    select(&mut ui, BUTTON);
    let mut listener = Listener::starts(&mut ui);
    let (name, label) = free_param(&ui, BUTTON);
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let to = in_pane(&mut ui, (23.5, 9.5));
    begin(&mut ui, from, to);
    let marks = ui.app().drop_marks();
    let ghost = marks.ghost.expect("a ghost");
    assert!(ghost.rect.center().distance(to) < 1e-3, "the ghost is at the pointer");
    assert_eq!(ghost.label, label);
    assert!(marks.place.is_some(), "an outline");
    assert_eq!(ui.runtime().cursor(), Some(Cursor::Grabbing));
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    release_at(&mut ui, to);
    assert_eq!(on_panel(&ui, label), None);
    assert_eq!(ui.app().drop_marks(), Default::default());
    assert_eq!(status(&ui), CANCELLED);
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.iter().filter(|said| *said == CANCELLED).count(), 1, "{heard:?}");
}

/// A row dropped outside the pane, here on the canvas, exposes nothing
/// and says so.
#[test]
fn a_row_dropped_outside_the_pane_adds_nothing() {
    let mut ui = open(&patch(false));
    select(&mut ui, BUTTON);
    let (name, label) = free_param(&ui, BUTTON);
    let steps_before = steps(&ui);
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let canvas = ui.canvas().bounds;
    let away = Point::new(canvas.x + 40.0, canvas.y + 40.0);
    row_drag(&mut ui, from, away);
    assert_eq!(on_panel(&ui, label), None);
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(status(&ui), NOT_ADDED);
}

/// A row whose item is on the panel already adds nothing: its control in
/// the pane gets the keys, and the line says it is there, as from a tile.
#[test]
fn an_exposed_row_is_not_added_again() {
    let mut ui = open(&patch(false));
    select(&mut ui, SVF);
    let (place, steps_before) = (on_panel(&ui, "Cutoff"), steps(&ui));
    let from = centre(&mut ui, &param_label(SVF, "cutoff"));
    let to = in_pane(&mut ui, (1.0, 1.0));
    row_drag(&mut ui, from, to);
    assert_eq!(on_panel(&ui, "Cutoff"), place);
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(focused(&mut ui), "Cutoff");
    assert_eq!(status(&ui), "Cutoff is on the panel already");
}

/// With the pane closed a row's drag says once to open it, and its drop
/// exposes nothing. The label shows no tip and no grab hand.
#[test]
fn with_the_pane_closed_a_row_drag_says_to_open_it() {
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&patch(false)));
    ui.resize(1800.0, 900.0);
    let _ = ui.redraw();
    select(&mut ui, BUTTON);
    let mut listener = Listener::starts(&mut ui);
    let (name, label) = free_param(&ui, BUTTON);
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let canvas = ui.canvas().bounds;
    row_drag(&mut ui, from, Point::new(canvas.x + 40.0, canvas.y + 40.0));
    assert_eq!(on_panel(&ui, label), None);
    assert_eq!(status(&ui), OPEN_THE_PANEL);
    let heard = listener.hears(&mut ui);
    assert_eq!(
        heard.iter().filter(|said| *said == OPEN_THE_PANEL).count(),
        1,
        "{heard:?}"
    );
}

/// In Play a drop from a row moves no focus: the label is no focus stop,
/// so the focus stays where it was before the drag.
#[test]
fn a_play_drop_from_a_row_moves_no_focus() {
    let mut ui = open(&patch(false));
    select(&mut ui, BUTTON);
    let (name, label) = free_param(&ui, BUTTON);
    let focus = focus_before(&mut ui);
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let to = in_pane(&mut ui, (1.0, 1.0));
    row_drag(&mut ui, from, to);
    assert!(on_panel(&ui, label).is_some(), "{label} is exposed");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&focus));
}

/// In Edit the new widget is selected and focused, as from a tile.
#[test]
fn in_edit_a_row_drop_selects_the_new_widget() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    turn_on(&mut ui);
    select(&mut ui, BUTTON);
    let (name, label) = free_param(&ui, BUTTON);
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let to = in_pane(&mut ui, (23.5, 9.5));
    row_drag(&mut ui, from, to);
    assert!(on_panel(&ui, label).is_some(), "{label} is exposed");
    let shown = selected(&ui);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].starts_with(label), "{shown:?}");
    assert_eq!(focused(&mut ui), shown[0]);
}

/// A row of a sub-patch tile's surface has two Expose buttons; its drag
/// goes to the panel the pane shows, the front panel around the tile.
#[test]
fn a_sub_patch_row_goes_to_the_panel_the_pane_shows() {
    let mut ui = open(&patch(false));
    select(&mut ui, 1);
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("a sub-patch's rows")
    };
    let row = (rows.params.iter())
        .find(|e| e.label == "Attack")
        .expect("the Attack row");
    let label = ids::part(&row.row.ui, ids::LABEL);
    let from = centre(&mut ui, &label);
    let to = in_pane(&mut ui, (1.0, 1.0));
    row_drag(&mut ui, from, to);
    assert!(on_panel(&ui, "Attack").is_some(), "Attack is on the front panel");
}

/// The Random tile of [`with_random_and_meter`]: its range holds Low and
/// High.
const RANDOM: u32 = 7;

/// [`with_meter`] with a Random module too.
fn with_random_and_meter() -> String {
    with_meter().replacen(
        r#"PatchModule(id: 4, "#,
        r#"PatchModule(id: 7, kind: "core.mod.random@1", position: Some((600.0, 600.0))),
        PatchModule(id: 4, "#,
        1,
    )
}

/// A drag of the row of one value of a range exposes that value alone,
/// as the row's own Expose button does: Low lands on the panel, High does
/// not.
#[test]
fn a_range_rows_drag_exposes_its_one_value() {
    let mut ui = open(&with_random_and_meter());
    select(&mut ui, RANDOM);
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's rows")
    };
    let low = (rows.params.iter())
        .find(|p| p.label == "Low")
        .map(|p| ids::part(&p.ui, ids::LABEL))
        .expect("the Low row");
    let from = centre(&mut ui, &low);
    let to = in_pane(&mut ui, (1.0, 1.0));
    row_drag(&mut ui, from, to);
    assert!(on_panel(&ui, "Low").is_some(), "Low is on the panel");
    assert_eq!(on_panel(&ui, "High"), None, "High is not");
}

/// A patch with a slot, 9, filled with a ladder filter, at the top level.
const WITH_SLOT: &str = r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.filter.ladder@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)"#;

/// On a module's, a slot's, and a sub-patch tile's inspector, every row
/// label whose Expose button is on and whose item is not exposed yet has a
/// drag that starts with that row and would expose its item: the label and
/// the button never disagree.
#[test]
fn every_label_with_an_expose_button_drags_its_item() {
    let cases: [(String, u32, &str); 4] = [
        (patch(false), BUTTON, "module"),
        (with_random_and_meter(), RANDOM, "module"),
        (WITH_SLOT.to_string(), 9, "slot"),
        (patch(false), 1, "sub-patch"),
    ];
    for (text, module, kind) in cases {
        let mut ui = open(&text);
        select(&mut ui, module);
        let mut model = ui.app().inspector_model();
        let shown = match &model {
            Inspector::Module(_) => "module",
            Inspector::Slot(_) => "slot",
            Inspector::SubPatch(_) => "sub-patch",
            _ => "other",
        };
        assert_eq!(shown, kind, "tile {module}");
        let free: Vec<_> = (crate::pane::edit::expose::labels(&mut model).into_iter())
            .filter_map(|label| Some((label.id, label.exposure.cloned()?)))
            .filter(|(_, row)| row.name.is_none() && row.off.is_none())
            .collect();
        assert!(!free.is_empty(), "the {kind} {module} has a free row");
        for (id, row) in free {
            // The drag's own start finds the same row by the label's ID.
            let start = ui
                .app()
                .row_dragged(&id, kudelma_ui::DragPhase::Start, Some(Point::new(0.0, 0.0)));
            assert!(
                matches!(&start, Some(Message::RowDrag(Some(found), ..)) if *found == row),
                "the drag of {id} starts with its row"
            );
            let wanted = ui.app().row_wanted(&row);
            assert!(
                matches!(wanted, crate::pane::edit::expose::Wanted::Expose { .. }),
                "the {kind} {module}, row {}: {wanted:?}",
                row.index
            );
        }
    }
}

/// Goes by Tab or Shift+Tab to the button `id` in the inspector, then
/// presses Enter on it. The walk stays in the inspector: from outside it,
/// Shift+Tab goes in from the Panel button after it, since a Tab through
/// the canvas would move the selection.
fn enter_by_tab(ui: &mut Ui, id: &UiId) {
    let inspector = crate::inspector::panel::inspector_id();
    let stops = ui.runtime().focus_stops().to_vec();
    let target = stops
        .iter()
        .position(|stop| stop == id)
        .unwrap_or_else(|| panic!("{id} is no stop"));
    for _ in 0..200 {
        let at = ui.runtime().focused().cloned();
        if at.as_ref() == Some(id) {
            let _ = ui.key_down(Key::Enter, false);
            let _ = ui.key_up(Key::Enter);
            let _ = ui.redraw();
            return;
        }
        let inside = at.as_ref().is_some_and(|at| at.is_under(&inspector));
        let here = at.and_then(|at| stops.iter().position(|stop| *stop == at));
        let back = !inside || here.is_some_and(|here| here > target);
        let shift = Modifiers {
            shift: back,
            ..Modifiers::NONE
        };
        let _ = ui.tap(Key::Tab, shift);
        let _ = ui.redraw();
        assert_ne!(
            ui.runtime().focused(),
            Some(&crate::canvas::canvas_id()),
            "the walk left the inspector"
        );
    }
    panic!("Tab never reached {id}");
}

/// The UI IDs of the enclosing Expose buttons of the selected module's
/// parameter rows labelled `labels`, and of its first display row.
fn buttons(ui: &Ui, labels: &[&str]) -> Vec<UiId> {
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's rows")
    };
    let params = labels.iter().map(|label| {
        let row = (rows.params.iter())
            .find(|p| p.label == *label)
            .unwrap_or_else(|| panic!("no row {label}"));
        ids::expose(&row.ui, false)
    });
    let display = rows.displays.first().map(|row| ids::expose(&row.ui, false));
    params.chain(display).collect()
}

/// A control, a display, and both items of a widget of two values are
/// exposed by keys alone from the inspector, with no drag: Tab to each
/// row's Expose button and Enter. Unexpose works the same way (panels.md,
/// Acceptance criteria).
#[test]
fn the_inspector_exposes_and_unexposes_by_keys_alone() {
    let mut ui = open(&with_random_and_meter());
    let cases: [(u32, &[&str], &[&str]); 3] = [
        (BUTTON, &["Mode"], &["Mode"]),
        (METER, &[], &[]),
        (RANDOM, &["Low", "High"], &["Low", "High"]),
    ];
    for (module, labels, names) in cases {
        select(&mut ui, module);
        let mut ids = buttons(&ui, labels);
        let mut names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
        if module == METER {
            let (_, display) = free_display(&ui);
            names.push(display);
        } else {
            ids.truncate(labels.len());
        }
        for (id, name) in ids.iter().zip(&names) {
            assert_eq!(on_panel(&ui, name), None, "{name} starts off the panel");
            enter_by_tab(&mut ui, id);
            assert!(on_panel(&ui, name).is_some(), "Enter exposed {name}");
        }
        for (id, name) in ids.iter().zip(&names) {
            enter_by_tab(&mut ui, id);
            assert_eq!(on_panel(&ui, name), None, "Enter unexposed {name}");
        }
    }
}

/// A row that leaves the inspector mid-drag, as another selection makes
/// it, ends the drag with no word: the drag held its row, so the cancel
/// still lands. Nothing of the drag shows, and the release adds nothing.
#[test]
fn a_row_that_leaves_the_inspector_ends_its_drag() {
    let mut ui = open(&patch(false));
    select(&mut ui, BUTTON);
    let (name, label) = free_param(&ui, BUTTON);
    let (steps_before, status_before) = (steps(&ui), status(&ui));
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin(&mut ui, from, to);
    assert!(ui.app().session.pane.expose.is_some(), "the drag began");
    select(&mut ui, SVF);
    let _ = ui.redraw();
    assert!(ui.app().session.pane.expose.is_none(), "the drag ended");
    assert_eq!(ui.app().drop_marks(), Default::default());
    release_at(&mut ui, to);
    assert_eq!(on_panel(&ui, label), None);
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(status(&ui), status_before, "nothing is said");
}

/// A row whose item has nowhere to go on the panel the pane shows says so
/// in plain words: a control as a tile's control does, a display as a
/// display. Neither happens with the rows the inspector shows today, so
/// the rows are made here.
#[test]
fn a_row_with_nowhere_to_go_says_why() {
    use crate::inspector::ExposureRow;
    use crate::pane::edit::expose::{CANNOT_CONTROL, CANNOT_DISPLAY, Wanted};
    let ui = open(&patch(false));
    let row = ExposureRow {
        module: BUTTON,
        index: 999,
        name: None,
        surface: "front panel".to_string(),
        display: None,
        off: None,
    };
    assert_eq!(ui.app().row_wanted(&row), Wanted::Cannot(CANNOT_CONTROL.to_string()));
    // A display of a module inside the Voice sub-patch: its surface is not
    // the one the pane shows.
    let session = &ui.app().session;
    let inner = (session.controller.graph().nodes())
        .map(|(id, _)| id)
        .find(|&id| session.hierarchy.level_of(id) != session.level)
        .expect("a module inside a sub-patch");
    let row = ExposureRow {
        module: inner.0,
        display: Some(kudelma_patch::ItemRef::display("level")),
        ..row
    };
    assert_eq!(ui.app().row_wanted(&row), Wanted::Cannot(CANNOT_DISPLAY.to_string()));
}

/// A row's drag that leaves the window shows nothing of the drag, and a
/// release out there, which has no position, adds nothing and says so,
/// as a drop outside the pane does.
#[test]
fn a_row_let_go_outside_the_window_adds_nothing() {
    use crate::ui_test::Input;
    use kudelma_ui_core::{PointerButton, PointerEvent};
    let mut ui = open(&patch(false));
    select(&mut ui, BUTTON);
    let (name, label) = free_param(&ui, BUTTON);
    let steps_before = steps(&ui);
    let from = centre(&mut ui, &param_label(BUTTON, name));
    let to = in_pane(&mut ui, (1.0, 1.0));
    begin(&mut ui, from, to);
    assert!(ui.app().drop_marks().ghost.is_some(), "a ghost in the pane");
    let _ = ui.step(&[Input::pointer(PointerEvent::LeftWindow)]);
    assert_eq!(ui.app().drop_marks(), Default::default(), "nothing shows outside");
    let _ = ui.step(&[Input::pointer(PointerEvent::Released(PointerButton::Left))]);
    let _ = ui.redraw();
    assert!(ui.app().session.pane.expose.is_none(), "the drag ended");
    assert_eq!(on_panel(&ui, label), None);
    assert_eq!(steps(&ui), steps_before);
    assert_eq!(status(&ui), NOT_ADDED);
}
