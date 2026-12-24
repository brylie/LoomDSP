//! The keys of Edit, and what is said.

use super::*;
use crate::ui_test::announced::Listener;

/// An arrow moves the selection by one unit, Shift+arrow by 10, as one step
/// each, and the line says where the item is. A plain arrow on an item that
/// is not selected selects it alone first.
#[test]
fn arrows_move() {
    let mut ui = arranged();
    let mut listener = Listener::starts(&mut ui);
    tab_to(&mut ui, "Gate, button");
    let _ = listener.hears(&mut ui);
    assert!(selected(&ui).is_empty(), "Tab selects nothing");
    let before = steps(&ui);
    step(&mut ui, Key::Down, Modifiers::NONE);
    assert_eq!(selected(&ui), ["Gate, button"]);
    assert_eq!(area(&ui, "Gate, button"), (12, 1, 6, 3));
    assert_eq!(listener.hears(&mut ui), ["Gate, column 13, row 2, 5 of 6"]);
    assert_eq!((steps(&ui), step_name(&ui)), (before + 1, "move Gate".to_string()));
    step(&mut ui, Key::Down, Modifiers::SHIFT);
    assert_eq!(area(&ui, "Gate, button").1, 11);
    assert_eq!(steps(&ui), before + 2);
    step(&mut ui, Key::Up, Modifiers::SHIFT);
    step(&mut ui, Key::Up, Modifiers::SHIFT);
    assert_eq!(area(&ui, "Gate, button").1, 0, "a step past the edge ends there");
    let _ = listener.hears(&mut ui);
    let now = steps(&ui);
    step(&mut ui, Key::Up, Modifiers::NONE);
    assert_eq!(listener.hears(&mut ui), ["Warning: No room above"]);
    assert_eq!(steps(&ui), now, "a refusal leaves no step");
    assert_eq!(focused(&mut ui), "Gate, button", "the focus stays");
}

/// A held arrow is one step of Undo, and says once where the item is, when
/// the key is let go. So are quick presses, as on the canvas.
#[test]
fn a_held_arrow_is_one_step() {
    let mut ui = arranged();
    tab_to(&mut ui, "Gate, button");
    let before = steps(&ui);
    let mut listener = Listener::starts(&mut ui);
    let _ = ui.key_down(Key::Down, false);
    for _ in 0..3 {
        let _ = ui.key_down(Key::Down, true);
    }
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Gate, button").1, 4);
    assert_eq!(steps(&ui), before, "not yet");
    assert!(listener.hears(&mut ui).is_empty());
    let _ = ui.key_up(Key::Down);
    let _ = ui.redraw();
    assert_eq!(listener.hears(&mut ui), ["Gate, column 13, row 5, 5 of 6"]);
    rest(&mut ui);
    assert_eq!(steps(&ui), before + 1);
    assert!(listener.hears(&mut ui).is_empty(), "said once");
    // Quick presses are one step, and each is said.
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Right, Modifiers::NONE);
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.last().map(String::as_str), Some("Gate, column 14, row 6, 5 of 6"));
    assert_eq!(steps(&ui), before + 1, "not yet");
    rest(&mut ui);
    assert_eq!(steps(&ui), before + 2);
    // Another key ends them at once.
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(steps(&ui), before + 3);
    tab_to(&mut ui, "Gate, button");
    // What the keys go to, and the window, end it too.
    let _ = ui.key_down(Key::Up, false);
    let _ = ui.window_event(kudelma_ui::WindowEvent::Focused(false));
    let _ = ui.redraw();
    assert_eq!(steps(&ui), before + 4);
    assert!(!ui.app().panel_change_open());
    let _ = ui.window_event(kudelma_ui::WindowEvent::Focused(true));
    tab_to(&mut ui, "Gate, button");
    let _ = ui.key_down(Key::Up, false);
    ui.click_text("Inspector");
    let _ = ui.redraw();
    assert_eq!(steps(&ui), before + 5);
    assert!(!ui.app().panel_change_open());
}

/// A held arrow that meets the edge says so at once, and its release says
/// where the item is. A screen reader hears the refusal once.
#[test]
fn a_held_arrow_at_the_edge_says_both() {
    let mut ui = arranged();
    tab_to(&mut ui, "Voice one, label");
    let mut listener = Listener::starts(&mut ui);
    let _ = ui.key_down(Key::Left, false);
    for _ in 0..20 {
        let _ = ui.key_down(Key::Left, true);
    }
    let _ = ui.redraw();
    assert_eq!(status(&ui), "No room to the left");
    let _ = ui.key_up(Key::Left);
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Voice one, label").0, 0);
    assert!(status(&ui).starts_with("Voice one, column 1, row 9"), "{}", status(&ui));
    let heard = listener.hears(&mut ui);
    let refusals = heard.iter().filter(|said| said.contains("No room")).count();
    assert_eq!(refusals, 1, "{heard:?}");
    assert!(
        heard.iter().any(|said| said.starts_with("Voice one, column 1")),
        "{heard:?}"
    );
}

/// Alt+arrow resizes what can grow, says the size, and says why it cannot.
#[test]
fn alt_arrows_resize() {
    let mut ui = arranged();
    let mut listener = Listener::starts(&mut ui);
    tab_to(&mut ui, "Wave, scope");
    let _ = listener.hears(&mut ui);
    step(&mut ui, Key::Right, ALT);
    assert_eq!(listener.hears(&mut ui), ["Wave, 10 by 6"]);
    assert_eq!(step_name(&ui), "resize Wave");
    step(&mut ui, Key::Down, ALT);
    assert_eq!(listener.hears(&mut ui), ["Wave, 10 by 7"]);
    for _ in 0..2 {
        step(&mut ui, Key::Left, ALT);
    }
    assert_eq!(status(&ui), "Already at its smallest size.");
    tab_to(&mut ui, "Cutoff, knob");
    step(&mut ui, Key::Right, ALT);
    assert_eq!(status(&ui), "Cutoff has one size.");
    assert_eq!(focused(&mut ui), "Cutoff, knob");
}

/// Holds Alt and `key` down for `repeats` repeats after the first press.
fn hold_alt(ui: &mut Ui, key: Key, repeats: usize) {
    for repeat in std::iter::once(false).chain(std::iter::repeat_n(true, repeats)) {
        let _ = ui.step(&[crate::ui_test::key_press(key, ALT, None, repeat)]);
    }
}

/// A frame grown by a held Alt+arrow says every control it took in while
/// the key was down, and not only those of the last repeat. A quick press
/// after it says only what it took in itself.
#[test]
fn a_held_key_says_all_a_frame_took_in() {
    let mut ui = arranged();
    tab_to(&mut ui, "Filter, frame");
    hold_alt(&mut ui, Key::Right, 17);
    let _ = ui.key_up(Key::Right);
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Filter, 28 by 6. Filter: 2 more controls");
    // A quick press after it is said on its own, from where it began.
    tap(&mut ui, Key::Right, ALT);
    assert_eq!(status(&ui), "Filter, 29 by 6");
}

/// A frame grown and shrunk back while the keys were down took nothing in,
/// so nothing is said of it.
#[test]
fn a_frame_grown_and_shrunk_back_took_nothing_in() {
    let mut ui = arranged();
    tab_to(&mut ui, "Filter, frame");
    hold_alt(&mut ui, Key::Right, 7);
    hold_alt(&mut ui, Key::Left, 7);
    let _ = ui.key_up(Key::Left);
    let _ = ui.redraw();
    assert_eq!(status(&ui), "Filter, 10 by 6");
}

/// On the grip, and on the pane itself with nothing selected, Alt+arrow
/// changes the panel's size. A plain arrow there moves nothing.
#[test]
fn alt_arrows_resize_the_panel() {
    let mut ui = arranged();
    tab_to(&mut ui, "Panel size");
    step(&mut ui, Key::Right, ALT);
    assert_eq!(status(&ui), "Panel size 31 by 12");
    assert_eq!(step_name(&ui), "resize panel");
    ui.send(Message::PaneMenu(crate::pane::menu::Message::ToPane));
    let _ = ui.redraw();
    assert_eq!(focused(&mut ui), "Controls");
    step(&mut ui, Key::Down, ALT);
    assert_eq!(status(&ui), "Panel size 31 by 13");
    let before = steps(&ui);
    step(&mut ui, Key::Down, Modifiers::NONE);
    step(&mut ui, Key::Right, Modifiers::SHIFT);
    assert_eq!(steps(&ui), before);
    // With something selected, the pane itself moves it.
    ui.send(Message::PanelEdit(super::super::Message::Command(
        super::super::menu::Command::SelectAll,
    )));
    let _ = ui.redraw();
    step(&mut ui, Key::Down, Modifiers::NONE);
    assert_eq!(status(&ui), "6 items, column 1, row 2");
}

/// Space adds the focused item to the selection and takes it away, and never
/// plays or stops. Cmd+A or Ctrl+A selects all of the panel, and nothing on
/// the canvas.
#[test]
fn space_and_select_all() {
    let mut ui = arranged();
    let running = ui.app().session.controller.transport().running;
    tab_to(&mut ui, "Cutoff, knob");
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_eq!(status(&ui), "1 item selected");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_eq!(status(&ui), "2 items selected");
    assert_eq!(selected(&ui), ["Cutoff, knob", "Resonance, knob"]);
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_eq!(selected(&ui), ["Cutoff, knob"]);
    shortcut(&mut ui, 'a');
    assert_eq!(selected(&ui).len(), 6);
    assert_eq!(status(&ui), "6 items selected");
    assert!(ui.app().session.selection.is_empty(), "nothing on the canvas");
    ui.send(Message::PaneMenu(crate::pane::menu::Message::ToPane));
    let _ = ui.redraw();
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert_eq!(ui.app().session.controller.transport().running, running);
}

/// Delete and Backspace take the selection off, in one step, or the focused
/// item when it is not selected. A frame leaves what is in it.
#[test]
fn delete_and_backspace() {
    for key in [Key::Delete, Key::Backspace] {
        let mut ui = arranged();
        pick(&mut ui, "Cutoff, knob");
        add(&mut ui, "Filter, frame");
        add(&mut ui, "Voice one, label");
        let before = steps(&ui);
        tap(&mut ui, key, Modifiers::NONE);
        assert_eq!(said(&ui), ["Gate, button", "Wave, scope", "Resonance, knob"]);
        assert_eq!(status(&ui), "Removed from the panel: 1 control, 1 label, 1 frame.");
        assert_eq!(steps(&ui), before + 1);
        assert_eq!(focused(&mut ui), "Wave, scope", "the one before, since it was the last");
        ui.send(Message::Undo);
        let _ = ui.redraw();
        assert_eq!(said(&ui).len(), 6);
        assert_eq!(focused(&mut ui), "Filter, frame", "the first that came back");
        tab_to(&mut ui, "Wave, scope");
        tap(&mut ui, key, Modifiers::NONE);
        assert_eq!(said(&ui).len(), 5);
        assert_eq!(status(&ui), "Removed from the panel: 1 control.");
    }
}

/// Keys on a button of the header act on no item.
#[test]
fn the_header_leaves_the_panel_alone() {
    let mut ui = arranged();
    pick(&mut ui, "Gate, button");
    let before = (steps(&ui), items(&ui));
    for id in [super::super::arrange_id(), super::super::label_id(), edit_id()] {
        ui.a11y_action(&id, Action::Focus);
        for key in [Key::Down, Key::Delete, Key::Backspace] {
            tap(&mut ui, key, Modifiers::NONE);
        }
        tap(&mut ui, Key::Right, ALT);
        assert_eq!((steps(&ui), items(&ui)), before, "{id}");
    }
}

/// Escape goes back one step at a time: the selection, Edit, the pane. On a
/// button of the header it goes to the pane itself, and clears nothing.
#[test]
fn escape_goes_back_one_step_at_a_time() {
    let mut ui = arranged();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    tab_to(&mut ui, "Cutoff, knob");
    tap(&mut ui, Key::Space, Modifiers::NONE);
    ui.a11y_action(&super::super::arrange_id(), Action::Focus);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Controls");
    assert_eq!(selected(&ui), ["Cutoff, knob"]);
    tab_to(&mut ui, "Cutoff, knob");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(selected(&ui).is_empty());
    assert_eq!(focused(&mut ui), "Cutoff, knob");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(!ui.app().panel_edited());
    assert_eq!(status(&ui), OFF);
    assert_eq!(ui.runtime().focused(), Some(&edit_id()));
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(focused(&mut ui), "Controls");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().view_has_focus(View::Canvas));
    assert_eq!(ui.app().session.selection, [2].into(), "the canvas as it was");
}

/// The pane works by keys alone: into it by Tab, Edit on, two items selected,
/// moved, resized, grouped, and out, with every line said once.
#[test]
fn the_panel_is_arranged_by_keys_alone() {
    let mut ui = open(&with_panel(&patch(false), PANEL));
    let last = ui.app().session.scene.reading_order().last().expect("a tile").id;
    ui.send(Message::Canvas(CanvasEvent::SelectByKey(last)));
    ui.app_mut().a11y.request_control(None);
    let _ = ui.redraw();
    let mut listener = Listener::starts(&mut ui);
    for _ in 0..20 {
        if ui.runtime().focused() != Some(&edit_id()) {
            tap(&mut ui, Key::Tab, Modifiers::NONE);
        }
    }
    let _ = listener.hears(&mut ui);
    let mut hears = |ui: &mut Ui, key: Key, modifiers: Modifiers, words: &[&str]| {
        tap(ui, key, modifiers);
        assert_eq!(listener.hears(ui), words, "{key:?} {modifiers:?}");
    };
    let none = Modifiers::NONE;
    hears(&mut ui, Key::Enter, none, &[ON]);
    for _ in 0..3 {
        hears(&mut ui, Key::Tab, none, &[]);
    }
    assert_eq!(ui.runtime().focused(), Some(&super::super::frame_id()));
    for _ in 0..4 {
        hears(&mut ui, Key::Tab, none, &[]);
    }
    assert_eq!(focused(&mut ui), "Gate, button");
    hears(&mut ui, Key::Space, none, &["1 item selected"]);
    hears(&mut ui, Key::Tab, none, &[]);
    hears(&mut ui, Key::Space, none, &["2 items selected"]);
    hears(&mut ui, Key::Down, none, &["2 items, column 13, row 2"]);
    hears(
        &mut ui,
        Key::Right,
        ALT,
        &["Warning: Select one control or frame that can grow"],
    );
    for _ in 0..30 {
        if ui.runtime().focused() != Some(&super::super::arrange_id()) {
            hears(&mut ui, Key::Tab, Modifiers::SHIFT, &[]);
        }
    }
    hears(&mut ui, Key::Enter, none, &[]);
    for _ in 0..40 {
        if focused(&mut ui) != "Group" {
            hears(&mut ui, Key::Down, none, &[]);
        }
    }
    hears(&mut ui, Key::Enter, none, &["Group, column 13, row 1, 4 of 7"]);
    assert_eq!(focused(&mut ui), "Group, frame");
    assert_eq!(selected(&ui), ["Group, frame"]);
    hears(&mut ui, Key::Escape, none, &[]);
    hears(&mut ui, Key::Escape, none, &[OFF]);
}
