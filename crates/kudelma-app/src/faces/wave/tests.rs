//! Tests of the waveform face.

use super::*;
use crate::faces::tests::one;
use kudelma_core::{Handle, ModuleDescriptor};
use kudelma_modules::distort::reducer::REDUCER;
use kudelma_modules::fx::subharmonic::SUBHARMONIC;
use kudelma_modules::lfo::LFO;
use kudelma_modules::osc::OSCILLATOR;

/// `d`'s node with its defaults, and then `params` set.
fn node(d: &'static ModuleDescriptor, params: &[(&str, f32)]) -> Node {
    let (controller, id) = one(d);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        let index = d.param_index(name).unwrap();
        node.params[index] = value;
    }
    node
}

/// `d`'s face and its widget index.
fn face(d: &'static ModuleDescriptor) -> (usize, &'static FaceSpec) {
    d.face().expect("a face")
}

/// Readings of module 1's voices at `pitches`, for the face at `widget`.
fn voice_readings(widget: usize, pitches: &[f32]) -> FaceReadings {
    let mut readings = FaceReadings::default();
    readings
        .reads
        .insert((1, widget, VOICE_READS + MAX_VOICE_VALUES), pitches.len() as f32);
    for (voice, pitch) in pitches.iter().enumerate() {
        readings.reads.insert((1, widget, VOICE_READS + voice), *pitch);
    }
    readings
}

/// A semitone in pitch units.
const SEMITONE: f32 = 0.1 / 12.0;

/// The notes are named with the shared note names, rounded to the
/// semitone, in voice order (module-faces.md, Waveform).
#[test]
fn the_notes_name_each_voice() {
    assert_eq!(note_words(&[0.0, 4.0 * SEMITONE, 7.0 * SEMITONE]), "C4, E4, G4");
    // A few cents off still names the nearest note.
    assert_eq!(note_words(&[0.1 + 0.2 * SEMITONE]), "C5");
    assert_eq!(note_words(&[]), "");
}

/// Past four notes the rest are counted.
#[test]
fn past_four_notes_the_rest_are_counted() {
    let six: Vec<f32> = (0..6).map(|n| n as f32 * SEMITONE).collect();
    assert_eq!(note_words(&six), "C4, C#4, D4, D#4 +2");
}

/// The oscillator's face reads its voices' notes, and a voice with no
/// note of its own, as while a phase cable drives the wave, names none.
#[test]
fn the_notes_come_from_the_voice_reads() {
    let (widget, face) = face(&OSCILLATOR);
    let readings = voice_readings(widget, &[0.0, 4.0 * SEMITONE]);
    assert_eq!(notes(ModuleId(1), widget, face, &OSCILLATOR, &readings), "C4, E4");
    let cabled = voice_readings(widget, &[f32::NAN]);
    assert_eq!(notes(ModuleId(1), widget, face, &OSCILLATOR, &cabled), "");
    assert_eq!(
        notes(ModuleId(1), widget, face, &OSCILLATOR, &FaceReadings::default()),
        ""
    );
}

/// The oscillator's line names the module and its notes; it has no dot.
#[test]
fn the_oscillator_says_its_notes_and_stands_still() {
    let (widget, face) = face(&OSCILLATOR);
    let node = node(&OSCILLATOR, &[]);
    let value = value(&OSCILLATOR, face, &node, "C4, E4, G4", None);
    assert!(value.line.ends_with("C4, E4, G4."), "{}", value.line);
    let FacePicture::Wave(picture) = &value.picture else {
        panic!("not a wave picture");
    };
    assert_eq!(picture.notes, "C4, E4, G4");
    let live = live(ModuleId(1), widget, face, &node, &FaceReadings::default(), None);
    assert!(!live.any());
}

/// The sine's picture is one cycle across the face: its peak at a quarter,
/// at the top of the axis.
#[test]
fn the_picture_is_one_cycle() {
    let (_, face) = face(&OSCILLATOR);
    let value = value(&OSCILLATOR, face, &node(&OSCILLATOR, &[]), "", None);
    let points = &value.curves[0].points;
    assert_eq!(points.len(), POINTS + 1);
    let top = points.iter().max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
    assert!((top[0] - 0.25).abs() < 0.01, "{top:?}");
    assert!((top[1] - 1.0).abs() < 1e-3, "{top:?}");
}

/// The Pulse's Width handle stands on its falling edge and moves sideways.
#[test]
fn the_pulse_width_is_a_sideways_handle() {
    let (_, face) = face(&OSCILLATOR);
    assert_eq!(face.handles, &[Handle::along("width")]);
    let value = value(
        &OSCILLATOR,
        face,
        &node(&OSCILLATOR, &[("shape", 3.0), ("width", 0.3)]),
        "",
        None,
    );
    assert!((value.handles[0].x - 0.3).abs() < 1e-6);
    assert!((value.handles[0].y - 0.5).abs() < 1e-6);
    let FacePicture::Wave(picture) = &value.picture else {
        panic!("not a wave picture");
    };
    assert_eq!(picture.marks, [WaveMark::Sideways]);
    assert_eq!(picture.top, None);
}

/// The LFO's handles: Offset on the centre line at the left, Amount on the
/// top at the right with a guide, Skew sideways on the peak. Tab meets them
/// in that order.
#[test]
fn the_lfo_handles_stand_on_offset_amount_and_skew() {
    let (_, face) = face(&LFO);
    let node = node(&LFO, &[("amount", 0.5), ("offset", 0.25), ("skew", 0.5)]);
    let value = value(&LFO, face, &node, "", None);
    let [offset, amount, skew] = [&value.handles[0], &value.handles[1], &value.handles[2]];
    assert_eq!(offset.x, 0.0);
    assert!((offset.y - 0.625).abs() < 1e-6, "{offset:?}");
    assert_eq!(amount.x, 1.0);
    assert!((amount.y - 0.875).abs() < 1e-6, "{amount:?}");
    // From the trough at 0.75, the peak moves three quarters of the way on.
    assert!((skew.x - 0.5).abs() < 1e-3, "{skew:?}");
    let FacePicture::Wave(picture) = &value.picture else {
        panic!("not a wave picture");
    };
    assert_eq!(picture.marks, [WaveMark::Level, WaveMark::Level, WaveMark::Sideways]);
    assert_eq!(picture.top, Some(amount.y));
    assert!(value.line.contains("skew +50%"), "{}", value.line);
}

/// The LFO's dot rides the drawn cycle at the phase it reads, and there is
/// none before the first reading.
#[test]
fn the_lfo_dot_rides_the_wave() {
    let (widget, face) = face(&LFO);
    let node = node(&LFO, &[]);
    let none = live(ModuleId(1), widget, face, &node, &FaceReadings::default(), None);
    assert!(!none.any());
    let mut readings = FaceReadings::default();
    readings.reads.insert((1, widget, 0), 0.25);
    let live = live(ModuleId(1), widget, face, &node, &readings, None);
    let [x, y] = live.dots[0].expect("a dot");
    assert!((x - 0.25).abs() < 1e-6);
    // The sine's peak at the top of the axis.
    assert!((y - 1.0).abs() < 1e-3, "{y}");
}

/// A captured cycle replaces the drawn one, and the dot rides it.
#[test]
fn a_captured_cycle_replaces_the_drawn_one() {
    let (widget, face) = face(&LFO);
    let node = node(&LFO, &[]);
    let captured: Vec<[f32; 2]> = (0..=4).map(|i| [i as f32 / 4.0, 0.5]).collect();
    let value = value(&LFO, face, &node, "", Some(&captured));
    assert_eq!(value.curves[0].points, captured);
    let mut readings = FaceReadings::default();
    readings.reads.insert((1, widget, 0), 0.25);
    let live = live(ModuleId(1), widget, face, &node, &readings, Some(&captured));
    assert_eq!(live.dots[0], Some([0.25, 0.5]));
}

/// The line names the settings in panel order, then the notes
/// (module-faces.md, The Waveform face, Screen reader).
#[test]
fn the_lines_say_the_settings_then_the_notes() {
    let (_, lfo) = face(&LFO);
    assert_eq!(
        value(&LFO, lfo, &node(&LFO, &[]), "", None).line,
        "LFO waveform, Sine shape. Rate 1.00 Hz, amount +1.00, offset +0.00, skew +0%."
    );
    let (_, sine) = face(&OSCILLATOR);
    assert_eq!(
        value(&OSCILLATOR, sine, &node(&OSCILLATOR, &[]), "C4, E4, G4", None).line,
        "Oscillator waveform, Sine shape. C4, E4, G4."
    );
}

/// An LFO's face on screen reads its phase as a light drawn at its
/// brightness, not as a readout, so with reduced motion its dot steps every
/// 250 ms as such a light does (module-faces.md, The Waveform face,
/// Reduced motion).
#[test]
fn the_lfo_dot_is_read_as_a_stepping_light() {
    use crate::Message;
    use kudelma_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    let lfo = app.session.controller.add_module(&LFO).unwrap();
    app.commit();
    let (widget, _) = face(&LFO);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![lfo.0])));
    app.process(480);
    let watch = app.watched_lights().expect("the face's read is on screen");
    let dot: Vec<_> = watch
        .lights
        .iter()
        .filter(|entry| entry.light == (lfo.0, widget, 0))
        .collect();
    assert_eq!(dot.len(), 1, "the phase read");
    assert!(dot[0].readout.is_none(), "drawn as a light, which reduced motion steps");
    let _ = app.send(Message::Lights(watch.read()));
    let live = app
        .session
        .values
        .contour_live(lfo.0, widget)
        .copied()
        .unwrap_or_default();
    assert!(live.dots[0].is_some(), "the dot rides the wave");
}

/// On a ramp the dot and a captured cycle move with the face's start: the
/// phase 0 is the middle of the face (module-faces.md, The Waveform face).
#[test]
fn on_a_ramp_the_dot_and_the_capture_start_at_the_jump() {
    let (widget, face) = face(&LFO);
    let node = node(&LFO, &[("shape", 2.0)]);
    let mut readings = FaceReadings::default();
    readings.reads.insert((1, widget, 0), 0.0);
    let dot = live(ModuleId(1), widget, face, &node, &readings, None).dots[0].expect("a dot");
    assert!((dot[0] - 0.5).abs() < 1e-6 && (dot[1] - 0.5).abs() < 1e-3, "{dot:?}");
    let captured: Vec<[f32; 2]> = (0..=4).map(|i| [i as f32 / 4.0, i as f32 / 4.0]).collect();
    let drawn = value(&LFO, face, &node, "", Some(&captured)).curves[0].points.clone();
    assert_eq!(drawn.first(), Some(&[0.0, 0.5]), "phase 0.5 at the left");
    assert!(drawn.windows(2).all(|p| p[0][0] <= p[1][0]), "left to right: {drawn:?}");
}

/// The Wavetable shape draws no line, no dot, and no Skew handle until a
/// cycle is captured: a flat line would say it sends 0.
#[test]
fn a_wavetable_draws_nothing_before_its_first_cycle() {
    let (widget, face) = face(&LFO);
    let node = node(&LFO, &[("shape", 5.0)]);
    let drawn = value(&LFO, face, &node, "", None);
    assert!(drawn.curves[0].points.is_empty());
    assert!(!drawn.handles[2].shown, "no Skew handle on an empty plot");
    assert!(
        drawn.handles[0].shown && drawn.handles[1].shown,
        "Offset and Amount stay"
    );
    let mut readings = FaceReadings::default();
    readings.reads.insert((1, widget, 0), 0.25);
    assert!(live(ModuleId(1), widget, face, &node, &readings, None).dots[0].is_none());
}

/// On the Wavetable shape with nothing patched, the LFO captures its own
/// cycle: the description names the table and does not say it follows the
/// Phase input, and the S line names the table too (module-faces.md, The
/// Waveform face, The captured cycle; wavetables.md, The panel).
#[test]
fn an_unpatched_wavetable_names_its_table_and_follows_no_input() {
    let mut app = crate::tests::app();
    let lfo = app.session.controller.add_module(&LFO).unwrap();
    let shape = LFO.param_index("shape").unwrap();
    app.session.controller.set_param(lfo, shape, 5.0).unwrap();
    app.commit();
    let (widget, _) = face(&LFO);
    let cycle: Vec<[f32; 2]> = (0..=4).map(|i| [i as f32 / 4.0, 0.5]).collect();
    app.session.wave_captures.insert((lfo.0, widget), cycle);
    app.refresh_values();
    let text = app
        .session
        .values
        .face_text(lfo.0, widget)
        .expect("a description")
        .to_string();
    assert!(!text.contains(FOLLOWING), "{text}");
    let line = app.face_line(lfo.0, widget).expect("an S line");
    assert!(line.contains("Basic"), "the table's name: {line}");
    assert!(text.contains("Basic"), "the table's name: {text}");
}

/// The wave picture of `d` with `params` set, its value, and `words`.
fn drawn(d: &'static ModuleDescriptor, params: &[(&str, f32)], words: &str) -> (FaceValue, WavePicture) {
    let (_, face) = face(d);
    let value = value(d, face, &node(d, params), words, None);
    let FacePicture::Wave(picture) = &value.picture else {
        panic!("not a wave picture");
    };
    let picture = picture.clone();
    (value, picture)
}

/// The Subharmonic draws the sub tone and the input on one axis, and both
/// stop at the handle, with the tick where the input's first cycle ends
/// (module-faces.md, Waveform, The Subharmonic).
#[test]
fn the_subharmonic_draws_both_waves_to_its_handle() {
    let (value, picture) = drawn(&SUBHARMONIC, &[("division", 3.0)], "Division 3");
    let end = value.handles[0].x;
    let last = value.curves[0].points.last().unwrap();
    assert!((last[0] - end).abs() <= 1.0 / POINTS as f32, "{last:?} {end}");
    assert_eq!(picture.under.len(), value.curves[0].points.len());
    assert!((picture.tick.unwrap() - end / 3.0).abs() < 1e-6);
    assert_eq!(picture.marks, [WaveMark::Sideways]);
    assert!(picture.own_row && picture.notes == "Division 3");
    assert!(
        value.parts.iter().any(|part| part == "Division 3."),
        "{:?}",
        value.parts
    );
}

/// A modulated Division draws its own dashed wave, though the two agree on
/// neither length: a longer line is not the same line.
#[test]
fn a_modulated_division_is_a_different_wave() {
    let (_, spec) = face(&SUBHARMONIC);
    let FaceDraw::Waveform(draw) = spec.draws else {
        panic!("not a waveform");
    };
    let (two, four) = (
        node(&SUBHARMONIC, &[]).params,
        node(&SUBHARMONIC, &[("division", 4.0)]).params,
    );
    assert!(live_points(draw, &two, &two).is_empty());
    assert!(live_points(draw, &two, &four).len() > live_points(draw, &four, &two).len());
}

/// The Subharmonic's row says the sub tone the module found, from the
/// display value the face read, and nothing before the first reading.
#[test]
fn the_subharmonic_names_the_tone_it_found() {
    let (controller, id) = one(&SUBHARMONIC);
    let node = controller.graph().node(id).unwrap();
    let (widget, face) = face(&SUBHARMONIC);
    let mut readings = FaceReadings::default();
    assert_eq!(words(&controller, (id, node, widget, face), &readings), "Division 2");
    readings.reads.insert((id.0, widget, 0), 55.02);
    assert_eq!(
        words(&controller, (id, node, widget, face), &readings),
        "Division 2, sub 55 Hz"
    );
}

/// The Bit Reducer draws its steps over the plain sine, with one round
/// handle that moves both ways.
#[test]
fn the_bit_reducer_has_one_handle_both_ways() {
    let (value, picture) = drawn(&REDUCER, &[], "");
    assert_eq!(face(&REDUCER).1.handles, &[Handle::both("rate", "bits")]);
    assert_eq!(picture.marks, [WaveMark::Both]);
    assert_eq!(value.curves[0].points.len(), POINTS + 1);
    assert_eq!(picture.under.len(), POINTS + 1);
    assert_eq!(picture.tick, None);
}

/// An Oscillator into a Subharmonic on screen: the row's hertz come all the way
/// from the engine's display value, not as a light's 0 to 1. Its sine plays
/// C4, 261.6 Hz, so half of it reads 131 Hz.
#[test]
fn the_subharmonics_row_reads_hertz_from_the_engine() {
    use crate::Message;
    use kudelma_canvas::CanvasEvent;
    use kudelma_core::{InputRef, OutputRef};
    let mut app = crate::tests::app();
    let controller = &mut app.session.controller;
    let sine = controller.add_module(&OSCILLATOR).unwrap();
    let sub = controller.add_module(&SUBHARMONIC).unwrap();
    controller
        .connect(OutputRef { module: sine, port: 0 }, InputRef { module: sub, port: 0 })
        .unwrap();
    app.commit();
    let (widget, _) = face(&SUBHARMONIC);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![sub.0])));
    // Longer than the three cycles the tracker needs to find a period.
    for _ in 0..20 {
        app.process(480);
    }
    let watch = app.watched_lights().expect("the face's read is on screen");
    let _ = app.send(Message::Lights(watch.read()));
    let value = app.session.values.get(sub.0, widget).and_then(|v| v.face.as_ref());
    let Some(FacePicture::Wave(picture)) = value.map(|face| &face.picture) else {
        panic!("not a wave picture");
    };
    assert_eq!(picture.notes, "Division 2, sub 131 Hz");
}

/// The words under each of these faces fit their row at every end of their
/// settings, so no unit is cut off (module-faces.md, The Waveform face).
#[test]
fn a_faces_own_words_fit_their_row() {
    let grid = kudelma_style::DARK.canvas.tile.grid;
    for d in [&REDUCER, &SUBHARMONIC] {
        let (index, spec) = face(d);
        let FaceDraw::Waveform(WaveformDraw { words: Some(words), .. }) = spec.draws else {
            panic!("{} has words", d.id);
        };
        let params: Vec<f32> = d.params.iter().map(|p| p.max).collect();
        let (width, height) = d.widget_size(&d.panel.widgets[index]);
        let rect = kudelma_ui_core::Rect::new(
            kudelma_ui_core::Point::new(0.0, 0.0),
            kudelma_ui_core::Size::new(f32::from(width) * grid, f32::from(height) * grid),
        );
        let view = crate::faces::view(d, spec, width, height, &params);
        let row = kudelma_canvas::FaceLayout::new(rect, &view).readouts.expect("a row");
        let text = words(&kudelma_core::PanelRead {
            data: &[],
            displays: &vec![2_000.0; d.displays.len()],
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        });
        let wide = kudelma_canvas::text_width(&text, crate::faces::LABEL_SIZE);
        assert!(wide <= row.width, "{text:?}: {wide} px in {} px", row.width);
    }
}

/// The Subharmonic's handle stands on its wave's end at every Division,
/// also at 8: the scale leaves it room inside the plot (module-faces.md, The Waveform face).
#[test]
fn the_subharmonics_handle_stands_on_the_waves_end() {
    let (index, spec) = face(&SUBHARMONIC);
    let FaceDraw::Waveform(draw) = spec.draws else {
        panic!("a waveform");
    };
    let grid = kudelma_style::DARK.canvas.tile.grid;
    let (width, height) = SUBHARMONIC.widget_size(&SUBHARMONIC.panel.widgets[index]);
    let rect = kudelma_ui_core::Rect::new(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui_core::Size::new(f32::from(width) * grid, f32::from(height) * grid),
    );
    let mut params: Vec<f32> = SUBHARMONIC.params.iter().map(|p| p.default).collect();
    let view = crate::faces::view(&SUBHARMONIC, spec, width, height, &params);
    let layout = kudelma_canvas::FaceLayout::new(rect, &view);
    for division in 2..=8 {
        params[SUBHARMONIC.param_index("division").unwrap()] = division as f32;
        let [x, _] = (draw.handle)(&params, 0);
        let place = kudelma_canvas::HandlePlace {
            x,
            y: 0.5,
            shown: true,
            ..Default::default()
        };
        assert!(
            (layout.handle_centre(place).x - layout.at(x, 0.5).x).abs() < 1e-3,
            "Division {division}"
        );
    }
}

/// The Bit Reducer's face says that its steps are drawn coarser than they
/// sound, in its hover text and its spoken description, and the
/// Subharmonic's, which draws to scale, says no such thing (module-faces.md,
/// The Waveform face, The Bit Reducer).
#[test]
fn the_bit_reducer_says_how_its_steps_are_drawn() {
    let mut app = crate::tests::app();
    for (d, noted) in [(&REDUCER, true), (&SUBHARMONIC, false)] {
        let id = app.session.controller.add_module(d).unwrap();
        app.commit();
        let (widget, spec) = face(d);
        let FaceDraw::Waveform(draw) = spec.draws else {
            panic!("a waveform");
        };
        assert_eq!(draw.note.is_some(), noted, "{}", d.id);
        let hover = &app.session.scene.module(id.0).unwrap().panel.widgets[widget].hover;
        assert_eq!(hover.description, draw.note.unwrap_or(""), "{}", d.id);
        let said = app.session.values.face_text(id.0, widget).expect("its spoken text");
        assert_eq!(said.contains("drawn coarser than they sound"), noted, "{}", d.id);
    }
}
