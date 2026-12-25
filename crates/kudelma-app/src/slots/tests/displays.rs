//! A slot's tile shows its part's displays live, and keeps doing so when the
//! part changes (sub-patches.md, Slots; panels.md, Exposed controls in a
//! sub-patch).

use super::*;
use crate::CanvasEvent;
use crate::clip::PeakNews;
use crate::inspector::ids;
use crate::monitor::Update;
use crate::ui_test::Ui;
use kudelma_core::ModuleId;
use kudelma_modules::filter;

/// [`COMB_SLOT`] with a light, a meter, a scope, and a clock's trigger light
/// on the comb's surface.
fn lit_comb() -> String {
    COMB_SLOT
        .replace(
            r#"                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),"#,
            r#"                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 5, kind: "core.math.constant@1", params: {"value": 0.75}),
                PatchModule(id: 6, kind: "core.mod.envelope@1"),
                PatchModule(id: 7, kind: "core.display.meter@1"),
                PatchModule(id: 8, kind: "core.osc.oscillator@1"),
                PatchModule(id: 9, kind: "core.display.scope@1"),
                PatchModule(id: 10, kind: "core.clock.clock@2"),
            ],
            cables: [
                PatchCable(from: (5, "out"), to: (6, "gate")),
                PatchCable(from: (5, "out"), to: (7, "in")),
                PatchCable(from: (8, "out"), to: (9, "in")),
                PatchCable(from: (1, "out"), to: (2, "in")),"#,
        )
        .replace(
            r#"exposed: [Exposed(name: "cutoff", module: 3, param: "cutoff")],"#,
            r#"exposed: [
                Exposed(name: "cutoff", module: 3, param: "cutoff"),
                Exposed(name: "Level", module: 6, display: "level"),
                Exposed(name: "Meter", module: 7, output: "out"),
                Exposed(name: "Wave", module: 9, output: "out"),
                Exposed(name: "Fired", module: 10, display: "fired"),
            ],"#,
        )
}

/// The app on [`lit_comb`], the slot's tile, and its part.
fn comb_app() -> (App, u32, u32) {
    let app = app_with(&lit_comb());
    let slot = inside(&app, 9);
    let part = part_of(&app, slot);
    (app, slot, part)
}

/// The flat id of `slot`'s part now.
fn part_of(app: &App, slot: u32) -> u32 {
    app.session.hierarchy.part_of_slot(ModuleId(slot)).expect("a part").0
}

/// The tiles that own the lights the watcher reads.
fn watched(app: &App) -> Vec<u32> {
    let on = app.watched_lights().into_iter().flat_map(|on| on.lights);
    let mut owners: Vec<u32> = on.map(|entry| entry.light.0).collect();
    owners.dedup();
    owners
}

/// Where the widget `name` is on the part `part`'s surface.
fn widget(app: &App, part: u32, name: &str) -> usize {
    let hierarchy = &app.session.hierarchy;
    let item = hierarchy.exposed_index(ModuleId(part), name).expect("exposed");
    crate::surface::widget_of(hierarchy, ModuleId(part), item)
        .expect("a widget")
        .0
}

/// Swaps the slot to the Multimode Filter, and plays past the fade.
fn to_svf(app: &mut App, slot: u32) {
    let to = SwapTarget::Module(filter::SVF.kind());
    let _ = app.send(Message::SwapSlot { slot, to });
    app.process(600);
    let _ = app.send(Message::Tick);
}

/// Swaps the slot back to the comb it holds, and plays past the fade.
fn to_held_comb(app: &mut App, slot: u32) {
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    let held = rows.choices.iter().find(|c| matches!(c.to, SwapTarget::Held(_)));
    let to = held.expect("the held comb").to.clone();
    let _ = app.send(Message::SwapSlot { slot, to });
    app.process(600);
}

/// A slot's tile shows its part's displays live: the Envelope's face is
/// watched when the canvas reports the slot's tile, and its dot shows on
/// that tile.
#[test]
fn a_slots_tile_shows_its_parts_light() {
    let mut app = app_of(
        &VOICE
            .replace(
                r#"        PatchModule(id: 4, kind: "core.clock"#,
                r#"        PatchModule(id: 5, kind: "core.math.constant@1", params: {"value": 1.0}),
        PatchModule(id: 6, kind: "core.mod.envelope@1"),
        PatchModule(id: 4, kind: "core.clock"#,
            )
            .replace(
                r#"        PatchCable(from: (2, "out"), to: (3, "in")),"#,
                r#"        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (5, "out"), to: (6, "gate")),"#,
            ),
    );
    let env = app
        .session
        .hierarchy
        .id_at(&ModulePath::root(), 6)
        .expect("the envelope");
    let _ = app.send(Message::MakeSlot {
        module: env.0,
        role: "core.role.envelope".to_string(),
    });
    let slot = app.session.hierarchy.slot_of_part(env);
    let slot = slot.unwrap_or_else(|| panic!("{}", app.alerts.status())).0;
    let _ = app.send(Message::Canvas(crate::CanvasEvent::VisibleDisplays(vec![slot])));
    let watch = app.watched_lights().expect("the part's face reads are on screen");
    app.process(4_800);
    let _ = app.send(Message::Lights(watch.read()));
    // The Envelope shows its level as its face's dot.
    let face = kudelma_modules::env::ENVELOPE
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    let live = app.session.values.contour_live(slot, face).copied().unwrap_or_default();
    assert!(live.any(), "the gate is held, so the slot's face has a dot");
    // The slot's part is watched for each voice, not the slot's tile.
    let watched: Vec<_> = app.session.controller.watched_voices().collect();
    assert_eq!(watched, vec![env], "the part plays every voice it has");
}

/// The canvas reports the slot's tile once. After a swap, a swap to a held
/// part, and the undo of each, the part that plays is the one whose lights,
/// meter, and scope are read.
#[test]
fn a_swap_keeps_the_slots_displays_live() {
    let (mut app, slot, comb) = comb_app();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![slot])));
    assert_eq!(watched(&app), [comb]);
    let meters = app.metered_outputs();
    let scopes = app.session.engine.monitor.watched().scopes.len();
    assert_eq!(scopes, 1);
    to_svf(&mut app, slot);
    assert!(!watched(&app).contains(&comb), "the comb's lights went with it");
    assert!(app.session.engine.monitor.watched().scopes.is_empty());
    to_held_comb(&mut app, slot);
    let back = part_of(&app, slot);
    assert_ne!(back, comb, "the held comb came back as a new part");
    assert_eq!(watched(&app), [back]);
    assert_eq!(app.metered_outputs().len(), meters.len());
    let watch = app.session.engine.monitor.watched();
    assert_eq!(watch.scopes.len(), 1);
    assert!(watch.peak_resets.contains_key(&(back, widget(&app, back, "Meter"))));
    app.undo();
    app.process(600);
    assert!(!watched(&app).contains(&back));
    app.undo();
    app.process(600);
    assert_eq!(part_of(&app, slot), comb);
    assert_eq!(watched(&app), [comb]);
    assert_eq!(app.metered_outputs(), meters);
}

/// A trigger light that a swap puts on the tile, or that its undo brings
/// back, starts dark, as one that a pan brings on screen does.
#[test]
fn a_swap_brings_a_trigger_light_back_dark() {
    let (mut app, slot, comb) = comb_app();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![slot])));
    let light = (comb, widget(&app, comb, "Fired"), 0);
    app.session.lights.insert(light, 1.0);
    to_svf(&mut app, slot);
    app.undo();
    assert_eq!(part_of(&app, slot), comb);
    assert_eq!(app.session.lights.get(&light), Some(&0.0));
}

/// In a window, where the canvas says itself what is on screen: the slot's
/// light is read after a swap and after its undo, with no pan between.
#[test]
fn in_a_window_the_slots_light_follows_a_swap() {
    let (mut app, slot, comb) = comb_app();
    app.show_level(&ModulePath::top(2));
    let mut ui = Ui::with_app(app);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.seen.canvas.displays, [slot], "the canvas reported it");
    assert_eq!(watched(ui.app()), [comb]);
    to_svf(ui.app_mut(), slot);
    let _ = ui.redraw();
    assert!(!watched(ui.app()).contains(&comb));
    to_held_comb(ui.app_mut(), slot);
    let _ = ui.redraw();
    let back = part_of(ui.app(), slot);
    assert_eq!(watched(ui.app()), [back]);
    let watch = ui.app().watched_lights().expect("a light on screen");
    ui.app_mut().process(48_000);
    ui.send(Message::Lights(watch.read()));
    let _ = ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == slot).expect("the slot's tile");
    let light = tile.widgets.iter().find(|w| w.label == "Level").expect("its light");
    assert!(light.position > 0.5, "the gate is held: {}", light.position);
}

/// The clip light of a meter on a slot's tile is the part's: a click on it,
/// a double-click on the meter, and the slot's Reset clip, all sent with the
/// slot's own id, clear it.
#[test]
fn a_clip_light_on_a_slots_tile_is_reset_there() {
    let (mut app, slot, part) = comb_app();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![slot])));
    let index = widget(&app, part, "Meter");
    let lit = |app: &App| app.session.values.get(slot, index).is_some_and(|value| value.clip);
    let resets = [
        Message::Canvas(CanvasEvent::ClearClip {
            module: slot,
            widget: index,
        }),
        Message::Canvas(CanvasEvent::ResetMeter {
            module: slot,
            widget: index,
        }),
        Message::ResetClip(slot),
    ];
    for reset in resets {
        let (probe, after) = app.peak_resets()[&(part, index)];
        let news = PeakNews {
            peak: 2.0,
            bad: false,
            probe: Some(probe),
            after,
        };
        let _ = app.send(Message::Telemetry(Update {
            peaks: vec![((part, index), news)],
            ..Update::default()
        }));
        assert!(lit(&app), "before {reset:?}");
        let said = format!("{reset:?}");
        let _ = app.send(reset);
        assert!(!lit(&app), "after {said}");
    }
}

/// The Reset clip button on a slot's inspector, pressed in a window with the
/// keyboard, clears its part's clip light.
#[test]
fn reset_clip_on_a_slots_inspector_clears_the_light() {
    let (mut app, slot, part) = comb_app();
    app.session.selection = std::collections::BTreeSet::from([slot]);
    app.show_level(&ModulePath::top(2));
    let index = widget(&app, part, "Meter");
    let mut ui = Ui::with_app(app);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![slot])));
    let _ = ui.redraw();
    let (probe, after) = ui.app().peak_resets()[&(part, index)];
    let news = PeakNews {
        peak: 2.0,
        bad: false,
        probe: Some(probe),
        after,
    };
    ui.send(Message::Telemetry(Update {
        peaks: vec![((part, index), news)],
        ..Update::default()
    }));
    let lit = |ui: &Ui| ui.app().session.values.get(slot, index).is_some_and(|value| value.clip);
    assert!(lit(&ui));
    let button = ids::part(&ids::panel(slot), "reset_clip");
    ui.a11y_action(&button, accesskit::Action::Focus);
    assert_eq!(ui.runtime().focused(), Some(&button));
    let _ = ui.tap(kudelma_ui_core::Key::Enter, kudelma_ui_core::Modifiers::NONE);
    assert!(!lit(&ui));
}

/// The slot's inspector has the Reset clip button for its part's meters.
#[test]
fn a_slots_inspector_resets_its_parts_clip() {
    let (mut app, slot, _) = comb_app();
    app.session.selection = std::collections::BTreeSet::from([slot]);
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    assert!(rows.resets_clip);
    to_svf(&mut app, slot);
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    assert!(!rows.resets_clip, "the Multimode Filter has no meter");
}

/// A trace on a slot's tile is kept under the slot, where the canvas draws
/// it, and the next look at what is on screen leaves it there. The scope is
/// asked for at the size the slot's tile draws it.
#[test]
fn a_trace_on_a_slots_tile_is_the_slots() {
    let (mut app, slot, part) = comb_app();
    app.show_level(&ModulePath::top(2));
    let mut ui = Ui::with_app(app);
    let _ = ui.redraw();
    let index = widget(ui.app(), part, "Wave");
    let watch = ui.app().session.engine.monitor.watched();
    let (probe, want) = watch.scopes.iter().next().expect("the scope's probe");
    assert!(want.drawn.is_some(), "its size on the slot's tile is known");
    let probe = *probe;
    ui.send(Message::Telemetry(Update {
        traces: vec![(probe, kudelma_canvas::Trace::default())],
        ..Update::default()
    }));
    let shown = |ui: &Ui| ui.app().session.traces.get(slot, index).is_some();
    assert!(shown(&ui), "it is kept under the slot");
    ui.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![slot])));
    assert!(shown(&ui), "it stays");
}
