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
    let value = value(&OSCILLATOR, face, &node, ("C4, E4, G4", ""), None, None);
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
    let value = value(&OSCILLATOR, face, &node(&OSCILLATOR, &[]), ("", ""), None, None);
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
        ("", ""),
        None,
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
    let value = value(&LFO, face, &node, ("", ""), None, None);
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
    let value = value(&LFO, face, &node, ("", ""), Some(&captured), None);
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
        value(&LFO, lfo, &node(&LFO, &[]), ("", ""), None, None).line,
        "LFO waveform, Sine shape. Rate 1.00 Hz, amount +1.00, offset +0.00, skew +0%."
    );
    let (_, sine) = face(&OSCILLATOR);
    assert_eq!(
        value(
            &OSCILLATOR,
            sine,
            &node(&OSCILLATOR, &[]),
            ("C4, E4, G4", ""),
            None,
            None
        )
        .line,
        "Oscillator waveform, Sine shape. C4, E4, G4."
    );
}

/// A waveform face on screen reads its phase as a light drawn at its
/// brightness, not as a readout, so with reduced motion its dot steps every
/// 250 ms as such a light does (module-faces.md, The Waveform face,
/// Reduced motion).
#[test]
fn a_waveforms_dot_is_read_as_a_stepping_light() {
    use crate::Message;
    use kudelma_canvas::CanvasEvent;
    for descriptor in [&LFO, &kudelma_modules::phase::MIRROR] {
        let mut app = crate::tests::app();
        let id = app.session.controller.add_module(descriptor).unwrap();
        app.commit();
        let (widget, face) = face(descriptor);
        let phase = face.reads.iter().position(|&read| read == "phase_now");
        let phase = phase.expect("the dot's phase");
        let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![id.0])));
        app.process(480);
        let watch = app.watched_lights().expect("the face's read is on screen");
        let dot: Vec<_> = watch
            .lights
            .iter()
            .filter(|entry| entry.light == (id.0, widget, phase))
            .collect();
        let name = descriptor.name;
        assert_eq!(dot.len(), 1, "{name}: the phase read");
        assert!(
            dot[0].readout.is_none(),
            "{name}: drawn as a light, which reduced motion steps"
        );
        let _ = app.send(Message::Lights(watch.read()));
        let live = app
            .session
            .values
            .contour_live(id.0, widget)
            .copied()
            .unwrap_or_default();
        assert!(live.dots[0].is_some(), "{name}: the dot rides the line");
    }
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
    let drawn = value(&LFO, face, &node, ("", ""), Some(&captured), None).curves[0]
        .points
        .clone();
    assert_eq!(drawn.first(), Some(&[0.0, 0.5]), "phase 0.5 at the left");
    assert!(drawn.windows(2).all(|p| p[0][0] <= p[1][0]), "left to right: {drawn:?}");
}

/// The Wavetable shape draws its table at once, with its dot and its Skew
/// handle, and captures nothing: a cycle that lasts days would leave the
/// face empty.
#[test]
fn a_wavetable_draws_at_once() {
    let (widget, face) = face(&LFO);
    let node = node(&LFO, &[("shape", 5.0), ("rate_mode", 1.0), ("time", 604_800.0)]);
    let drawn = value(&LFO, face, &node, ("", ""), None, None);
    // Basic's first frame is a sine.
    let points = &drawn.curves[0].points;
    assert!((points[POINTS / 4][1] - 1.0).abs() < 1e-3, "{:?}", points[POINTS / 4]);
    assert!(drawn.handles.iter().all(|handle| handle.shown));
    let mut readings = FaceReadings::default();
    readings.reads.insert((1, widget, 0), 0.25);
    let dot = live(ModuleId(1), widget, face, &node, &readings, None).dots[0].expect("a dot");
    assert!((dot[1] - 1.0).abs() < 1e-3, "{dot:?}");
    let mut app = crate::tests::app();
    let lfo = app.session.controller.add_module(&LFO).unwrap();
    let shape = LFO.param_index("shape").unwrap();
    app.session.controller.set_param(lfo, shape, 5.0).unwrap();
    assert!(crate::wave_capture::wave_sources(&app.session.controller, &[lfo.0]).is_empty());
}

/// In Time the face writes how far into the wave it is, once the phase is
/// read, and the whole line says it. The description, which the reader gets
/// on focus, leaves it out, since it moves by itself.
#[test]
fn a_wave_in_time_says_where_it_is() {
    let mut app = crate::tests::app();
    let lfo = app.session.controller.add_module(&LFO).unwrap();
    for (name, value) in [("rate_mode", 1.0), ("time", 10_800.0)] {
        let index = LFO.param_index(name).unwrap();
        app.session.controller.set_param(lfo, index, value).unwrap();
    }
    app.commit();
    let (widget, face) = face(&LFO);
    let controller = &app.session.controller;
    let node = controller.graph().node(lfo).unwrap();
    let mut readings = FaceReadings::default();
    let of = (lfo, node, widget, face);
    assert_eq!(place(controller, of, &readings), "", "before the first reading");
    readings.reads.insert((lfo.0, widget, 0), 0.401);
    let words = place(controller, of, &readings);
    assert_eq!(words, "1 h 12 min into 3 h");
    let drawn = value(&LFO, face, node, ("", &words), None, None);
    let FacePicture::Wave(picture) = &drawn.picture else {
        panic!("not a wave picture");
    };
    assert_eq!(picture.place, words);
    assert!(!drawn.line.contains("into"), "{}", drawn.line);
}

/// On the Wavetable shape with nothing patched, the description names the table and does not say it follows the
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
    let value = value(d, face, &node(d, params), (words, ""), None, None);
    let FacePicture::Wave(picture) = &value.picture else {
        panic!("not a wave picture");
    };
    let picture = picture.clone();
    (value, picture)
}

/// The Subharmonic draws the sub tone and the input on one axis, and both go
/// from edge to edge, with the handle where the input's first cycle ends
/// (module-faces.md, Waveform, The Subharmonic).
#[test]
fn the_subharmonics_waves_fill_the_width() {
    let (value, picture) = drawn(&SUBHARMONIC, &[("division", 3.0)], "Division 3");
    assert!((value.handles[0].x - 1.0 / 3.0).abs() < 1e-6);
    let points = &value.curves[0].points;
    assert_eq!((points[0][0], points[points.len() - 1][0]), (0.0, 1.0));
    assert_eq!(picture.under.len(), value.curves[0].points.len());
    assert_eq!(picture.marks, [WaveMark::Sideways]);
    assert!(picture.words_left && picture.notes == "Division 3");
    assert!(
        value.parts.iter().any(|part| part == "Division 3."),
        "{:?}",
        value.parts
    );
}

/// A modulated Division dashes the input at the value now, since the sub tone
/// looks the same at each: four cycles where the set value has two.
#[test]
fn a_modulated_division_is_a_different_wave() {
    let (_, spec) = face(&SUBHARMONIC);
    let FaceDraw::Waveform(draw) = spec.draws else {
        panic!("not a waveform");
    };
    let (two, four) = (node(&SUBHARMONIC, &[]), node(&SUBHARMONIC, &[("division", 4.0)]));
    assert!(live_points(draw, &two, &two.params, None).is_empty());
    let rises = |points: &[[f32; 2]]| points.windows(2).filter(|w| w[0][1] < 0.5 && w[1][1] >= 0.5).count();
    let (more, fewer) = (
        live_points(draw, &two, &four.params, None),
        live_points(draw, &four, &two.params, None),
    );
    assert_eq!((rises(&more), rises(&fewer)), (3, 1), "after the rise at the left edge");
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

/// A pattern of `count` partials, each at full level.
fn full(count: usize) -> Arc<Pattern> {
    use kudelma_core::{Lane, Step};
    let step = Step {
        value: 1.0,
        ..Step::DEFAULT
    };
    Arc::new(Pattern::new(vec![Lane::Steps(vec![step; count])], Vec::new()).0)
}

/// A drawn wave is made from the slot's pattern, and from a stroke's newest
/// one before the engine has it.
#[test]
fn a_drawn_wave_follows_the_stroke() {
    use kudelma_modules::osc::ADDITIVE;
    let (_, face) = face(&ADDITIVE);
    let node = node(&ADDITIVE, &[]);
    let points = |newest: Option<&Arc<Pattern>>| {
        value(&ADDITIVE, face, &node, ("", ""), None, newest).curves[0]
            .points
            .clone()
    };
    let still = points(None);
    assert_eq!(still.len(), 513, "eight points for each cycle of the 64th partial");
    let sine = points(Some(&full(1)));
    assert_ne!(sine, still);
    let quarter = sine[128][1];
    let expected = (1.25 - std::f32::consts::FRAC_2_PI) / 2.5;
    assert!((quarter - expected).abs() < 1e-4, "{quarter}");
}

/// A drawn wave louder than the axis is drawn smaller, so its peak is on the
/// edge and none of it is cut, and the spoken line says so. One that fits
/// keeps its size, and says nothing.
#[test]
fn a_loud_drawn_wave_is_drawn_to_fit() {
    use kudelma_modules::osc::ADDITIVE;
    let (_, face) = face(&ADDITIVE);
    let node = node(&ADDITIVE, &[]);
    let drawn = |newest: Option<&Arc<Pattern>>| {
        let value = value(&ADDITIVE, face, &node, ("", ""), None, newest);
        let heights = value.curves[0].points.iter().map(|[_, y]| *y);
        let (low, high) = heights.fold((1.0_f32, 0.0_f32), |(low, high), y| (low.min(y), high.max(y)));
        (value.line, low, high)
    };
    let (line, low, high) = drawn(None);
    assert!(!line.contains(TO_FIT), "the default fits: {line}");
    assert!(low > 0.0 && high < 1.0, "{low} to {high}");
    let (line, low, high) = drawn(Some(&full(16)));
    assert!(line.ends_with(TO_FIT), "{line}");
    assert!(
        (0.0..1e-6).contains(&low) && (1.0 - 1e-6..=1.0).contains(&high),
        "{low} to {high}"
    );
}

/// The face has a row of words in Time and on the Wavetable shape only, so
/// the plot has the well's height at the defaults (module-faces.md, The row
/// of words).
#[test]
fn the_lfo_has_a_row_only_while_it_has_words() {
    let (_, face) = face(&LFO);
    let rows = |params: &[(&str, f32)]| crate::faces::view(&LFO, face, 19, 6, &node(&LFO, params).params).readout_rows;
    assert_eq!(rows(&[]), 0, "Hertz, Sine");
    assert_eq!(rows(&[("rate_mode", 2.0)]), 0, "Notes");
    assert_eq!(rows(&[("rate_mode", 1.0)]), 1, "Time");
    assert_eq!(rows(&[("shape", 5.0)]), 1, "Wavetable");
}

/// The longest place and the longest table name stand in one row with room
/// between them, at the label size and at each half size text is drawn in.
#[test]
fn the_longest_words_fit_in_the_row() {
    let places = ["23 h 58 min into 23 h 59 min", "Place from the Phase input"];
    let names = [
        "Basic · triangle → ramp",
        "Harmonics · 62 → 63",
        "Pulse width · 62 → 63",
    ];
    let padding = kudelma_style::DARK.faces.well.padding;
    let row = 19.0 * kudelma_canvas::GRID - 2.0 * padding;
    let label = kudelma_style::DARK.canvas.text.label;
    for zoom in [kudelma_canvas::READABLE_ZOOM, 0.82, 1.0, 1.5, 2.0] {
        let size = (label * zoom * 2.0).round() / 2.0;
        for (place, name) in places.iter().flat_map(|place| names.map(|name| (place, name))) {
            let used = (kudelma_canvas::text_width(place, size) + kudelma_canvas::text_width(name, size)) / zoom;
            assert!(used + 2.0 * padding <= row, "{name} at {zoom}: {used} of {row}");
        }
    }
}

/// Phase Mirror's whole line says the phase in and out as the module reads
/// them, after its Turn; the LFO's, a cycle, says neither.
#[test]
fn phase_mirror_says_its_phase_in_and_out() {
    use kudelma_modules::phase::MIRROR;
    let (widget, mirror) = face(&MIRROR);
    assert_eq!(
        value(&MIRROR, mirror, &node(&MIRROR, &[]), ("", ""), None, None).line,
        "Phase Mirror waveform. Turn 50%."
    );
    let mut readings = FaceReadings::default();
    assert_eq!(now_words(ModuleId(1), widget, mirror, &readings), None, "no reading");
    readings.reads.insert((1, widget, 0), 0.37);
    readings.reads.insert((1, widget, 1), 0.74);
    assert_eq!(
        now_words(ModuleId(1), widget, mirror, &readings).as_deref(),
        Some("Input 0.37, output 0.74.")
    );
    let (widget, lfo) = face(&LFO);
    assert_eq!(now_words(ModuleId(1), widget, lfo, &readings), None, "a cycle");
}

/// With the phase in and out read, what focus says of Phase Mirror is its
/// Turn alone, so nothing is said again as the phase moves; S says both.
#[test]
fn only_s_says_the_phase_in_and_out() {
    use kudelma_modules::phase::MIRROR;
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&MIRROR).unwrap();
    app.commit();
    let (widget, _) = face(&MIRROR);
    app.session.lights.insert((id.0, widget, 0), 0.37);
    app.session.lights.insert((id.0, widget, 1), 0.74);
    assert_eq!(
        app.face_line(id.0, widget).as_deref(),
        Some("Phase Mirror waveform. Turn 50%. Input 0.37, output 0.74.")
    );
    app.refresh_values();
    let text = app.session.values.face_text(id.0, widget).expect("a description");
    assert!(text.contains("Turn 50%.") && !text.contains("Input"), "{text}");
}
