//! Headers, icons, labels, signal types, drops, and empty slots.

use super::*;
use kudelma_core::{param, param_index};
use kudelma_modules::{distort, dynamics, env, eq, filter, io, lfo, logic, osc, structure, test_modules, time};

/// A tile's header names its family's icon, not a colour, and its hover
/// text names the family first and the type ID as the name (ADR-0029,
/// ADR-0052; the header's fill is the same for every family, which the
/// canvas's `every_header_is_neutral` checks).
#[test]
fn headers_show_their_family() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let cases = [
        (&osc::OSCILLATOR, kudelma_core::Family::Sources),
        (&lfo::LFO, kudelma_core::Family::Modulation),
        (&logic::DIVIDE, kudelma_core::Family::TimeAndRhythm),
        (&io::UNIT_DELAY, kudelma_core::Family::LevelAndRouting),
    ];
    for (kind, _) in cases {
        parts.controller.add_module(kind).unwrap();
    }
    let scene = build_flat(&parts.controller, &BTreeMap::new(), &BTreeMap::new());
    for (tile, (kind, family)) in scene.modules().iter().zip(cases) {
        assert_eq!(tile.icon, Some(family.icon()), "{kind}");
        assert!(
            tile.hover.description.starts_with(&format!("{}. ", family.label())),
            "{kind}"
        );
        assert_eq!(tile.hover.name.as_deref(), Some(kind.id));
    }
}

/// A tile with no family shows no icon: an empty slot, which holds no
/// part, and a module this build does not know, whose descriptor is
/// missing (visual-system.md, Family icons).
#[test]
fn an_empty_slot_and_an_unknown_module_have_no_icon() {
    let mut app = crate::ui_test::open_app("polysynth.ron");
    let missing = ModuleId(100);
    app.session
        .controller
        .add_unknown_with_id(
            missing,
            kudelma_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: BTreeMap::new(),
                ranges: BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: Vec::new(),
            },
        )
        .unwrap();
    app.commit();
    let unknown = app.session.scene.module(missing.0).expect("the unknown module's tile");
    assert_eq!(unknown.icon, None, "an unknown module");

    let text = "Patch(version: 1, metadata: Metadata(name: \"Slot\"), modules: [\
        PatchModule(id: 1, kind: \"core.osc.oscillator@1\"), \
        PatchModule(id: 2, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.effect@1\"))), \
        PatchModule(id: 3, kind: \"core.io.audio-out@1\")], \
        cables: [PatchCable(from: (1, \"out\"), to: (2, \"in\")), PatchCable(from: (2, \"out\"), to: (3, \"in\"))])";
    let patch = kudelma_patch::Patch::from_ron(text).unwrap();
    let loaded = crate::Loaded::read(
        kudelma_core::EngineConfig::default(),
        false,
        crate::Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    let scene = build(
        &loaded.controller,
        &loaded.hierarchy,
        &kudelma_patch::ModulePath::root(),
        &loaded.positions,
        &loaded.sizes,
    );
    let slot = scene.module(2).expect("the slot's tile");
    assert_eq!(slot.icon, None, "an empty slot");
    assert_eq!(
        scene.module(1).and_then(|tile| tile.icon),
        Some(kudelma_core::Family::Sources.icon())
    );
}

/// Inside a sub-patch, its Patch In and Patch Out tiles show the plug,
/// the Interface family's icon, and a sub-patch inside it shows the
/// sub-patch's (visual-system.md, Family icons; the #944 plan's answers 2
/// and 4).
#[test]
fn patch_in_and_out_show_the_plug() {
    let mut app = crate::ui_test::open_app("nested-subtractive.ron");
    app.show_level(&kudelma_patch::ModulePath::top(2));
    let scene = &app.session.scene;
    let plug = Some(kudelma_core::Family::Interface.icon());
    let mut seen = (0, 0, 0);
    for tile in scene.modules() {
        let kind = tile.hover.name.as_deref().unwrap_or_default();
        if kind.starts_with(structure::INPUT.id) {
            assert_eq!(tile.icon, plug, "{}", tile.title);
            seen.0 += 1;
        } else if kind.starts_with(structure::OUTPUT.id) {
            assert_eq!(tile.icon, plug, "{}", tile.title);
            seen.1 += 1;
        } else if kind == kudelma_patch::SUBPATCH_KIND {
            assert_eq!(tile.icon, Some(SUB_PATCH_ICON), "{}", tile.title);
            seen.2 += 1;
        }
    }
    assert_eq!(
        seen,
        (2, 2, 1),
        "Voice's two inputs, two outputs, and the Filter sub-patch"
    );
}

/// A filled slot shows its part's family icon: inside the effect chain,
/// each slot holds an effect and shows that module's family's icon (the
/// #944 plan's answer 4; visual-system.md, Family icons).
#[test]
fn a_filled_slot_shows_its_parts_icon() {
    let mut app = crate::ui_test::open_app("effect-chain.ron");
    app.show_level(&kudelma_patch::ModulePath::top(5));
    let registry = app.session.controller.registry();
    let mut seen = 0;
    for (title, part) in [
        ("Effect 1", eq::EQ.id),
        ("Effect 2", dynamics::DYNAMICS.id),
        ("Effect 3", time::DELAY.id),
    ] {
        let tile = app
            .session
            .scene
            .modules()
            .iter()
            .find(|tile| tile.title == title)
            .unwrap_or_else(|| panic!("{title}'s tile"));
        let family = registry.resolve(part).expect("the part's descriptor").family;
        assert_eq!(tile.icon, Some(family.icon()), "{title}");
        seen += 1;
    }
    assert_eq!(seen, 3);
}

#[test]
fn tiles_show_labels_not_names() {
    // panels.md, Labels and hover text: Clock Divide's `division` knob
    // says "Division", and its hover text gives no name, which reads the
    // same (ADR-0076: a key comes from its label).
    let divide = &logic::DIVIDE;
    let knob = &panel_view(divide).widgets[1];
    assert_eq!(knob.label, "Division");
    assert_eq!(knob.hover.description, "How many clocks make one firing.");
    assert_eq!(knob.hover.name, None, "`division` reads the same as \"Division\"");
    let reset = port_view(
        divide.inputs[1].label,
        &divide.inputs[1],
        divide,
        &[],
        kudelma_core::Width::MONO,
    );
    assert_eq!(reset.label, "Reset");
    assert_eq!(reset.hover.name, None, "`reset` reads the same as \"Reset\"");
    assert!(reset.hover.description.contains("Usually 0 to 1."));
}

/// A choice widget reads its names from the parameter (panels.md,
/// Choice names), so it shows the same words as the inspector.
#[test]
fn choice_widgets_show_the_parameter_choice_names() {
    let lfo = &lfo::LFO;
    let view = panel_view(lfo);
    // The face comes first, so the rate mode is the second widget.
    let WidgetViewKind::Select { options, .. } = &view.widgets[1].kind else {
        panic!("the rate mode is a select list");
    };
    let shape = &lfo.params[param_index!(lfo::LFO, "rate_mode")];
    assert_eq!(
        options,
        &shape.options.choices.iter().map(|o| o.to_string()).collect::<Vec<_>>()
    );
}

/// The inspector keeps a hidden parameter and says which choice does
/// not use it (ADR-0030).
#[test]
fn the_inspector_marks_a_hidden_parameter() {
    let mut app = crate::tests::app();
    let env = app.session.controller.add_module(&env::ENVELOPE).unwrap();
    app.session
        .controller
        .set(env, param!(env::ENVELOPE, "mode"), 1.0)
        .unwrap();
    let _ = app.send(crate::Message::Inspector(crate::inspector::Message::SelectModule(
        env.0,
    )));
    let crate::inspector::Inspector::Module(rows) = app.inspector_model() else {
        panic!("the envelope's rows");
    };
    let note = |label: &str| rows.params.iter().find(|p| p.label == label).unwrap().unused.clone();
    assert_eq!(note("Sustain").as_deref(), Some("Not used in AD"));
    assert_eq!(note("Attack"), None);
}

/// The Wave Shaper's inspector keeps Harmonic, hidden in every curve but
/// Harmonic, and names the curve that does not use it (shapers.md,
/// Parameters).
#[test]
fn the_shaper_s_inspector_says_why_harmonic_is_hidden() {
    let mut app = crate::tests::app();
    let shaper = app.session.controller.add_module(&distort::shaper::SHAPER).unwrap();
    app.session
        .controller
        .set(shaper, param!(distort::shaper::SHAPER, "curve"), 3.0)
        .unwrap();
    let _ = app.send(crate::Message::Inspector(crate::inspector::Message::SelectModule(
        shaper.0,
    )));
    let crate::inspector::Inspector::Module(rows) = app.inspector_model() else {
        panic!("the Wave Shaper's rows");
    };
    let note = |label: &str| rows.params.iter().find(|p| p.label == label).unwrap().unused.clone();
    assert_eq!(note("Harmonic").as_deref(), Some("Not used in Fold"));
    assert_eq!(note("Drive"), None);
}

/// Each slot in a long chain gets a tile and the scene follows its ends
/// within a linear budget (sub-patches.md, Empty slots).
#[test]
fn a_long_chain_of_empty_slots_builds_its_scene_with_one_walk() {
    const SLOTS: usize = 10_000;
    let mut modules = String::from(
        "PatchModule(id: 1, kind: \"core.osc.oscillator@1\"), PatchModule(id: 2, kind: \"core.io.audio-out@1\"),",
    );
    let mut cables = String::new();
    let mut from = 1;
    for n in 0..SLOTS {
        let id = 10 + n;
        modules.push_str(&format!(
            "PatchModule(id: {id}, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.effect@1\"))),"
        ));
        cables.push_str(&format!("PatchCable(from: ({from}, \"out\"), to: ({id}, \"in\")),"));
        from = id;
    }
    cables.push_str(&format!("PatchCable(from: ({from}, \"out\"), to: (2, \"in\")),"));
    let text =
        format!("Patch(version: 1, metadata: Metadata(name: \"Chain\"), modules: [{modules}], cables: [{cables}])");
    check_slot_scene(&text, SLOTS, SLOTS + 1, 2);
}

/// A 10,000-slot ring and a loop of 20 diamonds keep the answer that
/// nothing lies behind their ends. The scene reuses it for every cable.
#[test]
fn loops_of_empty_slots_build_their_scene_with_one_walk() {
    let slot = |id: u32| {
        format!("PatchModule(id: {id}, kind: \"core.struct.slot@1\", slot: Some(Slot(role: \"core.role.effect@1\"))),")
    };
    let cable = |from: u32, to: u32| format!("PatchCable(from: ({from}, \"out\"), to: ({to}, \"in\")),");
    let ring: Vec<u32> = (10..10_010).collect();
    let mut ring_text = (String::new(), String::new());
    for (n, id) in ring.iter().enumerate() {
        ring_text.0.push_str(&slot(*id));
        ring_text.1.push_str(&cable(*id, ring[(n + 1) % ring.len()]));
    }
    let mut diamonds = (String::new(), String::new());
    let levels = 20;
    let s = |k: u32| 10 + 3 * (k % levels);
    for k in 0..levels {
        let (a, b, c) = (s(k), s(k) + 1, s(k) + 2);
        for id in [a, b, c] {
            diamonds.0.push_str(&slot(id));
        }
        for (from, to) in [(a, b), (a, c), (b, s(k + 1)), (c, s(k + 1))] {
            diamonds.1.push_str(&cable(from, to));
        }
    }
    for ((modules, links), slots, cables) in [
        (ring_text, ring.len(), ring.len()),
        // A scene input has one source, so only one return from each
        // diamond is drawn.
        (diamonds, 3 * levels as usize, 3 * levels as usize),
    ] {
        let text =
            format!("Patch(version: 1, metadata: Metadata(name: \"Loop\"), modules: [{modules}], cables: [{links}])");
        check_slot_scene(&text, slots, cables, 0);
    }
}

/// Each signal type maps to its role, and through the style definition to
/// the role table's colour, a different one for each type (visual-system.md,
/// Signal colours and shapes; ADR-0054). `SignalType::colour` is gone: the
/// colours live in the definition alone.
#[test]
fn each_signal_type_takes_its_role_colour() {
    use kudelma_style::{DARK, SignalRole};
    let expected = [
        (SignalType::Audio, SignalRole::Audio, DARK.roles.audio),
        (SignalType::Modulation, SignalRole::Modulation, DARK.roles.modulation),
        (SignalType::Pitch, SignalRole::Pitch, DARK.roles.pitch),
        (SignalType::Gate, SignalRole::Gate, DARK.roles.gate),
        (SignalType::Phase, SignalRole::Phase, DARK.roles.phase),
    ];
    for (signal, role, colour) in expected {
        assert_eq!(signal_role(signal), role, "{signal:?}");
        assert_eq!(DARK.signal(signal_role(signal)), colour, "{signal:?}");
    }
    let hex = |c: kudelma_ui_core::Color| {
        let byte = |v: f32| (v * 255.0).round() as u8;
        [byte(c.r), byte(c.g), byte(c.b)]
    };
    let colours: Vec<[u8; 3]> = expected.iter().map(|(_, _, c)| hex(*c)).collect();
    assert_eq!(
        colours,
        [
            [0x35, 0xE6, 0xF5],
            [0x83, 0x99, 0xFF],
            [0xEC, 0x85, 0x4D],
            [0xF6, 0xDE, 0x5F],
            [0x91, 0x54, 0xF2]
        ],
        "the role table's values"
    );
    for (i, a) in colours.iter().enumerate() {
        for b in &colours[i + 1..] {
            assert_ne!(a, b, "each type its own colour");
        }
    }
}

/// Each signal type takes rule 2's jack shape: Audio a circle, Modulation a
/// diamond, Pitch a pill, Gate a square, and Phase a ring with a hand
/// (visual-system.md, Signal colours and shapes).
#[test]
fn each_signal_type_takes_its_jack_shape() {
    for (signal, shape) in [
        (SignalType::Audio, PortShape::Circle),
        (SignalType::Modulation, PortShape::Diamond),
        (SignalType::Pitch, PortShape::Pill),
        (SignalType::Gate, PortShape::Square),
        (SignalType::Phase, PortShape::PhaseRing),
    ] {
        assert_eq!(signal_shape(signal), shape, "{signal:?}");
    }
}

/// Every port of an example patch's scene has the shape of its descriptor's
/// signal type, so a swapped mapping or a port built another way shows; a
/// port of an unknown module is drawn as a hollow circle in dim text, the
/// shape and colour of no type (visual-system.md, Jacks).
#[test]
fn every_port_draws_its_types_shape() {
    let mut app = crate::ui_test::open_app("polysynth.ron");
    let missing = ModuleId(100);
    app.session
        .controller
        .add_unknown_with_id(
            missing,
            kudelma_core::UnknownModule {
                kind: "future.effect@1".into(),
                params: BTreeMap::new(),
                ranges: BTreeMap::new(),
                data: Default::default(),
                inputs: vec!["in".into()],
                outputs: vec!["out".into()],
                parameters: Vec::new(),
            },
        )
        .unwrap();
    app.commit();
    let scene = &app.session.scene;
    let graph = app.session.controller.graph();
    let mut seen = BTreeSet::new();
    for module in scene.modules() {
        let Some(node) = graph.node(ModuleId(module.id)).filter(|_| !module.unknown) else {
            continue;
        };
        let sides = [
            (
                &module.inputs,
                node.descriptor.inputs.iter().map(|p| p.signal).collect::<Vec<_>>(),
            ),
            (
                &module.outputs,
                node.descriptor.outputs.iter().map(|p| p.signal).collect(),
            ),
        ];
        for (ports, signals) in sides {
            for (port, signal) in ports.iter().zip(signals) {
                assert_eq!(port.shape, signal_shape(signal), "module {} {}", module.id, port.label);
                seen.insert(format!("{:?}", port.shape));
            }
        }
    }
    assert_eq!(seen.len(), 5, "the patch shows every shape: {seen:?}");

    let style = kudelma_style::DARK;
    let unknown = scene.module(missing.0).expect("the unknown module's tile");
    assert!(unknown.unknown);
    let geometry = kudelma_canvas::scene_shapes(scene, &style);
    for output in [false, true] {
        let centre = scene
            .port_position(kudelma_canvas::PortRef {
                module: missing.0,
                output,
                index: 0,
            })
            .unwrap();
        let jack = geometry
            .iter()
            .find(|s| {
                let [x, y, w, h] = s.rect();
                (x + w * 0.5 - centre.x).abs() < 1e-3 && (y + h * 0.5 - centre.y).abs() < 1e-3
            })
            .expect("a jack at the port");
        assert_eq!(jack.border(), kudelma_ui::paint::packed(style.surfaces.text_dim));
        assert_eq!(jack.fill()[3], 0.0, "hollow");
        assert_eq!(jack.rect()[2], style.canvas.jack.circle, "a circle's size");
        assert_eq!(jack.radius(), style.canvas.jack.circle * 0.5, "round");
    }
}

/// For every registered module and every test module, the inspector's rows
/// and the tile's controls take the same drops, each read from what the app
/// builds: a row with a control on the tile takes one exactly when one of
/// those controls does, and a row with none takes one when its parameter
/// does. So reverting either path, or a new widget kind or schedule edit,
/// makes a tile and the inspector disagree here (#431, modulation.md, Which
/// rows accept a drop).
#[test]
fn tiles_and_inspector_rows_take_the_same_drops() {
    let mut args = crate::tests::app_args();
    args.test_modules = true;
    let mut app = crate::App::new(args);
    let registry = kudelma_modules::registry();
    let mut checked = 0;
    let mut seen = 0;
    for d in registry.iter().chain(test_modules::ALL.iter().copied()) {
        let before = app.session.selection.clone();
        app.add_module(d, Point::new(0.0, 0.0));
        if app.session.selection == before {
            // Refused, as a second Transport is: select the patch's own.
            let (id, _) = app
                .session
                .controller
                .graph()
                .nodes()
                .find(|(_, node)| node.descriptor.id == d.id)
                .unwrap_or_else(|| panic!("{} was refused and the patch has none", d.id));
            app.session.selection = BTreeSet::from([id.0]);
        }
        let mut selected = app.session.selection.iter().copied();
        let (Some(id), None) = (selected.next(), selected.next()) else {
            panic!("{}: one module selected", d.id);
        };
        let crate::inspector::Inspector::Module(model) = app.inspector_model() else {
            continue;
        };
        let tile = &app.session.scene.module(id).unwrap().panel;
        assert_eq!(tile.widgets.len(), d.panel.widgets.len(), "{}", d.id);
        seen += 1;
        for row in &model.params {
            let spec = &d.params[row.index];
            let on_tile: Vec<bool> = tile
                .widgets
                .iter()
                .zip(d.panel.widgets)
                .filter(|(_, widget)| widget.binds(spec.name))
                .map(|(shown, _)| shown.accepts_modulation())
                .collect();
            let expected = if on_tile.is_empty() {
                spec.takes_modulation()
            } else {
                on_tile.contains(&true)
            };
            assert_eq!(row.accepts_drop, expected, "{}: {} ({on_tile:?})", d.id, spec.name);
            checked += 1;
        }
    }
    let modules = registry.iter().count() + test_modules::ALL.len();
    assert!(
        seen == modules && checked > 150,
        "every module's rows were checked: {checked} rows, {seen} of {modules} modules"
    );
}

/// A control captioned short, such as a mixer fader captioned "1", leads its
/// hover text with its full name, "Level 1", and so does its two-state
/// button, "Mute 1" (panels.md, principle 10).
#[test]
fn a_short_captions_hover_text_starts_with_the_full_name() {
    let view = panel_view(&kudelma_modules::mix::MIXER);
    let titles: Vec<_> = view.widgets.iter().map(|w| w.hover_title().to_owned()).collect();
    assert_eq!(&titles[..2], ["Level 1", "Level 2"]);
    assert!(titles.iter().any(|t| t == "Mute 1"), "{titles:?}");
    assert!(titles.iter().all(|t| t.chars().count() > 1), "{titles:?}");
}

/// The header of an Oscillator, an LFO, and a Slope Filter has the icon of
/// the choice that is set, a new one at once, and its hover text and family
/// word stay. Every other header keeps its family icon (ADR-0110).
#[test]
fn the_header_shows_the_set_shape() {
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), kudelma_core::EngineConfig::default());
    let controller = &mut parts.controller;
    let other = controller.add_module(&env::ENVELOPE).unwrap();
    let mut key = None;
    for (d, picks) in [
        (&osc::OSCILLATOR, param!(osc::OSCILLATOR, "shape")),
        (&lfo::LFO, param!(lfo::LFO, "shape")),
        (&filter::slope::SLOPE, param!(filter::slope::SLOPE, "response")),
    ] {
        let module = controller.add_module(d).unwrap();
        for (value, choice) in d.params[picks.index()].options.choices.iter().enumerate() {
            controller.set(module, picks, value as f32).unwrap();
            let scene = build_flat(controller, &BTreeMap::new(), &BTreeMap::new());
            let tile = scene.module(module.0).unwrap();
            let icon = kudelma_style::choice_icon(d.id, choice);
            assert!(icon.is_some(), "{d} {choice}");
            assert_eq!(tile.choice_icon, icon, "{d} {choice}");
            assert_eq!(tile.icon, Some(d.family.icon()));
            assert!(tile.hover.description.starts_with(d.family.label()));
            assert_eq!(scene.module(other.0).unwrap().choice_icon, None);
            let now = Some(mode_key(controller));
            assert_ne!(now, key, "the app builds the tiles again for {d} {choice}");
            key = now;
        }
    }
}
