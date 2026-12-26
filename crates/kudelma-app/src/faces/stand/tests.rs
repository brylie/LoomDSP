//! Tests for the Filter Bank's Spacing handle, which stands on a band and
//! sets the distance to it (module-faces.md, A handle on a distance).

use super::super::tests::TEMPO;
use super::*;
use crate::{App, Message};
use kudelma_canvas::{CanvasEvent, ControlPart, FaceLayout};
use kudelma_core::param;
use kudelma_modules::filter::bank::BANK;

/// An app with one Filter Bank at `params`.
fn bank_at(params: &[(kudelma_core::ParamKey, f32)]) -> (App, ModuleId) {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let bank = c.add_module(&BANK).unwrap();
    for &(param, value) in params {
        c.set(bank, param, value).unwrap();
    }
    app.commit();
    (app, bank)
}

/// The bank's face as it is drawn now.
fn shown(app: &App, bank: ModuleId) -> FaceValue {
    app.session.values.get(bank.0, 0).unwrap().face.clone().unwrap()
}

/// The two handles never cover each other, at any Frequency, Spacing, number
/// of bands, and Resonance: Spacing's is lifted where they would.
#[test]
fn the_two_handles_never_cover_each_other() {
    let (app, bank) = bank_at(&[]);
    let mut node = app.session.controller.graph().node(bank).unwrap().clone();
    let d = node.descriptor;
    let face = d.panel.widgets[0].face_spec().unwrap();
    let (width, height) = d.widget_size(&d.panel.widgets[0]);
    let grid = kudelma_style::DARK.canvas.tile.grid;
    let rect = kudelma_ui_core::Rect::new(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui_core::Size::new(f32::from(width) * grid, f32::from(height) * grid),
    );
    let index = |name: &str| d.param_index(name).unwrap();
    let (mut lifted, mut flat) = (0, 0);
    for hz in [20.0, 110.0, 1_000.0, 5_000.0] {
        for step in 0..40 {
            for bands in [2.0, 3.0, 8.0, 16.0] {
                for resonance in [0.0, 0.3, 1.0] {
                    node.params[index("frequency")] = hz;
                    node.params[index("spacing")] = 0.05 + step as f32 * 0.05;
                    node.params[index("bands")] = bands;
                    node.params[index("resonance")] = resonance;
                    let value = value(d, face, &node, 48_000.0, TEMPO, &|_| true);
                    let layout = FaceLayout::new(rect, &view(d, face, width, height, &node.params));
                    let [frequency, spacing] = value.handles[..] else {
                        panic!("two handles");
                    };
                    assert!(!frequency.lifted.is_some(), "Frequency stays on its point");
                    if !spacing.shown {
                        continue;
                    }
                    lifted += usize::from(spacing.lifted.is_some());
                    flat += usize::from(!spacing.lifted.is_some());
                    let (a, b) = (layout.handle_centre(frequency), layout.handle_centre(spacing));
                    let apart = (a.x - b.x).hypot(a.y - b.y);
                    let size = kudelma_style::DARK.faces.handle.size;
                    assert!(
                        apart >= size,
                        "{apart} px apart at {hz} Hz, step {step}, {bands} bands, {resonance}"
                    );
                }
            }
        }
    }
    assert!(lifted > 0 && flat > 0, "both states: {lifted}, {flat}");
}

/// A drag keeps the Spacing handle on the band it was pressed on, though
/// fewer bands stay in sight as they spread, and lets go at its end.
#[test]
fn a_drag_keeps_the_handle_on_its_band() {
    let set = [
        (param!(BANK, "frequency"), 1_000.0),
        (param!(BANK, "spacing"), 0.1),
        (param!(BANK, "bands"), 8.0),
    ];
    let (mut app, bank) = bank_at(&set);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![bank.0])));
    let knob = (BANK.panel.widgets.iter()).position(|w| w.bind() == "spacing").unwrap();
    let spread = |app: &mut App, position| {
        let _ = app.send(Message::Canvas(CanvasEvent::SetControl {
            module: bank.0,
            widget: knob,
            part: ControlPart::Main,
            position,
        }));
    };
    let place = |app: &App| shown(app, bank).handles[1].x;
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    let mut last = place(&app);
    for position in [0.4, 0.5, 0.7, 1.0] {
        spread(&mut app, position);
        let now = place(&app);
        assert!(now >= last, "it never jumps back: {last}, then {now}");
        last = now;
    }
    assert_eq!(last, 1.0, "its band is past the axis, so it waits at the end");
    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    // At 2 octaves the highest band in sight is the third, at 16 kHz.
    assert!((place(&app) - axis_position(16_000.0)).abs() < 1e-3);
}

/// The Spacing handle keeps the lift it had when a drag began, so it stays
/// under the pointer, and takes the lift its place needs on release. A drag
/// of another control holds it too.
#[test]
fn a_drag_keeps_the_handles_lift() {
    let knob = |name: &str| (BANK.panel.widgets.iter()).position(|w| w.bind() == name).unwrap();
    let send = |(app, bank): (&mut App, ModuleId), name: &str, position| {
        let _ = app.send(Message::Canvas(CanvasEvent::SetControl {
            module: bank.0,
            widget: knob(name),
            part: ControlPart::Main,
            position,
        }));
    };
    for (from, to) in [(0.0, 1.0), (1.0, 0.0)] {
        let (mut app, bank) = bank_at(&[(param!(BANK, "bands"), 2.0)]);
        let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![bank.0])));
        send((&mut app, bank), "spacing", from);
        let lifted = |app: &App| shown(app, bank).handles[1].lifted.is_some();
        let before = lifted(&app);
        assert_eq!(before, from == 0.0, "lifted where the bands are close");
        let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
        for position in [0.5, to] {
            send((&mut app, bank), "spacing", position);
            assert_eq!(lifted(&app), before, "it stays as it was at {position}");
        }
        let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
        assert_eq!(lifted(&app), !before, "it takes its lift on release");
    }
    // Fewer bands bring the highest close to the lowest.
    let set = [(param!(BANK, "bands"), 16.0), (param!(BANK, "spacing"), 0.05)];
    let (mut app, bank) = bank_at(&set);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![bank.0])));
    assert!(!shown(&app, bank).handles[1].lifted.is_some());
    let _ = app.send(Message::Canvas(CanvasEvent::GestureStart));
    send((&mut app, bank), "bands", 0.2);
    assert!(!shown(&app, bank).handles[1].lifted.is_some(), "held for the drag");
    let _ = app.send(Message::Canvas(CanvasEvent::GestureEnd));
    assert!(shown(&app, bank).handles[1].lifted.is_some(), "it lifts on release");
}

/// With one band the handle has nowhere to stand: it is hidden, and a screen
/// reader has no slider for it, while the knob stays.
#[test]
fn one_band_has_no_spacing_handle() {
    let sliders = |bands: f32| {
        let (app, bank) = bank_at(&[(param!(BANK, "bands"), bands)]);
        let targets = app.ui_snapshot();
        let tile = targets.tiles.iter().find(|tile| tile.id == bank.0).unwrap();
        let shows = tile.widgets[0].handles.iter().filter(|target| target.width > 0.0);
        shows.count()
    };
    assert_eq!(sliders(8.0), 2);
    assert_eq!(sliders(1.0), 1);
}
