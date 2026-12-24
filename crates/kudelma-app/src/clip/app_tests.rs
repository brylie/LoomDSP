use super::*;
use crate::Message;
use crate::monitor::Update;
use crate::ui_test::Ui;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{MeterReading, ModuleId, output};
use kudelma_modules::{display, dynamics};
use kudelma_ui_core::Point;

/// A patch with one Level Meter, with its display on screen.
fn with_meter() -> (Ui, u32) {
    let mut ui = Ui::open("sine.ron");
    let meter = add_meter(&mut ui);
    (ui, meter)
}

/// Adds a Level Meter to the open patch, in view, with its display on screen.
fn add_meter(ui: &mut Ui) -> u32 {
    let meter = ui.app_mut().session.controller.add_module(&display::METER).unwrap().0;
    // Below the patch, clear of every tile and its ports, and in view.
    ui.app_mut().session.positions.insert(meter, (0.0, 1200.0));
    ui.app_mut().commit();
    ui.centre_on(meter);
    show(ui, meter);
    meter
}

/// Tells the app that only this module's displays are on screen.
fn show(ui: &mut Ui, module: u32) {
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![module])));
}

/// Sends a peak for the meter's widget, as the telemetry thread does.
fn send_peak(ui: &mut Ui, meter: u32, peak: f32) {
    let probe = ui.app().session.engine.live.probe(output(ui, meter));
    assert!(probe.is_some(), "a probe while on screen");
    let news = PeakNews {
        peak,
        bad: false,
        probe,
        after: resets(ui, (meter, 0)),
    };
    let _ = ui.app_mut().send(Message::Telemetry(Update {
        peaks: vec![((meter, 0), news)],
        ..Update::default()
    }));
    ui.redraw();
}

/// A meter's own reset count, as the app tells the telemetry thread.
fn resets(ui: &Ui, meter: MeterWidget) -> u64 {
    ui.app().peak_resets().get(&meter).map_or(0, |&(_, count)| count)
}

/// The Level Meter's output.
fn output(ui: &Ui, meter: u32) -> kudelma_core::OutputRef {
    ui.app()
        .session
        .controller
        .output(ModuleId(meter), output!(display::METER, "out"))
        .unwrap()
}

/// What the meter draws: the light, the readout.
fn drawn(ui: &Ui, meter: u32) -> (bool, String) {
    let value = ui.app().session.values.get(meter, 0).unwrap();
    (value.clip, value.hold.clone())
}

/// A window point in the clip light, and one in the bar.
fn targets(ui: &mut Ui, meter: u32) -> (Point, Point) {
    let rect = ui.app().session.scene.module(meter).unwrap().widget_bounds(0).unwrap();
    let view = ui.canvas();
    (
        view.to_window(Point::new(rect.center_x(), rect.y + 4.0)),
        view.to_window(rect.center()),
    )
}

/// A click: pointer there, press, release.
fn click(ui: &mut Ui, at: Point) {
    ui.move_to(at);
    ui.press();
    ui.release();
}

/// Before any signal the readout says so, and the light is off.
#[test]
fn a_new_meter_shows_no_peak() {
    let (ui, meter) = with_meter();
    assert_eq!(drawn(&ui, meter), (false, "--".to_string()));
}

/// A peak of 1.0 lights the light, and the readout holds the highest peak in
/// dB (panels.md, Acceptance criteria: scope module).
#[test]
fn a_peak_of_one_lights_the_light() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 0.5);
    assert_eq!(drawn(&ui, meter), (false, "−6.0 dB".to_string()));
    send_peak(&mut ui, meter, 1.0);
    assert_eq!(drawn(&ui, meter), (true, "0.0 dB".to_string()));
    send_peak(&mut ui, meter, 2.0);
    send_peak(&mut ui, meter, 0.25);
    assert_eq!(drawn(&ui, meter), (true, "+6.0 dB".to_string()), "the highest stays");
    let text = &ui.app().session.values.get(meter, 0).unwrap().text;
    assert!(text.contains("Would clip at the output"), "{text}");
}

/// The light clears on a click, and the readout stays. A press alone does not
/// clear it.
#[test]
fn a_click_clears_the_light_on_release() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    let (light, _) = targets(&mut ui, meter);
    ui.move_to(light);
    ui.press();
    assert!(drawn(&ui, meter).0, "still lit while pressed");
    ui.release();
    assert_eq!(drawn(&ui, meter), (false, "+6.0 dB".to_string()));
}

/// A drag from the light moves the tile and leaves it lit.
#[test]
fn a_drag_from_the_light_moves_the_tile_and_leaves_it_lit() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    let before = ui.app().session.positions[&meter];
    let (light, _) = targets(&mut ui, meter);
    ui.drag(light, Point::new(light.x + 60.0, light.y + 60.0), 4);
    assert_ne!(ui.app().session.positions[&meter], before, "the tile moved");
    assert!(drawn(&ui, meter).0, "still lit");
}

/// A click on the bar selects the module and clears nothing.
#[test]
fn a_click_on_the_bar_clears_nothing() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    let (_, bar) = targets(&mut ui, meter);
    click(&mut ui, bar);
    assert_eq!(drawn(&ui, meter), (true, "+6.0 dB".to_string()));
    assert_eq!(ui.app().session.selection, [meter].into());
}

/// A double-click on the meter resets the light and the readout.
#[test]
fn a_double_click_resets_both() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    let (_, bar) = targets(&mut ui, meter);
    click(&mut ui, bar);
    click(&mut ui, bar);
    assert_eq!(drawn(&ui, meter), (false, "--".to_string()));
}

/// The state lasts while the meter leaves the screen and comes back, though
/// its probe does not. A pan away ends the probe, and the new one has a new ID.
#[test]
fn the_state_survives_panning_away() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    let first = ui.app().session.engine.live.probe(output(&ui, meter)).unwrap();
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    show(&mut ui, meter);
    let second = ui.app().session.engine.live.probe(output(&ui, meter)).unwrap();
    assert_ne!(first, second, "a new probe");
    ui.redraw();
    assert_eq!(drawn(&ui, meter), (true, "+6.0 dB".to_string()));
    send_peak(&mut ui, meter, 0.25);
    assert_eq!(
        drawn(&ui, meter),
        (true, "+6.0 dB".to_string()),
        "a quieter probe changes nothing"
    );
}

/// A peak sent before the latest reset is dropped, so a reset holds though a
/// message was on its way.
#[test]
fn a_peak_from_before_a_reset_is_dropped() {
    let (mut ui, meter) = with_meter();
    let probe = ui.app().session.engine.live.probe(output(&ui, meter)).unwrap();
    let old = PeakNews {
        peak: 2.0,
        bad: false,
        probe: Some(probe),
        after: resets(&ui, (meter, 0)),
    };
    ui.app_mut().reset_clip((meter, 0), true);
    let _ = ui.app_mut().send(Message::Telemetry(Update {
        peaks: vec![((meter, 0), old)],
        ..Update::default()
    }));
    assert_eq!(drawn(&ui, meter), (false, "--".to_string()));
    assert_eq!(
        ui.app().session.engine.monitor.watched().peak_resets[&(meter, 0)],
        (probe, 1),
        "the thread is told"
    );
}

/// News from a probe the meter no longer has is dropped, though its reset
/// count still matches. The meter leaves the screen and comes back while a
/// clip from its old probe is on its way: the new probe starts with no news,
/// so the light stays dark (`docs/design/panels.md`, Meter widget).
#[test]
fn a_peak_from_an_old_probe_is_dropped() {
    let (mut ui, meter) = with_meter();
    let first = ui.app().session.engine.live.probe(output(&ui, meter)).unwrap();
    let old = PeakNews {
        peak: 2.0,
        bad: false,
        probe: Some(first),
        after: resets(&ui, (meter, 0)),
    };
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    show(&mut ui, meter);
    let second = ui.app().session.engine.live.probe(output(&ui, meter)).unwrap();
    assert_ne!(first, second, "a new probe");
    assert_eq!(resets(&ui, (meter, 0)), old.after, "the count did not change");
    let _ = ui.app_mut().send(Message::Telemetry(Update {
        peaks: vec![((meter, 0), old)],
        ..Update::default()
    }));
    ui.redraw();
    assert_eq!(drawn(&ui, meter), (false, "--".to_string()));
}

/// A meter on a display value has no light and no readout.
#[test]
fn a_meter_on_a_display_value_has_neither() {
    let mut ui = Ui::open("sine.ron");
    let dynamics = ui
        .app_mut()
        .session
        .controller
        .add_module(&dynamics::DYNAMICS)
        .unwrap()
        .0;
    ui.app_mut().commit();
    ui.redraw();
    let module = ui.app().session.scene.module(dynamics).unwrap();
    let index = module
        .panel
        .widgets
        .iter()
        .position(|w| matches!(w.kind, kudelma_canvas::WidgetViewKind::Meter { .. }))
        .unwrap();
    assert!(matches!(
        module.panel.widgets[index].kind,
        kudelma_canvas::WidgetViewKind::Meter { clips: false, .. }
    ));
    assert_eq!(ui.app().session.values.get(dynamics, index).unwrap().hold, "");
}

/// A keyboard user resets it from the inspector.
#[test]
fn the_inspector_resets_it() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    let (_, bar) = targets(&mut ui, meter);
    click(&mut ui, bar);
    ui.redraw();
    let reset = ui.text("Reset clip").expect("the button").center();
    click(&mut ui, reset);
    assert_eq!(drawn(&ui, meter), (false, "--".to_string()));
}

/// A module that has no meter on an output has no such button.
#[test]
fn other_modules_have_no_reset_button() {
    let mut ui = Ui::open("sine.ron");
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::Select(vec![3])));
    ui.redraw();
    assert!(ui.text("Reset clip").is_none());
}

/// A removed module's state goes with it.
#[test]
fn a_removed_module_forgets_its_state() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    ui.app_mut().session.controller.remove_module(ModuleId(meter)).unwrap();
    ui.app_mut().commit();
    show(&mut ui, 3);
    assert_eq!(ui.app().session.clip_holds.get((meter, 0)), Hold::default());
}

/// News for one meter, sent before another meter's reset, still counts, because
/// each meter has its own reset count.
#[test]
fn a_reset_of_one_meter_keeps_a_clip_on_another() {
    let (mut ui, first) = with_meter();
    let second = ui.app_mut().session.controller.add_module(&display::METER).unwrap().0;
    ui.app_mut().session.positions.insert(second, (900.0, 0.0));
    ui.app_mut().commit();
    ui.redraw();
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![first, second])));
    let news = PeakNews {
        peak: 2.0,
        bad: false,
        probe: ui.app().session.engine.live.probe(output(&ui, second)),
        after: resets(&ui, (second, 0)),
    };
    ui.app_mut().reset_clip((first, 0), false);
    let _ = ui.app_mut().send(Message::Telemetry(Update {
        peaks: vec![((second, 0), news)],
        ..Update::default()
    }));
    ui.redraw();
    assert_eq!(drawn(&ui, second), (true, "+6.0 dB".to_string()));
}

/// Far out the canvas shows icons view, where neither the light nor the
/// readout is drawn, so a click or a double-click on the meter's icon only
/// selects the module. The light may be the only record of a clip, because
/// no probe runs out there (zoom-to-icons.md).
#[test]
fn far_zoom_clicks_clear_nothing() {
    let (mut ui, meter) = with_meter();
    send_peak(&mut ui, meter, 2.0);
    let (light, _) = targets(&mut ui, meter);
    ui.move_to(light);
    for _ in 0..40 {
        ui.step(
            &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Scrolled(
                kudelma_ui_core::ScrollDelta::Lines { x: 0.0, y: -1.0 },
            ))],
        );
    }
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "far out: icons view");
    let map = ui.app().session.icons.map.clone().expect("the map");
    let view = ui.canvas();
    let icon = map.icon(meter).expect("the meter's icon");
    let at = view.icon_to_window(icon.square).expect("icons view's camera").center();
    click(&mut ui, at);
    assert_eq!(ui.app().session.selection, [meter].into());
    assert_eq!(drawn(&ui, meter), (true, "+6.0 dB".to_string()), "a click");
    let _ = ui.wake_after(std::time::Duration::from_secs(1));
    click(&mut ui, at);
    click(&mut ui, at);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert_eq!(drawn(&ui, meter), (true, "+6.0 dB".to_string()), "a double-click");
}

/// A module with two meters on one output, which only the panel editor can
/// make for now.
static TWO_METERS: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
    id: "test.two-meters",
    version: 1,
    name: "Two Meters",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Two meters on one output.",
    inputs: &[],
    outputs: &[kudelma_core::PortSpec {
        name: "out",
        label: "Out",
        signal: kudelma_core::SignalType::Audio,
        description: "Silence.",
        default: kudelma_core::PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: kudelma_core::Channels::PerChannel,
    }],
    params: &[],
    role: kudelma_core::ModuleRole::Dsp(|_| Box::new(Silent)),
    panel: kudelma_core::Panel::new(
        6,
        6,
        &[
            kudelma_core::Widget::meter(0, 0, "out"),
            kudelma_core::Widget::meter(3, 0, "out"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Makes nothing: only its meters matter here.
struct Silent;
impl kudelma_core::Module for Silent {
    fn process(&mut self, _: &kudelma_core::ProcessContext<'_>, _: &mut kudelma_core::PortIo<'_>) {}
}

/// Two meters on one output keep their own clip lights. A clip reaches both
/// through the telemetry thread's `Peaks`; the player resets the left one
/// while that news is on its way. The left stays dark, and the right still
/// lights, with its readout raised. The inspector's Reset clip then resets
/// both (`docs/design/panels.md`, Meter widget, Two meters on one output).
#[test]
fn two_meters_on_one_output_keep_their_own_clips() {
    let mut registry = kudelma_core::Registry::new();
    registry.register(&TWO_METERS).unwrap();
    let mut parts = kudelma_core::create_engine(std::sync::Arc::new(registry), kudelma_core::EngineConfig::default());
    let module = parts.controller.add_module(&TWO_METERS).unwrap().0;
    parts.controller.commit().unwrap();
    let mut app = crate::tests::app_with_text("Patch(version: 1, modules: [])");
    app.session.controller = parts.controller;
    app.session.positions.insert(module, (0.0, 0.0));
    app.commit();
    let mut ui = Ui::with_app(app);
    ui.redraw();
    show(&mut ui, module);
    let (left, right) = ((module, 0), (module, 1));
    let watch = ui.app().session.engine.monitor.watched();
    assert_eq!(watch.peak_resets.len(), 2, "both meters are watched");
    assert_eq!(watch.peak_resets[&left].0, watch.peak_resets[&right].0, "one probe");
    let probe = watch.peak_resets[&left].0;

    // The telemetry thread sees a clip and builds its news for both meters.
    let mut peaks = Peaks::default();
    let clip = MeterReading {
        probe,
        frame: 0,
        frames: 128,
        peak: 2.0,
        rms: 0.5,
        right: None,
        last: 0.0,
    };
    peaks.note(&watch.peak_resets, &[clip]);
    let on_its_way = peaks.news();
    assert_eq!(on_its_way.len(), 2);

    // The player resets the left meter before the news arrives.
    ui.app_mut().reset_clip(left, true);
    let _ = ui.app_mut().send(Message::Telemetry(Update {
        peaks: on_its_way,
        ..Update::default()
    }));
    ui.redraw();
    let holds = &ui.app().session.clip_holds;
    assert_eq!(holds.get(left), Hold::default(), "the reset one stays dark");
    assert!(holds.get(right).lit, "the other still lights");
    assert_eq!(holds.get(right).text(), "+6.0 dB", "and its readout rises");

    let ids = ui.app().a11y_widget_ids(&ui.app().ui_snapshot());
    let tree = ui.a11y_tree();
    for (widget, clipped) in [(0, false), (1, true)] {
        let meter = tree.node_by_id(ids.get(module, widget).unwrap());
        assert_eq!(meter.description().unwrap_or_default().contains("clipped"), clipped);
    }

    // The thread hears of the reset, and clears only the left meter's news.
    let watch = ui.app().session.engine.monitor.watched();
    assert_eq!(watch.peak_resets[&left], (probe, 1));
    assert_eq!(watch.peak_resets[&right], (probe, 0));
    peaks.note(&watch.peak_resets, &[]);
    assert!(peaks.news().iter().all(|(meter, _)| *meter == right));

    let _ = ui.app_mut().send(Message::ResetClip(module));
    let holds = &ui.app().session.clip_holds;
    assert_eq!(holds.get(left), Hold::default());
    assert_eq!(holds.get(right), Hold::default(), "Reset clip resets both");
}

/// A lit clip light and its readout survive a change of audio device, which
/// builds a new engine (panels.md, Clip light and peak hold, How long it
/// lasts; #641).
#[test]
fn a_clip_survives_a_device_change() {
    use crate::devices::fake::{self, Fake, Shared};
    use crate::settings::{Change, Message as Prefs};
    let fake = std::rc::Rc::new(Fake::new(&[fake::device("Fake A"), fake::device("Fake B")], &[]));
    let args = crate::Args {
        no_audio: false,
        no_recovery: true,
        ..crate::tests::app_args()
    };
    let mut ui = Ui::with_app(crate::App::boot_with(args, std::rc::Rc::new(Shared(fake))));
    let meter = add_meter(&mut ui);
    send_peak(&mut ui, meter, 1.5);
    let lit = drawn(&ui, meter);
    assert!(lit.0, "the light is on before the change");
    let generation = ui.app().generation;
    ui.app_mut().preferences(Prefs::Open);
    ui.app_mut()
        .preferences(Prefs::Audio(Change::Device(crate::preferences::DeviceChoice::Named(
            "Fake B".into(),
        ))));
    assert_ne!(ui.app().generation, generation, "a new engine");
    show(&mut ui, meter);
    ui.redraw();
    assert_eq!(drawn(&ui, meter), lit, "the light and the readout stay");
}

/// New and Open clear every clip light and readout: the lit meter's hold is
/// gone, and a meter added to the new patch starts dark (panels.md, Clip
/// light and peak hold, How long it lasts; #641).
#[test]
fn new_and_open_clear_the_clip() {
    let path = crate::ui_test::example_path("sine.ron");
    for (what, source) in [("New", crate::Source::Empty), ("Open", crate::Source::File(&path))] {
        let (mut ui, meter) = with_meter();
        send_peak(&mut ui, meter, 1.5);
        assert!(drawn(&ui, meter).0, "{what}: lit first");
        assert!(ui.app_mut().replace(source), "{what}: replaced");
        assert_eq!(
            ui.app().session.clip_holds.get((meter, 0)),
            Hold::default(),
            "{what}: the old hold is gone"
        );
        let again = add_meter(&mut ui);
        ui.redraw();
        assert_eq!(
            drawn(&ui, again),
            (false, "--".to_string()),
            "{what}: a new meter starts dark"
        );
    }
}
