use crate::Message;
use crate::ui_test::Ui;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{ModuleId, output};
use kudelma_modules::display;

/// A patch with one XY module, with its display on screen.
fn with_xy() -> (Ui, u32) {
    let mut ui = Ui::open("sine.ron");
    let xy = ui.app_mut().session.controller.add_module(&display::XY).unwrap().0;
    // Beside the Amplifier, inside the window, where a press reaches it.
    ui.app_mut().session.positions.insert(xy, (960.0, 240.0));
    ui.app_mut().commit();
    ui.redraw();
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![xy])));
    (ui, xy)
}

/// The two outputs of an XY module.
fn outputs(ui: &Ui, xy: u32) -> (kudelma_core::OutputRef, kudelma_core::OutputRef) {
    let c = &ui.app().session.controller;
    (
        c.output(ModuleId(xy), output!(display::XY, "x")).unwrap(),
        c.output(ModuleId(xy), output!(display::XY, "y")).unwrap(),
    )
}

/// On screen it has one paired probe, and off screen none, so a scope nobody
/// sees costs no engine work.
#[test]
fn a_pair_follows_the_screen() {
    let (mut ui, xy) = with_xy();
    let (x, y) = outputs(&ui, xy);
    let probe = ui
        .app()
        .session
        .engine
        .live
        .pair_probe(x, y)
        .expect("a probe while on screen");
    assert!(ui.app().session.engine.monitor.watched().xy.contains_key(&probe));
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    assert_eq!(ui.app().session.engine.live.pair_probe(x, y), None);
    assert!(!ui.app().session.controller.has_probe_pair(probe));
    assert!(ui.app().session.engine.monitor.watched().xy.is_empty());
}

/// The widget is in the UI snapshot, with its value as text and a place, and a
/// control-channel name finds it (panel-widgets.md, Acceptance criteria).
#[test]
fn the_snapshot_reports_it() {
    let (mut ui, xy) = with_xy();
    ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == xy).unwrap();
    let widget = tile.widgets.iter().find(|w| w.kind == "xy_scope").expect("the widget");
    assert_eq!(widget.text, "XY scope of X and Y");
    assert!(widget.bounds.is_some());
    let part = crate::targets::find(
        ui.app().session.controller.graph(),
        &ui.app().session.hierarchy,
        xy,
        "display:x",
    );
    assert_eq!(part, Ok(crate::targets::Part::Display(xy, 0)));
}

/// A press on it selects the module and changes nothing, because it is a
/// display: it is not a control and takes no focus.
#[test]
fn it_is_a_display() {
    let (mut ui, xy) = with_xy();
    let module = ui.app().session.scene.module(xy).unwrap();
    assert!(!module.panel.widgets[0].is_control());
    let rect = module.widget_bounds(0).unwrap();
    let at = ui.canvas().to_window(rect.center());
    ui.move_to(at);
    ui.press();
    ui.release();
    assert_eq!(ui.app().session.selection, [xy].into());
}

/// An invalid pair window reaches both the snapshot and the XY image description.
#[test]
fn an_invalid_xy_window_is_visible_and_described() {
    let (mut ui, xy) = with_xy();
    let (x, y) = outputs(&ui, xy);
    let probe = ui.app().session.engine.live.pair_probe(x, y).unwrap();
    let mut chunk = kudelma_core::PairChunk {
        probe,
        frame: 0,
        kind: kudelma_core::PairKind::Ports,
        len: 1,
        values: [0.0; kudelma_core::PAIR_CHUNK * 2],
    };
    let watch = ui.app().session.engine.monitor.watched();
    let mut watcher = crate::monitor::Watcher::default();
    for invalid in [true, false] {
        chunk.values[0] = if invalid { f32::NAN } else { 0.5 };
        let xy_news = watcher.take_pairs(&watch, [chunk], 48_000.0);
        let update = crate::monitor::Update {
            xy: xy_news,
            ..Default::default()
        };
        watcher.sent(&update);
        ui.send(Message::Telemetry(update));
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|tile| tile.id == xy).unwrap();
        assert_eq!(tile.widgets[0].trace.unwrap().invalid, invalid);
        let ids = ui.app().a11y_widget_ids(&snapshot);
        // A trace is a live value: the tree has it within a quarter second.
        let _ = ui.a11y_tree();
        let _ = ui.wake_after(kudelma_ui::LIVE_INTERVAL);
        let tree = ui.a11y_tree();
        assert_eq!(
            tree.node_by_id(ids.get(xy, 0).unwrap())
                .description()
                .is_some_and(|words| words.ends_with("Not a number")),
            invalid
        );
        chunk.frame += 1;
    }
}

/// Its trace reaches the tile from the telemetry thread's update, for the
/// widget that shows its pair.
#[test]
fn a_trace_reaches_the_widget() {
    let (mut ui, xy) = with_xy();
    let (x, y) = outputs(&ui, xy);
    let probe = ui.app().session.engine.live.pair_probe(x, y).unwrap();
    let trace = kudelma_canvas::Trace {
        points: vec![[0.25, 0.5]],
        ..kudelma_canvas::Trace::default()
    };
    let _ = ui.app_mut().send(Message::Telemetry(crate::monitor::Update {
        xy: vec![(probe, trace.clone())],
        ..crate::monitor::Update::default()
    }));
    assert_eq!(ui.app().session.traces.get(xy, 0), Some(&trace));
}
