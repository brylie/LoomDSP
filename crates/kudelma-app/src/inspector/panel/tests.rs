use super::*;
use crate::Message;
use crate::patch_info::{Message as Info, authors_part, tags_part};
use crate::ui_test::Ui;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{input, output, param};
use kudelma_modules::{clock, filter, fx, gate, lfo, osc};
use kudelma_ui_core::{Key, Modifiers};

/// The example patch with nothing selected, so the inspector shows patch
/// info, drawn by the runtime.
fn patch_info() -> Ui {
    let mut ui = Ui::open("../../examples/dev/blank-info.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let _ = ui.redraw();
    assert!(ui.app().inspector_ours(), "patch info is the runtime's");
    ui
}

/// The first module of the example patch.
fn first_module(ui: &Ui) -> u32 {
    ui.app()
        .session
        .controller
        .graph()
        .nodes()
        .map(|(id, _)| id.0)
        .min()
        .expect("the example patch has modules")
}

/// The centre of the runtime's part `id`, as last laid out.
fn centre(ui: &mut Ui, id: &UiId) -> kudelma_ui_core::Point {
    ui.lay_out_panels();
    let at = ui.runtime().bounds(id).unwrap_or_else(|| panic!("no part {id}"));
    kudelma_ui_core::Point::new(at.x + at.width / 2.0, at.y + at.height / 2.0)
}

/// Presses and releases the pointer at `at`.
fn click(ui: &mut Ui, at: kudelma_ui_core::Point) {
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
}

/// The inspector's panel draws every variant, a sub-patch's included, and
/// none of the other tabs, which have panels of their own.
#[test]
fn the_runtime_draws_every_variant_and_no_other_tab() {
    let mut ui = nested_patch_info();
    ui.lay_out_panels();
    assert!(ui.runtime().bounds(&tags_part()).is_some(), "patch info is laid out");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![SUB_PATCH])));
    let _ = ui.redraw();
    assert!(ui.app().inspector_ours(), "a sub-patch's inspector is the runtime's");
    ui.lay_out_panels();
    assert!(
        ui.runtime()
            .bounds(&ids::part(&ids::panel(SUB_PATCH), "name"))
            .is_some()
    );

    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    ui.send(Message::Matrix(crate::MatrixEvent::Tab(Tab::Matrix)));
    assert!(!ui.app().inspector_ours(), "the matrix tab shows, not the inspector");
    ui.lay_out_panels();
    assert!(
        ui.runtime().bounds(&tags_part()).is_none(),
        "the runtime draws no column"
    );
}

/// The sub-patch tile of the nested example patch.
const SUB_PATCH: u32 = 2;

/// The nested example patch with nothing selected.
fn nested_patch_info() -> Ui {
    let mut ui = Ui::open("nested-subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let _ = ui.redraw();
    assert!(ui.app().inspector_ours(), "patch info is the runtime's");
    ui
}

/// The root panel's fill still passes a press on to the canvas and to the
/// tabs above the column: the slot takes only its own room.
#[test]
fn the_canvas_and_the_tabs_still_take_presses() {
    let mut ui = patch_info();
    let module = first_module(&ui);
    let control = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(module))
        .and_then(|node| node.descriptor.params.first())
        .map(|param| param.name)
        .expect("a module with a parameter");
    let at = ui.control(module, control);
    click(&mut ui, at);
    assert!(
        ui.app().session.selection.contains(&module),
        "the canvas took the press"
    );

    ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
    let _ = ui.redraw();
    let _ = ui.click_text("Matrix");
    assert_eq!(ui.app().right_tab, Tab::Matrix, "the tab took the press");
}

/// Typing a tag and pressing Enter adds it, and its remove button takes
/// it away again: one tag for one press, from the pointer or a screen
/// reader (patch-metadata.md, Patch info).
#[test]
fn a_tag_is_added_and_removed_once() {
    let mut ui = patch_info();
    ui.focus(&tags_part());
    let _ = ui.typewrite("drone, dark");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.app().session.document.info().tags, ["drone", "dark"]);
    assert_eq!(ui.app().session.patch_info.tag_draft, "");

    let remove = |tag: &str| ids::part(&ids::part(&ids::patch(), "tag").with(tag), "remove");
    let at = centre(&mut ui, &remove("drone"));
    click(&mut ui, at);
    assert_eq!(ui.app().session.document.info().tags, ["dark"], "one press, one tag");

    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    ui.a11y_action(&remove("dark"), accesskit::Action::Click);
    assert!(
        ui.app().session.document.info().tags.is_empty(),
        "a screen reader's Click removes it"
    );
}

/// The Authors box (ui-layer.md, section 8, rule 7): Enter inserts a line
/// break, the box keeps what was typed while it has focus, the stored
/// authors are tidied, and once focus leaves the box shows them. Patch
/// info's box makes no undo step.
#[test]
fn the_authors_box_keeps_its_draft_until_focus_leaves() {
    let mut ui = patch_info();
    let steps = ui.app().session.edits.history.len();
    ui.focus(&authors_part());
    let _ = ui.typewrite("Ada");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.typewrite("Sam");
    assert_eq!(ui.app().session.patch_info.authors, "Ada\n\nSam", "as typed");
    assert_eq!(ui.app().session.document.info().authors, ["Ada", "Sam"], "tidied");
    assert_eq!(ui.focused_field(), Some(authors_part()), "Enter kept the focus");

    // Focus leaving, with a press on the Tags field, shows the stored list.
    let at = centre(&mut ui, &tags_part());
    click(&mut ui, at);
    assert_eq!(ui.focused_field(), Some(tags_part()));
    assert_eq!(ui.app().session.patch_info.authors, "Ada\nSam");
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");
}

/// Undo in the Authors box undoes the typing in the box and never reaches
/// the patch's history (undo.md, What is not undoable, Root Patch info).
#[test]
fn undo_in_the_authors_box_undoes_its_typing_not_the_patch() {
    let mut ui = patch_info();
    let step = ui.app().session.edits.history.undo_step().map(|s| s.name().to_owned());
    let steps = ui.app().session.edits.history.len();
    ui.focus(&authors_part());
    let _ = ui.typewrite("Ada");
    let _ = ui.tap(Key::Character('z'), Modifiers::platform_shortcut());
    assert_ne!(ui.app().session.patch_info.authors, "Ada", "the box undid its typing");
    assert_eq!(ui.focused_field(), Some(authors_part()), "the box keeps the focus");
    assert_eq!(ui.app().session.edits.history.len(), steps, "no patch undo step");
    assert_eq!(
        ui.app().session.edits.history.undo_step().map(|s| s.name().to_owned()),
        step,
        "the patch's history is untouched"
    );
}

/// Alt+Enter (Option+Return) in the Authors box types a line break, as
/// Enter does, and opens no menu: a field has no menu here, so the menu
/// key that Alt+Enter is on the canvas stays out of it (ui-layer.md,
/// section 6, rule 13).
#[test]
fn alt_enter_in_the_authors_box_types_a_line_break() {
    let mut ui = patch_info();
    ui.focus(&authors_part());
    let _ = ui.typewrite("Ada");
    let _ = ui.tap(Key::Enter, Modifiers::ALT);
    let _ = ui.typewrite("Sam");
    assert_eq!(ui.app().session.patch_info.authors, "Ada\nSam");
    assert_eq!(ui.focused_field(), Some(authors_part()), "the box keeps the focus");
    assert!(ui.app().overlays.tile_menu().is_none(), "no menu opened");
}

/// A screen reader's SetValue on the Authors box takes the path focus
/// leaving takes: the stored authors are tidied and shown at once, with
/// no undo step.
#[test]
fn a_screen_readers_set_value_on_the_authors_is_stored_and_shown() {
    let mut ui = patch_info();
    let steps = ui.app().session.edits.history.len();
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    ui.a11y_set_value(&authors_part(), " Ada\n\nSam\nada");
    assert_eq!(ui.app().session.document.info().authors, ["Ada", "Sam"]);
    assert_eq!(ui.app().session.patch_info.authors, "Ada\nSam");
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");
}

/// The column scrolls with the wheel over it when patch info is taller
/// than the window leaves it.
#[test]
fn the_wheel_scrolls_the_column() {
    let mut ui = patch_info();
    ui.resize(900.0, 260.0);
    let _ = ui.redraw();
    let column = ids::patch();
    let at = centre(&mut ui, &authors_part());
    let _ = ui.move_to(at);
    let before = ui.runtime().scroll_offset(&column).expect("the column scrolls");
    let _ = ui.step(
        &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Scrolled(
            kudelma_ui_core::ScrollDelta::Lines { x: 0.0, y: -6.0 },
        ))],
    );
    let after = ui.runtime().scroll_offset(&column).expect("the column scrolls");
    // The offset, then the most it can be.
    assert!(after.0 > before.0, "it scrolled: {before:?} to {after:?}");
}

/// A selection that replaces what the column shows while the focus is in
/// it leaves no focus on a part that went, and a tag being typed is added,
/// since leaving the Tags field by any means adds it (Brylie's decision,
/// 2026-11-25). Each variant is the runtime's since row 4d.3.
#[test]
fn a_selection_that_replaces_the_column_drops_the_focus_it_had() {
    let mut ui = nested_patch_info();
    ui.focus(&tags_part());
    let _ = ui.typewrite("half");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![SUB_PATCH])));
    let _ = ui.redraw();
    assert!(
        ui.app()
            .focus
            .as_ref()
            .is_none_or(|focus| !focus.is_under(&ids::patch())),
        "the app's copy of the focus left patch info"
    );
    assert_eq!(ui.app().session.patch_info.tag_draft, "", "the draft is done with");
    // The nested example has tags of its own; the typed one comes last.
    assert_eq!(
        ui.app().session.document.info().tags.last().map(String::as_str),
        Some("half"),
        "and added"
    );
}

/// Under an overlay the column is drawn but inert: a click on one of its
/// buttons does nothing (ui-layer.md, section 7, rule 24).
#[test]
fn under_an_overlay_the_column_takes_no_click() {
    let mut ui = patch_info();
    ui.send(Message::PatchInfo(Info::ChooseLicence));
    let _ = ui.redraw();
    let shortcuts = ids::part(&ids::patch(), "shortcuts");
    assert!(ui.app().inspector_click(&shortcuts).is_none());
    assert!(ui.app().inspector_stops().is_empty());

    // A real press on Keyboard shortcuts, under the chooser, opens nothing:
    // the routing, not only the guard.
    let at = centre(&mut ui, &shortcuts);
    click(&mut ui, at);
    assert!(ui.app().overlays.help.is_none(), "no shortcut help opened");
    assert!(ui.app().overlays.chooser.is_some(), "the chooser stays open");
}

/// Patch info with the tags `tags`, nothing selected.
fn with_tags(tags: &[&str]) -> Ui {
    let mut ui = patch_info();
    ui.app_mut()
        .session
        .document
        .edit_info(|info| info.tags = tags.iter().map(ToString::to_string).collect());
    let _ = ui.redraw();
    ui
}

/// The runtime's focus now.
fn focused(ui: &Ui) -> Option<UiId> {
    ui.runtime().focused().cloned()
}

/// Presses Tab, or Shift+Tab when `back`.
fn tab(ui: &mut Ui, back: bool) {
    let shift = if back { Modifiers::SHIFT } else { Modifiers::NONE };
    let _ = ui.tap(Key::Tab, shift);
}

/// Every control of patch info is in the Tab order, top to bottom as it is
/// laid out (WCAG 2.2, SC 2.4.3; Brylie's decision, 2026-11-25): Authors,
/// each credit's Name, Work, Link, and Remove, Add credit, the tags as one
/// stop, the Tags field, Choose, Keyboard shortcuts, then
/// the bar. Back from Authors, the tab list, then the canvas's last tile.
#[test]
fn tab_walks_patch_info_top_to_bottom() {
    use crate::patch_info::{credits, tag_remove_id};
    let mut ui = with_tags(&["drone", "dark", "slow"]);
    ui.send(Message::PatchInfo(Info::AddCredit));
    let _ = ui.redraw();
    let _ = ui.typewrite("Ada");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    // Tall enough to lay out every part without scrolling.
    ui.resize(1200.0, 1600.0);
    let _ = ui.redraw();
    let patch = ids::patch();
    let order = [
        authors_part(),
        credits::field_id(0, credits::Field::Name),
        credits::field_id(0, credits::Field::Work),
        credits::field_id(0, credits::Field::Link),
        credits::remove_id(0),
        credits::add_id(),
        tag_remove_id("drone"),
        tags_part(),
        ids::part(&patch, "choose_licence"),
        ids::part(&patch, "shortcuts"),
    ];
    ui.lay_out_panels();
    let tops: Vec<f32> = order
        .iter()
        .map(|id| ui.runtime().bounds(id).expect("laid out").y)
        .collect();
    assert!(
        tops.windows(2).all(|pair| pair[0] < pair[1]),
        "laid out top to bottom: {tops:?}"
    );

    ui.focus(&authors_part());
    for id in &order[1..] {
        tab(&mut ui, false);
        assert_eq!(focused(&ui).as_ref(), Some(id));
    }
    // On to the bar, or the top run when the bar has no stop, and back.
    let (bar, top) = (ui.app().bar_stops(), ui.app().top_stops());
    tab(&mut ui, false);
    assert_eq!(focused(&ui).as_ref(), bar.first().or(top.first()), "on past the column");
    tab(&mut ui, true);
    assert_eq!(focused(&ui).as_ref(), order.last(), "and back");
    for id in order[..order.len() - 1].iter().rev() {
        tab(&mut ui, true);
        assert_eq!(focused(&ui).as_ref(), Some(id));
    }
    // Before the first, the tab list, one stop before its panel (the
    // WAI-ARIA Tabs pattern; plan 3.2, row 4e), then the canvas's last
    // tile, as reading order goes (Brylie's decision, 2026-11-29).
    tab(&mut ui, true);
    assert_eq!(
        focused(&ui),
        Some(crate::tabs::tab_id(crate::matrix::Tab::Inspector)),
        "back to the tab list"
    );
    tab(&mut ui, true);
    assert_eq!(focused(&ui), Some(crate::canvas::canvas_id()), "back into the canvas");
    let last = ui.app().session.scene.reading_order().last().map(|tile| tile.id);
    assert_eq!(
        ui.app().session.selection.iter().copied().next(),
        last,
        "on its last tile"
    );
}

/// The tags are one stop, a toolbar named "Tags" (the WAI-ARIA toolbar
/// pattern, as in Your patches): Left and Right move and stop at the ends,
/// Home and End go to them, and Tab comes back to the tag last focused.
/// Each remove button keeps its own name.
#[test]
fn the_tags_are_one_toolbar_stop() {
    use crate::patch_info::{tag_remove_id, tags_toolbar_id};
    let mut ui = with_tags(&["drone", "dark", "slow"]);
    let press = |ui: &mut Ui, named: Key| {
        let _ = ui.tap(named, Modifiers::NONE);
    };
    ui.focus(&authors_part());
    tab(&mut ui, false);
    assert_eq!(focused(&ui), Some(crate::patch_info::credits::add_id()));
    tab(&mut ui, false);
    assert_eq!(focused(&ui), Some(tag_remove_id("drone")));
    press(&mut ui, Key::Left);
    assert_eq!(focused(&ui), Some(tag_remove_id("drone")), "Left stops at the first");
    press(&mut ui, Key::Right);
    assert_eq!(focused(&ui), Some(tag_remove_id("dark")));
    press(&mut ui, Key::End);
    assert_eq!(focused(&ui), Some(tag_remove_id("slow")));
    press(&mut ui, Key::Right);
    assert_eq!(focused(&ui), Some(tag_remove_id("slow")), "Right stops at the last");
    press(&mut ui, Key::Home);
    press(&mut ui, Key::Right);
    tab(&mut ui, false);
    assert_eq!(focused(&ui), Some(tags_part()), "Tab leaves the tags");
    tab(&mut ui, true);
    assert_eq!(
        focused(&ui),
        Some(tag_remove_id("dark")),
        "back to the tag last focused"
    );

    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let toolbar = tree.node_by_id(&tags_toolbar_id());
    assert_eq!(toolbar.role(), accesskit::Role::Toolbar);
    assert_eq!(toolbar.name(), Some("Tags"));
    let remove = tree.node_by_id(&tag_remove_id("dark"));
    assert_eq!(remove.name(), Some("Remove tag dark"));
}

/// Removing the focused tag moves the focus to the next tag, or the
/// previous at the end, or the Tags field once none are left, and the
/// tags' Tab stop never lands on a tag that went.
#[test]
fn removing_the_focused_tag_keeps_the_keyboards_place() {
    use crate::patch_info::tag_remove_id;
    let mut ui = with_tags(&["drone", "dark", "slow"]);
    let enter = |ui: &mut Ui| {
        let _ = ui.tap(Key::Enter, Modifiers::NONE);
    };
    ui.focus(&authors_part());
    tab(&mut ui, false);
    assert_eq!(focused(&ui), Some(crate::patch_info::credits::add_id()));
    tab(&mut ui, false);
    let _ = ui.tap(Key::Right, Modifiers::NONE);
    enter(&mut ui);
    assert_eq!(ui.app().session.document.info().tags, ["drone", "slow"]);
    assert_eq!(focused(&ui), Some(tag_remove_id("slow")), "the next tag");
    enter(&mut ui);
    assert_eq!(focused(&ui), Some(tag_remove_id("drone")), "the previous, at the end");
    assert_eq!(ui.app().session.patch_info.last_tag.as_deref(), Some("drone"));
    enter(&mut ui);
    assert!(ui.app().session.document.info().tags.is_empty());
    assert_eq!(focused(&ui), Some(tags_part()), "the Tags field, once none are left");
    assert!(
        ui.app()
            .inspector_stops()
            .iter()
            .all(|stop| !stop.is_under(&crate::patch_info::tags_toolbar_id())),
        "no stop for a tag that went"
    );
}

/// Escape on one of patch info's buttons gives the keys back to the
/// canvas, as from the toolbar.
#[test]
fn escape_on_a_button_returns_to_the_canvas() {
    let mut ui = patch_info();
    ui.focus(&authors_part());
    tab(&mut ui, false);
    assert_eq!(focused(&ui), Some(crate::patch_info::credits::add_id()));
    tab(&mut ui, false);
    assert_eq!(focused(&ui), Some(tags_part()));
    tab(&mut ui, false);
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&ui), None, "the column let the focus go");
}

/// Every node patch info gives has a role, every part but text has a name,
/// every part that acts offers its action and lies in the column, and
/// each part keeps its UI ID.
#[test]
fn patch_infos_nodes_are_named_and_placed() {
    let mut ui = with_tags(&["drone"]);
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let patch = ids::patch();
    let column = tree.node_by_id(&patch);
    assert_eq!(column.name(), Some("Patch"));
    assert_eq!(
        column.role(),
        accesskit::Role::ScrollView,
        "a scroll view (section 7, rule 28)"
    );
    let left = column.bounds().expect("the column has bounds").x0;
    let parts = tree.parts_under(&patch);
    for id in &parts {
        let node = tree.node_by_id(id);
        // A field's text runs are its text, for a screen reader's caret.
        if node.role() == accesskit::Role::TextRun {
            continue;
        }
        if node.role() == accesskit::Role::Label {
            assert!(node.value().is_some_and(|text| !text.is_empty()), "{id} says its words");
            continue;
        }
        assert!(node.name().is_some_and(|name| !name.is_empty()), "{id} has a name");
        if node.role() == accesskit::Role::Button {
            assert!(node.offers(accesskit::Action::Click), "{id} can be pressed");
            let bounds = node.bounds().expect("a button has bounds");
            assert!(bounds.x0 >= left - 0.5, "{id} lies in the column");
        }
    }
    let part = |key: &'static str| ids::part(&patch, key);
    for id in [
        part("name"),
        authors_part(),
        crate::patch_info::tag_remove_id("drone"),
        tags_part(),
        part("licence"),
        part("choose_licence"),
        part("hint"),
        part("shortcuts"),
    ] {
        assert!(parts.contains(&id), "{id} is reported");
    }
    assert_eq!(
        tree.node_by_id(&authors_part()).role(),
        accesskit::Role::MultilineTextInput
    );
}

/// A press on Keyboard shortcuts opens the shortcut help: the column's
/// buttons take a real pointer's click.
#[test]
fn a_press_on_keyboard_shortcuts_opens_help() {
    let mut ui = patch_info();
    let at = centre(&mut ui, &ids::part(&ids::patch(), "shortcuts"));
    click(&mut ui, at);
    assert!(ui.app().overlays.help.is_some(), "the shortcut help opened");
}

/// In learn mode, a parameter's Learn button is on its mapping line,
/// `<row>/midi/line/learn`, with no mapping yet and once mapped, so its ID
/// does not move when a mapping is made; Options and × join it there.
#[test]
fn learn_stays_on_the_mapping_line_with_and_without_a_mapping() {
    let mut ui = Ui::open("modulation.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    let _ = ui.redraw();
    assert!(ui.app().inspector_ours(), "a module's inspector is the runtime's");
    let row = ids::row(4, ids::Kind::Param, "cutoff");
    let line = ids::part(&row, "midi/line");
    let learn = ids::part(&row, "midi/line/learn");
    ui.lay_out_panels();
    assert!(ui.runtime().bounds(&learn).is_some(), "Learn with no mapping");
    assert!(ui.runtime().bounds(&ids::part(&row, "midi/line/remove")).is_none());

    ui.app_mut()
        .session
        .controller
        .map_midi_named(
            kudelma_core::MidiControl {
                channel: 0,
                controller: 74,
            },
            kudelma_core::ModuleId(4),
            "cutoff",
        )
        .unwrap();
    ui.send(Message::Tick);
    let _ = ui.redraw();
    ui.lay_out_panels();
    for part in [
        learn,
        ids::part(&row, "midi/line/options"),
        ids::part(&row, "midi/line/remove"),
    ] {
        let at = ui.runtime().bounds(&part).unwrap_or_else(|| panic!("{part} is drawn"));
        let on_line = ui.runtime().bounds(&line).expect("the line");
        assert!(
            at.y >= on_line.y - 0.5 && at.y + at.height <= on_line.y + on_line.height + 0.5,
            "{part} is on the line"
        );
    }
}

/// A module's column taller than the window scrolls with the wheel, and
/// its rows' nodes move with the rows (section 7, rule 7); the column's
/// node is as tall as what shows, not as what it holds, so a screen reader
/// does not take rows out of view as visible.
#[test]
fn a_modules_column_scrolls_its_rows_and_says_what_shows() {
    let mut ui = Ui::open("subtractive.ron");
    ui.resize(900.0, 420.0);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let column = ids::panel(4);
    // The first parameter row, so it shows before the scroll. Text is set
    // in the system's fonts, so the description above it wraps differently
    // on each OS; a lower row can start just past the window's edge.
    let row = ids::row(4, ids::Kind::Param, "cutoff");
    let tree = ui.a11y_tree();
    let shown = tree.node_by_id(&column).bounds().expect("the column's bounds");
    let before = tree.node_by_id(&row).bounds().expect("the row's bounds");
    assert!(before.height() > 0.0, "the row shows before the scroll: {before:?}");
    ui.lay_out_panels();
    let (_, most) = ui.runtime().scroll_offset(&column).expect("the column scrolls");
    assert!(most > 0.0, "the rows are taller than the window leaves them");
    let slot = ui.runtime().bounds(&column).expect("the column is laid out");
    let scale = f64::from(ui.app().window_scale);
    assert!(
        (shown.height() - f64::from(slot.height) * scale).abs() < 1.0,
        "the column's node is as tall as what shows: {shown:?} {slot:?}"
    );

    let at = centre(&mut ui, &ids::part(&ids::panel(4), "description"));
    let _ = ui.move_to(at);
    let _ = ui.step(
        &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Scrolled(
            kudelma_ui_core::ScrollDelta::Lines { x: 0.0, y: -3.0 },
        ))],
    );
    let _ = ui.redraw();
    let after = ui.a11y_tree().node_by_id(&row).bounds().expect("the row's bounds");
    assert!(
        after.y0 < before.y0,
        "the row's node moved up with the row: {before:?} to {after:?}"
    );
}

/// A screen reader's SetValue on a row's value field commits the value as
/// one undo step: it goes to the app's item, not the runtime's field,
/// which would only make a draft of it.
#[test]
fn a_screen_readers_set_value_on_a_value_field_commits_one_step() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let row = ids::row(4, ids::Kind::Param, "cutoff");
    let field = ids::part(&row, "value");
    let steps = ui.app().session.edits.history.len();
    ui.a11y_set_value(&field, "1234");
    let node = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(4))
        .unwrap();
    let value = node.params[param!(filter::SVF, "cutoff").index()];
    assert!((value - 1234.0).abs() < 1.0, "committed: {value}");
    assert!(ui.app().session.value_draft.is_none(), "no draft left");
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
}

/// Two screen reader Increments on an inspector slider in quick turn, then
/// only time passing: the runtime wakes at the group's deadline, the group
/// ends, and the two steps are one undo step (section 7, rule 6).
#[test]
fn a_screen_readers_slider_steps_end_with_time_alone() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let slider = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
    let steps = ui.app().session.edits.history.len();
    ui.a11y_action(&slider, accesskit::Action::Increment);
    ui.a11y_action(&slider, accesskit::Action::Increment);
    assert_eq!(ui.app().session.edits.history.len(), steps, "the group is still open");
    let heard = ui.wake_after(std::time::Duration::from_millis(600));
    let ends = heard.iter().filter(|m| matches!(m, Message::SliderReleased)).count();
    assert_eq!(ends, 1, "one End: {heard:?}");
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
}

/// Leaving the Tags field adds what is typed, by a press elsewhere or by
/// Tab, as Enter does; Escape drops it (Brylie's decision, 2026-11-25).
#[test]
fn leaving_the_tags_field_adds_the_typed_tag_and_escape_drops_it() {
    let mut ui = patch_info();
    ui.focus(&tags_part());
    let _ = ui.typewrite("drone");
    let _ = ui.tap(Key::Tab, Modifiers::NONE);
    assert_eq!(ui.app().session.document.info().tags, ["drone"], "Tab adds it");

    ui.focus(&tags_part());
    let _ = ui.typewrite("dark");
    let at = centre(&mut ui, &authors_part());
    click(&mut ui, at);
    assert_eq!(
        ui.app().session.document.info().tags,
        ["drone", "dark"],
        "a press elsewhere adds it"
    );

    ui.focus(&tags_part());
    let _ = ui.typewrite("slow");
    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(
        ui.app().session.document.info().tags,
        ["drone", "dark"],
        "Escape drops it"
    );
    assert_eq!(ui.app().session.patch_info.tag_draft, "");
}

/// A sub-patch's inspector on the runtime (plan 3.2, row 4d.3): the Mode
/// select changes the mode, a layer's members are rows of
/// `<t>/members/<member>` with Up turned off on the first and Down on the
/// last, Copies sets a stack's count, and a spread's slider moves it as one
/// undo step.
#[test]
fn the_sub_patch_mode_rows_act() {
    let mut ui = nested_patch_info();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![SUB_PATCH])));
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let panel = ids::panel(SUB_PATCH);
    let mode = |ui: &Ui| match ui.app().inspector_model() {
        crate::inspector::Inspector::SubPatch(s) => s.mode,
        _ => panic!("a sub-patch's inspector"),
    };
    let layer = kudelma_patch::Mode::ALL
        .iter()
        .position(|m| *m == kudelma_patch::Mode::Layer)
        .expect("a layer mode");
    let chose = ui
        .app()
        .inspector_chose(&ids::part(&panel, "mode"), layer)
        .expect("a choice");
    ui.send(chose);
    let _ = ui.redraw();
    assert_eq!(mode(&ui), kudelma_patch::Mode::Layer);
    let crate::inspector::Inspector::SubPatch(sub) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    let members = ids::part(&panel, "members");
    let tree = ui.a11y_tree();
    let first = members.clone().with(sub.members[0].id);
    assert!(
        tree.node_by_id(&first.clone().with("up")).is_disabled(),
        "the first can't go up"
    );
    let last = members.with(sub.members.last().unwrap().id);
    assert!(
        tree.node_by_id(&last.with("down")).is_disabled(),
        "the last can't go down"
    );

    let stack = kudelma_patch::Mode::ALL
        .iter()
        .position(|m| *m == kudelma_patch::Mode::Stack)
        .expect("a stack mode");
    ui.send(ui.app().inspector_chose(&ids::part(&panel, "mode"), stack).unwrap());
    ui.send(ui.app().inspector_chose(&ids::part(&panel, "copies"), 2).unwrap());
    let _ = ui.redraw();
    let crate::inspector::Inspector::SubPatch(sub) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    assert_eq!(sub.copies, 3, "the third option is three copies");
    // The fixture exposes the filter's cutoff, so stack mode spreads it.
    let spread = sub.spread.first().expect("an exposed item to spread");
    let id = ids::part(&panel, "spread").with(spread.name.as_str());
    let steps = ui.app().session.edits.history.len();
    let before = spread.amount;
    ui.a11y_action(&id, accesskit::Action::Increment);
    let _ = ui.wake_after(std::time::Duration::from_millis(600));
    let crate::inspector::Inspector::SubPatch(sub) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    assert!(sub.spread[0].amount > before, "the spread moved");
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
}

/// A sub-patch's name field takes typing as a draft and Enter applies it,
/// and its Authors box is a multi-line text input whose SetValue, with no
/// focus, is saved and shown at once as one undo step.
#[test]
fn the_sub_patch_name_and_authors_are_runtime_fields() {
    let mut ui = nested_patch_info();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![SUB_PATCH])));
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let name = ids::part(&ids::panel(SUB_PATCH), "name");
    // The name the patch holds, not the one being typed.
    let stored = |ui: &Ui| {
        ui.app()
            .session
            .hierarchy
            .tile_name(kudelma_core::ModuleId(SUB_PATCH))
            .unwrap_or_default()
    };
    let before = stored(&ui);
    ui.focus(&name);
    let _ = ui.tap(Key::End, Modifiers::NONE);
    let _ = ui.typewrite("X");
    assert_eq!(stored(&ui), before, "typing is only a draft");
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(stored(&ui), format!("{before}X"), "Enter saved the name");
    let crate::inspector::Inspector::SubPatch(sub) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    assert!(sub.name.ends_with('X'), "renamed: {}", sub.name);

    ui.unfocus_all();
    let authors = crate::patch_info::part_authors_id(SUB_PATCH);
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&authors).role(), accesskit::Role::MultilineTextInput);
    let steps = ui.app().session.edits.history.len();
    ui.a11y_set_value(&authors, " Ada\n\nSam");
    let crate::inspector::Inspector::SubPatch(sub) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    assert_eq!(sub.authors, ["Ada", "Sam"]);
    assert_eq!(
        ui.app().session.patch_info.part_authors(SUB_PATCH),
        Some("Ada\nSam"),
        "shown at once"
    );
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
}

/// The general check of the inspector's column, as the runtime gives its
/// nodes (plan 3.2, row 4d), for what is selected now: every role is one
/// section 7's table allows; a check box and a switch say on or off, a
/// select its choice, a slider its number, a field its text; every operable
/// part that is on offers its action; every part but text and a field's runs
/// has a name; every part with bounds has a size and lies inside the column;
/// and the column is a scroll view that cuts its parts' bounds (section 7,
/// rule 28). Returns the kind of inspector shown, or `None` when it is empty.
fn check_column(ui: &mut Ui, at: &str) -> Option<&'static str> {
    use crate::inspector::Inspector;
    use accesskit::{Action, Role};
    /// The roles section 7's table allows in the inspector's column.
    const ALLOWED_ROLES: [Role; 13] = [
        Role::Group,
        Role::Label,
        Role::Button,
        Role::CheckBox,
        Role::Switch,
        Role::ComboBox,
        Role::Slider,
        Role::SpinButton,
        Role::TextInput,
        Role::MultilineTextInput,
        Role::Toolbar,
        Role::TextRun,
        Role::ScrollView,
    ];
    let _ = ui.redraw();
    let kind = match ui.app().inspector_model() {
        Inspector::Patch(_) => "patch",
        Inspector::Several(_) => "several",
        Inspector::PanelItem(_) => "panel-item",
        Inspector::PanelItems(_) => "panel-items",
        Inspector::Port(_) => "port",
        Inspector::Module(_) => "module",
        Inspector::Unknown(_) => "unknown",
        Inspector::Slot(_) => "slot",
        Inspector::SubPatch(_) => "sub-patch",
        Inspector::Empty => return None,
    };
    let tree = ui.a11y_tree();
    let inspector = inspector_id();
    let parts = tree.parts_under(&inspector);
    // The column's node: the scroll container under the panel.
    let column = parts
        .iter()
        .find(|id| id.keys().len() == inspector.keys().len() + 1)
        .unwrap_or_else(|| panic!("{at} {kind}: the column's node"));
    let column = tree.node_by_id(column);
    assert_eq!(
        column.role(),
        Role::ScrollView,
        "{at} {kind}: the column is a scroll view"
    );
    let shown = column.bounds().expect("the column's bounds");
    for id in &parts {
        let node = tree.node_by_id(id);
        let role = node.role();
        assert!(ALLOWED_ROLES.contains(&role), "{at} {kind}: {id} is a {role:?}");
        match role {
            Role::CheckBox | Role::Switch => {
                assert!(node.toggled().is_some(), "{at}: {id} says on or off");
            }
            Role::ComboBox => assert!(node.value().is_some(), "{at}: {id} says its choice"),
            Role::Slider | Role::SpinButton => assert!(node.number().is_some(), "{at}: {id} says its number"),
            Role::TextInput | Role::MultilineTextInput => {
                assert!(node.value().is_some(), "{at}: {id} says its text");
            }
            _ => {}
        }
        let operable = matches!(role, Role::Button | Role::CheckBox | Role::Switch);
        if operable && !node.is_disabled() {
            assert!(node.offers(Action::Click), "{at}: {id} can be pressed");
        }
        if matches!(role, Role::Slider | Role::SpinButton) && !node.is_disabled() {
            assert!(node.offers(Action::Increment), "{at}: {id} steps");
        }
        if !matches!(role, Role::Label | Role::TextRun) {
            assert!(
                node.name().is_some_and(|name| !name.is_empty()),
                "{at}: {id} has a name"
            );
        }
        if let Some(bounds) = node.bounds().filter(|_| role != Role::TextRun) {
            // A part scrolled out of view is cut to nothing both ways
            // (section 7, rule 28); one squeezed to nothing one way is
            // a layout bug.
            let (wide, tall) = (bounds.width() > 0.0, bounds.height() > 0.0);
            assert!(wide == tall, "{at}: {id} has a size both ways: {bounds:?} in {shown:?}");
            // Cut by the column as drawn: inside it both ways.
            assert!(
                bounds.x0 >= shown.x0 - 0.5
                    && bounds.x1 <= shown.x1 + 0.5
                    && bounds.y0 >= shown.y0 - 0.5
                    && bounds.y1 <= shown.y1 + 0.5,
                "{at}: {id} lies inside the column: {bounds:?} {shown:?}"
            );
        }
    }
    Some(kind)
}

/// The example patches, sorted by name.
fn example_patches() -> Vec<String> {
    let folders = ["../../patch-library/patches", "../../examples/held"].iter();
    let files = folders.flat_map(|folder| std::fs::read_dir(folder).expect("the example patches"));
    let names = files.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
    let mut patches: Vec<String> = names.collect();
    patches.retain(|name| name.ends_with(".ron"));
    patches.sort();
    patches
}

/// Opens `patch` and calls `visit` with each selection the column can
/// show: nothing, two tiles, each tile alone, and inside each sub-patch
/// each of its port tiles and its own modules. The selections are counted
/// from 0 in that order, and only those `wanted` are made and visited, so
/// a large patch can be spread over several tests.
fn walk_selections(patch: &str, wanted: &dyn Fn(usize) -> bool, visit: &mut dyn FnMut(&mut Ui)) {
    let mut ui = Ui::open(patch);
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let tiles: Vec<u32> = ui.app().ui_snapshot().tiles.iter().map(|tile| tile.id).collect();
    let mut count = 0;
    let mut select = |ui: &mut Ui, tiles: Vec<u32>, visit: &mut dyn FnMut(&mut Ui)| {
        if wanted(count) {
            ui.send(Message::Canvas(CanvasEvent::Select(tiles)));
            visit(ui);
        }
        count += 1;
    };
    select(&mut ui, Vec::new(), visit);
    if tiles.len() > 1 {
        select(&mut ui, tiles[..2].to_vec(), visit);
    }
    for &tile in &tiles {
        select(&mut ui, vec![tile], visit);
        // Inside a sub-patch: its port tiles and its own modules.
        let session = &ui.app().session;
        let tile_kind = session
            .hierarchy
            .tile(session.controller.graph(), kudelma_core::ModuleId(tile));
        if matches!(tile_kind, Some(kudelma_patch::Tile::Instance(_))) {
            ui.send(Message::Canvas(CanvasEvent::Select(vec![tile])));
            ui.send(Message::OpenTile(tile));
            let inner: Vec<u32> = ui.app().ui_snapshot().tiles.iter().map(|tile| tile.id).collect();
            for inside in inner {
                select(&mut ui, vec![inside], visit);
            }
            ui.send(Message::Canvas(CanvasEvent::Select(Vec::new())));
            ui.app_mut().show_level(&kudelma_patch::ModulePath::root());
        }
    }
}

/// Opens Subtractive with an unknown module added, which no example patch
/// has, and selects it.
fn with_an_unknown_module() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let missing = kudelma_core::ModuleId(100);
    ui.app_mut()
        .session
        .controller
        .add_unknown_with_id(
            missing,
            kudelma_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: std::collections::BTreeMap::from([("amount".into(), kudelma_core::SavedValue::Number(0.5))]),
                ranges: std::collections::BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: vec!["amount".into()],
            },
        )
        .unwrap();
    ui.app_mut().commit();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![missing.0])));
    ui
}

/// The test parts [`every_inspector_node_is_named_placed_and_acts`] spreads
/// the example patches over.
const PATCH_PARTS: usize = 6;

/// The size of file from which an example patch is large: it has so many
/// tiles that its selections, not the patch, are spread over the parts.
const LARGE_PATCH: u64 = 16 * 1024;

/// True if the example patch `patch` is over [`LARGE_PATCH`].
fn is_large(patch: &str) -> bool {
    let file = std::fs::metadata(crate::ui_test::example_path(patch));
    file.expect("the example patch").len() > LARGE_PATCH
}

/// [`check_column`] for every selection [`walk_selections`] makes in the
/// example patches that are not large and fall in part `part`: those whose
/// place in the sorted list leaves `part` over when divided by
/// [`PATCH_PARTS`].
fn check_example_patches(part: usize) {
    for (index, patch) in example_patches().iter().enumerate() {
        if index % PATCH_PARTS == part && !is_large(patch) {
            walk_selections(patch, &|_| true, &mut |ui| {
                check_column(ui, patch);
            });
        }
    }
}

/// [`check_column`] for the selections of part `part` in every large
/// example patch: those whose count leaves `part` over when divided by
/// [`PATCH_PARTS`].
fn check_large_patches(part: usize) {
    for patch in example_patches().iter().filter(|patch| is_large(patch)) {
        walk_selections(patch, &|count| count % PATCH_PARTS == part, &mut |ui| {
            check_column(ui, patch);
        });
    }
}

/// [`check_column`] across every kind of inspector, across the example
/// patches, at the top level and inside each sub-patch, in parts so the
/// test runner spreads them over its cores.
mod every_inspector_node_is_named_placed_and_acts {
    use super::{PATCH_PARTS, check_column, check_example_patches, check_large_patches, with_an_unknown_module};

    const _: () = assert!(PATCH_PARTS == 6, "one test per part");

    /// The first part of the example patches that are not large.
    #[test]
    fn part_1() {
        check_example_patches(0);
    }

    /// The second part of the example patches that are not large.
    #[test]
    fn part_2() {
        check_example_patches(1);
    }

    /// The third part of the example patches that are not large.
    #[test]
    fn part_3() {
        check_example_patches(2);
    }

    /// The fourth part of the example patches that are not large.
    #[test]
    fn part_4() {
        check_example_patches(3);
    }

    /// The fifth part of the example patches that are not large.
    #[test]
    fn part_5() {
        check_example_patches(4);
    }

    /// The sixth part of the example patches that are not large.
    #[test]
    fn part_6() {
        check_example_patches(5);
    }

    /// The first part of the selections in the large example patches.
    #[test]
    fn large_part_1() {
        check_large_patches(0);
    }

    /// The second part of the selections in the large example patches.
    #[test]
    fn large_part_2() {
        check_large_patches(1);
    }

    /// The third part of the selections in the large example patches.
    #[test]
    fn large_part_3() {
        check_large_patches(2);
    }

    /// The fourth part of the selections in the large example patches.
    #[test]
    fn large_part_4() {
        check_large_patches(3);
    }

    /// The fifth part of the selections in the large example patches.
    #[test]
    fn large_part_5() {
        check_large_patches(4);
    }

    /// The sixth part of the selections in the large example patches.
    #[test]
    fn large_part_6() {
        check_large_patches(5);
    }

    /// An unknown module, which no example patch has.
    #[test]
    fn an_unknown_module() {
        let mut ui = with_an_unknown_module();
        assert_eq!(check_column(&mut ui, "an unknown module"), Some("unknown"));
    }
}

/// The example patches, with the unknown module, show every kind of
/// inspector, so [`every_inspector_node_is_named_placed_and_acts`] checks
/// each. Walks the patches only until every kind has shown.
#[test]
fn the_examples_show_every_kind_of_inspector() {
    use crate::inspector::Inspector;
    let kinds = ["patch", "several", "port", "module", "slot", "sub-patch"];
    let mut seen = std::collections::BTreeSet::new();
    for patch in example_patches() {
        walk_selections(&patch, &|_| true, &mut |ui| {
            let _ = ui.redraw();
            seen.insert(match ui.app().inspector_model() {
                Inspector::Patch(_) => "patch",
                Inspector::Several(_) => "several",
                Inspector::PanelItem(_) => "panel-item",
                Inspector::PanelItems(_) => "panel-items",
                Inspector::Port(_) => "port",
                Inspector::Module(_) => "module",
                Inspector::Unknown(_) => "unknown",
                Inspector::Slot(_) => "slot",
                Inspector::SubPatch(_) => "sub-patch",
                Inspector::Empty => "empty",
            });
        });
        if kinds.iter().all(|kind| seen.contains(kind)) {
            break;
        }
    }
    for kind in kinds {
        assert!(seen.contains(kind), "no example showed the {kind} inspector: {seen:?}");
    }
}

/// The selection now, as text, to compare before and after a key.
fn selection(ui: &Ui) -> String {
    format!("{:?}", ui.app().session.selection)
}

/// Tab and Shift+Tab from a control that a click focused step within the
/// column and never select a tile (WAI-ARIA APG, keyboard navigation
/// within a page; UX review of #900, finding 1): from Authors in patch
/// info, and from a module row's value field and slider.
#[test]
fn tab_after_a_click_stays_in_the_column() {
    let mut ui = patch_info();
    let at = centre(&mut ui, &authors_part());
    click(&mut ui, at);
    assert_eq!(focused(&ui), Some(authors_part()), "the click focuses Authors");
    let before = selection(&ui);
    tab(&mut ui, false);
    assert_eq!(
        focused(&ui),
        Some(crate::patch_info::credits::add_id()),
        "Tab goes on to Add credit"
    );
    assert_eq!(selection(&ui), before, "Tab selects no tile");

    // Each direction from a fresh click, so Shift+Tab starts from the
    // clicked part, not from where Tab landed.
    for (part, back) in [("value", false), ("value", true)] {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
        let _ = ui.redraw();
        let id = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), part);
        let at = centre(&mut ui, &id);
        click(&mut ui, at);
        assert_eq!(focused(&ui), Some(id.clone()), "the click focuses {id}");
        let before = selection(&ui);
        tab(&mut ui, back);
        let now = focused(&ui).unwrap_or_else(|| panic!("Tab from {id} (back: {back}) dropped the focus"));
        assert!(
            now.is_under(&ids::panel(4)),
            "Tab from {id} (back: {back}) left the column for {now}"
        );
        assert_eq!(selection(&ui), before, "Tab from {id} (back: {back}) selects no tile");
    }
}

/// Ctrl+Tab into the column's Authors field, then Tab, goes on to Add credit
/// and selects no tile, as from a click (UX review of #900, finding 1).
#[test]
fn tab_after_ctrl_tab_into_the_column_stays_in_it() {
    let mut ui = patch_info();
    for _ in 0..8 {
        if focused(&ui) == Some(authors_part()) {
            break;
        }
        let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
    }
    assert_eq!(focused(&ui), Some(authors_part()), "Ctrl+Tab reaches Authors");
    let before = selection(&ui);
    tab(&mut ui, false);
    assert_eq!(
        focused(&ui),
        Some(crate::patch_info::credits::add_id()),
        "Tab goes on to Add credit"
    );
    assert_eq!(selection(&ui), before, "Tab selects no tile");
}

/// A screen reader's Focus on an inspector field, while a canvas knob has
/// the keys, gives the field the keys: the knob lets go, so the canvas no
/// longer reports a focus or takes the keys (CodeRabbit on #900).
#[test]
fn a_readers_focus_on_a_field_takes_the_keys_from_a_knob() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let knob: UiId = "canvas/4/param/cutoff".parse().unwrap();
    ui.a11y_action(&knob, accesskit::Action::Focus);
    let _ = ui.redraw();
    assert!(ui.app().a11y.focus().is_some(), "the knob has the keys");
    let field = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
    ui.a11y_action(&field, accesskit::Action::Focus);
    let _ = ui.redraw();
    assert_eq!(focused(&ui), Some(field), "the field has the focus");
    assert_eq!(ui.app().a11y.focus(), None, "the knob let go");
    assert!(!ui.app().canvas_has_focus(), "the canvas has no keys");
}

/// The pointer leaving a row that has left the inspector's model, as one
/// does when the selection changes mid-drag, still clears the lit drop
/// row, so no row stays lit for a drop it cannot take.
#[test]
fn leaving_a_row_that_went_clears_the_drop_row() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let gone = ids::row(99, ids::Kind::Param, "cutoff");
    assert!(
        matches!(
            ui.app().inspector_hovered(&gone, false),
            Some(Message::Inspector(crate::inspector::Message::DropRow(None)))
        ),
        "leaving clears it"
    );
    assert!(ui.app().inspector_hovered(&gone, true).is_none(), "it takes no drop");
}

/// On a sub-patch's exposed row the value box stays on the label line, as
/// on a module's row, with the pin column after it at the row's right edge:
/// the tile's ×, then the outer surface's pin (#901; visual-system.md, The
/// inspector, Pins).
#[test]
fn an_exposed_rows_field_stays_on_its_label_line() {
    let patch = include_str!("../../../../../patch-library/patches/nested-subtractive.ron");
    let mut ui = Ui::with_app(crate::tests::app_with_text(patch));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let row = ids::row(2, ids::Kind::Exposed, "cutoff");
    let whole = ui.runtime().bounds(&row).expect("the row");
    let bounds = |part: &'static str| ui.runtime().bounds(&ids::part(&row, part)).expect(part);
    let (value, expose) = (bounds("value"), bounds("expose"));
    assert!(
        (expose.x + expose.width - (whole.x + whole.width)).abs() < 0.5,
        "the pin column ends at the row's right edge: {expose:?}, {whole:?}"
    );
    assert!(
        value.x + value.width <= expose.x,
        "the value box ends before it: {value:?}, {expose:?}"
    );
    assert!(
        expose.y < value.y + value.height && value.y < expose.y + expose.height,
        "on one line: {value:?}, {expose:?}"
    );
}

/// A sub-patch that exposes a momentary button has no inspector row for
/// it, as a module has none for its hold: Fade's times have rows and its
/// Fade button does not (transient-params.md).
#[test]
fn an_exposed_momentary_button_has_no_row() {
    let patch = include_str!("../../../../../patch-library/patches/fade.ron");
    let mut ui = Ui::with_app(crate::tests::app_with_text(patch));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![3])));
    let _ = ui.redraw();
    let shown = |name: &str| ui.runtime().bounds(&ids::row(3, ids::Kind::Exposed, name)).is_some();
    assert!(shown("fade in"), "a time has its row");
    assert!(!shown("fade"), "the button has none");
}

/// The port list's lines are about 18 px apart, and the Outputs group
/// sits 8 px further down than its lines' spacing, so the two groups read
/// apart (#901).
#[test]
fn the_port_lists_groups_read_apart() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let crate::inspector::Inspector::Module(module) = ui.app().inspector_model() else {
        panic!("a module's inspector");
    };
    let line = |ui: &Ui, direction: &str, label: &str| {
        let id = ids::panel(4).with("port").with(direction).with(label);
        ui.runtime().bounds(&id).unwrap_or_else(|| panic!("{id} is laid out"))
    };
    let inputs: Vec<_> = module.ports.iter().filter(|p| p.direction == "Input").collect();
    let outputs: Vec<_> = module.ports.iter().filter(|p| p.direction == "Output").collect();
    assert!(
        inputs.len() >= 2 && !outputs.is_empty(),
        "the filter has inputs and outputs"
    );
    let (first, second) = (line(&ui, "Input", inputs[0].label), line(&ui, "Input", inputs[1].label));
    // Each port is its line and the line under it that says where it
    // connects, and the ports keep their spacing between them.
    let pitch = second.y - first.y;
    assert_eq!(
        pitch,
        first.height + crate::style::PORT_LINE_SPACING,
        "one port to the next"
    );
    assert!(first.height > 20.0, "two lines: {first:?}");
    let last_in = line(&ui, "Input", inputs[inputs.len() - 1].label);
    let first_out = line(&ui, "Output", outputs[0].label);
    // Between the groups: 8 px, the heading's own line, and the column's
    // 2 px around it.
    let between = first_out.y - (last_in.y + last_in.height);
    let heading = crate::style::SMALL_TEXT.size * crate::style::SMALL_TEXT.line_height;
    assert!(between >= 8.0 + heading, "the groups read apart: {between}");
}

/// The column's content has equal margins left and right, with the
/// scrollbar's gutter kept whether it scrolls or not, so nothing moves
/// sideways when a short window makes it scroll (Brylie's decision,
/// 2026-11-27; ui-layer.md, section 5, rule 12).
#[test]
fn the_column_margins_match_and_hold_when_it_scrolls() {
    let margins = |ui: &mut Ui| {
        let _ = ui.redraw();
        let column = ui.runtime().bounds(&inspector_id()).expect("the column");
        let field = ui.runtime().bounds(&authors_part()).expect("Authors");
        (
            field.x - column.x,
            (column.x + column.width) - (field.x + field.width),
            field.width,
        )
    };
    let mut ui = patch_info();
    let before = margins(&mut ui);
    let (left, right, _) = before;
    assert_eq!(left, right, "left {left}, right {right}");
    ui.resize(1000.0, 260.0);
    let _ = ui.redraw();
    let column = ui.runtime().bounds(&inspector_id()).expect("the column");
    let shortcuts = ui
        .runtime()
        .bounds(&ids::part(&ids::patch(), "shortcuts"))
        .expect("Keyboard shortcuts");
    assert!(
        shortcuts.y + shortcuts.height > column.y + column.height,
        "the short window makes the column scroll: {shortcuts:?} in {column:?}"
    );
    assert_eq!(margins(&mut ui), before, "nothing moved sideways");

    // Preferences, the other container that pads its content inside its
    // scroll, matches too: its Output safety group starts at the content's
    // left edge, and its "Your name" field ends at the right one.
    let mut ui = patch_info();
    ui.tap(Key::Character(','), Modifiers::platform_shortcut());
    let _ = ui.redraw();
    let body = ui
        .runtime()
        .bounds(&crate::settings::panel::body_id())
        .expect("the body");
    let safety = ui
        .runtime()
        .bounds(&crate::settings::panel::part_id("safety"))
        .expect("Output safety");
    let field = ui
        .runtime()
        .bounds(&crate::settings::panel::author_part())
        .expect("Your name");
    let (left, right) = (safety.x - body.x, (body.x + body.width) - (field.x + field.width));
    assert_eq!(left, right, "Preferences: left {left}, right {right}");
}

/// A double-click on a parameter's slider resets the parameter to its
/// default, as the runtime's slider rule says (ui-layer.md, section 5,
/// rule 16), from anywhere on the track.
#[test]
fn a_double_click_on_a_slider_resets_its_parameter() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let (index, default) = {
        let graph = ui.app().session.controller.graph();
        let node = graph.node(kudelma_core::ModuleId(4)).expect("the filter");
        let index = kudelma_core::ModuleNames::parameter_index(node, "cutoff").expect("cutoff");
        (index, node.spec(index).expect("its spec").default)
    };
    ui.app_mut().edit(|app| {
        app.session
            .controller
            .set_param(kudelma_core::ModuleId(4), index, 5000.0)
            .expect("set");
        app.commit();
    });
    let _ = ui.redraw();
    let slider = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
    let track = ui.runtime().bounds(&slider).expect("the slider is laid out");
    // Near the left end, far from both the value and the default.
    let at = kudelma_ui_core::Point::new(track.x + track.width * 0.1, track.center().y);
    ui.move_to(at);
    for _ in 0..2 {
        ui.press();
        ui.release();
    }
    let _ = ui.redraw();
    let stored = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(4))
        .unwrap()
        .params[index];
    // Exactly: a trip through the slider's place would bend 1000 Hz.
    assert_eq!(stored, default);
}

/// A slider, or the control channel's position, at the place of the value a
/// parameter has leaves that value as it is, to the last bit (ui-layer.md,
/// section 7, rule 5). Both stand where the trip through the place bends it.
#[test]
fn a_position_at_the_values_own_place_keeps_the_value() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let (index, spec) = {
        let graph = ui.app().session.controller.graph();
        let node = graph.node(kudelma_core::ModuleId(4)).expect("the filter");
        let index = kudelma_core::ModuleNames::parameter_index(node, "cutoff").expect("cutoff");
        (index, node.spec(index).expect("its spec"))
    };
    let stored = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(4))
            .unwrap()
            .params[index]
    };
    let slider = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
    let bent = (500..3_000)
        .map(|hz| hz as f32)
        .filter(|&hz| hz != spec.default && spec.denormalize(spec.normalize(hz)) != hz)
        .take(20)
        .collect::<Vec<_>>();
    assert_eq!(bent.len(), 20, "these come back from their place changed");
    for hz in bent {
        ui.app_mut().edit(|app| {
            app.session
                .controller
                .set_param(kudelma_core::ModuleId(4), index, hz)
                .expect("set");
            app.commit();
        });
        let _ = ui.redraw();
        let position = spec.normalize(hz);
        let slid = ui
            .app()
            .inspector_slid(&slider, position, kudelma_ui::SlidePhase::Move)
            .expect("the slider routes");
        ui.send(slid);
        assert_eq!(stored(&ui), hz, "the slider");
        ui.send(Message::Inspector(crate::inspector::Message::Param {
            module: 4,
            index,
            position,
        }));
        assert_eq!(stored(&ui), hz, "the control channel");
    }
}

/// A slider on an exposed row stores the value the row shows: its
/// position is over the surface's range, here 200 to 2000 Hz, not the
/// filter's whole range (sub-patches.md; CodeRabbit on #900).
#[test]
fn an_exposed_slider_stores_the_value_over_its_surface_range() {
    let patch = include_str!("../../../../../patch-library/patches/nested-subtractive.ron")
        .replace("range: Some((20.0, 20000.0))", "range: Some((200.0, 2000.0))");
    let mut ui = Ui::with_app(crate::tests::app_with_text(&patch));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let (svf, cutoff) = {
        let graph = ui.app().session.controller.graph();
        let (svf, node) = graph
            .nodes()
            .find(|(_, n)| n.descriptor.id == filter::SVF.id)
            .expect("the nested filter");
        (
            svf,
            kudelma_core::ModuleNames::parameter_index(node, "cutoff").expect("cutoff"),
        )
    };
    let surface = {
        let app = ui.app();
        crate::surface::control_target(
            app.session.controller.graph(),
            &app.session.hierarchy,
            2,
            crate::surface::WidgetIndex(0),
            kudelma_canvas::ControlPart::Main,
        )
        .expect("the exposed cutoff")
        .spec
    };
    let whole = ui
        .app()
        .session
        .controller
        .graph()
        .node(svf)
        .unwrap()
        .spec(cutoff)
        .unwrap();
    assert!(surface.max < whole.max, "the surface range is narrower");
    let slider = ids::part(&ids::row(2, ids::Kind::Exposed, "cutoff"), "value");
    let message = ui
        .app()
        // Off the middle: on a log scale, 0.5 is the same frequency over
        // 20 to 20000 Hz as over 200 to 2000 Hz.
        .inspector_slid(&slider, 0.25, kudelma_ui::SlidePhase::Move)
        .expect("the exposed slider routes");
    ui.send(message);
    let stored = ui.app().session.controller.graph().node(svf).unwrap().params[cutoff];
    let shown = surface.denormalize(0.25);
    assert!((stored - shown).abs() < 1e-3, "stored {stored}, the row shows {shown}");
}

/// A draft that focus leaving commits tells autosave to look again, as
/// Enter does: a tag, and a module's typed value, each committed by a
/// press elsewhere (autosave.md; CodeRabbit on #900).
#[test]
fn a_commit_by_leaving_a_field_wakes_autosave() {
    let mut ui = patch_info();
    ui.focus(&tags_part());
    let _ = ui.typewrite("dark");
    ui.app_mut().session.document.settle();
    let at = centre(&mut ui, &authors_part());
    click(&mut ui, at);
    assert_eq!(ui.app().session.document.info().tags, ["dark"], "the tag is added");
    assert!(
        !ui.app().session.document.is_settled(),
        "autosave looks again after a tag"
    );

    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let field = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
    let at = centre(&mut ui, &field);
    click(&mut ui, at);
    let _ = ui.typewrite("500");
    ui.app_mut().session.document.settle();
    let other = ids::part(&ids::row(4, ids::Kind::Param, "resonance"), "value");
    let at = centre(&mut ui, &other);
    click(&mut ui, at);
    let (_, cutoff) = (4, 0);
    let stored = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(4))
        .unwrap()
        .params[cutoff];
    assert!((stored - 500.0).abs() < 1e-3, "the value is committed: {stored}");
    assert!(
        !ui.app().session.document.is_settled(),
        "autosave looks again after a value"
    );
}

/// A whole-number parameter steps one value by key however wide its
/// range: a noise seed spans 1 to 65535,
/// so a step of 1% would skip about 655 seeds (CodeRabbit on #900).
#[test]
fn a_wide_whole_number_slider_steps_one_value_by_key() {
    let mut ui = Ui::open("plucked-string.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let seed = |ui: &Ui| {
        let node = ui
            .app()
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(4))
            .unwrap();
        let index = kudelma_core::ModuleNames::parameter_index(node, "seed").expect("a seed");
        node.params[index]
    };
    let slider = ids::part(&ids::row(4, ids::Kind::Param, "seed"), "value");
    ui.focus(&slider);
    assert_eq!(focused(&ui), Some(slider), "the seed's slider has the focus");
    let before = seed(&ui);
    let _ = ui.tap(Key::Right, Modifiers::NONE);
    assert_eq!(seed(&ui), before + 1.0, "one arrow, one seed");
}

/// Under an open overlay the inspector's rows are covered and act on
/// nothing (ui-layer.md, section 5, rule 24): a screen reader's SetValue
/// on a stale node of a row's field changes no value, under help and
/// under Preferences. A MIDI range field takes the same path, the guard
/// in `App::a11y_panel_action` (CodeRabbit on #900).
#[test]
fn a_covered_rows_field_takes_no_screen_readers_value() {
    /// An overlay's name, and how to open it over a selected module.
    type Open = (&'static str, fn(&mut Ui));
    let opens: [Open; 2] = [
        ("help", |ui| ui.send(Message::ShowHelp)),
        ("Preferences", |ui| {
            let _ = ui.tap(Key::Character(','), Modifiers::platform_shortcut());
        }),
    ];
    let cutoff = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(4))
            .unwrap()
            .params[0]
    };
    for (name, open) in opens {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
        ui.app_mut().a11y_event(crate::a11y::Event::Activated);
        let _ = ui.redraw();
        let field = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
        let before = cutoff(&ui);
        open(&mut ui);
        let _ = ui.redraw();
        assert!(!ui.app().no_overlay(), "{name} covers the column");
        ui.a11y_set_value(&field, "500");
        let _ = ui.redraw();
        assert_eq!(cutoff(&ui), before, "under {name}, the covered field changed nothing");
    }
}

/// The end of a slider's gesture writes nothing: after two steps, a value
/// set some other way before the group of steps closes, as a MIDI control
/// sets it, is the value left once it closes (CodeRabbit on #900).
#[test]
fn a_sliders_end_keeps_a_value_set_after_its_last_step() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let slider = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
    ui.a11y_action(&slider, accesskit::Action::Increment);
    ui.a11y_action(&slider, accesskit::Action::Increment);
    let module = kudelma_core::ModuleId(4);
    ui.app_mut()
        .session
        .controller
        .set_param(module, 0, 1234.0)
        .expect("set as MIDI would");
    let heard = ui.wake_after(std::time::Duration::from_millis(600));
    let cutoff = ui.app().session.controller.graph().node(module).unwrap().params[0];
    assert_eq!(cutoff, 1234.0, "the end wrote no older position");
    assert!(
        heard.iter().any(|m| matches!(m, Message::SliderReleased)),
        "the group closed"
    );
}

/// A screen reader edits a row's value field as it edits any of the
/// runtime's fields: once Enter opens the value box for typing,
/// ReplaceSelectedText on the selected text makes the draft. Only SetValue is the app's, which commits it as one
/// step (section 7, rule 10; CodeRabbit on #900).
#[test]
fn a_readers_replace_selection_on_a_value_field_makes_the_draft() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.app_mut().a11y_event(crate::a11y::Event::Activated);
    let _ = ui.redraw();
    let field = ids::part(&ids::row(4, ids::Kind::Param, "cutoff"), "value");
    ui.a11y_action(&field, accesskit::Action::Focus);
    assert_eq!(focused(&ui), Some(field.clone()), "the box has the focus");
    // Enter opens the field in the box's place, all of it selected.
    ui.tap(kudelma_ui_core::Key::Enter, kudelma_ui_core::Modifiers::NONE);
    let _ = ui.redraw();
    ui.a11y_replace_selection(&field, "777");
    let draft = ui.app().session.value_draft.as_ref().map(|d| d.draft.text.clone());
    assert_eq!(draft.as_deref(), Some("777"), "the selected value is replaced");
}

/// The inspector says where each port connects, in the canvas hover's
/// words: a patched port names its far ends, and an unpatched input what
/// it reads. A refused value shows a warning, its word and its reason, in
/// the error colour beside the field's 3 px border in that colour, so it
/// reads without colour; its words are what a screen reader hears too
/// (visual-system.md, The inspector).
#[test]
fn the_inspector_says_where_ports_connect_and_shows_a_warning() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.redraw();
    let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's inspector");
    };
    let connects = |label: &str| {
        rows.ports
            .iter()
            .find(|p| p.label == label && p.direction == "Input")
            .map(|p| p.connects.clone())
            .unwrap_or_else(|| panic!("the {label} input"))
    };
    assert!(connects("In").starts_with("From Oscillator "), "{}", connects("In"));
    assert!(ui.text(&connects("In")).is_some(), "the line is shown");
    // Saw's phase input is free, and says what it reads.
    ui.send(Message::Canvas(CanvasEvent::Select(vec![3])));
    ui.redraw();
    let crate::inspector::Inspector::Module(saw) = ui.app().inspector_model() else {
        panic!("Saw's inspector");
    };
    let unpatched = saw
        .ports
        .iter()
        .find(|p| p.direction == "Input" && p.connects.starts_with("Not connected"))
        .expect("an unpatched input");
    assert!(unpatched.connects.contains(", reads "), "{}", unpatched.connects);
    assert!(unpatched.connects.ends_with('.'));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.redraw();

    let field = ids::part(&rows.params[0].ui, "value");
    ui.focus(&field);
    ui.tap(kudelma_ui_core::Key::Enter, kudelma_ui_core::Modifiers::NONE);
    ui.redraw();
    let _ = ui.typewrite("abc");
    ui.redraw();
    let red = crate::style::ERROR_TEXT;
    let warning = ui
        .painted_text_colours(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text.starts_with("Warning: "))
        .expect("the warning's line");
    // The words in the warning red's tint, which is 4.5:1 on the sidebar's
    // tile surface; the border stays in the error colour.
    assert_eq!(warning.1, crate::style::WARNING_TINT, "{warning:?}");
    let border = ui
        .painted(kudelma_ui::Layer::Panels)
        .iter()
        .filter_map(|piece| match piece {
            kudelma_ui::paint::testing::Painted::Quad(quad) => Some(*quad),
            _ => None,
        })
        .find(|quad| quad.border == red)
        .expect("the refused field's border");
    assert_eq!(border.border_width, crate::style::INVALID_BORDER);
    assert_eq!(crate::style::INVALID_BORDER, 2.0 * crate::style::FIELD_BORDER);
    // The outline triangle before the word, in the error colour, 12 px,
    // with no node of its own (criterion 960).
    let line = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text.starts_with("Warning: "))
        .expect("the warning's line")
        .1;
    let triangle = ui
        .painted(kudelma_ui::Layer::Panels)
        .into_iter()
        .find_map(|piece| match piece {
            kudelma_ui::paint::testing::Painted::Icon(run)
                if run.icon.stroke == crate::canvas::canvas_style().icons.warning.0 =>
            {
                Some(run)
            }
            _ => None,
        })
        .expect("the outline triangle");
    assert_eq!(triangle.colour, red);
    assert_eq!(triangle.rect.width, crate::style::ICON_ROW);
    assert!(triangle.rect.x + triangle.rect.width <= line.x, "before the word");
}

/// Each port's line starts with its jack, drawn as on the tile: its
/// type's shape and colour, filled when patched and hollow when not, from
/// the same boxes the canvas draws (`Style::jack_boxes`), so one
/// definition gives every jack its shape and size; Phase keeps its hand
/// (visual-system.md, The inspector, Ports; criterion 960).
#[test]
fn each_port_line_starts_with_its_jack() {
    let style = crate::canvas::canvas_style();
    // Saw: Pitch (a pill, patched), Phase (the ring with its hand,
    // unpatched), Out (a circle, patched). Envelope 5: Out (a diamond).
    for (module, expected) in [
        (
            3,
            vec![
                ("Pitch", "pill", true),
                ("Phase", "phase_ring", false),
                ("Out", "circle", true),
            ],
        ),
        (5, vec![("Out", "diamond", true)]),
    ] {
        let mut ui = Ui::open("subtractive.ron");
        ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
        ui.redraw();
        let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
            panic!("a module's inspector");
        };
        let painted = ui.painted(kudelma_ui::Layer::Panels);
        for (label, shape, filled) in expected {
            let port = rows
                .ports
                .iter()
                .find(|p| p.label == label)
                .unwrap_or_else(|| panic!("{label}"));
            assert_eq!((port.jack.shape, port.jack.filled), (shape, filled), "{label}");
            let colour = port.jack.paint;
            assert_eq!(port.jack.colour, crate::snapshot::colour_text(colour), "{label}");
            // The painted boxes before the label are the canvas's boxes for
            // the same jack, placed at the drawing's centre.
            let line = ui
                .runtime()
                .bounds(&ids::panel(module).with("port").with(port.direction).with(label))
                .unwrap_or_else(|| panic!("{label}'s line"));
            let quads: Vec<_> = painted
                .iter()
                .filter_map(|piece| match piece {
                    kudelma_ui::paint::testing::Painted::Quad(quad) if quad.border == colour || quad.fill == colour => {
                        Some(*quad)
                    }
                    kudelma_ui::paint::testing::Painted::Quad(quad)
                        if shape == "phase_ring" && quad.border_width == 0.0 && quad.fill == colour =>
                    {
                        Some(*quad)
                    }
                    _ => None,
                })
                .filter(|quad| line.contains(quad.rect.center()))
                .collect();
            let jack = quads
                .first()
                .copied()
                .unwrap_or_else(|| panic!("{label}'s jack in {line:?}"));
            let centre = jack.rect.center();
            let want = style.jack_boxes(port.jack.kind, centre, colour, filled, crate::style::PANEL_FILL);
            assert_eq!(jack.rect, want[0].rect, "{label}: the box");
            assert_eq!((jack.radius, jack.angle), (want[0].radius, want[0].angle), "{label}");
            assert_eq!(jack.border_width, want[0].border_width, "{label}");
            assert_eq!(jack.fill, want[0].fill, "{label}: filled when patched");
            if shape == "phase_ring" {
                assert_eq!(want.len(), 2, "Phase has its hand");
                assert!(quads.iter().any(|quad| quad.rect == want[1].rect), "{label}: its hand");
            }
        }
    }
}

/// On a raised fill a Phase jack is painted in its tint, since the Phase
/// colour is under 3:1 there, and every other jack keeps its signal's
/// colour; the painted boxes take the colour the snapshot reports, and
/// each jack is at least 3:1 on the fill it sits on (visual-system.md, The
/// inspector, On a raised fill). No port line sits on a raised fill today,
/// so the jack is drawn here on one.
#[test]
fn a_phase_jack_takes_its_tint_on_a_raised_fill() {
    use kudelma_core::SignalType;
    use kudelma_style::measure::contrast_ratio;
    let style = crate::canvas::canvas_style();
    for signal in [
        SignalType::Audio,
        SignalType::Modulation,
        SignalType::Pitch,
        SignalType::Gate,
        SignalType::Phase,
    ] {
        let role = crate::scene::signal_role(signal);
        for (raised, ground) in [(false, crate::style::SIDEBAR_FILL), (true, crate::style::RAISED)] {
            for patched in [false, true] {
                let view = crate::inspector::JackView::new(signal, patched, raised);
                let want = if raised && role == kudelma_style::SignalRole::Phase {
                    style.roles.phase_text
                } else {
                    style.signal(role)
                };
                assert_eq!(view.paint, want, "{signal:?}, raised {raised}");
                assert_eq!(view.colour, crate::snapshot::colour_text(want));
                let quads = super::rows::jack_quads(&view, ground);
                let edge = quads.first().expect("a jack paints a box");
                assert_eq!(edge.border, want, "{signal:?}, raised {raised}: its edge");
                if patched {
                    assert_eq!(edge.fill, want, "{signal:?}: filled when patched");
                }
                // Phase's hand: its colour on a hollow ring, the ground
                // through a filled one.
                for quad in &quads[1..] {
                    assert_eq!(quad.fill, if patched { ground } else { want }, "{signal:?}: the hand");
                }
                let ratio = contrast_ratio(want, ground);
                assert!(ratio >= 3.0, "{signal:?} on {ground:?}: {ratio:.2}");
            }
        }
    }
}

/// The module's title starts with its family icon, 16 px, in the icons'
/// colour, before the name (round G, G27; visual-system.md, Module
/// families).
#[test]
fn the_title_starts_with_the_family_icon() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let filter = crate::canvas::canvas_style()
        .icon(kudelma_core::Family::FiltersAndEffects.icon())
        .expect("the filter icon");
    let icon = ui
        .painted(kudelma_ui::Layer::Panels)
        .into_iter()
        .find_map(|piece| match piece {
            kudelma_ui::paint::testing::Painted::Icon(run) if run.icon.stroke == filter.0 => Some(run),
            _ => None,
        })
        .expect("the family icon");
    assert_eq!(icon.rect.width, crate::style::ICON_HEADER);
    assert_eq!(icon.colour, crate::style::ICON_COLOUR);
    let name = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text == "Multimode Filter")
        .expect("the name")
        .1;
    assert!(icon.rect.x + icon.rect.width <= name.x, "before the name");
    assert!(
        (icon.rect.center_y() - name.center_y()).abs() < 2.0,
        "on the name's line"
    );
    // Decorative: it adds no node, so a screen reader meets the name as
    // before: the inspector's column holds no image.
    fn images(node: crate::ui_test::A11yNode<'_>, found: &mut Vec<String>) {
        if node.role() == accesskit::Role::Image {
            found.push(node.name().unwrap_or_default().to_string());
        }
        for child in node.children() {
            images(child, found);
        }
    }
    let tree = ui.a11y_tree();
    let mut found = Vec::new();
    images(tree.node_by_id(&ids::panel(4)), &mut found);
    assert!(found.is_empty(), "{found:?}");
}

/// Resting the pointer on a row's label shows the label's hover text: its
/// description, and its name where that differs (panels.md, Acceptance
/// criteria: labels and hover text).
#[test]
fn a_row_label_shows_its_hover_text() {
    let mut ui = Ui::open("subtractive.ron");
    let module = first_module(&ui);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
    let _ = ui.redraw();
    let model = ui.app().inspector_model();
    let Inspector::Module(rows) = &model else {
        panic!("a module's rows")
    };
    let first = rows.params.first().expect("a row");
    let (row, description) = (first.ui.clone(), first.description.clone());
    let label = ids::part(&row, ids::LABEL);
    let at = centre(&mut ui, &label);
    let _ = ui.move_to(at);
    ui.lay_out_panels();
    let (shown, rect) = ui.runtime().hover_text().expect("hover text");
    assert_eq!(shown, &label);
    // What it says: the description, word for word.
    let said: String = (ui.shown_texts(kudelma_ui::Layer::Overlays).into_iter())
        .filter(|(_, at)| rect.contains(at.center()))
        .map(|(text, _)| text)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(said.contains(description.as_ref()), "{said:?} says {description:?}");
}

/// What an input of module `id` says, by name, in the three places that
/// say it (ADR-0066): the inspector's port line, the port's hover text,
/// and the screen reader's description of the port. Selects the module.
fn port_said(ui: &mut Ui, id: u32, input: &str) -> (String, String, String) {
    ui.send(Message::Canvas(CanvasEvent::Select(vec![id])));
    ui.redraw();
    let (index, label) = {
        let graph = ui.app().session.controller.graph();
        let d = graph.node(kudelma_core::ModuleId(id)).unwrap().descriptor;
        let index = d.input_index(input).unwrap();
        (index, d.inputs[index].label)
    };
    let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("module {id}'s inspector");
    };
    let line = rows
        .ports
        .iter()
        .filter(|p| p.direction == "Input")
        .find(|p| p.label == label)
        .unwrap()
        .connects
        .clone();
    let hover = ui.app().session.scene.module(id).unwrap().inputs[index]
        .hover
        .connection
        .clone()
        .unwrap();
    let port = crate::a11y::tree::tile_id(id).with("input").with(input);
    let spoken = ui.a11y_tree().node_by_id(&port).description().unwrap().to_string();
    (line, hover, spoken)
}

/// What parameter `param` of the selected module `id` says it is not used
/// for, shown on its inspector row and spoken in the row's name.
fn param_unused(ui: &mut Ui, id: u32, param: &str) -> (Option<String>, String) {
    let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("module {id}'s inspector");
    };
    let index = {
        let graph = ui.app().session.controller.graph();
        graph
            .node(kudelma_core::ModuleId(id))
            .unwrap()
            .descriptor
            .param_index(param)
            .unwrap()
    };
    let shown = rows.params.iter().find(|p| p.index == index).unwrap().unused.clone();
    let node = crate::inspector::ids::row(id, crate::inspector::ids::Kind::Param, param);
    let spoken = ui.a11y_tree().node_by_id(&node).name().unwrap().to_string();
    (shown, spoken)
}

/// An unplugged phase input says what plays in the module's mode, and a
/// cable says it drives the module in every mode, while what the
/// cable leaves unused says so (ADR-0066). The inspector, the port's
/// hover text, and the screen reader say the same, and follow a plug and
/// a pull.
#[test]
fn a_phase_input_says_what_plays_with_and_without_a_cable() {
    let mut ui = Ui::open("subtractive.ron");
    let (lfo, clock) = {
        let app = ui.app_mut();
        let lfo = app.session.controller.add_module(&lfo::LFO).unwrap();
        let clock = app.session.controller.add_module(&clock::CLOCK).unwrap();
        app.session.positions.insert(lfo.0, (900.0, 600.0));
        app.session.positions.insert(clock.0, (600.0, 600.0));
        app.commit();
        (lfo, clock)
    };
    let free = "Not connected, runs at its own rate";
    assert_eq!(
        port_said(&mut ui, lfo.0, "phase"),
        (format!("{free}."), format!("Phase input. {free}."), free.to_string())
    );
    assert_eq!(param_unused(&mut ui, lfo.0, "sync"), (None, "Sync".to_string()));

    ui.app_mut()
        .session
        .controller
        .connect_ports(clock, output!(clock::CLOCK, "phase"), lfo, input!(lfo::LFO, "phase"))
        .unwrap();
    ui.app_mut().commit();
    let (line, hover, spoken) = port_said(&mut ui, lfo.0, "phase");
    let drives = ", drives the module in every mode";
    assert!(line.ends_with(&format!("{drives}.")), "{line}");
    assert_eq!(hover, format!("Phase input. Connected{drives}."));
    assert!(spoken.ends_with(drives), "{spoken}");
    let unused = "Not used while a phase cable is connected";
    for param in ["sync", "rate"] {
        let (shown, spoken) = param_unused(&mut ui, lfo.0, param);
        assert_eq!(shown.as_deref(), Some(unused), "{param}");
        assert!(spoken.ends_with(&format!(", {unused}")), "{spoken}");
    }
    assert_eq!(param_unused(&mut ui, lfo.0, "shape").0, None, "the shape still acts");

    let cable = ui
        .app()
        .session
        .controller
        .graph()
        .source_of(kudelma_core::InputRef { module: lfo, port: 0 });
    assert!(cable.is_some());
    ui.app_mut()
        .session
        .controller
        .disconnect(kudelma_core::InputRef { module: lfo, port: 0 })
        .unwrap();
    ui.app_mut().commit();
    assert_eq!(port_said(&mut ui, lfo.0, "phase").1, format!("Phase input. {free}."));
    assert_eq!(param_unused(&mut ui, lfo.0, "sync").0, None, "the pull");
}

/// The Ring Modulator's Modulator says it plays the own sine while
/// unplugged and that a cable replaces it, and Frequency says a cable
/// leaves it unused (shapers.md, rule 28; ADR-0078). The inspector, the
/// port's hover text, and the screen reader say the same, the tile's
/// spoken line follows the cable (rule 34), and all follow a plug and a
/// pull.
#[test]
fn the_ring_modulators_modulator_says_what_plays_with_and_without_a_cable() {
    let mut ui = Ui::open("subtractive.ron");
    let (ring, sine) = {
        let app = ui.app_mut();
        let ring = app.session.controller.add_module(&fx::ring::RING).unwrap();
        let sine = app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.session.positions.insert(ring.0, (900.0, 600.0));
        app.session.positions.insert(sine.0, (600.0, 600.0));
        app.commit();
        (ring, sine)
    };
    let tile_line = |ui: &mut Ui| {
        let tile = crate::a11y::tree::tile_id(ring.0);
        ui.a11y_tree()
            .node_by_id(&tile)
            .description()
            .unwrap_or_default()
            .to_string()
    };
    let own = "Not connected, plays its own sine";
    assert_eq!(
        port_said(&mut ui, ring.0, "modulator"),
        (format!("{own}."), format!("Audio input. {own}."), own.to_string())
    );
    assert_eq!(
        param_unused(&mut ui, ring.0, "frequency"),
        (None, "Frequency".to_string())
    );
    let words = tile_line(&mut ui);
    assert!(words.ends_with("Ring Modulator, ring mix. Own sine 100 Hz."), "{words}");

    ui.app_mut()
        .session
        .controller
        .connect_ports(
            sine,
            output!(osc::OSCILLATOR, "out"),
            ring,
            input!(fx::ring::RING, "modulator"),
        )
        .unwrap();
    ui.app_mut().commit();
    let (line, hover, spoken) = port_said(&mut ui, ring.0, "modulator");
    let replaces = ", replaces the own sine";
    assert!(line.ends_with(&format!("{replaces}.")), "{line}");
    assert_eq!(hover, format!("Audio input. Connected{replaces}."));
    assert!(spoken.ends_with(replaces), "{spoken}");
    let unused = "Not used while a modulator cable is connected";
    let (shown, spoken) = param_unused(&mut ui, ring.0, "frequency");
    assert_eq!(shown.as_deref(), Some(unused));
    assert!(spoken.ends_with(&format!(", {unused}")), "{spoken}");
    assert_eq!(param_unused(&mut ui, ring.0, "mix").0, None, "the mix still acts");
    let words = tile_line(&mut ui);
    assert!(
        words.ends_with("Ring Modulator, ring mix. Modulated by a cable. Frequency not used."),
        "{words}"
    );

    let port = kudelma_core::ModuleId(ring.0);
    ui.app_mut()
        .session
        .controller
        .disconnect(kudelma_core::InputRef {
            module: port,
            port: kudelma_core::input_index!(fx::ring::RING, "modulator"),
        })
        .unwrap();
    ui.app_mut().commit();
    assert_eq!(
        port_said(&mut ui, ring.0, "modulator").1,
        format!("Audio input. {own}.")
    );
    assert_eq!(param_unused(&mut ui, ring.0, "frequency").0, None, "the pull");
    let words = tile_line(&mut ui);
    assert!(words.ends_with("Own sine 100 Hz."), "{words}");
}

/// Euclidean rhythm's ports follow its Source as it is set on the tile,
/// which rebuilds no panel (`mode_key`), and a phase cable leaves its
/// clock and reset unused (ADR-0066).
#[test]
fn euclids_ports_follow_its_source_and_a_phase_cable() {
    let mut ui = Ui::open("subtractive.ron");
    let (euclid, clock) = {
        let app = ui.app_mut();
        let euclid = app.session.controller.add_module(&gate::EUCLID).unwrap();
        let clock = app.session.controller.add_module(&clock::CLOCK).unwrap();
        app.session.positions.insert(euclid.0, (900.0, 600.0));
        app.session.positions.insert(clock.0, (600.0, 600.0));
        app.commit();
        (euclid, clock)
    };
    let source = param!(gate::EUCLID, "source").index();
    assert_eq!(
        port_said(&mut ui, euclid.0, "phase").1,
        "Phase input. Not connected, reads bar phase."
    );
    ui.app_mut().set_param(euclid.0, source, 1.0);
    ui.redraw();
    let steps = "Not connected, steps on each clock";
    assert_eq!(
        port_said(&mut ui, euclid.0, "phase"),
        (format!("{steps}."), format!("Phase input. {steps}."), steps.to_string())
    );

    ui.app_mut()
        .session
        .controller
        .connect_ports(
            clock,
            output!(clock::CLOCK, "phase"),
            euclid,
            input!(gate::EUCLID, "phase"),
        )
        .unwrap();
    ui.app_mut().commit();
    let unused = "Not used while a phase cable is connected";
    for input in ["clock", "reset"] {
        let (line, hover, spoken) = port_said(&mut ui, euclid.0, input);
        assert!(line.ends_with(&format!(". {unused}.")), "{line}");
        assert!(hover.ends_with(&format!(". {unused}.")), "{hover}");
        assert!(spoken.ends_with(&format!(". {unused}")), "{spoken}");
    }
    assert_eq!(param_unused(&mut ui, euclid.0, "source").0.as_deref(), Some(unused));
}

/// A sub-patch's inspector gives an exposed control its own hover text when
/// it has one: the String model's Ring row says higher notes die sooner,
/// and the Damping row keeps the comb's description.
#[test]
fn an_exposed_rows_hover_text_is_its_own() {
    let mut ui = Ui::open("string-model.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![5])));
    let _ = ui.redraw();
    let crate::inspector::Inspector::SubPatch(sub) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    let row = |label: &str| {
        sub.params
            .iter()
            .find(|p| p.label == label)
            .unwrap()
            .row
            .description
            .to_string()
    };
    assert!(row("Ring").contains("higher notes die sooner"), "{}", row("Ring"));
    assert!(!row("Damping").contains("higher notes"));
}

/// A number row's value is one control, the value box, with no slider
/// under its label: a continuous parameter's box is a slider to a screen
/// reader. It opens for typing in its own place, so the focus stays on
/// the same part. A digit opens it holding that digit with the caret
/// after it, and Enter opens it holding the value, all of it selected
/// (panel-widgets.md, Inspector).
#[test]
fn the_value_box_is_one_control_and_opens_for_typing() {
    use accesskit::Role;
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let row = ids::row(4, ids::Kind::Param, "cutoff");
    let value = ids::part(&row, "value");
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&value).role(), Role::Slider, "the box");
    let sliders = tree
        .parts_under(&row)
        .iter()
        .filter(|part| !tree.node_by_id(part).is_hidden() && tree.node_by_id(part).role() == Role::Slider)
        .count();
    assert_eq!(sliders, 1, "the box is the row's one slider");
    let draft = |ui: &Ui| ui.app().session.value_draft.as_ref().map(|d| d.draft.text.clone());

    // A digit opens it holding the digit, and the next one adds to it.
    ui.focus(&value);
    ui.typewrite("4");
    let _ = ui.redraw();
    assert_eq!(
        ui.runtime().focused_field(),
        Some(&value),
        "the field takes the box's place"
    );
    ui.typewrite("4");
    assert_eq!(draft(&ui).as_deref(), Some("44"), "the caret is after the first digit");
    ui.tap(Key::Escape, Modifiers::NONE);
    let _ = ui.redraw();
    assert!(draft(&ui).is_none(), "Escape drops the draft");
    assert!(ui.runtime().focused_field().is_none(), "the box is back");

    // Enter opens it holding the value; typing replaces all of it.
    ui.focus(&value);
    ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(ui.runtime().focused_field(), Some(&value));
    let held = draft(&ui).expect("the value to type over");
    assert!(
        held.contains("Hz") || held.chars().any(|c| c.is_ascii_digit()),
        "{held}"
    );
    ui.typewrite("7");
    assert_eq!(draft(&ui).as_deref(), Some("7"), "everything was selected");
}

/// A modulation card's on is a switch with no word beside it, named
/// "Modulation on", that Space turns off and on; its × says which source
/// it takes out and is a target of 24 px or more each way (designer,
/// 2026-12-19; visual-system.md, The inspector).
#[test]
fn a_cards_on_is_a_switch_and_its_remove_names_the_source() {
    let mut ui = Ui::open("modulation.ron");
    let filter = 4;
    let (id, _) = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .find(|(_, a)| a.target.0 == filter)
        .expect("an assignment on the filter");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![filter])));
    let _ = ui.redraw();
    let row = ids::row(filter, ids::Kind::Param, "cutoff");
    let card = ids::assignment(&row, id.0);
    let (on, remove) = (ids::part(&card, "on"), ids::part(&card, "remove"));
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&on).role(), accesskit::Role::Switch);
    assert_eq!(tree.node_by_id(&on).name(), Some("Modulation on"));
    assert_eq!(tree.node_by_id(&remove).name(), Some("Remove modulation from LFO: Out"));
    let target = ui.runtime().bounds(&remove).expect("the ×'s box");
    assert!(target.width >= 24.0 && target.height >= 24.0, "{target:?}");

    let enabled = |ui: &Ui| ui.app().session.controller.graph().assignment(id).unwrap().enabled;
    assert!(enabled(&ui));
    ui.a11y_action(&on, accesskit::Action::Focus);
    assert_eq!(focused(&ui), Some(on.clone()), "the switch has the focus");
    let heard = ui.tap(Key::Space, Modifiers::NONE);
    assert!(!enabled(&ui), "Space turns it off: {heard:?}");
    let _ = ui.redraw();
    ui.tap(Key::Space, Modifiers::NONE);
    assert!(enabled(&ui), "and on again");
}

/// A card's depth is one value box (visual-system.md, The inspector,
/// Modulation): a slider in percent to a screen reader, typed like a
/// parameter's box, with Enter committing one undo step, a true minus
/// sign reading as a hyphen, and Escape dropping the draft. Its bar sits
/// under it, and the parameter's box shows the sum bar.
#[test]
fn a_cards_depth_is_a_value_box_with_its_bar_under_it() {
    let mut ui = Ui::open("modulation.ron");
    let filter = 4;
    let (id, _) = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .find(|(_, a)| a.target.0 == filter)
        .expect("an assignment on the filter");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![filter])));
    let _ = ui.redraw();
    let row = ids::row(filter, ids::Kind::Param, "cutoff");
    let card = ids::assignment(&row, id.0);
    let depth = ids::part(&card, "depth");
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&depth).role(), accesskit::Role::Slider);
    assert_eq!(tree.node_by_id(&depth).name(), Some("Depth"));
    let bar = |ui: &Ui, under: &UiId| ui.runtime().bounds(&ids::part(under, "reach"));
    let shown = ui.runtime().bounds(&depth).expect("the depth box");
    let drawn = bar(&ui, &card).expect("the depth's bar");
    assert!(
        drawn.y >= shown.y + shown.height + crate::style::FOCUS_RING_CLEAR - 0.5,
        "the bar sits under the box, clear of the ring: {shown:?} {drawn:?}"
    );
    assert!(bar(&ui, &row).is_some(), "the parameter's box shows the sum bar");
    let value = ui.runtime().bounds(&ids::part(&row, "value")).expect("the value box");
    assert!(
        (value.x + value.width - (shown.x + shown.width)).abs() < 0.5,
        "one value column: the depth box ends where the value box ends: {value:?} {shown:?}"
    );

    let depth_now = |ui: &Ui| ui.app().session.controller.graph().assignment(id).unwrap().depth;
    let steps = ui.app().session.edits.history.len();
    ui.a11y_action(&depth, accesskit::Action::Focus);
    ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(ui.runtime().focused_field(), Some(&depth), "Enter opens it for typing");
    ui.typewrite("\u{2212}40");
    ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert!((depth_now(&ui) + 0.4).abs() < 1e-6, "{}", depth_now(&ui));
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
    assert!(ui.app().session.value_draft.is_none());
    let fill = ids::part(&ids::part(&card, "reach"), "fill");
    let drawn = ui.runtime().bounds(&fill).expect("the bar's fill");
    assert!(
        (drawn.width - shown.width * 0.2).abs() <= 1.0,
        "40% of the half: {shown:?} {drawn:?}"
    );
    assert!(
        drawn.x + drawn.width <= shown.x + shown.width / 2.0 + 0.5,
        "a negative depth grows left of the middle: {shown:?} {drawn:?}"
    );

    ui.typewrite("9");
    let _ = ui.redraw();
    assert_eq!(ui.runtime().focused_field(), Some(&depth), "a digit opens it");
    ui.tap(Key::Escape, Modifiers::NONE);
    let _ = ui.redraw();
    assert!(ui.app().session.value_draft.is_none(), "Escape drops the draft");
    assert!((depth_now(&ui) + 0.4).abs() < 1e-6, "and changes nothing");
}

/// A row's pin ends its label line, beside the value box, is named for
/// what it shows where ("Show Cutoff on the panel") whether it is pressed
/// or not, is a target of 24 px or more, and Space presses it in, which
/// puts the parameter on the front panel, and lets it out again
/// (visual-system.md, The inspector, Pins; designer, 2026-12-19).
#[test]
fn a_rows_pin_shows_it_on_the_panel_and_says_when_it_is_pressed() {
    let mut ui = Ui::open("modulation.ron");
    let filter = 4;
    ui.send(Message::Canvas(CanvasEvent::Select(vec![filter])));
    let _ = ui.redraw();
    let row = ids::row(filter, ids::Kind::Param, "cutoff");
    let pin = ids::expose(&row, false);
    let pressed = |ui: &mut Ui| ui.a11y_tree().node_by_id(&pin).toggled();
    assert_eq!(ui.a11y_tree().node_by_id(&pin).name(), Some("Show Cutoff on the panel"));
    assert_eq!(pressed(&mut ui), Some(accesskit::Toggled::False));
    let target = ui.runtime().bounds(&pin).expect("the pin's box");
    assert!(target.width >= 24.0 && target.height >= 24.0, "{target:?}");
    let value = ui.runtime().bounds(&ids::part(&row, "value")).expect("the value box");
    assert!(
        (target.center().y - value.center().y).abs() < 1.0,
        "on the label line: {target:?} {value:?}"
    );
    assert!(target.x >= value.x + value.width, "after the value box");

    let shown = |ui: &Ui| {
        ui.app()
            .session
            .hierarchy
            .exposed_items(kudelma_patch::FRONT_PANEL)
            .count()
    };
    let before = shown(&ui);
    ui.a11y_action(&pin, accesskit::Action::Focus);
    let _ = ui.tap(Key::Space, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(shown(&ui), before + 1, "Space shows it on the panel");
    assert_eq!(pressed(&mut ui), Some(accesskit::Toggled::True));
    assert_eq!(ui.a11y_tree().node_by_id(&pin).name(), Some("Show Cutoff on the panel"));
    let _ = ui.tap(Key::Space, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(shown(&ui), before, "and takes it off");
    assert_eq!(pressed(&mut ui), Some(accesskit::Toggled::False));
}
