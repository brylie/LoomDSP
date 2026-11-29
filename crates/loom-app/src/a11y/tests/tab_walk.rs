//! Tab and Shift+Tab through every view: each focus stop is reached, the
//! ring shows, and the accessibility tree follows (ui-layer.md, phase 3
//! criterion; section 6, rules 1 to 5).

use super::*;
use std::collections::{HashMap, HashSet};

/// The most Tab presses a walk takes before it gives up on a repeat.
const MOST_STEPS: usize = 200;

/// One view to walk: its name and the harness with it open.
struct View {
    /// What the failure messages call it.
    name: &'static str,
    /// The harness, with the view open as a user opens it.
    ui: crate::ui_test::Ui,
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
    let open = |name: &'static str, change: &dyn Fn(&mut crate::ui_test::Ui, u32)| {
        let (app, module, _) = app_with_filter();
        let mut ui = crate::ui_test::Ui::with_app(app);
        let _ = ui.redraw();
        change(&mut ui, module);
        let _ = ui.redraw();
        View {
            name,
            ui,
            _folder: None,
        }
    };
    let select = |ui: &mut crate::ui_test::Ui, module: u32, tab: crate::matrix::Tab| {
        ui.send(Message::Canvas(CanvasEvent::Select(vec![module])));
        ui.app_mut().right_tab = tab;
    };
    // Your patches opens on a library folder, which the preferences name.
    let library = crate::recovery::tests::TempDir::new("tab-walk-library");
    let mut patches = open("Your patches", &|_, _| {});
    let mut preferences = patches.ui.app().rig.store.saved().clone();
    preferences.library = Some(library.0.clone());
    let _ = patches.ui.app_mut().rig.store.save(preferences);
    patches.ui.send(Message::File(crate::FileAction::Browse));
    let _ = patches.ui.redraw();
    patches._folder = Some(library);
    vec![
        patches,
        open("the canvas", &|_, _| {}),
        open("Inspector tab, a tile selected", &|ui, module| {
            select(ui, module, crate::matrix::Tab::Inspector);
        }),
        open("Matrix tab, a tile selected", &|ui, module| {
            select(ui, module, crate::matrix::Tab::Matrix);
        }),
        open("Preferences", &|ui, _| {
            ui.send(Message::Preferences(crate::settings::Message::Open));
        }),
        open("chooser over Preferences", &|ui, _| {
            ui.send(Message::Preferences(crate::settings::Message::Open));
            ui.send(Message::Preferences(crate::settings::Message::ChooseLicence));
        }),
        open("chooser for the patch", &|ui, _| {
            ui.send(Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
        }),
        open("help", &|ui, _| ui.send(Message::ShowHelp)),
        open("the module browser", &|ui, _| ui.send(Message::OpenBrowser)),
        open("a question", &|ui, _| {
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

/// What one walk met: the stops it landed on, and the stops the window
/// showed while it walked.
struct Walked {
    /// Each stop a press landed on, as [`stop_id`] names it.
    landed: HashSet<UiId>,
    /// Each stop shown after a press that left the focus outside the
    /// canvas, and every tile. While a tile has the focus, the right
    /// column shows that tile's rows, which Tab leaves behind as it walks
    /// on to the next tile, so those rows count only where the walk leaves
    /// the canvas with that tile selected.
    shown: HashSet<UiId>,
}

/// Presses Tab, or Shift+Tab when `back` is set, in `view` until the focus
/// comes back to where a press already put it, and returns what it met.
/// At each step it checks the ring and the tree, and names the view and
/// the step when either fails: the runtime has the focus; a ring shows
/// around the focused element, unless that is the canvas, which rings its
/// tile itself (`Custom::draws_own_focus`; section 6, rule 3): there the
/// tile's ring is its selection outline, drawn from the one selected tile
/// this checks; and the tree's focused node is the runtime's focused
/// element, or on the canvas the selected tile (rule 5; section 9, rule 6).
fn walk(view: &mut View, back: bool) -> Walked {
    let name = view.name;
    let ui = &mut view.ui;
    let modifiers = if back { Modifiers::SHIFT } else { Modifiers::NONE };
    let way = if back { "Shift+Tab" } else { "Tab" };
    let mut seen = HashSet::new();
    let mut walked = Walked {
        landed: HashSet::new(),
        shown: HashSet::new(),
    };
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
        let shown = stops(ui, &update);
        if focused == canvas_id() {
            assert_eq!(ring, None, "{at}: the canvas rings its tile itself");
            let selected: Vec<u32> = ui.app().session.selection.iter().copied().collect();
            assert_eq!(selected.len(), 1, "{at}: Tab on the canvas selects one tile");
            assert_eq!(reported, Some(tile_id(selected[0])), "{at}: the tree is on the tile");
            walked
                .shown
                .extend(shown.into_iter().filter(|id| id.is_under(&canvas_id())));
        } else {
            assert_eq!(ring.as_ref(), Some(&focused), "{at}: a ring shows around the focus");
            assert_eq!(reported.as_ref(), Some(&focused), "{at}: the tree follows the focus");
            walked.shown.extend(shown);
        }
        if !seen.insert((focused, reported)) {
            return walked;
        }
        walked.landed.insert(stop_id(ui, &update, update.focus));
    }
    panic!("{name}: {way} never came back to a stop after {MOST_STEPS} presses");
}

/// The phase 3 criterion "Tab and Shift+Tab reach every interactive
/// element in every view, with a visible ring, and the screen reader
/// follows", in each view of [`views`]. Every press of every walk checks
/// the ring and the tree ([`walk`]).
///
/// A stop is reached when a Tab or Shift+Tab press lands the focus on it,
/// or on any part of a group that is one stop ([`stops`]); where a walk
/// starts does not count. Each walk presses one key, from the view as it
/// opened, until the focus comes back to a place a press already put it.
/// Tab alone, and Shift+Tab alone, must each land on every stop the window
/// shows during the walk ([`Walked::shown`]), and on no other.
///
/// In an overlay or a question, Tab and Shift+Tab loop inside it (section
/// 6, rule 4). In the main window they loop through it in reading order
/// (rule 2's table; Brylie's decision, 2026-11-29): the top run, the
/// canvas's tiles, the right column's tab list and the open panel, the
/// bar, and round again, and Shift+Tab the same way back.
///
/// The right column follows the selection, so what it shows changes as
/// the walk goes. Patch info shows only while no tile is selected, so Tab
/// from nothing, which selects the first tile, never meets it, and only
/// Shift+Tab from nothing does: it starts at the column's last stop. A
/// tile's rows are met by Tab with the last tile selected and by Shift+Tab
/// with the first; the others' rows are left to Ctrl+Tab (rule 7).
#[test]
fn tab_and_shift_tab_reach_every_stop_with_a_ring_and_the_tree_follows() {
    for back in [false, true] {
        for mut view in views() {
            let name = view.name;
            let way = if back { "Shift+Tab" } else { "Tab" };
            let walked = walk(&mut view, back);
            assert!(!walked.shown.is_empty(), "{name}: something to reach");
            let missed = sorted(walked.shown.difference(&walked.landed));
            assert!(missed.is_empty(), "{name}: {way} never reached {missed:?}");
            let outside = sorted(walked.landed.difference(&walked.shown));
            assert!(
                outside.is_empty(),
                "{name}: {way} reached {outside:?}, which is no stop shown"
            );
        }
    }
}

/// `ids` as sorted text, for a failure message.
fn sorted<'a>(ids: impl Iterator<Item = &'a UiId>) -> Vec<String> {
    let mut names: Vec<String> = ids.map(ToString::to_string).collect();
    names.sort();
    names
}
