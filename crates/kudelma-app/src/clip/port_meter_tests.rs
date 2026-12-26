//! The meter in Audio Out's and Audio In's port row, in the app
//! (module-faces.md, The meter in a port row).

use super::*;
use crate::Message;
use crate::monitor::Update;
use crate::ui_test::Ui;
use kudelma_canvas::{CanvasEvent, WidgetViewKind};
use kudelma_core::{ModuleId, ProbeTarget, input};
use kudelma_modules::io;
use kudelma_ui_core::Point;

/// The Audio Out of `sine.ron`.
const OUT: u32 = 6;

/// The `sine.ron` patch with its Audio Out on screen.
fn open() -> Ui {
    let mut ui = Ui::open("sine.ron");
    ui.centre_on(OUT);
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![OUT])));
    ui
}

/// The probe on what Audio Out plays, while its meter is on screen.
fn probe(ui: &Ui) -> Option<ProbeId> {
    let live = &ui.app().session.engine.live;
    live.meter_probe(ProbeTarget::Played(ModuleId(OUT)))
}

/// Sends a peak for Audio Out's meter, as the telemetry thread does.
fn send_peak(ui: &mut Ui, peak: f32, bad: bool) {
    let (probe, after) = ui.app().peak_resets()[&(OUT, 0)];
    let news = PeakNews {
        peak,
        bad,
        probe: Some(probe),
        after,
    };
    let _ = ui.app_mut().send(Message::Telemetry(Update {
        peaks: vec![((OUT, 0), news)],
        ..Update::default()
    }));
    ui.redraw();
}

/// What the meter says, and whether its light is on.
fn said(ui: &Ui) -> (String, bool) {
    let value = ui.app().session.values.get(OUT, 0).unwrap();
    (value.text.clone(), value.clip)
}

/// What a screen reader says after the meter's name, once live words may
/// change again: they reach it at most every 250 ms.
fn heard(ui: &mut Ui) -> String {
    ui.wait(std::time::Duration::from_millis(300));
    ui.redraw();
    let tree = ui.a11y_tree();
    let meter = tree.node("Level before output safety");
    meter.description().unwrap_or_default().to_string()
}

/// A window point in the clip light, and one in the bars.
fn targets(ui: &mut Ui) -> (Point, Point) {
    let tile = ui.app().session.scene.module(OUT).unwrap();
    let rect = tile.widget_bounds(0).unwrap();
    let view = ui.canvas();
    (
        view.to_window(Point::new(rect.x + rect.width - 4.0, rect.center_y())),
        view.to_window(Point::new(rect.x + 10.0, rect.center_y())),
    )
}

/// A click: pointer there, press, release.
fn click(ui: &mut Ui, at: Point) {
    ui.move_to(at);
    ui.press();
    ui.release();
}

/// Audio Out's meter reads what the module plays, so its probe stays the
/// same through a cable change and a removed cable, and goes when the meter
/// leaves the screen.
#[test]
fn audio_outs_meter_reads_what_it_plays() {
    let mut ui = open();
    let first = probe(&ui).expect("a probe while on screen");
    let into = ui
        .app()
        .session
        .controller
        .input(ModuleId(OUT), input!(io::AUDIO_OUT, "in"))
        .unwrap();
    ui.app_mut().session.controller.disconnect(into).unwrap();
    ui.app_mut().commit();
    assert_eq!(probe(&ui), Some(first), "with no cable");
    let _ = ui
        .app_mut()
        .send(Message::Canvas(CanvasEvent::VisibleDisplays(Vec::new())));
    assert_eq!(probe(&ui), None, "off the screen");
}

/// The words are the peak alone, then that it reached 0 dB, and never that
/// the sound clipped. A sample that is no number lights the light and leaves
/// the peak as it was.
#[test]
fn the_meter_says_its_peak_and_what_it_reached() {
    let mut ui = open();
    assert_eq!(said(&ui), (String::new(), false), "before any signal");
    assert_eq!(heard(&mut ui), "No peak yet.");
    send_peak(&mut ui, 0.5, false);
    assert_eq!(said(&ui), ("Peak \u{2212}6.0 dB.".to_string(), false));
    send_peak(&mut ui, 0.5, true);
    assert_eq!(said(&ui), ("Peak \u{2212}6.0 dB. Reached 0 dB.".to_string(), true));
    let view = &ui.app().session.scene.module(OUT).unwrap().panel.widgets[0];
    assert_eq!(view.hover_title(), "Level before output safety");
    assert_eq!(heard(&mut ui), "Peak \u{2212}6.0 dB. Reached 0 dB.");
}

/// The light turns on at a peak of 1.0 and stays on. A click on it clears
/// it and keeps the peak, a click on the bars clears nothing, and a
/// double-click resets both.
#[test]
fn the_light_stays_until_it_is_reset() {
    let mut ui = open();
    send_peak(&mut ui, 0.999, false);
    assert!(!said(&ui).1, "under 0 dB");
    send_peak(&mut ui, 1.0, false);
    assert!(said(&ui).1, "at 0 dB");
    let (light, bars) = targets(&mut ui);
    click(&mut ui, bars);
    assert!(said(&ui).1, "a click on the bars");
    ui.wait(std::time::Duration::from_secs(1));
    click(&mut ui, light);
    ui.redraw();
    assert_eq!(said(&ui), ("Peak 0.0 dB.".to_string(), false));
    send_peak(&mut ui, 1.0, false);
    ui.wait(std::time::Duration::from_secs(1));
    click(&mut ui, bars);
    click(&mut ui, bars);
    ui.redraw();
    assert_eq!(said(&ui), (String::new(), false), "a double-click");
}

/// Reset clip in the inspector is the keyboard's way to reset it.
#[test]
fn the_inspector_resets_the_port_rows_meter() {
    let mut ui = open();
    send_peak(&mut ui, 2.0, false);
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::Select(vec![OUT])));
    ui.redraw();
    let reset = ui.text("Reset clip").expect("the button").center();
    click(&mut ui, reset);
    assert_eq!(said(&ui), (String::new(), false));
}

/// Audio In's meter is on its own output, after Gain and Mute, in the left
/// half of the row.
#[test]
fn audio_ins_meter_is_on_its_output() {
    let mut ui = Ui::open("sine.ron");
    let module = ui.app_mut().session.controller.add_module(&io::AUDIO_IN).unwrap().0;
    ui.app_mut().session.positions.insert(module, (0.0, 1200.0));
    ui.app_mut().commit();
    ui.centre_on(module);
    let view = ui.app().session.scene.module(module).unwrap();
    let meter = view
        .panel
        .widgets
        .iter()
        .find(|w| matches!(w.kind, WidgetViewKind::PortMeter { .. }))
        .expect("a meter");
    assert_eq!(meter.kind, WidgetViewKind::PortMeter { output: true, port: 0 });
    assert_eq!(meter.hover_title(), "Level after Gain and Mute");
}
