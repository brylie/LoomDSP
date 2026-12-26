//! Tests of a table's waves on a waveform face.

use super::*;
use crate::faces::tests::one;
use kudelma_core::{Builtin, data_index, param_index};
use kudelma_modules::level::REMAP;
use kudelma_modules::lfo::LFO;
use kudelma_modules::osc::WAVETABLE;

/// The face's value for a Wavetable that plays `table`, with Position at
/// `position`, its levels built.
fn shown(table: Builtin, position: f32) -> (Controller, ModuleId, FaceValue) {
    let (mut controller, id) = one(&WAVETABLE);
    let slot = data_index!(WAVETABLE, "table");
    controller.set_data(id, slot, SlotData::Builtin(table)).unwrap();
    controller
        .set_param(id, param_index!(WAVETABLE, "position"), position)
        .unwrap();
    controller.build_levels_now().unwrap();
    let value = value_of(&controller, id);
    (controller, id, value)
}

/// The face's value for module `id` as it is now.
fn value_of(controller: &Controller, id: ModuleId) -> FaceValue {
    value_with(controller, id, controller.graph().node(id).unwrap())
}

/// The face's value for `node`, module `id`, with the table that `tables`
/// plays for it.
fn value_with(tables: &Controller, id: ModuleId, node: &Node) -> FaceValue {
    let (_, face) = node.descriptor.face().expect("a face");
    let mut value = super::super::value(node.descriptor, face, node, ("", ""), None, None);
    put_waves(tables, (id, node, face), &mut value);
    value
}

/// The stack of `value`.
fn stack_of(value: &FaceValue) -> &StackPicture {
    let FacePicture::Wave(picture) = &value.picture else {
        panic!("a wave picture");
    };
    picture.stack.as_ref().expect("a stack")
}

/// Every wave of Basic is drawn, and of a table of 64, eight, with the first
/// and the last among them, each one the table holds.
#[test]
fn a_long_table_shows_eight_of_its_waves() {
    let (_, _, basic) = shown(Builtin::Basic, 0.0);
    assert_eq!(stack_of(&basic).waves.len(), 4);
    let (_, _, harmonics) = shown(Builtin::Harmonics, 0.0);
    assert_eq!(stack_of(&harmonics).waves.len(), MOST_WAVES);
    let places = places(64);
    assert_eq!((places[0], places[7]), (0.0, 1.0));
    for place in places {
        assert!((place * 63.0 - (place * 63.0).round()).abs() < 1e-4, "{place}");
    }
    assert_eq!(super::places(1), [0.0]);
}

/// The bright wave is what the module plays: at the last position of Basic,
/// its square, high and then low, and on the faint wave it stands on.
#[test]
fn the_bright_wave_is_the_one_the_table_plays() {
    let (_, _, value) = shown(Builtin::Basic, 1.0);
    let points = &value.curves[0].points;
    assert_eq!(points, stack_of(&value).waves.last().unwrap());
    let middle = value.handles[0].y;
    assert!(points[POINTS / 4][1] > middle && points[POINTS * 3 / 4][1] < middle);
}

/// Between two waves the bright line is their blend, halfway between them
/// in level and in place.
#[test]
fn between_two_waves_the_bright_line_is_the_blend() {
    let (_, _, value) = shown(Builtin::Basic, 0.5);
    let waves = &stack_of(&value).waves;
    for (i, &[x, y]) in value.curves[0].points.iter().enumerate() {
        let half = |axis: usize| (waves[1][i][axis] + waves[2][i][axis]) * 0.5;
        assert!((x - half(0)).abs() < 1e-5 && (y - half(1)).abs() < 1e-5, "{i}");
    }
}

/// The handle goes up as Position rises, as the Up key raises it.
#[test]
fn the_handle_goes_up_as_position_rises() {
    let (_, _, first) = shown(Builtin::Basic, 0.0);
    let (_, _, last) = shown(Builtin::Basic, 1.0);
    assert!(last.handles[0].y > first.handles[0].y);
    assert!(first.falls.is_empty());
}

/// The words name the table and count the wave at Position from 1, on the
/// face and in the spoken line.
#[test]
fn the_words_name_the_table_and_the_wave() {
    let (_, _, value) = shown(Builtin::Harmonics, 0.37);
    let stack = stack_of(&value);
    assert_eq!(
        (stack.name.as_str(), stack.words.as_str()),
        ("Harmonics", "Wave 24.3 of 64")
    );
    assert_eq!(
        value.line,
        "Wavetable waveform. Position 0.37. Harmonics, wave 24.3 of 64."
    );
}

/// The number has a decimal between two waves, and none on a wave, also
/// where Position cannot hold the wave's place exactly.
#[test]
fn the_words_count_between_two_waves() {
    let words = |table, position| stack_of(&shown(table, position).2).words.clone();
    assert_eq!(words(Builtin::Basic, 0.5), "Wave 2.5 of 4");
    assert_eq!(words(Builtin::Basic, 1.0 / 3.0), "Wave 2 of 4");
    assert_eq!(words(Builtin::Basic, 1.0), "Wave 4 of 4");
    assert_eq!(words(Builtin::Harmonics, 0.4), "Wave 26.2 of 64");
}

/// A new table changes the picture's key, so the face is drawn again.
#[test]
fn a_new_table_is_a_new_picture() {
    let (mut controller, id, before) = shown(Builtin::Harmonics, 0.0);
    let slot = data_index!(WAVETABLE, "table");
    controller
        .set_data(id, slot, SlotData::Builtin(Builtin::PulseWidth))
        .unwrap();
    controller.build_levels_now().unwrap();
    assert_ne!(value_of(&controller, id).key, before.key);
}

/// The wave at a modulated Position is drawn at its own place, and none is
/// drawn while Position plays as it is set.
#[test]
fn a_modulated_position_draws_its_own_wave() {
    let (controller, id, _) = shown(Builtin::Basic, 0.0);
    let node = controller.graph().node(id).unwrap();
    let (_, face) = node.descriptor.face().unwrap();
    let FaceDraw::Waveform(draw) = face.draws else {
        panic!("a waveform face");
    };
    let spec = draw.stack.expect("a stack");
    let mut live = node.params.clone();
    assert!(live_points(&controller, (id, node), &spec, &live).is_empty());
    live[param_index!(WAVETABLE, "position")] = 1.0;
    let (_, _, last) = shown(Builtin::Basic, 1.0);
    assert_eq!(
        live_points(&controller, (id, node), &spec, &live),
        last.curves[0].points
    );
}

/// A waveform face that draws one cycle has no stack.
#[test]
fn a_cycle_has_no_stack() {
    let (controller, id) = one(&LFO);
    let FacePicture::Wave(picture) = value_of(&controller, id).picture else {
        panic!("a wave picture");
    };
    assert!(picture.stack.is_none());
}

/// While the module plays no table yet, the face has its handle and no wave:
/// a line would say what does not sound. The built-in tables are built once
/// for the process, so another test can have built this module's already. The
/// face reads a controller with no table instead.
#[test]
fn before_its_table_is_built_the_face_has_no_wave() {
    let (controller, id) = one(&WAVETABLE);
    let (no_table, _) = one(&REMAP);
    assert!(no_table.playing_table(id, data_index!(WAVETABLE, "table")).is_none());
    let value = value_with(&no_table, id, controller.graph().node(id).unwrap());
    assert!(value.curves[0].points.is_empty(), "{:?}", value.curves[0].points);
    assert!(stack_of(&value).waves.is_empty());
    assert_eq!(value.handles.len(), 1);
}
