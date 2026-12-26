//! What the displays on a sub-patch's surface show while the app runs
//! (panels.md, Exposed controls in a sub-patch).

use crate::clip::PeakNews;
use crate::inspector::{Inspector, ids};
use crate::monitor::Update;
use crate::targets::{self, Part};
use crate::ui_test::Ui;
use crate::{App, CanvasEvent, Loaded, Message, Source};
use kudelma_core::{EngineConfig, ModuleId, input, param};
use kudelma_modules::{display, env, fx, math, test_modules, transport};
use kudelma_patch::ModulePath;
use kudelma_style::SignalRole;

/// A sub-patch that shows its inside: the light of an envelope a constant
/// holds open, the meter of the same constant, a scope, the light of a clock,
/// and one knob among them.
pub(super) const KIT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Kit"),
    subpatches: {
        "kit": SubPatch(
            metadata: Metadata(name: "Kit"),
            modules: [
                PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 0.75}, position: Some((0.0, 0.0))),
                PatchModule(id: 2, kind: "core.mod.envelope@1", position: Some((200.0, 0.0))),
                PatchModule(id: 3, kind: "core.display.meter@1", position: Some((200.0, 300.0))),
                PatchModule(id: 4, kind: "core.osc.oscillator@1", position: Some((0.0, 600.0))),
                PatchModule(id: 5, kind: "core.display.scope@1", position: Some((200.0, 600.0))),
                PatchModule(id: 6, kind: "core.clock.clock@2", position: Some((0.0, 900.0))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "gate")),
                PatchCable(from: (1, "out"), to: (3, "in")),
                PatchCable(from: (4, "out"), to: (5, "in")),
            ],
            exposed: [
                Exposed(name: "Level", module: 2, display: "level"),
                Exposed(name: "Meter", module: 3, output: "out"),
                Exposed(name: "Attack", module: 2, param: "attack"),
                Exposed(name: "Wave", module: 5, output: "out"),
                Exposed(name: "Fired", module: 6, display: "fired"),
            ],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("kit"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.clock.transport@1", position: Some((0.0, 400.0))),
    ],
)"#;

/// The app with the patch `text` open.
pub(crate) fn app_of(text: &str) -> App {
    let patch = kudelma_patch::Patch::from_ron(text).unwrap();
    let loaded = Loaded::read(
        EngineConfig::default(),
        true,
        Source::Recovered(Box::new(patch)),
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

/// The flat id of the tile `lids` leads to, one level id after another.
fn at(app: &App, lids: &[u32]) -> u32 {
    let (last, level) = lids.split_last().expect("a tile");
    let mut path = ModulePath::root();
    for lid in level {
        path = path.child(*lid);
    }
    app.session.hierarchy.id_at(&path, *last).expect("the tile").0
}

/// The surface widget that shows `name` on the sub-patch tile `tile`.
fn widget(app: &App, tile: u32, name: &str) -> usize {
    let hierarchy = &app.session.hierarchy;
    let item = hierarchy.exposed_index(ModuleId(tile), name).expect("exposed");
    super::widget_of(hierarchy, ModuleId(tile), item).expect("a widget").0
}

/// What the widget `name` on the sub-patch tile `tile` shows.
fn shown(app: &App, tile: u32, name: &str) -> kudelma_canvas::WidgetValue {
    let index = widget(app, tile, name);
    app.session.values.get(tile, index).expect("a value").clone()
}

/// A light on a surface shows the inner display value, and the inner light
/// shows the same. A trigger lights both: its value is read once for the two
/// (panels.md, One reading, several widgets).
#[test]
fn a_surface_light_shows_the_inner_value() {
    let mut app = app_of(KIT);
    app.run_engine(48_000);
    let kit = at(&app, &[1]);
    let (env, clock) = (at(&app, &[1, 2]), at(&app, &[1, 6]));
    let outside = shown(&app, kit, "Level");
    assert!(outside.position > 0.5, "the gate is held: {}", outside.position);
    // The envelope's face stands for its Level display; the surface's
    // light reads that display itself.
    let c = &app.session.controller;
    let index = kudelma_core::display_index!(env::ENVELOPE, "level");
    let level = c.display_source(ModuleId(env), index).expect("the level display");
    assert_eq!(outside.position, c.display_reader().read(level));
    // A light's words are its name and its value, as the inner light's
    // were before the face stood for it.
    assert!(outside.text.starts_with("Level"), "{}", outside.text);
    let light = |module: u32| {
        let node = app.session.controller.graph().node(ModuleId(module)).unwrap();
        let widgets = node.descriptor.panel.widgets;
        let index = widgets.iter().position(|w| w.kind == kudelma_core::WidgetKind::Light);
        app.session.values.get(module, index.unwrap()).unwrap().clone()
    };
    assert_eq!(shown(&app, kit, "Fired").position, 1.0, "the clock fired in the run");
    assert_eq!(light(clock).position, 1.0, "both lights on one trigger flash");
}

/// A meter on a surface shows the level of the inner output, and a scope on
/// a surface shows the inner trace.
#[test]
fn a_surface_meter_and_scope_show_the_inner_signal() {
    let mut app = app_of(KIT);
    app.run_engine(48_000);
    let kit = at(&app, &[1]);
    let (meter, scope) = (at(&app, &[1, 3]), at(&app, &[1, 5]));
    let (outside, inside) = (
        shown(&app, kit, "Meter"),
        app.session.values.get(meter, 0).unwrap().clone(),
    );
    assert!(outside.position > 0.0, "the constant reads on the meter");
    assert_eq!(outside.position, inside.position);
    assert_eq!((outside.hold.as_str(), inside.hold.as_str()), ("−2.5 dB", "−2.5 dB"));
    let trace = |tile: u32, index: usize| app.session.traces.get(tile, index).cloned();
    let wave = trace(kit, widget(&app, kit, "Wave"));
    assert!(wave.is_some(), "the scope on the surface has a trace");
    assert_eq!(wave, trace(scope, 0));
}

/// A sub-patch with a scope of each kind on its surface: one on an output
/// that declares its signal, one in a nested sub-patch, one with a cable from
/// beside it, one with a cable from outside the sub-patch, and one with no
/// cable. The last is a Level Meter, shown as a scope.
const SCOPES: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Scopes"),
    subpatches: {
        "inner": SubPatch(
            metadata: Metadata(name: "Inner"),
            modules: [
                PatchModule(id: 1, kind: "core.mod.envelope@1"),
                PatchModule(id: 2, kind: "core.display.scope@1"),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
            exposed: [Exposed(name: "Nested", module: 2, output: "out")],
        ),
        "outer": SubPatch(
            metadata: Metadata(name: "Outer"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("phase")),
                PatchModule(id: 2, kind: "test.panel@1"),
                PatchModule(id: 3, kind: "core.struct.subpatch@1", subpatch: Some("inner")),
                PatchModule(id: 4, kind: "core.clock.clock@2"),
                PatchModule(id: 5, kind: "core.display.scope@1"),
                PatchModule(id: 6, kind: "core.display.scope@1"),
                PatchModule(id: 7, kind: "core.display.scope@1"),
                PatchModule(id: 8, kind: "core.display.meter@1"),
            ],
            cables: [
                PatchCable(from: (4, "trigger"), to: (5, "in")),
                PatchCable(from: (1, "out"), to: (6, "in")),
                PatchCable(from: (4, "gate"), to: (8, "in")),
            ],
            exposed: [
                Exposed(name: "Declared", module: 2, output: "bi"),
                Exposed(name: "Deep", module: 3, output: "Nested"),
                Exposed(name: "Cabled", module: 5, output: "out"),
                Exposed(name: "From outside", module: 6, output: "out"),
                Exposed(name: "No cable", module: 7, output: "out"),
                Exposed(name: "Meter", module: 8, output: "out"),
            ],
            panel: Some(Panel(size: (9, 30), widgets: [
                Widget(kind: Scope, at: (0, 0), bind: "Declared"),
                Widget(kind: Scope, at: (0, 5), bind: "Deep"),
                Widget(kind: Scope, at: (0, 10), bind: "Cabled"),
                Widget(kind: Scope, at: (0, 15), bind: "From outside"),
                Widget(kind: Scope, at: (0, 20), bind: "No cable"),
                Widget(kind: Scope, at: (0, 25), bind: "Meter"),
            ])),
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("outer")),
        PatchModule(id: 2, kind: "core.clock.clock@2"),
    ],
    cables: [PatchCable(from: (2, "phase"), to: (1, "phase"))],
)"#;

/// The scene at the level `lids` leads to.
fn scene_at(app: &App, lids: &[u32]) -> kudelma_canvas::Scene {
    let path = lids.iter().fold(ModulePath::root(), |path, lid| path.child(*lid));
    let session = &app.session;
    let (none, unplaced) = (Default::default(), Default::default());
    crate::scene::build(&session.controller, &session.hierarchy, &path, &unplaced, &none)
}

/// The signals of the scopes on the tile `tile` of `scene`.
fn scope_signals(scene: &kudelma_canvas::Scene, tile: u32) -> Vec<SignalRole> {
    let widgets = &scene.module(tile).expect("the tile").panel.widgets;
    let signal = |widget: &kudelma_canvas::WidgetView| match widget.kind {
        kudelma_canvas::WidgetViewKind::Scope { signal } => Some(signal),
        _ => None,
    };
    widgets.iter().filter_map(signal).collect()
}

/// A scope on a surface shows the signal the scope inside shows, so both
/// draw the same line: the one its output declares, or on a module that
/// passes its input on, the one of the output cabled into it, at any depth
/// (panels.md, One reading, several widgets).
#[test]
fn a_surface_scope_has_the_signal_of_the_scope_inside() {
    use SignalRole::{Audio, Gate, Modulation, Phase};
    let mut app = app_of(SCOPES);
    let tile = at(&app, &[1]);
    assert_eq!(
        scope_signals(&scene_at(&app, &[]), tile),
        [Modulation, Modulation, Gate, Phase, Audio, Gate]
    );
    let inside = scene_at(&app, &[1]);
    for (lid, signal) in [(2, Modulation), (3, Modulation), (5, Gate), (6, Phase), (7, Audio)] {
        assert_eq!(scope_signals(&inside, at(&app, &[1, lid])), [signal], "inside, {lid}");
    }
    let nested = scope_signals(&scene_at(&app, &[1, 3]), at(&app, &[1, 3, 2]));
    assert_eq!(nested, [Modulation], "two levels down");

    // Pulled out, the cable gives its signal to neither.
    let scope = ModuleId(at(&app, &[1, 5]));
    let input = app
        .session
        .controller
        .input(scope, input!(display::SCOPE, "in"))
        .unwrap();
    app.session.controller.disconnect(input).unwrap();
    assert_eq!(scope_signals(&scene_at(&app, &[]), tile)[2], Audio);
    assert_eq!(scope_signals(&scene_at(&app, &[1]), scope.0), [Audio]);
}

/// A scope on the front panel draws its line in the signal of the scope it
/// stands for, in the pane, and a pulled cable gives its signal to neither.
#[test]
fn a_front_panel_scope_has_the_signal_of_its_scope() {
    use SignalRole::{Audio, Gate};
    let text = r#"Patch(
        version: 1,
        modules: [
            PatchModule(id: 1, kind: "core.clock.clock@2"),
            PatchModule(id: 2, kind: "core.display.scope@1"),
        ],
        cables: [PatchCable(from: (1, "gate"), to: (2, "in"))],
        exposed: [Exposed(name: "Wave", module: 2, output: "out")],
    )"#;
    let mut ui = crate::ui_test::Ui::with_app(app_of(text));
    let _ = ui.redraw();
    crate::pane::tests::toggle(&mut ui);
    let front = kudelma_patch::FRONT_PANEL.0;
    let pane = |ui: &crate::ui_test::Ui| scope_signals(&ui.app().session.pane.scene, front);
    let tile = |ui: &crate::ui_test::Ui| scope_signals(&ui.app().session.scene, 2);
    assert_eq!((pane(&ui), tile(&ui)), (vec![Gate], vec![Gate]));
    let input = (ui.app().session.controller)
        .input(ModuleId(2), input!(display::SCOPE, "in"))
        .unwrap();
    ui.app_mut().edit(|app| {
        app.session.controller.disconnect(input).unwrap();
        app.commit();
    });
    let _ = ui.redraw();
    assert_eq!((pane(&ui), tile(&ui)), (vec![Audio], vec![Audio]));
    ui.send(Message::Undo);
    assert_eq!((pane(&ui), tile(&ui)), (vec![Gate], vec![Gate]));
}

/// A readout on a surface shows the inner number as text.
#[test]
fn a_surface_readout_shows_the_inner_number() {
    let text = KIT
        .replace(&display::METER.kind(), &test_modules::READOUT.kind())
        .replace("PatchCable(from: (1, \"out\"), to: (3, \"in\")),", "")
        .replace(
            "output: \"out\"),\n                Exposed(name: \"Attack\"",
            "display: \"pitch\"),\n                Exposed(name: \"Attack\"",
        );
    let mut app = app_of(&text);
    app.run_engine(4_800);
    let kit = at(&app, &[1]);
    let inner = at(&app, &[1, 3]);
    let inside = app.session.values.get(inner, 2).unwrap().clone();
    assert_eq!(shown(&app, kit, "Meter").text, inside.text);
    assert!(!inside.text.is_empty());
}

/// A readout on a surface keeps the module's own text: the Delay's echo
/// time reads as on its own tile, from the same display values
/// (panel-widgets.md, Readout).
#[test]
fn a_surface_readout_keeps_its_own_text() {
    let text = KIT
        .replace(&display::METER.kind(), &fx::delay::DELAY.kind())
        .replace("PatchCable(from: (1, \"out\"), to: (3, \"in\")),", "")
        .replace(
            "output: \"out\"),\n                Exposed(name: \"Attack\"",
            "display: \"time_now\"),\n                Exposed(name: \"Attack\"",
        );
    let mut app = app_of(&text);
    app.run_engine(4_800);
    let kit = at(&app, &[1]);
    let outside = shown(&app, kit, "Meter");
    // A new Delay is in Notes, so its own text names the note too.
    assert_eq!(outside.text, "1/8 dotted, 375 ms");
    assert_eq!(outside.position, 0.375);
}

/// The Delay's Echo time keeps its own words on a surface, from the display
/// value's own text: "2 bars" at 20 BPM reads "2 bars, held at 16.0 s"
/// (module-faces.md, The taps face, Acceptance criteria).
#[test]
fn a_surface_says_the_delays_hold_in_its_own_words() {
    let text = KIT
        .replace(&display::METER.kind(), &fx::delay::DELAY.kind())
        .replace("PatchCable(from: (1, \"out\"), to: (3, \"in\")),", "")
        .replace(
            "output: \"out\"),\n                Exposed(name: \"Attack\"",
            "display: \"time_now\"),\n                Exposed(name: \"Attack\"",
        );
    let mut app = app_of(&text);
    let delay = kudelma_core::ModuleId(at(&app, &[1, 3]));
    let spec = &fx::delay::DELAY;
    assert!(spec.displays[0].text.is_some(), "the Echo time has its own words");
    let note = spec.params.iter().find(|p| p.name == "note").unwrap();
    let bar = note.options.choices.iter().position(|&name| name == "2 bars").unwrap();
    // The patch's Transport sets the tempo.
    let transport = kudelma_core::ModuleId(at(&app, &[2]));
    let controller = &mut app.session.controller;
    controller
        .set(delay, param!(fx::delay::DELAY, "time_mode"), 1.0)
        .unwrap();
    controller
        .set(delay, param!(fx::delay::DELAY, "note"), bar as f32)
        .unwrap();
    controller
        .set(transport, param!(transport::TRANSPORT, "tempo"), 20.0)
        .unwrap();
    controller.commit().unwrap();
    app.run_engine(4_800);
    let kit = at(&app, &[1]);
    assert_eq!(shown(&app, kit, "Meter").text, "2 bars, held at 16.0 s");
}

/// Displays through two levels, and in a stack, show the innermost module's
/// value; a stack shows its copy 0.
#[test]
fn a_display_shows_through_levels_and_stacks() {
    let text = KIT
        .replace(
            "    subpatches: {",
            r#"    subpatches: {
        "rack": SubPatch(
            metadata: Metadata(name: "Rack"),
            mode: Stack,
            copies: 3,
            modules: [PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("kit"), position: Some((0.0, 0.0)))],
            exposed: [
                Exposed(name: "Deep", module: 7, display: "Level"),
                Exposed(name: "Deep meter", module: 7, output: "Meter"),
            ],
        ),"#,
        )
        .replace(
            r#"subpatch: Some("kit"), position: Some((0.0, 0.0))),
        PatchModule(id: 2"#,
            r#"subpatch: Some("rack"), position: Some((0.0, 0.0))),
        PatchModule(id: 2"#,
        );
    let mut app = app_of(&text);
    app.run_engine(48_000);
    let rack = at(&app, &[1]);
    assert!(shown(&app, rack, "Deep").position > 0.5);
    let meter = shown(&app, rack, "Deep meter");
    assert_eq!(meter.hold, "−2.5 dB", "one copy's level, not the sum of three");
    assert_eq!(shown(&app, at(&app, &[1, 7]), "Meter").hold, meter.hold);
}

/// Only the tiles on screen are watched: a surface's light is, when the
/// canvas reports its tile, and reads the inner module's value.
#[test]
fn a_surface_light_is_watched_while_its_tile_is_on_screen() {
    let mut app = app_of(KIT);
    let kit = at(&app, &[1]);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![kit])));
    let watched: Vec<_> = app.watched_lights().unwrap().lights.iter().map(|e| e.light).collect();
    assert_eq!(
        watched,
        [
            (kit, widget(&app, kit, "Level"), 0),
            (kit, widget(&app, kit, "Fired"), 0)
        ]
    );
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    assert!(app.watched_lights().is_none());
}

/// Sends a peak over 1 to the meter at `meter`, as the telemetry thread does.
pub(crate) fn clip(app: &mut App, meter: (u32, usize)) {
    let (probe, after) = app.peak_resets()[&meter];
    let news = PeakNews {
        peak: 2.0,
        bad: false,
        probe: Some(probe),
        after,
    };
    let _ = app.send(Message::Telemetry(Update {
        peaks: vec![(meter, news)],
        ..Update::default()
    }));
}

/// True when the clip light of the meter at `meter` is lit as drawn.
pub(crate) fn lit(app: &App, (tile, index): (u32, usize)) -> bool {
    app.session.values.get(tile, index).is_some_and(|value| value.clip)
}

/// A clip light belongs to its widget: a reset on the surface leaves the
/// inner meter's light lit, and the reverse.
#[test]
fn a_reset_clears_one_meter_and_leaves_the_other() {
    let mut app = app_of(KIT);
    let (kit, inner) = (at(&app, &[1]), at(&app, &[1, 3]));
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![kit, inner])));
    let (outside, inside) = ((kit, widget(&app, kit, "Meter")), (inner, 0));
    for meter in [outside, inside] {
        clip(&mut app, meter);
    }
    assert!(lit(&app, outside) && lit(&app, inside));
    let _ = app.send(Message::Canvas(CanvasEvent::ClearClip {
        module: outside.0,
        widget: outside.1,
    }));
    assert!(!lit(&app, outside) && lit(&app, inside));
    clip(&mut app, outside);
    let _ = app.send(Message::ResetClip(inner));
    assert!(lit(&app, outside) && !lit(&app, inside));
    let _ = app.send(Message::ResetClip(kit));
    assert!(!lit(&app, outside), "Reset clip resets a surface's meters too");
}

/// A meter on the front panel has a clip light of its own, as a surface's
/// has: Reset clip on its module leaves it lit. A click clears its light, a
/// double-click resets both its light and its peak, and neither touches the
/// module's.
#[test]
fn a_front_panel_meter_keeps_its_own_clip_light() {
    let mut app = app_of(
        r#"Patch(
            version: 1,
            metadata: Metadata(name: "Meters"),
            modules: [PatchModule(id: 1, kind: "core.display.meter@1", position: Some((0.0, 0.0)))],
            exposed: [Exposed(name: "Meter", module: 1, output: "out")],
        )"#,
    );
    let front = kudelma_patch::FRONT_PANEL.0;
    let meters = [(1, 0), (front, widget(&app, front, "Meter"))];
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![1])));
    let _ = app.send(Message::TogglePane);
    let _ = app.send(Message::Pane(CanvasEvent::VisibleDisplays(vec![front])));
    for meter in meters {
        clip(&mut app, meter);
    }
    assert!(lit(&app, meters[0]) && lit(&app, meters[1]));
    let _ = app.send(Message::ResetClip(1));
    assert!(!lit(&app, meters[0]) && lit(&app, meters[1]));
    clip(&mut app, meters[0]);
    let _ = app.send(Message::Pane(CanvasEvent::ClearClip {
        module: front,
        widget: meters[1].1,
    }));
    assert!(lit(&app, meters[0]) && !lit(&app, meters[1]));
    clip(&mut app, meters[1]);
    assert!(lit(&app, meters[1]));
    let hold = |app: &App| {
        app.session
            .values
            .get(front, meters[1].1)
            .map(|value| value.hold.clone())
    };
    let held = hold(&app);
    let _ = app.send(Message::Pane(CanvasEvent::ResetMeter {
        module: front,
        widget: meters[1].1,
    }));
    assert!(lit(&app, meters[0]) && !lit(&app, meters[1]));
    assert_ne!(hold(&app), held, "the peak goes too");
}

/// A lit clip light on a surface follows its meter when the widgets move:
/// when an item before it goes, and when an undo brings it back. One whose
/// meter is gone is forgotten.
#[test]
fn a_clip_light_follows_its_meter_on_the_surface() {
    let mut app = app_of(KIT);
    let kit = at(&app, &[1]);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![kit])));
    let meter = (kit, widget(&app, kit, "Meter"));
    clip(&mut app, meter);
    let unexpose = |app: &mut App, name: &str| {
        let item = app.session.hierarchy.exposed_index(ModuleId(kit), name).unwrap();
        let _ = app.send(Message::Inspector(crate::inspector::Message::Unexpose {
            module: kit,
            index: item.0,
        }));
    };
    unexpose(&mut app, "Level");
    let moved = (kit, widget(&app, kit, "Meter"));
    assert_ne!(moved, meter, "the meter's widget moved");
    assert!(lit(&app, moved));
    assert!(!lit(&app, (kit, widget(&app, kit, "Attack"))));
    let _ = app.send(Message::Undo);
    assert!(lit(&app, (kit, widget(&app, kit, "Meter"))), "back where it was");
    unexpose(&mut app, "Meter");
    let _ = app.send(Message::Undo);
    assert!(
        !lit(&app, (kit, widget(&app, kit, "Meter"))),
        "a new meter starts clear"
    );
}

/// Two meters on one output keep their own clip lights when the widgets move,
/// and one whose name changed keeps its light too.
#[test]
fn two_meters_on_one_output_keep_their_own_clip_lights() {
    let two = KIT.replace(
        "Exposed(name: \"Attack\"",
        "Exposed(name: \"Meter B\", module: 3, output: \"out\"),\n Exposed(name: \"Attack\"",
    );
    let mut app = app_of(&two);
    let kit = at(&app, &[1]);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![kit])));
    let place = |app: &App, name: &str| (kit, widget(app, kit, name));
    for lit_one in ["Meter", "Meter B"] {
        let meter = place(&app, lit_one);
        clip(&mut app, meter);
        let item = app.session.hierarchy.exposed_index(ModuleId(kit), "Level").unwrap();
        let _ = app.send(Message::Inspector(crate::inspector::Message::Unexpose {
            module: kit,
            index: item.0,
        }));
        assert_ne!(place(&app, lit_one), meter, "the widgets moved");
        for name in ["Meter", "Meter B"] {
            assert_eq!(lit(&app, place(&app, name)), name == lit_one, "{name}, {lit_one} lit");
        }
        let _ = app.send(Message::Undo);
        let meter = place(&app, lit_one);
        let _ = app.send(Message::Canvas(CanvasEvent::ClearClip {
            module: meter.0,
            widget: meter.1,
        }));
    }
}

/// A widget goes with its name, then with its item under another name, and
/// then nowhere.
#[test]
fn a_display_is_followed_by_its_name_and_then_by_its_item() {
    let out = || kudelma_patch::ItemRef::output("out");
    let displays = |shown: &[(usize, u32, &str)]| -> super::SurfaceDisplays {
        (shown.iter())
            .map(|&(index, module, name)| ((7, index), ((module, out()), name.to_string())))
            .collect()
    };
    let before = displays(&[(0, 3, "A"), (1, 3, "B"), (2, 4, "C")]);
    let moved = super::moves(&before, &displays(&[(0, 4, "Renamed"), (1, 3, "B")]));
    let to = [0, 1, 2].map(|index| moved((7, index)));
    assert_eq!(to, [None, Some((7, 1)), Some((7, 0))]);
    let moved = super::moves(&before, &displays(&[(0, 3, "B"), (1, 3, "New")]));
    let to = [0, 1, 2].map(|index| moved((7, index)));
    assert_eq!(to, [Some((7, 1)), Some((7, 0)), None]);
    assert_eq!(moved((1, 0)), Some((1, 0)), "a module's own display stays");
}

/// A scope keeps its trace when the widgets move: a steady signal sends no
/// new one, so the old one must not be lost.
#[test]
fn a_trace_follows_its_scope_on_the_surface() {
    let mut app = app_of(KIT);
    app.run_engine(48_000);
    let kit = at(&app, &[1]);
    let trace = |app: &App| app.session.traces.get(kit, widget(app, kit, "Wave")).cloned();
    let (before, place) = (trace(&app), widget(&app, kit, "Wave"));
    assert!(before.is_some());
    let item = app.session.hierarchy.exposed_index(ModuleId(kit), "Level").unwrap();
    let _ = app.send(Message::Inspector(crate::inspector::Message::Unexpose {
        module: kit,
        index: item.0,
    }));
    assert_ne!(widget(&app, kit, "Wave"), place, "the widget moved");
    assert_eq!(trace(&app), before);
    assert!(app.session.traces.get(kit, place).is_none(), "nothing is left behind");
}

/// A light keeps its own reading when the widgets move: it never shows its
/// neighbour's until the next one arrives.
#[test]
fn a_reading_follows_its_light_on_the_surface() {
    let mut app = app_of(KIT);
    let kit = at(&app, &[1]);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![kit])));
    let place = |app: &App, name: &str| (kit, widget(app, kit, name), 0);
    let shown = |app: &App, name: &str| app.session.lights.get(&place(app, name)).copied();
    let (level, fired) = (place(&app, "Level"), place(&app, "Fired"));
    app.session.lights.extend([(level, 0.75), (fired, 0.25)]);
    let item = app.session.hierarchy.exposed_index(ModuleId(kit), "Level").unwrap();
    let _ = app.send(Message::Inspector(crate::inspector::Message::Unexpose {
        module: kit,
        index: item.0,
    }));
    assert_ne!(place(&app, "Fired"), fired, "the widget moved");
    assert_eq!(app.session.lights.values().copied().collect::<Vec<_>>(), [0.25]);
    assert_eq!(shown(&app, "Fired"), Some(0.25));
    let _ = app.send(Message::Undo);
    assert_eq!((place(&app, "Fired"), shown(&app, "Fired")), (fired, Some(0.25)));
    assert_eq!(shown(&app, "Level"), None, "a new light waits for its reading");
}

/// Collapsing tiles into a sub-patch, around a tile with a lit clip light,
/// leaves that light lit.
#[test]
fn a_clip_light_survives_a_collapse_around_its_tile() {
    let mut app = app_of(KIT);
    let kit = at(&app, &[1]);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![kit])));
    let meter = (kit, widget(&app, kit, "Meter"));
    clip(&mut app, meter);
    let _ = app.send(Message::MakeSubPatch(kit));
    assert!(
        !app.session.hierarchy.level_of(ModuleId(kit)).is_root(),
        "the tile moved inside: {}",
        app.alerts.status()
    );
    assert!(lit(&app, meter));
    assert!(app.session.clip_holds.get(meter).lit);
}

/// [`KIT`] in a window, showing the inside of the sub-patch, with the tile
/// with level id `lid` selected.
fn inside(text: &str, lid: u32) -> (Ui, u32) {
    let mut ui = Ui::with_app(app_of(text));
    let tile = at(ui.app(), &[1, lid]);
    ui.app_mut().show_level(&ModulePath::top(1));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![tile])));
    let _ = ui.redraw();
    (ui, tile)
}

/// The UI ID of the enclosing sub-patch's button on a row under **Displays**.
fn button(tile: u32, kind: &'static str, name: &str) -> kudelma_ui_core::UiId {
    ids::expose(&ids::display(&ids::panel(tile), kind, name), false)
}

/// Presses the button `id` with the keyboard.
pub(crate) fn press(ui: &mut Ui, id: &kudelma_ui_core::UiId) {
    ui.a11y_action(id, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(id));
    let _ = ui.key_down(kudelma_ui_core::Key::Enter, false);
    let _ = ui.key_up(kudelma_ui_core::Key::Enter);
    let _ = ui.redraw();
}

/// A module inside a sub-patch lists its displays after its parameters, each
/// with a description and an Expose button the keyboard presses. Exposing is
/// one undo step, marks the inner display, and says so in its hover text;
/// Unexpose takes it off again.
#[test]
fn a_display_is_exposed_from_its_row() {
    let text = KIT.replace("Exposed(name: \"Level\", module: 2, display: \"level\"),", "");
    let (mut ui, env) = inside(&text, 2);
    let kit = at(ui.app(), &[1]);
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's inspector");
    };
    let labels: Vec<&str> = rows.displays.iter().map(|row| row.label.as_str()).collect();
    assert_eq!(labels, ["Level"]);
    assert!(!rows.displays[0].description.is_empty());
    let id = button(env, "display", "level");
    press(&mut ui, &id);
    assert_eq!(ui.app().ui_snapshot().status, "Level is exposed on Kit");
    assert_eq!(ui.app().ui_snapshot().undo.as_deref(), Some("expose Level"));
    let items = |ui: &Ui| ui.app().session.hierarchy.exposed_items(ModuleId(kit)).count();
    assert_eq!(items(&ui), 5);
    let light = |ui: &Ui| {
        let panel = &ui.app().session.scene.module(env).expect("drawn").panel;
        // The face stands for the Level light, so it says it is exposed.
        let light = panel
            .widgets
            .iter()
            .find(|w| matches!(w.kind, kudelma_canvas::WidgetViewKind::Face(_)));
        let light = light.expect("the envelope's face");
        (light.exposed, light.hover.note.clone())
    };
    assert_eq!(light(&ui), (true, Some("Exposed as Level".to_string())));
    let tree = ui.a11y_tree();
    let name = tree.node_by_id(&id).name().map(str::to_string);
    // The pin keeps its name, pressed in now (visual-system.md, Pins).
    assert_eq!(name.as_deref(), Some("Show Level on Kit"));
    assert_eq!(tree.node_by_id(&id).toggled(), Some(accesskit::Toggled::True));
    press(&mut ui, &id);
    assert_eq!(items(&ui), 4);
    assert_eq!(light(&ui), (false, None));
    ui.app_mut().undo();
    assert_eq!(items(&ui), 5, "taking it off is one undo step");
}

/// The whole way, in a window: a light exposed inside with the keyboard shows
/// on the sub-patch's tile one level up, goes out when the inner light does,
/// and comes on again with it.
#[test]
fn an_exposed_light_follows_the_inner_light() {
    let text = KIT.replace("Exposed(name: \"Level\", module: 2, display: \"level\"),", "");
    let (mut ui, env) = inside(&text, 2);
    let (kit, gate) = (at(ui.app(), &[1]), at(ui.app(), &[1, 1]));
    press(&mut ui, &button(env, "display", "level"));
    ui.send(Message::OpenLevel(ModulePath::root()));
    let light = |ui: &mut Ui, value: f32| {
        let index = param!(math::CONSTANT, "value").index();
        ui.app_mut().set_param(gate, index, value);
        ui.app_mut().run_engine(4 * 48_000);
        let _ = ui.redraw();
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|tile| tile.id == kit).expect("drawn");
        let light = tile.widgets.iter().find(|w| w.label == "Level").expect("on the tile");
        assert_eq!(light.kind, "light");
        assert!(light.bounds.is_some(), "it is on screen");
        light.position
    };
    assert!(light(&mut ui, 0.75) > 0.5, "the gate is held");
    assert!(light(&mut ui, 0.0) < 0.01, "the envelope has closed");
    assert!(light(&mut ui, 0.75) > 0.5, "and it opens again");
}

/// A sub-patch's own rows: its displays are under **Displays**, not among
/// its parameters, and inside another sub-patch each can be exposed one level
/// further out.
#[test]
fn a_surfaces_displays_have_rows_and_go_further_out() {
    let (mut ui, kit) = inside(&racked(), 7);
    let rack = at(ui.app(), &[1]);
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    let labels = |rows: Vec<&str>| rows.join(", ");
    assert_eq!(
        labels(rows.displays.iter().map(|row| row.label.as_str()).collect()),
        "Level, Meter, Wave, Fired"
    );
    assert_eq!(
        labels(rows.params.iter().map(|row| row.label.as_str()).collect()),
        "Attack"
    );
    assert!(rows.resets_clip, "a meter on the surface has a Reset clip button");
    press(&mut ui, &button(kit, "exposed", "Wave"));
    assert_eq!(ui.app().ui_snapshot().status, "Wave is exposed on Rack");
    let own = ids::expose(&ids::display(&ids::panel(kit), "exposed", "Wave"), true);
    let app = ui.app();
    assert_eq!(
        app.session
            .hierarchy
            .exposed_index(ModuleId(rack), "Wave")
            .map(|item| item.0),
        Some(0)
    );
    press(&mut ui, &own);
    let gone = |tile| {
        ui.app()
            .session
            .hierarchy
            .exposed_index(ModuleId(tile), "Wave")
            .is_none()
    };
    assert!(gone(kit) && gone(rack), "taken off this surface and the one outside");
}

/// [`KIT`] inside a Rack, so the Kit's tile is an inner module.
fn racked() -> String {
    KIT.replace(
        "    subpatches: {",
        r#"    subpatches: {
        "rack": SubPatch(
            metadata: Metadata(name: "Rack"),
            modules: [PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("kit"), position: Some((0.0, 0.0)))],
        ),"#,
    )
    .replace(
        r#"subpatch: Some("kit"), position: Some((0.0, 0.0))),
        PatchModule(id: 2"#,
        r#"subpatch: Some("rack"), position: Some((0.0, 0.0))),
        PatchModule(id: 2"#,
    )
}

/// The UI ID of the Unexpose button a sub-patch tile has for its own display
/// `name`.
fn own_button(tile: u32, name: &str) -> kudelma_ui_core::UiId {
    ids::expose(&ids::display(&ids::panel(tile), "exposed", name), true)
}

/// The focus goes to the next row's button when Unexpose takes the focused
/// one away, else to the one before, else to the canvas: never to a text
/// field, which would take the next keys as text.
#[test]
fn unexpose_moves_the_focus_to_the_row_beside() {
    let (mut ui, kit) = inside(&racked(), 7);
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("a sub-patch's inspector");
    };
    let attack = ids::expose(&rows.params[0].row.ui, true);
    for (gone, next) in [
        ("Meter", own_button(kit, "Wave")),
        ("Fired", own_button(kit, "Wave")),
        ("Wave", own_button(kit, "Level")),
        ("Level", attack.clone()),
    ] {
        press(&mut ui, &own_button(kit, gone));
        assert_eq!(ui.runtime().focused(), Some(&next), "after {gone}");
    }
    press(&mut ui, &attack);
    assert!(on_canvas(&ui), "no row is left");
}

/// True when the canvas has the keys: it holds the focus, or nothing does.
fn on_canvas(ui: &Ui) -> bool {
    ui.runtime()
        .focused()
        .is_none_or(|focus| *focus == crate::canvas::canvas_id())
}

/// The enclosing sub-patch's button stays where it is, so it keeps the focus
/// through Expose, Unexpose, and an Undo of either.
#[test]
fn the_enclosing_button_keeps_the_focus() {
    let (mut ui, kit) = inside(&racked(), 7);
    let id = button(kit, "exposed", "Wave");
    press(&mut ui, &id);
    assert_eq!(ui.runtime().focused(), Some(&id));
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&id), "after Undo of the Expose");
    ui.send(Message::Redo);
    press(&mut ui, &id);
    assert_eq!(ui.runtime().focused(), Some(&id), "after Unexpose");
}

/// A Redo of an Unexpose takes the tile's own row away again, so the focus
/// on it goes to the row beside it.
#[test]
fn redo_moves_the_focus_to_the_row_beside() {
    let (mut ui, kit) = inside(&racked(), 7);
    let wave = own_button(kit, "Wave");
    press(&mut ui, &wave);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    ui.a11y_action(&wave, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&wave), "Undo brought the row back");
    ui.send(Message::Redo);
    let _ = ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&own_button(kit, "Fired")));
}

/// An Undo of an Expose shows the level it was made on, where the tile's own
/// rows are not shown: the focus on one goes to the canvas, so the Undo and
/// Redo keys still work.
#[test]
fn undo_of_an_expose_shows_its_level_and_gives_the_canvas_the_focus() {
    let text = KIT.replace("Exposed(name: \"Level\", module: 2, display: \"level\"),", "");
    let (mut ui, env) = inside(&text, 2);
    let kit = at(ui.app(), &[1]);
    press(&mut ui, &button(env, "display", "level"));
    ui.send(Message::OpenLevel(ModulePath::root()));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![kit])));
    let _ = ui.redraw();
    let level = own_button(kit, "Level");
    ui.a11y_action(&level, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&level));
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.level, ModulePath::top(1), "inside the Kit");
    assert!(on_canvas(&ui), "{:?}", ui.runtime().focused());
    let items = |ui: &Ui| ui.app().session.hierarchy.exposed_items(ModuleId(kit)).count();
    assert_eq!(items(&ui), 4);
    let authors = ui.app().session.document.info().authors.clone();
    let redo = kudelma_ui_core::Modifiers::platform_shortcut() | kudelma_ui_core::Modifiers::SHIFT;
    let _ = ui.tap(kudelma_ui_core::Key::Character('z'), redo);
    assert_eq!(items(&ui), 5, "the Redo keys expose Level again");
    assert_eq!(ui.app().session.document.info().authors, authors);
    let _ = ui.tap(
        kudelma_ui_core::Key::Character('z'),
        kudelma_ui_core::Modifiers::platform_shortcut(),
    );
    assert_eq!(items(&ui), 4, "and the Undo keys take it off");
}

/// Deleting the selected tile takes its inspector rows with it, and so does
/// going up a level: the focus on one goes to the canvas.
#[test]
fn a_row_that_goes_with_its_tile_loses_the_focus() {
    for deletes in [true, false] {
        let (mut ui, kit) = inside(&racked(), 7);
        let id = own_button(kit, "Wave");
        ui.a11y_action(&id, accesskit::Action::Focus);
        assert_eq!(ui.runtime().focused(), Some(&id));
        ui.send(if deletes {
            Message::Canvas(CanvasEvent::Delete(vec![kit]))
        } else {
            Message::OpenLevel(ModulePath::root())
        });
        let _ = ui.redraw();
        assert!(on_canvas(&ui), "deletes: {deletes}: {:?}", ui.runtime().focused());
    }
}

/// A display inside a slot cannot be exposed. Its button is off, says why in
/// its hover text and its name, stays a Tab stop, and does nothing.
#[test]
fn a_slots_display_says_why_it_cannot_be_exposed() {
    let text = KIT
        .replace("Exposed(name: \"Level\", module: 2, display: \"level\"),", "")
        .replace("Exposed(name: \"Attack\", module: 2, param: \"attack\"),", "");
    let (mut ui, envelope) = inside(&text, 2);
    // Tall enough that the slot's Displays rows show without scrolling.
    ui.resize(crate::ui_test::WINDOW.width, 1200.0);
    ui.send(Message::MakeSlot {
        module: envelope,
        role: "core.role.envelope".to_string(),
    });
    let slot = ui
        .app()
        .session
        .hierarchy
        .slot_of_part(ModuleId(envelope))
        .expect("a slot")
        .0;
    ui.send(Message::Canvas(CanvasEvent::Select(vec![slot])));
    let _ = ui.redraw();
    let Inspector::Slot(rows) = ui.app().inspector_model() else {
        panic!("a slot's inspector");
    };
    let row = rows.displays.first().expect("the envelope's light");
    let id = ids::expose(&row.ui, false);
    assert!(ui.runtime().focus_stops().contains(&id), "the keys reach it");
    let reason = kudelma_patch::hierarchy::DISPLAY_IN_SLOT;
    assert_eq!(
        row.exposure.as_ref().and_then(|exposure| exposure.off),
        Some(reason),
        "the words its hover text shows"
    );
    let name = format!("Show {} on Kit. {reason}", row.label);
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&id);
    assert_eq!(node.name(), Some(name.as_str()));
    assert!(node.is_disabled());
    let bounds = ui.runtime().bounds(&id).expect("on screen");
    ui.move_to(bounds.center());
    ui.lay_out_panels();
    assert_eq!(
        ui.runtime().hover_text().map(|(id, _)| id.clone()),
        Some(id.clone()),
        "resting the pointer on it says why"
    );
    let kit = at(ui.app(), &[1]);
    let items = |ui: &Ui| ui.app().session.hierarchy.exposed_items(ModuleId(kit)).count();
    let before = items(&ui);
    assert_eq!(before, 3, "Meter, Wave, and Fired");
    press(&mut ui, &id);
    assert_eq!(items(&ui), before, "Enter exposes nothing");
    ui.a11y_action(&id, accesskit::Action::Click);
    assert_eq!(items(&ui), before, "a screen reader's Click exposes nothing");
    ui.move_to(bounds.center());
    let _ = ui.press();
    let _ = ui.release();
    assert_eq!(items(&ui), before, "a pointer's click exposes nothing");
}

/// A drag of the label of a slot's display says why it cannot be exposed
/// once it begins, in its button's words, and its drop exposes nothing.
/// Its label shows no drag tip.
#[test]
fn a_slots_display_dragged_says_why() {
    let text = KIT
        .replace("Exposed(name: \"Level\", module: 2, display: \"level\"),", "")
        .replace("Exposed(name: \"Attack\", module: 2, param: \"attack\"),", "");
    let (mut ui, envelope) = inside(&text, 2);
    // Tall enough that the slot's Displays rows show without scrolling.
    ui.resize(1800.0, 1200.0);
    crate::pane::tests::toggle(&mut ui);
    ui.send(Message::MakeSlot {
        module: envelope,
        role: "core.role.envelope".to_string(),
    });
    let slot = (ui.app().session.hierarchy.slot_of_part(ModuleId(envelope)))
        .expect("a slot")
        .0;
    ui.send(Message::Canvas(CanvasEvent::Select(vec![slot])));
    let _ = ui.redraw();
    let Inspector::Slot(rows) = ui.app().inspector_model() else {
        panic!("a slot's inspector");
    };
    let row = rows.displays.first().expect("the envelope's light");
    assert!(!row.drag_tip, "no tip on what cannot be exposed");
    let label = ids::part(&row.ui, ids::LABEL);
    let kit = at(ui.app(), &[1]);
    let items = |ui: &Ui| ui.app().session.hierarchy.exposed_items(ModuleId(kit)).count();
    let before = items(&ui);
    ui.lay_out_panels();
    let from = ui.runtime().bounds(&label).expect("the label").center();
    let to = ui.pane().expect("the pane").bounds.center();
    ui.move_to(from);
    let _ = ui.press();
    ui.move_to(kudelma_ui_core::Point::new(
        (from.x + to.x) / 2.0,
        (from.y + to.y) / 2.0,
    ));
    ui.move_to(to);
    let _ = ui.redraw();
    let reason = kudelma_patch::hierarchy::DISPLAY_IN_SLOT;
    assert_eq!(ui.app().ui_snapshot().status, reason);
    assert_eq!(ui.app().drop_marks(), Default::default(), "no ghost, no outline");
    let _ = ui.release();
    let _ = ui.redraw();
    assert_eq!(items(&ui), before, "the drop exposes nothing");
}

/// An edit that puts something on a full panel is done, and the status line
/// says that the panel grew. Expose on it is refused, and says why.
#[test]
fn a_full_panel_grows_for_an_edit_and_refuses_expose() {
    let panel =
        r#"panel: Some(Panel(size: (64, 64), widgets: [Widget(kind: Scope, bind: "Wave", size: Some((64, 64)))])),"#;
    let wave = r#"exposed: [Exposed(name: "Wave", module: 5, output: "out")],"#;
    let (start, end) = (
        KIT.find("exposed: [").unwrap(),
        KIT.find("            ],\n        ),\n    },").unwrap(),
    );
    let full = format!("{}{wave}{panel}{}", &KIT[..start], &KIT[end + "            ],".len()..]);
    let (mut ui, envelope) = inside(&full, 2);
    let kit = at(ui.app(), &[1]);
    let height = |ui: &Ui| ui.app().session.hierarchy.panel_of(ModuleId(kit)).unwrap().size.1;
    let before = height(&ui);
    let index = param!(env::ENVELOPE, "decay").index();
    ui.app_mut().expose(envelope, index);
    assert_eq!(ui.app().alerts.status(), "Cannot expose: The panel is full");
    assert_eq!(height(&ui), before, "Expose never grows it");
    ui.send(Message::Mode(crate::modes::Message::SetMode {
        tile: kit,
        mode: kudelma_patch::Mode::Select,
    }));
    // Its tile makes room on its own level (free-places.md).
    let said = ui.app().alerts.status();
    let start = "The Kit panel is now taller than 64 rows. Kit grew and moved";
    assert!(said.starts_with(start), "{said}");
    assert!(height(&ui) > before);
    ui.app_mut().undo();
    assert_eq!(height(&ui), before);
    ui.app_mut().expose(envelope, index);
    assert_eq!(
        ui.app().alerts.status(),
        "Cannot expose: The panel is full",
        "said once"
    );
}

/// Make slot says which displays it takes off the surface, and Undo brings
/// them back. With none there, it says nothing of them.
#[test]
fn make_slot_names_the_displays_it_takes_off() {
    let two = KIT.replace(
        "exposed: [",
        "exposed: [Exposed(name: \"Glow\", module: 2, display: \"level\"),",
    );
    let taken_off = "Level was taken off Kit: displays inside a slot can't be exposed yet.";
    for (text, said) in [
        (KIT.to_string(), format!("Envelope slot made. {taken_off}")),
        (
            two,
            format!("Envelope slot made. {taken_off}").replace("Level was", "Glow, Level were"),
        ),
        (
            KIT.replace("Exposed(name: \"Level\", module: 2, display: \"level\"),", ""),
            "Envelope slot made.".to_string(),
        ),
    ] {
        let (mut ui, envelope) = inside(&text, 2);
        let kit = ModuleId(at(ui.app(), &[1]));
        let count = |ui: &Ui| ui.app().session.hierarchy.exposed_items(kit).count();
        let before = count(&ui);
        ui.send(Message::MakeSlot {
            module: envelope,
            role: "core.role.envelope".to_string(),
        });
        assert_eq!(ui.app().alerts.status(), said);
        ui.app_mut().undo();
        assert_eq!(count(&ui), before);
    }
}

/// The control channel names a surface's displays as it names a module's:
/// plainly, with `display:`, and with the display's kind. A name it gives
/// finds the same display again.
#[test]
fn the_control_channel_names_a_surfaces_displays() {
    let app = app_of(KIT);
    let (graph, hierarchy) = (app.session.controller.graph(), &app.session.hierarchy);
    let kit = at(&app, &[1]);
    for (name, kind) in [
        ("Level", "light"),
        ("Meter", "meter"),
        ("Wave", "scope"),
        ("Fired", "light"),
    ] {
        let part = Part::Display(kit, widget(&app, kit, name));
        for text in [
            name.to_string(),
            format!("display:{name}"),
            format!("display:{kind}:{name}"),
        ] {
            assert_eq!(targets::find(graph, hierarchy, kit, &text), Ok(part), "{text}");
        }
        let given = targets::name(graph, hierarchy, part);
        assert_eq!(given, Some(format!("{kit}:{name}")));
    }
    let attack = widget(&app, kit, "Attack");
    assert_eq!(
        targets::find(graph, hierarchy, kit, "Attack"),
        Ok(Part::Control(kit, attack))
    );
    let missing = targets::find(graph, hierarchy, kit, "display:Attack");
    assert_eq!(missing, Err(format!("module {kit} (Kit) has no display `Attack`")));
    let no_control = super::find_control(graph, hierarchy, kit, "Level");
    assert_eq!(no_control, None, "a display is no control");
}

/// A display on a surface is a node with its name and its value, and no Tab
/// stop (panels.md, A display on a surface is read, not played).
#[test]
fn a_screen_reader_reads_a_surfaces_displays() {
    let mut app = app_of(KIT);
    app.run_engine(48_000);
    let mut ui = Ui::with_app(app);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let snapshot = ui.app().ui_snapshot();
    let ids = ui.app().a11y_widget_ids(&snapshot);
    let kit = at(ui.app(), &[1]);
    for (name, says) in [
        ("Level", "Level: 0.70"),
        ("Meter", "Out: \u{2212}2.5 dB"),
        ("Wave", "Lowest -1.00, highest 1.00"),
        ("Fired", "Fired: lit"),
    ] {
        let id = ids.get(kit, widget(ui.app(), kit, name)).expect("a UI ID");
        assert!(!ui.runtime().focus_stops().contains(id));
        let node = tree.node_by_id(id);
        assert_eq!(node.name(), Some(name));
        assert_eq!(node.description(), Some(says), "{name}");
    }
}

/// Tab on a tile goes from knob to knob and passes the displays between them
/// (panels.md, Focus order).
#[test]
fn tab_passes_a_surfaces_displays() {
    let text = KIT.replace(
        "Exposed(name: \"Fired\", module: 6, display: \"fired\"),",
        "Exposed(name: \"Fired\", module: 6, display: \"fired\"),
                Exposed(name: \"Decay\", module: 2, param: \"decay\"),",
    );
    let mut app = app_of(&text);
    let kit = at(&app, &[1]);
    let (attack, decay) = (widget(&app, kit, "Attack"), widget(&app, kit, "Decay"));
    assert!(decay > attack + 2, "Wave and Fired are between the knobs");
    app.session.selection = [kit].into_iter().collect();
    let mut ui = Ui::with_app(app);
    let _ = ui.redraw();
    ui.app_mut().a11y.request_control(Some((kit, attack)));
    let _ = ui.redraw();
    let name = |ui: &mut Ui| ui.a11y_tree().focused().name().unwrap_or_default().to_string();
    let mut visited = vec![name(&mut ui)];
    let _ = ui.tap(kudelma_ui_core::Key::Tab, kudelma_ui_core::Modifiers::NONE);
    visited.push(name(&mut ui));
    let _ = ui.tap(kudelma_ui_core::Key::Tab, kudelma_ui_core::Modifiers::SHIFT);
    visited.push(name(&mut ui));
    assert_eq!(visited, ["Attack", "Decay", "Attack"]);
}

/// Make slot at the top level names the displays it takes off the front
/// panel, which a file can hold.
#[test]
fn make_slot_names_the_displays_it_takes_off_the_front_panel() {
    let text = KIT.replace(
        "    modules: [\n        PatchModule(id: 1, kind: \"core.struct.subpatch@1\"",
        "    exposed: [Exposed(name: \"Glow\", module: 3, display: \"level\")],\n    modules: [\n        \
         PatchModule(id: 3, kind: \"core.mod.envelope@1\"),\n        \
         PatchModule(id: 1, kind: \"core.struct.subpatch@1\"",
    );
    let mut app = app_of(&text);
    let module = at(&app, &[3]);
    let _ = app.send(Message::MakeSlot {
        module,
        role: "core.role.envelope".to_string(),
    });
    assert_eq!(
        app.alerts.status(),
        "Envelope slot made. Glow was taken off the front panel: displays inside a slot can't be exposed yet."
    );
}

/// Unexpose on one of two rows of one output leaves the other.
#[test]
fn unexpose_takes_one_of_two_names_of_an_output() {
    let two = KIT.replace(
        "Exposed(name: \"Attack\"",
        "Exposed(name: \"Meter B\", module: 3, output: \"out\"),\n Exposed(name: \"Attack\"",
    );
    for (gone, left) in [("Meter", "Meter B"), ("Meter B", "Meter")] {
        let mut app = app_of(&two);
        let kit = ModuleId(at(&app, &[1]));
        let item = app.session.hierarchy.exposed_index(kit, gone).unwrap();
        let _ = app.send(Message::Inspector(crate::inspector::Message::Unexpose {
            module: kit.0,
            index: item.0,
        }));
        let has = |name: &str| app.session.hierarchy.exposed_index(kit, name).is_some();
        assert!(!has(gone) && has(left), "{gone}");
        assert_eq!(app.alerts.status(), format!("{gone} is no longer exposed on Kit"));
    }
}
