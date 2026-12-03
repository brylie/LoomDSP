//! Tests for the Panel pane's menus, which reset a meter's clip light by
//! the keys, by the pointer, and from a screen reader (panels.md, The Panel
//! pane).

use super::super::tests::{CONTROL_SHIFT, focused, status, tap, toggle};
use super::{Meter, menu_id, more_id, tell_apart};
use crate::canvas::View;
use crate::pane::{controls_id, surface_id};
use crate::surface::app_tests::{app_of, clip, lit};
use crate::surface::{WidgetIndex, widget_named};
use crate::ui_test::announced::Listener;
use crate::ui_test::{Input, Ui};
use crate::{CanvasEvent, Message};
use accesskit::{Action, Role};
use loom_patch::FRONT_PANEL;
use loom_ui_core::{Key, Modifiers, PointerButton, PointerEvent, UiId};

/// A front panel with a meter on each of two level meter modules, and with
/// a knob where `KNOB` is.
const PATCH: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Lead"),
    modules: [
        PatchModule(id: 1, kind: "loom.display.meter@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "loom.display.meter@1", position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "loom.filter.svf@1", position: Some((400.0, 0.0))),
    ],
    exposed: [
        Exposed(name: "Level", module: 1, output: "out"),
        Exposed(name: "Echo level", module: 2, output: "out"),
        KNOB
    ],
)"#;

/// A patch whose front panel and whose sub-patch each have a Level.
const LEVELS: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Lead"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "loom.display.meter@1"),
                PatchModule(id: 2, kind: "loom.filter.svf@1"),
            ],
            cables: [],
            exposed: [
                Exposed(name: "Level", module: 1, output: "out"),
                Exposed(name: "Cutoff", module: 2, param: "cutoff"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "loom.display.meter@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "loom.struct.subpatch@1", subpatch: Some("voice"), position: Some((200.0, 0.0))),
    ],
    exposed: [Exposed(name: "Level", module: 1, output: "out")],
)"#;

/// [`PATCH`] in a window with the pane open and every meter's clip light
/// lit, with a knob on the panel or none.
fn open(knob: bool) -> Ui {
    let knob = if knob {
        r#"Exposed(name: "Cutoff", module: 3, param: "cutoff"),"#
    } else {
        ""
    };
    let mut ui = Ui::with_app(app_of(&PATCH.replace("KNOB", knob)));
    let _ = ui.redraw();
    toggle(&mut ui);
    for meter in meters(&ui) {
        clip(ui.app_mut(), meter);
    }
    let _ = ui.redraw();
    assert_eq!(lights(&ui), [true; 4]);
    ui
}

/// The patch's meters: the pane's Level and Echo level, then the two
/// modules' own.
fn meters(ui: &Ui) -> [(u32, usize); 4] {
    let front = |name: &str| {
        let WidgetIndex(widget) = widget_named(&ui.app().session.hierarchy, FRONT_PANEL, name).expect("on the panel");
        (FRONT_PANEL.0, widget)
    };
    [front("Level"), front("Echo level"), (1, 0), (2, 0)]
}

/// Which of [`meters`] have their clip light lit.
fn lights(ui: &Ui) -> [bool; 4] {
    meters(ui).map(|meter| lit(ui.app(), meter))
}

/// Only Level's light, the first of [`meters`], is out.
const LEVEL_OUT: [bool; 4] = [false, true, true, true];

/// The ID of More's item that resets `item`.
fn reset_id(item: &str) -> UiId {
    menu_id().with("reset-clip").with(item)
}

/// Moves the focus to More by Tab from the canvas's last tile.
fn tab_to_more(ui: &mut Ui) {
    let last = ui.app().session.scene.reading_order().last().expect("a tile").id;
    ui.send(Message::Canvas(CanvasEvent::SelectByKey(last)));
    ui.app_mut().a11y.request_control(None);
    let _ = ui.redraw();
    for _ in 0..20 {
        tap(ui, Key::Tab, Modifiers::NONE);
        if ui.runtime().focused() == Some(&more_id()) {
            return;
        }
    }
    panic!("Tab never reached More");
}

/// The pane's part called `name`.
fn part(ui: &mut Ui, name: &str) -> UiId {
    let tree = ui.a11y_tree();
    let mut parts = tree.parts_under(&controls_id()).into_iter();
    let part = parts.find(|id| tree.node_by_id(id).name() == Some(name));
    part.unwrap_or_else(|| panic!("no {name} in the pane"))
}

/// Presses `button` at the middle of the pane's meter that shows `item`.
fn press_meter(ui: &mut Ui, item: &str, button: PointerButton) {
    let id = part(ui, item);
    let bounds = ui.a11y_tree().node_by_id(&id).bounds().expect("its place");
    let at = loom_ui_core::Point::new(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    ui.move_to(at);
    ui.step(&[Input::pointer(PointerEvent::Pressed(button))]);
    ui.step(&[Input::pointer(PointerEvent::Released(button))]);
    let _ = ui.redraw();
}

/// By keys alone: Tab to More, Enter opens its menu on the first meter, and
/// Enter clears that meter's clip light. The other meter's light stays lit,
/// and so do the modules' own. More has the keys again, the status line
/// says which light went out, and a screen reader hears it. It is no step
/// of Undo.
#[test]
fn one_meters_clip_is_reset_by_keys() {
    let mut ui = open(true);
    let mut listener = Listener::starts(&mut ui);
    let patch = ui.app().current_patch();
    let steps = ui.app().session.edits.history.len();
    tab_to_more(&mut ui);
    let _ = listener.hears(&mut ui);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(ui.runtime().focused(), Some(&reset_id("Level")), "on its first item");
    assert!(ui.runtime().focus_ring().is_some(), "with a ring");
    assert_eq!(focused(&mut ui), "Reset clip: Level");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(lights(&ui), LEVEL_OUT);
    assert!(ui.app().overlays.pane_menu().is_none(), "the menu closed");
    assert_eq!(ui.runtime().focused(), Some(&more_id()), "More has the keys again");
    assert_eq!(status(&ui), "Clip reset: Level");
    assert_eq!(listener.hears(&mut ui), ["Clip reset: Level"]);
    assert_eq!(ui.app().session.edits.history.len(), steps, "no step of Undo");
    assert_eq!(ui.app().current_patch(), patch);

    // A light that comes on again is heard going out again.
    let level = meters(&ui)[0];
    clip(ui.app_mut(), level);
    assert_eq!(lights(&ui), [true; 4]);
    tap(&mut ui, Key::Space, Modifiers::NONE);
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_eq!(lights(&ui), LEVEL_OUT);
    assert_eq!(listener.hears(&mut ui), ["Clip reset: Level"]);
}

/// The menu follows the APG menu button pattern: Down and Up move in it, it
/// has the keys on the second meter, Escape closes it with nothing reset
/// and More has the keys, and Tab closes it and goes on from More.
#[test]
fn more_is_a_menu_button() {
    let mut ui = open(true);
    tab_to_more(&mut ui);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Reset clip: Echo level");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(lights(&ui), [true; 4], "Escape resets nothing");
    assert_eq!(ui.runtime().focused(), Some(&more_id()));
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    tap(&mut ui, Key::Up, Modifiers::NONE);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(lights(&ui), [true, false, true, true]);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert!(ui.app().overlays.pane_menu().is_none(), "Tab closed it");
    assert_eq!(focused(&mut ui), "Cutoff", "and went on from More");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert!(ui.app().overlays.pane_menu().is_none());
    assert!(ui.app().view_has_focus(View::Canvas), "and back from More");
}

/// A screen reader meets More as a button that opens a menu, inside the
/// pane's region, and the menu's items by what they reset.
#[test]
fn a_screen_reader_meets_more() {
    let mut ui = open(true);
    let tree = ui.a11y_tree();
    let more = tree.node_by_id(&more_id());
    assert_eq!((more.role(), more.name()), (Role::Button, Some("More")));
    assert!(more.opens_menu());
    assert_eq!(more.expanded(), Some(false));
    assert!(tree.parts_under(&surface_id()).contains(&more_id()));
    ui.a11y_action(&more_id(), Action::Click);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let menu = tree.node_by_id(&menu_id());
    assert_eq!((menu.role(), menu.name()), (Role::Menu, Some("More")));
    let names: Vec<_> = menu.children().iter().filter_map(|item| item.name()).collect();
    assert_eq!(names, ["Reset clip: Level", "Reset clip: Echo level"]);
    ui.a11y_action(&reset_id("Echo level"), Action::Click);
    let _ = ui.redraw();
    assert_eq!(lights(&ui), [true, false, true, true]);
}

/// A right-click on a meter of the pane opens its menu, whose one item
/// clears that meter's light. A right-click on a knob opens none.
#[test]
fn a_right_click_on_a_meter_resets_its_clip() {
    let mut ui = open(true);
    press_meter(&mut ui, "Level", PointerButton::Right);
    let menu = ui.app().menu_model().expect("the menu is open");
    let labels: Vec<_> = menu.items.iter().map(|item| item.label.as_str()).collect();
    assert_eq!((menu.label.as_str(), labels), ("Level menu", vec!["Reset clip"]));
    assert_eq!(lights(&ui), [true; 4], "opening it resets nothing");
    let _ = ui.click_text("Reset clip");
    let _ = ui.redraw();
    assert_eq!(lights(&ui), LEVEL_OUT);
    assert_eq!(status(&ui), "Clip reset: Level");
    press_meter(&mut ui, "Cutoff", PointerButton::Right);
    assert!(ui.app().menu_model().is_none());
}

/// A screen reader's Click on a meter of the pane clears its light, and
/// says so. The meter offers it only while its light is lit, and the same
/// meter on its module's tile never does.
#[test]
fn a_screen_reader_resets_a_meter_by_its_node() {
    let mut ui = open(true);
    let meter = part(&mut ui, "Level");
    let tree = ui.a11y_tree();
    assert!(tree.node_by_id(&meter).offers(Action::Click));
    let tile = crate::a11y::tree::tile_id(1);
    for part in tree.parts_under(&tile) {
        let node = tree.node_by_id(&part);
        assert!(node.role() != Role::Meter || !node.offers(Action::Click), "{part}");
    }
    let mut listener = Listener::starts(&mut ui);
    ui.a11y_action(&meter, Action::Click);
    assert_eq!(listener.hears(&mut ui), ["Clip reset: Level"]);
    assert_eq!(lights(&ui), LEVEL_OUT);
    // Live values reach the tree at most every 250 ms.
    let _ = ui.wake_after(std::time::Duration::from_millis(300));
    let _ = ui.redraw();
    assert!(!ui.a11y_tree().node_by_id(&meter).offers(Action::Click));
    ui.app_mut().alerts.say("");
    ui.a11y_action(&meter, Action::Click);
    assert_eq!(status(&ui), "", "a light that is out is not reset");
}

/// Tab meets More before the controls and Shift+Tab after them, Ctrl+Tab
/// knows it is in the pane, and Escape goes from it to the pane itself.
#[test]
fn the_keys_go_through_more() {
    let mut ui = open(true);
    tab_to_more(&mut ui);
    assert!(ui.runtime().focus_ring().is_some());
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Cutoff");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), Some(&more_id()));
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert!(ui.app().view_has_focus(View::Canvas), "and out to the canvas");
    for (back, lands) in [(false, "column"), (true, "canvas")] {
        tab_to_more(&mut ui);
        let keys = if back { CONTROL_SHIFT } else { Modifiers::CONTROL };
        tap(&mut ui, Key::Tab, keys);
        let region = if ui.app().view_has_focus(View::Canvas) {
            "canvas"
        } else if (ui.app().focus.as_ref()).is_some_and(|id| id.is_under(&surface_id())) {
            "pane"
        } else {
            "column"
        };
        assert_eq!(region, lands);
    }
    tab_to_more(&mut ui);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().view_has_focus(View::Pane));
    assert_eq!(focused(&mut ui), "Controls", "the pane itself");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), Some(&more_id()), "back to More");
}

/// On a panel with only meters, Tab stops on More alone, both ways.
#[test]
fn tab_stops_on_more_alone_where_there_is_no_control() {
    let mut ui = open(false);
    tab_to_more(&mut ui);
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    let after = ui.runtime().focused().expect("a stop").clone();
    assert!(after.is_under(&crate::tabs::tabs_id()), "{after}");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), Some(&more_id()));
}

/// More shows only while the panel has a meter with a clip light. When the
/// last one goes, an open menu closes and the keys go to the pane itself.
#[test]
fn more_goes_with_the_last_meter() {
    let mut ui = open(true);
    tab_to_more(&mut ui);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert!(ui.app().overlays.pane_menu().is_some());
    let unexpose = |ui: &mut Ui, name: &str| {
        let item = ui
            .app()
            .session
            .hierarchy
            .exposed_index(FRONT_PANEL, name)
            .expect("exposed");
        ui.send(Message::Inspector(crate::inspector::Message::Unexpose {
            module: FRONT_PANEL.0,
            index: item.0,
        }));
        let _ = ui.redraw();
    };
    unexpose(&mut ui, "Level");
    let menu = ui.app().menu_model().expect("still open");
    assert_eq!(menu.items.len(), 1);
    unexpose(&mut ui, "Echo level");
    assert!(ui.app().overlays.pane_menu().is_none(), "nothing left to reset");
    let _ = ui.redraw();
    assert!(!ui.a11y_tree().has_part_under(&more_id()));
    assert!(ui.app().view_has_focus(View::Pane), "{:?}", ui.runtime().focused());
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert!(ui.app().more_shown(), "Undo brings the meter back");
}

/// Meters called the same are told apart by their modules, and then by a
/// number; one with a name of its own keeps it.
#[test]
fn meters_called_the_same_are_told_apart() {
    let meter = |name: &str, widget: usize| Meter {
        widget,
        item: format!("Item {widget}"),
        name: name.to_string(),
    };
    let mut meters = [
        meter("Level", 1),
        meter("Gain", 2),
        meter("Level", 3),
        meter("Level", 4),
    ];
    let modules = ["", "Kick", "Kick", "Snare", "Kick"];
    tell_apart(&mut meters, |meter| Some(modules[meter.widget].to_string()));
    let names = meters.map(|meter| meter.name);
    assert_eq!(names, ["Level, Kick, 1", "Gain", "Level, Snare", "Level, Kick, 2"]);
}

/// Tab from the menu of a meter goes where Tab in the pane goes from the
/// control that has the keys, both ways, and from the pane itself.
#[test]
fn tab_from_a_meters_menu_goes_as_tab_in_the_pane_goes() {
    for back in [false, true] {
        for on in ["Controls", "Cutoff"] {
            let mut lands = Vec::new();
            for menu in [false, true] {
                let mut ui = open(true);
                tab_to_more(&mut ui);
                let key = if on == "Cutoff" { Key::Tab } else { Key::Escape };
                tap(&mut ui, key, Modifiers::NONE);
                assert_eq!(focused(&mut ui), on);
                if menu {
                    press_meter(&mut ui, "Level", PointerButton::Right);
                    // On its item: Tab under a menu with none does nothing,
                    // as under a tile's.
                    tap(&mut ui, Key::Down, Modifiers::NONE);
                    assert_eq!(focused(&mut ui), "Reset clip");
                }
                let keys = if back { Modifiers::SHIFT } else { Modifiers::NONE };
                tap(&mut ui, Key::Tab, keys);
                assert!(ui.app().overlays.pane_menu().is_none());
                lands.push((focused(&mut ui), ui.runtime().focused().cloned()));
            }
            assert_eq!(lands[0], lands[1], "from {on}, back: {back}");
        }
    }
}

/// A menu of the pane closes when the pane shows another level's panel,
/// also where that panel has an item of the same name: the menu would name
/// another meter. The other meter keeps its light.
#[test]
fn a_menu_closes_when_the_pane_shows_another_level() {
    for more in [false, true] {
        let mut ui = Ui::with_app(app_of(LEVELS));
        let _ = ui.redraw();
        toggle(&mut ui);
        if more {
            tab_to_more(&mut ui);
            tap(&mut ui, Key::Enter, Modifiers::NONE);
        } else {
            press_meter(&mut ui, "Level", PointerButton::Right);
        }
        assert!(ui.app().overlays.pane_menu().is_some());
        let inside = ui.app().session.hierarchy.path_of(loom_core::ModuleId(2));
        ui.send(Message::OpenLevel(inside));
        let _ = ui.redraw();
        assert!(ui.app().more_shown(), "it has a Level of its own");
        assert!(ui.app().overlays.pane_menu().is_none());
        assert_eq!(
            ui.runtime().focused() == Some(&more_id()),
            more,
            "the keys are where the menu gives them"
        );
    }
}
