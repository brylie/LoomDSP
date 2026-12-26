use super::*;
use kudelma_core::{output, param};
use kudelma_modules::logic::{FROM_BITS, LOGIC, STATE_MACHINE, STEP_SELECT, TO_BITS};
use kudelma_modules::note::NOTE_VALUES;
use kudelma_modules::route::{DISTRIBUTOR, SELECTOR};

/// A new app with `descriptor` added, the module's id, and the index of
/// its face widget.
fn with_face(descriptor: &'static ModuleDescriptor) -> (crate::App, ModuleId, usize) {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(descriptor).unwrap();
    let widget = descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .expect("a lamp column");
    (app, id, widget)
}

/// Readings in which the face read `values`, in its read order.
fn readings(id: ModuleId, widget: usize, values: &[f32]) -> FaceReadings {
    let mut readings = FaceReadings::default();
    for (read, value) in values.iter().enumerate() {
        readings.reads.insert((id.0, widget, read), *value);
    }
    readings
}

/// The column's live part and its words for `values` read.
fn live_and_words(app: &crate::App, id: ModuleId, widget: usize, values: &[f32]) -> (LampsLive, String) {
    let node = app.session.controller.graph().node(id).unwrap();
    let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
    let live = live(id, widget, face, node, &readings(id, widget, values));
    let words = live_words(node.descriptor, face, &live);
    (live, words)
}

/// The cells lit, from 0.
fn lit(live: &LampsLive) -> Vec<usize> {
    live.lit().collect()
}

/// A port read counts from 1, and only a port in use names a cell.
#[test]
fn a_port_counts_from_one() {
    assert_eq!(cell(0.0, 4), None);
    assert_eq!(cell(1.0, 4), Some(0));
    assert_eq!(cell(4.0, 4), Some(3));
    assert_eq!(cell(5.0, 4), None);
}

/// Step Select lights exactly the cell of the step that is high, and none
/// while not enabled, with its own words for each (module-faces.md, The
/// lamp column).
#[test]
fn step_select_lights_its_step_and_none_while_off() {
    let (app, id, widget) = with_face(&STEP_SELECT);
    for step in 1..=4 {
        let (live, words) = live_and_words(&app, id, widget, &[step as f32]);
        assert_eq!(lit(&live), [step - 1]);
        assert_eq!(live.fills[step - 1], 1.0);
        assert_eq!(words, format!("Gate {step} high."));
    }
    let (live, words) = live_and_words(&app, id, widget, &[0.0]);
    assert!(lit(&live).is_empty());
    assert_eq!(words, "Off: Enable is low.");
}

/// The picture has a cell for each step in use, and its rows are the
/// eight gates at every count, so the tile never changes size.
#[test]
fn the_cells_follow_the_count_and_the_rows_do_not() {
    let (mut app, id, _) = with_face(&STEP_SELECT);
    let face = STEP_SELECT.face().unwrap().1;
    for steps in [2.0, 4.0, 8.0] {
        let c = &mut app.session.controller;
        c.set(id, param!(STEP_SELECT, "steps"), steps).unwrap();
        let node = app.session.controller.graph().node(id).unwrap();
        let FacePicture::Lamps(picture) = value(&STEP_SELECT, face, node, &|_| true).picture else {
            panic!("a lamp picture");
        };
        assert_eq!(picture.cells, steps as usize);
        assert_eq!(picture.rows, 8);
    }
}

/// A port past the set count lights, as when modulation raises Steps
/// above the set 2 and the module routes gate 5, and the words name it:
/// the column never hides a port in use (module-faces.md, Past the
/// count). A read past every row still lights nothing.
#[test]
fn a_port_past_the_set_count_lights_and_is_named() {
    let (mut app, id, widget) = with_face(&STEP_SELECT);
    let c = &mut app.session.controller;
    c.set(id, param!(STEP_SELECT, "steps"), 2.0).unwrap();
    let (live, words) = live_and_words(&app, id, widget, &[5.0]);
    assert_eq!(lit(&live), [4]);
    assert_eq!(words, "Gate 5 high.");
    let (live, _) = live_and_words(&app, id, widget, &[9.0]);
    assert!(lit(&live).is_empty());
}

/// The Selector lights its pick whole when no fade runs, and during a
/// fade lights the pick by how far the fade has gone and the input it
/// leaves by the rest, saying which way it fades.
#[test]
fn a_selector_fade_lights_two_cells_in_part() {
    let (app, id, widget) = with_face(&SELECTOR);
    let (live, words) = live_and_words(&app, id, widget, &[2.0, 0.0, 1.0]);
    assert_eq!(lit(&live), [1]);
    assert_eq!(words, "In 2 passes.");
    let (live, words) = live_and_words(&app, id, widget, &[2.0, 1.0, 0.3]);
    assert_eq!(lit(&live), [0, 1]);
    assert!((live.fills[1] - 0.3).abs() < 1e-6 && (live.fills[0] - 0.7).abs() < 1e-6);
    assert_eq!(words, "Fading from In 1 to In 2.");
}

/// The Distributor's column speaks of its outputs.
#[test]
fn a_distributor_names_its_outputs() {
    let (app, id, widget) = with_face(&DISTRIBUTOR);
    let (_, words) = live_and_words(&app, id, widget, &[3.0, 0.0, 1.0]);
    assert_eq!(words, "Out 3 gets the input.");
    let (_, words) = live_and_words(&app, id, widget, &[3.0, 1.0, 0.5]);
    assert_eq!(words, "Fading from Out 1 to Out 3.");
}

/// The still words carry the face's name, its mode, and the count: "4
/// inputs." with the Selector at its defaults.
#[test]
fn the_still_words_name_the_mode_and_the_count() {
    let (app, id, _) = with_face(&SELECTOR);
    let node = app.session.controller.graph().node(id).unwrap();
    let face = SELECTOR.face().unwrap().1;
    let value = value(&SELECTOR, face, node, &|_| true);
    assert_eq!(value.line, "Selector lamp column, Step mode. 4 inputs.");
}

/// Number to Bits at code 5 lights bits 1 and 3 only, and says the code
/// and the bits (module-faces.md, The lamp column, Lit by a mask).
#[test]
fn number_to_bits_lights_the_bits_of_its_code() {
    let (app, id, widget) = with_face(&TO_BITS);
    let (live, words) = live_and_words(&app, id, widget, &[5.0]);
    assert_eq!(lit(&live), [0, 2]);
    assert_eq!(live.now, None);
    assert_eq!(words, "Code 5: bits 1 and 3 high.");
    let (live, words) = live_and_words(&app, id, widget, &[0.0]);
    assert!(lit(&live).is_empty());
    assert_eq!(words, "Code 0: no bits high.");
    let (_, words) = live_and_words(&app, id, widget, &[4.0]);
    assert_eq!(words, "Code 4: bit 3 high.");
    let (_, words) = live_and_words(&app, id, widget, &[7.0]);
    assert_eq!(words, "Code 7: bits 1, 2 and 3 high.");
}

/// With Bits at 3 the column draws 3 cells over all 8 rows, so the tile
/// keeps its size. A high bit past the count, as when modulation raises
/// Bits, still lights its cell, and the words name it.
#[test]
fn a_high_bit_past_the_count_still_lights() {
    let (mut app, id, widget) = with_face(&TO_BITS);
    let c = &mut app.session.controller;
    c.set(id, param!(TO_BITS, "bits"), 3.0).unwrap();
    let node = app.session.controller.graph().node(id).unwrap();
    let face = TO_BITS.face().unwrap().1;
    let FacePicture::Lamps(picture) = value(&TO_BITS, face, node, &|_| true).picture else {
        panic!("a lamp picture");
    };
    assert_eq!((picture.cells, picture.rows), (3, 8));
    let (live, words) = live_and_words(&app, id, widget, &[40.0]);
    assert_eq!(lit(&live), [3, 5]);
    assert_eq!(words, "Code 40: bits 4 and 6 high.");
}

/// Notes to Gates holding C, E and G lights those three keys and no others,
/// and the spoken line names them, commas between, so a screen reader
/// pauses; with nothing held it says so (module-faces.md, The lamp column,
/// Keys; modulation-sources.md, Note values).
#[test]
fn the_words_name_the_notes() {
    let (app, id, widget) = with_face(&NOTE_VALUES);
    let c_e_g = f32::from(1_u16 | 1 << 4 | 1 << 7);
    let (live, words) = live_and_words(&app, id, widget, &[c_e_g]);
    assert_eq!(lit(&live), [0, 4, 7]);
    assert_eq!(words, "Held: C, E, G.");
    assert_eq!(live_and_words(&app, id, widget, &[1.0]).1, "Held: C.");
    assert_eq!(live_and_words(&app, id, widget, &[0.0]).1, "Nothing held.");
    assert_eq!(
        live_and_words(&app, id, widget, &[4095.0]).1,
        "Held: C, C#, D, D#, E, F, F#, G, G#, A, A#, B."
    );
}

/// The key column always has its twelve keys, beside the twelve name
/// gates after `count`, and its still words are its name alone: it has no
/// count.
#[test]
fn the_key_column_has_twelve_keys_and_no_count() {
    let (app, id, _) = with_face(&NOTE_VALUES);
    let node = app.session.controller.graph().node(id).unwrap();
    let face = NOTE_VALUES.face().unwrap().1;
    let value = value(&NOTE_VALUES, face, node, &|_| true);
    let FacePicture::Lamps(picture) = value.picture else {
        panic!("a lamp picture");
    };
    assert_eq!((picture.cells, picture.rows, picture.keys), (12, 12, true));
    assert_eq!(value.line, "Notes to Gates key column.");
    let FaceDraw::Lamps(draw) = face.draws else {
        panic!("a lamp column");
    };
    assert_eq!(port_name(&NOTE_VALUES, &draw, 0), "C");
    assert_eq!(port_name(&NOTE_VALUES, &draw, 11), "B");
}

/// A mask that is not a whole number from 0 lights nothing, so a bad
/// reading never lights a wrong bit.
#[test]
fn a_bad_mask_lights_nothing() {
    let (app, id, widget) = with_face(&FROM_BITS);
    for bad in [-1.0, 2.5, f32::NAN] {
        let (live, _) = live_and_words(&app, id, widget, &[bad]);
        assert!(lit(&live).is_empty(), "{bad}");
    }
}

/// Bits to Number's column stands beside its inputs and speaks as Number
/// to Bits does, with its name and count first.
#[test]
fn bits_to_number_stands_beside_its_inputs() {
    let (app, id, widget) = with_face(&FROM_BITS);
    let face = FROM_BITS.face().unwrap().1;
    let FaceDraw::Lamps(draw) = face.draws else {
        panic!("a lamp column");
    };
    assert!(!draw.outputs);
    let node = app.session.controller.graph().node(id).unwrap();
    assert_eq!(
        value(&FROM_BITS, face, node, &|_| true).line,
        "Bits to Number lamp column. 8 bits."
    );
    let (_, words) = live_and_words(&app, id, widget, &[5.0]);
    assert_eq!(words, "Code 5: bits 1 and 3 high.");
}

/// State Machine lights the cell of its state and says the state by its
/// number.
#[test]
fn state_machine_lights_its_state() {
    let (app, id, widget) = with_face(&STATE_MACHINE);
    let node = app.session.controller.graph().node(id).unwrap();
    let face = STATE_MACHINE.face().unwrap().1;
    assert_eq!(
        value(&STATE_MACHINE, face, node, &|_| true).line,
        "State Machine lamp column. 4 states."
    );
    let (live, words) = live_and_words(&app, id, widget, &[2.0]);
    assert_eq!(lit(&live), [1]);
    assert_eq!(words, "State 2.");
}

/// Plays Step Select on the bar at 240 BPM in 4/4 with 8 steps, a step
/// every 125 ms, for 3 s, as the window does: a frame every 33 ms, with its
/// lights. Gives the time in ms of each frame where the lit cell changed.
fn play(reduced: crate::preferences::ReducedMotion) -> Vec<u64> {
    use std::time::Duration;
    let (mut app, id, widget) = with_face(&STEP_SELECT);
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let transport = app.session.controller.transport_module().expect("a Transport");
    let c = &mut app.session.controller;
    c.set(id, param!(STEP_SELECT, "steps"), 8.0).unwrap();
    c.set(transport, param!(kudelma_modules::transport::TRANSPORT, "tempo"), 240.0)
        .unwrap();
    c.set(transport, param!(kudelma_modules::transport::TRANSPORT, "run"), 1.0)
        .unwrap();
    app.commit();
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
        vec![id.0],
    )));
    let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
        reduced,
    )));
    let watch = app.watched_lights().expect("the face reads its displays");
    let mut tracker = crate::lights::Tracker::default();
    let start = std::time::Instant::now();
    let mut changes = Vec::new();
    let mut last = None;
    for n in 0..90_u64 {
        app.process(1_584);
        let readings: Vec<f32> = watch.read().iter().map(|&(_, r)| r).collect();
        let now = start + Duration::from_millis(n * 33);
        if let Some(change) = tracker.read(&watch.lights, &readings, now) {
            let _ = app.send(crate::Message::Lights(change.snapshot));
        }
        let _ = app.send(crate::Message::LiveFrame);
        let lit = app.session.values.lamps_live(id.0, widget).and_then(|live| live.now);
        if lit.is_some() && lit != last {
            changes.push(n * 33);
            last = lit;
        }
        app.clock.advance(Duration::from_millis(33));
    }
    changes
}

/// With full motion the lit cell moves with each step, each held at least
/// 100 ms as a readout is. With motion reduced it moves only at a 250 ms
/// step, so at most every 250 ms (module-faces.md, The lamp column,
/// Holding and Reduced motion).
#[test]
fn with_reduced_motion_the_lamps_step_every_250_ms() {
    use crate::preferences::ReducedMotion;
    let full = play(ReducedMotion::Off);
    assert!(full.len() >= 12, "the cell moves with the steps: {full:?}");
    for pair in full.windows(2) {
        assert!(pair[1] - pair[0] >= 99, "each held 100 ms: {full:?}");
    }
    let reduced = play(ReducedMotion::On);
    assert!(reduced.len() >= 5, "it still moves: {reduced:?}");
    assert!(reduced.len() < full.len(), "it moves less: {reduced:?}");
    for pair in reduced.windows(2).skip(1) {
        assert!(pair[1] - pair[0] >= 231, "at most every 250 ms: {reduced:?}");
    }
    for ms in reduced.iter().skip(1) {
        assert!(ms % 250 < 33, "only at a step, at {ms} ms: {reduced:?}");
    }
}

/// Logic's cells take each gate's own light: one at full while its gate is
/// high, one part lit while it fades. The words name only the gates high
/// now (module-faces.md, The lamp column, A gate mask).
#[test]
fn logic_lights_each_gate_and_names_only_the_high_ones() {
    let (app, id, widget) = with_face(&LOGIC);
    let read = |a: f32, b: f32| {
        let node = app.session.controller.graph().node(id).unwrap();
        let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
        let mut readings = FaceReadings::default();
        readings.reads.insert((id.0, widget, GATE_READS), a);
        readings.reads.insert((id.0, widget, GATE_READS + 1), b);
        let live = live(id, widget, face, node, &readings);
        let words = live_words(node.descriptor, face, &live);
        (live.fills.iter().take(2).copied().collect::<Vec<_>>(), words)
    };
    assert_eq!(read(1.0, 1.0), (vec![1.0, 1.0], "A and B high.".to_string()));
    assert_eq!(read(0.0, 1.0), (vec![0.0, 1.0], "B high.".to_string()));
    // A fades after it falls: lit in part, and not named.
    assert_eq!(read(0.5, 0.0), (vec![0.5, 0.0], "No input high.".to_string()));
}

/// Voice Split's lamps carry the number of the voice on each output, for every
/// First and every cable, and an output past the last voice carries none
/// (module-faces.md, Voice numbers in the lamps).
#[test]
fn voice_splits_lamps_number_the_voices() {
    use kudelma_modules::voice::SPLIT;
    let (app, id, widget) = with_face(&SPLIT);
    for voices in [1, 4, 8, 16_u8] {
        for first in 1..=16_u8 {
            let (live, _) = live_and_words(&app, id, widget, &[f32::from(first), f32::from(voices)]);
            for output in 0..8_u8 {
                let voice = first + output;
                let want = if voice <= voices { voice } else { 0 };
                let cell = usize::from(output);
                assert_eq!(live.numbers[cell], want, "First {first} of {voices}, output {output}");
                assert_eq!(live.fills[cell] > 0.0, want > 0);
            }
        }
    }
}

/// What Voice Split's lamps say for several outputs, for two, for one, and for
/// none, and for one voice.
#[test]
fn voice_splits_lamps_say_which_output_carries_what() {
    use kudelma_modules::voice::SPLIT;
    let (app, id, widget) = with_face(&SPLIT);
    for (first, voices, want) in [
        (3.0, 6.0, "6 voices in. Outputs 1 to 4 carry voices 3 to 6."),
        (3.0, 4.0, "4 voices in. Outputs 1 and 2 carry voices 3 and 4."),
        (4.0, 4.0, "4 voices in. Output 1 carries voice 4."),
        (5.0, 4.0, "4 voices in. No output carries a voice."),
        (1.0, 1.0, "1 voice in. Output 1 carries voice 1."),
    ] {
        assert_eq!(live_and_words(&app, id, widget, &[first, voices]).1, want);
    }
    let node = app.session.controller.graph().node(id).unwrap();
    let face = SPLIT.face().unwrap().1;
    assert_eq!(value(&SPLIT, face, node, &|_| true).line, "Voice Split lamp column.");
}

/// The numbers follow the cable's voices and an assignment on First, from the
/// engine to the tile.
#[test]
fn voice_splits_lamps_follow_the_cable_and_first() {
    use kudelma_core::{input, output};
    use kudelma_modules::level::CONSTANT;
    use kudelma_modules::voice::{ASSIGN, SPLIT};
    let (mut app, id, widget) = with_face(&SPLIT);
    let source = app.session.controller.add_module(&ASSIGN).unwrap();
    let controller = &mut app.session.controller;
    controller.set(source, param!(ASSIGN, "voices"), 4.0).unwrap();
    controller
        .connect_ports(source, output!(ASSIGN, "gate"), id, input!(SPLIT, "in"))
        .unwrap();
    controller.set(id, param!(SPLIT, "first"), 3.0).unwrap();
    app.commit();
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
        vec![id.0],
    )));
    let said = |app: &mut crate::App| {
        app.process(9_600);
        let read = app.watched_lights().expect("the face reads its displays").read();
        let _ = app.send(crate::Message::Lights(read));
        app.session
            .values
            .face_text(id.0, widget)
            .unwrap_or_default()
            .to_string()
    };
    let words = said(&mut app);
    assert!(
        words.contains("4 voices in. Outputs 1 and 2 carry voices 3 and 4."),
        "{words}"
    );
    app.session
        .controller
        .set(source, param!(ASSIGN, "voices"), 8.0)
        .unwrap();
    app.commit();
    let words = said(&mut app);
    assert!(
        words.contains("8 voices in. Outputs 1 to 6 carry voices 3 to 8."),
        "{words}"
    );
    // An assignment that adds 2 of First's 15 steps.
    let controller = &mut app.session.controller;
    let level = controller.add_module(&CONSTANT).unwrap();
    controller.set(level, param!(CONSTANT, "level"), 1.0).unwrap();
    controller
        .assign(level, output!(CONSTANT, "out"), id, param!(SPLIT, "first"), 2.0 / 15.0)
        .unwrap();
    app.commit();
    let words = said(&mut app);
    assert!(
        words.contains("8 voices in. Outputs 1 to 4 carry voices 5 to 8."),
        "{words}"
    );
}

/// The ports past the set count are not in use, and the words name the count
/// as the player set it. The ports in the count, and every port outside the
/// column, have no words (module-faces.md, Past the count).
#[test]
fn a_port_past_the_count_says_that_it_is_not_in_use() {
    for (descriptor, outputs, count, words) in [
        (&SELECTOR, false, param!(SELECTOR, "count"), "Not in use: Count is 3"),
        (
            &DISTRIBUTOR,
            true,
            param!(DISTRIBUTOR, "count"),
            "Not in use: Count is 3",
        ),
        (
            &STATE_MACHINE,
            true,
            param!(STATE_MACHINE, "states"),
            "Not in use: States is 3. Stays low",
        ),
    ] {
        let (mut app, id, _) = with_face(descriptor);
        app.session.controller.set(id, count, 3.0).unwrap();
        app.commit();
        let graph = app.session.controller.graph();
        let view = app.session.scene.module(id.0).unwrap();
        for (output, ports, of) in [
            (false, &view.inputs, descriptor.inputs.len()),
            (true, &view.outputs, descriptor.outputs.len()),
        ] {
            assert_eq!(ports.len(), of);
            for (index, port) in ports.iter().enumerate() {
                let unused = output == outputs && (3..8).contains(&index);
                let said = port_use(graph, id, output, index).map(|port_use| port_use.words);
                assert_eq!(said.as_deref(), unused.then_some(words), "{descriptor} {}", port.label);
                assert_eq!(port.unused, unused, "{descriptor} {}", port.label);
                let hover = port.hover.connection.as_deref().unwrap();
                assert_eq!(hover.ends_with(&format!(". {words}.")), unused, "{hover}");
            }
        }
    }
}

/// The marks follow the count at once, however it is set.
#[test]
fn a_new_count_marks_other_ports() {
    let (mut app, id, _) = with_face(&SELECTOR);
    app.commit();
    let unused = |app: &crate::App| {
        let view = app.session.scene.module(id.0).unwrap();
        view.inputs.iter().filter(|port| port.unused).count()
    };
    assert_eq!(unused(&app), 4, "Count starts at 4");
    let count = kudelma_core::param_index!(SELECTOR, "count");
    app.edit(|app| app.set_param(id.0, count, 6.0));
    app.refresh_values();
    assert_eq!(unused(&app), 2);
    app.undo();
    app.refresh_values();
    assert_eq!(unused(&app), 4);
}

/// While an assignment that is on moves the count, a port past the set one
/// may be in use, so none is marked. Each port that a lower count leaves out
/// says when it is in use. Turned off, the assignment moves nothing, and the
/// marks are back.
#[test]
fn a_moved_count_calls_no_port_unused() {
    let (mut app, id, _) = with_face(&SELECTOR);
    let lfo = app.session.controller.add_module(&kudelma_modules::lfo::LFO).unwrap();
    let assigned = app
        .session
        .controller
        .assign(
            lfo,
            output!(kudelma_modules::lfo::LFO, "out"),
            id,
            param!(SELECTOR, "count"),
            0.5,
        )
        .unwrap();
    app.commit();
    let marks = |app: &crate::App| {
        let view = app.session.scene.module(id.0).unwrap();
        let graph = app.session.controller.graph();
        let words = [1, 4, 7].map(|port| port_use(graph, id, false, port).map(|port_use| port_use.words));
        (view.inputs.iter().filter(|port| port.unused).count(), words)
    };
    let says = |words: [&str; 2]| [None, Some(words[0].to_string()), Some(words[1].to_string())];
    assert_eq!(
        marks(&app),
        (0, says(["In use while Count is 5 or more", "In use while Count is 8"]))
    );
    app.session.controller.set_assignment_enabled(assigned, false).unwrap();
    app.commit();
    assert_eq!(marks(&app), (4, says(["Not in use: Count is 4"; 2])));
}
