//! Tests for the voice fan in the app: where its dots, lines, and handle
//! stand, and its words (module-faces.md, The voice fan).

use super::*;
use crate::faces::tests::one;
use kudelma_core::param;
use kudelma_modules::voice::{SPREAD, SPREAD_RANGES, spread_offsets};

const EVEN: f32 = 0.0;
const SERIES: f32 = 1.0;
const RANDOM: f32 = 2.0;

/// The cables that the tests try.
const CABLES: [usize; 5] = [1, 2, 3, 8, 16];

/// A Voice Spread with `params` set, in its default range.
fn node(params: &[(&str, f32)]) -> Node {
    let (controller, id) = one(&SPREAD);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        node.params[SPREAD.param_index(name).unwrap()] = value;
    }
    node
}

/// The face's value on a cable of `voices`, and its picture.
fn shown(node: &Node, voices: usize) -> (FaceValue, FanPicture) {
    let (_, face) = SPREAD.face().unwrap();
    let value = value(&SPREAD, face, node, voices, None);
    let FacePicture::Fan(picture) = value.picture.clone() else {
        panic!("a voice fan");
    };
    (value, picture)
}

/// Where an offset of `value` stands on the axis of `picture`.
fn on(picture: &FanPicture, value: f32) -> f32 {
    0.5 + value / picture.side * 0.5
}

/// Every dot stands at Amount times the offset the module gives that voice,
/// in each mode, for two seeds, on both sides of 0, and at every cable.
#[test]
fn the_dots_are_the_modules_offsets() {
    for mode in [EVEN, SERIES, RANDOM] {
        for seed in [1.0, 7.0] {
            for amount in [0.004, -0.004] {
                for voices in CABLES {
                    let node = node(&[("mode", mode), ("seed", seed), ("amount", amount)]);
                    let (_, picture) = shown(&node, voices);
                    let want: Vec<f32> = spread_offsets(&node.params, voices)
                        .iter()
                        .map(|offset| on(&picture, offset * amount))
                        .collect();
                    assert_eq!(picture.dots.len(), voices);
                    for (dot, want) in picture.dots.iter().zip(want) {
                        assert!((dot - want).abs() < 1e-5, "{mode} {seed} {amount} {voices}");
                    }
                }
            }
        }
    }
}

/// In Random each wander line reaches Drift times Amount to both sides of its
/// dot, and the fan reaches the widest. Without Drift, in Even, in Series, and
/// on one voice there is no line, and the spoken line names no wander.
#[test]
fn the_wander_lines_are_drift_times_amount() {
    let set = |mode: f32, drift: f32| node(&[("mode", mode), ("drift", drift), ("amount", 0.004)]);
    let (value, picture) = shown(&set(RANDOM, 0.25), 16);
    assert_eq!(picture.wander.len(), 16);
    let side = on(&picture, 0.004 * 0.25) - on(&picture, 0.0);
    for ([from, to], dot) in picture.wander.iter().zip(&picture.dots) {
        assert!((dot - from - side).abs() < 1e-5 && (to - dot - side).abs() < 1e-5);
        assert!(picture.reach[0] <= *from && *to <= picture.reach[1]);
    }
    assert!(value.line.ends_with("Each wanders by 25%."), "{}", value.line);
    for (node, voices) in [
        (set(RANDOM, 0.0), 4),
        (set(EVEN, 0.25), 4),
        (set(SERIES, 0.25), 4),
        (set(RANDOM, 0.25), 1),
    ] {
        let (value, picture) = shown(&node, voices);
        assert!(picture.wander.is_empty());
        assert!(!value.line.contains("wander"), "{}", value.line);
    }
}

/// The fan runs from minus Amount to Amount, and from 0 in Series.
#[test]
fn the_fan_holds_every_place_a_voice_can_have() {
    for (mode, low) in [(EVEN, -0.004), (RANDOM, -0.004), (SERIES, 0.0)] {
        let (_, picture) = shown(&node(&[("mode", mode), ("amount", 0.004), ("drift", 0.0)]), 4);
        let [from, to] = picture.reach;
        assert!((from - on(&picture, low)).abs() < 1e-5, "{mode}");
        assert!((to - on(&picture, 0.004)).abs() < 1e-5, "{mode}");
    }
}

/// Amount reads as its own control does, in the readout and in the spoken
/// line, in every range.
#[test]
fn amount_reads_as_its_control_in_every_range() {
    let (mut controller, id) = one(&SPREAD);
    let index = param!(SPREAD, "amount").index();
    for &range in SPREAD_RANGES {
        controller.set_range(id, index, range).unwrap();
        for share in [0.03, -0.5, 1.0] {
            let mut node = controller.graph().node(id).unwrap().clone();
            node.params[index] = share * range.max;
            let control = crate::param::format(&node.control_spec(index).unwrap(), node.params[index]);
            let (value, picture) = shown(&node, 4);
            assert_eq!(picture.readout, format!("4 voices, {control}"));
            assert!(
                value.line.contains(&format!("4 voices, amount {control}.")),
                "{}",
                value.line
            );
        }
    }
}

/// An amount past the chosen range stands at the end of the axis, and the
/// picture says so.
#[test]
fn an_amount_past_the_range_stands_at_the_end() {
    let (value, picture) = shown(&node(&[("amount", 0.5)]), 4);
    assert_eq!((picture.amount, picture.past), (1.0, Some(End::High)));
    assert_eq!(value.handles[0].x, 1.0);
    let (_, picture) = shown(&node(&[("amount", -0.5)]), 4);
    assert_eq!((picture.amount, picture.past), (0.0, Some(End::Low)));
}

/// What the face says, by mode and by the number of voices.
#[test]
fn the_words_say_the_voices_and_the_amount() {
    let said = |params: &[(&str, f32)], voices: usize| {
        let (value, picture) = shown(&node(params), voices);
        (value.line, picture.readout)
    };
    assert_eq!(
        said(&[("mode", EVEN)], 4),
        (
            "Voice Spread voice fan, Even mode. 4 voices, amount +0.0003.".to_string(),
            "4 voices, +0.0003".to_string()
        )
    );
    assert_eq!(
        said(&[("mode", RANDOM), ("seed", 3.0), ("drift", 0.3)], 4),
        (
            "Voice Spread voice fan, Random mode. 4 voices, amount +0.0003. Seed 3. Each wanders by 30%.".to_string(),
            "4 voices, +0.0003".to_string()
        )
    );
    assert_eq!(
        said(&[("mode", EVEN)], 1),
        (
            "Voice Spread voice fan, Even mode. One voice, no offset.".to_string(),
            "One voice: no offset".to_string()
        )
    );
}

/// An assignment on Amount moves the live line, and leaves the dots.
#[test]
fn the_live_line_stands_at_the_amount_that_plays() {
    let node = node(&[("amount", 0.004)]);
    let FaceDraw::Fan(draw) = SPREAD.face().unwrap().1.draws else {
        panic!("a voice fan");
    };
    assert!(live_points(&draw, &node, &node.params, 0.005).is_empty());
    assert_eq!(live_words(&draw, &node, &node.params), None);
    let mut live = node.params.clone();
    live[param!(SPREAD, "amount").index()] = 0.006;
    let points = live_points(&draw, &node, &live, 0.01);
    assert!((points[0][0] - 0.8).abs() < 1e-5 && points[0][1] == 0.0);
    assert_eq!(live_points(&draw, &node, &live, 0.005), [[1.0, 1.0]]);
    // The set value alone chooses the axis.
    assert_eq!(side(&draw, &node, 4), Some(0.01));
    let words = live_words(&draw, &node, &live).unwrap();
    assert!(words.starts_with("Amount is +0.006"), "{words}");
}

/// The axis is the smallest 1, 2, 5 step with room for the amount and its
/// wander, from a twentieth of the range to all of it, on both sides of 0
/// (module-faces.md, The voice fan).
#[test]
fn the_axis_fits_the_amount_and_its_wander() {
    for (amount, drift, want, words) in [
        (0.0, 0.0, 0.0005, "±0.0005"),
        (0.0003, 0.3, 0.0005, "±0.0005"),
        (-0.0003, 0.3, 0.0005, "±0.0005"),
        (0.0004, 0.0, 0.0005, "±0.0005"),
        (0.0004, 0.3, 0.001, "±0.0010"),
        (0.0005, 0.0, 0.001, "±0.0010"),
        (0.004, 0.0, 0.005, "±0.0050"),
        (0.007, 0.3, 0.01, "±0.0100"),
        (0.01, 1.0, 0.01, "±0.0100"),
    ] {
        let set = node(&[("mode", RANDOM), ("amount", amount), ("drift", drift)]);
        let (_, picture) = shown(&set, 4);
        assert!((picture.side - want).abs() < 1e-8, "{amount} {drift}: {}", picture.side);
        assert_eq!(picture.span, words);
    }
    // Drift counts in Random alone.
    let even = node(&[("mode", EVEN), ("amount", 0.0004), ("drift", 1.0)]);
    assert!((shown(&even, 4).1.side - 0.0005).abs() < 1e-8);
    for range in SPREAD_RANGES {
        assert!((side_for(0.0, 0.0, range.max) - range.max * 0.05).abs() < range.max * 1e-5);
    }
}

/// The Voice Spread of the example patch.
const TILE: u32 = 2;

/// An arrow on the face moves Amount as the same arrow on its knob does, and
/// Shift finer (ADR-0055). The keys alone reach it.
#[test]
fn an_arrow_on_the_face_moves_amount_as_on_its_knob() {
    use kudelma_ui_core::{Key, Modifiers};
    let (face, _) = SPREAD.face().unwrap();
    let knob = SPREAD
        .panel
        .widgets
        .iter()
        .position(|widget| widget.binds("amount"))
        .unwrap();
    let index = param!(SPREAD, "amount").index();
    let moved = |widget: usize, key: Key, modifiers: Modifiers| {
        let mut ui = crate::ui_test::Ui::open("polysynth.ron");
        let read = |ui: &crate::ui_test::Ui| {
            let graph = ui.app().session.controller.graph();
            graph.node(ModuleId(TILE)).unwrap().params[index]
        };
        ui.app_mut().session.selection = [TILE].into_iter().collect();
        ui.app_mut().a11y.request_control(Some((TILE, widget)));
        let _ = ui.redraw();
        let before = read(&ui);
        ui.tap(key, modifiers);
        assert_ne!(read(&ui), before, "widget {widget}");
        read(&ui)
    };
    for (key, modifiers) in [
        (Key::Right, Modifiers::NONE),
        (Key::Left, Modifiers::NONE),
        (Key::Right, Modifiers::SHIFT),
    ] {
        assert_eq!(moved(face, key, modifiers), moved(knob, key, modifiers));
    }
}

/// The face counts the voices of its cable, and playing does not change its
/// picture: its key, by which the canvas knows to build it again, stays.
#[test]
fn playing_never_builds_the_picture_again() {
    let mut ui = crate::ui_test::Ui::open("polysynth.ron");
    let _ = ui.redraw();
    let (index, _) = SPREAD.face().unwrap();
    let key = |ui: &crate::ui_test::Ui| {
        let value = ui.app().session.values.get(TILE, index).unwrap();
        let face = value.face.as_ref().unwrap();
        let FacePicture::Fan(picture) = &face.picture else {
            panic!("a voice fan");
        };
        assert_eq!(picture.dots.len(), count(&ui.app().session.controller, ModuleId(TILE)));
        assert!(picture.dots.len() > 1, "the patch plays several voices");
        face.key
    };
    let before = key(&ui);
    for _ in 0..20 {
        ui.app_mut().process(4_800);
        let _ = ui.redraw();
        assert_eq!(key(&ui), before);
    }
}

/// The Voice Spread of a patch with nothing exposed, on the range of ±1.
const WIDE: u32 = 3;

/// A drag of the handle follows the pointer, holds the axis, and stops at its
/// end; the axis is chosen again on the release. So a few drags walk Amount up
/// to the knob's end and back (module-faces.md, The voice fan).
#[test]
fn a_few_drags_walk_the_amount_to_its_end_and_back() {
    use kudelma_ui_core::{Key, Modifiers, Point};
    let mut ui = crate::ui_test::Ui::open("lfo-phase-spread.ron");
    let param = param!(SPREAD, "amount").index();
    let (index, _) = SPREAD.face().unwrap();
    // The face's plot in the world, and the handle's height.
    let place = |ui: &crate::ui_test::Ui, across: f32| {
        let session = &ui.app().session;
        let tile = session.scene.module(WIDE).unwrap();
        let face = tile.panel.widgets[index].face().unwrap();
        let layout = kudelma_canvas::FaceLayout::new(tile.widget_bounds(index).unwrap(), face);
        let handle = session.values.get(WIDE, index).unwrap().face.as_ref().unwrap().handles[0];
        let centre = layout.handle_centre(handle);
        let left = layout.handle_centre(HandlePlace { x: 0.0, ..handle }).x;
        let right = layout.handle_centre(HandlePlace { x: 1.0, ..handle }).x;
        (centre, Point::new(left + (right - left) * across, centre.y))
    };
    let look = |ui: &crate::ui_test::Ui| {
        let session = &ui.app().session;
        let node = session.controller.graph().node(ModuleId(WIDE)).unwrap();
        let FacePicture::Fan(picture) = &session.values.get(WIDE, index).unwrap().face.as_ref().unwrap().picture else {
            panic!("a voice fan");
        };
        (node.params[param], picture.side)
    };
    let middle = place(&ui, 0.5).1;
    let centre = crate::faces::tests::on_screen(&mut ui, middle);
    ui.move_to(centre);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    ui.hold(Modifiers::NONE);
    // Presses the handle, moves it to `across` of the plot, and lets it go.
    let drag = |ui: &mut crate::ui_test::Ui, across: f32| {
        let (from, to) = place(ui, across);
        let (from, to) = (
            crate::faces::tests::on_screen(ui, from),
            crate::faces::tests::on_screen(ui, to),
        );
        let (_, before) = look(ui);
        ui.move_to(from);
        ui.press();
        for step in 1..=8 {
            ui.move_to(from + (to - from) * (step as f32 / 8.0));
        }
        let held = look(ui);
        assert_eq!(held.1, before, "the drag holds the axis");
        ui.release();
        held.0
    };
    // Down first, to the least axis: each drag ends near the middle, and the
    // axis that is chosen on the release is smaller.
    for _ in 0..4 {
        drag(&mut ui, 0.52);
    }
    let (amount, side) = look(&ui);
    assert!(amount > 0.0 && amount < 0.04, "{amount}");
    assert!((side - 0.05).abs() < 1e-6, "{side}");
    // Where the pointer goes, the handle goes.
    let amount = drag(&mut ui, 0.8);
    assert!((amount - 0.03).abs() < 1e-3, "{amount}");
    // And up again, past the end each time.
    let mut drags = 0;
    while look(&ui).0 < 1.0 - 1e-6 {
        let (_, side) = look(&ui);
        let amount = drag(&mut ui, 1.4);
        assert!((amount - side).abs() < 1e-5, "it stops at {side}: {amount}");
        drags += 1;
        assert!(drags <= 5, "{amount} after {drags} drags");
    }
}

/// The knob chooses the axis at once, also while it is dragged: only the
/// handle on the face holds it.
#[test]
fn the_knob_never_holds_the_axis() {
    use crate::Message;
    use kudelma_canvas::{CanvasEvent, ControlPart};
    let mut ui = crate::ui_test::Ui::open("lfo-phase-spread.ron");
    let (index, _) = SPREAD.face().unwrap();
    let widget = SPREAD
        .panel
        .widgets
        .iter()
        .position(|widget| widget.binds("amount"))
        .unwrap();
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::GestureStart));
    for (position, want) in [(1.0, 1.0), (0.5, 0.05), (0.6, 0.5)] {
        let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::SetControl {
            module: WIDE,
            widget,
            part: ControlPart::Main,
            position,
        }));
        let value = ui.app().session.values.get(WIDE, index).unwrap();
        let FacePicture::Fan(picture) = &value.face.as_ref().unwrap().picture else {
            panic!("a voice fan");
        };
        assert!((picture.side - want).abs() < 1e-6, "{position}: {}", picture.side);
    }
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::GestureEnd));
}
