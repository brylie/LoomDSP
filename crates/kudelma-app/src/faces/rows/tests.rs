//! A rows face's words (module-faces.md, The rows form).

use super::*;

/// Growing Pattern's face and a node of it, in a new app.
fn with_pattern(check: impl Fn(&FaceSpec, &Node, usize)) {
    let mut app = crate::tests::app();
    let id = app
        .session
        .controller
        .add_module(&kudelma_modules::gate::AUTOMATON)
        .expect("a module");
    let node = app.session.controller.graph().node(id).unwrap();
    let widgets = &node.descriptor.panel.widgets;
    let index = widgets.iter().position(|w| w.face_spec().is_some()).expect("a face");
    check(widgets[index].face_spec().unwrap(), node, index);
}

/// The words name the live steps of the row that plays, counted from 1.
#[test]
fn the_words_name_the_live_steps() {
    with_pattern(|face, node, _| {
        let mut state = RowsState {
            steps: 8,
            count: 2,
            ..RowsState::default()
        };
        state.rows[0] = 0b0001_1001;
        state.rows[1] = 0b0000_0010;
        let value = value(node.descriptor, face, node, &state);
        assert_eq!(value.line, "Growing Pattern rows. 8 steps. Live steps: 1, 4, 5.");
        let FacePicture::Rows(picture) = value.picture else {
            panic!("a rows picture");
        };
        assert_eq!((picture.steps, picture.rows), (8, vec![0b0001_1001, 0b0000_0010]));
    });
}

/// Before the module has run, the row is as long as its setting, and no step
/// is live.
#[test]
fn a_module_that_has_not_run_shows_its_steps() {
    with_pattern(|face, node, _| {
        let value = value(node.descriptor, face, node, &RowsState::default());
        assert_eq!(value.line, "Growing Pattern rows. 16 steps. No live steps.");
    });
}

/// The step comes from the face's own reading, and 0 is the wait before the
/// first.
#[test]
fn the_step_is_read_and_said() {
    with_pattern(|face, _, widget| {
        let id = ModuleId(7);
        let mut readings = FaceReadings::default();
        assert_eq!(
            live_words(&live(id, widget, face, &readings)),
            "Waiting for the first step."
        );
        readings.reads.insert((id.0, widget, 0), 7.0);
        assert_eq!(live_words(&live(id, widget, face, &readings)), "On step 7.");
        readings.reads.insert((id.0, widget, 0), f32::NAN);
        assert_eq!(live(id, widget, face, &readings).step, 0);
    });
}

/// Turning Steps shows in the picture and the words at once, though no audio
/// has run since, so the read-out still has the old count (module-faces.md,
/// The rows form). An assignment that moves Steps takes the module's count.
#[test]
fn an_edit_of_steps_shows_before_the_module_runs_again() {
    use crate::Message;
    use kudelma_canvas::{CanvasEvent, ControlPart};
    use kudelma_modules::{gate::AUTOMATON, math::CONSTANT};
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&AUTOMATON).expect("a module");
    app.session.controller.commit().expect("a schedule");
    app.process(64);
    let widgets = &AUTOMATON.panel.widgets;
    let index = widgets.iter().position(|w| w.face_spec().is_some()).expect("a face");
    let steps = widgets.iter().position(|w| w.is_control() && w.binds("steps"));
    let param = AUTOMATON.param_index("steps").expect("steps");
    let draw = match widgets[index].face_spec().map(|face| face.draws) {
        Some(FaceDraw::Rows(draw)) => draw,
        _ => panic!("a rows face"),
    };
    let mut read = vec![0; draw.words];
    app.session.controller.readout(id, &mut read);
    assert_eq!((draw.rows)(&read).steps, 16, "the module has run");

    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    let _ = app.send(Message::Canvas(CanvasEvent::SetControl {
        module: id.0,
        widget: steps.expect("a box for the steps"),
        part: ControlPart::Main,
        position: 0.25,
    }));
    let set = app.session.controller.graph().node(id).unwrap().params[param] as usize;
    assert!(set < 16, "the edit is a shorter row: {set}");
    let shown = |app: &crate::App| {
        let face = app
            .session
            .values
            .get(id.0, index)
            .unwrap()
            .face
            .clone()
            .expect("a face");
        let FacePicture::Rows(picture) = face.picture else {
            panic!("a rows picture");
        };
        (picture.steps, face.line)
    };
    let (picture, line) = shown(&app);
    assert_eq!(picture, set, "the picture");
    assert!(line.contains(&format!("{set} steps.")), "the words: {line}");
    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));

    let source = app.session.controller.add_module(&CONSTANT).expect("a module");
    let _ = app.send(Message::Modulation(crate::modulation::Message::Assign {
        source: kudelma_core::OutputRef {
            module: source,
            port: 0,
        },
        module: id.0,
        index: param,
    }));
    let state = state_now(&app.session.controller, id, &draw);
    assert_eq!(state.steps, 16, "moved: what the module last played");
}
