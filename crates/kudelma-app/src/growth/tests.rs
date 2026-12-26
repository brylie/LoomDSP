//! A tile that grows from a setting makes room, through the headless window
//! (free-places.md, A tile that grows).

use super::moved_text;
use crate::slots::SwapTarget;
use crate::ui_test::Ui;
use crate::{Message, inspector};
use kudelma_canvas::{CanvasEvent, GRID, is_free};
use kudelma_core::{MidiControl, MidiEvent, ModuleId, param};
use kudelma_modules::display::METER;
use kudelma_modules::pitch::QUANTISE;
use kudelma_patch::ModulePath;
use kudelma_ui_core::{Key, Modifiers, Point, Rect, Vector};
use std::time::Duration;

/// Module 1 is a Pitch Quantiser, 2 a phase generator one grid step under
/// it, and 3 the Transport and 4 a Level Meter, far away.
fn open(motion: kudelma_ui::Motion) -> (kudelma_test::TempDir, Ui) {
    let dir = kudelma_test::TempDir::new("growth");
    let path = dir.join("patch.ron");
    let text = r#"Patch(version: 1, metadata: Metadata(name: "Growth"), modules: [
        (id: 1, kind: "core.pitch.quantise@1", position: Some((0.0, 0.0))),
        (id: 2, kind: "core.phase.generator@1", position: Some((0.0, 600.0))),
        (id: 3, kind: "core.clock.transport@1", position: Some((2000.0, 0.0))),
        (id: 4, kind: "core.display.meter@1", position: Some((3000.0, 0.0))),
    ])"#;
    std::fs::write(&path, text).unwrap();
    let mut ui = Ui::with_app_and_motion(crate::ui_test::open_app(path.to_str().unwrap()), motion);
    ui.redraw();
    put_under(&mut ui, 2, 1);
    (dir, ui)
}

/// The tile's place on the canvas.
fn bounds(ui: &Ui, id: u32) -> Rect {
    ui.app().session.scene.module(id).expect("a tile").bounds()
}

/// Moves tile `id` one grid step under tile `over`.
fn put_under(ui: &mut Ui, id: u32, over: u32) {
    let over = bounds(ui, over);
    let to = Point::new(over.x, over.y + over.height + GRID);
    let delta = to - bounds(ui, id).position();
    ui.send(Message::Canvas(CanvasEvent::Move { ids: vec![id], delta }));
    ui.redraw();
}

/// Moves tile `id` one grid step right of tile `beside`.
fn put_right(ui: &mut Ui, id: u32, beside: u32) {
    let beside = bounds(ui, beside);
    let to = Point::new(beside.x + beside.width + GRID, beside.y);
    let delta = to - bounds(ui, id).position();
    ui.send(Message::Canvas(CanvasEvent::Move { ids: vec![id], delta }));
    ui.redraw();
}

/// The place in the file and on the canvas, which must agree.
fn place(ui: &Ui, id: u32) -> Point {
    let (x, y) = ui.app().session.positions[&id];
    assert_eq!(bounds(ui, id).position(), Point::new(x, y));
    Point::new(x, y)
}

/// True when tile `id` has a grid step to every other tile.
fn clear(ui: &Ui, id: u32) -> bool {
    let (own, others): (Vec<_>, Vec<_>) = ui.app().session.scene.modules().iter().partition(|m| m.id == id);
    let rects = |tiles: Vec<&kudelma_canvas::ModuleView>| tiles.iter().map(|m| m.bounds()).collect::<Vec<_>>();
    is_free(&rects(own), &rects(others))
}

/// Clicks a tile's header, which gives the tile the keys.
fn click_header(ui: &mut Ui, id: u32) {
    let tile = bounds(ui, id);
    let view = ui.canvas();
    ui.move_to(view.to_window(Point::new(tile.center_x(), tile.y + GRID * 0.5)));
    ui.press();
    ui.release();
}

/// Sets the Quantiser's scale from the inspector: 1 is its own, which shows
/// a grid and makes the tile taller.
fn set_scale(ui: &mut Ui, value: f32) {
    ui.send(Message::Inspector(inspector::Message::ParamValue {
        module: 1,
        index: param!(QUANTISE, "scale").index(),
        value,
    }));
    ui.send(Message::SliderReleased);
}

/// A click on a control that makes its tile taller moves that tile alone,
/// in the control's own undo step. The control keeps the keys, and the
/// status line says the move, for a screen reader too. Smaller moves
/// nothing.
#[test]
fn a_tile_that_grows_goes_to_a_free_place() {
    let (_dir, mut ui) = open(kudelma_ui::Motion::Allow);
    let (start, other) = (bounds(&ui, 1), place(&ui, 2));
    let at = ui.control(1, "scale");
    ui.move_to(at);
    ui.press();
    ui.release();
    let grown = bounds(&ui, 1);
    assert!(grown.height > start.height, "{grown:?}");
    assert!(clear(&ui, 1), "{grown:?}");
    assert_ne!(place(&ui, 1), start.position());
    assert_eq!(place(&ui, 2), other, "no other tile moves");
    let scale = QUANTISE.panel.widgets.iter().position(|w| w.binds("scale")).unwrap();
    assert_eq!(ui.canvas_focused_control(), Some((1, scale)));
    let said = ui.app().alerts.status().to_string();
    let opens = "Pitch Quantiser grew and moved ";
    assert!(said.starts_with(opens) && said.ends_with(" to stay clear."), "{said}");
    assert!(ui.app().alerts.spoken().is_some());
    ui.app_mut().undo();
    assert_eq!(bounds(&ui, 1), start, "one step takes both back");
    ui.app_mut().redo();
    assert_eq!(bounds(&ui, 1), grown);
    set_scale(&mut ui, 0.0);
    assert_eq!(place(&ui, 1), grown.position(), "smaller moves nothing");
}

/// A tile that grows where it has room stays, and says nothing.
#[test]
fn a_tile_that_grows_into_free_room_stays() {
    let (_dir, mut ui) = open(kudelma_ui::Motion::Allow);
    let delta = Vector::new(0.0, 30.0 * GRID);
    ui.send(Message::Canvas(CanvasEvent::Move { ids: vec![2], delta }));
    let start = place(&ui, 1);
    set_scale(&mut ui, 1.0);
    assert_eq!(place(&ui, 1), start);
    assert!(!ui.app().alerts.status().contains("grew"));
}

/// A mapped control that makes a tile taller moves nothing, on its own and
/// while the player's own gesture on another control is open. The player's
/// next move puts the tile right.
#[test]
fn midi_never_moves_a_tile() {
    for in_a_gesture in [false, true] {
        let (_dir, mut ui) = open(kudelma_ui::Motion::Allow);
        let history = param!(METER, "history").index();
        put_right(&mut ui, 2, 4);
        let app = ui.app_mut();
        let control = MidiControl {
            channel: 0,
            controller: 74,
        };
        app.session.controller.map_midi(control, ModuleId(4), history).unwrap();
        app.commit();
        let (start, midi) = (bounds(&ui, 4), ui.app().rig.midi.input.clone().unwrap());
        let mode = |value| {
            Message::Inspector(inspector::Message::ParamValue {
                module: 1,
                index: param!(QUANTISE, "mode").index(),
                value,
            })
        };
        if in_a_gesture {
            ui.send(mode(1.0));
            assert!(ui.app().session.edits.slider_gesture_open());
        }
        let change = MidiEvent::from_bytes(0, &[0xB0, 74, 127]);
        assert!(kudelma_host_desktop::send_midi(&midi, change));
        ui.app_mut().process(128);
        if in_a_gesture {
            // The gesture's next value takes MIDI's in with it.
            ui.send(mode(0.0));
        }
        ui.send(Message::Midi);
        ui.send(Message::SliderReleased);
        let grown = bounds(&ui, 4);
        assert!(grown.width > start.width, "the tile grew");
        assert_eq!(grown.position(), start.position(), "in a gesture: {in_a_gesture}");
        assert!(!clear(&ui, 4));
        ui.centre_on(4);
        click_header(&mut ui, 4);
        ui.tap(Key::Up, Modifiers::default());
        assert!(clear(&ui, 4), "the next move puts it right");
    }
}

/// A slot whose new part has a larger tile makes room, after the swap's own
/// words.
#[test]
fn a_swapped_slot_makes_room() {
    let (_dir, mut ui) = open(kudelma_ui::Motion::Allow);
    let role = kudelma_modules::registry().role("core.role.filter").unwrap();
    let app = ui.app_mut();
    let at = kudelma_canvas::BrowserPlacement::Pointer(Point::new(1000.0, 0.0));
    app.add_empty_slot(role, at);
    let slot = *app.session.selection.iter().next().unwrap();
    put_under(&mut ui, 2, slot);
    let start = bounds(&ui, slot);
    ui.send(Message::SwapSlot {
        slot,
        to: SwapTarget::Module(kudelma_modules::filter::LADDER.kind()),
    });
    let grown = bounds(&ui, slot);
    assert!(grown.height > start.height, "{start:?} {grown:?}");
    assert!(clear(&ui, slot));
    let said = ui.app().alerts.status();
    assert!(said.starts_with("Swapped") && said.contains("grew and moved"), "{said}");
    ui.app_mut().undo();
    assert_eq!(bounds(&ui, slot), start);
}

/// An edit inside a sub-patch that makes its tile larger moves that tile,
/// one level up, in the same step.
#[test]
fn a_sub_patch_tile_makes_room_on_its_own_level() {
    let (_dir, mut ui) = open(kudelma_ui::Motion::Allow);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1])));
    ui.app_mut().make_subpatch();
    let tile = *ui.app().session.selection.iter().next().unwrap();
    put_under(&mut ui, 2, tile);
    let start = bounds(&ui, tile);
    let inside = ui.app().session.hierarchy.path_of(ModuleId(tile));
    ui.send(Message::OpenLevel(inside.clone()));
    ui.redraw();
    let inner = ui.app().session.hierarchy.id_at(&inside, 1).unwrap().0;
    let mut said = Vec::new();
    for index in [param!(QUANTISE, "mode").index(), param!(QUANTISE, "scale").index()] {
        ui.send(Message::Inspector(inspector::Message::Expose { module: inner, index }));
        said.push(ui.app().alerts.status().to_string());
    }
    ui.send(Message::OpenLevel(ModulePath::root()));
    ui.redraw();
    let grown = bounds(&ui, tile);
    assert!(grown.height > start.height, "{start:?} {grown:?}");
    assert_ne!(place(&ui, tile), start.position());
    assert!(clear(&ui, tile));
    let one_up = |said: &String| said.ends_with("to stay clear, one level up.");
    assert!(said.iter().any(one_up), "{said:?}");
}

/// The outline slides from the old place to the new one, and then the
/// window rests. With reduced motion the tile is there at once.
#[test]
fn the_move_is_seen_and_reduced_motion_has_no_slide() {
    for (motion, slides) in [(kudelma_ui::Motion::Allow, true), (kudelma_ui::Motion::Reduce, false)] {
        let (_dir, mut ui) = open(motion);
        set_scale(&mut ui, 1.0);
        ui.redraw();
        let sliding = |ui: &Ui| {
            let input = ui.canvas_parts().0;
            input.animating(&ui.app().canvas_model())
        };
        assert_eq!(sliding(&ui), slides);
        let end = ui.now() + Duration::from_millis(250);
        ui.animation_frame(end);
        assert!(!sliding(&ui));
    }
}

/// When the tile leaves the view, the view pans until all of it shows, at
/// the same zoom.
#[test]
fn the_view_follows_a_tile_that_leaves_it() {
    let (_dir, mut ui) = open(kudelma_ui::Motion::Reduce);
    let view = ui.canvas();
    let half = view.camera.visible(view.bounds.size()).size() * 0.5;
    // The tile stands in the top-left corner, and its room is above.
    let corner = bounds(&ui, 1).position() + Vector::new(half.width, half.height);
    let request = &mut ui.app_mut().session.outline.centre;
    *request = (request.0 + 1, Some(corner));
    ui.redraw();
    let camera = ui.canvas().camera;
    let zoom = camera.zoom;
    set_scale(&mut ui, 1.0);
    ui.redraw();
    let view = ui.canvas();
    let shown = view.camera.visible(view.bounds.size());
    let tile = bounds(&ui, 1);
    assert_ne!(view.camera.origin, camera.origin, "it panned");
    assert_eq!(view.camera.zoom, zoom);
    assert!(shown.x <= tile.x && shown.y <= tile.y, "{shown:?} {tile:?}");
}

/// The words name the tile, the way it went, and the level.
#[test]
fn the_words_say_the_way() {
    let by = |x, y| Vector::new(x * GRID, y * GRID);
    let text = |by, up| moved_text("Scale", by, up);
    assert_eq!(text(by(0.0, -1.0), 0), "Scale grew and moved 1 step up to stay clear.");
    assert_eq!(
        text(by(3.0, 2.0), 1),
        "Scale grew and moved 3 steps right and 2 steps down to stay clear, one level up."
    );
    assert_eq!(
        text(by(-4.0, 0.0), 2),
        "Scale grew and moved 4 steps left to stay clear, 2 levels up."
    );
}
