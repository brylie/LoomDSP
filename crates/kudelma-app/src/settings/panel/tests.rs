use super::*;
use crate::devices::fake::{self, Fake};
use crate::input_owner::InputOwner;
use crate::preferences::DeviceChoice;
use crate::settings::Message;
use crate::ui_test::Ui;
use accesskit::{Action, Role as KitRole, Toggled};
use kudelma_core::OutputSafety;
use kudelma_test::TempDir;
use kudelma_ui_core::{Key, Modifiers};
use std::rc::Rc;

/// An app on a fake host with `fake`'s devices, with its preferences file
/// in a folder of its own. No real device's name is ever used.
/// The folder comes first, so a caller that binds the tuple drops it
/// last, after the app.
fn app(name: &str, fake: Fake) -> (TempDir, App, Rc<Fake>) {
    let dir = TempDir::new(&format!("prefs-panel-{name}"));
    let fake = Rc::new(fake);
    let args = crate::Args {
        no_audio: false,
        no_recovery: true,
        devices: crate::devices::Options {
            preferences: Some(dir.join(crate::preferences::FILE_NAME)),
            ..crate::devices::Options::default()
        },
        ..crate::tests::app_args()
    };
    let app = App::boot_with(args, Rc::new(fake::Shared(fake.clone())));
    (dir, app, fake)
}

/// Two output devices and two MIDI inputs.
fn two_of_each() -> Fake {
    Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &["Keys", "Pads"])
}

/// The app in the harness with Preferences opened by Cmd+, as a keyboard
/// user opens it. The folder comes first, as in [`app`].
fn open(name: &str, fake: Fake) -> (TempDir, Ui, Rc<Fake>) {
    let (dir, app, fake) = app(name, fake);
    let mut ui = Ui::with_app(app);
    ui.tap(Key::Character(','), Modifiers::platform_shortcut());
    let _ = ui.redraw();
    assert!(ui.app().preferences_model().is_some(), "Cmd+, opens Preferences");
    (dir, ui, fake)
}

/// Presses `key` and lays out what it changed.
fn tap(ui: &mut Ui, key: Key, modifiers: Modifiers) {
    ui.tap(key, modifiers);
    let _ = ui.redraw();
}

/// Tabs until `id` has the focus.
fn tab_to(ui: &mut Ui, id: &UiId) {
    for _ in 0..64 {
        if ui.runtime().focused() == Some(id) {
            return;
        }
        tap(ui, Key::Tab, Modifiers::NONE);
    }
    panic!("Tab never reached {id}: the focus is on {:?}", ui.runtime().focused());
}

/// A screen reader's `action` on the part `id`, with `data`, sent as the
/// shell sends it: to the runtime first, which carries out the actions of
/// its own selects and fields, then to the app.
fn act(ui: &mut Ui, id: &UiId, action: Action, data: Option<accesskit::ActionData>) {
    let node = ui.a11y_tree().node_by_id(id).node_id();
    let _ = ui.accessibility_turn(kudelma_ui::AccessEvent::Action(accesskit::ActionRequest {
        action,
        target_tree: accesskit::TreeId::ROOT,
        target_node: node,
        data,
    }));
    let _ = ui.redraw();
}

/// Every part's UI ID under `outer` in the tree, in tree order.
fn ids_under(ui: &mut Ui, outer: &UiId) -> Vec<UiId> {
    fn walk(node: crate::ui_test::A11yNode<'_>, outer: &UiId, out: &mut Vec<UiId>) {
        if let Some(id) = node.ui_id().filter(|id| id.is_under(outer) && *id != outer) {
            out.push(id.clone());
        }
        for child in node.children() {
            walk(child, outer, out);
        }
    }
    let tree = ui.a11y_tree();
    let mut out = Vec::new();
    walk(tree.root(), outer, &mut out);
    out
}

/// The output safety mode chosen now.
fn safety(ui: &Ui) -> OutputSafety {
    let model = ui.app().preferences_model().expect("Preferences is open");
    model
        .safety
        .iter()
        .find(|mode| mode.chosen)
        .expect("a mode is chosen")
        .mode
}

/// The window is a dialog named "Preferences", its parts under its body,
/// each named, each list (output safety too) a combo box
/// saying its chosen option, each MIDI input a check box named by its
/// port, Clear turned off with no trigger, and **Your name** a text input
/// (ui-layer.md, section 7, rules 29 and 32).
#[test]
fn preferences_is_a_dialog_of_named_parts() {
    let (_dir, mut ui, _) = open("dialog", two_of_each());
    let tree = ui.a11y_tree();
    let window = tree.node_by_id(&preferences_id());
    assert_eq!(window.role(), KitRole::Dialog);
    assert_eq!(window.name(), Some("Preferences"));
    // Named choices are a select, never radio rows; the chosen mode's line
    // is its description (preferences.md, Output safety).
    let safety = tree.node_by_id(&part_id("safety"));
    assert_eq!(safety.role(), KitRole::ComboBox);
    assert_eq!(safety.name(), Some("Output safety"));
    assert_eq!(safety.value(), Some("Low latency (default)"));
    assert!(
        safety
            .description()
            .is_some_and(|line| line.starts_with("Catches accidents")),
        "{:?}",
        safety.description()
    );
    let device = tree.node_by_id(&part_id("device"));
    assert_eq!(device.role(), KitRole::ComboBox);
    assert!(device.value().is_some_and(|value| value.starts_with("System default")));
    assert!(device.offers(Action::Expand));
    // Each setting on or off that takes effect at once is a switch
    // (visual-system.md, Switches).
    for name in ["Keys", "Pads"] {
        let input = tree.node_by_id(&part_id("midi").with(name));
        assert_eq!(input.role(), KitRole::Switch);
        assert_eq!(input.name(), Some(name));
    }
    let activity = tree.node_by_id(&part_id("activity"));
    assert_eq!(activity.role(), KitRole::Switch);
    assert_eq!(activity.name(), Some("Show signal activity on ports"));
    assert!(
        tree.node_by_id(&part_id("panic").with("clear")).is_disabled(),
        "nothing to clear"
    );
    assert_eq!(tree.node_by_id(&author_part()).role(), KitRole::TextInput);
    assert_eq!(tree.node_by_id(&close_id()).role(), KitRole::Button);
}

/// Two MIDI inputs with one name get two check boxes with two IDs.
#[test]
fn midi_inputs_with_one_name_have_their_own_ids() {
    let (_dir, mut ui, _) = open("same-name", Fake::new(&[fake::device("Fake A")], &["Keys", "Keys"]));
    let boxes = ids_under(&mut ui, &part_id("midi"));
    assert_eq!(boxes.len(), 2);
    assert_ne!(boxes[0], boxes[1]);
}

/// Opened from the keyboard, Close has the focus with a ring; Down and
/// Page Down from Close scroll the body; Tab and Shift+Tab cycle the stops
/// in reading order and stay inside (preferences.md, Keys and focus).
#[test]
fn it_opens_on_close_and_tab_cycles_its_stops() {
    let (_dir, mut ui, _) = open("tab", two_of_each());
    assert_eq!(ui.runtime().focused(), Some(&close_id()));
    assert_eq!(ui.runtime().focus_ring().map(|(id, _)| id), Some(close_id()));
    let offset = |ui: &mut Ui| {
        let _ = ui.redraw();
        ui.runtime().scroll_offset(&body_id()).expect("the body scrolls").0
    };
    let start = offset(&mut ui);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    let down = offset(&mut ui);
    assert!(down > start, "Down scrolls: {start} then {down}");
    tap(&mut ui, Key::PageDown, Modifiers::NONE);
    assert!(offset(&mut ui) > down, "Page Down scrolls further");
    assert_eq!(ui.runtime().focused(), Some(&close_id()), "Close keeps the focus");

    let stops = ui.app().preferences_stops();
    assert_eq!(stops[1], part_id("safety"), "the select is one stop");
    assert!(!stops.contains(&part_id("panic").with("clear")), "Clear is off");
    let mut met = vec![close_id()];
    for _ in 1..stops.len() {
        tap(&mut ui, Key::Tab, Modifiers::NONE);
        met.push(ui.runtime().focused().cloned().expect("a stop has the focus"));
    }
    assert_eq!(met, stops, "in reading order");
    tap(&mut ui, Key::Tab, Modifiers::NONE);
    assert_eq!(ui.runtime().focused(), Some(&close_id()), "it wraps to Close");
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), stops.last(), "Shift+Tab wraps back");
}

/// The output safety select opens with Down and chooses with Enter, as
/// every select does, and its list stops at Off, the last (the
/// select-only combobox pattern, ui-layer.md, section 6, rule 12). The
/// choice is saved and the engine runs it.
#[test]
fn the_safety_select_chooses_off_included() {
    let (_dir, mut ui, _) = open("safety", two_of_each());
    tab_to(&mut ui, &part_id("safety"));
    let choose_next = |ui: &mut Ui| {
        tap(ui, Key::Down, Modifiers::NONE);
        tap(ui, Key::Down, Modifiers::NONE);
        tap(ui, Key::Enter, Modifiers::NONE);
    };
    choose_next(&mut ui);
    assert_eq!(safety(&ui), OutputSafety::Clean);
    assert_eq!(ui.app().rig.store.saved().output_safety, OutputSafety::Clean, "saved");
    assert_eq!(
        ui.app().session.engine.stream.output_safety(),
        OutputSafety::Clean,
        "the engine runs it"
    );
    choose_next(&mut ui);
    assert_eq!(safety(&ui), OutputSafety::Off);
    choose_next(&mut ui);
    assert_eq!(safety(&ui), OutputSafety::Off, "the list stops at the end");
}

/// Escape in the open Output safety list closes only the list, back on
/// the select, with the protection unchanged: moving through the list
/// toward Off and leaving it turns nothing off (preferences.md, Output
/// safety). Preferences stays open.
#[test]
fn escape_in_the_safety_list_changes_nothing() {
    let (_dir, mut ui, _) = open("safety-escape", two_of_each());
    tab_to(&mut ui, &part_id("safety"));
    let before = safety(&ui);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::End, Modifiers::NONE);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(safety(&ui), before, "nothing chosen");
    assert_eq!(ui.app().rig.store.saved().output_safety, before, "nothing saved");
    assert!(ui.app().overlays.preferences().is_some(), "Preferences stays open");
    assert_eq!(ui.runtime().focused(), Some(&part_id("safety")), "back on the select");
}

/// A list opened by keyboard chooses its highlighted option with Enter,
/// and plays on that device; Escape closes an open list with no choice,
/// and a second Escape closes the window.
#[test]
fn a_list_chooses_with_enter_and_escape_closes_it_first() {
    let (_dir, mut ui, _) = open("list", two_of_each());
    tab_to(&mut ui, &part_id("device"));
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(ui.app().rig.shown_audio().device, DeviceChoice::Named("Fake A".into()));
    assert_eq!(ui.app().rig.output.playing.as_ref().unwrap().device, "Fake A");

    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(
        ui.app().preferences_model().is_some(),
        "the first Escape closes the list"
    );
    assert_eq!(ui.app().rig.shown_audio().device, DeviceChoice::Named("Fake A".into()));
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().preferences_model().is_none(), "the second closes the window");
}

/// A screen reader's Increment on the device list plays the next device,
/// as choosing it from the list does, and a step at the last does nothing.
#[test]
fn a_step_on_the_device_list_plays_the_next_device() {
    let (_dir, mut ui, _) = open("step", two_of_each());
    let device = part_id("device");
    act(&mut ui, &device, Action::Increment, None);
    act(&mut ui, &device, Action::Increment, None);
    assert_eq!(ui.app().rig.output.playing.as_ref().unwrap().device, "Fake B");
    assert_eq!(ui.a11y_tree().node_by_id(&device).value(), Some("Fake B"));
    act(&mut ui, &device, Action::Increment, None);
    assert_eq!(
        ui.app().rig.output.playing.as_ref().unwrap().device,
        "Fake B",
        "the last"
    );
}

/// A device that cannot be used is said under the lists, where a screen
/// reader in the window hears it. The list then opens on it and steps on
/// from it, so it never blocks the ones after it (ui-layer.md, section 5,
/// rule 18, the step's start; section 7, rule 27).
#[test]
fn a_device_that_fails_is_said_and_stepped_past() {
    let fake = Fake::new(
        &[fake::device("Fake A"), fake::device("Fake B"), fake::device("Fake C")],
        &[],
    );
    fake.broken.borrow_mut().push("Fake B".into());
    let (_dir, mut ui, _) = open("broken", fake);
    let device = part_id("device");
    act(&mut ui, &device, Action::Increment, None);
    act(&mut ui, &device, Action::Increment, None);
    assert_eq!(
        ui.app().rig.output.playing.as_ref().unwrap().device,
        "Fake A",
        "Fake B is busy"
    );
    let tree = ui.a11y_tree();
    let error = tree.node_by_id(&part_id("audio-error"));
    assert!(error.value().is_some_and(|text| text.contains("Fake B")));
    assert_eq!(tree.node_by_id(&device).value(), Some("Fake A"), "the device in use");

    // Down opens on the failed device; one more Down and Enter take the
    // next, so the step goes on past it.
    tab_to(&mut ui, &device);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Down, Modifiers::NONE);
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(ui.app().rig.output.playing.as_ref().unwrap().device, "Fake C");
    assert!(
        !ui.a11y_tree().has_part_under(&part_id("audio-error")),
        "the error goes once a device works"
    );
}

/// A screen reader's new text for **Your name** is kept as typed text is,
/// and saved when the window closes; Enter saves it too.
#[test]
fn the_name_field_saves_on_enter_and_on_close() {
    let (_dir, mut ui, _) = open("author", Fake::new(&[fake::device("Fake A")], &[]));
    act(
        &mut ui,
        &author_part(),
        Action::SetValue,
        Some(accesskit::ActionData::Value("Ada".into())),
    );
    assert_eq!(ui.a11y_tree().node_by_id(&author_part()).value(), Some("Ada"));
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert_eq!(ui.app().rig.store.saved().author, "Ada", "closing saves it");

    tap(&mut ui, Key::Character(','), Modifiers::platform_shortcut());
    tab_to(&mut ui, &author_part());
    ui.typewrite(" L");
    tap(&mut ui, Key::Enter, Modifiers::NONE);
    assert_eq!(ui.app().rig.store.saved().author, "Ada L", "Enter saves it");
    assert!(ui.app().preferences_model().is_some(), "Enter keeps the window open");
}

/// Escape and Cmd+, from **Your name** close the window and save the
/// name; the focus goes back to what had it before it opened.
#[test]
fn closing_from_the_name_field_saves_and_gives_the_focus_back() {
    let (_dir, app, _) = app("close", Fake::new(&[fake::device("Fake A")], &[]));
    let mut ui = Ui::with_app(app);
    tap(&mut ui, Key::Tab, Modifiers::SHIFT);
    let before = ui
        .runtime()
        .focused()
        .cloned()
        .expect("a stop of the bar has the focus");
    tap(&mut ui, Key::Character(','), Modifiers::platform_shortcut());
    tab_to(&mut ui, &author_part());
    ui.typewrite("Ada");
    tap(&mut ui, Key::Character(','), Modifiers::platform_shortcut());
    assert!(ui.app().preferences_model().is_none(), "Cmd+, closes it from the field");
    assert_eq!(ui.app().rig.store.saved().author, "Ada");
    assert_eq!(ui.runtime().focused(), Some(&before), "the focus came back");
}

/// A press on the backdrop leaves the window open (preferences.md, Keys and
/// focus); Clear moves the focus to Learn when it turns itself off.
#[test]
fn the_backdrop_does_nothing_and_clear_gives_the_focus_to_learn() {
    let (_dir, mut ui, _) = open("backdrop", two_of_each());
    tab_to(&mut ui, &part_id("activity"));
    ui.move_to(kudelma_ui_core::Point::new(4.0, 300.0));
    ui.press();
    ui.release();
    let _ = ui.redraw();
    assert!(ui.app().preferences_model().is_some(), "a press beside it does nothing");
    assert_eq!(
        ui.runtime().focused(),
        Some(&part_id("activity")),
        "the focus stays where it was (section 6, rule 3)"
    );

    ui.app_mut()
        .set_panic_pref(Some(crate::preferences::PanicPref::Note(9, 36)));
    let _ = ui.redraw();
    let clear = part_id("panic").with("clear");
    tab_to(&mut ui, &clear);
    tap(&mut ui, Key::Space, Modifiers::NONE);
    assert!(ui.app().rig.store.saved().panic.is_none(), "cleared");
    assert_eq!(ui.runtime().focused(), Some(&learn_id()));
}

/// A screen reader can choose an external clock source and switch clock
/// sending on.
#[test]
fn midi_clock_preferences_are_operable_with_a_screen_reader() {
    let (_dir, mut ui, fake) = open("midi-clock", Fake::new(&[fake::device("Fake A")], &["Drums"]));
    fake.midi_outputs.borrow_mut().push("Synth".into());
    ui.app_mut().poll_midi();
    let _ = ui.redraw();
    let source = part_id("clock-source");
    assert_eq!(ui.a11y_tree().node_by_id(&source).value(), Some("Internal"));
    act(&mut ui, &source, Action::Increment, None);
    assert_eq!(ui.a11y_tree().node_by_id(&source).value(), Some("Drums"));
    let output = send_clock_id("Synth");
    let tree = ui.a11y_tree();
    let switch = tree.node_by_id(&output);
    assert_eq!(switch.name(), Some("Send clock to Synth"));
    assert_eq!(switch.toggled(), Some(Toggled::False));
    ui.a11y_action(&output, Action::Click);
    assert_eq!(ui.a11y_tree().node_by_id(&output).toggled(), Some(Toggled::True));
}

/// The overlay the tree reports is the one that owns the input, by the
/// same answer the pointer reads: help over Preferences, and the question
/// over Preferences (section 7, rule 27).
#[test]
fn the_tree_reports_the_overlay_that_owns_the_input() {
    let (_dir, mut app, _) = app("owner", two_of_each());
    app.preferences(Message::Open);
    assert_eq!(app.input_owner(), InputOwner::Preferences);
    assert_eq!(app.ours_overlay().map(|(_, _, id)| id), Some(preferences_id()));
    app.overlays.help = Some(crate::help::Help::shortcuts());
    assert_eq!(app.input_owner(), InputOwner::Help);
    assert_eq!(
        app.ours_overlay().map(|(_, _, id)| id),
        Some(crate::overlays::access::help_id())
    );
    app.overlays.help = None;
    app.overlays.question = Some(crate::question::Question::error("No".to_string()));
    assert_eq!(app.input_owner(), InputOwner::Question);
    assert_eq!(
        app.ours_overlay().map(|(_, _, id)| id),
        Some(crate::overlays::access::question_id())
    );
}

/// With audio playing and Preferences open, the audio check finds nothing
/// new, so a screen reader is sent nothing. A device change changes what
/// the window shows, so it is sent.
#[test]
fn preferences_with_audio_playing_sends_only_a_change() {
    let (_dir, mut ui, _) = open("poll", two_of_each());
    assert!(ui.app().session.engine.stream.is_playing());
    ui.reader_starts();
    let _ = ui.take_sent_changes();
    ui.app_mut().poll_audio();
    ui.app_mut().check_audio(std::time::Instant::now());
    let _ = ui.redraw();
    let quiet = ui.take_sent_changes();
    assert!(quiet.is_empty(), "nothing changed, so nothing is sent: {quiet:?}");
    let choose = ui
        .app_mut()
        .preferences_chose(&part_id("device"), 1)
        .expect("the device list chooses");
    ui.send(choose);
    let _ = ui.redraw();
    assert!(!ui.take_sent_changes().is_empty(), "the window shows another device");
}

/// F1 over Preferences opens help; closing it gives the focus back to the
/// part that had it, which is a stop again once Preferences owns the input
/// (help-pages.md; ui-layer.md, section 6, rule 4).
#[test]
fn help_over_preferences_gives_the_focus_back_when_it_closes() {
    let (_dir, mut ui, _) = open("help-back", two_of_each());
    let activity = part_id("activity");
    tab_to(&mut ui, &activity);
    tap(&mut ui, Key::F1, Modifiers::NONE);
    assert!(ui.app().overlays.help.is_some(), "F1 opened help");
    assert!(ui.app().preferences_stops().is_empty(), "Preferences is covered");
    tap(&mut ui, Key::Escape, Modifiers::NONE);
    assert!(ui.app().overlays.help.is_none(), "Escape closed help");
    assert!(ui.app().preferences_model().is_some(), "Preferences stays open");
    assert_eq!(ui.runtime().focused(), Some(&activity));
}

/// A screen reader's action that reaches Preferences while help covers it
/// does nothing (ui-layer.md, section 7, rules 24 and 27): an Expand on the
/// device list opens no list, a Click on Activity changes no setting, and
/// a text edit of the name changes nothing. The node IDs are the ones the
/// tree gave before help opened, as a delayed request carries.
#[test]
fn a_delayed_action_on_preferences_under_help_does_nothing() {
    let (_dir, mut ui, _) = open("covered", two_of_each());
    let device = part_id("device");
    let activity = part_id("activity");
    let author = part_id("author");
    let tree = ui.a11y_tree();
    let nodes = [device.clone(), activity.clone(), author.clone()].map(|id| tree.node_by_id(&id).node_id());
    let shown = |ui: &Ui| format!("{:?}", ui.app().preferences_model());
    tap(&mut ui, Key::F1, Modifiers::NONE);
    assert!(ui.app().overlays.help.is_some(), "F1 opened help");
    let before = (shown(&ui), ui.runtime().focused().cloned());
    for (node, action, data) in [
        (nodes[0], Action::Expand, None),
        (nodes[1], Action::Click, None),
        (nodes[1], Action::Focus, None),
        (
            nodes[2],
            Action::SetValue,
            Some(accesskit::ActionData::Value("Someone".into())),
        ),
    ] {
        let _ = ui.accessibility_turn(kudelma_ui::AccessEvent::Action(accesskit::ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node,
            data,
        }));
        let _ = ui.redraw();
    }
    assert_eq!((shown(&ui), ui.runtime().focused().cloned()), before);
    assert!(ui.app().overlays.help.is_some(), "help is still open");
    assert!(
        !ui.a11y_tree().has_part_under(&device),
        "Preferences stays out of the tree under help"
    );
}

/// The device list's open list is reported inside Preferences, which owns
/// the input: its options, the combo box's `controls` and active
/// descendant, and a screen reader's Click on an option chooses it. With
/// help over Preferences, the options are gone from the tree, and a
/// delayed Click on one chooses nothing (ui-layer.md, section 7, rules 15,
/// 24, and 32).
#[test]
fn the_device_list_opens_for_a_screen_reader_inside_preferences() {
    let (_dir, mut ui, _) = open("list-reader", two_of_each());
    let device = part_id("device");
    let list = UiId::panel("kudelma-ui.select-list");
    act(&mut ui, &device, Action::Expand, None);
    let tree = ui.a11y_tree();
    let combo = tree.node_by_id(&device);
    assert_eq!(combo.expanded(), Some(true));
    let controls: Vec<UiId> = combo.controls().into_iter().cloned().collect();
    assert!(
        controls.iter().any(|id| *id == list || id.is_under(&list)),
        "the combo box controls its list: {controls:?}"
    );
    let active = combo.active_descendant().cloned().expect("a highlighted option");
    assert!(active.is_under(&list), "{active}");
    let options: Vec<(UiId, String)> = tree
        .parts_under(&list)
        .into_iter()
        .filter_map(|id| {
            let node = tree.node_by_id(&id);
            (node.role() == KitRole::ListBoxOption).then(|| (id.clone(), node.name().unwrap_or("").to_string()))
        })
        .collect();
    let (fake_b, _) = options
        .iter()
        .find(|(_, name)| name == "Fake B")
        .cloned()
        .unwrap_or_else(|| panic!("the options are read: {options:?}"));
    ui.a11y_action(&fake_b, Action::Click);
    assert_eq!(ui.app().rig.output.playing.as_ref().unwrap().device, "Fake B");
    assert_eq!(ui.a11y_tree().node_by_id(&device).expanded(), Some(false));

    act(&mut ui, &device, Action::Expand, None);
    let tree = ui.a11y_tree();
    let fake_a = tree
        .parts_under(&list)
        .into_iter()
        .find(|id| tree.node_by_id(id).name() == Some("Fake A"))
        .expect("Fake A is an option");
    let fake_a = tree.node_by_id(&fake_a).node_id();
    tap(&mut ui, Key::F1, Modifiers::NONE);
    assert!(ui.app().overlays.help.is_some(), "F1 opened help");
    assert!(!ui.a11y_tree().has_part_under(&list), "no option under help");
    let _ = ui.accessibility_turn(kudelma_ui::AccessEvent::Action(accesskit::ActionRequest {
        action: Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: fake_a,
        data: None,
    }));
    let _ = ui.redraw();
    assert_eq!(
        ui.app().rig.output.playing.as_ref().unwrap().device,
        "Fake B",
        "a delayed Click under help chooses nothing"
    );
}
