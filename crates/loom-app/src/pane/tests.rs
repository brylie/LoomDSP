//! Tests for the Panel pane (panels.md, The Panel pane).

use super::{EMPTY_FRONT, EMPTY_INSIDE, button_id, controls_id, surface_id};
use crate::canvas::{View, canvas_id};
use crate::surface::{WidgetIndex, widget_named};
use crate::ui_test::Ui;
use crate::{App, CanvasEvent, Message, style};
use accesskit::{Action, Role};
use loom_core::{ModuleId, ModuleNames};
use loom_patch::{FRONT_PANEL, ItemIndex, ModulePath};
use loom_ui_core::{Key, Modifiers, Point};

/// Control and Shift held.
pub(crate) const CONTROL_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::CONTROL
};

/// A filter and a button on the front panel, beside a sub-patch, "Voice",
/// with a panel of its own: two knobs of an envelope and its light.
const PATCH: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Lead"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "loom.math.constant@1", params: {"value": 0.75}, position: Some((0.0, 0.0))),
                PatchModule(id: 2, kind: "loom.env.envelope@1", position: Some((200.0, 0.0))),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "gate"))],
            exposed: [
                Exposed(name: "Attack", module: 2, param: "attack"),
                Exposed(name: "Level", module: 2, display: "level"),
                Exposed(name: "Decay", module: 2, param: "decay"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "loom.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "loom.filter.svf@1", params: {"cutoff": 1000.0}, position: Some((300.0, 0.0))),
        PatchModule(id: 3, kind: "loom.ui.button@1", params: {"mode": 1.0}, position: Some((0.0, 300.0))),
        PatchModule(id: 4, kind: "loom.clock.transport@1", position: Some((300.0, 400.0))),
        PatchModule(id: 5, kind: "loom.struct.subpatch@1", subpatch: Some("empty"), position: Some((600.0, 0.0))),
    ],
    exposed: [
        Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        Exposed(name: "Resonance", module: 2, param: "resonance"),
        Exposed(name: "Gate", module: 3, param: "on"),
        EXTRA
    ],
)"#;

/// [`PATCH`], with no item on the front panel when `bare`.
pub(crate) fn patch(bare: bool) -> String {
    let text = PATCH.replace("EXTRA", "").replace(
        "    subpatches: {",
        "    subpatches: {\n        \"empty\": SubPatch(metadata: Metadata(name: \"Empty\"), modules: []),",
    );
    if bare {
        let (head, _) = text
            .split_once("    exposed: [\n        Exposed(name: \"Cutoff\"")
            .expect("the list");
        format!("{head})")
    } else {
        text
    }
}

/// [`PATCH`] in a window, with the pane closed.
pub(crate) fn window() -> Ui {
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&patch(false)));
    let _ = ui.redraw();
    ui
}

/// [`PATCH`] in a window, with the pane open and the focus on its button.
pub(crate) fn open() -> Ui {
    let mut ui = window();
    toggle(&mut ui);
    ui
}

/// Presses the Panel button with the pointer.
pub(crate) fn toggle(ui: &mut Ui) {
    let at = ui.field(&button_id());
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
}

/// Presses `key` and draws the frame it asks for.
pub(crate) fn tap(ui: &mut Ui, key: Key, modifiers: Modifiers) {
    let _ = ui.tap(key, modifiers);
    let _ = ui.redraw();
}

/// What the status line says.
pub(crate) fn status(ui: &Ui) -> String {
    ui.app().ui_snapshot().status
}

/// What has the focus, as a screen reader meets it.
pub(crate) fn focused(ui: &mut Ui) -> String {
    ui.a11y_tree().focused().name().unwrap_or_default().to_string()
}

/// The value of `param` of module `id`.
pub(crate) fn value(ui: &Ui, id: u32, param: &str) -> f32 {
    let node = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(id))
        .expect("the module");
    node.params[node.parameter_index(param).expect("the parameter")]
}

/// Where the pane's control called `name` is named: its tile and widget.
pub(crate) fn named(app: &App, tile: ModuleId, name: &str) -> (u32, usize) {
    let WidgetIndex(widget) = widget_named(&app.session.hierarchy, tile, name).expect("on the panel");
    (tile.0, widget)
}

/// Opens the level inside the Voice sub-patch.
pub(crate) fn go_inside(ui: &mut Ui, lid: u32) {
    ui.send(Message::OpenLevel(ModulePath::top(lid)));
    let _ = ui.redraw();
}

/// The Panel button opens the pane between the canvas and the right column,
/// says how many items it has, and keeps the focus. A second press closes
/// it (panels.md, The Panel pane).
#[test]
fn the_button_opens_and_closes_the_pane() {
    let mut ui = window();
    assert!(ui.pane().is_none());
    toggle(&mut ui);
    assert_eq!(status(&ui), "Panel, 3 items");
    assert_eq!(ui.runtime().focused(), Some(&button_id()));
    let (canvas, pane) = (ui.canvas().bounds, ui.pane().expect("the pane").bounds);
    assert!(canvas.x + canvas.width < pane.x, "the pane is right of the canvas");
    let column = ui.runtime().bounds(&crate::tabs::tabs_id()).expect("the column");
    assert!(pane.x + pane.width < column.x, "and left of the column");
    toggle(&mut ui);
    assert!(ui.pane().is_none());
    assert_eq!(ui.runtime().focused(), Some(&button_id()));
    assert!(
        ui.app().session.pane.scene.modules().is_empty(),
        "a closed pane draws nothing"
    );
}

/// Closing the pane from inside it, by the control channel or a screen
/// reader, puts the focus on the Panel button.
#[test]
fn closing_from_inside_the_pane_focuses_the_button() {
    let mut ui = open();
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Cutoff");
    ui.a11y_action(&button_id(), Action::Click);
    let _ = ui.redraw();
    assert!(ui.pane().is_none());
    assert_eq!(ui.runtime().focused(), Some(&button_id()));
    assert_eq!(ui.app().a11y.focus_in(View::Pane), None);
}

/// The pane shows the panel of the level shown, and its name: the front
/// panel at the top, the sub-patch's own inside it. The status line says
/// which after a change of level.
#[test]
fn the_pane_follows_the_level() {
    let mut ui = open();
    assert!(ui.text("Panel: Untitled").is_some());
    go_inside(&mut ui, 1);
    assert_eq!(status(&ui), "Panel: Voice");
    assert!(ui.text("Panel: Voice").is_some());
    let shown = ui.app().ui_snapshot().pane.expect("the pane");
    let labels: Vec<_> = shown.tile.widgets.iter().map(|widget| widget.label.clone()).collect();
    assert_eq!(labels, ["Attack", "Level", "Decay"]);
    ui.send(Message::OpenLevel(ModulePath::root()));
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Panel: Untitled");
}

/// With the pane closed, a change of level says nothing about a panel.
#[test]
fn a_closed_pane_is_not_named() {
    let mut ui = window();
    go_inside(&mut ui, 1);
    assert!(!status(&ui).contains("Panel"), "{}", status(&ui));
}

/// An empty panel says so, in the words for its level, and the status line
/// counts no items.
#[test]
fn an_empty_panel_says_so() {
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&patch(true)));
    let _ = ui.redraw();
    toggle(&mut ui);
    assert_eq!(status(&ui), "Panel, 0 items");
    assert!(ui.text(EMPTY_FRONT).is_some());
    let shown = |ui: &Ui| ui.app().ui_snapshot().pane.expect("the pane").empty;
    assert_eq!(shown(&ui), Some(EMPTY_FRONT));
    go_inside(&mut ui, 5);
    assert_eq!(shown(&ui), Some(EMPTY_INSIDE));
    let tree = ui.a11y_tree();
    let region = tree.node_by_id(&surface_id());
    let words: Vec<_> = region
        .all_children()
        .iter()
        .map(|node| (node.role(), node.name(), node.value()))
        .collect();
    assert!(words.contains(&(Role::Label, None, Some(EMPTY_INSIDE))), "{words:?}");
}

/// A drag on a knob in the pane turns the parameter it stands for, as one
/// undo step, and leaves the canvas's selection alone.
#[test]
fn a_knob_in_the_pane_turns_its_parameter() {
    let mut ui = open();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let at = ui.pane_control("Cutoff");
    let before = value(&ui, 2, "cutoff");
    ui.drag(at, Point::new(at.x, at.y - 40.0), 8);
    let _ = ui.redraw();
    assert!(value(&ui, 2, "cutoff") > before);
    assert_eq!(ui.app().session.selection, [4].into(), "the selection stays");
    ui.send(Message::Undo);
    assert_eq!(value(&ui, 2, "cutoff"), before, "one undo step");
}

/// The controls of a panel inside a sub-patch act on the module there.
#[test]
fn a_knob_in_the_pane_of_a_sub_patch_turns_the_inner_parameter() {
    let mut ui = open();
    go_inside(&mut ui, 1);
    let inner = ui
        .app()
        .session
        .hierarchy
        .id_at(&ModulePath::top(1), 2)
        .expect("the envelope")
        .0;
    let before = value(&ui, inner, "attack");
    let at = ui.pane_control("Attack");
    ui.drag(at, Point::new(at.x, at.y - 30.0), 6);
    assert!(value(&ui, inner, "attack") > before);
}

/// Keys that act on a tile, a cable, or the view of the patch do nothing in
/// the pane, and a click on its background selects nothing.
#[test]
fn the_pane_never_changes_the_patch_itself() {
    let mut ui = open();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let pane = ui.pane().expect("the pane").bounds;
    let modules = ui.app().session.controller.graph().nodes().count();
    ui.move_to(Point::new(pane.x + pane.width - 3.0, pane.y + pane.height - 3.0));
    ui.press();
    ui.release();
    let _ = ui.redraw();
    assert!(ui.app().view_has_focus(View::Pane), "the pane takes the keys");
    let camera = ui.canvas().camera;
    for key in [Key::Delete, Key::Backspace, Key::Right, Key::Home] {
        tap(&mut ui, key, Modifiers::NONE);
    }
    tap(&mut ui, Key::Character('v'), Modifiers::platform_shortcut());
    assert_eq!(ui.app().session.controller.graph().nodes().count(), modules);
    assert_eq!(ui.app().session.selection, [4].into());
    assert_eq!(ui.canvas().camera, camera, "the canvas's view stays");
    let running = ui.app().session.controller.transport().running;
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_eq!(
        ui.app().session.controller.transport().running,
        running,
        "Space does nothing"
    );
}

/// Tab goes from the canvas's last tile into the pane, through its controls
/// in reading order, and on to the right column's tabs. Shift+Tab goes the
/// same way back.
#[test]
fn tab_goes_through_the_pane() {
    let mut ui = open();
    let last = ui.app().session.scene.reading_order().last().expect("a tile").id;
    ui.send(Message::Canvas(CanvasEvent::SelectByKey(last)));
    ui.app_mut().a11y.request_control(None);
    let _ = ui.redraw();
    let mut visited = Vec::new();
    for _ in 0..20 {
        tap(&mut ui, Key::Tab, Modifiers::NONE);
        if ui.app().view_has_focus(View::Pane) {
            visited.push(focused(&mut ui));
        } else if !visited.is_empty() {
            break;
        }
    }
    assert_eq!(visited, ["Cutoff", "Resonance", "Gate"]);
    let tabs = ui.runtime().focused().expect("the tabs").clone();
    assert!(tabs.is_under(&crate::tabs::tabs_id()), "{tabs}");
    assert_eq!(ui.app().a11y.focus_in(View::Pane), None, "its control let go");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&mut ui), "Gate", "back in on the last control");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&mut ui), "Cutoff");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert!(ui.app().view_has_focus(View::Canvas), "and out to the canvas");
    assert_eq!(ui.app().session.selection, [last].into());
    assert_eq!(ui.app().a11y.focus_in(View::Pane), None, "its control let go");
}

/// The first Ctrl+Tab into a pane lands on its first control, and into an
/// empty one on the pane itself.
#[test]
fn the_first_ctrl_tab_lands_on_the_first_control() {
    for (bare, lands) in [(false, "Cutoff"), (true, "Controls")] {
        let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&patch(bare)));
        let _ = ui.redraw();
        toggle(&mut ui);
        ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
        let _ = ui.redraw();
        for _ in 0..4 {
            if !ui.app().view_has_focus(View::Pane) {
                tap(&mut ui, Key::Tab, Modifiers::CONTROL);
            }
        }
        assert_eq!(focused(&mut ui), lands);
        assert!(ui.runtime().focus_ring().is_some() || !bare, "with a ring");
    }
}

/// Select all does nothing on the canvas while the pane has the keys, also
/// with the pointer over the canvas, and selects every tile from the canvas
/// itself.
#[test]
fn select_all_from_the_pane_leaves_the_selection() {
    let mut ui = open();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    let over = ui.canvas().bounds.center();
    ui.move_to(over);
    for keys in 0..2 {
        ui.send(Message::EnterPane { back: false });
        let _ = ui.redraw();
        if keys == 1 {
            tap(&mut ui, Key::Escape, Modifiers::NONE);
        }
        assert!(ui.app().view_has_focus(View::Pane));
        tap(&mut ui, Key::Character('a'), Modifiers::platform_shortcut());
        assert_eq!(ui.app().session.selection, [4].into());
    }
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().view_has_keys(View::Canvas));
    tap(&mut ui, Key::Character('a'), Modifiers::platform_shortcut());
    assert_eq!(ui.app().session.selection.len(), 5);
}

/// Undo that takes the focused control away puts the keys on the pane
/// itself, with its ring, and so does taking the item off the panel.
#[test]
fn a_control_that_goes_leaves_the_keys_on_the_pane() {
    for undo in [true, false] {
        let mut ui = window();
        ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
        let _ = ui.redraw();
        let row = crate::inspector::ids::row(2, crate::inspector::ids::Kind::Param, "cutoff");
        let cutoff = crate::inspector::ids::expose(&row, false);
        crate::surface::app_tests::press(&mut ui, &cutoff);
        crate::surface::app_tests::press(&mut ui, &cutoff);
        toggle(&mut ui);
        for _ in 0..8 {
            let inside = ui.app().view_has_focus(View::Pane);
            let held = if inside { Modifiers::NONE } else { Modifiers::CONTROL };
            if focused(&mut ui) != "Cutoff" {
                tap(&mut ui, Key::Tab, held);
            }
        }
        assert_eq!(focused(&mut ui), "Cutoff");
        if undo {
            ui.send(Message::Undo);
        } else {
            let item = ui.app().session.hierarchy.exposed_items(FRONT_PANEL).last();
            let ItemIndex(item) = item.map(|(index, _)| index).expect("an item");
            ui.app_mut().unexpose(FRONT_PANEL.0, item);
        }
        let _ = ui.redraw();
        assert_eq!(focused(&mut ui), "Controls", "undo: {undo}");
        assert_eq!(ui.runtime().focused(), Some(&controls_id()));
        assert!(ui.runtime().focus_ring().is_some(), "the pane shows the ring");
        tap(&mut ui, Key::Tab, Modifiers::NONE);
        assert!(ui.app().view_has_focus(View::Pane), "Tab goes on from there");
    }
}

/// The keys stay on their control when an item before it leaves the panel,
/// and when it gets a new name.
#[test]
fn the_keys_follow_their_control_as_the_panel_changes() {
    let mut ui = open();
    ui.send(Message::EnterPane { back: true });
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Gate");
    ui.app_mut().unexpose(FRONT_PANEL.0, 0);
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Gate");
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Resonance");
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Resonance");
    let before = value(&ui, 2, "resonance");
    tap(&mut ui, Key::Up, Modifiers::NONE);
    assert!(value(&ui, 2, "resonance") > before, "the keys turn it");
}

/// Two controls with one caption are two: the keys stay on theirs when the
/// panel changes, and never move to the first of them.
#[test]
fn the_keys_tell_two_controls_with_one_caption_apart() {
    let panel = r#"panel: Some(Panel(size: (12, 3), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "Cutoff", caption: Some("Tone")),
            Widget(kind: Knob, at: (4, 0), bind: "Resonance", caption: Some("Tone")),
            Widget(kind: Button, at: (8, 0), bind: "Gate"),
        ])),
    )"#;
    let text = patch(false);
    let text = format!("{}{panel}", text.strip_suffix(')').expect("the end"));
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&text));
    let _ = ui.redraw();
    toggle(&mut ui);
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    let second = ui.app().a11y.focus_in(View::Pane);
    assert_eq!(second, Some((FRONT_PANEL.0, 1)));
    ui.app_mut().unexpose(FRONT_PANEL.0, 2);
    let _ = ui.redraw();
    assert_eq!(ui.app().a11y.focus_in(View::Pane), second);
    let before = value(&ui, 2, "resonance");
    tap(&mut ui, Key::Up, Modifiers::NONE);
    assert!(value(&ui, 2, "resonance") > before, "the keys turn the second");
}

/// A widget that takes no keys, such as a meter, never gets them, even where
/// the focused control was.
#[test]
fn the_keys_never_move_to_a_meter() {
    let with_meter = patch(false)
        .replacen(
            r#"PatchModule(id: 2, kind: "loom.filter.svf@1","#,
            r#"PatchModule(id: 6, kind: "loom.display.meter@1"),
            PatchModule(id: 2, kind: "loom.filter.svf@1","#,
            1,
        )
        .replace(
            r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),"#,
            r#"Exposed(name: "Meter", module: 6, output: "out"),"#,
        );
    let mut other = Ui::with_app(crate::surface::app_tests::app_of(&with_meter));
    let _ = other.redraw();
    toggle(&mut other);
    let mut ui = open();
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    assert_eq!(ui.app().a11y.focus_in(View::Pane), Some((FRONT_PANEL.0, 0)));
    let (app, now) = (ui.app_mut(), &mut other.app_mut().session.pane);
    assert!(!now.tile().expect("a panel").panel.widgets[0].is_focus_stop());
    std::mem::swap(&mut app.session.pane.scene, &mut now.scene);
    std::mem::swap(&mut app.session.pane.names, &mut now.names);
    assert_eq!(
        app.session.pane.names.len(),
        now.names.len(),
        "one took the other's place"
    );
    app.pane_keys_follow(&now.scene, &now.names);
    assert_eq!(app.a11y.focus_in(View::Pane), None);
    assert_eq!(app.session.pane.last, None);
}

/// Closing the pane forgets the control it last had the keys on: the panel
/// may be another one when it opens again, and Ctrl+Tab lands on its first
/// control.
#[test]
fn a_closed_pane_forgets_its_last_control() {
    let mut ui = open();
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Resonance");
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    ui.app_mut().unexpose(FRONT_PANEL.0, 0);
    ui.send(Message::TogglePane);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    ui.app_mut().focus_pane_region();
    let (view, control) = (View::Pane, (FRONT_PANEL.0, 0));
    assert_eq!(ui.app().a11y.focus_in(view), Some(control), "not the one after it");
    let names = &ui.app().session.pane.names;
    assert_eq!(names[0].as_deref(), Some("Resonance"));
}

/// With the keys on the pane itself, the status line says that the arrow
/// keys scroll the panel, only where they do, and the hint goes with the
/// keys.
#[test]
fn the_status_line_says_that_arrows_scroll_the_panel() {
    const HINT: &str = "Arrows scroll the panel, Escape leaves";
    for larger in [true, false] {
        let mut ui = open();
        if larger {
            // The panel is 69 pixels high at 100%, in a pane of about 120.
            ui.zoom_canvas(2.0);
            ui.resize(style::WINDOW_MIN.width, 220.0);
        }
        ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
        ui.send(Message::EnterPane { back: false });
        let _ = ui.redraw();
        assert_ne!(ui.app().alerts.status(), HINT, "a control has the keys");
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        assert_eq!(ui.runtime().focused(), Some(&controls_id()));
        assert_eq!(ui.app().alerts.status() == HINT, larger);
        tap(&mut ui, Key::Escape, Modifiers::NONE);
        assert_ne!(ui.app().alerts.status(), HINT, "the canvas has the keys");
    }
}

/// An edit that takes the focused control off a panel larger than the pane
/// leaves the keys on the pane, and the status line says what the edit did,
/// not that arrows scroll.
#[test]
fn the_scroll_hint_never_covers_what_undo_did() {
    let mut ui = window();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let row = crate::inspector::ids::row(2, crate::inspector::ids::Kind::Param, "cutoff");
    let cutoff = crate::inspector::ids::expose(&row, false);
    crate::surface::app_tests::press(&mut ui, &cutoff);
    crate::surface::app_tests::press(&mut ui, &cutoff);
    toggle(&mut ui);
    ui.zoom_canvas(2.0);
    ui.resize(style::WINDOW_MIN.width, 220.0);
    ui.send(Message::EnterPane { back: true });
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Cutoff");
    ui.send(Message::Undo);
    for _ in 0..3 {
        let _ = ui.redraw();
    }
    assert_eq!(focused(&mut ui), "Controls");
    let status = ui.app().alerts.status().to_string();
    assert!(status.starts_with("Undo: "), "{status}");
}

/// On a panel larger than the pane, with no control focused, the arrow keys
/// scroll it, farther with Shift, and bring a meter past the edge into view.
/// On a focused control they turn it, and the panel stays.
#[test]
fn arrow_keys_scroll_the_bare_pane() {
    let meters = r#"PatchModule(id: 6, kind: "loom.display.meter@1"),
        PatchModule(id: 2, kind: "loom.filter.svf@1","#;
    let text = patch(false)
        .replacen(r#"PatchModule(id: 2, kind: "loom.filter.svf@1","#, meters, 1)
        .replace(
            r#"Exposed(name: "Gate", module: 3, param: "on"),"#,
            r#"Exposed(name: "Gate", module: 3, param: "on"),
            Exposed(name: "Meter", module: 6, output: "out"),"#,
        );
    let panel = r#"panel: Some(Panel(size: (30, 6), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "Cutoff"),
            Widget(kind: Knob, at: (4, 0), bind: "Resonance"),
            Widget(kind: Button, at: (8, 0), bind: "Gate"),
            Widget(kind: Meter, at: (27, 0), bind: "Meter"),
        ])),
    )"#;
    let text = format!("{}{panel}", text.strip_suffix(')').expect("the end"));
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&text));
    let _ = ui.redraw();
    toggle(&mut ui);
    ui.zoom_canvas(2.0);
    ui.resize(style::WINDOW_MIN.width, 760.0);
    let _ = ui.redraw();
    // A meter on a panel has no caption of its own here.
    let meter = |ui: &mut Ui| ui.pane_control("").x;
    let pane = ui.pane().expect("the pane").bounds;
    let place = meter(&mut ui);
    assert!(
        place > pane.x + pane.width,
        "the meter is past the edge: {place} {pane:?}"
    );
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    let origin = |ui: &mut Ui| ui.pane().expect("the pane").camera.origin;
    let start = origin(&mut ui);
    let before = value(&ui, 2, "cutoff");
    tap(&mut ui, Key::Right, Modifiers::NONE);
    assert!(value(&ui, 2, "cutoff") > before, "a focused control turns");
    assert_eq!(origin(&mut ui), start);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    let canvas = ui.canvas().camera;
    tap(&mut ui, Key::Right, Modifiers::NONE);
    let step = origin(&mut ui).x - start.x;
    assert!(step > 0.0);
    tap(&mut ui, Key::Right, Modifiers::SHIFT);
    assert!(origin(&mut ui).x - start.x > 2.0 * step, "farther with Shift");
    for _ in 0..40 {
        tap(&mut ui, Key::Right, Modifiers::SHIFT);
    }
    let pane = ui.pane().expect("the pane").bounds;
    let at = meter(&mut ui);
    assert!(
        pane.x < at && at < pane.x + pane.width,
        "the meter shows: {at} {pane:?}"
    );
    tap(&mut ui, Key::Left, Modifiers::NONE);
    assert!(meter(&mut ui) > at, "and back");
    assert_eq!(ui.canvas().camera, canvas, "the canvas stays");
    assert_eq!(ui.app().session.selection, [].into(), "no tile moves or is selected");
}

/// Tab passes an empty pane by.
#[test]
fn tab_passes_an_empty_pane() {
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&patch(true)));
    let _ = ui.redraw();
    toggle(&mut ui);
    assert!(ui.app().tab_to_pane(false).is_none());
    assert!(!ui.app_mut().enter_pane(true));
}

/// Ctrl+Tab goes to the pane between the canvas and the right column, on the
/// control it last had, and passes a closed pane by.
#[test]
fn ctrl_tab_goes_through_the_pane() {
    let mut ui = open();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    ui.send(Message::EnterPane { back: true });
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Gate");
    let region = |ui: &Ui| {
        let app = ui.app();
        match app.focus.as_ref() {
            Some(id) if id.is_under(&canvas_id()) => "canvas",
            Some(id) if id.is_under(&controls_id()) => "pane",
            Some(id) if id.is_under(&crate::toolbar::toolbar_id()) => "toolbar",
            _ => "column",
        }
    };
    let mut round = Vec::new();
    for _ in 0..4 {
        tap(&mut ui, Key::Tab, Modifiers::CONTROL);
        round.push(region(&ui));
    }
    assert_eq!(round, ["column", "toolbar", "canvas", "pane"]);
    assert_eq!(focused(&mut ui), "Gate", "the control it last had");
    tap(&mut ui, Key::Tab, CONTROL_SHIFT);
    assert_eq!(region(&ui), "canvas");
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    let mut round = Vec::new();
    for _ in 0..3 {
        tap(&mut ui, Key::Tab, Modifiers::CONTROL);
        round.push(region(&ui));
    }
    assert_eq!(round, ["canvas", "column", "toolbar"]);
}

/// Escape on a control goes to the pane, and on the pane to the canvas, as
/// it was. The pane stays open.
#[test]
fn escape_leaves_the_pane_step_by_step() {
    let mut ui = open();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Cutoff");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(ui.runtime().focused(), Some(&controls_id()));
    assert_eq!(focused(&mut ui), "Controls", "the pane itself");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().view_has_focus(View::Canvas));
    assert_eq!(ui.app().session.selection, [2].into());
    assert!(ui.pane().is_some(), "the pane stays open");
}

/// An arrow key on a focused control of the pane steps it, and a digit
/// opens the typed field there.
#[test]
fn keys_turn_and_type_in_the_pane() {
    let mut ui = open();
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    let before = value(&ui, 2, "cutoff");
    tap(&mut ui, Key::Up, Modifiers::NONE);
    assert!(value(&ui, 2, "cutoff") > before);
    ui.typewrite("500");
    let field = ui.places().typed.expect("a typed field is open");
    assert_eq!(field.text, "500");
    let pane = ui.pane().expect("the pane").bounds;
    assert!(pane.contains(field.bounds.center()), "the field is in the pane");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(value(&ui, 2, "cutoff"), 500.0);
}

/// A screen reader meets the pane as a region named after its panel, the
/// controls as a group in it, and each control with its value. It can focus
/// a control and set it.
#[test]
fn a_screen_reader_meets_the_pane() {
    let mut ui = open();
    let tree = ui.a11y_tree();
    let region = tree.node_by_id(&surface_id());
    assert_eq!((region.role(), region.name()), (Role::Region, Some("Panel: Untitled")));
    let group = tree.node_by_id(&controls_id());
    assert_eq!((group.role(), group.name()), (Role::Group, Some("Controls")));
    let (tile, widget) = named(ui.app(), FRONT_PANEL, "Cutoff");
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    let id = ids.get(tile, widget).expect("a UI ID").clone();
    assert!(id.is_under(&controls_id()));
    let node = tree.node_by_id(&id);
    assert_eq!((node.role(), node.name()), (Role::Slider, Some("Cutoff")));
    ui.a11y_action(&id, Action::Focus);
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Cutoff");
    assert_eq!(ui.app().a11y.focus_in(View::Pane), Some((tile, widget)));
    ui.a11y_action(&id, Action::Increment);
    assert!(value(&ui, 2, "cutoff") > 1000.0);
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    assert!(
        !ui.a11y_tree().has_part_under(&surface_id()),
        "a closed pane has no node"
    );
}

/// [`PATCH`] in a window with a choice list, "Colour", on the front panel
/// and the pane open, and the list's UI ID.
fn with_choices() -> (Ui, loom_ui_core::UiId) {
    let text = patch(false)
        .replace(
            "PatchModule(id: 4,",
            "PatchModule(id: 6, kind: \"loom.osc.noise@1\", position: Some((600.0, 400.0))),
        PatchModule(id: 4,",
        )
        .replace(
            "Exposed(name: \"Gate\",",
            "Exposed(name: \"Colour\", module: 6, param: \"colour\"),
        Exposed(name: \"Gate\",",
        );
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&text));
    let _ = ui.redraw();
    toggle(&mut ui);
    let (tile, widget) = named(ui.app(), FRONT_PANEL, "Colour");
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    let id = ids.get(tile, widget).expect("a UI ID").clone();
    (ui, id)
}

/// A choice list in the pane opens for a screen reader as one on a tile
/// does: Expand moves the focus to it, its list box is in the pane beside
/// it, and a Click on an option picks it in one undo step.
#[test]
fn a_choice_list_in_the_pane_opens_for_a_screen_reader() {
    use crate::a11y::tree::list_id;
    let (mut ui, id) = with_choices();
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!((node.role(), node.name()), (Role::ComboBox, Some("Colour")));
    assert_eq!((node.value(), node.expanded()), (Some("White"), Some(false)));
    assert!(node.offers(Action::Expand));

    ui.a11y_action(&id, Action::Expand);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!(node.expanded(), Some(true));
    assert!(node.is_focused(), "the control has the focus");
    assert_eq!(node.controls(), [&list_id(&id)]);
    assert_eq!(node.active_descendant(), Some(&list_id(&id).with(0_u64)));
    let list = tree.node_by_id(&list_id(&id));
    assert_eq!((list.role(), list.name()), (Role::ListBox, Some("Colour")));
    let in_pane = tree.node_by_id(&controls_id()).children();
    assert!(
        in_pane.iter().any(|child| child.ui_id() == Some(&list_id(&id))),
        "the list is in the pane, beside its control"
    );
    let names: Vec<_> = list.children().iter().filter_map(|option| option.name()).collect();
    assert_eq!(names, ["White", "Pink", "Brown"]);

    ui.a11y_action(&list_id(&id).with(2_u64), Action::Click);
    assert_eq!(value(&ui, 6, "colour"), 2.0);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!((node.value(), node.expanded()), (Some("Brown"), Some(false)));
    assert!(node.is_focused(), "the control still has the focus");
    ui.send(Message::Undo);
    assert_eq!(value(&ui, 6, "colour"), 0.0, "one undo step");
}

/// Keys in a choice list of the pane: Space opens it, the arrows move the
/// highlight a screen reader hears, Escape chooses nothing and keeps the
/// keys in the pane, and Enter chooses. A press on a row picks it, where
/// the screen reader finds the row.
#[test]
fn a_choice_list_in_the_pane_takes_keys_and_presses() {
    use crate::a11y::tree::list_id;
    let (mut ui, id) = with_choices();
    let open = |ui: &mut Ui| ui.a11y_tree().node_by_id(&id).expanded() == Some(true);
    ui.a11y_action(&id, Action::Focus);
    let _ = ui.redraw();
    for (key, chosen) in [(Key::Escape, 0.0), (Key::Enter, 1.0)] {
        tap(&mut ui, Key::Space, Modifiers::NONE);
        assert!(open(&mut ui), "{key:?}");
        tap(&mut ui, Key::Down, Modifiers::NONE);
        let tree = ui.a11y_tree();
        assert_eq!(
            tree.node_by_id(&id).active_descendant(),
            Some(&list_id(&id).with(1_u64))
        );
        tap(&mut ui, key, Modifiers::NONE);
        assert!(!open(&mut ui), "{key:?}");
        assert_eq!(value(&ui, 6, "colour"), chosen, "{key:?}");
        assert_eq!(focused(&mut ui), "Colour", "{key:?}");
    }
    ui.a11y_action(&id, Action::Expand);
    let bounds = ui
        .a11y_tree()
        .node_by_id(&list_id(&id).with(2_u64))
        .bounds()
        .expect("a place");
    let centre = |from: f64, to: f64| ((from + to) / 2.0) as f32;
    ui.move_to(Point::new(centre(bounds.x0, bounds.x1), centre(bounds.y0, bounds.y1)));
    ui.press();
    ui.release();
    let _ = ui.redraw();
    assert_eq!(value(&ui, 6, "colour"), 2.0, "the row pressed");
    assert!(!open(&mut ui));
}

/// A control in the pane keeps the name its user gave it, also when its
/// parameter's whole label has that name in it. The module's own tile says the
/// whole label (ui-layer.md, section 7, rule 18).
#[test]
fn a_control_in_the_pane_keeps_the_name_it_was_given() {
    let text = patch(false)
        .replace(
            "PatchModule(id: 4,",
            "PatchModule(id: 6, kind: \"loom.mix.mixer@1\", position: Some((600.0, 400.0))),
        PatchModule(id: 4,",
        )
        .replace(
            "Exposed(name: \"Gate\",",
            "Exposed(name: \"Level\", module: 6, param: \"level1\"),
        Exposed(name: \"Gate\",",
        );
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&text));
    let _ = ui.redraw();
    toggle(&mut ui);
    ui.centre_on(6);
    let tree = ui.a11y_tree();
    let in_pane = tree.node_by_id(&controls_id()).all_children();
    assert!(in_pane.iter().any(|node| node.name() == Some("Level")));
    assert!(in_pane.iter().all(|node| node.name() != Some("Level 1")));
    let on_tile = tree.node_by_id(&crate::a11y::tree::tile_id(6)).all_children();
    assert!(on_tile.iter().any(|node| node.name() == Some("Level 1")));
}

/// `locate` finds a control of the pane by its UI ID, where the pane draws
/// it.
#[test]
fn locate_finds_a_control_in_the_pane() {
    let mut ui = open();
    let at = ui.pane_control("Cutoff");
    let (tile, widget) = named(ui.app(), FRONT_PANEL, "Cutoff");
    let snapshot = ui.app().ui_snapshot();
    let id = ui
        .app()
        .a11y_widget_ids(&snapshot)
        .get(tile, widget)
        .expect("a UI ID")
        .clone();
    assert_eq!(id.to_string(), "surface/controls/4294967295/exposed/Cutoff");
    let places = ui.places();
    let bounds = ui.app().a11y_bounds(&id, &places).expect("a place");
    assert!(bounds.contains(at), "{bounds:?} {at:?}");
    let found = crate::control::Found {
        places,
        ..Default::default()
    };
    let located = crate::control::locate(ui.app(), &id.to_string(), &found);
    assert_eq!(located, Ok(bounds), "the control channel finds it by its ID");
}

/// A change of level ends what is held in the pane: a button held down
/// lets go, so no note hangs.
#[test]
fn a_change_of_level_lets_go_of_a_held_button() {
    let mut ui = open();
    let at = ui.pane_control("Gate");
    ui.move_to(at);
    ui.press();
    assert_eq!(value(&ui, 3, "hold"), 1.0);
    go_inside(&mut ui, 1);
    assert_eq!(value(&ui, 3, "hold"), 0.0);
}

/// Closing the pane ends what is held in it: a button, and a knob being
/// turned, whose undo step ends.
#[test]
fn closing_the_pane_lets_go_of_what_is_held() {
    let mut ui = open();
    let at = ui.pane_control("Gate");
    ui.move_to(at);
    ui.press();
    assert_eq!(value(&ui, 3, "hold"), 1.0);
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    assert_eq!(value(&ui, 3, "hold"), 0.0);
    ui.release();

    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    let at = ui.pane_control("Cutoff");
    ui.move_to(at);
    ui.press();
    ui.move_to(Point::new(at.x, at.y - 20.0));
    let turned = value(&ui, 2, "cutoff");
    assert!(turned > 1000.0);
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    ui.release();
    let resonance = ui.control(2, "resonance");
    let before = value(&ui, 2, "resonance");
    ui.drag(resonance, Point::new(resonance.x, resonance.y - 20.0), 4);
    assert!(value(&ui, 2, "resonance") > before);
    ui.send(Message::Undo);
    assert_eq!(value(&ui, 2, "cutoff"), turned, "the turn was a step of its own");
}

/// A press in the pane leaves the canvas as it was: Escape twice goes back
/// to the control the keys were on there.
#[test]
fn escape_goes_back_to_the_canvas_control() {
    let mut ui = open();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let at = ui.control(2, "resonance");
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    let control = ui.app().a11y.focus_in(View::Canvas);
    assert!(control.is_some_and(|(module, _)| module == 2), "{control:?}");
    let at = ui.pane_control("Cutoff");
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    assert!(ui.app().view_has_focus(View::Pane));
    for _ in 0..3 {
        if ui.app().view_has_focus(View::Pane) {
            tap(&mut ui, Key::Escape, Modifiers::NONE);
        }
    }
    assert!(ui.app().view_has_focus(View::Canvas));
    assert_eq!(ui.app().a11y.focus_in(View::Canvas), control);
    // Left from the tile itself, it goes back to the tile, not to a control
    // the keys were on before.
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(ui.app().a11y.focus_in(View::Canvas), None);
    assert!(ui.app().view_has_focus(View::Canvas), "the tile has the keys");
    for by_key in [false, true] {
        if by_key {
            ui.send(Message::EnterPane { back: false });
        } else {
            ui.move_to(at);
            ui.press();
            ui.release();
        }
        let _ = ui.redraw();
        assert!(ui.app().view_has_focus(View::Pane));
        for _ in 0..3 {
            if ui.app().view_has_focus(View::Pane) {
                tap(&mut ui, Key::Escape, Modifiers::NONE);
            }
        }
        assert!(ui.app().view_has_focus(View::Canvas));
        assert_eq!(ui.app().a11y.focus_in(View::Canvas), None, "by key: {by_key}");
    }
}

/// A value being typed in the pane ends when its level goes or the pane
/// closes: the field is gone, and the keys are no longer its.
#[test]
fn a_typed_field_ends_with_its_level_and_with_the_pane() {
    let mut ui = open();
    for end in [Message::OpenLevel(ModulePath::top(1)), Message::TogglePane] {
        ui.send(Message::EnterPane { back: false });
        let _ = ui.redraw();
        ui.typewrite("5");
        assert!(ui.places().typed.is_some(), "the field is open");
        ui.send(end);
        let _ = ui.redraw();
        assert!(ui.places().typed.is_none(), "the field is closed");
        assert_eq!(value(&ui, 2, "cutoff"), 1000.0, "nothing half typed is set");
        ui.send(Message::OpenLevel(ModulePath::root()));
        let _ = ui.redraw();
    }
}

/// A meter and a scope that only the pane shows read their signals while it
/// is open, and stop once it closes.
#[test]
fn only_the_open_pane_reads_its_meter_and_scope() {
    let text = patch(false)
        .replace(
            "PatchModule(id: 2, kind: \"loom.env.envelope@1\",",
            "PatchModule(id: 6, kind: \"loom.display.meter@1\"), PatchModule(id: 7, kind: \"loom.display.scope@1\"),
                PatchModule(id: 2, kind: \"loom.env.envelope@1\",",
        )
        .replace(
            "cables: [PatchCable(from: (1, \"out\"), to: (2, \"gate\"))],",
            "cables: [PatchCable(from: (1, \"out\"), to: (2, \"gate\")), PatchCable(from: (1, \"out\"), to: (6, \"in\")),
                PatchCable(from: (1, \"out\"), to: (7, \"in\"))],",
        )
        .replace(
            "Exposed(name: \"Decay\",",
            "Exposed(name: \"Meter\", module: 6, output: \"out\"),
                Exposed(name: \"Wave\", module: 7, output: \"out\"),
                Exposed(name: \"Decay\",",
        );
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&text));
    let _ = ui.redraw();
    toggle(&mut ui);
    go_inside(&mut ui, 1);
    let flat = |ui: &Ui, lid| {
        let module = ui.app().session.hierarchy.id_at(&ModulePath::top(1), lid);
        loom_core::OutputRef {
            module: module.expect("inside"),
            port: 0,
        }
    };
    let (meter, scope) = (flat(&ui, 6), flat(&ui, 7));
    let read = |ui: &Ui| {
        let live = &ui.app().session.engine.live;
        (live.probe(meter).is_some(), live.scope_probe(scope).is_some())
    };
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    let _ = ui.redraw();
    assert_eq!(read(&ui), (true, true), "the pane shows both");
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    assert_eq!(read(&ui), (false, false), "nothing shows them now");
}

/// A light that shows in the pane is watched while the pane is open, also
/// with its tile off the canvas, and no longer once it closes.
#[test]
fn only_the_open_pane_watches_its_lights() {
    let mut ui = open();
    go_inside(&mut ui, 1);
    let tile = ui
        .app()
        .session
        .hierarchy
        .id_at(&ModulePath::root(), 1)
        .expect("the tile")
        .0;
    let watches = |ui: &Ui| {
        let lights = ui.app().watched_lights().map(|watch| watch.lights).unwrap_or_default();
        lights.iter().any(|entry| entry.light.0 == tile)
    };
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    let _ = ui.redraw();
    assert!(watches(&ui), "the pane shows the light");
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    assert!(!watches(&ui), "nothing shows it now");
}

/// New keeps the pane open, on the new patch's front panel.
#[test]
fn the_pane_stays_open_over_a_new_patch() {
    let mut ui = open();
    ui.send(Message::EnterPane { back: false });
    let _ = ui.redraw();
    assert!(ui.app_mut().replace(crate::Source::Empty));
    let _ = ui.redraw();
    assert!(ui.pane().is_some());
    let shown = ui.app().ui_snapshot().pane.expect("the pane");
    assert_eq!(shown.empty, Some(EMPTY_FRONT));
    assert_eq!(ui.app().a11y.focus_in(View::Pane), None);
    assert!(ui.app().session.seen.pane.is_some(), "what it shows is watched");
}

/// Exposing at the top shows in the open pane at once, and does not open a
/// closed one.
#[test]
fn an_exposed_item_shows_in_the_open_pane() {
    let mut ui = window();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let row = |param| crate::inspector::ids::row(2, crate::inspector::ids::Kind::Param, param);
    let has = |ui: &mut Ui| {
        let _ = ui.redraw();
        ui.app()
            .session
            .pane
            .scene
            .modules()
            .first()
            .map(|tile| tile.panel.widgets.len())
    };
    let cutoff = crate::inspector::ids::expose(&row("cutoff"), false);
    crate::surface::app_tests::press(&mut ui, &cutoff);
    crate::surface::app_tests::press(&mut ui, &cutoff);
    assert_eq!(status(&ui), "Cutoff added to the panel");
    assert!(ui.pane().is_none(), "exposing opens no pane");
    toggle(&mut ui);
    let before = has(&mut ui).expect("the panel");
    crate::surface::app_tests::press(&mut ui, &cutoff);
    assert_eq!(has(&mut ui), Some(before - 1), "Cutoff is gone from the pane");
    ui.send(Message::Undo);
    assert_eq!(has(&mut ui), Some(before));
}

/// The pane is drawn at the canvas's zoom, and holds at 100% while the
/// canvas zooms further out. Panning the canvas does not move it.
#[test]
fn the_pane_zooms_with_the_canvas_and_stops_at_100_percent() {
    let mut ui = open();
    let zoomed = |ui: &mut Ui, zoom: f32| {
        ui.zoom_canvas(zoom);
        (ui.canvas().camera.zoom, ui.pane().expect("the pane").camera.zoom)
    };
    for zoom in [1.2, 1.5, 2.0, 1.1, 0.9, 0.5, 1.5] {
        let (canvas, pane) = zoomed(&mut ui, zoom);
        assert!((canvas - zoom).abs() < 1e-3, "the wheel zooms: {canvas}");
        assert_eq!(pane, canvas.max(1.0));
    }
    let before = ui.pane_control("Cutoff");
    ui.step(&[crate::ui_test::Input::pointer(loom_ui_core::PointerEvent::Scrolled(
        loom_ui_core::ScrollDelta::Pixels { x: 37.0, y: -23.0 },
    ))]);
    let _ = ui.redraw();
    assert_eq!(ui.pane_control("Cutoff"), before);
}

/// At the pane's smallest zoom every control is at least 24 pixels and its
/// text at least 11 (NFR-UX-08), the canvas keeps its 400 pixels, and the
/// button that closes the pane is in the window.
#[test]
fn the_pane_can_be_used_and_closed_at_its_smallest() {
    let mut ui = open();
    ui.resize(style::WINDOW_MIN.width, style::WINDOW_MIN.height);
    let _ = ui.redraw();
    ui.zoom_canvas(0.2);
    let pane = ui.pane().expect("the pane");
    let zoom = pane.camera.zoom;
    let tile = ui.app().session.pane.scene.modules().first().expect("a panel").clone();
    for (index, widget) in tile.panel.widgets.iter().enumerate() {
        if widget.is_focus_stop() {
            let bounds = tile.widget_bounds(index).expect("a place");
            let side = bounds.width.min(bounds.height) * zoom;
            assert!(side >= 24.0, "{}: {side} pixels", widget.label);
        }
    }
    let text = crate::canvas::canvas_style().canvas.text.label * zoom;
    assert!(text >= 11.0, "captions are {text} pixels");
    let button = ui.runtime().bounds(&button_id()).expect("the Panel button");
    assert!(
        button.x >= 0.0 && button.x + button.width <= style::WINDOW_MIN.width,
        "{button:?}"
    );
    toggle(&mut ui);
    assert!(ui.pane().is_none());
}

/// At 200% zoom the header stays above the controls and the canvas keeps its
/// room. A panel larger than the pane scrolls to the control with
/// the keys.
#[test]
fn the_pane_holds_together_at_200_percent() {
    let mut ui = open();
    ui.zoom_canvas(2.0);
    ui.resize(style::WINDOW_MIN.width, 760.0);
    let _ = ui.redraw();
    ui.send(Message::EnterPane { back: true });
    let _ = ui.redraw();
    // The last control stays in view as the window's width changes.
    for width in [style::WINDOW_MIN.width, 1300.0, 1250.0] {
        ui.resize(width, 760.0);
        let _ = ui.redraw();
        let pane = ui.pane().expect("the pane");
        assert!((pane.camera.zoom - 2.0).abs() < 1e-3);
        let header = ui.text("Panel: Untitled").expect("the header");
        assert!(
            header.y + header.height <= pane.bounds.y,
            "{header:?} {:?}",
            pane.bounds
        );
        assert!(ui.canvas().bounds.width >= style::CANVAS_MIN);
        let pane = ui.pane().expect("the pane").bounds;
        let gate = ui.pane_control("Gate");
        assert!(pane.contains(gate), "{gate:?} is in {pane:?}");
    }
}

/// At the pane's least width a long name and the words of an empty panel
/// wrap, and are whole.
#[test]
fn long_words_wrap_in_the_pane() {
    let long = "A voice with a name that takes more room than one line";
    let text = patch(true).replace("name: \"Empty\"", &format!("name: \"{long}\""));
    let mut ui = Ui::with_app(crate::surface::app_tests::app_of(&text));
    let _ = ui.redraw();
    toggle(&mut ui);
    let short = ui.text("Panel: Untitled").expect("the header").height;
    go_inside(&mut ui, 5);
    let pane = ui.pane().expect("the pane").bounds;
    let title = ui.app().pane_title();
    assert_eq!(title, format!("Panel: {long}"));
    let header = ui.text(&title).expect("the header");
    let words = ui.text(EMPTY_INSIDE).expect("the words");
    assert!(header.height > short, "{header:?}");
    for text in [header, words] {
        assert!(
            text.x >= pane.x && text.x + text.width <= pane.x + pane.width,
            "{text:?} {pane:?}"
        );
    }
}

/// MIDI learn shows on the pane's controls, at the top and inside a
/// sub-patch: the armed ring on the pane's control and on the module's, and
/// after a control change both labels.
#[test]
fn midi_learn_marks_the_panes_controls() {
    let mut ui = open();
    for (lid, name, param, inner) in [(None, "Cutoff", "cutoff", 2), (Some(1), "Attack", "attack", 2)] {
        if let Some(lid) = lid {
            go_inside(&mut ui, lid);
        }
        ui.send(Message::Learn(crate::learn::Message::Toggle));
        let at = ui.pane_control(name);
        ui.move_to(at);
        ui.press();
        ui.release();
        let _ = ui.redraw();
        let app = ui.app();
        let module = lid.map_or(ModuleId(inner), |lid| {
            let at = app.session.hierarchy.id_at(&ModulePath::top(lid), inner);
            at.expect("the inner module")
        });
        let tile = app.session.hierarchy.surface_tile(&app.session.level).expect("a panel");
        let node = app.session.controller.graph().node(module).expect("the module");
        let widget = node.descriptor.panel.widgets.iter().position(|w| w.bind() == param);
        let both = [named(app, tile, name), (module.0, widget.expect("a control"))];
        let learn = app.session.learn.shown().expect("learn mode");
        assert_eq!(learn.armed, both.into(), "{name}");
        let midi = app.rig.midi.input.clone().expect("the idle engine's MIDI input");
        let cc = loom_core::MidiEvent::from_bytes(0, &[0xB0, 21, 64]);
        assert!(loom_host_desktop::send_midi(&midi, cc));
        ui.app_mut().process(128);
        ui.send(Message::Midi);
        let learn = ui.app().session.learn.shown().expect("learn mode");
        for control in both {
            assert_eq!(learn.labels.get(&control).map(String::as_str), Some("CC 21"), "{name}");
        }
        assert!(learn.armed.is_empty());
        ui.send(Message::Learn(crate::learn::Message::Toggle));
    }
}

/// An arrow key held on a knob of the pane and a drag of a knob on the
/// canvas are two undo steps, also when the arrow comes up during the drag
/// and its group's time runs out.
#[test]
fn an_arrow_in_the_pane_and_a_drag_on_the_canvas_are_two_steps() {
    for up_during_the_drag in [false, true] {
        let mut ui = open();
        ui.send(Message::EnterPane { back: false });
        let _ = ui.redraw();
        let before = ui.app().session.edits.history.len();
        let _ = ui.key_down(Key::Up, false);
        let _ = ui.redraw();
        let (cutoff, resonance) = (value(&ui, 2, "cutoff"), value(&ui, 2, "resonance"));
        assert!(cutoff > 1000.0);
        let at = ui.control(2, "resonance");
        ui.move_to(at);
        ui.press();
        ui.move_to(Point::new(at.x, at.y - 10.0));
        if up_during_the_drag {
            let _ = ui.key_up(Key::Up);
            let _ = ui.wake_after(std::time::Duration::from_secs(1));
            let _ = ui.redraw();
        }
        ui.move_to(Point::new(at.x, at.y - 30.0));
        ui.move_to(Point::new(at.x, at.y - 40.0));
        ui.release();
        let _ = ui.key_up(Key::Up);
        let _ = ui.redraw();
        assert!(value(&ui, 2, "resonance") > resonance);
        let steps = ui.app().session.edits.history.len() - before;
        assert_eq!(steps, 2, "up during the drag: {up_during_the_drag}");
        ui.send(Message::Undo);
        assert_eq!(value(&ui, 2, "resonance"), resonance, "the whole drag");
        assert_eq!(value(&ui, 2, "cutoff"), cutoff, "and not the arrow's");
    }
}

/// A click on the Panel button shows no focus ring there, and its hover
/// text goes as the pointer does. A key press shows the ring.
#[test]
fn a_click_on_the_button_shows_no_ring() {
    let mut ui = window();
    toggle(&mut ui);
    assert_eq!(ui.runtime().focused(), Some(&button_id()));
    assert!(ui.runtime().focus_ring().is_none());
    let canvas = ui.canvas().bounds;
    ui.move_to(Point::new(canvas.x + 8.0, canvas.y + 8.0));
    let _ = ui.wake_after(std::time::Duration::from_secs(2));
    let _ = ui.redraw();
    assert!(ui.runtime().hover_text().is_none());
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert!(ui.pane().is_none());
    assert_eq!(ui.runtime().focus_ring().map(|(id, _)| id), Some(button_id()));
}
