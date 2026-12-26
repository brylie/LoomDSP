//! The icon a choice picks, in icons view (ADR-0110): it is swapped alone
//! when the choice changes, it follows what is set and not modulation, and
//! the hover text and a screen reader say it.

use crate::ui_test::Ui;
use kudelma_core::{ModuleId, output, param, param_index};
use kudelma_modules::{lfo, osc};
use kudelma_ui::paint::testing::Painted;

/// The Shape list's numbers, by the names a player reads.
const TRIANGLE: f32 = 1.0;
/// The saw's number.
const SAW: f32 = 2.0;

/// The feedback patch with two more Oscillators, a saw and a sine, zoomed
/// out to icons view. Gives the two.
fn two_oscillators() -> (Ui, ModuleId, ModuleId) {
    let mut ui = Ui::open("fm-feedback.ron");
    let controller = &mut ui.app_mut().session.controller;
    let saw = controller.add_module(&osc::OSCILLATOR).unwrap();
    let sine = controller.add_module(&osc::OSCILLATOR).unwrap();
    controller.set(saw, param!(osc::OSCILLATOR, "shape"), SAW).unwrap();
    ui.app_mut().commit();
    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    assert_eq!(shown(&ui, saw), Some("Saw"));
    assert_eq!(shown(&ui, sine), Some("Sine"));
    (ui, saw, sine)
}

/// The choice whose icon `module` shows in the map. Checks that the drawing
/// is that choice's.
fn shown(ui: &Ui, module: ModuleId) -> Option<&'static str> {
    let map = ui.app().session.icons.map.as_ref().expect("the map");
    let tile = map.icon(module.0).expect("the module's icon");
    let drawing = tile
        .choice
        .and_then(|c| kudelma_style::choice_icon(osc::OSCILLATOR.id, c));
    assert_eq!(
        tile.icon.map(|(_, icon)| icon),
        drawing,
        "the drawing of {:?}",
        tile.choice
    );
    tile.choice
}

/// How many maps were asked for, and how many times the level was read.
fn work(ui: &Ui) -> (u64, u64) {
    (ui.app().session.icons.request, ui.app().session.icons.plans)
}

/// How many icons the canvas paints with the drawing of `choice`.
fn painted(ui: &mut Ui, choice: &str) -> usize {
    let (stroke, _) = kudelma_style::choice_icon(osc::OSCILLATOR.id, choice).unwrap();
    ui.view_text(crate::canvas::View::Canvas, &[])
        .expect("the canvas")
        .into_iter()
        .filter(|painted| matches!(painted, Painted::Icon(run) if run.icon.stroke == stroke))
        .count()
}

/// A new Shape from a control, its undo, and one from MIDI each change the
/// icon at once. The level is not read again, no map is asked for, and the
/// lines and places stay (zoom-to-icons.md, rule 4).
#[test]
fn a_new_shape_swaps_the_icon_alone() {
    let (mut ui, saw, _) = two_oscillators();
    let shape = param_index!(osc::OSCILLATOR, "shape");
    let control = kudelma_core::MidiControl {
        channel: 0,
        controller: 74,
    };
    ui.app_mut().session.controller.map_midi(control, saw, shape).unwrap();
    ui.app_mut().commit();
    let _ = ui.redraw();
    let before = work(&ui);
    let map = ui.app().session.icons.map.clone().unwrap();
    let saws = painted(&mut ui, "Saw");
    assert!(saws > 0, "a saw is painted");

    let tile = saw.0;
    let widget = shape_widget(&ui, tile);
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::SetControl {
            module: tile,
            widget,
            // A list's place is the row's number.
            position: 1.0,
            part: kudelma_canvas::ControlPart::Main,
        }));
    let _ = ui.redraw();
    assert_eq!(shown(&ui, saw), Some("Triangle"));
    assert_eq!(painted(&mut ui, "Saw"), saws - 1, "the canvas paints the new one");
    assert_eq!(painted(&mut ui, "Triangle"), 1);

    ui.app_mut().undo();
    let _ = ui.redraw();
    assert_eq!(shown(&ui, saw), Some("Saw"), "undo");

    let midi = ui.app().rig.midi.input.clone().expect("the engine's MIDI input");
    let change = kudelma_core::MidiEvent::from_bytes(0, &[0xB0, 74, 127]);
    assert!(kudelma_host_desktop::send_midi(&midi, change));
    ui.app_mut().process(128);
    let _ = ui.app_mut().send(crate::Message::Midi);
    assert_eq!(shown(&ui, saw), Some("Pulse"), "MIDI");

    assert_eq!(work(&ui), before, "no map asked for, and the level not read");
    let now = ui.app().session.icons.map.as_ref().unwrap();
    assert_eq!((now.key, &now.lines), (map.key, &map.lines));
    assert_eq!(now.swaps, map.swaps + 3);
}

/// The place of the Shape list among `module`'s widgets.
fn shape_widget(ui: &Ui, module: u32) -> usize {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == module).unwrap();
    tile.widgets
        .iter()
        .position(|widget| widget.label == "Shape")
        .expect("the Shape list")
}

/// Modulation of Shape changes the sound and not the icon: the map is a
/// picture of how the patch is built, and an icon that flickers can not be
/// read.
#[test]
fn modulation_of_shape_leaves_the_icon() {
    let (mut ui, saw, _) = two_oscillators();
    let app = ui.app_mut();
    let lfo = app.session.controller.add_module(&lfo::LFO).unwrap();
    app.session.controller.set(lfo, param!(lfo::LFO, "rate"), 20.0).unwrap();
    app.session
        .controller
        .assign(
            lfo,
            output!(lfo::LFO, "out"),
            saw,
            param!(osc::OSCILLATOR, "shape"),
            1.0,
        )
        .unwrap();
    app.commit();
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    let swaps = ui.app().session.icons.map.as_ref().unwrap().swaps;
    for _ in 0..40 {
        ui.app_mut().process(480);
        ui.app_mut().refresh_values();
        assert_eq!(shown(&ui, saw), Some("Saw"));
    }
    assert_eq!(ui.app().session.icons.map.as_ref().unwrap().swaps, swaps);
}

/// A map worked out from the level as it was shows the Shape set since.
#[test]
fn a_map_that_comes_late_shows_the_shape_set_since() {
    let (mut ui, saw, _) = two_oscillators();
    let late = ui.app().session.icons.map.clone().unwrap();
    let request = ui.app().session.icons.request;
    ui.app_mut()
        .set_param(saw.0, param_index!(osc::OSCILLATOR, "shape"), TRIANGLE);
    assert_eq!(late.icon(saw.0).unwrap().choice, Some("Saw"), "the old one");
    ui.app_mut().icon_map_built(request, late);
    assert_eq!(shown(&ui, saw), Some("Triangle"));
}

/// The hover text says the name on screen and the shape, and a screen
/// reader the whole name, which has the number where there are two, and the
/// shape. In tiles view neither says it, as the Shape list is there.
#[test]
fn the_shape_is_said() {
    let (mut ui, saw, sine) = two_oscillators();
    for (module, shape) in [(saw, "Saw"), (sine, "Sine")] {
        let map = ui.app().session.icons.map.clone().unwrap();
        let icon = map.icon(module.0).unwrap();
        assert_eq!(icon.name[0].1, "Oscillator", "the name drawn is the name alone");
        let at = ui.canvas().icon_to_window(icon.square).expect("icons view's camera");
        ui.move_to(at.center());
        let _ = ui.redraw();
        let hover = format!("Oscillator ({shape})");
        let drawn = ui.view_text(crate::canvas::View::Canvas, &[]).expect("the canvas");
        let said = |painted: &Painted| matches!(painted, Painted::Text { text, .. } if *text == hover);
        assert!(drawn.iter().any(said), "{hover}");
        let id = crate::a11y::tree::tile_id(module.0);
        let heard = ui.a11y_tree().node_by_id(&id).name().unwrap_or("").to_string();
        let whole = format!("Oscillator {} ({shape}), ", module.0);
        assert!(heard.starts_with(&whole), "{whole}: {heard}");
    }

    ui.app_mut().session.selection = [saw.0].into();
    ui.zoom_canvas(1.0);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    let id = crate::a11y::tree::tile_id(saw.0);
    let heard = ui.a11y_tree().node_by_id(&id).name().unwrap_or("").to_string();
    assert!(!heard.contains("Saw"), "tiles view: {heard}");
    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    let heard = listener.hears(&mut ui);
    let whole = format!("Icons. Oscillator {} (Saw).", saw.0);
    assert!(heard.iter().any(|said| said.starts_with(&whole)), "{whole}: {heard:?}");
}

/// While modulation holds another shape, the words say it after the set one,
/// checked every 250 ms and only while the icon shows. The icon stays, and
/// the words go back as soon as nothing moves the shape.
#[test]
fn the_words_say_the_live_shape() {
    let (mut ui, saw, _) = two_oscillators();
    assert_eq!(
        crate::timers::Timer::ChoiceWords.period(std::time::Duration::ZERO),
        crate::motion::STEP
    );
    assert!(!ui.app().icon_choices_move(), "nothing moves");
    let app = ui.app_mut();
    let constant = app
        .session
        .controller
        .add_module(&kudelma_modules::math::CONSTANT)
        .unwrap();
    let assigned = app
        .session
        .controller
        .assign(
            constant,
            output!(kudelma_modules::math::CONSTANT, "out"),
            saw,
            param!(osc::OSCILLATOR, "shape"),
            -1.0,
        )
        .unwrap();
    app.session
        .controller
        .set(constant, param!(kudelma_modules::math::CONSTANT, "value"), 1.0)
        .unwrap();
    app.commit();
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().icon_choices_move());
    for _ in 0..4 {
        ui.app_mut().process(480);
    }
    let words = |ui: &Ui| {
        let map = ui.app().session.icons.map.as_ref().unwrap();
        map.icon(saw.0).unwrap().with_choice("Oscillator")
    };
    let _ = ui.app_mut().send(crate::Message::ChoiceWords);
    assert_eq!(words(&ui), "Oscillator (Saw, now Sine)");
    assert_eq!(shown(&ui, saw), Some("Saw"), "the icon stays");
    let said = ui.app().session.icons.map.as_ref().unwrap().said;
    let _ = ui.app_mut().send(crate::Message::ChoiceWords);
    assert_eq!(
        ui.app().session.icons.map.as_ref().unwrap().said,
        said,
        "nothing new to say"
    );

    // Another shape is in force, and a map is worked out again in the middle
    // of the hold: the word stays until its own time.
    ui.app_mut()
        .session
        .controller
        .set(constant, param!(kudelma_modules::math::CONSTANT, "value"), 0.3)
        .unwrap();
    for _ in 0..4 {
        ui.app_mut().process(480);
    }
    let icons = &ui.app().session.icons;
    let (request, mut map) = (icons.request, icons.map.clone().unwrap());
    for tile in &mut map.icons {
        tile.live = None;
    }
    ui.app_mut().icon_map_built(request, map);
    assert_eq!(words(&ui), "Oscillator (Saw, now Sine)", "held");
    let _ = ui.app_mut().send(crate::Message::ChoiceWords);
    assert_eq!(words(&ui), "Oscillator (Saw, now Triangle)");

    ui.app_mut().session.controller.remove_assignment(assigned).unwrap();
    ui.app_mut().commit();
    assert!(!ui.app().icon_choices_move());
    assert_eq!(words(&ui), "Oscillator (Saw)");
}
