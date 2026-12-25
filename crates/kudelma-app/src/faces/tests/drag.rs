//! A drag on a face: on its handle it moves the handle's parameters, and
//! away from the handle it moves the tile (module-faces.md, How a handle
//! moves, A face as a focus stop).

use super::*;

/// The example patch at 100%, the Full step, where a face's handle takes a
/// press, with the pointer over Multimode Filter's face.
fn svf_at_full() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot
        .tiles
        .iter()
        .find(|t| t.id == SVF_TILE)
        .expect("the Multimode Filter tile");
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).expect("the face");
    let bounds = face.bounds.expect("the face's bounds");
    let centre = on_screen(
        &mut ui,
        kudelma_ui_core::Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    );
    ui.move_to(centre);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    // The shortcut key comes up, as it does on a keyboard: a drag with it
    // held would expose the handle's parameters (panels.md, Expose by drag).
    ui.hold(Modifiers::NONE);
    assert_eq!(ui.canvas().camera.zoom, 1.0, "at 100%");
    ui
}

/// The Multimode Filter tile's face handle, as its target's centre, and its tile's place.
fn svf_handle(ui: &mut Ui) -> (kudelma_ui_core::Point, (f32, f32)) {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot
        .tiles
        .iter()
        .find(|t| t.id == SVF_TILE)
        .expect("the Multimode Filter tile");
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).expect("the face");
    let target = face.handles[0];
    let centre = kudelma_ui_core::Point::new(target.x + target.width / 2.0, target.y + target.height / 2.0);
    let place = ui.app().session.positions[&SVF_TILE];
    (on_screen(ui, centre), place)
}

/// A drag on Multimode Filter's handle moves its twins, the cutoff and the resonance, by
/// their mappings, and not the tile (module-faces.md, How a handle moves;
/// headless `Ui` test on Multimode Filter).
#[test]
fn a_drag_on_svfs_handle_moves_its_twins_and_not_the_tile() {
    let mut ui = svf_at_full();
    let svf = ModuleId(SVF_TILE);
    let param = |ui: &Ui, name: &str| {
        let node = ui.app().session.controller.graph().node(svf).unwrap();
        node.params[node.descriptor.param_index(name).unwrap()]
    };
    let (cutoff, resonance) = (param(&ui, "cutoff"), param(&ui, "resonance"));
    let (handle, place) = svf_handle(&mut ui);
    ui.drag(handle, kudelma_ui_core::Point::new(handle.x + 40.0, handle.y - 30.0), 8);
    assert!(param(&ui, "cutoff") > cutoff, "right raises the cutoff");
    assert!(param(&ui, "resonance") > resonance, "up raises the resonance");
    assert_eq!(ui.app().session.positions[&SVF_TILE], place, "the tile stays");
}

/// A drag on Multimode Filter's face away from its handle moves the tile and no
/// parameter (module-faces.md, A face as a focus stop).
#[test]
fn a_drag_on_svfs_face_away_from_the_handle_moves_the_tile() {
    let mut ui = svf_at_full();
    let svf = ModuleId(SVF_TILE);
    let before = ui.app().session.controller.graph().node(svf).unwrap().params.clone();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == SVF_TILE).unwrap();
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).unwrap();
    let bounds = face.bounds.expect("the face's bounds");
    // The face's left edge, inside, at its middle: far from the handle.
    let world = kudelma_ui_core::Point::new(bounds.x + 12.0, bounds.y + bounds.height / 2.0);
    let (handle, place) = svf_handle(&mut ui);
    let from = on_screen(&mut ui, world);
    assert!((from.x - handle.x).abs() > 40.0, "away from the handle");
    ui.drag(from, kudelma_ui_core::Point::new(from.x + 60.0, from.y + 20.0), 8);
    assert_ne!(ui.app().session.positions[&SVF_TILE], place, "the tile moved");
    let after = &ui.app().session.controller.graph().node(svf).unwrap().params;
    assert_eq!(&before, after, "no parameter moved");
}

/// An upright handle keeps the side it had when the drag first moved it, also
/// when its point rises to the top of the plot, by an edit or live as the
/// module plays, and takes the side with room once the drag ends
/// (module-faces.md, The look of a handle).
#[test]
fn an_upright_handle_keeps_its_side_for_the_drag() {
    use crate::Message;
    use kudelma_canvas::{CanvasEvent, ControlPart, FaceLayout, Lift};
    let mut ui = Ui::open("subtractive.ron");
    let eq = with_eq(&mut ui);
    // No face here stands upright by itself, so the test sets its place.
    let place = |ui: &mut Ui, y: f32, live: bool| {
        let mut value = ui.app().session.values.get(eq, 0).unwrap().clone();
        let handle = &mut value.face.as_mut().unwrap().handles[2];
        (handle.y, handle.lifted) = (y, Some(Lift::Upright));
        let values = &mut ui.app_mut().session.values;
        if live {
            values.set_live(eq, 0, value);
        } else {
            values.set(eq, 0, value);
        }
    };
    let side = |ui: &Ui| {
        let session = &ui.app().session;
        let tile = session.scene.module(eq).unwrap();
        let layout = FaceLayout::new(tile.widget_bounds(0).unwrap(), tile.panel.widgets[0].face().unwrap());
        layout.handle_side(session.values.get(eq, 0).unwrap().face.as_ref().unwrap().handles[2])
    };
    place(&mut ui, 0.2, false);
    assert_eq!(side(&ui), Some(Lift::Above));
    let knob = eq::EQ
        .panel
        .widgets
        .iter()
        .position(|w| w.is_control() && w.binds("mid_freq"))
        .expect("a knob for the mid frequency");
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::GestureStart));
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::SetControl {
        module: eq,
        widget: knob,
        part: ControlPart::Main,
        position: 0.4,
    }));
    for live in [false, true] {
        place(&mut ui, 1.0, live);
        assert_eq!(side(&ui), Some(Lift::Above), "held, live: {live}");
    }
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::GestureEnd));
    place(&mut ui, 1.0, true);
    assert_eq!(side(&ui), Some(Lift::Below), "let go");
}

/// A stage's dot that hangs under the peak stays hung while a drag gives the
/// stage length, and stands on its own corner once the drag ends; and one that
/// loses its length in a drag hangs only after it (module-faces.md, The look
/// of a handle, A lifted handle).
#[test]
fn a_hanging_dot_keeps_its_lift_for_the_drag() {
    use crate::Message;
    use kudelma_canvas::{CanvasEvent, ControlPart, Lift};
    use kudelma_modules::env::ENVELOPE;
    let mut ui = Ui::open("subtractive.ron");
    let envelope = 5;
    let widgets = &ENVELOPE.panel.widgets;
    let face = widgets.iter().position(|w| w.face_spec().is_some()).expect("a face");
    let hold = widgets
        .iter()
        .position(|w| w.is_control() && w.binds("hold"))
        .expect("a box for the hold");
    let lift = |ui: &Ui| {
        ui.app()
            .session
            .values
            .get(envelope, face)
            .unwrap()
            .face
            .as_ref()
            .unwrap()
            .handles[2]
            .lifted
    };
    let drag = |ui: &mut Ui, position: f32, held: Option<Lift>, after: Option<Lift>| {
        let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::GestureStart));
        let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::SetControl {
            module: envelope,
            widget: hold,
            part: ControlPart::Main,
            position,
        }));
        assert_eq!(lift(ui), held, "held, to {position}");
        let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::GestureEnd));
        assert_eq!(lift(ui), after, "let go at {position}");
    };
    assert_eq!(lift(&ui), Some(Lift::Below), "the hold starts at 0");
    drag(&mut ui, 0.8, Some(Lift::Below), None);
    drag(&mut ui, 0.0, None, Some(Lift::Below));
}
