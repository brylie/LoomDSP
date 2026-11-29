//! Tab and Shift+Tab through every view: each focus stop is reached, the
//! ring shows, and the accessibility tree follows (ui-layer.md, phase 3
//! criterion; section 6, rules 1 to 5).

use super::*;
use std::collections::{HashMap, HashSet};

/// The most Tab presses a walk takes before it gives up on a repeat.
const MOST_STEPS: usize = 200;

/// One view to walk: its name, the harness with it open, and whether it is
/// an overlay, which keeps Tab inside it.
struct View {
    /// What the failure messages call it.
    name: &'static str,
    /// The harness, with the view open as a user opens it.
    ui: crate::ui_test::Ui,
    /// True for an overlay or a question, whose Tab loop is its own.
    modal: bool,
    /// A folder the view reads, kept until the walk is done.
    _folder: Option<crate::recovery::tests::TempDir>,
}

/// Every view and overlay that Tab walks, each opened through the runtime,
/// as a user opens it, so the focus an overlay takes as it opens is where
/// the walk starts (section 6, rule 4). `with_every_view` opens most of
/// them by changing the app directly, which leaves no focus inside an
/// overlay, and with no focus Tab enters no stop above the panels
/// (`Runtime::tab`), so its states cannot be walked.
///
/// The menus (the tile menu, the probe menu, and Recent) are left out on
/// purpose: their items are walked by the arrow keys, and Tab closes a menu
/// and goes on as from the element that opened it (section 6, rule 8).
fn views() -> Vec<View> {
    let open = |name: &'static str, modal: bool, change: &dyn Fn(&mut crate::ui_test::Ui, u32)| {
        let (app, module, _) = app_with_filter();
        let mut ui = crate::ui_test::Ui::with_app(app);
        let _ = ui.redraw();
        change(&mut ui, module);
        let _ = ui.redraw();
        View {
            name,
            ui,
            modal,
            _folder: None,
        }
    };
    let select = |ui: &mut crate::ui_test::Ui, module: u32, tab: crate::matrix::Tab| {
        ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
        ui.app_mut().right_tab = tab;
    };
    // Your patches opens on a library folder, which the preferences name.
    let library = crate::recovery::tests::TempDir::new("tab-walk-library");
    let mut patches = open("Your patches", true, &|_, _| {});
    let mut preferences = patches.ui.app().rig.store.saved().clone();
    preferences.library = Some(library.0.clone());
    let _ = patches.ui.app_mut().rig.store.save(preferences);
    patches.ui.send(Message::File(crate::FileAction::Browse));
    let _ = patches.ui.redraw();
    patches._folder = Some(library);
    vec![
        patches,
        open("the canvas", false, &|_, _| {}),
        open("Inspector tab, a tile selected", false, &|ui, module| {
            select(ui, module, crate::matrix::Tab::Inspector);
        }),
        open("Matrix tab, a tile selected", false, &|ui, module| {
            select(ui, module, crate::matrix::Tab::Matrix);
        }),
        open("Preferences", true, &|ui, _| {
            ui.send(Message::Preferences(crate::settings::Message::Open));
        }),
        open("chooser over Preferences", true, &|ui, _| {
            ui.send(Message::Preferences(crate::settings::Message::Open));
            ui.send(Message::Preferences(crate::settings::Message::ChooseLicence));
        }),
        open("chooser for the patch", true, &|ui, _| {
            ui.send(Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
        }),
        open("help", true, &|ui, _| ui.send(Message::ShowHelp)),
        open("the module browser", true, &|ui, _| ui.send(Message::OpenBrowser)),
        open("a question", true, &|ui, _| {
            ui.app_mut().overlays.question = Some(crate::question::Question::error("No".to_string()));
            ui.send(Message::Tick);
        }),
    ]
}

/// The focus stops a keyboard user should meet in the tree `update`, by
/// the UI ID of the node that stands for each stop. A shown node
/// that offers Focus is a stop, but the spec makes some groups one stop:
/// a toolbar, a radio group, and a grid are one stop each (section 6,
/// rules 2 and 9), so a node inside one stands for its group's node. On the
/// canvas, Tab walks the tiles (rule 1), and a tile's controls and ports
/// are reached from the tile by Enter and the arrows, so only the tiles are
/// stops; the canvas's own node is a focus target Tab passes over (rule 2).
fn stops(ui: &crate::ui_test::Ui, update: &TreeUpdate) -> HashSet<UiId> {
    let tiles: HashSet<UiId> = ui
        .app()
        .session
        .scene
        .reading_order()
        .iter()
        .map(|tile| tile_id(tile.id))
        .collect();
    let canvas = canvas_id();
    update
        .nodes
        .iter()
        .filter(|(_, node)| node.supports_action(Action::Focus) && !node.is_hidden())
        .filter(|(id, _)| {
            let ui_id = ui.ui_id_of(*id);
            match &ui_id {
                Some(ui_id) if ui_id.is_under(&canvas) => tiles.contains(ui_id),
                _ => true,
            }
        })
        .map(|(id, _)| stop_id(ui, update, *id))
        .collect()
}

/// The UI ID of the node that stands for the stop `id` is part of
/// ([`stop_of`]). Every stop's node has one.
fn stop_id(ui: &crate::ui_test::Ui, update: &TreeUpdate, id: NodeId) -> UiId {
    let stop = stop_of(update, id);
    ui.ui_id_of(stop)
        .unwrap_or_else(|| panic!("the stop node {stop:?} has a UI ID"))
}

/// The node that stands for the stop `id` is part of in `update`: its
/// nearest toolbar, radio group, or grid above it, or itself.
fn stop_of(update: &TreeUpdate, id: NodeId) -> NodeId {
    let parent: HashMap<NodeId, NodeId> = update
        .nodes
        .iter()
        .flat_map(|(id, node)| node.children().iter().map(move |child| (*child, *id)))
        .collect();
    let role = |id: NodeId| update.nodes.iter().find(|(n, _)| *n == id).map(|(_, node)| node.role());
    let mut above = parent.get(&id).copied();
    while let Some(up) = above {
        if matches!(
            role(up),
            Some(Role::Toolbar | Role::RadioGroup | Role::Grid | Role::TreeGrid)
        ) {
            return up;
        }
        above = parent.get(&up).copied();
    }
    id
}

/// Presses Tab, or Shift+Tab when `back` is set, in `view` until the focus
/// comes back to where a press already put it, and returns the stops it
/// landed on. At each step it checks the ring and the tree, and names the
/// view and the step when either fails: the runtime has the focus; a ring
/// shows around the focused element, unless that is the canvas, which
/// rings its tile itself (`Custom::draws_own_focus`; section 6, rule 3):
/// there the tile's ring is its selection outline, drawn from the one
/// selected tile this checks;
/// and the tree's focused node is the runtime's focused element, or on the
/// canvas the selected tile (rule 5; section 9, rule 6).
fn walk(view: &mut View, back: bool) -> HashSet<UiId> {
    let name = view.name;
    let ui = &mut view.ui;
    let modifiers = if back { Modifiers::SHIFT } else { Modifiers::NONE };
    let way = if back { "Shift+Tab" } else { "Tab" };
    let mut seen = HashSet::new();
    let mut landed = HashSet::new();
    for step in 0..MOST_STEPS {
        ui.tap(Key::Tab, modifiers);
        let _ = ui.redraw();
        let update = ui.a11y_update();
        let reported = ui.ui_id_of(update.focus);
        let focused = ui.runtime().focused().cloned();
        let ring = ui.runtime().focus_ring().map(|(id, _)| id);
        let at = format!("{name}, {way} {step}: focus {focused:?}, ring {ring:?}, tree {reported:?}");
        let Some(focused) = focused else {
            panic!("{at}: the focus was lost");
        };
        if focused == canvas_id() {
            assert_eq!(ring, None, "{at}: the canvas rings its tile itself");
            let selected: Vec<u32> = ui.app().session.selection.iter().copied().collect();
            assert_eq!(selected.len(), 1, "{at}: Tab on the canvas selects one tile");
            assert_eq!(reported, Some(tile_id(selected[0])), "{at}: the tree is on the tile");
        } else {
            assert_eq!(ring.as_ref(), Some(&focused), "{at}: a ring shows around the focus");
            assert_eq!(reported.as_ref(), Some(&focused), "{at}: the tree follows the focus");
        }
        if !seen.insert((focused, reported)) {
            return landed;
        }
        landed.insert(stop_id(ui, &update, update.focus));
    }
    panic!("{name}: {way} never came back to a stop after {MOST_STEPS} presses");
}

/// Where a walk in `view` starts. `Nothing` is the view as it opened.
/// `Column` moves the canvas's focus to the right column first, with
/// Ctrl+Tab, which keeps the selection and so the selected tile's rows
/// (section 6, rule 7). `TabList` goes on from there by Shift+Tab to the
/// right column's tab list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    /// As the view opened.
    Nothing,
    /// In the right column, the canvas left by Ctrl+Tab.
    Column,
    /// On the right column's tab list.
    TabList,
}

/// Moves the focus in `view` to where `start` says, and checks it got
/// there.
fn start_at(view: &mut View, start: Start) {
    let name = view.name;
    let ui = &mut view.ui;
    if start == Start::Nothing {
        return;
    }
    if ui.runtime().focused() == Some(&canvas_id()) {
        ui.tap(Key::Tab, Modifiers::CONTROL);
        let _ = ui.redraw();
        let focused = ui.runtime().focused();
        assert!(
            focused.is_some_and(|id| *id != canvas_id()),
            "{name}: Ctrl+Tab left the canvas for the right column, not {focused:?}"
        );
    }
    if start == Start::TabList {
        let on_tabs = |ui: &mut crate::ui_test::Ui| {
            let update = ui.a11y_update();
            update
                .nodes
                .iter()
                .any(|(id, node)| *id == update.focus && node.role() == Role::Tab)
        };
        for _ in 0..MOST_STEPS {
            if on_tabs(ui) {
                return;
            }
            ui.tap(Key::Tab, Modifiers::SHIFT);
            let _ = ui.redraw();
        }
        panic!("{name}: Shift+Tab never reached the tab list");
    }
}

/// The phase 3 criterion "Tab and Shift+Tab reach every interactive
/// element in every view, with a visible ring, and the screen reader
/// follows", in each view of [`views`]. Every press of every walk checks
/// the ring and the tree ([`walk`]).
///
/// A stop is reached when a Tab or Shift+Tab press lands the focus on it,
/// or on any part of a group that is one stop ([`stops`]); where a walk
/// starts does not count. Each walk presses one key until the focus comes
/// back to a place a press already put it.
///
/// In an overlay or a question, Tab and Shift+Tab loop inside it, so each
/// walk alone, from the focus the overlay took as it opened, reaches every
/// stop it shows (section 6, rule 4).
///
/// The main window is not one loop, by the spec (rule 1, and rule 2's
/// table), so it has three walks, and together they reach every stop:
/// - Tab as the view opened goes to the canvas, its home element, which
///   keeps Tab and walks its tiles in a loop: it reaches every tile.
/// - Tab from the right column's tab list goes through the column, out to
///   the toolbar, and into the canvas: it reaches every stop but the tab
///   list itself, which no plain Tab lands on. The table sends Tab from the
///   toolbar into the canvas, and the canvas keeps Tab, so the tab list is
///   reached only by Shift+Tab and Ctrl+Tab.
/// - Shift+Tab, from nothing or from the right column after Ctrl+Tab when a
///   tile is selected, goes back through the column, the tab list, and the
///   toolbar. With nothing selected it then wraps to the column's last stop,
///   so it alone reaches every stop outside the canvas. With a tile
///   selected it goes from the toolbar into the canvas instead
///   (`App::tab_from` in `chrome.rs`: with a module's rows and no bar, the
///   step back from the top run's first stop is the runtime's, which is
///   none, so the key goes on to the canvas), so the rows below the column's
///   first stop are left to Tab. The spec's table names only the bar's last
///   stop there, and says nothing for an empty bar, so this is not checked.
#[test]
fn tab_and_shift_tab_reach_every_stop_with_a_ring_and_the_tree_follows() {
    let walks = [(Start::Nothing, false), (Start::TabList, false), (Start::Column, true)];
    let mut reached: HashMap<&'static str, HashSet<UiId>> = HashMap::new();
    let mut wanted: HashMap<&'static str, HashSet<UiId>> = HashMap::new();
    for (start, back) in walks {
        for mut view in views() {
            let name = view.name;
            if view.modal && start == Start::TabList {
                continue;
            }
            start_at(&mut view, start);
            let update = view.ui.a11y_update();
            let all = stops(&view.ui, &update);
            assert!(!all.is_empty(), "{name}: something to reach");
            let tiles: HashSet<UiId> = all.iter().filter(|id| id.is_under(&canvas_id())).cloned().collect();
            let tab_list: HashSet<UiId> = update
                .nodes
                .iter()
                .filter(|(_, node)| node.role() == Role::Tab)
                .filter_map(|(id, _)| view.ui.ui_id_of(*id))
                .filter(|id| all.contains(id))
                .collect();
            let selected = !view.ui.app().session.selection.is_empty();
            let expected: HashSet<UiId> = match (view.modal, start, back) {
                (true, _, _) => all.clone(),
                (false, Start::Nothing, false) => tiles.clone(),
                (false, _, false) => all.difference(&tab_list).cloned().collect(),
                (false, _, true) if selected => tab_list.clone(),
                (false, _, true) => all.difference(&tiles).cloned().collect(),
            };
            let landed = walk(&mut view, back);
            let way = format!("{} from {start:?}", if back { "Shift+Tab" } else { "Tab" });
            let missed = sorted(expected.difference(&landed));
            assert!(missed.is_empty(), "{name}: {way} never reached {missed:?}");
            let outside = sorted(landed.difference(&all));
            assert!(
                outside.is_empty(),
                "{name}: {way} reached {outside:?}, which is no stop shown"
            );
            reached.entry(name).or_default().extend(landed);
            // The stops of the view with its selection kept: the rows of
            // the selected tile show only then.
            if start == Start::Column {
                wanted.insert(name, all);
            }
        }
    }
    for (name, all) in wanted {
        let missed = sorted(all.difference(&reached[name]));
        assert!(
            missed.is_empty(),
            "{name}: Tab and Shift+Tab together never reached {missed:?}"
        );
    }
}

/// `ids` as sorted text, for a failure message.
fn sorted<'a>(ids: impl Iterator<Item = &'a UiId>) -> Vec<String> {
    let mut names: Vec<String> = ids.map(ToString::to_string).collect();
    names.sort();
    names
}
