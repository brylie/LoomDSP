//! Meters, lights, scopes, and other displays on a tile.

use super::*;
use kudelma_core::{input, param};
use kudelma_modules::{clock, display, dynamics, env, logic, note, test_modules};

/// The Envelope's contour face draws its line in its Out's colour, a
/// Modulation output (module-faces.md, The contour form, The shape).
#[test]
fn the_envelopes_contour_takes_its_outputs_role() {
    let parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let mut controller = parts.controller;
    let id = controller.add_module(&env::ENVELOPE).unwrap();
    let node = controller.graph().node(id).unwrap();
    let face = env::ENVELOPE.panel.widgets.iter().find_map(|w| w.face_spec()).unwrap();
    let value = crate::faces::contour::value(&env::ENVELOPE, face, node, None);
    let kudelma_canvas::FacePicture::Contour(picture) = value.picture else {
        panic!("a contour picture");
    };
    assert_eq!(picture.signal, kudelma_style::SignalRole::Modulation);
}

/// port-and-parameter-text.md, Display values: a light's caption is its
/// display value's label, and its hover text the description. A meter
/// takes both from the output it shows.
#[test]
fn meters_and_lights_show_labels_and_descriptions() {
    let meter_module = &display::METER;
    let meter = &panel_view(meter_module).widgets[0];
    // The meter has no caption: "Out" read as a port (panels.md, Panel
    // layout). Its hover text still names the output.
    assert_eq!(meter.label, "");
    assert_eq!(meter.hover.description, meter_module.outputs[0].description);
    // A lamp beside a jack has no caption, and its hover text is its
    // port's, as one output has one name (module-faces.md, A lamp beside one
    // jack).
    let lamp = panel_view(&logic::MEMORY)
        .widgets
        .into_iter()
        .find(|widget| matches!(widget.kind, WidgetViewKind::Light { beside: Some(0), .. }))
        .unwrap();
    assert_eq!(lamp.label, "");
    let out = &logic::MEMORY.outputs[0];
    assert_eq!(lamp.hover, HoverText::new("Out", out.description, "out").titled("Out"));
    // A light on the panel keeps its caption and its display's words.
    let gate = &panel_view(&note::CHORD_SEQUENCER)
        .widgets
        .into_iter()
        .find(|widget| matches!(widget.kind, WidgetViewKind::Light { beside: None, .. }))
        .unwrap();
    assert_eq!(gate.label, "Gate");
    assert_eq!(gate.hover.description, "Lit while a note is held.");
    let waiting = panel_view(&clock::QUANTISE)
        .widgets
        .into_iter()
        .find(|w| matches!(w.kind, WidgetViewKind::Light { beside: None, .. }))
        .unwrap();
    assert_eq!(waiting.label, "Waiting");
}

/// The value line of a light's or meter's hover text. A light whose value
/// has names says the name; any other level light says its value.
#[test]
fn lights_and_meters_say_their_value() {
    let memory = &logic::MEMORY;
    let state = memory
        .panel
        .widgets
        .iter()
        .find(|widget| widget.binds("state"))
        .unwrap();
    // A lamp beside a jack says its port and whether it is on now.
    assert_eq!(display_text(memory, state, 1.0, None), "Out: on");
    assert_eq!(display_text(memory, state, 0.0, None), "Out: off");
    let counter = &logic::COUNTER;
    let wrapped = counter
        .panel
        .widgets
        .iter()
        .find(|widget| widget.binds("wrapped"))
        .unwrap();
    assert_eq!(display_text(counter, wrapped, 1.0, None), "Wrap: fired");
    assert_eq!(display_text(counter, wrapped, 0.0, None), "Wrap: off");
    // A gate lamp says "on" only while its gate is high, not while it fades.
    let shaper = &kudelma_modules::gate::SHAPER;
    let gate = shaper.panel.widgets.iter().find(|widget| widget.binds("gate")).unwrap();
    assert_eq!(display_text(shaper, gate, 1.0, None), "Gate: on");
    assert_eq!(
        display_text(shaper, gate, crate::lights::GATE_LOW_TOP, None),
        "Gate: off"
    );
    assert_eq!(display_text(shaper, gate, 0.0, None), "Gate: off");
    let divide = &logic::DIVIDE;
    assert_eq!(
        display_text(divide, &divide.panel.widgets[3], 0.4, None),
        "Trigger: fired"
    );
    assert_eq!(
        display_text(divide, &divide.panel.widgets[3], 0.0, None),
        "Trigger: off"
    );
    let meter = &display::METER;
    assert_eq!(
        display_text(meter, &meter.panel.widgets[0], 0.8, None),
        "Out: \u{2212}12.0 dB"
    );
    assert_eq!(
        display_text(meter, &meter.panel.widgets[0], 0.0, None),
        "Out: below \u{2212}60 dB"
    );
    assert_eq!(
        display_text(meter, &meter.panel.widgets[0], 0.0, Some((0.8, 0.9))),
        "Out: L below \u{2212}60 dB, R \u{2212}12.0 dB"
    );
    assert_eq!(
        display_text(meter, &meter.panel.widgets[0], 0.8, Some((0.0, 0.0))),
        "Out: L \u{2212}12.0 dB, R below \u{2212}60 dB"
    );
    // A control has no value line here: its text is the parameter value.
    assert_eq!(display_text(divide, &divide.panel.widgets[0], 0.5, None), "");
    // A light whose value has names says the name (panels.md, Lights).
    let chord = &note::CHORD_SEQUENCER;
    let gate = chord.panel.widgets.iter().find(|widget| widget.binds("gate")).unwrap();
    let words: Vec<String> = [-2.0, -1.0, 0.0, 1.0]
        .into_iter()
        .map(|value| display_text(chord, gate, value, None))
        .collect();
    assert_eq!(
        words,
        ["Gate: Lane is empty", "Gate: Waiting for play", "Gate: Off", "Gate: On"]
    );
}

/// A meter on a display value draws from its range's zero, takes the display
/// value's text, and shows its place in the range, not the number as stored
/// (panel-widgets.md, Meter on a display value).
#[test]
fn a_meter_shows_a_display_value_from_its_zero() {
    use kudelma_modules::dynamics::DYNAMICS;
    let index = DYNAMICS
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("reduction"))
        .unwrap();
    let view = panel_view(&DYNAMICS);
    let meter = &view.widgets[index];
    assert_eq!(
        meter.kind,
        WidgetViewKind::Meter {
            zero: 1.0,
            clips: false,
            strip: false
        }
    );
    assert_eq!(meter.label, "Reduction");
    assert_eq!(
        meter.hover,
        HoverText::new("Reduction", DYNAMICS.displays[0].description, "reduction")
    );
    let range = DYNAMICS.displays[0].range;
    assert_eq!(range.position(-18.0), 0.5);
    assert_eq!(range.value(0.5), -18.0);
    assert_eq!(
        display_text(&DYNAMICS, &DYNAMICS.panel.widgets[index], -18.0, None),
        "Reduction: \u{2212}18.0 dB"
    );
}

/// A Level Meter's panel closes up without its history, and holds it at
/// `view` 1 (panel-widgets.md, Level history).
#[test]
fn the_level_meter_closes_up_its_history() {
    let d = &display::METER;
    let meter = panel_for(d, &[0.0, 1.0]);
    assert_eq!((meter.width, meter.height), (3, 6));
    assert!(!meter.widgets[0].hidden);
    assert_eq!(meter.widgets[0].x, 0);
    assert!(meter.widgets[1].hidden);
    let both = panel_for(d, &[1.0, 1.0]);
    assert_eq!((both.width, both.height), (12, 6));
    assert!(!both.widgets[1].hidden);
    assert_eq!(both.widgets[1].x, 3);
}

/// A new meter gets the size of its default view, not of the whole panel.
#[test]
fn a_new_tile_uses_the_default_panel() {
    assert_eq!(default_panel_size(&display::METER), (3, 6));
    assert_eq!(default_panel_size(&display::SCOPE), (11, 8));
}

/// Changing `view` changes the scene's layout key, and the tile's width and
/// its ports follow; going back restores them.
#[test]
fn changing_the_view_widens_the_tile_and_moves_its_output() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module(&display::METER).unwrap();
    c.commit().unwrap();
    let plain = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    let key = mode_key(c);
    let narrow = plain.module(meter.0).unwrap().width();
    let port = plain.module(meter.0).unwrap().output_position(0);
    let view = param!(display::METER, "view").index();
    c.set_param(meter, view, 1.0).unwrap();
    assert_ne!(mode_key(c), key, "the scene must be rebuilt");
    let wide = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert!(wide.module(meter.0).unwrap().width() > narrow);
    assert!(wide.module(meter.0).unwrap().output_position(0).x > port.x);
    c.set_param(meter, view, 0.0).unwrap();
    let back = build_flat(c, &BTreeMap::new(), &BTreeMap::new());
    assert_eq!(back.module(meter.0).unwrap().width(), narrow);
}

/// A plain Level Meter still grows wider, because its hidden history closed
/// up and lies past the panel's edge (panels.md, Resizable tiles).
#[test]
fn a_plain_meter_still_grows_wider() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module(&display::METER).unwrap();
    c.commit().unwrap();
    let sizes = BTreeMap::from([(meter.0, (30, 20))]);
    let scene = build_flat(c, &BTreeMap::new(), &sizes);
    let module = scene.module(meter.0).unwrap();
    let rect = module.widget_bounds(0).unwrap();
    assert!(rect.width > 3.0 * kudelma_canvas::GRID, "wider");
    assert!(rect.height > 6.0 * kudelma_canvas::GRID, "taller");
}

/// With its history showing, the meter stays narrow and the history takes the
/// extra room, so a resize reaches the new widget.
#[test]
fn a_resized_history_takes_the_room() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module(&display::METER).unwrap();
    let view = param!(display::METER, "view").index();
    c.set_param(meter, view, 1.0).unwrap();
    c.commit().unwrap();
    let sizes = BTreeMap::from([(meter.0, (40, 20))]);
    let scene = build_flat(c, &BTreeMap::new(), &sizes);
    let module = scene.module(meter.0).unwrap();
    assert_eq!(module.widget_bounds(0).unwrap().width, 3.0 * kudelma_canvas::GRID);
    let history = module.widget_bounds(1).unwrap();
    assert!(history.width > 9.0 * kudelma_canvas::GRID);
    assert!(history.height > 6.0 * kudelma_canvas::GRID);
}

/// A level history wants a probe only while it shows.
#[test]
fn a_hidden_history_wants_no_probe() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let meter = c.add_module(&display::METER).unwrap();
    c.commit().unwrap();
    assert!(history_outputs(c, &[meter.0]).is_empty());
    let (view, window) = (
        c.param(meter, param!(display::METER, "view")).unwrap(),
        c.param(meter, param!(display::METER, "window")).unwrap(),
    );
    c.set_param(meter, view, 1.0).unwrap();
    let shown = history_outputs(c, &[meter.0]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].window, 5.0, "the default window");
    c.set_param(meter, window, 2.0).unwrap();
    assert_eq!(history_outputs(c, &[meter.0])[0].window, 30.0);
}

/// An XY scope's settings come from its parameters, and it reads as "XY scope
/// of" its two inputs (panel-widgets.md, XY scope).
#[test]
fn an_xy_scope_reads_its_parameters_and_says_its_inputs() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let xy = c.add_module(&display::XY).unwrap();
    c.commit().unwrap();
    let shown = xy_outputs(c, &[xy.0]);
    assert_eq!(shown.len(), 1);
    assert_eq!((shown[0].range, shown[0].rotate), (1.0, false));
    assert!((shown[0].time - 0.02).abs() < 1e-6);
    let crate::live::XySource::Ports { y_input, .. } = shown[0].source else {
        panic!("the Probe's XY scope reads two outputs");
    };
    assert_eq!(y_input, Some(c.input(xy, input!(display::XY, "y")).unwrap()));
    c.set(xy, param!(display::XY, "range"), 2.0).unwrap();
    c.set(xy, param!(display::XY, "rotate"), 1.0).unwrap();
    let shown = xy_outputs(c, &[xy.0]);
    assert_eq!((shown[0].range, shown[0].rotate), (10.0, true));
    let mut values = PanelValues::new();
    update_panel_values(&mut values, c, &Hierarchy::flat(), &BTreeMap::new());
    assert_eq!(values.get(xy.0, 0).unwrap().text, "XY scope of X and Y");
}

/// An XY scope's line takes the signal colour of the output it draws across,
/// and a scope of the module's own state that of its first output
/// (panel-widgets.md, XY scope; visual-system.md, rule 10).
#[test]
fn an_xy_scope_takes_its_outputs_role() {
    let mut scopes = 0;
    for d in kudelma_modules::registry().iter() {
        let drawn: Vec<_> = panel_view(d)
            .widgets
            .iter()
            .filter_map(|widget| match widget.kind {
                WidgetViewKind::XyScope { signal } => Some(signal),
                _ => None,
            })
            .collect();
        let declared: Vec<_> = d
            .panel
            .widgets
            .iter()
            .filter_map(|widget| match widget.kind {
                kudelma_core::WidgetKind::XyScope { state: true, .. } => Some(&d.outputs[0]),
                kudelma_core::WidgetKind::XyScope { .. } => {
                    Some(d.outputs.iter().find(|port| port.name == widget.bind()).unwrap())
                }
                _ => None,
            })
            .map(|port| signal_role(port.signal))
            .collect();
        assert_eq!(drawn, declared, "{}", d.id);
        scopes += drawn.len();
    }
    assert!(scopes >= 6, "the built-in scopes are covered: {scopes}");
}

/// A meter's number is the one its text says, with the range the meter
/// draws. Text with no single number in it gives none: a stereo meter says
/// two, and a level under the floor is words (ui-layer.md, section 7).
#[test]
fn a_meters_number_is_the_one_its_text_says() {
    let meter = &display::METER;
    let out = &meter.panel.widgets[0];
    let reading = meter_reading(meter, out, 0.8, None).expect("one level is one number");
    assert!((reading.value - -12.0).abs() < 1e-4);
    assert_eq!((reading.min, reading.max), (-60.0, 0.0));
    assert_eq!(display_text(meter, out, 0.8, None), "Out: \u{2212}12.0 dB");
    assert_eq!(meter_reading(meter, out, 0.0, None), None, "below the floor is words");
    assert_eq!(meter_reading(meter, out, 0.8, Some((0.8, 0.9))), None, "two levels");

    // A meter on a display value: the value as stored, in the range the
    // display declares, even past its end.
    let dynamics = &dynamics::DYNAMICS;
    let reduction = dynamics
        .panel
        .widgets
        .iter()
        .find(|widget| dynamics.meter_display(widget).is_some())
        .unwrap();
    let reading = meter_reading(dynamics, reduction, -40.0, None).unwrap();
    // Past the end of the range the bounds reach out to the value, so the
    // number is never outside its own bounds.
    assert_eq!((reading.value, reading.min, reading.max), (-40.0, -40.0, 0.0));
    let inside = meter_reading(dynamics, reduction, -12.04, None).unwrap();
    assert_eq!((inside.min, inside.max), (-36.0, 0.0));
    // The number is the one the text writes, digit for digit.
    assert_eq!(
        display_text(dynamics, reduction, -12.04, None),
        "Reduction: \u{2212}12.0 dB"
    );
    assert_eq!(inside.value, -12.0);
    assert_eq!(meter_reading(dynamics, reduction, 3.26, None).unwrap().value, 3.3);
    assert_eq!(meter_reading(dynamics, reduction, 3.26, None).unwrap().max, 3.3);
    let level = meter_reading(meter, out, 0.7993, None).unwrap();
    assert_eq!(
        display_text(meter, out, 0.7993, None),
        kudelma_core::minus_signs(&format!("Out: {:.1} dB", level.value))
    );
    assert_eq!(level.value, format!("{:.1}", level.value).parse::<f32>().unwrap());
    assert_eq!(
        display_text(dynamics, reduction, -40.0, None),
        "Reduction: \u{2212}40.0 dB"
    );

    // Nothing else has one.
    let divide = &logic::DIVIDE;
    assert_eq!(meter_reading(divide, &divide.panel.widgets[3], 0.4, None), None);
}

/// No meter, scope, or face of a built-in module has hover text with an empty
/// first line, also where it draws no caption.
#[test]
fn every_display_has_a_first_line_of_hover_text() {
    let registry = kudelma_modules::registry();
    let (mut untitled, mut faces) = (0, 0);
    for d in registry.browsable() {
        let defaults: Vec<f32> = d.params.iter().map(|param| param.default).collect();
        for (w, view) in d.panel.widgets.iter().zip(panel_for(d, &defaults).widgets) {
            if w.face_spec().is_some() {
                faces += 1;
                assert_eq!(view.hover_title(), d.name, "{}", d.id);
            } else if w.shows_output() {
                untitled += usize::from(view.label.is_empty());
                assert!(!view.hover_title().is_empty(), "{}: {}", d.id, w.bind());
            }
        }
    }
    assert!(
        untitled > 0 && faces > 0,
        "a display draws no caption: {untitled} {faces}"
    );
}

/// A step grid of more than one lane draws as a grid with no caption: its
/// hover text is its slot's, titled, since it draws no label. A grid of one
/// lane has its lane's name as its caption (panel-widgets.md, Step grid).
#[test]
fn a_step_grid_is_drawn_with_its_slots_hover_text() {
    let d = &test_modules::SEQUENCE;
    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
    let tile = tile_of(d, &values);
    let grid = &tile.panel.widgets[1];
    let WidgetViewKind::Grid(view) = &grid.kind else {
        panic!("a grid: {:?}", grid.kind)
    };
    assert_eq!(view.lanes.len(), 4);
    assert_eq!(grid.label, "");
    assert_eq!(grid.hover.title, "Steps");
    assert_eq!(grid.hover.description, "Data for a test.");
    assert!(!grid.is_control());
    // A grid of one lane has its lane's name as its caption.
    let scale = &tile.panel.widgets[2];
    assert!(matches!(scale.kind, WidgetViewKind::Grid(_)));
    assert_eq!(scale.label, "Scale");
}

/// A step grid has no panel value: its cells are the data views', so the
/// values table holds the length knob beside it and nothing for the grid.
#[test]
fn a_step_grid_has_no_panel_value() {
    let parts = kudelma_core::create_engine(crate::registry(true), kudelma_core::EngineConfig::default());
    let mut controller = parts.controller;
    let module = controller.add_module(&test_modules::SEQUENCE).unwrap();
    controller.commit().unwrap();
    let mut values = PanelValues::new();
    update_panel_values(&mut values, &controller, &Hierarchy::flat(), &BTreeMap::new());
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let knob = widgets.iter().position(|w| w.binds("length")).unwrap();
    assert!(values.get(module.0, knob).is_some(), "the knob");
    for (index, widget) in widgets.iter().enumerate() {
        if widget.data_slot().is_some() {
            assert!(values.get(module.0, index).is_none(), "grid {index}");
        }
    }
}

/// The Curve module's curve runs over a bar, so its points snap across to
/// four steps a beat of the patch's time signature, and up to 16 even
/// steps: 16 across in 4/4, 12 in 3/4 once the Transport's beats change
/// (panel-widgets.md, Curve, Snap).
#[test]
fn a_curve_over_a_bar_snaps_to_its_beats() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let transport = parts
        .controller
        .add_module(&kudelma_modules::transport::TRANSPORT)
        .unwrap();
    parts.controller.add_module(&env::CURVE).unwrap();
    let snap = |controller: &kudelma_core::Controller| {
        let scene = build_flat(controller, &BTreeMap::new(), &BTreeMap::new());
        scene
            .modules()
            .iter()
            .flat_map(|tile| &tile.panel.widgets)
            .find_map(|widget| match &widget.kind {
                WidgetViewKind::Curve(view) => Some(view.snap),
                _ => None,
            })
            .expect("the curve")
    };
    assert_eq!(snap(&parts.controller), [16, 16]);
    parts
        .controller
        .set_param(
            transport,
            param!(kudelma_modules::transport::TRANSPORT, "beats").index(),
            3.0,
        )
        .unwrap();
    assert_eq!(snap(&parts.controller), [12, 16]);
}

/// Of two XY scopes that take turns on one module, only the one shown asks
/// for a probe, so the hidden one's settings never reach the drawing: the
/// Chaotic Source draws its maps as dots and its flows as lines.
#[test]
fn only_the_shown_xy_scope_asks_for_a_probe() {
    use kudelma_modules::chaos::CHAOTIC_SOURCE;
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let c = &mut parts.controller;
    let source = c.add_module(&CHAOTIC_SOURCE).unwrap();
    c.commit().unwrap();
    let shown = xy_outputs(c, &[source.0]);
    assert_eq!(shown.len(), 1);
    assert!(shown[0].dots, "Logistic: dots");
    assert_eq!(shown[0].source, crate::live::XySource::State(source));
    c.set(source, param!(CHAOTIC_SOURCE, "system"), 2.0).unwrap();
    let shown = xy_outputs(c, &[source.0]);
    assert_eq!(shown.len(), 1);
    assert!(!shown[0].dots, "Lorenz: a line");
}

/// The Chaotic Source's split picture stands beside a map's scope and goes
/// with Lorenz's and Stochastic's, and the tile keeps its width, so no
/// control moves when System does (oscillators.md, rule 42).
#[test]
fn the_split_picture_shows_for_the_maps_alone() {
    use kudelma_modules::chaos::CHAOTIC_SOURCE;
    let system = CHAOTIC_SOURCE.param_index("system").unwrap();
    let (face, _) = CHAOTIC_SOURCE.face().expect("a face");
    let mut values: Vec<f32> = CHAOTIC_SOURCE.params.iter().map(|p| p.default).collect();
    let mut panel = |choice: f32| {
        values[system] = choice;
        crate::scene::panel_for(&CHAOTIC_SOURCE, &values)
    };
    for (choice, shown) in [(0.0, true), (1.0, true), (2.0, false), (3.0, false)] {
        let panel = panel(choice);
        assert_eq!(!panel.widgets[face].hidden, shown, "system {choice}");
        assert_eq!(panel.width, 14, "system {choice}");
    }
}

/// A mixer slot's bar and its fader's cap share one scale: a full-scale
/// input at unity gain meets the cap, at three quarters of the travel;
/// quieter sits below it; from 0 dB the level is over (module-faces.md, The
/// Levels face).
#[test]
fn a_slots_level_meets_the_cap_at_full_scale() {
    let spec = &kudelma_modules::mix::MIXER.params[kudelma_core::param_index!(kudelma_modules::mix::MIXER, "level1")];
    let cap = spec.normalize(1.0);
    let (place, over, db) = crate::scene::slot_place(1.0, 1.0, spec);
    assert!((place - cap).abs() < 1e-5, "{place} against the cap at {cap}");
    assert!(over, "full scale at unity is 0 dB");
    assert!(db.abs() < 1e-4);
    assert!((cap - 0.75).abs() < 1e-5);
    // 20 dB down sits at the taper's -20 dB point, not near the floor.
    let (quiet, over, _) = crate::scene::slot_place(40.0 / 60.0, 1.0, spec);
    assert!((quiet - 0.45).abs() < 1e-3 && !over, "{quiet}");
    // Full scale through a fader at the top, +6 dB, is at the top, and
    // over; 1 dB under full scale is not.
    let (top, over, _) = crate::scene::slot_place(1.0, 2.0, spec);
    assert!((top - 1.0).abs() < 1e-5 && over);
    let (_, over, _) = crate::scene::slot_place(59.0 / 60.0, 1.0, spec);
    assert!(!over);
    assert_eq!(
        crate::scene::slot_place(0.0, 1.0, spec),
        (0.0, false, f32::NEG_INFINITY)
    );
}

/// A lamp beside a jack stands between the jack and its label, inside the
/// tile, on its port's row; every output label on that side moves in by
/// the same room (module-faces.md, A lamp beside one jack).
#[test]
fn a_lamp_stands_beside_its_jack_and_moves_the_labels_in() {
    for module in [&logic::MEMORY, &logic::COUNTER, &logic::STATE_MACHINE] {
        let tile = tile_of(module, &[]);
        let (index, port) = tile
            .panel
            .widgets
            .iter()
            .enumerate()
            .find_map(|(index, widget)| match widget.kind {
                WidgetViewKind::Light { beside: Some(port), .. } => Some((index, port)),
                _ => None,
            })
            .unwrap();
        let lamp = tile.widget_bounds(index).unwrap();
        let row = tile.port_row(true, port);
        let jack = tile.output_position(port);
        assert_eq!((lamp.y, lamp.height), (row.y, row.height), "{}", module.id);
        assert!(
            lamp.x + lamp.width <= jack.x,
            "{}: the lamp is left of its jack",
            module.id
        );
        let shifted = tile.output_position(port).x - tile.label_start(true, port);
        assert!(
            shifted <= lamp.x + lamp.width * 0.5,
            "{}: the label starts past the lamp",
            module.id
        );
        // Every output label starts on one edge, past the lamp's cell and
        // the word gap, whatever its jack's shape.
        let edge = |output| tile.output_position(output).x - tile.label_start(true, output);
        // The label ends a word gap short of the lamp's cell.
        let cell_left = lamp.x + (lamp.width - kudelma_style::DARK.faces.lamp.cell) * 0.5;
        let gap = cell_left - edge(port);
        assert!(
            (gap - kudelma_style::DARK.chrome.space.gap).abs() < 0.01,
            "{}: {gap}",
            module.id
        );
        for output in 0..tile.outputs.len() {
            assert_eq!(edge(output), edge(port), "{} output {output}", module.id);
        }
    }
}

/// State Machine's Changed lamp stands in the same line as its gate lamp
/// column, and its output column grows by two grid units for it, so
/// "Changed" is whole at 100% (module-faces.md, A lamp beside one jack).
#[test]
fn state_machines_lamps_stand_in_one_line() {
    let tile = tile_of(&logic::STATE_MACHINE, &[]);
    let kinds = || tile.panel.widgets.iter().enumerate();
    let column = kinds()
        .find(|(_, widget)| matches!(widget.kind, WidgetViewKind::Face(_)))
        .and_then(|(index, _)| tile.widget_bounds(index))
        .unwrap();
    let lamp = kinds()
        .find(|(_, widget)| matches!(widget.kind, WidgetViewKind::Light { beside: Some(_), .. }))
        .and_then(|(index, _)| tile.widget_bounds(index))
        .unwrap();
    let centre = |rect: kudelma_ui_core::Rect| rect.x + rect.width * 0.5;
    assert!((centre(column) - centre(lamp)).abs() < 0.01, "{column:?} {lamp:?}");
    assert_eq!(
        tile.output_column(),
        f32::from(kudelma_canvas::BESIDE_COLUMNS + 2) * kudelma_canvas::GRID
    );
}

/// The Additive's numbers stand in the empty port rows under Out: each
/// target is its input's row on the outputs' side, and each box is level
/// with the row and ends where the outputs' labels end (panels.md, Beside
/// an input).
#[test]
fn numbers_stand_in_the_empty_port_rows() {
    let tile = tile_of(&kudelma_modules::osc::ADDITIVE, &[]);
    let labels_end = tile.output_position(0).x - tile.label_start(true, 0);
    for (widget, input) in [(0, 1), (1, 2), (2, 3)] {
        let (bounds, row) = (tile.widget_bounds(widget).unwrap(), tile.port_row(false, input));
        assert_eq!((bounds.y, bounds.height), (row.y, row.height), "widget {widget}");
        assert!(bounds.x >= row.x + row.width, "clear of the input's row");
        assert!((bounds.x + bounds.width - labels_end).abs() < 0.01, "{bounds:?}");
    }
}

/// The Additive's wave and its bars share one well: the face knows how high
/// the bars under it are, and the bars draw no well of their own.
#[test]
fn the_additives_wave_and_bars_share_one_well() {
    let tile = tile_of(&kudelma_modules::osc::ADDITIVE, &[]);
    let widgets = &tile.panel.widgets;
    let face = widgets.iter().position(|w| w.face().is_some()).unwrap();
    let (over, under) = (tile.widget_bounds(face).unwrap(), tile.widget_bounds(face + 1).unwrap());
    let WidgetViewKind::Grid(grid) = &widgets[face + 1].kind else {
        panic!("the bars");
    };
    assert!(grid.under_face && !grid.enlarged().under_face);
    let units = f32::from(widgets[face].face().unwrap().bars_below);
    assert!(units > 0.0);
    assert_eq!(
        (over.x, over.width, over.y + over.height),
        (under.x, under.width, under.y)
    );
}

/// State Machine's lamps stand level with its Event inputs, so each gate's
/// row says "State 2" beside its lamp, whole, and a lit lamp cannot read as
/// an event's (module-faces.md, The lamp column, Names).
#[test]
fn state_machines_lamps_say_their_states() {
    let tile = tile_of(&logic::STATE_MACHINE, &[]);
    let column = tile
        .panel
        .widgets
        .iter()
        .position(|widget| matches!(widget.kind, WidgetViewKind::Face(_)))
        .and_then(|index| tile.widget_bounds(index))
        .unwrap();
    let mut said = Vec::new();
    kudelma_canvas::for_each_tile_text(&tile, &kudelma_style::DARK, |item| {
        if let kudelma_canvas::TextKind::Port(port) = item.kind
            && port.output
            && port.index < 8
        {
            assert!(item.anchor.x <= column.x, "the name is left of its lamp");
            said.push(item.content.to_string());
        }
    });
    let want: Vec<String> = (1..=8).map(|state| format!("State {state}")).collect();
    assert_eq!(said, want);
}

/// Every face handle in the registry has a title for its hover text, an
/// envelope's too, whose boxes draw no label, and no two handles of a face
/// share one (module-faces.md, Handles that overlap).
#[test]
fn every_face_handle_has_a_title_of_its_own() {
    let mut envelope = Vec::new();
    for d in kudelma_modules::registry().iter() {
        let panel = panel_view(d);
        for (index, widget) in panel.widgets.iter().enumerate() {
            let WidgetViewKind::Face(face) = &widget.kind else {
                continue;
            };
            let mut titles = Vec::new();
            for handle in 0..face.handles.len() {
                let title = panel.handle_title(index, handle).expect("a handle's title");
                assert!(!title.trim().is_empty(), "{}: handle {handle}", d.id);
                assert!(!titles.contains(&title), "{}: two called {title}", d.id);
                titles.push(title);
            }
            if d.id == kudelma_modules::env::ENVELOPE.id {
                envelope = titles.iter().map(ToString::to_string).collect();
            }
        }
    }
    assert_eq!(envelope, ["Delay", "Attack", "Hold", "Decay", "Sustain", "Release"]);
}

/// Voice Split's names stand left of its lamps, whole, so a lit 3 on the
/// first output cannot read as "Out 3", and its two lines of words are whole
/// for every First and every number of voices (module-faces.md, Voice
/// numbers in the lamps).
#[test]
fn voice_splits_names_and_words_are_whole() {
    let split = &kudelma_modules::voice::SPLIT;
    let tile = tile_of(split, &[]);
    let column = tile
        .panel
        .widgets
        .iter()
        .position(|widget| matches!(widget.kind, WidgetViewKind::Face(_)))
        .and_then(|index| tile.widget_bounds(index))
        .unwrap();
    let mut said = Vec::new();
    let mut lines = 0;
    kudelma_canvas::for_each_tile_text(&tile, &kudelma_style::DARK, |item| match item.kind {
        kudelma_canvas::TextKind::Port(port) if port.output => {
            assert!(item.anchor.x <= column.x, "the name is left of its lamp");
            said.push(item.content.to_string());
        }
        kudelma_canvas::TextKind::Line(index, line) => {
            let kudelma_core::WidgetKind::Readout { text: Some(text), .. } = split.panel.widgets[index].kind else {
                return;
            };
            lines += 1;
            for (first, voices) in (1..=16).flat_map(|first| (1..=16).map(move |voices| (first, voices))) {
                let words = text(&kudelma_core::PanelRead {
                    displays: &[first as f32, voices as f32],
                    params: &[first as f32],
                    tempo: 120.0,
                    quarters_per_bar: 4.0,
                    inputs_cabled: 0,
                    data: &[],
                    link: None,
                });
                let words = words.lines().nth(line).unwrap();
                let wide = kudelma_canvas::text_width(words, item.size);
                assert!(wide <= item.width, "{words:?} is {wide} px in {}", item.width);
            }
        }
        _ => {}
    });
    let want: Vec<String> = (1..=8).map(|output| format!("Out {output}")).collect();
    assert_eq!(said, want);
    assert_eq!(lines, 2);
}
