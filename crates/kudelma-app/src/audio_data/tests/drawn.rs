//! Data the player draws: curves, patterns, and notes.

use super::*;
use kudelma_core::{Chord, ChordRoot, ChordShape, Curve, CurvePoint, Note, NoteName, Notes, Pattern, Step, data};
use kudelma_modules::test_modules;

/// The app with one `test.sequence`, with nothing to undo.
pub(super) fn app_with_sequence() -> (App, ModuleId) {
    let mut app = app();
    let module = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap();
    app.commit();
    app.session.edits.history.clear();
    app.session.edits.history.mark_saved();
    let patch = app.current_patch();
    app.session.document.mark_loaded(patch);
    (app, module)
}

/// A level curve at `y`.
pub(super) fn level(y: f32) -> SlotData {
    let points = vec![CurvePoint::new(0.0, y), CurvePoint::new(1.0, y)];
    SlotData::Curve(Arc::new(Curve::new(points, []).0))
}

/// A pattern with step `step` of the first lane on.
pub(super) fn gate(step: usize) -> SlotData {
    let on = Step {
        on: true,
        ..Step::DEFAULT
    };
    SlotData::Pattern(Arc::new(Pattern::empty().with_step(0, step, on).unwrap()))
}

/// A chord in step `step` of the last lane.
pub(super) fn chord(step: usize) -> SlotData {
    let chord = Chord {
        root: ChordRoot::Name(NoteName::parse("Bb").unwrap()),
        shape: ChordShape::Scale7,
        inversion: Some(1),
        octave_spread: None,
    };
    SlotData::Pattern(Arc::new(
        Pattern::empty().with_chord(3, step, Some(chord.into())).unwrap(),
    ))
}

/// A clip with one note, at `start`.
pub(super) fn clip(start: f32) -> SlotData {
    let note = Note {
        pitch: 0.1,
        start,
        length: 0.5,
        velocity: 0.8,
        chance: 1.0,
    };
    SlotData::Notes(Arc::new(Notes::new(vec![note]).0))
}

/// What a data slot holds.
pub(super) fn value(app: &App, module: ModuleId, key: kudelma_core::DataKey) -> SlotData {
    let node = app.session.controller.graph().node(module).unwrap();
    assert!(key.is_of(node.descriptor), "{key} is not on {}", node.descriptor.id);
    node.data(key.index()).unwrap().clone()
}

/// A change of a curve is one step, named for the module and the slot, that
/// Undo and Redo take back and bring again. A whole drag is one step too.
#[test]
fn a_change_is_one_step() {
    let (mut app, module) = app_with_sequence();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "curve").index(), level(0.5))
        .unwrap();
    assert_eq!(undo_name(&app).unwrap(), "change Test Sequence Curve");
    assert!(app.unsaved());
    app.session.edits.start_gesture();
    for step in 0..10 {
        app.set_module_data(module, data!(test_modules::SEQUENCE, "pattern").index(), gate(step))
            .unwrap();
    }
    app.end_gesture();
    assert_eq!(undo_name(&app).unwrap(), "change Test Sequence Steps");
    app.undo();
    assert_eq!(
        value(&app, module, data!(test_modules::SEQUENCE, "pattern")),
        SlotData::Empty
    );
    assert_eq!(value(&app, module, data!(test_modules::SEQUENCE, "curve")), level(0.5));
    app.undo();
    assert_eq!(
        value(&app, module, data!(test_modules::SEQUENCE, "curve")),
        SlotData::Empty
    );
    assert!(!app.unsaved());
    app.redo();
    app.redo();
    assert_eq!(value(&app, module, data!(test_modules::SEQUENCE, "pattern")), gate(9));
    assert_eq!(value(&app, module, data!(test_modules::SEQUENCE, "curve")), level(0.5));
}

/// A change of a chord or a note is one step too, and comes back.
#[test]
fn a_change_of_chords_or_notes_is_one_step() {
    let (mut app, module) = app_with_sequence();
    for (name, label, first, second) in [
        (data!(test_modules::SEQUENCE, "pattern"), "Steps", chord(0), chord(1)),
        (data!(test_modules::SEQUENCE, "clip"), "clip", clip(0.0), clip(1.0)),
    ] {
        app.set_module_data(module, name.index(), first.clone()).unwrap();
        app.set_module_data(module, name.index(), second.clone()).unwrap();
        assert_eq!(undo_name(&app).unwrap(), format!("change Test Sequence {label}"));
        app.undo();
        assert_eq!(value(&app, module, name), first);
        app.undo();
        assert_eq!(value(&app, module, name), SlotData::Empty);
        app.redo();
        app.redo();
        assert_eq!(value(&app, module, name), second);
    }
}

/// A drag that ends where it began, and drawing what is there, are no step.
#[test]
fn drawing_the_same_is_no_step() {
    let (mut app, module) = app_with_sequence();
    let straight = || SlotData::Curve(Arc::new(Curve::straight()));
    app.set_module_data(module, data!(test_modules::SEQUENCE, "curve").index(), straight())
        .unwrap();
    app.session.edits.start_gesture();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "curve").index(), level(0.5))
        .unwrap();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "curve").index(), straight())
        .unwrap();
    app.end_gesture();
    assert_eq!(undo_name(&app), None);
    assert!(!app.unsaved());
}

/// Deleting a module and undoing it brings its data back.
#[test]
fn a_deleted_module_comes_back_with_its_data() {
    let (mut app, module) = app_with_sequence();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "curve").index(), level(0.5))
        .unwrap();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "pattern").index(), gate(3))
        .unwrap();
    let before = app.current_patch();
    app.edit(|app| {
        let _ = app.session.controller.remove_module(module);
        app.commit();
    });
    assert!(app.session.controller.graph().node(module).is_none());
    app.undo();
    assert_eq!(app.current_patch(), before);
}

/// What was drawn is saved with the patch, and is there when it opens.
#[test]
fn drawn_data_is_saved() {
    let dir = TempDir::new("drawn-save");
    let (mut app, module) = app_with_sequence();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "curve").index(), level(0.5))
        .unwrap();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "pattern").index(), chord(3))
        .unwrap();
    app.set_module_data(module, data!(test_modules::SEQUENCE, "clip").index(), clip(1.5))
        .unwrap();
    let path = dir.join("Song.ron");
    assert!(app.write_to(path.clone()));
    assert!(!app.unsaved());
    let mut app = super::app();
    assert!(app.open_path(&path));
    assert_eq!(value(&app, module, data!(test_modules::SEQUENCE, "curve")), level(0.5));
    assert_eq!(value(&app, module, data!(test_modules::SEQUENCE, "pattern")), chord(3));
    assert_eq!(value(&app, module, data!(test_modules::SEQUENCE, "clip")), clip(1.5));
    assert!(!app.unsaved());
}
