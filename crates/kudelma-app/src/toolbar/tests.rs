use super::*;
use kudelma_modules::filter;
use kudelma_ui_core::UiId;

/// Every button has a name of its own, a UI ID that is `toolbar` and that
/// name, and a message for its press. A name the toolbar does not have
/// sends nothing.
#[test]
fn every_button_has_an_id_and_a_message() {
    let app = crate::tests::app();
    let model = app.toolbar_model();
    let mut names = std::collections::BTreeSet::new();
    for button in &model.buttons {
        assert!(names.insert(button.name), "{} is there twice", button.name);
        let id: UiId = button.id.parse().unwrap();
        assert_eq!(id, UiId::panel("toolbar").with(button.name));
        assert_eq!(id.to_string(), button.id, "the text reads back");
        assert!(message(button.name).is_some(), "{}", button.name);
        assert!(!button.label.is_empty());
    }
    for name in [
        "file",
        "view",
        "undo",
        "redo",
        "add_module",
        "midi_learn",
        "hold",
        "panic",
    ] {
        assert!(names.contains(name), "{name}");
        let place = model
            .buttons
            .iter()
            .find(|button| button.name == name)
            .map(|button| button.place);
        assert_eq!(place, Some(Place::Bar), "{name} is on the bar");
    }
    for name in ["new", "open", "recent", "browse", "save", "save_as", "preferences"] {
        let place = model
            .buttons
            .iter()
            .find(|button| button.name == name)
            .map(|button| button.place);
        assert_eq!(place, Some(Place::File), "{name} is in the File menu");
    }
    for name in ["panel", "map_auto", "map_always", "map_hidden"] {
        let place = model
            .buttons
            .iter()
            .find(|button| button.name == name)
            .map(|button| button.place);
        assert_eq!(place, Some(Place::View), "{name} is in the View menu");
    }
    // At the top level there is no sub-patch to save to the library.
    assert!(!names.contains("save_to_library"));
    assert!(message("save_to_library").is_some());
    assert!(message("nonsense").is_none());
}

/// A button that cannot be pressed says why in its hover text, and a mode
/// button says whether its mode is on.
#[test]
fn a_disabled_button_says_why() {
    let mut app = crate::tests::app();
    let button = |app: &crate::App, name: &str| {
        app.toolbar_model()
            .buttons
            .into_iter()
            .find(|button| button.name == name)
            .unwrap()
    };
    let undo = button(&app, "undo");
    assert!(!undo.enabled);
    assert_eq!(undo.hover.as_deref(), Some("Nothing to undo"));
    assert_eq!(button(&app, "redo").hover.as_deref(), Some("Nothing to redo"));
    let hold = button(&app, "hold");
    assert_eq!(hold.enabled, hold.hover.is_none(), "disabled exactly when it says why");
    let recent = button(&app, "recent");
    assert_eq!(recent.enabled, !app.rig.recent.files().is_empty());
    assert!(recent.hover.is_some());

    assert_eq!(button(&app, "midi_learn").on, Some(false));
    let _ = app.send(Message::Learn(learn::Message::Toggle));
    assert_eq!(button(&app, "midi_learn").on, Some(true));
    assert_eq!(button(&app, "new").on, None);

    // One edit: a knob turned and let go.
    let module = app.session.controller.add_module(&filter::SVF).unwrap().0;
    app.commit();
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::SetControl {
        module,
        // The Cutoff knob: the face is widget 0.
        widget: 1,
        position: 0.25,
        part: kudelma_canvas::ControlPart::Main,
    }));
    let _ = app.send(Message::SliderReleased);
    // Named by the step it would undo, as an icon button is named by what
    // it does, with the key in its hover text.
    let undo = button(&app, "undo");
    assert!(undo.enabled);
    assert!(
        undo.label.starts_with("Undo ") && !undo.label.contains(':'),
        "{}",
        undo.label
    );
    assert!(undo.hover.is_some_and(|hover| hover.starts_with(&undo.label)));
}

/// The snapshot carries the toolbar, with the fields a script reads and
/// without the ones only the window needs.
#[test]
fn the_snapshot_has_the_toolbar() {
    let app = crate::tests::app();
    let json = serde_json::to_value(app.ui_snapshot()).unwrap();
    let buttons = json["toolbar"]["buttons"].as_array().unwrap();
    assert_eq!(buttons.len(), app.toolbar_model().buttons.len());
    assert_eq!(buttons[0]["name"], "file");
    assert_eq!(buttons[0]["label"], "File");
    assert_eq!(buttons[0]["place"], "bar");
    assert_eq!(buttons[0]["enabled"], true);
    let new = buttons.iter().find(|button| button["name"] == "new").expect("New");
    assert_eq!(new["place"], "file", "a menu's command says which menu");
    assert!(buttons[0].get("id").is_none());
    assert!(buttons[0].get("group").is_none());
    assert!(buttons[0].get("hover").is_none(), "left out when there is none");
}

/// The toolbar's nodes as text: the toolbar's role, name, and
/// orientation, then one line per node under `toolbar`, with its role,
/// name, description, whether it says it is on, whether it is
/// turned off, and whether it offers Click. Bounds and the Focus action
/// are left out: bounds move when the toolbar changes toolkit, and Focus
/// is new in row 2 (ui-layer.md, section 7, rule 22).
fn toolbar_nodes(ui: &mut crate::ui_test::Ui) -> String {
    let tree = ui.a11y_tree();
    let toolbar = tree.node_by_id(&UiId::panel("toolbar"));
    let mut lines = vec![format!(
        "{:?} {:?} orientation={:?}",
        toolbar.role(),
        toolbar.name(),
        toolbar.orientation()
    )];
    for node in toolbar.children() {
        lines.push(format!(
            "  {:?} {:?} description={:?} toggled={:?} disabled={} click={}",
            node.role(),
            node.name(),
            // The shortcut key is Cmd on a Mac and Ctrl elsewhere: written
            // one way, so the snapshot holds on every platform.
            node.description().map(|text| text.replace("Ctrl+", "Cmd+")),
            node.toggled(),
            node.is_disabled(),
            node.offers(accesskit::Action::Click),
        ));
    }
    lines.join("\n")
}

/// The toolbar's nodes at the top level and inside a sub-patch match the
/// recorded snapshot: every name, description, state, and action. The
/// toolbar's role is Toolbar, and it is horizontal (the WAI-ARIA toolbar
/// pattern; Brylie's decision, 2026-11-19). The Map toggle (#849) is in
/// the snapshot too.
/// `KUDELMA_UPDATE_REFERENCES=1` writes the snapshot.
#[test]
fn the_toolbar_nodes_match_the_snapshot() {
    let mut top = crate::ui_test::Ui::open("subtractive.ron");
    let mut inside = crate::ui_test::Ui::open("nested-subtractive.ron");
    inside.send(crate::Message::OpenLevel(kudelma_patch::ModulePath::top(2)));
    let got = format!(
        "top level\n{}\n\ninside a sub-patch\n{}\n",
        toolbar_nodes(&mut top),
        toolbar_nodes(&mut inside)
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/toolbar/nodes.txt");
    if std::env::var_os("KUDELMA_UPDATE_REFERENCES").is_some() {
        std::fs::write(&path, &got).expect("the snapshot is written");
    }
    // Read with Unix line endings: a checkout on Windows may write the file
    // with CRLF, and the snapshot is the same either way.
    let want = std::fs::read_to_string(&path)
        .expect("the snapshot exists: run with KUDELMA_UPDATE_REFERENCES=1")
        .replace("\r\n", "\n");
    assert_eq!(got, want);
}

/// The toolbar is a named, horizontal toolbar of the patch name's label
/// and its buttons, the window's first child. Each
/// button has its label, its hover text as the description, Click while
/// it works, and Focus too, since the toolbar is `kudelma-ui`'s (ui-layer.md,
/// section 7, rule 22, from row 2). A mode button says whether its mode is
/// on. Each node's bounds are where the runtime's layout put the button.
#[test]
fn the_toolbar_is_a_group_of_focusable_buttons() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let tree = ui.a11y_tree();
    let toolbar = tree.node_by_id(&toolbar_id());
    assert_eq!(toolbar.role(), accesskit::Role::Toolbar);
    assert_eq!(toolbar.orientation(), Some(accesskit::Orientation::Horizontal));
    assert_eq!(toolbar.name(), Some("Toolbar"));
    assert_eq!(
        tree.root().children().first().and_then(|first| first.ui_id()),
        Some(&toolbar_id()),
        "the window's first child"
    );
    let model = ui.app().toolbar_model();
    // The patch name's label, then the bar's buttons. The menus' commands
    // are their menus' items, not the bar's.
    let bar: Vec<_> = model.placed(Place::Bar).collect();
    assert_eq!(toolbar.children().len(), bar.len() + 1);
    let title = tree.node_by_id(&toolbar_id().with("title"));
    let name = ui.app().patch_name();
    // A label says its words as its value (ui-layer.md, section 7).
    assert!(
        title.value().is_some_and(|shown| shown.ends_with(&name)),
        "the whole name"
    );
    let scale = f64::from(ui.runtime().window().scale);
    for button in bar {
        let id = toolbar_id().with(button.name);
        let found = tree.node_by_id(&id);
        assert_eq!(found.role(), accesskit::Role::Button, "{}", button.name);
        assert_eq!(found.name(), Some(button.label.as_str()));
        // File and View open menus (the WAI-ARIA menu button pattern).
        let opens = matches!(button.name, "file" | "view");
        assert_eq!(found.opens_menu(), opens, "{}", button.name);
        assert_eq!(found.description(), button.hover.as_deref());
        assert_eq!(
            found.offers(accesskit::Action::Click),
            button.enabled,
            "{}",
            button.name
        );
        assert_eq!(
            found.offers(accesskit::Action::Focus),
            button.enabled,
            "{}",
            button.name
        );
        assert_eq!(found.is_disabled(), !button.enabled, "{}", button.name);
        assert_eq!(found.toggled().is_some(), button.on.is_some(), "{}", button.name);
        let laid = ui.runtime().bounds(&id).expect("laid out");
        let bounds = found.bounds().expect("bounds");
        assert!((bounds.x0 - f64::from(laid.x) * scale).abs() < 1e-3, "{}", button.name);
        assert!((bounds.y0 - f64::from(laid.y) * scale).abs() < 1e-3, "{}", button.name);
    }
}

/// After an edit, the toolbar's Undo turns on and names the step, and the
/// tree the screen reader is sent says so: the toolbar's panel is built
/// again when its model changes.
#[test]
fn undo_follows_an_edit_in_the_tree() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let undo = toolbar_id().with("undo");
    assert!(ui.a11y_tree().node_by_id(&undo).is_disabled());
    let (module, widget) = ui
        .app()
        .ui_snapshot()
        .tiles
        .iter()
        .find_map(|tile| {
            let at = tile
                .widgets
                .iter()
                .position(|w| w.label.eq_ignore_ascii_case("cutoff"))?;
            Some((tile.id, at))
        })
        .expect("the patch has a cutoff knob");
    let _ = ui.deliver(crate::Message::Canvas(kudelma_canvas::CanvasEvent::SetControl {
        module,
        widget,
        position: 0.25,
        part: kudelma_canvas::ControlPart::Main,
    }));
    let _ = ui.deliver(crate::Message::SliderReleased);
    ui.redraw();
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&undo);
    assert!(!node.is_disabled(), "Undo works now");
    assert!(node.offers(accesskit::Action::Click));
    let model = ui.app().toolbar_model();
    let hover = model
        .buttons
        .iter()
        .find(|button| button.name == "undo")
        .and_then(|button| button.hover.as_deref());
    assert_eq!(node.description(), hover, "it names the step");
}

/// One primary button on the bar, Add module, whatever is on. A mode that
/// is on, such as MIDI learn, is lit and pressed in, not primary. Panic is
/// danger (visual-system.md, rules 2 and 3).
#[test]
fn the_toolbar_has_one_primary_and_lights_a_mode_that_is_on() {
    use crate::style::Role;
    let mut app = crate::tests::app();
    for learning in [false, true] {
        if learning {
            let _ = app.send(crate::Message::Learn(crate::learn::Message::Toggle));
        }
        let model = app.toolbar_model();
        let primaries: Vec<&str> = model
            .buttons
            .iter()
            .filter(|button| role_of(button) == Role::Primary)
            .map(|button| button.name)
            .collect();
        assert_eq!(primaries, ["add_module"], "learning: {learning}");
        let learn = model.buttons.iter().find(|button| button.name == "midi_learn").unwrap();
        let lit = if learning { Role::Lit } else { Role::Secondary };
        assert_eq!(role_of(learn), lit, "a mode that is on is lit, not primary");
        let panic = model.buttons.iter().find(|button| button.name == "panic").unwrap();
        assert_eq!(role_of(panic), Role::Danger);
    }
}

/// The root panel's slots above the canvas take the tokens' height, at the
/// top level and inside a sub-patch, and the canvas starts where the
/// toolbar and the breadcrumb end.
#[test]
fn the_canvas_starts_below_the_toolbar_and_the_breadcrumb() {
    let mut top = crate::ui_test::Ui::open("nested-subtractive.ron");
    for inside in [false, true] {
        if inside {
            top.send(crate::Message::OpenLevel(kudelma_patch::ModulePath::top(2)));
        }
        top.lay_out_panels();
        let toolbar = top.runtime().bounds(&toolbar_id()).expect("laid out");
        let mut bottom = toolbar.y + toolbar.height;
        if inside {
            let crumbs = top
                .runtime()
                .bounds(&crate::breadcrumb::breadcrumb_id())
                .expect("inside, the breadcrumb shows");
            assert_eq!(crumbs.y, bottom, "under the toolbar");
            bottom = crumbs.y + crumbs.height;
        }
        let top_height = crate::style::TOOLBAR_HEIGHT + if inside { crate::style::BREADCRUMB_HEIGHT } else { 0.0 };
        assert_eq!(bottom, top_height, "inside: {inside}");
        let canvas = top.canvas();
        assert_eq!(canvas.bounds.y, bottom, "the canvas starts there, inside: {inside}");
    }
}

/// The cutoff knob's module and widget in `ui`'s patch.
fn cutoff_knob(ui: &crate::ui_test::Ui) -> (u32, usize) {
    ui.app()
        .ui_snapshot()
        .tiles
        .iter()
        .find_map(|tile| {
            let at = tile
                .widgets
                .iter()
                .position(|w| w.label.eq_ignore_ascii_case("cutoff"))?;
            Some((tile.id, at))
        })
        .expect("the patch has a cutoff knob")
}

/// Turns the cutoff knob to `position`, one undo step.
fn turn(ui: &mut crate::ui_test::Ui, position: f32) {
    let (module, widget) = cutoff_knob(ui);
    let _ = ui.deliver(crate::Message::Canvas(kudelma_canvas::CanvasEvent::SetControl {
        module,
        widget,
        position,
        part: kudelma_canvas::ControlPart::Main,
    }));
    let _ = ui.deliver(crate::Message::SliderReleased);
    ui.redraw();
}

/// The cutoff knob's position.
fn position(ui: &crate::ui_test::Ui) -> f32 {
    let (module, widget) = cutoff_knob(ui);
    let tile = ui
        .app()
        .ui_snapshot()
        .tiles
        .into_iter()
        .find(|t| t.id == module)
        .unwrap();
    tile.widgets[widget].position
}

/// Space on a focused toolbar button clicks it when the key comes up, once,
/// and goes no further: Run, which Space flips on the canvas, stays.
#[test]
fn space_on_a_toolbar_button_clicks_it_and_leaves_run() {
    use kudelma_ui_core::Key;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let learn = toolbar_id().with("midi_learn");
    ui.a11y_action(&learn, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&learn));
    let running = ui.app().session.controller.transport().running;
    let mut heard = ui.step(&[crate::ui_test::key_pressed(Key::Space, false)]);
    heard.extend(ui.step(&[crate::ui_test::key_released(Key::Space, Default::default())]));
    ui.redraw();
    assert!(ui.app().session.learn.is_on(), "the click turned learning on");
    assert_eq!(ui.app().session.controller.transport().running, running, "Run stays");
    assert!(
        !heard
            .iter()
            .any(|m| matches!(m, crate::Message::Canvas(kudelma_canvas::CanvasEvent::ToggleRun))),
        "the canvas never heard Space: {heard:?}"
    );
}

/// With Undo focused, the Undo shortcut undoes one step and does not also
/// click the button; Enter on it clicks it, which undoes one more step,
/// and runs no shortcut. Each is one step.
#[test]
fn undo_by_shortcut_and_by_enter_is_one_step_each() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let original = position(&ui);
    turn(&mut ui, 0.25);
    turn(&mut ui, 0.5);
    let undo = toolbar_id().with("undo");
    ui.a11y_action(&undo, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&undo));
    ui.tap(Key::Character('z'), Modifiers::platform_shortcut());
    ui.redraw();
    assert!((position(&ui) - 0.25).abs() < 1e-6, "the shortcut undid one step");
    assert_eq!(
        ui.runtime().focused(),
        Some(&undo),
        "Undo still works, so it keeps the focus"
    );
    ui.tap(Key::Enter, Modifiers::NONE);
    ui.redraw();
    assert!((position(&ui) - original).abs() < 1e-6, "Enter undid one more");
}

/// The app's shortcuts still reach the app while a toolbar button has
/// focus: Cmd+comma (Ctrl+comma elsewhere) opens Preferences (ui-layer.md,
/// section 6, rule 6: the focused element, then the app's shortcuts).
#[test]
fn shortcuts_work_while_a_toolbar_button_has_focus() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.a11y_action(&toolbar_id().with("file"), accesskit::Action::Focus);
    assert!(ui.app().preferences_model().is_none());
    ui.tap(Key::Character(','), Modifiers::platform_shortcut());
    ui.redraw();
    assert!(ui.app().preferences_model().is_some(), "Preferences opened");
}

/// A click on a toolbar button takes no keyboard focus (ui-layer.md,
/// section 6, rule 3; Brylie's decision, 2026-11-19). When one of our
/// stops has the focus, it keeps it: View, focused, stays focused while a
/// click turns MIDI learn on.
#[test]
fn a_click_leaves_our_focus_where_it_was() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let view = toolbar_id().with("view");
    ui.a11y_action(&view, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&view));
    ui.click_text("MIDI learn");
    ui.redraw();
    assert!(ui.app().session.learn.is_on(), "the click landed");
    assert_eq!(ui.runtime().focused(), Some(&view), "the focus stayed");
}

/// When the canvas has the keys, a click on a toolbar button takes them
/// from the focused knob, and moves no focus of ours: the next arrow goes back to the canvas and
/// moves the selected tile.
#[test]
fn a_click_takes_the_keys_from_a_knob_back_to_the_canvas() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let (module, _) = cutoff_knob(&ui);
    let knob: UiId = format!("canvas/{module}/param/cutoff").parse().unwrap();
    ui.a11y_action(&knob, accesskit::Action::Focus);
    ui.redraw();
    assert!(ui.app().a11y.focus().is_some(), "the knob has the keys");
    // Panic: it changes nothing the arrows depend on, as learn mode would.
    let heard = ui.click_text("Panic");
    ui.redraw();
    assert!(
        heard.iter().any(|m| matches!(m, crate::Message::Panic)),
        "the click landed"
    );
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::canvas::canvas_id()),
        "the button took no focus: the canvas keeps it"
    );
    assert_eq!(ui.app().a11y.focus(), None, "the knob let go");
    let place = ui.app().session.positions[&module];
    ui.tap(Key::Right, Modifiers::NONE);
    ui.redraw();
    assert_ne!(ui.app().session.positions[&module], place, "the arrow moved the tile");
}

/// A focused button that turns off hands the focus to its panel's first
/// stop (rule 4's fallback, Brylie's decision of 2026-11-16): Undo,
/// focused from the keyboard, undoes the last step on Enter, turns off,
/// and the focus moves to File.
#[test]
fn a_focused_undo_that_turns_off_hands_the_focus_to_file() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    turn(&mut ui, 0.25);
    let undo = toolbar_id().with("undo");
    ui.a11y_action(&undo, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&undo));
    ui.tap(Key::Enter, Modifiers::NONE);
    ui.redraw();
    let model = ui.app().toolbar_model();
    assert!(
        !model.buttons.iter().find(|b| b.name == "undo").unwrap().enabled,
        "Undo turned off"
    );
    assert_eq!(
        ui.runtime().focused(),
        Some(&toolbar_id().with("file")),
        "the focus fell back"
    );
}

/// The toolbar is one Tab stop (the WAI-ARIA toolbar pattern; Brylie's
/// decision, 2026-11-19): at the top level, Tab from any of its buttons
/// goes into the canvas and Shift+Tab to the bar's last stop, and Tab
/// back in lands on the button last focused, as Ctrl+Tab does. The Tab
/// into the canvas lands on a tile, as Tab from nothing does, with no
/// press lost between the two.
#[test]
fn the_toolbar_is_one_tab_stop() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
    ui.redraw();
    let stops = ui.app().toolbar_stops();
    let bar_last = ui.app().bar_stops().last().cloned().expect("the bar's ×");
    ui.a11y_action(&stops[2], accesskit::Action::Focus);
    assert_eq!(ui.app().top_stops()[0], stops[2], "the toolbar remembers its button");
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), Some(&bar_last), "back out of the toolbar");
    ui.tap(Key::Tab, Modifiers::NONE);
    assert_eq!(ui.runtime().focused(), Some(&stops[2]), "in on the button last focused");
    ui.tap(Key::Tab, Modifiers::NONE);
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::canvas::canvas_id()),
        "out of the toolbar, into the canvas, in the same press"
    );
    assert!(
        !ui.app().session.selection.is_empty(),
        "the canvas took it as Tab from nothing"
    );
}

/// The focus ring sits on the panel's colour, never on a neighbour (ui-layer.md,
/// section 6, rule 3): its contrast is measured against the panel, which
/// holds only while the ring, `offset` plus `width` outside its element,
/// reaches no other filled button and no text outside its own element (a
/// "›", a label, the status line). Every stop of the runtime's is tried at
/// the top level, one level into a sub-patch, and two levels in, where the
/// breadcrumb has three entries, each with the status line's × showing.
/// The toolbar's roles are the filled ones; the breadcrumb's entries and
/// the × are plain.
#[test]
fn no_focus_ring_reaches_a_neighbour() {
    use kudelma_patch::ModulePath;
    let ring = crate::style::focus_ring();
    let reach = ring.offset + ring.width;
    // Each level with the number of breadcrumb entries it shows.
    let levels = [
        (None, 0),
        (Some(ModulePath::top(2)), 2),
        (Some(ModulePath::top(2).child(5)), 3),
    ];
    for (level, entries) in levels {
        let patch = if level.is_some() {
            "nested-subtractive.ron"
        } else {
            "subtractive.ron"
        };
        let mut ui = crate::ui_test::Ui::open(patch);
        if let Some(level) = level.clone() {
            ui.send(crate::Message::OpenLevel(level));
        }
        ui.app_mut().alerts.error(crate::alerts::Cause::File, "save failed");
        ui.redraw();
        let filled: Vec<(kudelma_ui_core::UiId, kudelma_ui_core::Rect)> = ui
            .app()
            .toolbar_model()
            .buttons
            .iter()
            .filter_map(|button| {
                let id = toolbar_id().with(button.name);
                ui.runtime().bounds(&id).map(|at| (id, at))
            })
            .collect();
        assert!(!filled.is_empty(), "the toolbar is laid out");
        let texts = ui.shown_texts(kudelma_ui::Layer::Panels);
        assert!(
            texts.iter().any(|(text, _)| text.contains("save failed")),
            "the status line"
        );
        let stops = ui.app().our_stops();
        let crumbs = ui.app().breadcrumb_stops();
        assert_eq!(crumbs.len(), entries, "an entry per level");
        let separators = texts.iter().filter(|(text, _)| text == "›").count();
        assert_eq!(separators, entries.saturating_sub(1), "a separator between each");
        for stop in stops {
            let at = ui.runtime().bounds(&stop).expect("a stop is laid out");
            let ringed = kudelma_ui_core::Rect::new(
                kudelma_ui_core::Point::new(at.x - reach, at.y - reach),
                kudelma_ui_core::Size::new(at.width + 2.0 * reach, at.height + 2.0 * reach),
            );
            for (other, fill) in &filled {
                if *other != stop {
                    assert!(
                        !ringed.intersects(*fill),
                        "{stop}'s ring reaches {other}'s fill: {ringed:?} over {fill:?}"
                    );
                }
            }
            let inside = |b: &kudelma_ui_core::Rect| {
                b.x >= at.x && b.y >= at.y && b.x + b.width <= at.x + at.width && b.y + b.height <= at.y + at.height
            };
            for (text, at_text) in &texts {
                if !inside(at_text) {
                    assert!(
                        !ringed.intersects(*at_text),
                        "{stop}'s ring reaches the text {text:?}: {ringed:?} over {at_text:?}"
                    );
                }
            }
        }
    }
}

/// Moving the pointer over the toolbar's buttons rebuilds no panel: a
/// button's hover look is widget state the runtime keeps, not part of
/// the toolbar's model (ui-layer.md, section 2).
#[test]
fn hovering_the_toolbar_rebuilds_no_panel() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.redraw();
    let before = ui.runtime().counts();
    for name in ["file", "undo", "panic"] {
        let at = ui
            .runtime()
            .bounds(&toolbar_id().with(name))
            .unwrap_or_else(|| panic!("the toolbar shows `{name}`"))
            .center();
        ui.move_to(at);
        assert_eq!(
            ui.runtime().hovered(),
            Some(&toolbar_id().with(name)),
            "the pointer is on it"
        );
    }
    ui.redraw();
    let after = ui.runtime().counts();
    assert!(after.turns > before.turns, "the moves reached the runtime");
    assert_eq!(after.panels_changed, before.panels_changed, "hover built no panel");
}

/// The UI IDs and bounds of the parts a player operates under `panel`:
/// buttons, check boxes, sliders, fields, selects, and options,
/// as the accessibility tree names them and the runtime lays them out.
fn operated_parts(ui: &mut crate::ui_test::Ui, panel: &UiId) -> Vec<(UiId, kudelma_ui_core::Rect)> {
    use accesskit::Role;
    let tree = ui.a11y_tree();
    let mut parts: Vec<_> = tree
        .parts_under(panel)
        .into_iter()
        .filter(|id| {
            matches!(
                tree.node_by_id(id).role(),
                Role::Button
                    | Role::CheckBox
                    | Role::Slider
                    | Role::TextInput
                    | Role::ComboBox
                    | Role::ListBoxOption
                    | Role::TreeItem
            )
        })
        .filter_map(|id| ui.runtime().bounds(&id).map(|at| (id, at)))
        .collect();
    parts.sort_by_key(|part| part.0.to_string());
    parts
}

/// No part's focus ring, its offset and its width outside the part,
/// reaches the bounds of another part beside it. Parts that hold one
/// another, such as a row and its button, are not neighbours.
fn rings_reach_no_neighbour(parts: &[(UiId, kudelma_ui_core::Rect)], what: &str) {
    let ring = crate::style::focus_ring();
    let reach = ring.offset + ring.width;
    let holds = |a: &kudelma_ui_core::Rect, b: &kudelma_ui_core::Rect| {
        a.x <= b.x && a.y <= b.y && a.x + a.width >= b.x + b.width && a.y + a.height >= b.y + b.height
    };
    for (id, at) in parts {
        let ringed = at.expand(reach);
        for (other, there) in parts {
            if other == id || holds(at, there) || holds(there, at) {
                continue;
            }
            // A part just touching the ring's outer edge is not reached.
            let overlap_x = ringed.x + ringed.width - there.x > 0.01 && there.x + there.width - ringed.x > 0.01;
            let overlap_y = ringed.y + ringed.height - there.y > 0.01 && there.y + there.height - ringed.y > 0.01;
            assert!(
                !(overlap_x && overlap_y),
                "{what}: {id}'s ring reaches {other}: {ringed:?} over {there:?}"
            );
        }
    }
}

/// Every focus ring in the right column is clear of its neighbours, as the
/// toolbar's are (`no_focus_ring_reaches_a_neighbour`): the inspector's
/// parts, within a row and between rows, with Envelope's Mode as a
/// select and the Multimode Filter's rows each a value field over a slider; the
/// matrix's own parts, its new assignment form, and each card's source,
/// polarity, target, depth, and remove; and the outline's rows and jump
/// options (visual-system.md, Selection and focus; #948, review item 2).
#[test]
fn no_focus_ring_reaches_a_neighbour_in_the_right_column() {
    // The inspector: Envelope's select, then the Multimode Filter's fields and sliders.
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    for module in [5, 4] {
        ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![
            module,
        ])));
        ui.redraw();
        let parts = operated_parts(&mut ui, &UiId::panel("inspector"));
        assert!(
            parts.iter().any(|(id, _)| id.to_string().ends_with("/value")),
            "the value fields: {parts:?}"
        );
        rings_reach_no_neighbour(&parts, "inspector");
    }

    // The matrix with its cards and its new assignment form.
    let mut ui = crate::ui_test::Ui::open("modulation.ron");
    ui.send(crate::Message::Matrix(crate::matrix::Event::Tab(
        crate::matrix::Tab::Matrix,
    )));
    ui.send(crate::Message::Matrix(crate::matrix::Event::AddOpen));
    ui.redraw();
    let parts = operated_parts(&mut ui, &UiId::panel("matrix"));
    assert!(
        parts.iter().any(|(id, _)| id.to_string().ends_with("/create")),
        "the form's buttons: {parts:?}"
    );
    assert!(
        parts
            .iter()
            .any(|(id, _)| id.to_string().starts_with("matrix/assignment/")),
        "the cards' parts: {parts:?}"
    );
    rings_reach_no_neighbour(&parts, "matrix");

    // The outline's rows.
    ui.send(crate::Message::Matrix(crate::matrix::Event::Tab(
        crate::matrix::Tab::Outline,
    )));
    ui.redraw();
    let parts = operated_parts(&mut ui, &crate::outline::tree_id());
    assert!(parts.len() > 2, "the outline's rows: {parts:?}");
    rings_reach_no_neighbour(&parts, "outline");
}

/// The nested patch copied under a 200-character file name, so the
/// toolbar's title is as long as a name gets, opened at the top level.
fn long_named() -> (kudelma_test::TempDir, crate::ui_test::Ui) {
    let dir = kudelma_test::TempDir::new("toolbar-min");
    let path = dir.join(format!("{}.ron", "a".repeat(200)));
    std::fs::copy(crate::ui_test::example_path("nested-subtractive.ron"), &path).expect("a copy");
    let ui = crate::ui_test::Ui::open(path.to_str().expect("a path"));
    (dir, ui)
}

/// At the window's minimum size the whole toolbar shows in one row,
/// Panic included and Add module in the middle, at the top level and inside
/// a sub-patch, where Save to library joins the File menu, with a
/// 200-character patch name: the name gives way, cut to its least room, and
/// keeps all of itself in its hover text and its accessible name
/// (visual-system.md, Toolbar).
#[test]
fn the_whole_toolbar_fits_at_the_windows_minimum_size() {
    let (_dir, mut ui) = long_named();
    let min = kudelma_ui::App::window(ui.app()).min_size.expect("a minimum size");
    assert!(min.width >= crate::style::WINDOW_MIN.width, "never under the floor");
    for inside in [false, true] {
        if inside {
            ui.send(crate::Message::OpenLevel(kudelma_patch::ModulePath::top(2)));
        }
        ui.resize(min.width, min.height);
        ui.redraw();
        let buttons = ui.app().toolbar_model().buttons;
        assert!(buttons.iter().any(|b| b.name == "panic"));
        assert_eq!(
            buttons.iter().any(|b| b.name == "save_to_library"),
            inside,
            "Save to library inside a sub-patch only"
        );
        for button in buttons.iter().filter(|button| button.place == Place::Bar) {
            let at = ui
                .runtime()
                .bounds(&toolbar_id().with(button.name))
                .unwrap_or_else(|| panic!("{} is laid out", button.name));
            assert!(
                at.x >= 0.0 && at.x + at.width <= min.width && at.y + at.height <= min.height,
                "{} inside the window at {min:?}: {at:?}",
                button.name
            );
        }
        // Add module stays in the middle of the window, however wide the
        // two sides are (visual-system.md, Toolbar).
        let add = ui
            .runtime()
            .bounds(&toolbar_id().with("add_module"))
            .expect("Add module");
        let middle = add.x + add.width / 2.0;
        assert!(
            (middle - min.width / 2.0).abs() <= 1.0,
            "Add module in the middle: {middle} in {}",
            min.width
        );
        let title = ui.runtime().bounds(&toolbar_id().with("title")).expect("the title");
        assert!(title.width >= crate::style::TITLE_MIN, "the name keeps its least room");
        let shown = ui
            .painted_texts(kudelma_ui::Layer::Panels)
            .into_iter()
            .find(|(text, _)| text.starts_with("aaaa"))
            .expect("the name is painted");
        assert!(shown.1.width > title.width, "and is cut: {:?} in {title:?}", shown.1);
        let seen = ui
            .shown_texts(kudelma_ui::Layer::Panels)
            .into_iter()
            .find(|(text, _)| text.starts_with("aaaa"))
            .expect("the name shows");
        assert!(
            seen.1.x + seen.1.width <= title.x + title.width,
            "the part that shows: {:?} in {title:?}",
            seen.1
        );
        let tree = ui.a11y_tree();
        // A label says its words as its value (ui-layer.md, section 7).
        let words = tree
            .node_by_id(&toolbar_id().with("title"))
            .value()
            .unwrap_or_default()
            .to_string();
        assert!(
            words.contains(&"a".repeat(200)),
            "what a screen reader hears keeps all of it"
        );
    }
    assert!(ui.app().title().contains(&"a".repeat(200)), "and the window's title");
}

/// The window cannot be made smaller than its minimum: the app gives the
/// window the toolbar's measured width, never under the token floor, and
/// the floor's height, as its least, and the window keeps to it.
#[test]
fn the_window_has_its_minimum_size() {
    let ui = crate::ui_test::Ui::open("subtractive.ron");
    let spec = kudelma_ui::App::window(ui.app());
    let min = spec.min_size.expect("a minimum size");
    let floor = crate::style::WINDOW_MIN;
    assert_eq!(min.height, floor.height);
    assert!(min.width >= floor.width, "the measured width, never under the floor");
    let bars = crate::style::TOOLBAR_HEIGHT + crate::style::BREADCRUMB_HEIGHT + crate::style::STATS_BAR_HEIGHT;
    assert!(min.height > bars, "room for the bars and some canvas");
}

/// View's map items are one group, which its node and a quiet heading name
/// "Map": the heading has no node, so a screen reader says the name once,
/// and the three radios sit inside the group (visual-system.md, Menus).
#[test]
fn the_map_items_are_a_named_group() {
    use accesskit::Role;
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let view = toolbar_id().with(BarMenu::View.name());
    let _ = ui.click_at(&view);
    let _ = ui.redraw();
    let group_id = menu::menu_id(BarMenu::View).with(menu::MAP_GROUP);
    let tree = ui.a11y_tree();
    let group = tree.node_by_id(&group_id);
    assert_eq!((group.role(), group.name()), (Role::Group, Some("Map")));
    let radios: Vec<_> = group
        .children()
        .into_iter()
        .map(|node| (node.role(), node.name().map(str::to_string)))
        .collect();
    let radio = |name: &str| (Role::MenuItemRadio, Some(name.to_string()));
    assert_eq!(
        radios,
        [radio("Map when needed"), radio("Map always"), radio("No map")],
        "the radios, and no node for the heading"
    );
    assert_eq!(
        menu::item_id(BarMenu::View, "map_always"),
        group_id.with("always"),
        "each radio's ID is under the group's"
    );
}

/// A toolbar menu opened by Enter starts on its first item; opened by a
/// click, it starts on none, also when the button it opens from still has
/// the focus from the keys: the latest press decides, not the focus
/// (WAI-ARIA APG, Menu Button).
#[test]
fn a_menu_opened_by_a_click_starts_on_no_item_even_from_a_focused_button() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let file = toolbar_id().with(BarMenu::File.name());
    ui.a11y_action(&file, accesskit::Action::Focus);
    let _ = ui.redraw();
    ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(ui.app().overlays.bar_menu(), Some(BarMenu::File));
    assert_eq!(ui.app().overlays.menu_highlight(), Some(0), "by Enter: the first item");
    ui.tap(Key::Escape, Modifiers::NONE);
    let _ = ui.redraw();
    assert_eq!(ui.app().overlays.bar_menu(), None, "Escape closes it");
    assert_eq!(ui.runtime().focused(), Some(&file), "the focus is back on File");
    let _ = ui.click_at(&file);
    let _ = ui.redraw();
    assert_eq!(ui.app().overlays.bar_menu(), Some(BarMenu::File));
    assert_eq!(ui.app().overlays.menu_highlight(), None, "by a click: no item");
}

/// A menu item's key is quiet, and takes the row's own text colour on the
/// raised highlight, where quiet would fall under 4.5:1 (visual-system.md,
/// Menus).
#[test]
fn a_key_is_quiet_and_bright_on_the_highlight() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.click_at(&toolbar_id().with(BarMenu::File.name()));
    let _ = ui.redraw();
    ui.tap(kudelma_ui_core::Key::Down, kudelma_ui_core::Modifiers::NONE);
    let _ = ui.redraw();
    let colours = ui.painted_text_colours(kudelma_ui::Layer::Overlays);
    let colour = |text: &str| {
        colours
            .iter()
            .find(|(said, _)| said.starts_with(text))
            .map(|(_, colour)| *colour)
            .unwrap_or_else(|| panic!("no {text} in {colours:?}"))
    };
    let mark = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
    let lit = crate::style::Role::Secondary.looks().normal.text;
    assert_eq!(
        Some(colour(&format!("{mark}+N"))),
        lit,
        "New is highlighted: its key is bright"
    );
    assert_eq!(colour(&format!("{mark}+O")), crate::style::QUIET, "Open's key is quiet");
}

/// A menu marks only what is on: the chosen map radio has a dot in the
/// text colour, the radios not chosen and the check boxes that are off
/// draw nothing, and every label starts at one place (visual-system.md,
/// Menus).
#[test]
fn a_menu_marks_only_what_is_on() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.click_at(&toolbar_id().with(BarMenu::View.name()));
    let _ = ui.redraw();
    let quads = ui.painted_quads(kudelma_ui::Layer::Overlays);
    let dot = crate::drawing::panel_style().dot;
    let dots = quads
        .iter()
        .filter(|quad| quad.fill == crate::style::TEXT && quad.rect.width == dot)
        .count();
    assert_eq!(dots, 1, "one dot, on the chosen map radio");
    assert!(
        !quads.iter().any(|quad| quad.border_width > 0.0),
        "no empty ring or box: {quads:?}"
    );
    let texts = ui.painted_texts(kudelma_ui::Layer::Overlays);
    let start = |said: &str| {
        texts
            .iter()
            .find(|(text, _)| text == said)
            .map(|(_, at)| at.x)
            .unwrap_or_else(|| panic!("no {said} in {texts:?}"))
    };
    let x = start("Panel");
    for said in ["Sidebar", "Map when needed", "Map always", "No map"] {
        assert_eq!(start(said), x, "{said} lines up with Panel");
    }
}
