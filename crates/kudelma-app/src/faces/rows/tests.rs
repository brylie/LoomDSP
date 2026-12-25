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
