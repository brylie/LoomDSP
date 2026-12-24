//! Tests for the matrix's panel (plan 3.2, row 4e, commit 3): the grid's
//! one stop and its keys, editing each kind of cell, the selects and the
//! Depth field, a press on a card, and what a screen reader meets.

use super::*;
use crate::matrix::{Column, Event, Tab};
use crate::ui_test::Ui;
use kudelma_ui_core::{Key, Modifiers};

/// The modulation example with the Matrix open from its tab by the
/// pointer, so the grid has the focus on On in the first row.
pub(crate) fn matrix_open() -> Ui {
    let mut ui = Ui::open("modulation.ron");
    ui.send(Message::Matrix(Event::Tab(Tab::Matrix)));
    let _ = ui.redraw();
    ui
}

/// Presses `named` with no modifiers, and draws the frame.
pub(crate) fn key(ui: &mut Ui, named: Key) {
    key_with(ui, named, Modifiers::NONE);
}

/// Presses `named` with `modifiers`, and draws the frame.
pub(crate) fn key_with(ui: &mut Ui, named: Key, modifiers: Modifiers) {
    ui.tap(named, modifiers);
    let _ = ui.redraw();
}

/// The runtime's focus.
pub(crate) fn focused(ui: &Ui) -> Option<UiId> {
    ui.runtime().focused().cloned()
}

/// The UI ID of assignment `id`'s cell in `column`.
fn cell(id: u32, column: Column) -> UiId {
    access::cell(AssignmentId(id), column)
}

/// True while the select `id`'s list is open, as its node says.
fn open(ui: &mut Ui, id: &UiId) -> bool {
    ui.a11y_tree().node_by_id(id).expanded() == Some(true)
}

/// Assignment 1 as it is now.
fn first(ui: &Ui) -> kudelma_core::Assignment {
    *ui.app().session.controller.graph().assignment(AssignmentId(1)).unwrap()
}

/// A new base value changes both the visible range and the Depth
/// slider's spoken description, which says the depth with its unit first,
/// since the value is a bare number (ui-layer.md, section 7, rule 4). The
/// same focused cell keeps its node.
#[test]
fn a_new_base_value_updates_the_range_in_place() {
    let mut ui = matrix_open();
    key(&mut ui, Key::End);
    let cell = cell(1, Column::Depth);
    let before = ui.a11y_tree();
    let slider = before.node_by_id(&cell);
    let id = slider.node_id();
    let old_range = slider.description().unwrap().to_owned();
    let assignment = first(&ui);
    ui.set_value(assignment.target.0, assignment.param, 1200.0);
    let model = ui.app().matrix_model();
    let range = model
        .rows
        .iter()
        .find(|row| row.id == 1)
        .unwrap()
        .range
        .as_deref()
        .unwrap();
    assert_ne!(range, old_range);
    assert!(ui.text(range).is_some());
    let after = ui.a11y_tree();
    let slider = after.node_by_id(&cell);
    let said = crate::modulation::depth_text(first(&ui).depth);
    assert_eq!(slider.description(), Some(format!("{said}, {range}").as_str()));
    assert_eq!(slider.node_id(), id);
    assert_eq!(focused(&ui), Some(cell));
}

/// Presses the middle of the part `id`.
fn click(ui: &mut Ui, id: &UiId) {
    ui.lay_out_panels();
    let at = ui.runtime().bounds(id).unwrap_or_else(|| panic!("{id} is laid out"));
    let _ = ui.move_to(kudelma_ui_core::Point::new(
        at.x + at.width / 2.0,
        at.y + at.height / 2.0,
    ));
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
}

/// The modulation example with 30 more assignments, 32 rows in all.
fn many_rows() -> Ui {
    let mut ui = Ui::open("modulation.ron");
    let a = first(&ui);
    for index in 0..30 {
        ui.app_mut()
            .session
            .controller
            .add_assignment(a.source, a.target, a.param, -0.9 + index as f32 * 0.03)
            .unwrap();
    }
    assert!(ui.app_mut().commit());
    ui.send(Message::Matrix(Event::Tab(Tab::Matrix)));
    let _ = ui.redraw();
    ui
}

/// The grid is one Tab stop (the WAI-ARIA data grid pattern): Tab from the
/// Matrix tab lands on its entry cell, the next Tab leaves the grid, and
/// Shift+Tab from a cell goes to the part before it. Tab back in lands on
/// the cell last chosen.
#[test]
fn the_grid_is_one_stop_that_remembers_its_cell() {
    let mut ui = matrix_open();
    // From the tab itself: Tab goes into the grid.
    let tab = crate::tabs::tab_id(Tab::Matrix);
    ui.focus(&tab);
    assert_eq!(focused(&ui), Some(tab));
    key(&mut ui, Key::Tab);
    assert_eq!(
        focused(&ui),
        Some(cell(1, Column::On)),
        "into the grid, On in the first row"
    );
    key(&mut ui, Key::Tab);
    assert!(
        !focused(&ui).is_some_and(|id| id.is_under(&list_id())),
        "Tab left the grid in one press: {:?}",
        focused(&ui)
    );
    key_with(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&ui), Some(cell(1, Column::On)), "back into the grid");
    key(&mut ui, Key::Down);
    key(&mut ui, Key::Right);
    key_with(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&ui), Some(access::part("sort")), "the part before the grid");
    key(&mut ui, Key::Tab);
    assert_eq!(focused(&ui), Some(cell(2, Column::Source)), "the cell last chosen");
}

/// Every grid key moves where the data grid pattern says: Up and Down by
/// row in the same column, Left and Right by cell, stopping at the ends,
/// Home and End to the row's ends, Ctrl+Home and Ctrl+End (Cmd on macOS)
/// to the first and last row, Page Up and Page Down by ten rows.
#[test]
fn every_grid_key_moves_the_focus() {
    let mut ui = many_rows();
    let at = |ui: &Ui| {
        let state = &ui.app().session.matrix;
        let rows = ui.app().matrix_model().rows;
        let row = rows
            .iter()
            .position(|row| Some(row.id) == state.selected.map(|id| id.0))
            .unwrap();
        assert_eq!(focused(ui), Some(access::cell(state.selected.unwrap(), state.cell)));
        (row, state.cell)
    };
    assert_eq!(at(&ui), (0, Column::On));
    key(&mut ui, Key::Up);
    assert_eq!(at(&ui), (0, Column::On), "Up stops at the first row");
    key(&mut ui, Key::Left);
    assert_eq!(at(&ui), (0, Column::On), "Left stops at the first cell");
    key(&mut ui, Key::Right);
    assert_eq!(at(&ui), (0, Column::Source));
    key(&mut ui, Key::Down);
    assert_eq!(at(&ui), (1, Column::Source), "Down keeps the column");
    key(&mut ui, Key::End);
    assert_eq!(at(&ui), (1, Column::Depth));
    key(&mut ui, Key::Right);
    assert_eq!(at(&ui), (1, Column::Depth), "Right stops at the last cell");
    key(&mut ui, Key::Home);
    assert_eq!(at(&ui), (1, Column::On));
    key(&mut ui, Key::PageDown);
    assert_eq!(at(&ui), (11, Column::On));
    key(&mut ui, Key::PageDown);
    key(&mut ui, Key::PageDown);
    key(&mut ui, Key::PageDown);
    assert_eq!(at(&ui), (31, Column::On), "Page Down stops at the last row");
    key(&mut ui, Key::PageUp);
    assert_eq!(at(&ui), (21, Column::On));
    key_with(&mut ui, Key::Home, Modifiers::platform_shortcut());
    assert_eq!(at(&ui), (0, Column::On), "Ctrl+Home: the first row");
    key(&mut ui, Key::Right);
    key_with(&mut ui, Key::End, Modifiers::platform_shortcut());
    assert_eq!(at(&ui), (31, Column::Source), "Ctrl+End: the last row, same column");
    key(&mut ui, Key::Down);
    assert_eq!(at(&ui), (31, Column::Source), "Down stops at the last row");
    key(&mut ui, Key::PageUp);
    key(&mut ui, Key::PageUp);
    key(&mut ui, Key::PageUp);
    key(&mut ui, Key::PageUp);
    assert_eq!(at(&ui), (0, Column::Source), "Page Up stops at the first row");
}

/// Enter, F2, and Space each toggle On, and the focus stays on it.
#[test]
fn enter_f2_and_space_toggle_on() {
    let mut ui = matrix_open();
    let mut on = first(&ui).enabled;
    for named in [Key::Enter, Key::F2, Key::Space] {
        key(&mut ui, named);
        assert_eq!(first(&ui).enabled, !on, "{named:?} toggles");
        on = !on;
        assert_eq!(focused(&ui), Some(cell(1, Column::On)));
    }
}

/// Enter and F2 open Source, Target, and Polarity's selects, and Escape
/// closes each with no change, the focus still on the cell. Down while
/// closed is the grid's, never the select's.
#[test]
fn enter_and_f2_open_a_select_cell_and_escape_closes_it() {
    for column in [Column::Source, Column::Target, Column::Polarity] {
        for opener in [Key::Enter, Key::F2] {
            let mut ui = matrix_open();
            ui.send(Message::Matrix(Event::Select(AssignmentId(1), column)));
            let _ = ui.redraw();
            let id = cell(1, column);
            assert_eq!(focused(&ui), Some(id.clone()));
            assert!(!open(&mut ui, &id));
            let before = first(&ui);
            key(&mut ui, opener);
            assert!(open(&mut ui, &id), "{column:?}: {opener:?} opens it");
            key(&mut ui, Key::Down);
            key(&mut ui, Key::Escape);
            assert!(!open(&mut ui, &id), "{column:?}: Escape closes it");
            assert_eq!(focused(&ui), Some(id.clone()), "{column:?}: back on the cell");
            assert_eq!(first(&ui), before, "{column:?}: nothing chosen");
            key(&mut ui, Key::Down);
            assert_eq!(focused(&ui), Some(cell(2, column)), "{column:?}: Down moves a row");
        }
    }
}

/// A choice in a cell's select applies at once, as one undo step, and the
/// focus stays on the cell.
#[test]
fn a_select_applies_the_choice() {
    let mut ui = matrix_open();
    ui.send(Message::Matrix(Event::Select(AssignmentId(1), Column::Polarity)));
    let _ = ui.redraw();
    let before = first(&ui);
    key(&mut ui, Key::Enter);
    key(&mut ui, Key::Down);
    key(&mut ui, Key::Enter);
    let _ = ui.redraw();
    assert_ne!(first(&ui).polarity, before.polarity, "the polarity changed");
    assert_eq!(focused(&ui), Some(cell(1, Column::Polarity)));
    ui.app_mut().undo();
    assert_eq!(first(&ui), before);

    // A target choice is a retarget.
    ui.send(Message::Matrix(Event::Select(AssignmentId(1), Column::Target)));
    let _ = ui.redraw();
    key(&mut ui, Key::F2);
    key(&mut ui, Key::Down);
    key(&mut ui, Key::Enter);
    let _ = ui.redraw();
    let now = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .find(|(_, a)| a.source == before.source && a.depth == before.depth)
        .unwrap()
        .1;
    assert_ne!((now.target, now.param), (before.target, before.param), "retargeted");
}

/// Enter or F2 on Depth puts the focus in its field with the depth's text
/// all selected, so a typed number replaces it; Enter applies and goes
/// back to the cell, and Escape cancels and goes back to it.
#[test]
fn the_depth_field_applies_and_cancels() {
    for opener in [Key::Enter, Key::F2] {
        let mut ui = matrix_open();
        key(&mut ui, Key::End);
        assert_eq!(focused(&ui), Some(cell(1, Column::Depth)));
        key(&mut ui, opener);
        let field = depth_field(AssignmentId(1));
        assert_eq!(focused(&ui), Some(field.clone()), "{opener:?} focuses the field");
        ui.typewrite("42");
        assert_eq!(
            ui.app().session.matrix.edit.as_ref().map(|edit| edit.depth.as_str()),
            Some("42"),
            "the typed number replaced the selected text"
        );
        // The field's keys are its own: Delete and the arrows edit text.
        let count = ui.app().session.controller.graph().assignments().count();
        key(&mut ui, Key::Left);
        key(&mut ui, Key::Delete);
        assert_eq!(ui.app().session.controller.graph().assignments().count(), count);
        assert_eq!(focused(&ui), Some(field.clone()));
        ui.typewrite("2");
        key(&mut ui, Key::Enter);
        assert_eq!(first(&ui).depth, 0.42);
        assert!(ui.app().session.matrix.edit.is_none());
        assert_eq!(
            focused(&ui),
            Some(cell(1, Column::Depth)),
            "Enter goes back to the cell"
        );

        key(&mut ui, opener);
        ui.typewrite("9");
        key(&mut ui, Key::Escape);
        assert_eq!(first(&ui).depth, 0.42, "Escape changes nothing");
        assert!(ui.app().session.matrix.edit.is_none());
        assert_eq!(
            focused(&ui),
            Some(cell(1, Column::Depth)),
            "Escape goes back to the cell"
        );
    }
}

/// Escape on a cell with nothing open lets the grid go: the focus leaves
/// the matrix, and the keys are the canvas's again.
#[test]
fn escape_lets_the_grid_go() {
    let mut ui = matrix_open();
    // Entering the grid selects nothing, so select a tile: the canvas
    // takes keys while one is selected.
    let tile = target_tile(&ui, 1);
    ui.app_mut().session.selection = std::collections::BTreeSet::from([tile]);
    key(&mut ui, Key::Escape);
    assert!(!ui.app().focus_in_matrix());
    assert!(ui.app().canvas_has_focus(), "the canvas has the keys");
}

/// A press on a card chooses its row, and a press on a cell chooses and
/// focuses that cell.
#[test]
fn a_press_chooses_a_row_and_a_cell() {
    let mut ui = matrix_open();
    click(&mut ui, &cell(2, Column::Depth));
    assert_eq!(focused(&ui), Some(cell(2, Column::Depth)));
    assert_eq!(ui.app().session.matrix.selected, Some(AssignmentId(2)));
    assert_eq!(ui.app().session.matrix.cell, Column::Depth);
    // A press on the card around the cells: its arrow line's room.
    ui.lay_out_panels();
    let card = ui.runtime().bounds(&access::row(AssignmentId(1))).unwrap();
    let _ = ui.move_to(kudelma_ui_core::Point::new(card.x + 3.0, card.y + 3.0));
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
    assert_eq!(ui.app().session.matrix.selected, Some(AssignmentId(1)));
    assert_eq!(focused(&ui), Some(cell(1, Column::Depth)), "the same column");
}

/// To a screen reader the matrix is a group named "Modulation matrix"
/// holding a List named "Modulation assignments" with its number of rows,
/// each a ListItem named by its source and target, holding On as a check
/// box, Source, Target, and Polarity as combo boxes, Depth as a slider,
/// and × as a button.
#[test]
fn a_screen_reader_meets_a_list_of_cards() {
    let mut ui = matrix_open();
    let rows = ui.app().matrix_model().rows;
    let tree = ui.a11y_tree();
    let group = tree.node_by_id(&matrix_id());
    assert_eq!(group.role(), accesskit::Role::Group);
    assert_eq!(group.name(), Some("Modulation matrix"));
    let list = tree.node_by_id(&list_id());
    assert_eq!(list.role(), accesskit::Role::List);
    assert_eq!(list.name(), Some("Modulation assignments"));
    assert_eq!(list.size_of_set(), Some(rows.len()));
    for (at, row) in rows.iter().enumerate() {
        let id = AssignmentId(row.id);
        let item = tree.node_by_id(&access::row(id));
        assert_eq!(item.role(), accesskit::Role::ListItem);
        let name = format!("Modulation from {} to {}", row.source, row.target);
        assert_eq!(item.name(), Some(name.as_str()));
        assert_eq!(item.position_in_set(), Some(at));
        for (column, role) in [
            (Column::On, accesskit::Role::Switch),
            (Column::Source, accesskit::Role::ComboBox),
            (Column::Target, accesskit::Role::ComboBox),
            (Column::Polarity, accesskit::Role::ComboBox),
            (Column::Depth, accesskit::Role::Slider),
        ] {
            assert_eq!(tree.node_by_id(&access::cell(id, column)).role(), role, "{column:?}");
        }
        // The × says which card it takes out, and is a target of 24 px or
        // more each way (designer, 2026-12-19).
        let remove = tree.node_by_id(&access::remove(id));
        assert_eq!(remove.role(), accesskit::Role::Button);
        let named = format!("Remove {} to {}", row.source, row.target);
        assert_eq!(remove.name(), Some(named.as_str()));
        let target = remove.bounds().expect("the ×'s bounds");
        assert!(target.width() >= 24.0 && target.height() >= 24.0, "{target:?}");
        assert_eq!(
            tree.node_by_id(&access::cell(id, Column::On)).name(),
            Some("Modulation on")
        );
    }
    assert!(tree.node_by_id(&cell(1, Column::On)).is_focused());
}

/// A screen reader opens a row's Source select and chooses another source
/// through its actions alone, and the new source reaches the patch.
#[test]
fn a_screen_reader_chooses_a_source_through_the_select() {
    let mut ui = matrix_open();
    let id = AssignmentId(2);
    let before = *ui.app().session.controller.graph().assignment(id).unwrap();
    let source = cell(2, Column::Source);
    ui.a11y_action(&source, accesskit::Action::Expand);
    assert!(open(&mut ui, &source), "Expand opened it");
    assert_eq!(focused(&ui), Some(source.clone()), "and focused it");
    // An option that is another source this row may take.
    let graph = ui.app().session.controller.graph();
    let row = ui
        .app()
        .matrix_model()
        .rows
        .into_iter()
        .find(|row| row.id == 2)
        .unwrap();
    let picks = crate::matrix::row_sources(
        &sources(graph, &ui.app().session.hierarchy, &ui.app().session.level),
        before.source,
        &row.source,
    );
    let at = picks
        .iter()
        .position(|pick| {
            pick.output != before.source
                && ui.app().allows_assignment(pick.output, before.target, before.param)
                && !crate::modulation::exists(graph, pick.output, before.target, before.param)
        })
        .expect("another source");
    let option = UiId::panel("kudelma-ui.select-list")
        .with("list")
        .with("options")
        .with(format!("o{at}"));
    ui.a11y_action(&option, accesskit::Action::Click);
    let _ = ui.redraw();
    let changed = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .find(|(_, a)| a.target == before.target && a.param == before.param && a.depth == before.depth)
        .unwrap()
        .1;
    assert_eq!(changed.source, picks[at].output, "the patch has the new source");
}

/// Opens the first row's Depth field by keys and types `text` over its
/// selected text.
fn type_a_depth(ui: &mut Ui, text: &str) {
    key(ui, Key::End);
    key(ui, Key::Enter);
    assert_eq!(focused(ui), Some(depth_field(AssignmentId(1))));
    ui.typewrite(text);
    assert_eq!(
        ui.app().session.matrix.edit.as_ref().map(|edit| edit.depth.as_str()),
        Some(text)
    );
}

/// Tab out of the Depth field commits what was typed, as Enter does
/// (Brylie's decision, 2026-11-25: next stop, commits), as one undo step.
#[test]
fn tab_out_of_the_depth_field_commits() {
    let mut ui = matrix_open();
    let steps = ui.app().session.edits.history.len();
    type_a_depth(&mut ui, "42");
    key(&mut ui, Key::Tab);
    assert_ne!(focused(&ui), Some(depth_field(AssignmentId(1))), "Tab left the field");
    assert_eq!(first(&ui).depth, 0.42);
    assert!(ui.app().session.matrix.edit.is_none());
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
}

/// A press elsewhere commits what was typed too.
#[test]
fn a_press_elsewhere_commits_the_depth_field() {
    let mut ui = matrix_open();
    type_a_depth(&mut ui, "33");
    click(&mut ui, &cell(2, Column::Depth));
    assert_eq!(focused(&ui), Some(cell(2, Column::Depth)));
    assert_eq!(first(&ui).depth, 0.33);
    assert!(ui.app().session.matrix.edit.is_none());
}

/// An overlay taking the focus is not leaving: the draft waits,
/// uncommitted, and is still there when the overlay closes and the field
/// has the focus again.
#[test]
fn an_overlay_keeps_the_depth_fields_draft() {
    use crate::input_owner::{InputOwner, tests::open_overlay};
    let mut ui = matrix_open();
    type_a_depth(&mut ui, "55");
    open_overlay(&mut ui, InputOwner::Browser);
    let _ = ui.redraw();
    assert_eq!(ui.app().input_owner(), InputOwner::Browser);
    assert_eq!(first(&ui).depth, 0.08, "nothing committed");
    assert_eq!(
        ui.app().session.matrix.edit.as_ref().map(|edit| edit.depth.as_str()),
        Some("55"),
        "the draft waits"
    );
    key(&mut ui, Key::Escape);
    let _ = ui.redraw();
    assert_eq!(focused(&ui), Some(depth_field(AssignmentId(1))), "back in the field");
    assert_eq!(
        ui.app().session.matrix.edit.as_ref().map(|edit| edit.depth.as_str()),
        Some("55")
    );
    key(&mut ui, Key::Enter);
    assert_eq!(first(&ui).depth, 0.55);
}

/// A draft that is not a depth commits nothing on leaving: the depth stays
/// as it was, the draft goes, and the status line says why, as the
/// inspector's value field does.
#[test]
fn an_invalid_depth_draft_commits_nothing_on_leaving() {
    let mut ui = matrix_open();
    let steps = ui.app().session.edits.history.len();
    type_a_depth(&mut ui, "500");
    key(&mut ui, Key::Tab);
    assert_eq!(first(&ui).depth, 0.08, "the depth stays");
    assert!(ui.app().session.matrix.edit.is_none(), "the draft goes");
    assert!(
        ui.app().alerts.status().contains("not used"),
        "{}",
        ui.app().alerts.status()
    );
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");
}

/// The tile a row's target shows on: the tile its modulation line ends
/// on, as `matrix_select` picks it.
fn target_tile(ui: &Ui, id: u32) -> u32 {
    let a = *ui
        .app()
        .session
        .controller
        .graph()
        .assignment(AssignmentId(id))
        .unwrap();
    ui.app()
        .session
        .scene
        .modulations()
        .iter()
        .find(|line| line.id == id)
        .map_or(a.target.0, |line| line.to)
}

/// Entering the grid only chooses its cell and never changes the canvas
/// selection, by opening the Matrix tab, by Tab, or by Shift+Tab back in;
/// a move to another row then selects that row's target (Brylie's
/// decision, 2026-11-27; WCAG 2.2, 3.2.1 On Focus).
#[test]
fn entering_the_grid_keeps_the_canvas_selection() {
    let mut ui = Ui::open("modulation.ron");
    let targets: Vec<u32> = [1, 2].iter().map(|id| target_tile(&ui, *id)).collect();
    let other = *ui
        .app()
        .session
        .patch_map
        .structure
        .tiles
        .keys()
        .find(|tile| !targets.contains(tile))
        .expect("a tile no row targets");
    let selection = std::collections::BTreeSet::from([other]);
    ui.app_mut().session.selection = selection.clone();
    // Opening the Matrix tab focuses the grid's entry cell.
    ui.send(Message::Matrix(Event::Tab(Tab::Matrix)));
    let _ = ui.redraw();
    assert_eq!(focused(&ui), Some(cell(1, Column::On)));
    assert_eq!(ui.app().session.selection, selection, "opening the tab");
    // Tab out of the grid and Shift+Tab back in.
    key(&mut ui, Key::Tab);
    assert!(!focused(&ui).is_some_and(|id| id.is_under(&list_id())));
    key_with(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&ui), Some(cell(1, Column::On)));
    assert_eq!(ui.app().session.selection, selection, "Tab out and back in");
    // From the tab itself, Tab in.
    let tab = crate::tabs::tab_id(Tab::Matrix);
    ui.focus(&tab);
    key(&mut ui, Key::Tab);
    assert_eq!(focused(&ui), Some(cell(1, Column::On)));
    assert_eq!(ui.app().session.selection, selection, "Tab from the tab");
    // A move within the row keeps it too.
    key(&mut ui, Key::Right);
    assert_eq!(ui.app().session.selection, selection, "a move within the row");
    // A move to another row selects that row's target.
    key(&mut ui, Key::Down);
    assert_eq!(focused(&ui), Some(cell(2, Column::Source)));
    assert_eq!(
        ui.app().session.selection,
        std::collections::BTreeSet::from([targets[1]]),
        "Down selects the new row's target"
    );
}

/// A card's cells end inside the right column whatever its names are and
/// whatever the system font (WCAG 2.2, SC 1.4.10 Reflow): Source and
/// Target narrow and cut their labels, so Polarity and × keep their place.
/// The names are made long in the panel's model, so no font can make them
/// fit; before the fix, Polarity crossed the edge on Linux's wider font.
/// A screen reader still gets each whole name as the cell's value.
#[test]
fn long_names_keep_every_cell_inside_the_column() {
    let ui = matrix_open();
    let long = "A module with a name far too long for any column: Its parameter";
    let (mut panel, _) = ui.app().matrix_panel_model();
    panel.targets = (0..panel.targets.len()).map(|at| format!("{long} {at}")).collect();
    panel.sources = panel.sources.iter().map(|source| format!("{long} {source}")).collect();
    for card in &mut panel.cards {
        if let Some(own) = &mut card.own_source {
            own.label = format!("{long} {}", own.label);
        }
    }
    let ids: Vec<AssignmentId> = panel.cards.iter().map(|card| AssignmentId(card.id)).collect();
    let mut layout = kudelma_ui::Layout::new(matrix_id());
    layout.rebuild(build(&panel));
    let column = kudelma_ui_core::Size::new(style::RIGHT_COLUMN_WIDTH, 800.0);
    layout.compute(column, &mut kudelma_ui::paint::Typesetter::new());
    let list = layout.bounds(&list_id()).expect("the card list");
    assert!(list.x >= 0.0 && list.x + list.width <= column.width + 0.5, "{list:?}");
    for id in ids {
        let parts = Column::ALL.into_iter().map(|column| access::cell(id, column));
        for part in parts.chain([access::remove(id)]) {
            let at = layout.bounds(&part).unwrap_or_else(|| panic!("{part} is laid out"));
            assert!(
                at.x >= list.x - 0.5 && at.x + at.width <= list.x + list.width + 0.5,
                "{part} {at:?} lies in {list:?}"
            );
        }
    }
}

/// A screen reader reads each Source and Target as its whole name, the
/// value the model gives the select, which no width or clip changes, so a
/// cell cut short on screen is still announced in full (WCAG 2.2, SC 4.1.2).
#[test]
fn a_cut_name_is_read_out_whole() {
    let mut ui = matrix_open();
    let first = first(&ui);
    let id = AssignmentId(1);
    let names = crate::modulation::Names::new(ui.app().session.controller.graph(), &ui.app().session.hierarchy);
    let (source, target) = (names.source(first.source), names.target(first.target, first.param));
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node_by_id(&access::cell(id, Column::Source)).value(),
        Some(source.as_str())
    );
    assert_eq!(
        tree.node_by_id(&access::cell(id, Column::Target)).value(),
        Some(target.as_str())
    );
}

/// A card whose own source the panel's list names differently, or does
/// not list at all, gets the options `row_sources` gives: the source
/// renamed in its place, or inserted there. Other cards share the panel's
/// one list.
#[test]
fn a_cards_own_source_renames_or_joins_the_shared_options() {
    let ui = matrix_open();
    let (panel, _) = ui.app().matrix_panel_model();
    let mut card = panel.cards.first().expect("a card").clone();
    let shared = panel.sources.clone();
    assert!(
        Arc::ptr_eq(&card.sources(&shared), &shared),
        "no own source shares the list"
    );

    card.own_source = Some(OwnSource {
        at: 0,
        label: "Renamed".to_string(),
        inserted: false,
    });
    let renamed = card.sources(&shared);
    assert_eq!(renamed.len(), shared.len());
    assert_eq!(renamed[0], "Renamed");
    assert_eq!(&renamed[1..], &shared[1..]);

    card.own_source = Some(OwnSource {
        at: 1,
        label: "Inside a sub-patch".to_string(),
        inserted: true,
    });
    let joined = card.sources(&shared);
    assert_eq!(joined.len(), shared.len() + 1);
    assert_eq!(joined[1], "Inside a sub-patch");
    assert_eq!(joined[0], shared[0]);
    assert_eq!(&joined[2..], &shared[1..]);
}

/// A card's depth is a value box, as the inspector card's (visual-system.md,
/// The inspector): a Slider named Depth to a screen reader, with its bar
/// under it, clear of the focus ring. The grid keeps its arrows on the
/// Depth cell; a typed character opens the box for typing, starting with
/// it, and Enter applies the depth as one undo step, back on the cell.
#[test]
fn a_cards_depth_is_a_value_box_the_grid_types_into() {
    let mut ui = matrix_open();
    let id = AssignmentId(ui.app().matrix_model().rows[0].id);
    key(&mut ui, Key::End);
    let depth = access::cell(id, Column::Depth);
    assert_eq!(focused(&ui), Some(depth.clone()));
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&depth).role(), accesskit::Role::Slider);
    assert_eq!(tree.node_by_id(&depth).name(), Some("Depth"));
    let shown = ui.runtime().bounds(&depth).expect("the depth box");
    let bar = ui
        .runtime()
        .bounds(&access::row(id).with("reach"))
        .expect("the depth's bar");
    assert!(
        bar.y >= shown.y + shown.height + crate::style::FOCUS_RING_CLEAR - 0.5,
        "the bar sits under the box, clear of the ring: {shown:?} {bar:?}"
    );

    key(&mut ui, Key::Left);
    assert_eq!(
        focused(&ui),
        Some(access::cell(id, Column::Polarity)),
        "Left is the grid's"
    );
    key(&mut ui, Key::Right);
    let depth_now = |ui: &Ui| ui.app().session.controller.graph().assignment(id).unwrap().depth;
    let steps = ui.app().session.edits.history.len();
    ui.typewrite("-40");
    let _ = ui.redraw();
    assert_eq!(
        ui.runtime().focused_field(),
        Some(&depth),
        "a digit opens it for typing"
    );
    key(&mut ui, Key::Enter);
    assert!((depth_now(&ui) + 0.4).abs() < 1e-6, "{}", depth_now(&ui));
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
    assert!(ui.app().session.matrix.edit.is_none());
    assert_eq!(focused(&ui), Some(depth.clone()), "back on the cell");
    let fill = ui
        .runtime()
        .bounds(&access::row(id).with("reach").with("fill"))
        .expect("the bar's fill");
    assert!(
        (fill.width - shown.width * 0.2).abs() <= 1.0,
        "40% of the half: {shown:?} {fill:?}"
    );
    assert!(
        fill.x + fill.width <= shown.x + shown.width / 2.0 + 0.5,
        "a negative depth grows left of the middle: {shown:?} {fill:?}"
    );
}

/// Two characters typed on the depth box before the field takes its
/// place both reach the draft: the second joins the first, as on the
/// inspector card.
#[test]
fn characters_typed_before_the_field_draws_join_the_draft() {
    let mut ui = matrix_open();
    let id = AssignmentId(ui.app().matrix_model().rows[0].id);
    ui.send(Message::Matrix(Event::DepthOpen(id, Some("-".to_string()))));
    ui.send(Message::Matrix(Event::DepthOpen(id, Some("4".to_string()))));
    assert_eq!(
        ui.app().session.matrix.edit.as_ref().map(|edit| edit.depth.as_str()),
        Some("-4")
    );
}

/// A keyboard user steps the depth without typing a number: Enter opens
/// the Depth cell's field, and there Up and Down step the depth by 1% and
/// Page Up and Page Down by 10%, kept within -100% to 100%. Each step plays
/// at once: the graph has it and it is sent to the engine, so the player
/// hears it. Enter closes the steps as one undo step and hands the arrows
/// back to the grid; Escape takes them back to the depth the field opened
/// with, adding no undo step; leaving by Tab keeps them, as one undo step,
/// and drops only text that is no depth (navigator, 2026-12-19; the
/// WAI-ARIA data grid pattern, the cell's widget).
#[test]
fn the_open_depth_field_steps_live_with_the_arrows_and_page_keys() {
    let mut ui = matrix_open();
    let id = AssignmentId(ui.app().matrix_model().rows[0].id);
    let depth_now = |ui: &Ui| ui.app().session.controller.graph().assignment(id).unwrap().depth;
    let draft = |ui: &Ui| ui.app().session.matrix.edit.as_ref().map(|edit| edit.depth.clone());
    let sent = |ui: &Ui| !ui.app().session.controller.has_uncommitted_changes();
    let start = depth_now(&ui);
    let at = |percent: f32| ((start * 100.0).round() + percent) / 100.0;
    let steps = ui.app().session.edits.history.len();
    key(&mut ui, Key::End);
    key(&mut ui, Key::Enter);
    key(&mut ui, Key::Up);
    assert_eq!(draft(&ui), Some(crate::modulation::depth_text(at(1.0))), "Up steps 1%");
    assert!(
        (depth_now(&ui) - at(1.0)).abs() < 1e-6,
        "the step plays: {}",
        depth_now(&ui)
    );
    assert!(sent(&ui), "the engine has it");
    key(&mut ui, Key::PageDown);
    key(&mut ui, Key::Down);
    assert_eq!(
        draft(&ui),
        Some(crate::modulation::depth_text(at(-10.0))),
        "Page Down steps 10%"
    );
    // Ctrl or Cmd with Up and Down takes the same big step, for a keyboard
    // with no Page keys.
    key_with(&mut ui, Key::Up, Modifiers::platform_shortcut());
    assert_eq!(
        draft(&ui),
        Some(crate::modulation::depth_text(at(0.0))),
        "the shortcut and Up steps 10%"
    );
    key_with(&mut ui, Key::Down, Modifiers::platform_shortcut());
    assert_eq!(
        draft(&ui),
        Some(crate::modulation::depth_text(at(-10.0))),
        "the shortcut and Down steps 10%"
    );
    assert!((depth_now(&ui) - at(-10.0)).abs() < 1e-6, "{}", depth_now(&ui));
    key(&mut ui, Key::Enter);
    assert!((depth_now(&ui) - at(-10.0)).abs() < 1e-6, "{}", depth_now(&ui));
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
    assert_eq!(focused(&ui), Some(access::cell(id, Column::Depth)));
    key(&mut ui, Key::Up);
    assert_eq!(ui.app().session.matrix.selected, Some(id));
    assert!(
        ui.app().session.matrix.edit.is_none(),
        "the arrows are the grid's again"
    );
    ui.app_mut().undo();
    assert!((depth_now(&ui) - start).abs() < 1e-6, "one undo takes back every step");

    let steps = ui.app().session.edits.history.len();
    ui.send(Message::Matrix(Event::Select(id, Column::Depth)));
    key(&mut ui, Key::Enter);
    for _ in 0..30 {
        key(&mut ui, Key::PageUp);
    }
    assert_eq!(draft(&ui).as_deref(), Some("+100%"), "kept within 100%");
    assert!((depth_now(&ui) - 1.0).abs() < 1e-6, "played");
    key(&mut ui, Key::Escape);
    assert!((depth_now(&ui) - start).abs() < 1e-6, "Escape takes the steps back");
    assert!(sent(&ui), "and the engine has that");
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");
    assert!(ui.app().session.matrix.edit.is_none());

    // Leaving any other way keeps the last depth heard, as one undo step,
    // even when the text typed after the steps is no depth: only Escape
    // takes steps back (navigator, 2026-12-19).
    ui.send(Message::Matrix(Event::Select(id, Column::Depth)));
    key(&mut ui, Key::Enter);
    key(&mut ui, Key::Up);
    key(&mut ui, Key::Up);
    ui.typewrite("x");
    let typed = draft(&ui).unwrap_or_default();
    assert!(crate::matrix::parse_depth(&typed).is_none(), "no depth: {typed}");
    key(&mut ui, Key::Tab);
    assert!(ui.app().session.matrix.edit.is_none(), "the text is dropped");
    assert!(
        (depth_now(&ui) - at(2.0)).abs() < 1e-6,
        "the steps stay: {}",
        depth_now(&ui)
    );
    // The history's length counts the step undone above, which this one
    // replaces, so one undo shows the steps were one step.
    ui.app_mut().undo();
    assert!((depth_now(&ui) - start).abs() < 1e-6, "one undo takes back both steps");
}
