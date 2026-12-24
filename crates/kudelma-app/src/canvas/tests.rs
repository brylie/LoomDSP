//! Tests for the patch canvas as a custom element (`canvas.rs`): its panel
//! and UI ID, and its sync with the app after each update.

use crate::Message;
use crate::ui_test::Ui;
use kudelma_canvas::{CanvasEvent, CanvasInput, WidgetViewKind};
use kudelma_modules::{logic, test_modules};
use kudelma_ui_core::Point;

/// The canvas is one custom element that fills its own panel and takes
/// the panel's UI ID, `canvas`, so its parts keep `canvas/…` UI IDs.
#[test]
fn the_canvas_is_its_own_panel_with_the_panels_ui_id() {
    let mut ui = Ui::open("subtractive.ron");
    ui.lay_out_panels();
    let bounds = ui
        .runtime()
        .bounds(&super::canvas_id())
        .expect("the canvas is laid out");
    assert!(bounds.width > 0.0 && bounds.height > 0.0, "{bounds:?}");
    assert!(
        ui.runtime()
            .custom::<super::CanvasElement>(&super::canvas_id())
            .is_some(),
        "its state is the runtime's, by the panel's UI ID"
    );
}

/// The canvas's messages in `log`.
fn canvas_messages(log: &[Message]) -> Vec<&CanvasEvent> {
    log.iter()
        .filter_map(|message| match message {
            Message::Canvas(event) => Some(event),
            _ => None,
        })
        .collect()
}

/// A named change to the app, for the convergence test.
type Change = (&'static str, fn(&mut Ui));

/// The canvas syncs with the app after each update. From each state below, the sync may send messages, and their
/// updates sync it again; a frame later, with no update between, a sync
/// sends nothing, so the extra ticks end (the convergence the sync relies
/// on). The harness gives up past a cap of turns, so a sync that never
/// ends fails here rather than hanging.
#[test]
fn the_canvas_sync_ends_from_every_state() {
    let mut ui = Ui::open("subtractive.ron");
    let changes: [Change; 5] = [
        ("a new frame key", |ui| ui.app_mut().frame_key += 1),
        ("the browser key", |ui| ui.send(Message::OpenBrowser)),
        ("a focus request", |ui| {
            ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
            ui.app_mut().a11y.request_control(Some((4, 0)));
        }),
        ("a selection change", |ui| {
            ui.send(Message::Canvas(CanvasEvent::Select(vec![3])))
        }),
        ("a pop-up holding input", |ui| {
            ui.send(Message::Preferences(crate::settings::Message::Open))
        }),
    ];
    for (what, change) in changes {
        change(&mut ui);
        let _ = ui.redraw();
        let again = ui.redraw();
        assert!(
            canvas_messages(&again).is_empty(),
            "{what}: a second sync with no update sends nothing: {again:?}"
        );
        ui.send(Message::Preferences(crate::settings::Message::Close));
        let _ = ui.redraw();
    }
}

/// A `test.panel` module added to an open patch and selected, with the
/// index of each named widget, for the focus-loss tests below.
fn panel_module(ui: &mut Ui) -> (u32, impl Fn(&str) -> usize + use<>) {
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&test_modules::PANEL)
        .expect("the test modules are registered in tests")
        .0;
    ui.app_mut().commit();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![id])));
    let _ = ui.redraw();
    let widgets: Vec<_> = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(id))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .to_vec();
    let widget = move |name: &str| {
        widgets
            .iter()
            .position(|w| w.binds(name))
            .unwrap_or_else(|| panic!("no widget bound to {name}"))
    };
    (id, widget)
}

/// Gives the canvas control `widget` of `module` the keys, as Tab would.
fn focus_control(ui: &mut Ui, module: u32, widget: usize) {
    ui.app_mut().a11y.request_control(Some((module, widget)));
    let _ = ui.redraw();
    assert_eq!(
        canvas_input(ui, |input| input.focused_control()),
        Some((module, widget))
    );
}

/// Reads the canvas element's input state.
fn canvas_input<T>(ui: &Ui, read: impl FnOnce(&CanvasInput) -> T) -> T {
    read(
        ui.runtime()
            .custom::<super::CanvasElement>(&super::canvas_id())
            .expect("the canvas element")
            .input(),
    )
}

/// The window losing the keys, as the window's event gives it.
fn lose_the_window(ui: &mut Ui) -> Vec<Message> {
    ui.step(&[crate::ui_test::Input::unfocused()])
}

/// The window losing the keys while Space holds a canvas button releases
/// it: no key-up comes after the window loses focus. The app counts the
/// loss, and the canvas hears it on its next sync, in the same turn. The
/// later key-up releases nothing again.
#[test]
fn losing_the_window_releases_a_held_space() {
    let mut ui = Ui::open("sine.ron");
    let (id, widget) = panel_module(&mut ui);
    let gate = widget("gate");
    focus_control(&mut ui, id, gate);
    let pressed = ui.key_down(kudelma_ui_core::Key::Space, false);
    assert!(
        canvas_messages(&pressed).contains(&&CanvasEvent::ButtonPressed {
            module: id,
            widget: gate
        }),
        "{pressed:?}"
    );
    let lost = lose_the_window(&mut ui);
    assert!(
        canvas_messages(&lost).contains(&&CanvasEvent::ButtonReleased {
            module: id,
            widget: gate
        }),
        "{lost:?}"
    );
    let up = ui.key_up(kudelma_ui_core::Key::Space);
    assert!(
        !canvas_messages(&up)
            .iter()
            .any(|event| matches!(event, CanvasEvent::ButtonReleased { .. })),
        "{up:?}"
    );
}

/// The window losing the keys closes an open select list and ends a typed
/// value field, with no edit from either.
#[test]
fn losing_the_window_closes_a_list_and_ends_a_typed_field() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("sine.ron");
    let (id, widget) = panel_module(&mut ui);
    let steps = ui.app().session.edits.history.len();

    focus_control(&mut ui, id, widget("long"));
    ui.tap(Key::Enter, Modifiers::NONE);
    assert!(canvas_input(&ui, CanvasInput::list_open), "Enter opens the list");
    let _ = lose_the_window(&mut ui);
    assert!(!canvas_input(&ui, CanvasInput::list_open), "the loss closed it");

    focus_control(&mut ui, id, widget("cutoff"));
    ui.step(&[crate::ui_test::key_press(
        Key::Character('5'),
        Modifiers::NONE,
        Some("5"),
        false,
    )]);
    assert!(ui.places().typed.is_some(), "a digit opens the field");
    let _ = lose_the_window(&mut ui);
    assert!(ui.places().typed.is_none(), "the loss ended it");
    assert_eq!(ui.app().session.edits.history.len(), steps, "and nothing was edited");
}

/// A group of arrow-key steps closes in the update after the canvas says
/// it is due: the canvas's deadline wakes it once the group's time has
/// passed, it sends `EditGroupDue`, and that update closes the group as
/// one undo step. The canvas does not wake again for it.
#[test]
fn the_edit_group_closes_in_the_update_after_it_is_due() {
    use crate::edits::ArrowGroup;
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("sine.ron");
    let (id, widget) = panel_module(&mut ui);
    focus_control(&mut ui, id, widget("cutoff"));
    let steps = ui.app().session.edits.history.len();
    ui.tap(Key::Up, Modifiers::NONE);
    assert!(
        matches!(ui.app().session.edits.arrow_group(), ArrowGroup::Released { .. }),
        "the group waits for another step"
    );
    let woken = ui.wake_after(crate::edits::ARROW_GROUP + std::time::Duration::from_millis(50));
    assert!(
        canvas_messages(&woken)
            .iter()
            .any(|event| matches!(event, CanvasEvent::EditGroupDue { .. })),
        "{woken:?}"
    );
    assert_eq!(ui.app().session.edits.arrow_group(), ArrowGroup::Closed);
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
    let again = ui.wake_after(crate::edits::ARROW_GROUP);
    assert!(
        !canvas_messages(&again)
            .iter()
            .any(|event| matches!(event, CanvasEvent::EditGroupDue { .. })),
        "no second wake for a closed group: {again:?}"
    );
}

/// Opening a sub-patch frames it at the size the canvas is shown at. The
/// same update shows the breadcrumb, which takes room from the canvas, and
/// the canvas's sync runs before the layout that resizes it; the placement
/// after that layout frames it again.
#[test]
fn opening_a_sub_patch_frames_it_at_the_size_it_is_shown() {
    let mut ui = Ui::open("nested-subtractive.ron");
    let before = ui.canvas().bounds;
    ui.send(Message::OpenLevel(kudelma_patch::ModulePath::top(2)));
    let _ = ui.redraw();
    let view = ui.canvas();
    assert!(view.bounds.height < before.height, "the breadcrumb took room");
    let mut framed = kudelma_canvas::Camera::default();
    framed.frame_readable(
        ui.app().session.scene.bounds().expect("a level with tiles"),
        view.bounds.size(),
        kudelma_canvas::READABLE_ZOOM,
    );
    assert_eq!(view.camera, framed);
}

/// A message that changes nothing the window shows draws no frame
/// (ui-layer.md, section 2, rule 8): a device poll on an idle patch wakes
/// the loop and runs `update`, and the canvas, whose model did not move,
/// asks for nothing. A wake that runs no update asks for none either.
#[test]
fn a_poll_that_changes_nothing_draws_no_frame() {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let before = ui.draws_asked();
    let _ = ui.wake_after(std::time::Duration::ZERO);
    assert_eq!(ui.draws_asked(), before, "no update, no frame");
    ui.send(Message::AudioPoll);
    assert_eq!(ui.draws_asked(), before, "the poll changed nothing, so it drew nothing");
}

/// A change to what the canvas shows still draws: a new selection, which
/// no panel model of the canvas's holds, asks for a frame.
#[test]
fn a_selection_change_draws_a_frame() {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let before = ui.draws_asked();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    assert!(ui.draws_asked() > before, "the selection is drawn");
}

/// A light the canvas shows draws when it changes, with no panel's model
/// moving: its reading is in the canvas's panel values, whose generation
/// the sync compares (`kudelma_canvas::DrawKey`).
#[test]
fn a_light_change_draws_a_frame() {
    let mut ui = Ui::open("subtractive.ron");
    let (module, widget) = {
        let app = ui.app_mut();
        let module = app.session.controller.add_module(&logic::MEMORY).unwrap().0;
        app.session.positions.insert(module, (600.0, 0.0));
        app.commit();
        let descriptor = app
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(module))
            .unwrap()
            .descriptor;
        (
            module,
            descriptor.panel.widgets.iter().position(|w| w.binds("state")).unwrap(),
        )
    };
    let _ = ui.redraw();
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![module])));
    let _ = ui.redraw();
    let before = ui.draws_asked();
    ui.send(Message::Lights(vec![((module, widget, 0), 0.7)].into()));
    assert!(ui.draws_asked() > before, "the light's new brightness is drawn");
}

/// The measuring animation moves the canvas's camera on animation frames
/// and sends the app nothing until it ends, so `--bench` measures drawing:
/// no frame and no redraw while it runs sends a message, and the camera
/// moves. Turning it off puts the camera back, and the canvas reports what
/// is on screen then.
#[test]
fn the_measuring_animation_sends_nothing_until_it_ends() {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let base = ui.canvas().camera;
    ui.send(Message::Animate(true));
    let start = ui.now();
    for step in 1..=10 {
        let at = start + std::time::Duration::from_millis(16 * step);
        let sent = ui.animation_frame(at);
        assert!(canvas_messages(&sent).is_empty(), "frame {step}: {sent:?}");
        let drawn = ui.redraw_at(at);
        assert!(canvas_messages(&drawn).is_empty(), "redraw {step}: {drawn:?}");
    }
    assert_ne!(ui.canvas().camera, base, "the camera moved");
    ui.send(Message::Animate(false));
    let _ = ui.redraw();
    assert_eq!(ui.canvas().camera, base, "the end put the camera back");
}

/// Hover text shows on an idle patch: the pointer rests on a control, no
/// update runs, and the canvas's own deadline wakes it after the delay.
/// That tick asks for a frame, so the text is drawn.
#[test]
fn hover_text_shows_on_an_idle_patch() {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let at = ui.control(4, "cutoff");
    ui.move_to(at);
    let _ = ui.redraw();
    assert_eq!(canvas_input(&ui, CanvasInput::hover_text_shown), None, "not yet");
    let before = ui.draws_asked();
    let _ = ui.wake_after(kudelma_canvas::HOVER_DELAY + std::time::Duration::from_millis(10));
    assert!(
        canvas_input(&ui, CanvasInput::hover_text_shown).is_some(),
        "the text shows"
    );
    assert!(ui.draws_asked() > before, "and its tick asked for a frame");
}

/// The toolbar's File button with the focus, and the pointer over the
/// middle of the canvas.
fn focused_on_new() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let new = crate::toolbar::toolbar_id().with("file");
    ui.app_mut().effect(kudelma_ui::Effects::focus(new.clone()));
    ui.send(Message::Tick);
    assert_eq!(ui.runtime().focused(), Some(&new));
    let centre = ui.canvas().bounds.center();
    ui.move_to(centre);
    ui
}

/// The canvas's window-wide shortcuts work while a part of the runtime's
/// has the focus: Cmd+V pastes at the pointer, Cmd+0 resets the zoom, and Cmd+A selects
/// every tile, with the toolbar's New button focused.
#[test]
fn the_canvas_shortcuts_work_with_the_focus_elsewhere() {
    let press = |ui: &mut Ui, c: char| {
        ui.step(&[crate::ui_test::key_press(
            kudelma_ui_core::Key::Character(c),
            kudelma_ui_core::Modifiers::platform_shortcut(),
            Some(&c.to_string()),
            false,
        )])
    };
    let mut ui = focused_on_new();
    let pasted = press(&mut ui, 'v');
    assert!(
        canvas_messages(&pasted)
            .iter()
            .any(|event| matches!(event, CanvasEvent::Paste { .. })),
        "Cmd+V pastes: {pasted:?}"
    );

    let mut ui = focused_on_new();
    assert_ne!(ui.canvas().camera.zoom, 1.0, "the patch opens at another zoom");
    let _ = press(&mut ui, '0');
    assert_eq!(ui.canvas().camera.zoom, 1.0, "Cmd+0 resets the zoom");

    let mut ui = focused_on_new();
    let _ = press(&mut ui, 'a');
    let mut all: Vec<u32> = ui.app().session.scene.modules().iter().map(|tile| tile.id).collect();
    all.sort_unstable();
    let mut selected = ui.app().ui_snapshot().selection;
    selected.sort_unstable();
    assert_eq!(selected, all, "Cmd+A selects every tile");
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::toolbar::toolbar_id().with("file")),
        "and the focus stays where it was"
    );
}

/// Help opens from the canvas's typed value field, which takes every
/// other key: F1, and Cmd or Ctrl with /, are heard first, whoever has the
/// keys (`App::always_key`).
#[test]
fn help_opens_while_typing_a_tile_value() {
    use kudelma_ui_core::{Key, Modifiers};
    for (key, modifiers, text) in [
        (Key::F1, Modifiers::NONE, None),
        (Key::Character('/'), Modifiers::platform_shortcut(), Some("/")),
    ] {
        let mut ui = Ui::open("subtractive.ron");
        let _ = ui.redraw();
        // Widget 1, the Cutoff knob: the face is widget 0.
        focus_control(&mut ui, 4, 1);
        ui.step(&[crate::ui_test::key_press(
            Key::Character('5'),
            Modifiers::NONE,
            Some("5"),
            false,
        )]);
        assert!(ui.places().typed.is_some(), "the typed field is open");
        ui.step(&[crate::ui_test::key_press(key, modifiers, text, false)]);
        assert!(ui.app().overlays.help.is_some(), "{key:?} opened help");
    }
}

/// A scripted pointer step can aim at the canvas's open typed field by its
/// UI ID, as `locate` can: the step finds it, with no error.
#[test]
fn a_scripted_step_reaches_the_typed_field() {
    use crate::pointer::{Aim, Step};
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let cutoff = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(4))
        .unwrap()
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("cutoff"))
        .expect("the filter's cutoff knob");
    focus_control(&mut ui, 4, cutoff);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('5'),
        Modifiers::NONE,
        Some("5"),
        false,
    )]);
    let typed = ui.places().typed.expect("the typed field is open");
    let serial = ui.app().pointer.push(vec![Step::MoveTo(Aim::Target(
        "canvas/4/param/cutoff/field".to_string(),
    ))]);
    for _ in 0..4 {
        let _ = ui.redraw();
    }
    assert_eq!(ui.app().pointer.take_error(serial), None, "the step found the field");
    let at = ui.app().pointer.position().expect("the script moved the pointer");
    assert!(typed.bounds.contains(at), "{at:?} is in {:?}", typed.bounds);
}

/// A press outside the canvas takes the keys from a canvas control: in the
/// press's own step the
/// app counts it, then the canvas lets go (`FocusChanged(None)`), before
/// the release. A digit typed after it opens no typed field on the
/// control left behind, and a later sync replays nothing.
#[test]
fn a_press_in_the_inspector_takes_the_keys_from_a_canvas_control() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
    let _ = ui.redraw();
    focus_control(&mut ui, 4, 0);
    let row = ui.text("Cutoff").expect("the inspector's Cutoff row").center();
    let _ = ui.move_to(row);
    let pressed = ui.press();
    let at = |wanted: fn(&Message) -> bool| pressed.iter().position(wanted);
    let counted = at(|m| matches!(m, Message::PressedOutside { .. })).expect("the press was counted");
    let let_go = at(|m| matches!(m, Message::Canvas(CanvasEvent::FocusChanged(None)))).expect("the canvas let go");
    assert!(counted < let_go, "{pressed:?}");
    let _ = ui.release();
    assert_eq!(canvas_input(&ui, CanvasInput::focused_control), None);

    ui.step(&[crate::ui_test::key_press(
        Key::Character('5'),
        Modifiers::NONE,
        Some("5"),
        false,
    )]);
    assert!(ui.places().typed.is_none(), "no typed field opened");
    let again = ui.redraw();
    assert!(
        !canvas_messages(&again)
            .iter()
            .any(|event| matches!(event, CanvasEvent::FocusChanged(_))),
        "nothing replayed: {again:?}"
    );
}

/// Escape hides the canvas's hover text even while an inspector field has
/// the keys, as it hides a panel's: the runtime asks the canvas before the
/// key goes to the focus (ui-layer.md, section 5, rule 11; WCAG 2.2,
/// SC 1.4.13). The field keeps its focus and its typed text, since that
/// Escape went no further.
#[test]
fn escape_hides_canvas_hover_text_while_a_field_has_the_keys() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
    let _ = ui.redraw();
    let field = ui.value_field(4, 0);
    let _ = ui.move_to(field);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.typewrite("12");
    let focused = ui.focused_field().expect("the value field has the keys");

    let cutoff = ui.control(4, "cutoff");
    let _ = ui.move_to(cutoff);
    let _ = ui.wake_after(kudelma_canvas::HOVER_DELAY + std::time::Duration::from_millis(10));
    assert!(
        canvas_input(&ui, CanvasInput::hover_text_shown).is_some(),
        "the text shows"
    );

    let _ = ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(canvas_input(&ui, CanvasInput::hover_text_shown), None, "Escape hid it");
    assert_eq!(ui.focused_field(), Some(focused), "the field keeps the keys");
    let draft = ui.app().session.value_draft.as_ref().expect("the draft stays");
    assert_eq!(draft.draft.text, "12");
}

/// Text shown for the focus on a canvas control goes when the keys leave
/// the canvas, by Ctrl+Tab to the column or to the Panel pane, or by a
/// click on a toolbar button: the canvas then hears no Escape, so text it
/// kept would stay with no way to dismiss it (WCAG 2.2, SC 1.4.13).
#[test]
fn focus_text_goes_when_the_keys_leave_the_canvas() {
    use kudelma_ui_core::{Key, Modifiers};
    type Way = (&'static str, bool, fn(&mut Ui));
    let ways: [Way; 3] = [
        ("Ctrl+Tab to the column", false, |ui| {
            let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
        }),
        ("Ctrl+Tab to the pane", true, |ui| {
            let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
        }),
        ("a pick of View › Panel", false, |ui| {
            let _ = ui.choose(crate::toolbar::BarMenu::View, "panel");
        }),
    ];
    for (name, pane, leave) in ways {
        let mut ui = if pane {
            crate::pane::tests::open()
        } else {
            crate::pane::tests::window()
        };
        ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
        let _ = ui.redraw();
        if pane {
            // From the Panel button, where opening the pane left the focus,
            // to the canvas.
            let _ = ui.tap(Key::Tab, Modifiers::CONTROL);
        }
        let node = ui
            .app()
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(2))
            .unwrap();
        let widget = node
            .descriptor
            .panel
            .widgets
            .iter()
            .position(|w| w.binds("cutoff"))
            .unwrap();
        focus_control(&mut ui, 2, widget);
        // The pointer rests off every part with hover text.
        let canvas = ui.canvas().bounds;
        let _ = ui.move_to(kudelma_ui_core::Point::new(canvas.x + 8.0, canvas.y + 8.0));
        let _ = ui.wake_after(kudelma_canvas::HOVER_DELAY + std::time::Duration::from_millis(10));
        assert_eq!(
            canvas_input(&ui, CanvasInput::hover_text_shown),
            Some(kudelma_canvas::HoverTarget::Control(2, widget)),
            "{name}: the focus's text shows"
        );
        assert!(
            ui.app().view_has_keys(super::View::Canvas),
            "{name}: the canvas has the keys"
        );
        leave(&mut ui);
        let _ = ui.redraw();
        assert!(!ui.app().view_has_keys(super::View::Canvas), "{name}: the keys left");
        let _ = ui.wake_after(kudelma_canvas::HOVER_DELAY + std::time::Duration::from_millis(10));
        assert_eq!(
            canvas_input(&ui, CanvasInput::hover_text_shown),
            None,
            "{name}: the text went"
        );
    }
}

/// Resting the pointer on a lane's name in a step grid's column shows the
/// lane's whole name, which the column cuts, and its slot's text; on a
/// cell it shows the cell's lane, step, and what it holds (panel-widgets.md,
/// Step grid, Hover text).
#[test]
fn a_cells_hover_text_says_its_step_and_value() {
    let mut ui = Ui::open("subtractive.ron");
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&test_modules::SEQUENCE)
        .expect("the test modules are registered in tests")
        .0;
    // Beside the patch, clear of its tiles, and in view.
    ui.app_mut().session.positions.insert(id, (1500.0, 0.0));
    ui.app_mut().commit();
    ui.centre_on(id);
    let _ = ui.redraw();
    let cells = {
        let module = ui.app().session.scene.module(id).expect("the tile");
        let WidgetViewKind::Grid(grid) = &module.panel.widgets[1].kind else {
            panic!("the pattern's grid")
        };
        let origin = module.widget_bounds(1).unwrap().position();
        let cell = grid.lane_origin(origin, 0, 0);
        Point::new(cell.x + 10.0, cell.y + 10.0)
    };
    /// Rests the pointer at `world` until hover text shows, and what it
    /// is about.
    fn rest_on(ui: &mut Ui, world: Point) -> Option<kudelma_canvas::HoverTarget> {
        let at = ui.canvas().to_window(world);
        let _ = ui.move_to(at);
        let _ = ui.redraw();
        let _ = ui.wake_after(kudelma_canvas::HOVER_DELAY + std::time::Duration::from_millis(10));
        canvas_input(ui, CanvasInput::hover_text_shown)
    }
    /// Every text the canvas painted.
    fn painted(ui: &mut Ui) -> Vec<String> {
        ui.view_text(super::View::Canvas, &[])
            .expect("the canvas")
            .into_iter()
            .filter_map(|painted| match painted {
                kudelma_ui::paint::testing::Painted::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    }
    assert_eq!(
        rest_on(&mut ui, cells),
        Some(kudelma_canvas::HoverTarget::Cell(id, 1, 0, 0))
    );
    let words = painted(&mut ui);
    assert!(
        words.iter().any(|text| text == "Step 1 of 16, off, 0.00"),
        "the cell's words: {words:?}"
    );
}

/// The app's canvas style is the very one a new canvas model starts with, so
/// setting it costs no fingerprint (`CanvasModel::style`).
#[test]
fn the_canvas_style_is_the_models_default() {
    let scene = kudelma_canvas::Scene::new(Vec::new(), Vec::new());
    let selection = std::collections::BTreeSet::new();
    let model = kudelma_canvas::CanvasModel::new(&scene, &selection);
    assert!(std::ptr::eq(model.drawn_style(), super::canvas_style()));
}
