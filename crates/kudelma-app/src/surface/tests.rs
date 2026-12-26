use super::*;
use kudelma_core::{EngineConfig, EngineParts, create_engine, output, param};
use kudelma_modules::{filter, io, midi, pitch, test_modules, transport};
use kudelma_patch::Patch;

/// The nested example loaded into a controller, with its hierarchy.
fn nested() -> (kudelma_core::Controller, Hierarchy) {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../patch-library/patches");
    let text = std::fs::read_to_string(root.join("nested-subtractive.ron")).unwrap();
    let patch = Patch::from_ron(&text).unwrap();
    let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let mut ids = kudelma_patch::FlatIds::new();
    patch.load_with_ids(&mut controller, &mut ids).unwrap();
    let hierarchy = Hierarchy::from_patch(&patch, controller.graph(), ids, controller.registry()).unwrap();
    (controller, hierarchy)
}

/// On a module tile the resolver gives the module's own parameter, within
/// its control range, as the canvas has always had it.
#[test]
fn a_module_control_resolves_to_its_own_parameter() {
    let (controller, hierarchy) = nested();
    let graph = controller.graph();
    let (id, _) = graph.nodes().find(|(_, n)| n.descriptor.id == filter::SVF.id).unwrap();
    let widget = find_control(graph, &hierarchy, id.0, "cutoff").unwrap();
    let target = control_target(
        graph,
        &hierarchy,
        id.0,
        crate::surface::WidgetIndex(widget),
        ControlPart::Main,
    )
    .unwrap();
    assert_eq!(target.module, id);
    assert_eq!(target.index, param!(filter::SVF, "cutoff").index());
    assert_eq!(target.kind, WidgetKind::Knob);
    assert_eq!((target.spec.min, target.spec.max), (20.0, 20000.0));
    assert!(is_control(graph, &hierarchy, id.0, widget));
    assert!(widget_binds(graph, &hierarchy, id.0, widget, "cutoff"));
    assert_eq!(widget_name(graph, &hierarchy, id.0, widget), Some("cutoff".to_string()));
    assert!(
        control_target(
            graph,
            &hierarchy,
            id.0,
            crate::surface::WidgetIndex(widget),
            ControlPart::Second
        )
        .is_none()
    );
}

/// On the Voice tile the first surface control is the filter's cutoff two
/// levels down, a knob as inside, spanning the Filter's exposed range.
#[test]
fn a_surface_control_resolves_to_the_inner_parameter() {
    let (controller, hierarchy) = nested();
    let graph = controller.graph();
    let (svf, _) = graph.nodes().find(|(_, n)| n.descriptor.id == filter::SVF.id).unwrap();
    assert_eq!(find_control(graph, &hierarchy, 2, "cutoff"), Some(0));
    assert_eq!(find_control(graph, &hierarchy, 2, "resonance"), None);
    let target = control_target(graph, &hierarchy, 2, crate::surface::WidgetIndex(0), ControlPart::Main).unwrap();
    assert_eq!(target.module, svf);
    assert_eq!(target.index, param!(filter::SVF, "cutoff").index());
    assert_eq!(target.kind, WidgetKind::Knob);
    assert_eq!((target.spec.min, target.spec.max), (20.0, 20000.0));
    assert!(control_target(graph, &hierarchy, 2, crate::surface::WidgetIndex(1), ControlPart::Main).is_none());
    assert!(
        control_target(
            graph,
            &hierarchy,
            2,
            crate::surface::WidgetIndex(0),
            ControlPart::Second
        )
        .is_none()
    );
    assert!(is_control(graph, &hierarchy, 2, 0));
    assert!(!is_control(graph, &hierarchy, 2, 1));
    assert!(widget_binds(graph, &hierarchy, 2, 0, "cutoff"));
    assert_eq!(widget_name(graph, &hierarchy, 2, 0), Some("cutoff".to_string()));
}

/// A whole number from 0 to 1 gets a toggle, with no names or with exactly
/// Off and On; any other named choices get a select list, up to the most it
/// takes, and anything else a knob.
#[test]
fn a_parameter_with_no_control_inside_gets_the_widget_its_value_kind_gets() {
    let spec = |min: f32, max: f32, integer: bool, choices: &'static [&'static str]| {
        let spec = ParamSpec {
            name: "p",
            label: "P",
            description: "A test parameter.",
            min,
            max,
            default: min,
            unit: "",
            options: kudelma_core::ParamOptions::DEFAULT,
        };
        let spec = if integer { spec.integer() } else { spec };
        spec.choices(choices)
    };
    assert_eq!(WidgetKind::derived(&spec(0.0, 1.0, true, &[])), WidgetKind::Toggle);
    assert_eq!(WidgetKind::derived(&spec(0.0, 7.0, true, &[])), WidgetKind::Knob);
    assert_eq!(WidgetKind::derived(&spec(0.0, 1.0, false, &[])), WidgetKind::Knob);
    assert_eq!(
        WidgetKind::derived(&spec(0.0, 1.0, true, &["Off", "On"])),
        WidgetKind::Toggle
    );
    for choices in [&["On", "Off"][..], &["Seconds", "Notes"]] {
        assert_eq!(
            WidgetKind::derived(&spec(0.0, 1.0, true, choices)),
            WidgetKind::TwoWay,
            "{choices:?}"
        );
    }
    assert_eq!(
        WidgetKind::derived(&spec(0.0, 1.0, true, &["Seconds", "Notes"]).held_back(&[1])),
        WidgetKind::Select,
        "a box must offer both"
    );
    for choices in [
        &["Off", "12", "24"][..],
        &["a", "b", "c", "d", "e"],
        &["a", "b", "c", "d", "e", "f"],
    ] {
        let max = (choices.len() - 1) as f32;
        assert_eq!(
            WidgetKind::derived(&spec(0.0, max, true, choices)),
            WidgetKind::Select,
            "{choices:?}"
        );
    }
    static MANY: [&str; kudelma_core::MAX_SELECT_VALUES + 1] = ["x"; kudelma_core::MAX_SELECT_VALUES + 1];
    let derived =
        |choices: &'static [&'static str]| WidgetKind::derived(&spec(0.0, (choices.len() - 1) as f32, true, choices));
    assert_eq!(derived(&MANY[1..]), WidgetKind::Select, "the most a list takes");
    assert_eq!(derived(&MANY), WidgetKind::Knob, "one more");
}

/// A sub-patch that exposes three parameters of two inner modules, in an
/// order unlike the modules', and a top-level LFO that modulates one of
/// them through the surface.
const THREE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Three"),
    subpatches: {
        "mix": SubPatch(
            metadata: Metadata(name: "Mix"),
            modules: [
                PatchModule(id: 1, kind: "core.mix.mixer@1", position: Some((0.0, 0.0))),
                PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 500.0}, position: Some((300.0, 0.0))),
            ],
            exposed: [
                Exposed(name: "Resonance", module: 2, param: "resonance"),
                Exposed(name: "Level 1", module: 1, param: "level1"),
                Exposed(name: "Cutoff", module: 2, param: "cutoff", range: Some((100.0, 1000.0))),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("mix"), position: Some((200.0, 0.0))),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 300.0))),
        PatchModule(id: 3, kind: "core.mod.lfo@1", position: Some((0.0, 0.0))),
    ],
    modulation: [
        PatchModulation(source: (3, "out"), target: (1, "Cutoff"), depth: 0.2),
    ],
)"#;

/// [`THREE`] loaded, with its hierarchy and the tiles' positions.
fn three() -> (kudelma_core::Controller, Hierarchy, BTreeMap<u32, (f32, f32)>) {
    load(THREE)
}

/// A patch loaded, with its hierarchy and the tiles' positions.
fn load(text: &str) -> (kudelma_core::Controller, Hierarchy, BTreeMap<u32, (f32, f32)>) {
    let patch = Patch::from_ron(text).unwrap();
    let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let mut ids = kudelma_patch::FlatIds::new();
    patch.load_with_ids(&mut controller, &mut ids).unwrap();
    let hierarchy = Hierarchy::from_patch(&patch, controller.graph(), ids, controller.registry()).unwrap();
    let positions = hierarchy
        .layouts(&patch)
        .into_iter()
        .filter_map(|(id, layout)| Some((id.0, layout.position?)))
        .collect();
    (controller, hierarchy, positions)
}

/// The scene of `level` for [`three`].
fn scene_of(
    controller: &kudelma_core::Controller,
    hierarchy: &Hierarchy,
    positions: &BTreeMap<u32, (f32, f32)>,
    level: &ModulePath,
) -> kudelma_canvas::Scene {
    crate::scene::build(controller, hierarchy, level, positions, &BTreeMap::new())
}

/// A sub-patch with three exposed parameters and no designed panel shows
/// three widgets in the order they were exposed, each the widget its
/// parameter has inside: two knobs and the mixer's fader, placed left to
/// right. The hover text names the inner module and parameter.
#[test]
fn three_exposed_parameters_make_three_widgets_in_exposure_order() {
    let (controller, hierarchy, positions) = three();
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    let tile = scene.module(1).expect("the Mix tile");
    assert_eq!(tile.title, "Mix");
    let labels: Vec<&str> = tile.panel.widgets.iter().map(|w| w.label.as_str()).collect();
    assert_eq!(labels, ["Resonance", "Level 1", "Cutoff"]);
    assert!(matches!(tile.panel.widgets[0].kind, WidgetViewKind::Knob { .. }));
    assert!(matches!(
        tile.panel.widgets[1].kind,
        WidgetViewKind::Fader { vertical: true, .. }
    ));
    assert!(matches!(tile.panel.widgets[2].kind, WidgetViewKind::Knob { .. }));
    let places: Vec<(u8, u8)> = tile.panel.widgets.iter().map(|w| (w.x, w.y)).collect();
    assert_eq!(places, [(0, 0), (3, 0), (6, 0)], "left to right on one row");
    assert_eq!(
        (tile.panel.width, tile.panel.height),
        (10, 8),
        "the row is as tall as the fader"
    );
    let note = |i: usize| tile.panel.widgets[i].hover.note.clone().unwrap_or_default();
    assert_eq!(note(0), "Controls Multimode Filter › Resonance");
    assert_eq!(
        note(1),
        "Controls Mixer › Level 1",
        "the parameter's label, not the panel caption"
    );
    assert_eq!(note(2), "Controls Multimode Filter › Cutoff");
    assert!(
        !tile.panel.widgets[2].hover.description.is_empty(),
        "the inner description"
    );
    assert!(
        !tile.panel.widgets[0].exposed,
        "a surface control is not itself exposed"
    );
    assert_eq!(tile.panel.widgets[2].hover.name, None);
}

/// Four or more exposed knobs wrap to a second row at 12 units.
#[test]
fn a_surface_wraps_at_twelve_units() {
    let knob = |label: &str| WidgetView {
        kind: WidgetViewKind::Knob { steps: 0 },
        x: 0,
        y: 0,
        label: label.to_string(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: true,
        level: false,
        joined: None,
    };
    let panel = flow_layout((0..5).map(|i| knob(&i.to_string())).collect());
    let places: Vec<(u8, u8)> = panel.widgets.iter().map(|w| (w.x, w.y)).collect();
    assert_eq!(places, [(0, 0), (3, 0), (6, 0), (9, 0), (0, 3)]);
    assert_eq!((panel.width, panel.height), (12, 6));
    let empty = flow_layout(Vec::new());
    assert_eq!((empty.width, empty.height), (10, 2));
}

/// The surface of a sub-patch that exposes one scope `count` times.
fn scopes(count: u32) -> PanelView {
    let exposed: String = (1..=count)
        .map(|id| format!("Exposed(name: \"S{id}\", module: 1, output: \"out\"),"))
        .collect();
    let text = format!(
        r#"Patch(version: 1, metadata: Metadata(name: "P"), subpatches: {{
            "v": SubPatch(metadata: Metadata(name: "V"), modules: [PatchModule(id: 1, kind: "core.display.scope@1")], exposed: [{exposed}]),
        }}, modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("v"))])"#
    );
    let (controller, hierarchy, positions) = load(&text);
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    let tile = hierarchy.id_at(&ModulePath::root(), 1).unwrap();
    scene.module(tile.0).unwrap().panel.clone()
}

/// The rectangles of the widgets that show, as x, y, right, and bottom.
fn drawn(panel: &PanelView) -> Vec<[u16; 4]> {
    let shown = panel.widgets.iter().filter(|w| !w.hidden);
    let edges = |w: &WidgetView| {
        let (x, y, (width, height)) = (u16::from(w.x), u16::from(w.y), w.size());
        [x, y, x + u16::from(width), y + u16::from(height)]
    };
    shown.map(edges).collect()
}

/// A surface too tall for a tile wraps wider, so every widget has a place of
/// its own on it. Past the largest tile there is, the rest are not drawn.
#[test]
fn a_surface_of_many_widgets_wraps_wider() {
    for (count, shows) in [(60, 60), (52, 52), (1_500, 1_428)] {
        let panel = scopes(count);
        let places = drawn(&panel);
        assert_eq!(places.len(), shows, "of {count}");
        assert_eq!(panel.widgets.len(), count as usize, "every item keeps its widget");
        let end = |edge: usize| places.iter().map(|place| place[edge]).max().unwrap();
        assert_eq!((u16::from(panel.width), u16::from(panel.height)), (end(2), end(3)));
        for (index, a) in places.iter().enumerate() {
            for b in &places[index + 1..] {
                let apart = a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1];
                assert!(apart, "{a:?} and {b:?} of {count}");
            }
        }
    }
    assert_eq!(scopes(51).width, 10, "51 fit in one column");
}

/// Inside the sub-patch, the exposed controls carry the mark and say what
/// they are exposed as; a control that is not exposed has neither.
#[test]
fn an_exposed_control_inside_has_its_mark_and_hover_text() {
    let (controller, hierarchy, positions) = three();
    let inside = ModulePath::top(1);
    let scene = scene_of(&controller, &hierarchy, &positions, &inside);
    let svf = hierarchy.id_at(&inside, 2).unwrap();
    let mixer = hierarchy.id_at(&inside, 1).unwrap();
    let widget = |tile: ModuleId, name: &str| {
        let index = find_control(controller.graph(), &hierarchy, tile.0, name).unwrap();
        scene.module(tile.0).unwrap().panel.widgets[index].clone()
    };
    let cutoff = widget(svf, "cutoff");
    assert!(cutoff.exposed);
    assert_eq!(cutoff.hover.note.as_deref(), Some("Exposed as Cutoff"));
    let resonance = widget(svf, "resonance");
    assert!(resonance.exposed);
    assert_eq!(resonance.hover.note.as_deref(), Some("Exposed as Resonance"));
    let level1 = widget(mixer, "level1");
    assert!(level1.exposed);
    assert_eq!(level1.hover.note.as_deref(), Some("Exposed as Level 1"));
    let level2 = widget(mixer, "level2");
    assert!(!level2.exposed);
    assert_eq!(level2.hover.note, None);
}

/// A surface control shows the inner parameter's value, in the exposed
/// range, and its modulation mark; the inner control shows the same
/// value in the module's own range.
#[test]
fn surface_values_follow_the_inner_parameter() {
    let (mut controller, hierarchy, _) = three();
    let inside = ModulePath::top(1);
    let svf = hierarchy.id_at(&inside, 2).unwrap();
    let cutoff = param!(filter::SVF, "cutoff").index();
    let mut values = PanelValues::new();
    crate::scene::update_panel_values(&mut values, &controller, &hierarchy, &BTreeMap::new());
    let surface = values.get(1, 2).expect("the surface cutoff has a value");
    assert_eq!(
        surface.text,
        crate::param::format(&controller.graph().node(svf).unwrap().spec(cutoff).unwrap(), 500.0)
    );
    // 500 Hz in a 100 to 1000 Hz logarithmic range: past the middle.
    assert!(surface.position > 0.6 && surface.position < 0.8, "{}", surface.position);
    assert_ne!(
        surface.modulation,
        kudelma_canvas::ModulationMark::None,
        "the LFO's assignment shows"
    );
    let inner_widget = find_control(controller.graph(), &hierarchy, svf.0, "cutoff").unwrap();
    let inner = values.get(svf.0, inner_widget).unwrap();
    assert_eq!(inner.text, surface.text);
    assert!(inner.position < surface.position, "the inner knob spans 20 to 20000 Hz");

    controller.set_param(svf, cutoff, 900.0).unwrap();
    crate::scene::update_panel_values(&mut values, &controller, &hierarchy, &BTreeMap::new());
    let surface = values.get(1, 2).unwrap();
    assert!(surface.position > 0.9, "{}", surface.position);
    assert_eq!(
        values.get(1, 0).map(|v| v.modulation),
        Some(kudelma_canvas::ModulationMark::None)
    );
}

/// With reduced motion on, a surface control's live dot keeps to the 250 ms
/// boundaries when lights arrive between them, as the inner knob's does
/// (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_a_surface_dot_steps_every_250_ms() {
    use crate::Message;
    use crate::preferences::ReducedMotion;
    use std::time::{Duration, Instant};
    let mut app = crate::tests::app_with_text(THREE);
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    let inside = ModulePath::top(1);
    let svf = app.session.hierarchy.id_at(&inside, 2).unwrap();
    let inner = find_control(app.session.controller.graph(), &app.session.hierarchy, svf.0, "cutoff").unwrap();
    let mut dots = Vec::new();
    for n in 0..60_u64 {
        app.process(1_584);
        let _ = app.send(Message::LiveFrame);
        let _ = app.send(Message::Lights(Vec::new().into()));
        let dot = app.session.values.get(1, 2).and_then(|v| v.live);
        assert_eq!(
            dot,
            app.session.values.get(svf.0, inner).and_then(|v| v.live),
            "they step together"
        );
        if dots.last().is_none_or(|(_, last)| *last != dot) {
            dots.push((n * 33, dot));
        }
        app.clock.advance(Duration::from_millis(33));
    }
    assert!(dots.len() >= 4, "the dot still moves: {dots:?}");
    for (ms, _) in &dots[1..] {
        assert!(ms % 250 < 33, "a dot moves only at a boundary, at {ms} ms");
    }
}

/// The LFO's line to the cutoff ends at the surface control of the Mix
/// tile, since its target is inside. Inside the sub-patch, where the LFO
/// is not, no line is drawn.
#[test]
fn a_line_across_the_boundary_ends_at_the_surface_control() {
    let (controller, hierarchy, positions) = three();
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    let lines = scene.modulations();
    assert_eq!(lines.len(), 1);
    assert_eq!((lines[0].from, lines[0].to, lines[0].widget), ((3, 0), 1, Some(2)));
    let inside = scene_of(&controller, &hierarchy, &positions, &ModulePath::top(1));
    assert!(inside.modulations().is_empty());
}

/// Inside the Voice, the Filter tile's surface control is exposed on the
/// Voice too: it carries the mark and its note says so. The Voice's own
/// surface control, at the top, is not exposed further.
#[test]
fn a_surface_item_exposed_further_out_has_the_mark() {
    let (controller, hierarchy) = nested();
    let voice = ModulePath::top(2);
    let scene = crate::scene::build(&controller, &hierarchy, &voice, &BTreeMap::new(), &BTreeMap::new());
    let filter_tile = hierarchy.id_at(&voice, 5).unwrap();
    let control = &scene.module(filter_tile.0).unwrap().panel.widgets[0];
    assert!(control.exposed);
    assert_eq!(
        control.hover.note.as_deref(),
        Some("Controls Multimode Filter › Cutoff. Exposed as cutoff")
    );
    let top = crate::scene::build(
        &controller,
        &hierarchy,
        &ModulePath::root(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let control = &top.module(2).unwrap().panel.widgets[0];
    assert!(!control.exposed);
    assert_eq!(control.hover.note.as_deref(), Some("Controls Filter › cutoff"));
}

/// A structural voice count exposed on an otherwise ordinary sub-patch surface.
fn voices_app() -> App {
    voices_app_kind(test_modules::VOICES.id)
}

/// A structural count exposed from a selected source module kind.
fn voices_app_kind(kind: &str) -> App {
    app_of(
        &r#"Patch(version: 1,
        subpatches: {"v": SubPatch(
            modules: [(id: 1, kind: "test.voices@1")],
            exposed: [(name: "Voices", module: 1, param: "voices")])},
        modules: [(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("v"), position: Some((200.0, 0.0)))])"#
            .replace(test_modules::VOICES.id, kind),
    )
}

/// The app with a patch open.
fn app_of(text: &str) -> App {
    let patch = Patch::from_ron(text).unwrap();
    let loaded = crate::Loaded::read(
        EngineConfig::default(),
        false,
        crate::Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &crate::tests::app_args(),
        crate::settings::Rig::empty(),
        false,
    )
}

/// An exposed structural value uses the ordinary surface edit path and recompiles.
#[test]
fn an_exposed_voice_count_changes_the_inner_bundle_width() {
    let mut app = voices_app();
    let target = app
        .control_target(1, crate::surface::WidgetIndex(0), ControlPart::Main)
        .unwrap();
    assert!(target.spec.options.shapes_graph);
    app.edit(|app| {
        let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::TypedValue {
            module: 1,
            widget: 0,
            text: "8".to_string(),
        }));
    });
    let c = &app.session.controller;
    let out = c.output(target.module, output!(test_modules::VOICES, "out")).unwrap();
    assert_eq!(c.last_report().width(out).voices, 8);
    let _ = app.send(crate::Message::Undo);
    assert_eq!(app.session.controller.last_report().width(out).voices, 1);
    let _ = app.send(crate::Message::Redo);
    assert_eq!(app.session.controller.last_report().width(out).voices, 8);
}

/// A surface cannot make an inner structural parameter eligible for MIDI learn.
#[test]
fn an_exposed_voice_count_cannot_be_learned() {
    let mut ui = crate::ui_test::Ui::with_app(voices_app());
    ui.send(crate::Message::Learn(crate::learn::Message::Toggle));
    let at = ui.control(1, "Voices");
    ui.move_to(at);
    ui.press();
    ui.release();
    assert!(ui.app().session.learn.armed().is_none());
    assert!(!ui.app().session.scene.is_live_control(1, 0));
    let target = ui
        .app()
        .control_target(1, crate::surface::WidgetIndex(0), ControlPart::Main)
        .unwrap();
    assert!(
        ui.app_mut()
            .session
            .controller
            .map_midi(
                kudelma_core::MidiControl {
                    channel: 0,
                    controller: 12
                },
                target.module,
                target.index
            )
            .is_err()
    );
}

/// An exposed name cannot bypass the inner parameter's modulation restriction.
#[test]
fn an_exposed_voice_count_cannot_take_modulation() {
    let mut app = voices_app();
    let target = app
        .control_target(1, crate::surface::WidgetIndex(0), ControlPart::Main)
        .unwrap();
    let source = app
        .session
        .controller
        .output(target.module, output!(test_modules::VOICES, "out"))
        .unwrap();
    assert!(
        app.session
            .controller
            .add_assignment(source, target.module, target.index, 0.5)
            .is_err()
    );
    assert!(
        !crate::matrix::targets(
            app.session.controller.graph(),
            &app.session.hierarchy,
            &app.session.level
        )
        .iter()
        .any(|item| item.module == target.module && item.param == target.index)
    );
    assert!(!app.session.scene.is_live_control(1, 0));
}

/// A surface control for Note input's voice count takes no dropped output,
/// though its kind takes one elsewhere: the surface asks the inner
/// parameter by the one rule, as the module's own tile does (#431).
#[test]
fn an_exposed_note_voice_count_takes_no_drop() {
    let app = voices_app_kind(midi::NOTE_IN.id);
    let tile = app.session.scene.module(1).unwrap();
    let widget = &tile.panel.widgets[0];
    assert_eq!(widget.label, "Voices");
    let note = &midi::NOTE_IN;
    let inside = note.panel.widgets.iter().find(|w| w.binds("voices")).unwrap();
    assert!(inside.kind.takes_modulation(), "the kind alone would take one");
    assert!(!widget.takes_modulation);
    assert!(!widget.accepts_modulation());
}

/// Sub-patch output hovers retain their description and expose the compiled stereo bundle width.
#[test]
fn sub_patch_outputs_show_the_underlying_bundle_width() {
    let patch = Patch::from_ron(
        r#"Patch(version: 1,
        subpatches: {"v": SubPatch(modules: [
            (id: 1, kind: "test.voices@1", params: {"voices": 8.0}),
            (id: 2, kind: "core.mix.stereo-join@1"),
            (id: 3, kind: "core.struct.output@1", label: Some("poly"))],
            cables: [(from: (1, "out"), to: (2, "left")),
                     (from: (1, "out"), to: (2, "right")),
                     (from: (2, "out"), to: (3, "in"))])},
        modules: [(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("v"))])"#,
    )
    .unwrap();
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let EngineParts { mut controller, .. } = create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let mut ids = kudelma_patch::FlatIds::new();
    patch.load_with_ids(&mut controller, &mut ids).unwrap();
    let hierarchy = Hierarchy::from_patch(&patch, controller.graph(), ids, controller.registry()).unwrap();
    let top = scene_of(&controller, &hierarchy, &BTreeMap::new(), &ModulePath::root());
    let hover = &top.module(1).unwrap().outputs[0].hover.description;
    assert_eq!(hover, "An output of the sub-patch. 8 voices, stereo.");
    let level = ModulePath::top(1);
    let inner = scene_of(&controller, &hierarchy, &BTreeMap::new(), &level);
    let output = hierarchy.id_at(&level, 3).unwrap();
    assert!(
        inner.module(output.0).unwrap().inputs[0]
            .hover
            .description
            .ends_with("8 voices, stereo.")
    );
}

/// An exposed Note count applies the mode crossing as part of its single undo step.
#[test]
fn an_exposed_note_count_switches_mode_and_undo_together() {
    let mut app = voices_app_kind(midi::NOTE_IN.id);
    let target = app
        .control_target(1, crate::surface::WidgetIndex(0), ControlPart::Main)
        .unwrap();
    app.edit(|app| {
        let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::TypedValue {
            module: 1,
            widget: 0,
            text: "8".into(),
        }));
    });
    let values = |app: &App| {
        let node = app.session.controller.graph().node(target.module).unwrap();
        (
            node.params[target.index],
            node.params[param!(midi::NOTE_IN, "mode").index()],
        )
    };
    assert_eq!(values(&app), (8.0, 0.0));
    let _ = app.send(crate::Message::Undo);
    assert_eq!(values(&app), (1.0, 2.0));
    let _ = app.send(crate::Message::Redo);
    assert_eq!(values(&app), (8.0, 0.0));
}

/// The resolver leads from each widget to its item and back, an item has the
/// widgets that show it, and a place past the end leads nowhere.
#[test]
fn widgets_and_items_lead_to_each_other() {
    let (_controller, hierarchy, _) = three();
    let tile = ModuleId(1);
    assert_eq!(surface_widgets(&hierarchy, tile).count(), 3);
    for (widget, item) in surface_widgets(&hierarchy, tile) {
        assert_eq!(item_of(&hierarchy, tile, widget), Some(item));
        assert_eq!(widget_of(&hierarchy, tile, item), Some(widget));
        let name = hierarchy.exposed_item(tile, item).unwrap().name.clone();
        assert_eq!(hierarchy.exposed_index(tile, &name), Some(item));
        assert_eq!(widget_named(&hierarchy, tile, &name), Some(widget));
    }
    assert_eq!(item_of(&hierarchy, tile, WidgetIndex(3)), None);
    assert_eq!(widget_of(&hierarchy, tile, ItemIndex(3)), None);
    assert_eq!(widget_named(&hierarchy, tile, "nothing"), None);
}

/// An exposed display has a widget among the controls, in the order exposed.
/// It is no control, and each control still moves its own parameter.
#[test]
fn an_exposed_display_has_a_widget_among_the_controls() {
    let text = THREE
        .replace(
            "exposed: [",
            "exposed: [\n                Exposed(name: \"Out\", module: 1, output: \"out\"),",
        )
        .replace(
            "Exposed(name: \"Cutoff\"",
            "Exposed(name: \"Low\", module: 2, output: \"low_pass\"),\n                Exposed(name: \"Cutoff\"",
        );
    let (controller, hierarchy, _) = load(&text);
    let graph = controller.graph();
    let panel = surface_panel(graph, &hierarchy, ModuleId(1));
    let names: Vec<String> = (0..5).filter_map(|w| widget_name(graph, &hierarchy, 1, w)).collect();
    assert_eq!(names, ["Out", "Resonance", "Level 1", "Low", "Cutoff"]);
    assert!(matches!(
        panel.widgets[0].kind,
        WidgetViewKind::Meter { clips: true, .. }
    ));
    let note = panel.widgets[0].hover.note.clone().unwrap_or_default();
    assert_eq!(note, "Shows Mixer › Out");
    for (widget, name) in [(1, "resonance"), (2, "level1"), (4, "cutoff")] {
        let target = control_target(graph, &hierarchy, 1, WidgetIndex(widget), ControlPart::Main).unwrap();
        assert_eq!(target.spec.name, name);
        assert!(is_control(graph, &hierarchy, 1, widget));
    }
    for widget in [0, 3, 5] {
        assert!(!is_control(graph, &hierarchy, 1, widget));
        assert!(control_target(graph, &hierarchy, 1, WidgetIndex(widget), ControlPart::Main).is_none());
    }
}

/// [`THREE`] with a designed panel: the cutoff as a fader in a frame, the
/// other two beside it, a caption, and a label.
fn designed() -> String {
    THREE.replace(
        "            exposed: [",
        r#"            panel: Some(Panel(
                size: (14, 10),
                widgets: [
                    Widget(kind: Fader, at: (0, 1), bind: "Cutoff"),
                    Widget(kind: Knob, at: (3, 1), bind: "Resonance", caption: Some("Res")),
                    Widget(kind: Number, at: (8, 0), bind: "Level 1"),
                ],
                labels: [Label(at: (8, 4), text: "Mix")],
                frames: [Frame(at: (0, 0), size: (6, 9), title: Some("Filter"))],
            )),
            exposed: ["#,
    )
}

/// A designed panel decides what the tile shows: each widget's kind, place,
/// and caption, the labels, the frames, and the tile's size.
#[test]
fn a_tile_shows_the_designed_panel() {
    let (controller, hierarchy, positions) = load(&designed());
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    let tile = scene.module(1).expect("the Mix tile");
    let panel = &tile.panel;
    assert_eq!((panel.width, panel.height), (14, 10));
    let shown: Vec<(&str, u8, u8)> = panel.widgets.iter().map(|w| (w.label.as_str(), w.x, w.y)).collect();
    assert_eq!(shown, [("Cutoff", 0, 1), ("Res", 3, 1), ("Level 1", 8, 0)]);
    assert!(matches!(
        panel.widgets[0].kind,
        WidgetViewKind::Fader { vertical: true, .. }
    ));
    assert!(matches!(panel.widgets[2].kind, WidgetViewKind::Number { .. }));
    assert_eq!(
        panel.frames,
        [FrameView {
            x: 0,
            y: 0,
            width: 6,
            height: 9,
            title: "Filter".to_string(),
            widgets: 0..2,
        }]
    );
    let label = &panel.labels[0];
    assert_eq!((label.text.as_str(), label.before, label.frame), ("Mix", 3, None));
    assert!(tile.bounds().contains(tile.frame_bounds(0).unwrap().center()));
}

/// A caption changes what is drawn, never the name that finds a widget: a
/// control keeps its exposed name in its UI ID and for the control channel.
/// A screen reader says what the panel shows.
#[test]
fn a_caption_is_not_a_name() {
    let (controller, hierarchy, _) = load(&designed());
    let graph = controller.graph();
    assert_eq!(widget_name(graph, &hierarchy, 1, 1), Some("Resonance".to_string()));
    assert_eq!(find_control(graph, &hierarchy, 1, "Resonance"), Some(1));
    assert_eq!(find_control(graph, &hierarchy, 1, "Res"), None);
}

/// A saved panel that names a segmented control or radio buttons, kinds
/// Kudelma no longer has, opens with select lists: the unknown kinds
/// settle to the module's own, and named choices are select lists
/// (ui-layer.md, rule 9).
#[test]
fn a_saved_panel_with_radio_or_segmented_opens_with_lists() {
    let text = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Saved"),
    subpatches: {
        "mix": SubPatch(
            metadata: Metadata(name: "Mix"),
            modules: [
                PatchModule(id: 1, kind: "core.osc.noise@1", position: Some((0.0, 0.0))),
                PatchModule(id: 2, kind: "core.voice.merge@1", position: Some((300.0, 0.0))),
            ],
            panel: Some(Panel(size: (16, 12), widgets: [
                Widget(kind: Segmented, at: (0, 0), bind: "Colour"),
                Widget(kind: Radio, at: (9, 0), bind: "Mode"),
            ])),
            exposed: [
                Exposed(name: "Colour", module: 1, param: "colour"),
                Exposed(name: "Mode", module: 2, param: "mode"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("mix"), position: Some((200.0, 0.0))),
    ],
)"#;
    let (controller, hierarchy, positions) = load(text);
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    for widget in &scene.module(1).expect("the Mix tile").panel.widgets {
        assert!(matches!(widget.kind, WidgetViewKind::Select { .. }), "{}", widget.label);
    }
    // With no saved panel, both show as the inner tiles do: lists.
    let start = text.find("            panel:").expect("the saved panel");
    let end = text.find("            exposed:").expect("what it exposes");
    let plain = [&text[..start], &text[end..]].concat();
    let (controller, hierarchy, positions) = load(&plain);
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    for widget in &scene.module(1).expect("the Mix tile").panel.widgets {
        assert!(matches!(widget.kind, WidgetViewKind::Select { .. }), "{}", widget.label);
    }
}

/// Every widget leads to its item and back on a designed panel too, where
/// the widgets are not in the order exposed.
#[test]
fn designed_widgets_and_items_lead_to_each_other() {
    let (controller, hierarchy, _) = load(&designed());
    let tile = ModuleId(1);
    let items: Vec<(usize, usize)> = surface_widgets(&hierarchy, tile).map(|(w, i)| (w.0, i.0)).collect();
    assert_eq!(items, [(0, 2), (1, 0), (2, 1)]);
    for (widget, name) in [(0, "cutoff"), (1, "resonance"), (2, "level1")] {
        let target = control_target(
            controller.graph(),
            &hierarchy,
            1,
            WidgetIndex(widget),
            ControlPart::Main,
        )
        .unwrap();
        assert_eq!(target.spec.name, name);
    }
}

/// A designed panel sets its tile's size: the tile has no resize grip, even
/// with a display on it that could grow. A display the panel made larger is
/// drawn that large.
#[test]
fn a_designed_panel_sets_the_tiles_size() {
    let text = THREE
        .replace(
            "exposed: [",
            "exposed: [\n                Exposed(name: \"Out\", module: 1, output: \"out\"),",
        )
        .replace(
            "            exposed: [",
            r#"            panel: Some(Panel(size: (16, 16), widgets: [
                Widget(kind: Scope, at: (0, 0), bind: "Out", size: Some((12, 9))),
                Widget(kind: Knob, at: (0, 10), bind: "Resonance"),
                Widget(kind: Knob, at: (3, 10), bind: "Cutoff"),
                Widget(kind: Number, at: (6, 10), bind: "Level 1"),
            ])),
            exposed: ["#,
        );
    let (controller, hierarchy, positions) = load(&text);
    let sizes = BTreeMap::from([(1, (40, 40))]);
    let scene = crate::scene::build(&controller, &hierarchy, &ModulePath::root(), &positions, &sizes);
    let tile = scene.module(1).expect("the Mix tile");
    assert!(!tile.is_growable());
    assert_eq!(tile.width(), tile.minimum_size().width, "a saved size changes nothing");
    let scope = tile.widget_bounds(0).unwrap();
    let grid = kudelma_canvas::GRID;
    assert_eq!((scope.width, scope.height), (12.0 * grid, 9.0 * grid));
}

/// Every kind a surface can show is drawn in the room the panel's layout
/// keeps for it, so a drawn widget never covers its neighbour.
#[test]
fn a_drawn_widget_is_as_large_as_its_place() {
    let spec = || ParamSpec {
        name: "p",
        label: "P",
        description: "A test parameter.",
        min: 0.0,
        max: 3.0,
        default: 0.0,
        unit: "",
        options: kudelma_core::ParamOptions::DEFAULT,
    };
    for kind in [
        WidgetKind::Knob,
        WidgetKind::Fader {
            vertical: true,
            meters: None,
        },
        WidgetKind::Fader {
            vertical: false,
            meters: None,
        },
        WidgetKind::Number { symbol: None },
        WidgetKind::Toggle,
        WidgetKind::Select,
        WidgetKind::Button {
            mode: "mode",
            hold: "hold",
        },
    ] {
        let spec = spec().choices(&["a", "b", "c", "d"]);
        let view = WidgetView {
            kind: view_kind(kind, "", Some(&spec)),
            x: 0,
            y: 0,
            label: String::new(),
            hover: HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            unused: None,
            given_size: None,
            takes_modulation: kind.takes_modulation(),
            level: false,
            joined: None,
        };
        assert_eq!(view.size(), kind.size(), "{kind:?}");
    }
    for (kind, view) in [
        (
            WidgetKind::Light,
            WidgetViewKind::Light {
                name: kudelma_canvas::NameSide::Above,
                beside: None,
            },
        ),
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
            WidgetViewKind::Readout {
                width: 3,
                height: 2,
                status: false,
                strip: false,
                lines: 0,
            },
        ),
        (
            WidgetKind::Meter,
            WidgetViewKind::Meter {
                zero: 0.0,
                clips: true,
                strip: false,
            },
        ),
        (
            WidgetKind::Scope,
            WidgetViewKind::Scope {
                signal: kudelma_style::SignalRole::Audio,
            },
        ),
    ] {
        let view = WidgetView {
            kind: view,
            x: 0,
            y: 0,
            label: String::new(),
            hover: HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            unused: None,
            given_size: None,
            takes_modulation: false,
            level: false,
            joined: None,
        };
        assert_eq!(view.size(), kind.size(), "{kind:?}");
    }
}

/// A surface with nothing on it says so, on the tile and as a node a screen
/// reader can reach.
#[test]
fn an_empty_surface_says_nothing_is_exposed() {
    let start = THREE.find("            exposed: [").unwrap();
    let end = THREE[start..].find("            ],\n").unwrap() + start + "            ],\n".len();
    let mut text = THREE.to_string();
    text.replace_range(start..end, "");
    let text = text.replace(
        "PatchModulation(source: (3, \"out\"), target: (1, \"Cutoff\"), depth: 0.2),",
        "",
    );
    let (controller, hierarchy, _) = load(&text);
    let panel = surface_panel(controller.graph(), &hierarchy, ModuleId(1));
    assert!(panel.widgets.is_empty());
    assert_eq!(panel.labels[0].text, NOTHING_EXPOSED);
    let tree = app_of(&text).canvas_test_update(&mut kudelma_ui_core::IdTable::new());
    let said = tree
        .nodes
        .iter()
        .find(|(_, node)| node.value() == Some(NOTHING_EXPOSED));
    assert_eq!(said.map(|(_, node)| node.role()), Some(accesskit::Role::Label));
}

/// Tab visits a designed panel as it is read, with a frame's widgets
/// together, and so does a screen reader: the frame is a group named by its
/// title that holds its own widgets, and a label is read before the widget
/// that follows it (panels.md, Focus order and Groups).
#[test]
fn focus_and_a_screen_reader_follow_the_panel() {
    let mut app = app_of(&designed());
    app.session.selection = [1].into_iter().collect();
    let mut ui = crate::ui_test::Ui::with_app(app);
    let _ = ui.redraw();
    // The frame and its two widgets, then the one beside it that starts
    // higher on the panel.
    ui.app_mut().a11y.request_control(Some((1, 0)));
    let _ = ui.redraw();
    let name = |ui: &mut crate::ui_test::Ui| ui.a11y_tree().focused().name().unwrap_or_default().to_string();
    let mut visited = vec![name(&mut ui)];
    for _ in 0..2 {
        let _ = ui.tap(kudelma_ui_core::Key::Tab, kudelma_ui_core::Modifiers::NONE);
        visited.push(name(&mut ui));
    }
    assert_eq!(visited, ["Cutoff", "Res", "Level 1"]);

    let tree = ui.a11y_tree();
    let tile = tree.node_by_id(&crate::a11y::tree::tile_id(1));
    let parts: Vec<String> = tile
        .children()
        .iter()
        .filter_map(|node| Some(node.ui_id()?.to_string()))
        .filter(|id| !id.contains("/in/") && !id.contains("/out/"))
        .collect();
    assert_eq!(
        parts,
        [
            "canvas/1/frame/Filter",
            "canvas/1/exposed/Level 1",
            "canvas/1/label/Mix"
        ]
    );
    let group = tile.node("Filter");
    assert_eq!(group.role(), accesskit::Role::Group);
    let held: Vec<_> = group.children().iter().filter_map(|node| node.name()).collect();
    assert_eq!(held, ["Cutoff", "Res"]);
}

/// A screen reader meets an empty group and the labels around it in reading
/// order, with no widget between them. The label below is in the rows of
/// the tall group beside it, and is read after the empty one above it.
#[test]
fn a_label_below_an_empty_group_is_read_after_it() {
    let text = designed()
        .replace("at: (8, 4), text: \"Mix\"", "at: (8, 7), text: \"Below\"")
        .replace("labels: [", "labels: [Label(at: (8, 3), text: \"Above\"), ")
        .replace(
            "frames: [",
            "frames: [Frame(at: (8, 4), size: (6, 2), title: Some(\"Empty\")), ",
        );
    let mut ui = crate::ui_test::Ui::with_app(app_of(&text));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let tile = tree.node_by_id(&crate::a11y::tree::tile_id(1));
    let parts: Vec<String> = tile
        .children()
        .iter()
        .filter_map(|node| Some(node.ui_id()?.to_string()))
        .filter(|id| ["/frame/", "/label/", "/exposed/"].iter().any(|kind| id.contains(kind)))
        .collect();
    assert_eq!(
        parts,
        [
            "canvas/1/frame/Filter",
            "canvas/1/exposed/Level 1",
            "canvas/1/label/Above",
            "canvas/1/frame/Empty",
            "canvas/1/label/Below"
        ]
    );
}

/// Four groups two by two, with one uneven row, are met by columns, each
/// with the labels and controls in it, and a label in no group where it
/// stands. An empty group keeps its place among them.
#[test]
fn a_screen_reader_meets_uneven_groups_by_columns() {
    let text = THREE.replace(
        "            exposed: [",
        r#"            panel: Some(Panel(
                size: (16, 18),
                widgets: [
                    Widget(kind: Number, at: (9, 3), bind: "Level 1"),
                    Widget(kind: Knob, at: (1, 12), bind: "Resonance"),
                    Widget(kind: Knob, at: (1, 3), bind: "Cutoff"),
                ],
                labels: [
                    Label(at: (0, 17), text: "Last"),
                    Label(at: (9, 9), text: "In D"),
                    Label(at: (0, 9), text: "Mid"),
                    Label(at: (9, 1), text: "In B"),
                    Label(at: (1, 1), text: "In A"),
                    Label(at: (0, 0), text: "Top"),
                ],
                frames: [
                    Frame(at: (8, 8), size: (6, 8), title: Some("D")),
                    Frame(at: (0, 10), size: (6, 6), title: Some("C")),
                    Frame(at: (8, 1), size: (6, 6), title: Some("B")),
                    Frame(at: (0, 1), size: (6, 8), title: Some("A")),
                ],
            )),
            exposed: ["#,
    );
    let mut ui = crate::ui_test::Ui::with_app(app_of(&text));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    /// The parts of the panel in `node`, as a screen reader goes through
    /// them.
    fn parts(node: &crate::ui_test::A11yNode, met: &mut Vec<String>) {
        for child in node.children() {
            let id = child.ui_id().map(ToString::to_string).unwrap_or_default();
            let kinds = ["/frame/", "/label/", "/exposed/"];
            met.extend(kinds.iter().find_map(|kind| Some(id.split_once(kind)?.1.to_string())));
            parts(&child, met);
        }
    }
    let mut met = Vec::new();
    parts(&tree.node_by_id(&crate::a11y::tree::tile_id(1)), &mut met);
    assert_eq!(
        met,
        [
            "Top",
            "A",
            "In A",
            "Cutoff",
            "Mid",
            "C",
            "Resonance",
            "B",
            "In B",
            "Level 1",
            "D",
            "In D",
            "Last"
        ]
    );
}

/// A panel saved, opened, and saved again gives the same file, also when the
/// first file lists its frames, labels, and widgets in another order.
#[test]
fn a_panel_is_saved_the_same_each_time() {
    let text = designed()
        .replace("labels: [", "labels: [Label(at: (0, 8), text: \"Foot\"), ")
        .replace(
            "frames: [",
            "frames: [Frame(at: (8, 5), size: (6, 4), title: Some(\"Empty\")), ",
        );
    let saved = app_of(&text).current_patch().to_ron().expect("it is written");
    let again = app_of(&saved).current_patch().to_ron().expect("it is written");
    assert_eq!(again, saved);
    let place = |text: &str, part: &str| text.find(part).expect("it is in the file");
    assert!(place(&text, "\"Empty\"") < place(&text, "\"Filter\""));
    assert!(place(&saved, "\"Filter\"") < place(&saved, "\"Empty\""));
    // Foot is below the Filter frame, and Mix is to the right of both.
    let label = |text: &str| place(&saved, &format!("text: \"{text}\""));
    assert!(label("Foot") < label("Mix"), "{saved}");
}

/// The first change of a derived panel moves nothing that did not change: the
/// designed panel has every widget where the derived one showed it, and as
/// large, for every widget a surface can show.
#[test]
fn a_written_out_panel_is_what_was_shown() {
    let registry = crate::registry(true);
    let mut kinds = std::collections::BTreeSet::new();
    // The patch-wide modules and the structure's own modules cannot be
    // inside.
    let inside = |id: &str| {
        !id.starts_with("core.struct.") && ![transport::TRANSPORT.id, pitch::SCALE.id, io::AUDIO_OUT.id].contains(&id)
    };
    // One item of each widget and size, with the kind of its module.
    let mut exposed: Vec<(ItemRef, String)> = Vec::new();
    for descriptor in registry.iter().filter(|d| inside(d.id)) {
        let mut items: Vec<ItemRef> = descriptor.params.iter().map(|p| ItemRef::param(p.name)).collect();
        items.extend(descriptor.displays.iter().map(|d| ItemRef::display(d.name)));
        items.extend(descriptor.outputs.iter().map(|o| ItemRef::output(o.name)));
        for item in items {
            let mut one = kudelma_patch::SubPatch::new("One");
            let kind = format!("{}@{}", descriptor.id, descriptor.version);
            one.modules.push(kudelma_patch::PatchModule::new(1, &kind));
            one.exposed.push(Exposed {
                hover: None,
                name: item.name.clone(),
                module: 1,
                item: item.clone(),
                range: None,
                grid: None,
            });
            let mut patch = Patch::new("P");
            patch.subpatches.insert("one".to_string(), one);
            let facts = patch.item_facts(&registry, "one");
            if kinds.insert(format!("{:?} {}", facts[0].1.own, facts[0].1.choices)) {
                exposed.push((item, kind));
            }
        }
    }
    assert!(kinds.len() > 12, "{kinds:?}");
    // Three panels, so each stays within the 64 rows a designed panel
    // takes, with room for the row the test grows.
    let third = exposed.len().div_ceil(3);
    for part in exposed.chunks(third) {
        check_written_out_panel(&registry, part);
    }
}

/// A derived panel of the items in `part`, each `(item, module kind)`, is
/// written out by its first change with every widget where it was shown.
fn check_written_out_panel(registry: &std::sync::Arc<kudelma_core::Registry>, part: &[(ItemRef, String)]) {
    use kudelma_patch::arrange::{Change, Way};
    let mut definition = kudelma_patch::SubPatch::new("All");
    for (item, kind) in part {
        let member = match definition.modules.last() {
            Some(module) if module.kind == *kind => module.id,
            _ => {
                let member = u32::try_from(definition.modules.len()).unwrap() + 1;
                definition.modules.push(kudelma_patch::PatchModule::new(member, kind));
                member
            }
        };
        definition.exposed.push(Exposed {
            hover: None,
            name: format!("{} {member}", item.name),
            module: member,
            item: item.clone(),
            range: None,
            grid: None,
        });
    }
    let mut patch = Patch::new("P");
    patch.subpatches.insert("all".to_string(), definition);
    let mut tile = kudelma_patch::PatchModule::new(1, kudelma_patch::SUBPATCH_KIND);
    tile.subpatch = Some("all".to_string());
    patch.modules.push(tile);
    let EngineParts { mut controller, .. } = create_engine(registry.clone(), EngineConfig::default());
    let mut ids = kudelma_patch::FlatIds::new();
    patch.load_with_ids(&mut controller, &mut ids).unwrap();
    let mut hierarchy = Hierarchy::from_patch(&patch, controller.graph(), ids, controller.registry()).unwrap();
    let instance = ModuleId(1);
    let places = |hierarchy: &Hierarchy| {
        let panel = surface_panel(controller.graph(), hierarchy, instance);
        let place = |w: &WidgetView| ((w.x, w.y, w.size()), w.hover_title().to_string());
        let mut places: Vec<_> = panel.widgets.iter().map(place).collect();
        places.sort();
        ((panel.width, panel.height), places)
    };
    let shown = places(&hierarchy);
    let level = ModulePath::top(1);
    let start = hierarchy.arranging(controller.graph(), &level).unwrap();
    assert!(start.was_derived());
    // A panel of at most 64 rows is written out as it is.
    let larger = start.change(&[], &Change::GrowPanel(Way::Down)).unwrap();
    assert!(larger.moved.is_empty(), "{:?}", larger.moved);
    assert!(hierarchy.set_panel(&level, start.to_save(&larger)));
    hierarchy.refresh_surfaces(controller.graph());
    let (size, written) = places(&hierarchy);
    assert_eq!(written, shown.1);
    assert_eq!(size, (shown.0.0, shown.0.1 + 1));
}

/// An exposed control with a hover text of its own shows it on the tile in
/// place of the inner parameter's description: the String model's Ring says
/// higher notes die sooner, and Damping, with none, keeps the comb's own.
#[test]
fn an_exposed_hover_text_replaces_the_inner_description() {
    let (controller, hierarchy, positions) = load(include_str!("../../../../patch-library/patches/string-model.ron"));
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    let tile = scene.module(5).expect("the String model tile");
    let hover = |label: &str| {
        let widget = tile.panel.widgets.iter().find(|w| w.label == label).unwrap();
        widget.hover.description.clone()
    };
    assert!(hover("Ring").contains("higher notes die sooner"), "{}", hover("Ring"));
    let damping = hover("Damping");
    assert!(!damping.is_empty() && !damping.contains("higher notes"), "{damping}");
}

/// The size `kudelma-patch` gives a surface, for code that draws no widgets, is
/// the one the app's surface has, for every sub-patch of every patch in the
/// library, at any depth.
#[test]
fn the_hierarchy_gives_the_size_of_every_library_surface() {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files: Vec<_> = ["patch-library/patches", "examples/held"]
        .iter()
        .flat_map(|f| std::fs::read_dir(folder.join(f)).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .collect();
    files.sort();
    let (mut designed, mut derived) = (0, 0);
    for path in files {
        let (controller, hierarchy, _) = load(&std::fs::read_to_string(&path).unwrap());
        let graph = controller.graph();
        let mut levels = vec![ModulePath::root()];
        while let Some(level) = levels.pop() {
            for (id, tile) in hierarchy.structural_tiles(&level) {
                if !matches!(tile, kudelma_patch::Tile::Instance(_)) {
                    continue;
                }
                levels.push(hierarchy.path_of(id));
                let panel = surface_panel(graph, &hierarchy, id);
                let size = hierarchy.surface_size(graph, id);
                assert_eq!(
                    size,
                    Some((panel.width, panel.height)),
                    "{} tile {id:?}",
                    path.display()
                );
                *(if panel.designed { &mut designed } else { &mut derived }) += 1;
            }
        }
    }
    assert!(designed > 0 && derived > 0, "{designed} designed, {derived} derived");
}

/// A sub-patch that exposes two of a Matrix's levels and a mute shows a
/// knob for each level and a toggle for the mute, not the crossing grid
/// they sit in: the grid's first level included (panel-widgets.md,
/// Crossing grid).
#[test]
fn exposed_matrix_crossings_are_a_knob_and_a_toggle_each() {
    let (controller, hierarchy, positions) = load(
        r#"Patch(
    version: 1,
    subpatches: {
        "route": SubPatch(
            metadata: Metadata(name: "Route"),
            modules: [PatchModule(id: 1, kind: "core.route.matrix@1", position: Some((0.0, 0.0)))],
            exposed: [
                Exposed(name: "First", module: 1, param: "in1_to_out1"),
                Exposed(name: "Other", module: 1, param: "in2_to_out3"),
                Exposed(name: "Hush", module: 1, param: "mute_in2_to_out3"),
            ],
        ),
    },
    modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("route"), position: Some((0.0, 0.0)))],
)"#,
    );
    let scene = scene_of(&controller, &hierarchy, &positions, &ModulePath::root());
    let tile = scene.module(1).expect("the Route tile");
    let kinds: Vec<&WidgetViewKind> = tile.panel.widgets.iter().map(|w| &w.kind).collect();
    assert!(matches!(kinds[0], WidgetViewKind::Knob { .. }), "{:?}", kinds[0]);
    assert!(matches!(kinds[1], WidgetViewKind::Knob { .. }), "{:?}", kinds[1]);
    assert!(matches!(kinds[2], WidgetViewKind::Toggle { .. }), "{:?}", kinds[2]);
}
