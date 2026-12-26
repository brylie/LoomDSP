//! Tests for a response curve that follows the patch's scale
//! (module-faces.md, The curve's points).

use super::super::tests::{TEMPO, face_of, one};
use super::*;
use crate::{App, Message};
use kudelma_core::{Pattern, SlotData, Step, data, input, output, param};
use kudelma_modules::{filter, math, pitch};
use std::sync::Arc;

/// An app with a Filter Bank in Scale from 450 Hz, its tile on screen, and a
/// Scale and Tuning module off screen, which holds C major, then C minor,
/// and takes the one the constant picks. Gives the bank and the constant.
fn bank_in_scale() -> (App, ModuleId, ModuleId) {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let bank = c.add_module(&filter::bank::BANK).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let pick = c.add_module(&math::CONSTANT).unwrap();
    c.set(bank, param!(filter::bank::BANK, "tuning"), 2.0).unwrap();
    c.set(bank, param!(filter::bank::BANK, "frequency"), 450.0).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 2.0).unwrap();
    c.set(scale, param!(pitch::SCALE, "mode"), 1.0).unwrap();
    let on = Step {
        on: true,
        ..Step::DEFAULT
    };
    let scales = (Pattern::empty().with_steps(0, &[0, 2, 4, 5, 7, 9, 11].map(|class| (class, on))))
        .and_then(|pattern| pattern.with_steps(1, &[0, 2, 3, 5, 7, 8, 10].map(|class| (class, on))))
        .unwrap();
    let slot = data!(pitch::SCALE, "scales").index();
    c.set_data_all(vec![(scale, slot, SlotData::Pattern(Arc::new(scales)))])
        .unwrap();
    c.connect_ports(
        pick,
        output!(math::CONSTANT, "out"),
        scale,
        input!(pitch::SCALE, "select"),
    )
    .unwrap();
    app.commit();
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(vec![
        bank.0,
    ])));
    (app, bank, pick)
}

/// Plays a little, and takes the readings the app watches.
fn play(app: &mut App) {
    app.process(4_800);
    let readings = app.watched_lights().expect("the face's reads").read();
    let _ = app.send(Message::Lights(readings));
}

/// The bank's face as it is drawn now.
fn shown(app: &App, bank: ModuleId) -> FaceValue {
    app.session.values.get(bank.0, 0).unwrap().face.clone().unwrap()
}

/// In Scale the ticks stand on the scale in force: from 450 Hz the first is
/// A in C major. A switch to C minor, with the Scale module off screen,
/// moves it to G#; more playing with the same scale draws nothing again.
#[test]
fn the_banks_face_follows_the_scale_in_force() {
    let (mut app, bank, pick) = bank_in_scale();
    play(&mut app);
    let major = shown(&app, bank);
    let first = |face: &FaceValue| axis_hz(face.ticks[0]);
    assert!((first(&major) - 440.0).abs() < 0.5, "A: {} Hz", first(&major));
    let generation = app.session.values.generation();
    play(&mut app);
    assert_eq!(
        app.session.values.generation(),
        generation,
        "the playhead draws nothing"
    );

    (app.session.controller)
        .set(pick, param!(math::CONSTANT, "value"), 0.75)
        .unwrap();
    play(&mut app);
    let minor = shown(&app, bank);
    assert!((first(&minor) - 415.3).abs() < 0.5, "G#: {} Hz", first(&minor));
    assert_ne!(minor.key, major.key);
}

/// A new tuning moves the bands of a bank in Scale.
#[test]
fn a_new_tuning_moves_the_banks_bands() {
    let (mut app, bank, _) = bank_in_scale();
    play(&mut app);
    let twelve = shown(&app, bank);
    let c = &mut app.session.controller;
    let scale = c.graph().scale_module().unwrap();
    c.set(scale, param!(pitch::SCALE, "tuning"), 4.0).unwrap();
    app.commit();
    app.refresh_values();
    assert_ne!(shown(&app, bank).ticks, twelve.ticks);
}

/// A face that does not follow the scale keeps its picture when it changes:
/// its key is the same with any scale.
#[test]
fn another_face_has_no_scale_in_its_key() {
    let (controller, svf) = one(&filter::SVF);
    let node = controller.graph().node(svf).unwrap();
    let key = |scale: &kudelma_core::scale::Scale| {
        let context = ResponseContext {
            scale: kudelma_core::ScaleView {
                tuning: &kudelma_core::scale::Tuning::EQUAL_12,
                scale,
            },
            ..48_000.0.into()
        };
        face_key(node.descriptor, face_of(node), node, &context, TEMPO, &|_| false)
    };
    assert_eq!(
        key(&kudelma_core::scale::Scale::CHROMATIC),
        key(&kudelma_core::scale::Scale::from_classes(0, &[0, 4]))
    );
    assert!(
        scale_in_force(&controller, face_of(node)).is_none(),
        "no tables are built"
    );
}

/// Bands closer than the curve's even points keep their dips: between two
/// narrow bands a twentieth of an octave apart the curve goes far down.
#[test]
fn close_narrow_bands_keep_the_dips_between_them() {
    let (mut controller, bank) = one(&filter::bank::BANK);
    for (param, to) in [("spacing", 0.05), ("resonance", 1.0), ("frequency", 1_000.0)] {
        controller.set_param_named(bank, param, to).unwrap();
    }
    let node = controller.graph().node(bank).unwrap();
    let shown = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
    let points = &shown.curves[0].points;
    for pair in shown.ticks.windows(2) {
        let within = |x: f32| (pair[0]..=pair[1]).contains(&x);
        let lowest = (points.iter().filter(|p| within(p[0])).map(|p| p[1])).fold(f32::MAX, f32::min);
        let top = (points.iter().find(|p| p[0] == pair[0])).expect("a point at each band")[1];
        assert!(
            top - lowest > 0.15,
            "over 10 dB down between {pair:?}: {top} to {lowest}"
        );
    }
}

/// A band past the axis has no tick, though it sounds: from 3 kHz a harmonic
/// bank has seven bands that sound, and the seventh is at 21 kHz. Formant's
/// peaks keep the same rule.
#[test]
fn a_peak_past_the_axis_has_no_tick() {
    let ticks = |d: &'static ModuleDescriptor, set: &[(&str, f32)]| {
        let (mut controller, id) = one(d);
        for &(param, to) in set {
            controller.set_param_named(id, param, to).unwrap();
        }
        let node = controller.graph().node(id).unwrap();
        value(d, face_of(node), node, 48_000.0, TEMPO, &|_| false).ticks
    };
    let bank = ticks(
        &filter::bank::BANK,
        &[("tuning", 1.0), ("frequency", 3_000.0), ("bands", 16.0)],
    );
    assert_eq!(bank.len(), 6, "{bank:?}");
    assert!(bank.iter().all(|&x| x < 1.0), "{bank:?}");
    // The top peak is 2.1 octaves up from 5 kHz, at 21.4 kHz, below 0.45 of
    // the sample rate.
    let formant = ticks(
        &filter::formant::FORMANT,
        &[("centre", 5_000.0), ("spacing", 1.05), ("peaks", 5.0)],
    );
    assert_eq!(formant.len(), 4, "{formant:?}");
}
