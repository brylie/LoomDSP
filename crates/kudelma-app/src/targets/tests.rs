use super::*;
use kudelma_core::{input, output};
use kudelma_modules::{display, filter, logic, note, test_modules};

/// A patch with a Memory, whose light is `state`, and a Level Meter
/// on its output, whose meter shares the name `out` with the output.
fn patch() -> (crate::App, u32, u32) {
    let mut app = crate::App::new(crate::tests::app_args());
    let env = app.session.controller.add_module(&logic::MEMORY).unwrap();
    let meter = app.session.controller.add_module(&display::METER).unwrap();
    app.session
        .controller
        .connect_ports(env, output!(logic::MEMORY, "out"), meter, input!(display::METER, "in"))
        .unwrap();
    app.commit();
    (app, env.0, meter.0)
}

/// Rule 10: a parameter, then an output, then an input, then a display
/// value. A light is found by its display value, and a meter that
/// shares a port's name by `display:`.
#[test]
fn names_find_parameters_ports_then_lights_and_meters() {
    let (app, env, meter) = patch();
    let graph = app.session.controller.graph();
    let h = &app.session.hierarchy;
    assert!(matches!(find(graph, h, env, "mode"), Ok(Part::Control(..))));
    assert!(matches!(
        find(graph, h, env, "a"),
        Ok(Part::Port(PortRef { output: false, .. }))
    ));
    let light = find(graph, h, env, "state").unwrap();
    assert!(matches!(light, Part::Display(..)));
    assert_eq!(name(graph, h, light), Some(format!("{env}:state")));

    let out = find(graph, h, meter, "out").unwrap();
    assert!(matches!(out, Part::Port(PortRef { output: true, .. })), "{out:?}");
    let display = find(graph, h, meter, "display:out").unwrap();
    assert!(matches!(display, Part::Display(..)));
    assert_eq!(name(graph, h, display), Some(format!("{meter}:display:out")));
    assert_eq!(name(graph, h, out), Some(format!("{meter}:out")));
    // The meter and its level history show the same output: the kind
    // tells them apart, with no counter.
    assert_eq!(find(graph, h, meter, "display:meter:out"), Ok(display));
    let history = find(graph, h, meter, "display:level_history:out").unwrap();
    assert!(
        matches!(history, Part::Display(..)) && history != display,
        "{history:?}"
    );
    assert_eq!(
        name(graph, h, history),
        Some(format!("{meter}:display:level_history:out"))
    );
    assert!(find(graph, h, meter, "display:meter:out:2").is_err(), "one meter only");

    let error = find(graph, h, env, "nonsense").unwrap_err();
    assert!(
        error.contains("no control, port, light, meter, or data widget `nonsense`"),
        "{error}"
    );
    let error = find(graph, h, env, "display:mode").unwrap_err();
    assert!(error.contains("no display `mode`"), "{error}");

    let badge = find(graph, h, env, "badge:out").unwrap();
    assert!(matches!(badge, Part::Badge(PortRef { output: true, .. })));
    assert_eq!(name(graph, h, badge), Some(format!("{env}:badge:out")));
    // No assignment, so no badge is drawn.
    assert!(
        world_bounds(&app.session.scene, &app.session.values, badge)
            .unwrap_err()
            .contains("no badge")
    );
    assert!(find(graph, h, env, "badge:a").is_err(), "inputs have no badge");
}

/// Every port, control, light, meter, and badge of every module has a
/// name that finds it again, with a prefix only where the plain name
/// finds something else: the Multimode Filter's `cutoff` input shares its name with
/// the `cutoff` parameter, so it is `input:cutoff`.
#[test]
fn every_part_of_every_module_round_trips_through_its_name() {
    let mut app = crate::App::new(crate::tests::app_args());
    for descriptor in kudelma_modules::ALL {
        // A new patch has its one Transport already.
        let id = match app.session.controller.add_module(descriptor) {
            Err(kudelma_core::KudelmaError::SecondTransport(existing)) => existing.0,
            added => added.unwrap().0,
        };
        let graph = app.session.controller.graph();
        let h = &app.session.hierarchy;
        let mut parts = Vec::new();
        for (index, widget) in descriptor.panel.widgets.iter().enumerate() {
            parts.push(if widget.is_control() {
                Part::Control(id, index)
            } else if widget.data_slot().is_some() || widget.serves_grid().is_some() {
                // A step grid, and the app lists that serve it.
                Part::Data(id, index)
            } else {
                Part::Display(id, index)
            });
        }
        for (output, ports) in [(false, descriptor.inputs), (true, descriptor.outputs)] {
            for index in 0..ports.len() {
                let port = PortRef {
                    module: id,
                    output,
                    index,
                };
                parts.push(Part::Port(port));
                if output {
                    parts.push(Part::Badge(port));
                }
            }
        }
        for part in parts {
            let text = name(graph, h, part).unwrap_or_else(|| panic!("{}: no name for {part:?}", descriptor.id));
            let (module, rest) = text.split_once(':').unwrap();
            assert_eq!(module.parse::<u32>().unwrap(), id);
            assert_eq!(find(graph, h, id, rest), Ok(part), "{}: {text}", descriptor.id);
        }
    }
}

/// A data widget is found by its slot's name, after everything else, and
/// `data:` finds a data widget only; `show:` finds a grid's attribute
/// picker. `test.sequence`'s Rows slot is named
/// `length`, as its parameter is, so it takes `data:`; its `pattern` slot's
/// name is its own. Every widget's name finds it again.
#[test]
fn a_data_widget_shares_its_name_and_round_trips() {
    let mut app = crate::App::new(crate::tests::app_args());
    let seq = app.session.controller.add_module(&test_modules::SEQUENCE).unwrap().0;
    let graph = app.session.controller.graph();
    let h = &app.session.hierarchy;
    let widgets = test_modules::SEQUENCE.panel.widgets;
    let grid = |slot: &str| widgets.iter().position(|w| w.data_slot() == Some(slot)).unwrap();
    let rows = Part::Data(seq, grid("length"));
    assert!(
        matches!(find(graph, h, seq, "length"), Ok(Part::Control(..))),
        "the parameter comes first"
    );
    assert_eq!(find(graph, h, seq, "data:length"), Ok(rows));
    assert_eq!(name(graph, h, rows), Some(format!("{seq}:data:length")));
    let pattern = Part::Data(seq, grid("pattern"));
    assert_eq!(find(graph, h, seq, "pattern"), Ok(pattern), "a name of its own");
    assert_eq!(name(graph, h, pattern), Some(format!("{seq}:pattern")));
    // The grid's attribute picker has one name, by its grid's slot.
    let picker = Part::Data(
        seq,
        widgets.iter().position(|w| w.shows_grid() == Some("pattern")).unwrap(),
    );
    assert_eq!(find(graph, h, seq, "show:pattern"), Ok(picker));
    assert_eq!(name(graph, h, picker), Some(format!("{seq}:show:pattern")));
    assert!(
        find(graph, h, seq, "show:length").is_err(),
        "the Rows grid has no picker"
    );
    assert!(find(graph, h, seq, "chord:root:pattern").is_err(), "no chord lists");
    for (index, widget) in widgets.iter().enumerate() {
        let part = if widget.is_control() {
            Part::Control(seq, index)
        } else {
            Part::Data(seq, index)
        };
        let text = name(graph, h, part).expect("a name");
        let (_, rest) = text.split_once(':').unwrap();
        assert_eq!(find(graph, h, seq, rest), Ok(part), "{text}");
    }
    let error = find(graph, h, seq, "data:position").unwrap_err();
    assert!(error.contains("no data widget `position`"), "{error}");
}

/// The prefixes, and what the lookup refuses.
#[test]
fn prefixes_and_errors() {
    let mut app = crate::App::new(crate::tests::app_args());
    let svf = app.session.controller.add_module(&filter::SVF).unwrap().0;
    let graph = app.session.controller.graph();
    let h = &app.session.hierarchy;
    assert!(matches!(find(graph, h, svf, "cutoff"), Ok(Part::Control(..))));
    let input = find(graph, h, svf, "input:cutoff").unwrap();
    assert!(matches!(input, Part::Port(PortRef { output: false, .. })));
    assert_eq!(name(graph, h, input), Some(format!("{svf}:input:cutoff")));
    assert!(matches!(
        find(graph, h, svf, "output:low_pass"),
        Ok(Part::Port(PortRef { output: true, .. }))
    ));
    let error = find(graph, h, svf, "input:low_pass").unwrap_err();
    assert!(error.contains("no input `low_pass`"), "{error}");
    let error = find(graph, h, svf, "output:cutoff").unwrap_err();
    assert!(error.contains("no output `cutoff`"), "{error}");
    assert_eq!(find(graph, h, 999, "cutoff"), Err("no module 999".to_string()));
    assert_eq!(name(graph, h, Part::Control(999, 0)), None);
    assert_eq!(name(graph, h, Part::Control(svf, 99)), None);
    let gone = PortRef {
        module: svf,
        output: true,
        index: 99,
    };
    assert_eq!(name(graph, h, Part::Port(gone)), None);
    // Not on the canvas: the scene has no module 999.
    assert!(world_bounds(&app.session.scene, &app.session.values, Part::Control(999, 0)).is_err());
    assert!(
        world_bounds(
            &app.session.scene,
            &app.session.values,
            Part::Port(PortRef { module: 999, ..gone })
        )
        .is_err()
    );
}

/// On a sub-patch tile a name finds a surface control by its exposed name
/// and a port by its name, with the `input:` and `output:` prefixes, and
/// the name round-trips; a port tile inside has its one port. Displays and
/// badges are not on these tiles.
#[test]
fn names_find_sub_patch_tiles_and_port_tiles() {
    let ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    let graph = ui.app().session.controller.graph();
    let h = &ui.app().session.hierarchy;
    let port = |module, output, index| Part::Port(PortRef { module, output, index });
    assert_eq!(find(graph, h, 2, "cutoff"), Ok(Part::Control(2, 0)));
    assert_eq!(find(graph, h, 2, "pitch"), Ok(port(2, false, 0)));
    assert_eq!(find(graph, h, 2, "gate"), Ok(port(2, false, 1)));
    assert_eq!(find(graph, h, 2, "out"), Ok(port(2, true, 0)));
    assert_eq!(find(graph, h, 2, "filter"), Ok(port(2, true, 1)));
    assert_eq!(find(graph, h, 2, "output:out"), Ok(port(2, true, 0)));
    assert_eq!(find(graph, h, 2, "input:pitch"), Ok(port(2, false, 0)));
    assert!(find(graph, h, 2, "input:out").unwrap_err().contains("no input `out`"));
    assert!(find(graph, h, 2, "display:cutoff").unwrap_err().contains("no display"));
    assert!(find(graph, h, 2, "badge:out").is_err());
    assert!(find(graph, h, 2, "nonsense").unwrap_err().contains("(Voice)"));
    assert_eq!(name(graph, h, Part::Control(2, 0)), Some("2:cutoff".to_string()));
    assert_eq!(name(graph, h, port(2, false, 0)), Some("2:pitch".to_string()));
    assert_eq!(name(graph, h, port(2, true, 1)), Some("2:filter".to_string()));
    assert_eq!(name(graph, h, Part::Control(2, 9)), None);
    assert_eq!(name(graph, h, port(2, true, 9)), None);

    let voice = kudelma_patch::ModulePath::top(2);
    let input = h.id_at(&voice, 1).unwrap().0;
    let output = h.id_at(&voice, 8).unwrap().0;
    assert_eq!(find(graph, h, input, "out"), Ok(port(input, true, 0)));
    assert!(find(graph, h, input, "in").is_err(), "a Sub-patch Input has no input");
    assert_eq!(find(graph, h, output, "in"), Ok(port(output, false, 0)));
    assert_eq!(name(graph, h, port(input, true, 0)), Some(format!("{input}:out")));
    assert_eq!(name(graph, h, port(input, false, 0)), None);
    assert_eq!(find(graph, h, 999, "cutoff"), Err("no module 999".to_string()));
}

/// `param:` names a module's own parameter only, and `exposed:` an item a
/// sub-patch tile exposes only. Each says which to use on the other kind
/// of tile (`docs/design/ui-layer.md`, section 4, rule 2).
#[test]
fn param_and_exposed_prefixes_name_one_kind() {
    let ui = crate::ui_test::Ui::open("nested-subtractive.ron");
    let graph = ui.app().session.controller.graph();
    let h = &ui.app().session.hierarchy;
    // Tile 2 is the Voice sub-patch: its Cutoff is exposed.
    assert_eq!(find(graph, h, 2, "exposed:cutoff"), Ok(Part::Control(2, 0)));
    let error = find(graph, h, 2, "param:cutoff").unwrap_err();
    assert!(error.contains("use `exposed:cutoff`"), "{error}");
    let error = find(graph, h, 2, "exposed:nonsense").unwrap_err();
    assert!(error.contains("exposes no `nonsense`"), "{error}");

    let mut app = crate::App::new(crate::tests::app_args());
    let svf = app.session.controller.add_module(&filter::SVF).unwrap().0;
    let graph = app.session.controller.graph();
    let h = &app.session.hierarchy;
    assert_eq!(find(graph, h, svf, "param:cutoff"), find(graph, h, svf, "cutoff"));
    // The filter also has an input named `cutoff`: the prefix never finds it.
    assert!(matches!(find(graph, h, svf, "param:cutoff"), Ok(Part::Control(..))));
    let error = find(graph, h, svf, "param:lowpass").unwrap_err();
    assert!(error.contains("no control for a parameter `lowpass`"), "{error}");
    let error = find(graph, h, svf, "exposed:cutoff").unwrap_err();
    assert!(error.contains("use `param:cutoff`"), "{error}");
}

/// A kinded display name keeps a colon in its bound name: only a number
/// at the end is a count.
#[test]
fn a_kinded_name_counts_only_a_number_at_the_end() {
    let (app, _, meter) = patch();
    let graph = app.session.controller.graph();
    let h = &app.session.hierarchy;
    let history = find(graph, h, meter, "display:level_history:out").unwrap();
    assert_eq!(find(graph, h, meter, "display:level_history:out:1"), Ok(history));
    assert!(
        find(graph, h, meter, "display:level_history:o:ut").is_err(),
        "`o:ut` is one name, which no display binds"
    );
}

/// Every display kind has its own word, and a control has none of a
/// display's (ui-layer.md, section 4, rule 2).
#[test]
fn every_display_kind_has_its_word() {
    let kinds = [
        (WidgetKind::Light, "light"),
        (
            WidgetKind::Readout {
                width: 3,
                height: 2,
                text: None,
                empty: None,
                status: None,
                strip: false,
                lines: 0,
            },
            "readout",
        ),
        (WidgetKind::Meter, "meter"),
        (WidgetKind::Scope, "scope"),
        (WidgetKind::LevelHistory, "level_history"),
        (WidgetKind::Spectrum, "spectrum"),
        (
            WidgetKind::XyScope {
                y: "y",
                trail: None,
                unipolar: false,
                dots: false,
                state: false,
            },
            "xy_scope",
        ),
        (WidgetKind::Knob, "control"),
    ];
    for (kind, word) in kinds {
        assert_eq!(display_word(&kind), word, "{kind:?}");
    }
}

/// A chord list is found by `chord:`, its field's word, and its grid's
/// slot, its only name, and the name finds it again.
#[test]
fn a_chord_list_is_named_by_its_field_and_slot() {
    let mut app = crate::App::new(crate::tests::app_args());
    let chord = app.session.controller.add_module(&note::CHORD_SEQUENCER).unwrap().0;
    let graph = app.session.controller.graph();
    let h = &app.session.hierarchy;
    let widgets = note::CHORD_SEQUENCER.panel.widgets;
    for field in kudelma_core::ChordField::ALL {
        let index = widgets
            .iter()
            .position(|w| w.picks_chord() == Some(("chords", field)))
            .unwrap();
        let part = Part::Data(chord, index);
        let text = format!("chord:{}:chords", field.word());
        assert_eq!(find(graph, h, chord, &text), Ok(part));
        assert_eq!(name(graph, h, part), Some(format!("{chord}:{text}")));
    }
    assert!(find(graph, h, chord, "chord:root:pattern").is_err());
    assert!(find(graph, h, chord, "chord:octave:chords").is_err());
}
