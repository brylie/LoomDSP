//! Tests of the sidebar (`sidebar.rs`; visual-system.md, The sidebar).

use super::{button_id, holds};
use crate::canvas::canvas_id;
use crate::ui_test::Ui;
use crate::{CanvasEvent, Message, style};
use accesskit::Action;
use kudelma_ui_core::{Key, Modifiers};

/// The window on the subtractive example, laid out, with the sidebar
/// open, as the harness opens it.
fn window() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    assert!(ui.app().sidebar_open, "the harness opens it");
    ui
}

/// Cmd+I on a Mac, Ctrl+I elsewhere, then a redraw.
fn key(ui: &mut Ui) {
    let _ = ui.tap(Key::Character('i'), Modifiers::platform_shortcut());
    let _ = ui.redraw();
}

/// The app starts with the sidebar closed, and the Sidebar button and
/// View › Sidebar say so (Brylie, 2026-12-18).
#[test]
fn the_app_starts_with_the_sidebar_closed() {
    let app = crate::snapshot::headless(&crate::tests::app_args()).expect("an empty patch");
    assert!(!app.sidebar_open);
    let model = app.toolbar_model();
    for name in ["sidebar", "view_sidebar"] {
        let button = model.buttons.iter().find(|button| button.name == name).expect(name);
        assert_eq!(button.on, Some(false), "{name} is off");
    }
}

/// The key closes the sidebar and opens it again. Closed, the column is
/// not laid out, none of its parts is a stop, and the canvas takes its
/// room; the Sidebar button is lit only while it is open.
#[test]
fn the_key_closes_and_opens_the_sidebar() {
    let mut ui = window();
    let width = |ui: &Ui| ui.runtime().bounds(&canvas_id()).expect("the canvas").width;
    let open = width(&ui);
    assert!(ui.text("Inspector").is_some(), "the tabs show");
    key(&mut ui);
    assert!(!ui.app().sidebar_open);
    assert!(ui.text("Inspector").is_none(), "the tabs are gone");
    assert!(ui.app().tabs_stops().is_empty(), "no stop is left in it");
    assert!(!ui.app().our_stops().iter().any(holds));
    assert!(
        width(&ui) >= open + style::RIGHT_COLUMN_WIDTH,
        "the canvas takes the column's room: {} from {open}",
        width(&ui)
    );
    // Plain, never lit: a view is a place, not a mode. Pressed while open.
    let lit = |ui: &Ui| {
        let model = ui.app().toolbar_model();
        let button = model.buttons.iter().find(|button| button.name == "sidebar").cloned();
        let button = button.expect("the Sidebar button");
        assert_eq!(crate::toolbar::role_of(&button), style::Role::Secondary);
        button.on == Some(true)
    };
    assert!(!lit(&ui), "not pressed while closed");
    key(&mut ui);
    assert!(ui.app().sidebar_open);
    assert!(ui.text("Inspector").is_some(), "the tabs show again");
    assert!(lit(&ui), "pressed while open");
}

/// Closing the sidebar while the focus is in it puts the focus on the
/// Sidebar button, so the keys never stay on a part that is gone.
#[test]
fn closing_it_from_inside_puts_the_focus_on_its_button() {
    let mut ui = window();
    let tab = crate::tabs::tab_id(ui.app().right_tab);
    ui.a11y_action(&tab, Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.app().focus.as_ref(), Some(&tab));
    key(&mut ui);
    assert_eq!(ui.app().focus.as_ref(), Some(&button_id()));
}

/// Ctrl+Tab passes a closed sidebar by: it goes round the toolbar and
/// the canvas only.
#[test]
fn ctrl_tab_passes_a_closed_sidebar_by() {
    let mut ui = window();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    key(&mut ui);
    let mut round = Vec::new();
    for _ in 0..4 {
        let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
        let _ = ui.redraw();
        let focus = ui.app().focus.clone();
        assert!(
            !focus.as_ref().is_some_and(holds),
            "the focus is never in the closed sidebar: {focus:?}"
        );
        round.push(match focus {
            Some(id) if id.is_under(&crate::toolbar::toolbar_id()) => "toolbar",
            Some(id) if id.is_under(&canvas_id()) => "canvas",
            other => panic!("Ctrl+Tab landed on {other:?}"),
        });
    }
    assert_eq!(round, ["toolbar", "canvas", "toolbar", "canvas"]);
}

/// Selecting a module leaves a closed sidebar closed, and so does opening
/// another patch: it stays as the player left it (Brylie, 2026-12-18).
#[test]
fn it_stays_as_the_player_left_it() {
    let mut ui = window();
    key(&mut ui);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    assert!(!ui.app().sidebar_open, "selecting does not open it");
    assert!(ui.app_mut().replace_with_empty_patch());
    let _ = ui.redraw();
    assert!(!ui.app().sidebar_open, "another patch does not open it");
    key(&mut ui);
    assert!(ui.app_mut().replace_with_empty_patch());
    let _ = ui.redraw();
    assert!(ui.app().sidebar_open, "nor close it");
}

/// A command aimed at a part of the sidebar opens it first: a tab chosen
/// by a script shows.
#[test]
fn a_command_for_one_of_its_parts_opens_it() {
    let mut ui = window();
    key(&mut ui);
    ui.send(Message::Matrix(crate::matrix::Event::Tab(crate::matrix::Tab::Outline)));
    let _ = ui.redraw();
    assert!(ui.app().sidebar_open);
    assert_eq!(ui.app().right_tab, crate::matrix::Tab::Outline);
}

/// Opening and closing the sidebar by a script, or by its key, leaves the
/// focus where it was when it was not in the sidebar; a pick of View ›
/// Sidebar puts it on View (the WAI-ARIA menu button pattern).
#[test]
fn a_toggle_from_outside_leaves_the_focus_where_it_was() {
    let mut ui = window();
    let file = crate::toolbar::toolbar_id().with("file");
    ui.a11y_action(&file, Action::Focus);
    let _ = ui.redraw();
    for open in [false, true] {
        ui.send(Message::ToggleSidebar);
        let _ = ui.redraw();
        assert_eq!(ui.app().sidebar_open, open);
        assert_eq!(ui.app().focus.as_ref(), Some(&file), "the focus stays on File");
    }
    let _ = ui.choose(crate::toolbar::BarMenu::View, "view_sidebar");
    assert!(!ui.app().sidebar_open);
    let view = crate::toolbar::toolbar_id().with("view");
    assert_eq!(ui.app().focus.as_ref(), Some(&view), "a menu pick ends on View");
}

/// Tab and Shift+Tab walk the whole window without landing in a closed
/// sidebar: with nothing selected, patch info's fields are not stops, and
/// the status bar hands Shift+Tab on past them.
#[test]
fn tab_never_lands_in_a_closed_sidebar() {
    for selected in [false, true] {
        let mut ui = window();
        if selected {
            ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
        }
        key(&mut ui);
        for modifiers in [Modifiers::NONE, Modifiers::SHIFT] {
            for _ in 0..40 {
                let _ = ui.tap(Key::Tab, modifiers);
                let _ = ui.redraw();
                let focus = ui.runtime().focused().cloned();
                assert!(
                    !focus.as_ref().is_some_and(holds),
                    "selected {selected}, {modifiers:?}: {focus:?}"
                );
            }
        }
    }
}

/// A press on the Sidebar button closes the sidebar and opens it again,
/// and the press takes no focus, as no toolbar press does.
#[test]
fn a_press_on_the_button_toggles_it() {
    let mut ui = window();
    for open in [false, true] {
        let button = ui.runtime().bounds(&button_id()).expect("the Sidebar button");
        let _ = ui.move_to(kudelma_ui_core::Point::new(button.center_x(), button.center_y()));
        let _ = ui.press();
        let _ = ui.release();
        let _ = ui.redraw();
        assert_eq!(ui.app().sidebar_open, open);
        assert!(ui.runtime().focus_ring().is_none(), "a press shows no ring");
    }
}

/// O on the canvas opens a closed sidebar on its Outline tab.
#[test]
fn o_opens_it_on_the_outline() {
    let mut ui = window();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    key(&mut ui);
    let _ = ui.tap(Key::Character('o'), Modifiers::NONE);
    let _ = ui.redraw();
    assert!(ui.app().sidebar_open);
    assert_eq!(ui.app().right_tab, crate::matrix::Tab::Outline);
}

/// Cmd+I or Ctrl+I does nothing while an overlay holds the keys, as the
/// other window shortcuts do: the module browser keeps them.
#[test]
fn the_key_waits_under_an_overlay() {
    let mut ui = window();
    ui.send(Message::OpenBrowser);
    let _ = ui.redraw();
    assert!(!ui.app().no_overlay(), "the browser is open");
    key(&mut ui);
    assert!(ui.app().sidebar_open, "unchanged under the browser");
}

/// The sidebar's shadow is drawn over the canvas's right edge by a panel
/// of its own, after the canvas, and that panel takes no pointer: a point
/// under the shadow still hits the canvas. With no rule at its edge, the
/// column starts where the canvas ends (visual-system.md, The sidebar).
#[test]
fn the_shadow_over_the_canvas_takes_no_pointer() {
    let ui = window();
    let canvas = ui.runtime().bounds(&canvas_id()).expect("the canvas");
    let edge = ui
        .runtime()
        .bounds(&super::edge_id())
        .expect("the shadow's panel while open");
    assert_eq!(
        edge.x + edge.width,
        canvas.x + canvas.width,
        "over the canvas's right edge"
    );
    assert_eq!(edge.width, style::SIDEBAR_SHADOW_REACH);
    let tabs = ui.runtime().bounds(&crate::tabs::tabs_id()).expect("the tabs");
    assert_eq!(tabs.x, canvas.x + canvas.width, "no rule between them");
    let under = kudelma_ui_core::Point::new(edge.center().x, edge.center().y);
    let hit = ui.runtime().hit(under).map(|(_, hit)| match hit {
        kudelma_ui::Hit::Element(id) => Some(id.clone()),
        kudelma_ui::Hit::Blocked => None,
    });
    let hit = hit.flatten().expect("something keyed is under the shadow");
    assert!(hit.is_under(&canvas_id()), "the canvas, not the shadow: {hit:?}");
}

/// Closed, the sidebar casts no shadow: its panel is not laid out.
#[test]
fn a_closed_sidebar_casts_no_shadow() {
    let mut ui = window();
    key(&mut ui);
    assert!(ui.runtime().bounds(&super::edge_id()).is_none());
}
