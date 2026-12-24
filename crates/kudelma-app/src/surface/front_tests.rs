//! The front panel in the app: exposing at the top level, and the values
//! its controls show (panels.md, The panel editor and Values on the front
//! panel).

use super::app_tests::{app_of, press};
use super::{WidgetIndex, item_target, widget_named};
use crate::inspector::{Inspector, ids};
use crate::ui_test::Ui;
use crate::{App, CanvasEvent, Message};
use kudelma_core::{EngineConfig, ModuleId, ModuleNames, param};
use kudelma_modules::filter;
use kudelma_patch::{FRONT_PANEL, ItemIndex, Patch};

/// A sine through a filter to the output, with `exposed` as the front panel.
fn patch(cutoff: f32, exposed: &str) -> String {
    format!(
        r#"Patch(
    version: 1,
    metadata: Metadata(name: "Front"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.sine@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {{"cutoff": {cutoff:?}}}, position: Some((300.0, 0.0))),
        PatchModule(id: 3, kind: "core.io.audio-out@1", position: Some((600.0, 0.0))),
        PatchModule(id: 4, kind: "core.level.factor-offset@1", params: {{"factor": 0.0003}}, position: Some((0.0, 400.0))),
        PatchModule(id: 5, kind: "core.clock.transport@1", position: Some((300.0, 400.0))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "low_pass"), to: (3, "in")),
    ],
    exposed: [{exposed}],
)"#
    )
}

/// What the front-panel control called `name` shows.
fn shown(app: &App, name: &str) -> kudelma_canvas::WidgetValue {
    let WidgetIndex(index) = widget_named(&app.session.hierarchy, FRONT_PANEL, name).expect("on the panel");
    app.session.values.get(FRONT_PANEL.0, index).cloned().expect("a value")
}

/// The value of `param` of module `id` now.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads a parameter by name on whichever module a test gives it (ADR-0080)"
)]
fn value(app: &App, id: u32, param: &str) -> f32 {
    let node = app.session.controller.graph().node(ModuleId(id)).expect("the module");
    node.params[node.parameter_index(param).expect("the parameter")]
}

/// Types `text` on the front-panel control called `name`.
fn type_on(app: &mut App, name: &str, text: &str) {
    let WidgetIndex(widget) = widget_named(&app.session.hierarchy, FRONT_PANEL, name).expect("on the panel");
    let _ = app.send(Message::Canvas(CanvasEvent::TypedValue {
        module: FRONT_PANEL.0,
        widget,
        text: text.to_string(),
    }));
}

/// The names on the front panel.
fn names(app: &App) -> Vec<String> {
    let items = app.session.hierarchy.exposed_items(FRONT_PANEL);
    items.map(|(_, e)| e.name.clone()).collect()
}

/// At the top level a row's button puts the parameter on the front panel and
/// takes it off, each as one undo step with its own words, and the focus
/// stays on the button.
#[test]
fn expose_at_the_top_puts_an_item_on_the_front_panel() {
    let mut ui = Ui::with_app(app_of(&patch(1000.0, "")));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![2])));
    let _ = ui.redraw();
    let id = ids::expose(&ids::row(2, ids::Kind::Param, "cutoff"), false);
    let said = |ui: &mut Ui| {
        let tree = ui.a11y_tree();
        tree.node_by_id(&id).name().map(str::to_string).expect("a name")
    };
    let pressed = |ui: &mut Ui| ui.a11y_tree().node_by_id(&id).toggled() == Some(accesskit::Toggled::True);
    assert_eq!(said(&mut ui), "Show Cutoff on the panel");
    assert!(!pressed(&mut ui));
    press(&mut ui, &id);
    assert_eq!(names(ui.app()), ["Cutoff"]);
    assert_eq!(ui.app().ui_snapshot().status, "Cutoff added to the panel");
    assert_eq!(ui.app().ui_snapshot().undo.as_deref(), Some("expose Cutoff"));
    assert_eq!(ui.runtime().focused(), Some(&id), "the focus stays");
    assert_eq!(said(&mut ui), "Show Cutoff on the panel", "a toggle keeps its name");
    assert!(pressed(&mut ui));
    ui.app_mut().undo();
    assert!(names(ui.app()).is_empty());
    ui.app_mut().redo();
    assert_eq!(names(ui.app()), ["Cutoff"]);
    let _ = ui.redraw();
    press(&mut ui, &id);
    assert!(names(ui.app()).is_empty());
    assert_eq!(ui.app().ui_snapshot().status, "Cutoff removed from the panel");
}

/// Deleting a module takes its items off the front panel, in the same undo
/// step, also in a patch with no sub-patch.
#[test]
fn deleting_a_module_takes_its_items_off_the_front_panel() {
    let exposed = r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        Exposed(name: "Detune", module: 4, param: "factor")"#;
    let mut app = app_of(&patch(1000.0, exposed));
    assert!(app.delete_modules(&[2]));
    assert_eq!(names(&app), ["Detune"]);
    assert_eq!(value(&app, 4, "factor"), 0.0003);
    assert_eq!(shown(&app, "Detune").text, "+0.00");
}

/// A value outside only the front panel's range stays as it is: the control
/// sits at that end, says so, and shows the real value. The first change,
/// from the inner control too, brings it inside.
#[test]
fn a_value_outside_the_front_panels_range_is_left_alone() {
    let exposed = r#"Exposed(name: "Cutoff", module: 2, param: "cutoff", range: Some((100.0, 1000.0)))"#;
    for (cutoff, position, beyond, text) in [
        (5000.0, 1.0, Some(kudelma_canvas::Beyond::Above), "5.0 kHz"),
        (50.0, 0.0, Some(kudelma_canvas::Beyond::Below), "50 Hz"),
        (1000.0, 1.0, None, "1.0 kHz"),
        (100.0, 0.0, None, "100 Hz"),
    ] {
        let mut app = app_of(&patch(cutoff, exposed));
        assert_eq!(app.session.document.load_notes(), [], "nothing to say");
        assert_eq!(value(&app, 2, "cutoff"), cutoff);
        let widget = shown(&app, "Cutoff");
        assert_eq!((widget.position, widget.beyond), (position, beyond));
        assert_eq!(widget.text, text);
        let index = param!(filter::SVF, "cutoff").index();
        app.set_param(2, index, 7000.0);
        assert_eq!(value(&app, 2, "cutoff"), 1000.0, "the inner control brings it in");
        app.refresh_values();
        assert_eq!(shown(&app, "Cutoff").beyond, None);
    }
}

/// A screen reader hears that a value is past the front panel's range, after
/// the value itself.
#[test]
fn a_screen_reader_hears_that_a_value_is_past_the_range() {
    let exposed = r#"Exposed(name: "Cutoff", module: 2, param: "cutoff", range: Some((100.0, 1000.0)))"#;
    for (cutoff, says) in [
        (5000.0, "5.0 kHz, above the range"),
        (50.0, "50 Hz, below the range"),
        (500.0, "500 Hz"),
    ] {
        let mut ui = Ui::with_app(app_of(&patch(cutoff, exposed)));
        ui.send(Message::TogglePane);
        let _ = ui.redraw();
        let tree = ui.a11y_tree();
        let node = tree.node_by_id(&crate::pane::controls_id()).node("Cutoff");
        assert_eq!(node.description(), Some(says));
    }
}

/// A control that the front panel keeps in a narrower range says so, in its
/// hover text and to a screen reader. With no range, or one no narrower than
/// the control's own, it says only where it is exposed.
#[test]
fn a_modules_own_control_says_the_front_panel_limits_it() {
    for (range, limit) in [
        ("range: Some((100.0, 1000.0))", Some("100 Hz to 1.0 kHz")),
        ("range: Some((20.0, 20000.0))", None),
        ("range: None", None),
    ] {
        let exposed = format!(r#"Exposed(name: "Bright", module: 2, param: "cutoff", {range})"#);
        let mut ui = Ui::with_app(app_of(&patch(500.0, &exposed)));
        let _ = ui.redraw();
        let view = ui.app().session.scene.module(2).expect("the filter");
        let cutoff = view.panel.widgets.iter().find(|w| w.label == "Cutoff").expect("a knob");
        let note = match limit {
            Some(limit) => format!("Exposed as Bright. The front panel limits it to {limit}"),
            None => "Exposed as Bright".to_string(),
        };
        assert_eq!(cutoff.hover.note.as_deref(), Some(note.as_str()));
        let spoken = match limit {
            Some(limit) => format!("500 Hz. The front panel limits it to {limit}"),
            None => "500 Hz".to_string(),
        };
        let tree = ui.a11y_tree();
        let id = crate::a11y::tree::tile_id(2).with("param").with("cutoff");
        assert_eq!(tree.node_by_id(&id).description(), Some(spoken.as_str()));
        // The panel's own control spans the range, so it has no such line.
        ui.send(Message::TogglePane);
        let _ = ui.redraw();
        let tree = ui.a11y_tree();
        let node = tree.node_by_id(&crate::pane::controls_id()).node("Bright");
        assert_eq!(node.description(), Some("500 Hz"));
    }
}

/// A sub-patch's own control says it too, after where it leads: the front
/// panel limits it as it limits a module's.
#[test]
fn a_sub_patch_control_says_the_front_panel_limits_it() {
    let exposed = r#"exposed: [Exposed(name: "Rise", module: 1, param: "Attack", range: Some((0.01, 0.1)))],
)"#;
    let text = super::app_tests::KIT
        .trim_end()
        .strip_suffix(')')
        .expect("a patch")
        .to_string()
        + exposed;
    let app = app_of(&text);
    let WidgetIndex(attack) = widget_named(&app.session.hierarchy, ModuleId(1), "Attack").expect("a control");
    let tile = app.session.scene.module(1).expect("the sub-patch's tile");
    assert_eq!(
        tile.panel.widgets[attack].hover.note.as_deref(),
        Some("Controls Envelope › Attack. Exposed as Rise. The front panel limits it to 10.0 ms to 100 ms")
    );
}

/// A screen reader's SetValue on a control with a narrower range, on a
/// sub-patch's tile and in the Panel pane: the module inside gets a number
/// within the range to the last bit, and one past it stops at its end.
#[test]
fn set_value_on_a_narrowed_control_is_exact_and_stays_in_range() {
    let text = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Front"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 500.0})],
            exposed: [Exposed(name: "Bright", module: 1, param: "cutoff", range: Some((100.0, 5000.0)))],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 500.0}, position: Some((300.0, 0.0))),
    ],
    exposed: [Exposed(name: "Cutoff", module: 2, param: "cutoff", range: Some((100.0, 5000.0)))],
)"#;
    let mut ui = Ui::with_app(app_of(text));
    ui.send(Message::TogglePane);
    let _ = ui.redraw();
    let on_tile = crate::a11y::tree::tile_id(1).with("exposed").with("Bright");
    let tree = ui.a11y_tree();
    let in_pane = tree.node_by_id(&crate::pane::controls_id()).node("Cutoff");
    let in_pane = in_pane.ui_id().expect("an ID").clone();
    for (control, tile, name) in [(on_tile, ModuleId(1), "Bright"), (in_pane, FRONT_PANEL, "Cutoff")] {
        let (module, index) = {
            let session = &ui.app().session;
            let mut items = session.hierarchy.exposed_items(tile);
            let item = items.find(|(_, e)| e.name == name).expect("an item").0;
            let target = item_target(session.controller.graph(), &session.hierarchy, tile, item);
            target.map(|target| (target.module, target.index)).expect("a target")
        };
        let stored = |ui: &Ui| ui.app().session.controller.graph().node(module).unwrap().params[index];
        // Several do not come back from their place on a logarithmic knob to
        // the last bit.
        for hz in [440.0, 800.0, 1000.0, 2000.0, 123.456, 100.0, 5000.0] {
            ui.a11y_set_value(&control, hz);
            assert_eq!(stored(&ui).to_bits(), (hz as f32).to_bits(), "{name}: {hz}");
        }
        for (sent, kept) in [(20.0, 100.0), (20_000.0, 5000.0)] {
            ui.a11y_set_value(&control, sent);
            assert_eq!(stored(&ui), kept, "{name}: {sent}");
        }
    }
}

/// `kudelma render` and the app play the same file the same, with a value
/// outside the front panel's range, and as it plays with no front panel.
#[test]
fn a_front_panel_does_not_change_how_a_file_plays() {
    let exposed = r#"Exposed(name: "Cutoff", module: 2, param: "cutoff", range: Some((100.0, 200.0)))"#;
    let config = EngineConfig::default();
    let play = |engine: &mut kudelma_core::Engine| {
        let (mut left, mut right) = (vec![0.0; 512], vec![0.0; 512]);
        let mut out = Vec::new();
        for _ in 0..20 {
            engine.process(&mut left, &mut right);
            out.extend(left.iter().map(|sample| sample.to_bits()));
        }
        out
    };
    let rendered = |exposed: &str| {
        let patch = Patch::from_ron(&patch(5000.0, exposed)).unwrap();
        let loaded = patch.prepare(kudelma_modules::registry(), config, None).unwrap();
        play(&mut { loaded.parts }.engine)
    };
    let with = rendered(exposed);
    assert_eq!(with, rendered(""), "as with no front panel");
    assert!(with.iter().any(|&bits| f32::from_bits(bits).abs() > 0.1), "it plays");
    let mut app = app_of(&patch(5000.0, exposed));
    let engine = app.session.engine.stream.idle_mut().unwrap();
    assert_eq!(play(engine), with, "the app too");
}

/// A linear parameter with no unit reads as a percent of a narrower range
/// from 0 up, and takes a percent typed on it or in its row; with no range,
/// or on the inner control, it is the plain number.
#[test]
fn a_share_of_a_narrow_range_reads_as_a_percent() {
    let item = |range: &str| format!(r#"Exposed(name: "Detune", module: 4, param: "factor"{range})"#);
    let mut app = app_of(&patch(1000.0, &item(", range: Some((0.0, 0.003))")));
    assert_eq!(shown(&app, "Detune").text, "10%");
    for (typed, text, set) in [
        ("50", "50%", 0.0015),
        ("20 %", "20%", 0.0006),
        ("0,6%", "1%", 0.000_018),
        ("150%", "100%", 0.003),
    ] {
        type_on(&mut app, "Detune", typed);
        assert_eq!(shown(&app, "Detune").text, text, "{typed}");
        assert!((value(&app, 4, "factor") - set).abs() < 1e-7, "{typed}");
    }
    assert!(app.typed_check(FRONT_PANEL.0, 0, "half").is_err());
    let Some(target) = item_target(
        app.session.controller.graph(),
        &app.session.hierarchy,
        FRONT_PANEL,
        ItemIndex(0),
    ) else {
        panic!("the knob moves a parameter");
    };
    assert_eq!((target.spec.min, target.spec.max), (0.0, 0.003));
    app.session.selection = [4].into_iter().collect();
    let Inspector::Module(rows) = app.inspector_model() else {
        panic!("a module's inspector");
    };
    let row = rows.params.iter().find(|row| row.label == "Factor").expect("factor");
    assert_eq!(row.value, "+0.003", "the inner row keeps its number");
    for range in ["", ", range: Some((-0.003, 0.003))"] {
        let app = app_of(&patch(1000.0, &item(range)));
        assert!(!shown(&app, "Detune").text.contains('%'), "{range}");
    }
}

/// Deleting a module takes its item and its widget off a designed front
/// panel in one step. Undo brings both back in their place, and redo takes
/// them off again.
#[test]
fn undo_brings_back_what_a_delete_took_off_the_front_panel() {
    let designed = r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        Exposed(name: "Gain", module: 4, param: "factor"),
    ],
    panel: Some(Panel(size: (6, 6), widgets: [
        Widget(kind: Knob, at: (0, 0), bind: "Gain"),
        Widget(kind: Fader, at: (3, 0), bind: "Cutoff"),
    ])),
    midi: ["#;
    let mut app = app_of(&patch(1000.0, designed));
    let panel = |app: &App| app.session.hierarchy.panel_of(FRONT_PANEL).cloned().expect("a panel");
    let before = panel(&app);
    let _ = app.send(Message::Canvas(CanvasEvent::Delete(vec![2])));
    assert_eq!(names(&app), ["Gain"]);
    assert_eq!(panel(&app).widgets.len(), 1);
    app.undo();
    assert_eq!(names(&app), ["Cutoff", "Gain"]);
    assert_eq!(panel(&app), before);
    app.redo();
    assert_eq!(names(&app), ["Gain"]);
    assert_eq!(panel(&app).widgets.len(), 1);
}

/// A file with a value outside its parameter's range, an item that stands
/// for nothing, and two items of one name opens with a note of each, counts
/// as changed, and is written only when the player saves.
#[test]
fn what_was_put_right_on_the_front_panel_is_saved_only_by_the_player() {
    let folder = kudelma_test::TempDir::new("front-repair");
    let path = folder.0.join("front.ron");
    let items = r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        Exposed(name: "Cutoff", module: 4, param: "factor"),
        Exposed(name: "Gone", module: 9, param: "factor"),"#;
    let text = patch(90_000.0, items);
    std::fs::write(&path, &text).expect("written");
    let mut app = app_of(&patch(1000.0, ""));
    assert!(app.replace(crate::Source::File(&path)));
    let status = app.alerts.status().to_string();
    for note in [
        "\"Gone\" stands for nothing in the patch, so it was left out",
        "another \"Cutoff\" is now \"Cutoff 2\"",
        "Cutoff was 90000 Hz, above its range, set to 20000 Hz.",
    ] {
        assert!(status.contains(note), "{status}");
    }
    assert_eq!(value(&app, 2, "cutoff"), 20_000.0);
    assert_eq!(names(&app), ["Cutoff", "Cutoff 2"]);
    assert!(app.unsaved(), "the patch is not what the file holds");
    assert_eq!(
        std::fs::read_to_string(&path).expect("read"),
        text,
        "the file is as it was"
    );

    assert!(app.write_to(path.clone()));
    assert!(app.replace(crate::Source::File(&path)));
    assert!(!app.unsaved(), "{}", app.alerts.status());
    assert_eq!(value(&app, 2, "cutoff"), 20_000.0);
}

/// Expose on a front panel with no room left is refused and says why, and
/// nothing changes.
#[test]
fn expose_on_a_full_front_panel_is_refused() {
    let full = r#"Exposed(name: "Wave", module: 6, output: "out")],
    panel: Some(Panel(size: (64, 64), widgets: [
        Widget(kind: Scope, at: (0, 0), bind: "Wave", size: Some((64, 64))),
    ])),
    midi: ["#;
    let scope = r#"modules: [
        PatchModule(id: 6, kind: "core.display.scope@1", position: Some((0.0, 800.0))),"#;
    let mut app = app_of(&patch(1000.0, full).replace("modules: [", scope));
    let panel = |app: &App| app.session.hierarchy.panel_of(FRONT_PANEL).cloned().expect("a panel");
    let before = panel(&app);
    assert_eq!(before.size, (64, 64));
    let cutoff = param!(filter::SVF, "cutoff").index();
    app.expose(2, cutoff);
    assert_eq!(app.alerts.status(), "Cannot expose: The panel is full");
    assert_eq!(names(&app), ["Wave"]);
    assert_eq!(panel(&app), before);
    assert!(app.ui_snapshot().undo.is_none(), "no undo step");
}

/// Of two items that had one name, Unexpose on the second takes off the
/// second.
#[test]
fn unexpose_takes_off_the_item_it_stands_beside() {
    let items = r#"Exposed(name: "Cutoff", module: 2, param: "cutoff"),
        Exposed(name: "Cutoff", module: 4, param: "factor"),"#;
    let mut ui = Ui::with_app(app_of(&patch(1000.0, items)));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let _ = ui.redraw();
    press(&mut ui, &ids::expose(&ids::row(4, ids::Kind::Param, "factor"), false));
    assert_eq!(names(ui.app()), ["Cutoff"]);
    let target = ui.app().session.hierarchy.exposed_target(FRONT_PANEL, ItemIndex(0));
    assert_eq!(target.expect("a target").module, ModuleId(2));
}

/// A select that becomes a layer loses its Member control on the front
/// panel. Undo brings both back, and redo takes the control off again.
#[test]
fn undo_brings_a_member_control_back() {
    let mut app = app_of(
        r#"Patch(version: 1, metadata: Metadata(name: "Front"), subpatches: {
            "one": SubPatch(metadata: Metadata(name: "One"),
                modules: [PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128})]),
            "pick": SubPatch(metadata: Metadata(name: "Pick"), mode: Select, members: [1],
                modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("one"))]),
        },
        modules: [PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("pick"))],
        exposed: [Exposed(name: "Pick", module: 7, param: "member")])"#,
    );
    let mode = kudelma_patch::Mode::Layer;
    let _ = app.send(Message::Mode(crate::modes::Message::SetMode { tile: 7, mode }));
    assert!(names(&app).is_empty());
    let _ = app.send(Message::Undo);
    assert_eq!(names(&app), ["Pick"]);
    let _ = app.send(Message::Redo);
    assert!(names(&app).is_empty());
}

/// Undo of a collapse that holds an unknown module leaves its front panel
/// item as the file had it, and so does redo and undo again.
#[test]
fn undo_of_a_collapse_keeps_an_unknown_modules_item() {
    let mut app = app_of(
        r#"Patch(version: 1, metadata: Metadata(name: "Front"), modules: [
            PatchModule(id: 3, kind: "future.shimmer@1", position: Some((0.0, 0.0))),
            PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}, position: Some((300.0, 0.0))),
        ], exposed: [Exposed(name: "Drive", module: 3, param: "drive")])"#,
    );
    let behind = |app: &App| {
        let target = app.session.hierarchy.exposed_target(FRONT_PANEL, ItemIndex(0));
        let target = target.expect("a target");
        (target.module, target.param)
    };
    let before = behind(&app);
    let _ = app.send(Message::Canvas(CanvasEvent::Select(vec![3, 4])));
    let _ = app.send(Message::MakeSubPatch(3));
    assert_eq!(names(&app), ["Drive"]);
    for _ in 0..2 {
        let _ = app.send(Message::Undo);
        assert_eq!((names(&app), behind(&app)), (vec!["Drive".to_string()], before.clone()));
        let _ = app.send(Message::Redo);
        assert_eq!(names(&app), ["Drive"]);
    }
}
