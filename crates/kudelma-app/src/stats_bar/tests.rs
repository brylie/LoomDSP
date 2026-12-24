//! Tests for the stats bar drawn by `kudelma-ui` (plan 3.2, row 1): what a
//! screen reader meets, the pointer and the keys on its ×, the developer
//! switches, hover text, and the room it leaves the canvas above it.

use super::*;
use crate::ui_test::Ui;
use accesskit::{Action as KitAction, Role as KitRole, Toggled};
use kudelma_ui_core::{Key, Modifiers, Point, UiId};

/// The subtractive patch with module 4 selected, so the inspector shows
/// its rows and no patch info fields, and an error kept in the bar.
fn ui_with_error() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    // Selected as the canvas selects, so the canvas takes the focus.
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![4])));
    ui.app_mut().alerts.error(alerts::Cause::File, "save failed");
    ui.redraw();
    ui
}

/// The UI ID written `text`.
fn id(text: &str) -> UiId {
    text.parse().expect("a UI ID")
}

/// A key going down and coming up.
fn tap(ui: &mut Ui, key: Key) {
    ui.tap(key, Modifiers::NONE);
}

/// The bar sits at the window's foot, as high as the token and as wide
/// as the window, and the canvas ends where the bar starts.
#[test]
fn the_bar_sits_at_the_foot_below_the_canvas() {
    let mut ui = Ui::open("subtractive.ron");
    ui.lay_out_panels();
    let bar = ui.runtime().bounds(&stats_id()).expect("the bar is laid out");
    assert_eq!(bar.height, style::STATS_BAR_HEIGHT);
    assert_eq!(bar.y + bar.height, crate::WINDOW.height);
    assert_eq!(bar.width, crate::WINDOW.width);
    let canvas = ui.canvas();
    assert!(
        canvas.bounds.y + canvas.bounds.height <= bar.y,
        "the canvas ends above the bar: {canvas:?}"
    );
}

/// The bar is a group named "Status bar". Its plain items are labels with
/// the text shown, hover text is the description, and ordinary status text
/// is a label. A warning in the status line is a status, so it is
/// announced (ui-layer.md, section 7, the role table).
#[test]
fn the_bar_reports_its_items_and_the_status() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().alerts.say("Saved");
    let tree = ui.a11y_tree();
    let bar = tree.node_by_id(&stats_id());
    assert_eq!(bar.role(), KitRole::Group);
    assert_eq!(bar.name(), Some("Status bar"));
    assert!(bar.bounds().is_some(), "placed by the runtime's layout");
    let model = ui.app().bars_model();
    for item in &model.items {
        let found = tree.node_by_id(&stats_id().with(item.name));
        assert_eq!(found.value(), Some(item.text.as_str()), "{}", item.name);
        assert_eq!(found.description(), item.hover.as_deref(), "{}", item.name);
        let alert = item.kind == bars::Kind::Alert;
        assert_eq!(
            found.role(),
            if alert { KitRole::Status } else { KitRole::Label },
            "{}",
            item.name
        );
    }
    let status = tree.node_by_id(&stats_id().with("status"));
    assert_eq!(status.role(), KitRole::Label);
    assert_eq!(status.value(), Some("Saved"));
    assert_eq!(
        status.description(),
        None,
        "hover text that repeats the value is not read twice"
    );

    ui.app_mut().alerts.warn("The audio device is gone");
    let tree = ui.a11y_tree();
    let status = tree.node_by_id(&status_node(ui.app().alerts.spoken()));
    assert_eq!(status.role(), KitRole::Status);
    assert!(status.name().is_some_and(|text| text.contains("gone")));
    assert_eq!(status.live(), Some(accesskit::Live::Polite), "a role alone is silent");
}

/// The × is a button named by its hover text, a focus stop. A click, Enter,
/// Space, and a screen reader's Click each dismiss the error, through the
/// one message (section 3, rule 4).
#[test]
fn the_x_dismisses_by_pointer_key_and_screen_reader() {
    let dismiss = id(bars::STATUS_DISMISS_ID);
    for way in ["click", "enter", "space", "reader"] {
        let mut ui = ui_with_error();
        let tree = ui.a11y_tree();
        let x = tree.node_by_id(&dismiss);
        assert_eq!(x.role(), KitRole::Button);
        assert_eq!(x.name(), Some("Dismiss this error"));
        assert!(x.offers(KitAction::Click) && x.offers(KitAction::Focus), "{way}");
        match way {
            "click" => {
                let at = ui.runtime().bounds(&dismiss).expect("the ×").center();
                ui.move_to(at);
                ui.press();
                ui.release();
            }
            "enter" | "space" => {
                // From nothing: no tile selected either, or the canvas
                // holds the keys and walks its tiles (section 6, rule 1).
                ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(Vec::new())));
                ui.redraw();
                ui.tap(Key::Tab, Modifiers::SHIFT);
                assert_eq!(
                    ui.runtime().focused(),
                    Some(&dismiss),
                    "Shift+Tab from nothing reaches the ×, the last stop"
                );
                tap(&mut ui, if way == "enter" { Key::Enter } else { Key::Space });
            }
            _ => ui.a11y_action(&dismiss, KitAction::Click),
        }
        ui.redraw();
        assert!(ui.app().alerts.kept().is_empty(), "{way} dismissed it");
    }
}

/// The developer switches are switches. Space on a focused one turns it,
/// and so does a screen reader's Click; without the tools there are none.
#[test]
fn the_developer_switches_turn_with_space_and_a_screen_reader() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().session.selection = [4].into_iter().collect();
    ui.app_mut().dev_tools = true;
    ui.redraw();
    let measure = id(bars::MEASURE_ID);
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&measure).role(), KitRole::Switch);
    assert_eq!(tree.node_by_id(&measure).name(), Some("Measure"));
    assert_eq!(tree.node_by_id(&measure).toggled(), Some(Toggled::False));
    assert_eq!(tree.node_by_id(&id(bars::MOVE_CAMERA_ID)).name(), Some("Move camera"));

    let back = |ui: &mut Ui| {
        ui.tap(Key::Tab, Modifiers::SHIFT);
    };
    // From nothing: no tile selected either (section 6, rule 1).
    ui.app_mut().session.selection.clear();
    ui.redraw();
    back(&mut ui);
    back(&mut ui);
    assert_eq!(ui.runtime().focused(), Some(&measure));
    tap(&mut ui, Key::Space);
    ui.redraw();
    assert!(ui.app().measuring, "Space turned it on");
    tap(&mut ui, Key::Enter);
    ui.redraw();
    assert!(ui.app().measuring, "Enter does not turn a switch");

    ui.a11y_action(&measure, KitAction::Click);
    ui.redraw();
    assert!(!ui.app().measuring, "a screen reader's Click turned it off");

    ui.app_mut().dev_tools = false;
    assert!(ui.app().bar_click(&measure).is_none(), "no switch, no click");
}

/// Hover text: the × shows its own over the status line's, and the status
/// line shows all of its text, at once.
#[test]
fn hover_text_shows_over_the_bar() {
    let mut ui = ui_with_error();
    let x = ui.runtime().bounds(&id(bars::STATUS_DISMISS_ID)).expect("the ×");
    ui.move_to(x.center());
    ui.lay_out_panels();
    let (shown, rect) = ui.runtime().hover_text().expect("the ×'s hover text");
    assert_eq!(shown, &id(bars::STATUS_DISMISS_ID));
    assert!(rect.y + rect.height <= x.y, "above the ×");
    let status = ui.runtime().bounds(&stats_id().with("status")).expect("the status");
    ui.move_to(Point::new(status.x + 4.0, status.center_y()));
    ui.lay_out_panels();
    assert_eq!(
        ui.runtime().hover_text().map(|(id, _)| id.clone()),
        Some(status_node(ui.app().alerts.spoken()))
    );
}

/// The space above the bar takes no point: with the bar's panels there, a
/// press on a tile still selects its module, and one on the toolbar still
/// reaches its button.
#[test]
fn presses_above_the_bar_reach_the_canvas_and_the_toolbar() {
    let mut ui = Ui::open("subtractive.ron");
    ui.lay_out_panels();
    let found = crate::control::Found {
        canvas: Some(ui.canvas()),
        ..Default::default()
    };
    let tile = crate::control::locate(ui.app(), "4", &found).expect("module 4 is on the canvas");
    ui.move_to(Point::new(tile.x + 8.0, tile.y + 4.0));
    ui.press();
    ui.release();
    assert!(ui.app().session.selection.contains(&4), "the press reached the canvas");
    let heard = ui.click_text("View");
    assert!(
        heard.iter().any(|m| matches!(m, Message::BarMenu(_))),
        "the press reached the toolbar: {heard:?}"
    );
}

/// While a panel owns the input, the bar's nodes are hidden with the rest
/// of the window, so the root's shown children no longer hold the bar.
#[test]
fn the_bar_is_hidden_below_an_open_panel() {
    let mut ui = ui_with_error();
    let shown = |ui: &mut Ui| {
        ui.a11y_tree()
            .root()
            .children()
            .iter()
            .any(|child| child.name() == Some("Status bar"))
    };
    assert!(shown(&mut ui), "the bar shows");
    ui.app_mut().overlays.open_file_with_recent(Vec::new());
    ui.redraw();
    assert!(!shown(&mut ui), "the bar is hidden below the open list");
}

/// The subtractive patch with nothing selected, so patch info's two fields
/// show above the bar, with an error kept in the bar or none.
fn ui_with_patch_info(error: bool) -> Ui {
    let mut ui = Ui::open("../../examples/dev/blank-info.ron");
    if error {
        ui.app_mut().alerts.error(alerts::Cause::File, "save failed");
    }
    ui.redraw();
    ui
}

/// Clicks into patch info's Authors box, as a user does.
fn click_authors(ui: &mut Ui) {
    let label = ui.text("Authors, one per line").expect("the patch form shows");
    ui.move_to(Point::new(label.center_x(), label.y + label.height + 14.0));
    ui.press();
    ui.release();
}

/// Where the keyboard is: the focused field, and the focused element.
fn at(ui: &mut Ui) -> (Option<UiId>, Option<UiId>) {
    (ui.focused_field(), ui.runtime().focused().cloned())
}

/// Tab in reading order (section 6, rule 3; Brylie's decisions,
/// 2026-11-18, 2026-11-19, and 2026-11-25): Tab from nothing is the
/// canvas's, as before; patch info's stops are the runtime's since plan
/// 3.2, row 4d, top to bottom; past its last, Keyboard shortcuts, the
/// bar's ×; past the ×, the order wraps to the toolbar's first button,
/// New. Shift+Tab before patch info's first stop reaches the top run's
/// last stop, which at the top level is the toolbar's one stop, on its
/// first button the first time.
#[test]
fn tab_reads_the_canvas_patch_info_the_bar_then_the_toolbar() {
    let [authors, tags] = crate::patch_info::text_fields();
    let patch = crate::inspector::ids::patch();
    let part = |key: &'static str| crate::inspector::ids::part(&patch, key);
    let x = id(bars::STATUS_DISMISS_ID);
    let new = crate::toolbar::toolbar_id().with("file");
    let mut from_nothing = ui_with_patch_info(true);
    tap(&mut from_nothing, Key::Tab);
    assert_eq!(
        at(&mut from_nothing),
        (None, Some(crate::canvas::canvas_id())),
        "from nothing, the canvas"
    );
    assert!(
        !from_nothing.app().session.selection.is_empty(),
        "the canvas took it, as before"
    );

    let mut ui = ui_with_patch_info(true);
    click_authors(&mut ui);
    assert_eq!(ui.runtime().focused(), Some(&authors));
    for stop in [part("add_credit"), tags, part("choose_licence"), part("shortcuts")] {
        tap(&mut ui, Key::Tab);
        assert_eq!(ui.runtime().focused(), Some(&stop));
    }
    tap(&mut ui, Key::Tab);
    assert_eq!(at(&mut ui), (None, Some(x.clone())), "past patch info, the bar");
    assert!(ui.runtime().focus_ring().is_some(), "from the keyboard, with a ring");
    tap(&mut ui, Key::Tab);
    assert_eq!(
        at(&mut ui),
        (None, Some(new.clone())),
        "past the bar, the toolbar's first"
    );

    // Back the other way: before patch info's first stop, the tab list,
    // then the canvas's last tile, as reading order goes (Brylie's
    // decision, 2026-11-29).
    let mut ui = ui_with_patch_info(true);
    click_authors(&mut ui);
    ui.tap(Key::Tab, Modifiers::SHIFT);
    let inspector = crate::tabs::tab_id(crate::matrix::Tab::Inspector);
    assert_eq!(at(&mut ui), (None, Some(inspector)), "before patch info, the tab list");
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(
        at(&mut ui),
        (None, Some(crate::canvas::canvas_id())),
        "before the tab list, the canvas"
    );
    let last = ui.app().session.scene.reading_order().last().map(|tile| tile.id);
    assert_eq!(
        ui.app().session.selection.iter().copied().next(),
        last,
        "on its last tile"
    );
}

/// Shift+Tab from nothing enters the bar's last stop, the last in reading
/// order; before the bar's first, patch info's last stop takes it.
#[test]
fn shift_tab_from_nothing_enters_the_bar() {
    let x = id(bars::STATUS_DISMISS_ID);
    let shortcuts = crate::inspector::ids::part(&crate::inspector::ids::patch(), "shortcuts");
    let mut ui = ui_with_patch_info(true);
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(at(&mut ui), (None, Some(x)), "from nothing, the last stop");
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(
        at(&mut ui),
        (None, Some(shortcuts)),
        "before the bar, patch info's last stop"
    );
}

/// With the sidebar closed, patch info is not shown, so Shift+Tab from
/// the bar's × goes on past it, not into a field that is not laid out
/// (visual-system.md, The sidebar).
#[test]
fn shift_tab_from_the_bar_passes_a_closed_sidebar_by() {
    let x = id(bars::STATUS_DISMISS_ID);
    let mut ui = ui_with_patch_info(true);
    ui.send(crate::Message::ToggleSidebar);
    ui.redraw();
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(at(&mut ui), (None, Some(x.clone())), "from nothing, the last stop");
    ui.tap(Key::Tab, Modifiers::SHIFT);
    let (field, focus) = at(&mut ui);
    assert_eq!(field, None, "no field of patch info");
    let focus = focus.expect("the keys went on");
    assert_ne!(focus, x, "the keys left the ×");
    assert!(!crate::sidebar::holds(&focus), "{focus:?} is in the closed sidebar");
}

/// With no stop in the bar, patch info's stops hand Tab on to the
/// toolbar, which always has a stop: past the last, the toolbar's first
/// button.
#[test]
fn with_no_stop_in_the_bar_the_fields_hand_on_to_the_toolbar() {
    let shortcuts = crate::inspector::ids::part(&crate::inspector::ids::patch(), "shortcuts");
    let mut ui = ui_with_patch_info(false);
    assert!(ui.app().bar_stops().is_empty());
    click_authors(&mut ui);
    for _ in 0..4 {
        tap(&mut ui, Key::Tab);
    }
    assert_eq!(ui.runtime().focused(), Some(&shortcuts));
    tap(&mut ui, Key::Tab);
    assert_eq!(
        at(&mut ui),
        (None, Some(crate::toolbar::toolbar_id().with("file"))),
        "past patch info, the toolbar"
    );
}

/// The app's list of the runtime's stops is the runtime's own order, so
/// the hand-offs and Tab inside each run agree.
#[test]
fn the_app_stops_are_the_runtimes() {
    let mut ui = ui_with_error();
    ui.app_mut().dev_tools = true;
    ui.app_mut().alerts.say("saved");
    ui.redraw();
    ui.lay_out_panels();
    let stops = ui.app().bar_stops();
    assert_eq!(stops.len(), 3, "two switches and the kept error's ×: {stops:?}");
    // A module's rows are the runtime's to order (plan 3.2, row 4d.2): Tab
    // walks them by the runtime's reading order, so the app lists none.
    let inspector = crate::inspector::panel::inspector_id();
    let runtime: Vec<UiId> = ui
        .runtime()
        .focus_stops()
        .iter()
        .filter(|stop| !stop.is_under(&inspector))
        // The canvas is a stop that Tab passes over, reached as the
        // window's home, and none of the app's lists.
        .filter(|stop| **stop != crate::canvas::canvas_id())
        .cloned()
        .collect();
    assert_eq!(runtime, ui.app().our_stops());
}

/// A status longer than the bar is cut, not the fixed items: each keeps its
/// width, and the status starts after the last of them and ends inside the
/// window.
#[test]
fn a_long_status_is_cut_and_the_items_keep_their_width() {
    let mut ui = Ui::open("subtractive.ron");
    let widths = |ui: &mut Ui| -> Vec<(&'static str, f32)> {
        ui.lay_out_panels();
        let model = ui.app().bars_model();
        model
            .items
            .iter()
            .map(|item| {
                let at = ui.runtime().bounds(&stats_id().with(item.name)).expect("laid out");
                (item.name, at.width)
            })
            .collect()
    };
    ui.app_mut().alerts.say("short");
    ui.redraw();
    let before = widths(&mut ui);
    for (name, width) in &before {
        assert!(*width > 0.0, "{name} has a width to keep");
    }
    ui.app_mut().alerts.say("a long message ".repeat(40));
    ui.redraw();
    assert_eq!(widths(&mut ui), before, "each item keeps the width it had");
    let model = ui.app().bars_model();
    let mut right = 0.0_f32;
    for item in &model.items {
        let at = ui.runtime().bounds(&stats_id().with(item.name)).expect("laid out");
        right = right.max(at.x + at.width);
    }
    let status = ui.runtime().bounds(&stats_id().with("status")).expect("the status");
    assert!(status.x >= right, "the status starts after the items: {status:?}");
    assert!(status.x + status.width <= crate::WINDOW.width, "and ends in the window");
}

/// `locate` on a status line too long for the bar gives the part of it
/// that shows, cut by its row, so the point it gives is on visible text.
#[test]
fn locate_on_a_cut_status_gives_the_part_that_shows() {
    let mut ui = Ui::open("subtractive.ron");
    let long = "a long message ".repeat(40);
    ui.app_mut().alerts.say(long.clone());
    ui.redraw();
    ui.lay_out_panels();
    let status = ui.runtime().bounds(&stats_id().with("status")).expect("the status");
    let text = ui
        .runtime()
        .text_bounds(long.trim_end())
        .or_else(|| ui.runtime().text_bounds(&long));
    let text = text.expect("the status shows part of its text");
    assert!(
        text.x >= status.x && text.x + text.width <= status.x + status.width,
        "{text:?} in {status:?}"
    );
    assert!(status.contains(text.center()), "the point is on what shows");
}

/// A screen reader's Focus on the bar's × moves the keyboard there, as the
/// node's Focus action says it does (section 7, rule 6), so Enter then
/// dismisses the error. Focus on a × the bar no longer shows does nothing.
#[test]
fn a_screen_readers_focus_moves_the_keyboard_to_the_x() {
    let x = id(bars::STATUS_DISMISS_ID);
    let mut ui = ui_with_error();
    let node = ui.a11y_tree().node_by_id(&x).node_id();
    ui.a11y_action(&x, KitAction::Focus);
    assert_eq!(ui.runtime().focused(), Some(&x));
    tap(&mut ui, Key::Enter);
    ui.redraw();
    assert!(ui.app().alerts.kept().is_empty(), "Enter on the focused × dismissed it");
    assert!(!ui.app().bar_stops().contains(&x), "and the × is gone");
    // A Focus on the node the × had, sent again, moves nothing now.
    let before = ui.runtime().focused().cloned();
    let request = accesskit::ActionRequest {
        action: KitAction::Focus,
        target_tree: accesskit::TreeId::ROOT,
        target_node: node,
        data: None,
    };
    let _ = ui.accessibility(kudelma_ui::AccessEvent::Action(request));
    ui.redraw();
    assert_eq!(
        ui.runtime().focused().cloned(),
        before,
        "Focus on a gone × does nothing"
    );
}

/// A test's change made outside a turn (`app_mut`) is shown by the next
/// rebuild, and a rebuild that an update causes uses that change up too, so
/// no extra rebuild waits after it.
#[test]
fn a_rebuild_after_an_update_uses_up_a_stale_view() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().alerts.say("changed outside a turn");
    assert!(ui.runtime().view_is_stale());
    let _ = ui.deliver(Message::Tick);
    assert!(!ui.runtime().view_is_stale(), "the update's rebuild used it up");
}

/// A screen reader's Focus on a bar stop ends its open undo group, as a
/// focus move on the canvas does, so a step after it is a step of its own.
#[test]
fn focus_on_a_bar_stop_ends_the_screen_readers_undo_group() {
    use crate::edits::ReaderGroup;
    let mut ui = ui_with_error();
    let knob = id("canvas/4/param/cutoff");
    ui.a11y_action(&knob, KitAction::Increment);
    assert_ne!(
        ui.app().session.edits.reader_group(),
        ReaderGroup::Closed,
        "the step opened a group"
    );
    ui.a11y_action(&id(bars::STATUS_DISMISS_ID), KitAction::Focus);
    assert_eq!(ui.app().session.edits.reader_group(), ReaderGroup::Closed);
}

/// A screen reader's Focus on the bar's ×, while a canvas control has the
/// keyboard, takes the keyboard from the canvas without selecting
/// anything: the selected tile stays selected, and Enter on the × then
/// dismisses the error rather than going to the canvas.
#[test]
fn focus_on_the_x_takes_the_keyboard_from_the_canvas() {
    let mut ui = ui_with_error();
    let knob = id("canvas/4/param/cutoff");
    ui.a11y_action(&knob, KitAction::Focus);
    assert!(ui.app().a11y.focus().is_some(), "the canvas control has the keyboard");
    assert!(
        ui.app().session.selection.contains(&4),
        "Focus on the knob selected its tile"
    );
    let selected = ui.app().session.selection.clone();
    ui.a11y_action(&id(bars::STATUS_DISMISS_ID), KitAction::Focus);
    assert_eq!(ui.app().a11y.focus(), None, "the canvas let go");
    assert_eq!(ui.app().session.selection, selected, "nothing else selected");
    tap(&mut ui, Key::Enter);
    ui.redraw();
    assert!(ui.app().alerts.kept().is_empty(), "Enter on the × dismissed the error");
}

/// A warning that arrives while a screen reader listens reaches it in
/// the next update: the runtime builds again after the turn that changed
/// the stats bar, and sends only what changed.
#[test]
fn a_warning_reaches_a_listening_screen_reader() {
    let reads_warning = |tree: &accesskit::TreeUpdate| {
        tree.nodes
            .iter()
            .any(|(_, node)| node.label().is_some_and(|words| words.contains("Autosave failed")))
    };
    let mut ui = Ui::open("subtractive.ron");
    ui.reader_starts();
    assert!(
        ui.take_sent_changes().first().is_some_and(|first| first.tree.is_some()),
        "the reader's first update is the whole tree"
    );
    ui.app_mut().alerts.warn("Autosave failed");
    ui.send(Message::Tick);
    ui.redraw();
    let changes = ui.take_sent_changes();
    assert!(changes.iter().any(reads_warning), "the warning reached the adapter");
    assert!(
        changes.iter().all(|update| update.tree.is_none()),
        "a change, not the whole tree again"
    );
}

/// A screen reader's Focus on the bar's × lets go of the canvas even when
/// the canvas has not yet taken an earlier Focus: a knob's Focus and the
/// ×'s Focus arrive with no frame between them, so the knob's request is
/// still on its way. On the next frame the canvas must not take the keys
/// back, and Enter must reach the ×.
#[test]
fn focus_on_the_x_cancels_a_canvas_focus_still_on_its_way() {
    let mut ui = ui_with_error();
    let tree = ui.a11y_tree();
    let knob = tree.node_by_id(&id("canvas/4/param/cutoff")).node_id();
    let x = tree.node_by_id(&id(bars::STATUS_DISMISS_ID)).node_id();
    drop(tree);
    for node in [knob, x] {
        let request = accesskit::ActionRequest {
            action: KitAction::Focus,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node,
            data: None,
        };
        let _ = ui.accessibility(kudelma_ui::AccessEvent::Action(request));
    }
    ui.redraw();
    assert_eq!(ui.app().a11y.focus(), None, "the canvas did not take the keys back");
    assert_eq!(ui.runtime().focused(), Some(&id(bars::STATUS_DISMISS_ID)));
    tap(&mut ui, Key::Enter);
    ui.redraw();
    assert!(ui.app().alerts.kept().is_empty(), "Enter on the × dismissed the error");
}

/// With a tile selected and nothing else focused, the canvas holds the
/// keys (section 6, rule 1; Brylie's decision, 2026-11-19): Shift+Tab
/// walks the canvas's tiles, and does not enter the bar, though the bar
/// has a stop.
#[test]
fn shift_tab_with_a_tile_selected_walks_the_canvas() {
    let mut ui = ui_with_error();
    assert!(ui.app().canvas_has_focus(), "tile 4 is selected");
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::canvas::canvas_id()),
        "the bar's × was not entered"
    );
    assert_eq!(ui.app().session.selection.len(), 1, "the canvas selected a tile");
    assert_ne!(ui.app().session.selection, [4].into_iter().collect(), "another one");
}

/// A keyboard user reaches the bar's × with a tile selected: Escape lets
/// the selection go, and Shift+Tab from nothing then enters the bar's last
/// stop, the ×.
#[test]
fn the_x_is_reached_from_a_selected_tile_by_escape_then_shift_tab() {
    let mut ui = ui_with_error();
    let x = id(bars::STATUS_DISMISS_ID);
    tap(&mut ui, Key::Escape);
    ui.redraw();
    assert!(ui.app().session.selection.is_empty(), "Escape let the selection go");
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), Some(&x));
}

/// While audio plays, the load and the dropouts are live values, which a
/// screen reader hears at most every 250 ms; the other readings are plain
/// text (ui-layer.md, section 7, rule 7). A fake host plays, so no real
/// device is named.
#[test]
fn the_load_and_the_dropouts_are_live_values() {
    use crate::devices::fake::{self, Fake};
    let dir = kudelma_test::TempDir::new("stats-live");
    let fake = std::rc::Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let args = crate::Args {
        no_audio: false,
        no_recovery: true,
        devices: crate::devices::Options {
            preferences: Some(dir.join(crate::preferences::FILE_NAME)),
            ..crate::devices::Options::default()
        },
        ..crate::tests::app_args()
    };
    let app = crate::App::boot_with(args, std::rc::Rc::new(fake::Shared(fake.clone())));
    assert!(app.session.engine.stream.is_playing(), "the fake device plays");
    let mut ui = Ui::with_app(app);
    let _ = ui.a11y_tree();
    let live = ui.runtime().access_nodes().live;
    assert!(live.contains(&ui.node_of(&stats_id().with("load"))));
    assert!(live.contains(&ui.node_of(&stats_id().with("dropouts"))));
    assert!(!live.contains(&ui.node_of(&stats_id().with("audio"))));
    assert!(!live.contains(&ui.node_of(&stats_id().with("patch"))));
    // The node carries the reading from the live value table, not the
    // sample the bar keeps room for.
    ui.send(crate::Message::AudioPoll);
    let tree = ui.a11y_tree();
    let load = tree.node_by_id(&stats_id().with("load"));
    let text = load.value().expect("the load has a value").to_string();
    assert!(text.starts_with("load "), "{text}");
    assert_ne!(text, crate::snapshot::LOAD_SAMPLE);
}

/// While audio plays, a new dropout count leaves the bar's panel model as
/// it was, so the bar is not rebuilt, and goes to the live value table
/// instead: the item keeps its sample's room, and its words are the
/// reading (ui-layer.md, section 3, rule 7). A fake host plays.
#[test]
fn a_new_reading_leaves_the_bar_model_alone() {
    use crate::devices::fake::{self, Fake};
    let dir = kudelma_test::TempDir::new("stats-reading");
    let fake = std::rc::Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let args = crate::Args {
        no_audio: false,
        no_recovery: true,
        devices: crate::devices::Options {
            preferences: Some(dir.join(crate::preferences::FILE_NAME)),
            ..crate::devices::Options::default()
        },
        ..crate::tests::app_args()
    };
    let mut app = crate::App::boot_with(args, std::rc::Rc::new(fake::Shared(fake.clone())));
    assert!(app.session.engine.stream.is_playing(), "the fake device plays");
    let now = std::time::Instant::now();
    app.alerts.note_dropouts(5, now);
    let before = app.bar_panel_model();
    app.alerts.note_dropouts(6, now);
    assert_eq!(app.bar_panel_model(), before, "the model is the same");
    let reading = app.live_readings().iter().find_map(|effect| match effect {
        kudelma_ui::Effect::LiveText(id, text) if *id == stats_id().with("dropouts") => Some(text.clone()),
        _ => None,
    });
    assert_eq!(reading.as_deref(), Some("dropouts 6"), "the reading goes to the table");
    assert_eq!(
        crate::snapshot::dropouts_text(12_345),
        crate::snapshot::DROPOUTS_SAMPLE,
        "within its sample"
    );
}

/// A fake host that plays, so the bar shows its load and dropouts. The
/// folder holds the preferences file and goes with the test.
fn playing(name: &str) -> (kudelma_test::TempDir, Ui) {
    use crate::devices::fake::{self, Fake};
    let dir = kudelma_test::TempDir::new(name);
    let fake = std::rc::Rc::new(Fake::new(&[fake::device("Fake A")], &["Keys"]));
    let args = crate::Args {
        no_audio: false,
        no_recovery: true,
        devices: crate::devices::Options {
            preferences: Some(dir.join(crate::preferences::FILE_NAME)),
            ..crate::devices::Options::default()
        },
        ..crate::tests::app_args()
    };
    let app = crate::App::boot_with(args, std::rc::Rc::new(fake::Shared(fake.clone())));
    assert!(app.session.engine.stream.is_playing(), "the fake device plays");
    (dir, Ui::with_app(app))
}

/// The watcher's reading of `load`, latest and highest.
fn load_reading(load: f64) -> Message {
    Message::Audio(crate::audio_watch::Event::Stats {
        dropouts: 0,
        at: std::time::Instant::now(),
        peak: load,
        max: load,
        silenced: false,
        clipped: false,
    })
}

/// Load at Warning (75%) and at Alarm (95%) share the error colour and
/// differ by more than colour: the Alarm is bold, and each one's value
/// ends with its severity in a word, "high" or "overloaded"; below 70% the
/// load is plain, with no word (visual-system.md, Status bar).
#[test]
fn the_loads_warning_and_alarm_differ_by_more_than_colour() {
    let (_dir, mut ui) = playing("stats-severity");
    let red = crate::snapshot::colour_text(style::ERROR_TEXT);
    for (load, severity, bold, word) in [
        (0.75, alerts::Severity::Warning, false, "high"),
        (0.95, alerts::Severity::Alarm, true, "overloaded"),
    ] {
        ui.send(load_reading(load));
        ui.redraw();
        let snapshot = ui.app().ui_snapshot();
        let item = snapshot
            .stats_items
            .iter()
            .find(|item| item.name == "load")
            .expect("the load");
        assert_eq!(item.severity, Some(severity), "at {load}");
        assert_eq!(item.colour.as_deref(), Some(red.as_str()), "at {load}");
        assert_eq!((item.bold, item.word), (bold, Some(word)), "at {load}");
        let tree = ui.a11y_tree();
        let value = tree
            .node_by_id(&stats_id().with("load"))
            .value()
            .unwrap_or_default()
            .to_string();
        assert!(
            value.starts_with("load ") && value.ends_with(&format!(", {word}")),
            "{value}"
        );
        // What the bar paints: the load's run in bold at Alarm only.
        let painted = ui
            .painted(kudelma_ui::Layer::Panels)
            .into_iter()
            .find_map(|piece| match piece {
                kudelma_ui::paint::testing::Painted::Text { text, run } if text.starts_with("load ") => {
                    Some(run.style.weight)
                }
                _ => None,
            })
            .expect("the load is painted");
        let want = if bold {
            kudelma_ui_core::Weight::Bold
        } else {
            kudelma_ui_core::Weight::Regular
        };
        assert_eq!(painted, want, "at {load}");
    }
    ui.send(load_reading(0.3));
    ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let item = snapshot
        .stats_items
        .iter()
        .find(|item| item.name == "load")
        .expect("the load");
    assert_eq!((item.bold, item.word), (false, None), "plain below its Warning");
    let tree = ui.a11y_tree();
    let value = tree
        .node_by_id(&stats_id().with("load"))
        .value()
        .unwrap_or_default()
        .to_string();
    assert!(!value.contains(", high") && !value.contains(", overloaded"), "{value}");
}

/// Output clipping is a warning and silenced bad samples an alarm: both in
/// the error colour, the alarm bold, and each one's value ends with its
/// word (visual-system.md, Status bar).
#[test]
fn the_output_warnings_say_their_severity() {
    let (_dir, mut ui) = playing("stats-output");
    ui.send(Message::Audio(crate::audio_watch::Event::Stats {
        dropouts: 0,
        at: std::time::Instant::now(),
        peak: 0.1,
        max: 0.1,
        silenced: true,
        clipped: true,
    }));
    ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let find = |name: &str| snapshot.stats_items.iter().find(|item| item.name == name).cloned();
    let clipped = find("clipped").expect("clipping shows");
    let silenced = find("silenced").expect("silencing shows");
    assert_eq!((clipped.bold, clipped.word), (false, Some("warning")));
    assert_eq!((silenced.bold, silenced.word), (true, Some("alarm")));
    let tree = ui.a11y_tree();
    for (name, word) in [("clipped", "warning"), ("silenced", "alarm")] {
        let words = tree
            .node_by_id(&stats_id().with(name))
            .name()
            .unwrap_or_default()
            .to_string();
        assert!(words.ends_with(&format!(", {word}")), "{name}: {words}");
    }
}

/// The input's underruns are a warning and a growing dropout count an
/// alarm: both in the error colour, the alarm bold, and each one's value
/// ends with its word (visual-system.md, Status bar; criterion 969).
#[test]
fn the_underruns_warn_and_new_dropouts_alarm() {
    let (_dir, mut ui) = playing("stats-dropouts");
    let red = crate::snapshot::colour_text(style::ERROR_TEXT);
    ui.app_mut().alerts.set_input_drift(Some((3, 1)));
    ui.send(Message::Audio(crate::audio_watch::Event::Stats {
        dropouts: 2,
        at: std::time::Instant::now(),
        peak: 0.1,
        max: 0.1,
        silenced: false,
        clipped: false,
    }));
    ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let find = |name: &str| snapshot.stats_items.iter().find(|item| item.name == name).cloned();
    let input = find("input").expect("the underruns show");
    let dropouts = find("dropouts").expect("the dropouts show");
    assert_eq!(input.severity, Some(alerts::Severity::Warning));
    assert_eq!(dropouts.severity, Some(alerts::Severity::Alarm));
    for item in [&input, &dropouts] {
        assert_eq!(item.colour.as_deref(), Some(red.as_str()), "{}", item.name);
    }
    assert_eq!((input.bold, input.word), (false, Some("warning")));
    assert_eq!((dropouts.bold, dropouts.word), (true, Some("alarm")));
    let tree = ui.a11y_tree();
    // The input's is an alert, whose words are its name; the dropouts' are
    // its value.
    for (name, word) in [("input", "warning"), ("dropouts", "alarm")] {
        let node = tree.node_by_id(&stats_id().with(name));
        let words = node.name().or(node.value()).unwrap_or_default().to_string();
        assert!(words.ends_with(&format!(", {word}")), "{name}: {words}");
    }
}

/// A warning in the status line reads `Warning:` and an error `Error:`,
/// both in the error colour, and only the error's word is bold; no status
/// text is orange (visual-system.md, Status messages; F2).
#[test]
fn a_warning_and_an_error_share_a_colour_and_differ_by_word_and_weight() {
    let red = crate::snapshot::colour_text(style::ERROR_TEXT);
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().alerts.warn("the cable was refused");
    ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    assert_eq!(snapshot.status_look.colour, red);
    assert_eq!(snapshot.status_look.bold, None, "a warning's word is regular");
    assert_eq!(snapshot.status_look.icon, Some("warning"), "an outline triangle");
    assert!(
        ui.painted_texts(kudelma_ui::Layer::Panels)
            .iter()
            .any(|(text, _)| text.starts_with("Warning: "))
    );
    triangle_before(&mut ui, "Warning: ", crate::canvas::canvas_style().icons.warning);
    ui.app_mut().alerts.error(alerts::Cause::File, "save failed");
    ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    assert_eq!(snapshot.status_look.colour, red);
    assert_eq!(snapshot.status_look.bold, Some("Error:"));
    assert_eq!(snapshot.status_look.icon, Some("error"), "a filled triangle");
    triangle_before(&mut ui, "Error: ", crate::canvas::canvas_style().icons.error);
    let orange = crate::snapshot::colour_text(style::ACCENT);
    assert!(
        snapshot
            .stats_items
            .iter()
            .all(|item| item.colour.as_deref() != Some(orange.as_str()))
    );
    assert_ne!(snapshot.status_look.colour, orange);
}

/// The triangle `icon` is painted in the error colour, 12 px, just before
/// the status text that starts with `word`, on its line (visual-system.md,
/// The warning and error triangles; criterion 961).
fn triangle_before(ui: &mut Ui, word: &str, icon: kudelma_style::Icon) {
    let text = ui
        .painted_texts(kudelma_ui::Layer::Panels)
        .into_iter()
        .find(|(text, _)| text.starts_with(word))
        .unwrap_or_else(|| panic!("{word} is painted"))
        .1;
    let run = ui
        .painted(kudelma_ui::Layer::Panels)
        .into_iter()
        .find_map(|piece| match piece {
            kudelma_ui::paint::testing::Painted::Icon(run) if run.icon.stroke == icon.0 => Some(run),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the triangle before {word}"));
    assert_eq!(run.icon.fill, icon.1);
    assert_eq!(run.colour, style::ERROR_TEXT);
    assert_eq!(run.rect.width, style::ICON_ROW);
    assert!(
        run.rect.x + run.rect.width <= text.x,
        "before the word: {run:?} {text:?}"
    );
    assert!((run.rect.center().y - text.center().y).abs() < 4.0, "on its line");
}

/// A fixed item at Warning carries the outline triangle and one at Alarm
/// the filled one, in the error colour, before its text; below its
/// Warning threshold, none (visual-system.md, Status bar).
#[test]
fn a_fixed_item_carries_its_severitys_triangle() {
    let (_dir, mut ui) = playing("stats-triangles");
    for (load, icon) in [(0.75, Some("warning")), (0.95, Some("error")), (0.3, None)] {
        ui.send(load_reading(load));
        ui.redraw();
        let snapshot = ui.app().ui_snapshot();
        let item = snapshot
            .stats_items
            .iter()
            .find(|item| item.name == "load")
            .expect("the load");
        assert_eq!(item.icon, icon, "at {load}");
    }
    ui.send(load_reading(0.95));
    ui.redraw();
    let painted = ui.painted(kudelma_ui::Layer::Panels);
    assert!(painted.iter().any(|piece| matches!(
        piece,
        kudelma_ui::paint::testing::Painted::Icon(run)
            if run.icon.fill == crate::canvas::canvas_style().icons.error.1 && run.colour == style::ERROR_TEXT
    )));
}

/// The output's warnings are announced as they appear, once each, with the
/// focus on the canvas. The input's are announced by words with no counts
/// in them, so a count that goes up says nothing.
#[test]
fn an_audio_warning_is_announced_once_and_its_counts_never() {
    const SILENCE: [&str; 0] = [];
    let (_dir, mut ui) = playing("stats-announced");
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    ui.app_mut().alerts.set_output_warnings(false, true);
    assert_eq!(listener.hears(&mut ui), ["Output clipped, warning"]);
    assert_eq!(listener.hears(&mut ui), SILENCE);
    ui.app_mut().alerts.set_output_warnings(true, true);
    assert_eq!(listener.hears(&mut ui), ["Output: bad samples silenced, alarm"]);
    ui.app_mut().alerts.set_output_warnings(false, false);
    assert_eq!(listener.hears(&mut ui), SILENCE);
    ui.app_mut().alerts.set_input_drift(Some((1, 0)));
    assert_eq!(listener.hears(&mut ui), ["input underruns or overruns, warning"]);
    for counts in [(2, 0), (7, 3)] {
        ui.app_mut().alerts.set_input_drift(Some(counts));
        assert_eq!(listener.hears(&mut ui), SILENCE);
    }
    let tree = ui.a11y_tree();
    let input = tree.node_by_id(&stats_id().with("input"));
    assert_eq!(input.value(), Some("input underruns 7, overruns 3"), "there to be read");
}

/// The input's underruns and overruns show as symbols and numbers, "↓7
/// ↑3", at every width. The words are its accessible value and its hover
/// text (visual-system.md, Status bar, Room for the kept error).
#[test]
fn the_input_counts_show_as_symbols_with_the_words_aloud_and_on_hover() {
    let (_dir, mut ui) = playing("stats-input-short");
    ui.app_mut().alerts.set_input_drift(Some((7, 3)));
    ui.redraw();
    let words = "input underruns 7, overruns 3";
    let shown = ui.text("↓7 ↑3").expect("the short form shows");
    assert!(ui.text(words).is_none(), "the words do not show in the bar");
    let tree = ui.a11y_tree();
    let input = tree.node_by_id(&stats_id().with("input"));
    assert_eq!(input.value(), Some(words), "a screen reader hears the words");
    ui.move_to(shown.center());
    ui.lay_out_panels();
    let hover = ui.painted_texts(kudelma_ui::Layer::Overlays);
    assert!(
        hover.iter().any(|(text, _)| text == words),
        "the words on hover: {hover:?}"
    );
}

/// Silenced output samples show as "Bad samples silenced", so the bar does
/// not read as if the whole output were muted. The words "Output: bad
/// samples silenced" are its accessible value and start its hover text,
/// before the count (visual-system.md, Room for the kept error; navigator
/// ruling #14).
#[test]
fn silenced_samples_show_short_with_the_words_aloud_and_first_on_hover() {
    let (_dir, mut ui) = playing("stats-silenced-short");
    ui.app_mut().alerts.set_output_warnings(true, false);
    ui.redraw();
    let words = "Output: bad samples silenced";
    let shown = ui.text("Bad samples silenced").expect("the short form shows");
    assert!(ui.text(words).is_none(), "the words do not show in the bar");
    let tree = ui.a11y_tree();
    let silenced = tree.node_by_id(&stats_id().with("silenced"));
    assert!(
        format!("{:?} {:?}", silenced.name(), silenced.value()).contains(words),
        "a screen reader hears the words: {:?} {:?}",
        silenced.name(),
        silenced.value()
    );
    ui.move_to(shown.center());
    ui.lay_out_panels();
    let hover = ui.painted_texts(kudelma_ui::Layer::Overlays);
    assert!(
        hover
            .iter()
            .any(|(text, _)| text.starts_with(words) && text.contains("since the engine started")),
        "the words, then the count, on hover: {hover:?}"
    );
}

/// With no MIDI input, the bar shows "MIDI: none", and its accessible text
/// and hover text say "MIDI: no inputs".
#[test]
fn no_midi_input_shows_none_with_the_words_aloud_and_on_hover() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().rig.midi.ports.clear();
    ui.redraw();
    let words = "MIDI: no inputs";
    let shown = ui.text("MIDI: none").expect("the short form shows");
    let tree = ui.a11y_tree();
    let midi = tree.node_by_id(&stats_id().with("midi"));
    // A label's words are its text, which accesskit carries as its value.
    assert_eq!(midi.value(), Some(words), "a screen reader hears the words");
    ui.move_to(shown.center());
    ui.lay_out_panels();
    let hover = ui.painted_texts(kudelma_ui::Layer::Overlays);
    assert!(
        hover.iter().any(|(text, _)| text == words),
        "the words on hover: {hover:?}"
    );
}

/// The kept error's floor follows the error: on the status line while it
/// says the kept error, and on the kept error's own field once a later
/// message takes the status line, which then gives way first. At the
/// window's least width, the field with the error keeps the floor.
#[test]
fn the_floor_follows_the_kept_error() {
    let long = "a message long enough to fill the whole window ".repeat(8);
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut()
        .alerts
        .error(alerts::Cause::File, format!("save failed {long}"));
    let min = kudelma_ui::App::window(ui.app()).min_size.expect("a minimum size");
    ui.resize(min.width, min.height.max(600.0));
    ui.redraw();
    let model = ui.app().bars_model();
    assert!(model.kept.is_none() && model.status.floor, "the status line says it");
    let status = ui.box_of(&stats_id().with("status"));
    assert!(
        status.width >= style::STATS_KEPT_FLOOR,
        "the status line holds {} px",
        status.width
    );
    ui.app_mut().alerts.say(format!("latest {long}"));
    ui.redraw();
    let model = ui.app().bars_model();
    let kept = model.kept.expect("the error has its own field");
    assert!(kept.floor && !model.status.floor, "the floor moved with it");
    let field = ui.box_of(&stats_id().with("kept"));
    assert!(
        field.width >= style::STATS_KEPT_FLOOR,
        "the kept field holds {} px",
        field.width
    );
}

/// No node in the status bar says an arrow: a screen reader hears the
/// short forms' words, "input underruns 12, overruns 34" and "MIDI: no
/// inputs", never "↓" or "↑" (visual-system.md, Status bar, Room for the
/// kept error).
#[test]
fn a_screen_reader_never_hears_the_bars_arrows() {
    let (_dir, mut ui) = playing("stats-no-arrows");
    ui.app_mut().rig.midi.ports.clear();
    ui.app_mut().alerts.set_input_drift(Some((12, 34)));
    ui.redraw();
    assert!(ui.text("↓12 ↑34").is_some(), "the bar shows the arrows");
    let tree = ui.a11y_tree();
    let parts = tree.parts_under(&stats_id());
    assert!(parts.len() > 3, "the bar's nodes: {parts:?}");
    for part in parts {
        let node = tree.node_by_id(&part);
        for said in [node.name(), node.value(), node.description()].into_iter().flatten() {
            assert!(!said.contains(['↓', '↑']), "{part} says {said:?}");
        }
    }
    let input = tree.node_by_id(&stats_id().with("input"));
    assert_eq!(input.value(), Some("input underruns 12, overruns 34"));
    let midi = tree.node_by_id(&stats_id().with("midi"));
    assert_eq!(midi.value(), Some("MIDI: no inputs"));
}
