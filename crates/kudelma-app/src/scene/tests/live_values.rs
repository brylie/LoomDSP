//! Live values on the canvas: cables, modulation dots, knobs, and previews.

use super::*;
use kudelma_core::{input, output, param};
use kudelma_modules::{display, env, eq, filter, io, math, midi, mix, transport, ui};

/// Stereo cable widths appear on both ports and clear after disconnection.
#[test]
fn stereo_cable_hover_follows_the_compile_report() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let join = c.add_module(&mix::JOIN).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.commit().unwrap();
    let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert_eq!(scene.cables()[0].width, kudelma_canvas::CableWidth::Stereo);
    assert!(
        scene.module(join.0).unwrap().outputs[0]
            .hover
            .description
            .contains("Stereo")
    );
    assert!(
        scene.module(out.0).unwrap().inputs[0]
            .hover
            .description
            .contains("Stereo")
    );
    let input = c.input(out, input!(io::AUDIO_OUT, "in")).unwrap();
    c.disconnect(input).unwrap();
    c.commit().unwrap();
    let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert!(
        !scene.module(out.0).unwrap().inputs[0]
            .hover
            .description
            .contains("Stereo")
    );
}

/// A voice bundle uses its compiled stroke and the inspector names its exact width.
#[test]
fn bundle_cable_and_inspector_use_compiled_voice_width() {
    let mut ui = crate::ui_test::Ui::open("polysynth.ron");
    let graph = ui.app().session.controller.graph();
    let (note, _) = graph
        .nodes()
        .find(|(_, node)| node.descriptor.id == midi::NOTE_IN.id)
        .unwrap();
    assert!(
        ui.app()
            .session
            .scene
            .cables()
            .iter()
            .any(|wire| wire.from.0 == note.0 && wire.width == kudelma_canvas::CableWidth::Bundle)
    );
    ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![
        note.0,
    ])));
    let crate::inspector::Inspector::Module(model) = ui.app().inspector_model() else {
        panic!("note inspector")
    };
    assert!(
        model
            .ports
            .iter()
            .any(|port| port.direction == "Output" && port.details.ends_with("8 voices"))
    );
}

/// A modulated knob carries the engine's live value while an
/// assignment is on, and none when every assignment is off.
#[test]
fn modulated_knobs_carry_the_live_value() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let controller = &mut parts.controller;
    let source = controller.add_module(&math::CONSTANT).unwrap();
    controller.set(source, param!(math::CONSTANT, "value"), 0.5).unwrap();
    let filter = controller.add_module(&filter::SVF).unwrap();
    let id = controller
        .assign(
            source,
            output!(math::CONSTANT, "out"),
            filter,
            param!(filter::SVF, "cutoff"),
            0.2,
        )
        .unwrap();
    let cutoff = controller.graph().node(filter).unwrap().descriptor;
    let knob = cutoff.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    controller.commit().unwrap();
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);

    let mut values = PanelValues::new();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    let live = values.get(filter.0, knob).unwrap().live.expect("a live value");
    assert_eq!(Some(live), parts.controller.modulated(filter, 0));
    // The resonance knob is not modulated.
    let other = 1 - knob;
    assert_eq!(values.get(filter.0, other).unwrap().live, None);

    parts.controller.set_assignment_enabled(id, false).unwrap();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(values.get(filter.0, knob).unwrap().live, None);
}

/// The frame refresh changes only the live dot, and only when it moved,
/// so a still value keeps the panel generation.
#[test]
fn the_frame_refresh_touches_only_live_dots() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let controller = &mut parts.controller;
    let source = controller.add_module(&math::CONSTANT).unwrap();
    let filter = controller.add_module(&filter::SVF).unwrap();
    controller
        .assign(
            source,
            output!(math::CONSTANT, "out"),
            filter,
            param!(filter::SVF, "cutoff"),
            0.2,
        )
        .unwrap();
    let d = controller.graph().node(filter).unwrap().descriptor;
    let knob = d.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    controller.commit().unwrap();

    let mut values = PanelValues::new();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(values.get(filter.0, knob).unwrap().live, None, "not swapped in yet");
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);
    let before = values.get(filter.0, knob).unwrap().clone();
    update_live_values(
        &mut values,
        &parts.controller,
        &Hierarchy::flat(),
        LiveScope::All,
        &mut LiveSource::Now,
        None,
    );
    let after = values.get(filter.0, knob).unwrap().clone();
    assert!(after.live.is_some());
    assert_eq!(WidgetValue { live: None, ..after }, before, "only the dot changed");
    let generation = values.generation();
    update_live_values(
        &mut values,
        &parts.controller,
        &Hierarchy::flat(),
        LiveScope::All,
        &mut LiveSource::Now,
        None,
    );
    assert_eq!(values.generation(), generation, "a still value changes nothing");
}

/// Dragging an assignment that is off shows only its arc, but the knob
/// keeps its live dot while another assignment is on.
#[test]
fn dragging_an_off_assignment_keeps_the_live_dot() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let controller = &mut parts.controller;
    let source = controller.add_module(&math::CONSTANT).unwrap();
    let filter = controller.add_module(&filter::SVF).unwrap();
    controller
        .assign(
            source,
            output!(math::CONSTANT, "out"),
            filter,
            param!(filter::SVF, "cutoff"),
            0.2,
        )
        .unwrap();
    let off = controller
        .assign(
            filter,
            output!(filter::SVF, "low_pass"),
            filter,
            param!(filter::SVF, "cutoff"),
            0.1,
        )
        .unwrap();
    controller.set_assignment_enabled(off, false).unwrap();
    let d = controller.graph().node(filter).unwrap().descriptor;
    let knob = d.panel.widgets.iter().position(|w| w.binds("cutoff")).unwrap();
    controller.commit().unwrap();
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);

    let mut values = PanelValues::new();
    update_panel_values_dragging(
        &mut values,
        &parts.controller,
        &Hierarchy::flat(),
        &BTreeMap::new(),
        &TextValues::new(),
        &ClipHolds::default(),
        Some(off),
        None,
        &crate::faces::FaceReadings::default(),
        &mut LiveSource::Now,
    );
    let value = values.get(filter.0, knob).unwrap();
    assert!(value.live.is_some());
    assert_eq!(
        value.modulation,
        kudelma_canvas::ModulationMark::Ring,
        "only the off one's arc"
    );
}

#[test]
fn halfway_up_the_cutoff_knob_is_632_hz() {
    let value = control_value(WidgetKind::Knob, &CUTOFF, 0.5, &[]);
    assert!((value - 632.46).abs() < 0.1, "{value}");
    let back = control_position(WidgetKind::Knob, &CUTOFF, value);
    assert!((back - 0.5).abs() < 1e-4);
}

/// A button shows its latch in toggle mode and its hold in momentary
/// mode, so a latched `on` does not show as a hold (clock.md, Button
/// details).
#[test]
fn a_button_shows_the_parameter_its_mode_chooses() {
    use kudelma_core::{EngineConfig, create_engine};

    let parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let mut controller = parts.controller;
    let id = controller.add_module(&ui::BUTTON).unwrap();
    controller.set(id, param!(ui::BUTTON, "on"), 1.0).unwrap();
    let flat = kudelma_patch::Hierarchy::flat();
    let index = crate::surface::control_target(
        controller.graph(),
        &flat,
        id.0,
        crate::surface::WidgetIndex(0),
        kudelma_canvas::ControlPart::Main,
    )
    .unwrap()
    .index;
    assert_eq!(controller.graph().node(id).unwrap().descriptor.params[index].name, "on");
    controller.set(id, param!(ui::BUTTON, "mode"), 1.0).unwrap();
    let target = crate::surface::control_target(
        controller.graph(),
        &flat,
        id.0,
        crate::surface::WidgetIndex(0),
        kudelma_canvas::ControlPart::Main,
    )
    .unwrap();
    let (index, spec) = (target.index, target.spec);
    assert_eq!(spec.name, "hold");
    let node = controller.graph().node(id).unwrap();
    // The latch is kept, and the hold is released.
    assert_eq!(node.params[param!(ui::BUTTON, "on").index()], 1.0);
    assert_eq!(node.params[index], 0.0);
}

/// A parameter edit changes the Envelope's contour in panel values without
/// changing the module's panel declaration or rebuilding the scene, and an
/// unchanged contour needs no redraw.
#[test]
fn envelope_contour_follows_parameter_edits() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let envelope = parts.controller.add_module(&env::ENVELOPE).unwrap();
    let face = env::ENVELOPE
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .expect("the contour face");
    let contour = |values: &PanelValues| {
        let value = values
            .get(envelope.0, face)
            .unwrap()
            .face
            .clone()
            .expect("a face value");
        (value.key, value.curves)
    };
    let mut values = PanelValues::new();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    let before = contour(&values);
    let panel = panel_view(&env::ENVELOPE);
    let still_generation = values.generation();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(
        values.generation(),
        still_generation,
        "an unchanged contour needs no redraw"
    );
    parts
        .controller
        .set(envelope, param!(env::ENVELOPE, "attack"), 1.0)
        .unwrap();
    update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
    let after = contour(&values);
    assert_ne!(after.0, before.0, "a new key");
    assert_ne!(after.1[0].points, before.1[0].points, "a new shape");
    assert_eq!(panel, panel_view(&env::ENVELOPE));
}

/// The EQ's curve is drawn for the engine's sample rate: the same knobs make a
/// different sound at a different rate, so they draw a different curve. A
/// high shelf at 16 kHz shows it, as the bilinear transform squeezes its
/// slope toward half the sample rate (the bell keeps its shape at any rate).
#[test]
fn the_eq_curve_uses_the_engines_sample_rate() {
    let curve = |sample_rate: f32| {
        let config = kudelma_core::EngineConfig::with_sample_rate(sample_rate);
        let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
        let eq = parts.controller.add_module(&eq::EQ).unwrap();
        parts.controller.set(eq, param!(eq::EQ, "high_freq"), 16_000.0).unwrap();
        parts.controller.set(eq, param!(eq::EQ, "high_gain"), 12.0).unwrap();
        let mut values = PanelValues::new();
        update_panel_values(&mut values, &parts.controller, &Hierarchy::flat(), &BTreeMap::new());
        values.get(eq.0, 0).unwrap().face.as_ref().unwrap().curves[0]
            .points
            .clone()
    };
    let (low, high) = (curve(44_100.0), curve(96_000.0));
    // The right edge of the curve is 20 kHz, and the curve spans 48 dB.
    let shelf = kudelma_dsp::filter::eq::Shape::HighShelf {
        hz: 16_000.0,
        gain_db: 12.0,
        q: kudelma_dsp::filter::eq::BUTTERWORTH_Q,
    };
    let expected = shelf.gain_db(20_000.0, 96_000.0) - shelf.gain_db(20_000.0, 44_100.0);
    assert!(expected.abs() > 1.0, "the rates differ by {expected} dB");
    let last = low.len() - 1;
    let difference = (high[last][1] - low[last][1]) * 48.0;
    assert!(
        (difference - expected).abs() < 0.2,
        "{difference} dB apart at 20 kHz, against {expected}"
    );
}

/// A cable is drawn as the signal its output carries, whatever its input
/// expects, and a scope's line takes the colour of the cable into it, or
/// with none its port's (panels.md, Drawing the scope trace).
#[test]
fn a_cable_and_a_scope_show_the_signal_of_the_output() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let envelope = c.add_module(&env::ENVELOPE).unwrap();
    let scope = c.add_module(&display::SCOPE).unwrap();
    let shown = |c: &Controller| {
        let scene = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
        let widgets = &scene.module(scope.0).unwrap().panel.widgets;
        let signal = widgets.iter().find_map(|w| match w.kind {
            WidgetViewKind::Scope { signal } => Some(signal),
            _ => None,
        });
        (signal.unwrap(), scene.cables().first().map(|cable| cable.signal))
    };
    assert_eq!(shown(c), (SignalRole::Audio, None), "its port's");
    let (from, to) = (
        c.output(envelope, output!(env::ENVELOPE, "out")).unwrap(),
        c.input(scope, input!(display::SCOPE, "in")).unwrap(),
    );
    c.connect(from, to).unwrap();
    assert_eq!(shown(c), (SignalRole::Modulation, Some(SignalRole::Modulation)));
    c.disconnect(to).unwrap();
    assert_eq!(shown(c), (SignalRole::Audio, None));
}

/// A known value is not rounded to the key step: 120.37 BPM stays 120.37. A
/// place with no known value still lands on a tenth of the step.
#[test]
fn a_known_value_is_not_rounded_to_the_key_step() {
    let tempo = ParamSpec {
        name: "tempo",
        label: "Tempo",
        description: "A test parameter.",
        min: 20.0,
        max: 300.0,
        default: 120.0,
        unit: "BPM",
        options: kudelma_core::ParamOptions::DEFAULT,
    }
    .key_step(1.0);
    let knob = WidgetKind::Knob;
    let position = tempo.normalize(120.37);
    assert_eq!(control_value(knob, &tempo, position, &[120.37]), 120.37);
    assert_eq!(control_value(knob, &tempo, position, &[]), 120.4);
}

/// The tempo and time signature the app shows and steps rings by are the
/// ones set on the Transport's tile, at once: the controller's own
/// settings never hear the tile (module audit A-09).
#[test]
fn the_played_transport_is_the_transport_tiles() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let transport = c.add_module(&transport::TRANSPORT).unwrap();
    c.commit().unwrap();
    c.set(transport, param!(transport::TRANSPORT, "tempo"), 90.0).unwrap();
    c.set(transport, param!(transport::TRANSPORT, "beats"), 6.0).unwrap();
    // `beat_unit`'s choices are 1, 2, 4, 8, and 16.
    c.set(transport, param!(transport::TRANSPORT, "beat_unit"), 3.0)
        .unwrap();
    assert_eq!(played_tempo(c), 90.0);
    assert_eq!(played_signature(c), kudelma_core::TimeSignature::new(6, 8));
}

/// A knob whose span holds 0 inside it draws its arc from the place of 0:
/// Macro on "-1 to 1" from the top. One whose span starts at 0 draws from
/// its minimum (visual-system.md, Knobs).
#[test]
fn a_knob_that_crosses_zero_arcs_from_zero() {
    let d = &kudelma_modules::ui::MACRO;
    let value = param!(ui::MACRO, "value").index();
    let on = |range: f32| arc_origin(&d.spec_at(value, &[0.0, range]).expect("value"));
    assert_eq!(on(1.0), 0.5);
    assert_eq!(on(0.0), 0.0);
    // A lopsided span puts 0 off the middle: -1 to 3 arcs from a quarter.
    let lopsided = kudelma_core::ParamSpec {
        min: -1.0,
        max: 3.0,
        ..d.spec_at(value, &[0.0, 1.0]).expect("value")
    };
    assert_eq!(arc_origin(&lopsided), 0.25);
    // An absolute value, such as Melody Chain's lowest note, arcs from its
    // minimum though its span holds 0.
    let markov = &kudelma_modules::gate::MARKOV;
    let lowest = param!(kudelma_modules::gate::MARKOV, "lowest").index();
    assert_eq!(arc_origin(&markov.spec_at(lowest, &[]).expect("lowest")), 0.0);
}

/// Button's caption is its mode's name, and a new mode changes what the
/// panel is built from, so the app draws the new name (panel-widgets.md,
/// Button).
#[test]
fn a_button_is_captioned_with_its_mode() {
    let parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let mut controller = parts.controller;
    let id = controller.add_module(&ui::BUTTON).unwrap();
    let caption = |controller: &Controller| {
        let scene = build_flat(controller, &BTreeMap::new(), &BTreeMap::new());
        scene.module(id.0).unwrap().panel.widgets[0].label.clone()
    };
    assert_eq!(caption(&controller), "Toggle");
    let before = mode_key(&controller);
    controller.set(id, param!(ui::BUTTON, "mode"), 1.0).unwrap();
    assert_eq!(caption(&controller), "Momentary");
    assert_ne!(mode_key(&controller), before);
}
