//! Tests for the split face in the app: where its stems stand, its words,
//! and what a cable in the modulator's place changes.

use super::*;
use crate::a11y::tree::tile_id;
use crate::faces::tests::one;
use crate::ui_test::Ui;
use kudelma_core::{input, output, param};
use kudelma_modules::fx::ring::RING;
use kudelma_modules::osc::OSCILLATOR;
use kudelma_ui_core::{Key, Modifiers, Point};

/// The face's value at `frequency` in Hz and `mix`.
fn at(frequency: f32, mix: f32, cabled: bool) -> FaceValue {
    let (controller, id) = one(&RING);
    let mut node = controller.graph().node(id).unwrap().clone();
    node.params[param!(RING, "frequency").index()] = frequency;
    node.params[param!(RING, "mix").index()] = mix;
    let face = RING.face().unwrap().1;
    value(&RING, face, &node, cabled, None)
}

/// The value's picture.
fn picture(value: &FaceValue) -> &SplitPicture {
    let FacePicture::Split(picture) = &value.picture else {
        panic!("a split picture");
    };
    picture
}

/// Up to the tone's own 440 Hz the axis ends at 880 Hz, so the tone stands in
/// the middle, and the difference and the sum at equal distances from it.
#[test]
fn the_sides_stand_at_equal_distances_from_the_tone() {
    for frequency in [50.0, 100.0, 440.0] {
        let value = at(frequency, 1.0, false);
        let picture = picture(&value);
        assert_eq!(picture.tone, 0.5);
        let [difference, sum] = picture.sides;
        assert!((sum - 0.5 - frequency / 880.0).abs() < 1e-6, "{frequency}: {sum}");
        assert!((0.5 - difference - frequency / 880.0).abs() < 1e-6, "{frequency}");
        assert!(!picture.folded, "{frequency}");
    }
}

/// Above the tone's frequency the axis ends at the sum, and the difference
/// is folded back past 0 Hz, where it sounds.
#[test]
fn above_the_tone_the_axis_follows_the_sum_and_the_difference_folds() {
    let value = at(2_000.0, 1.0, false);
    let picture = picture(&value);
    let [difference, sum] = picture.sides;
    assert_eq!(sum, 1.0);
    assert!((difference - 1_560.0 / 2_440.0).abs() < 1e-6);
    assert!((picture.tone - 440.0 / 2_440.0).abs() < 1e-6);
    assert!(picture.folded);
    assert!(value.line.contains(FOLDED), "{}", value.line);
}

/// Mix sets the heights: Dry is the tone alone, AM the tone at a half with a
/// quarter on each side, and Ring a half on each side with no tone left.
#[test]
fn mix_sets_the_heights() {
    for (mix, kept, side) in [(0.0, 1.0, 0.0), (0.5, 0.5, 0.25), (1.0, 0.0, 0.5)] {
        let value = at(100.0, mix, false);
        assert_eq!((picture(&value).kept, picture(&value).level), (kept, side), "mix {mix}");
        assert_eq!(value.handles[0].y, side, "the handle is at the sum's top");
    }
}

/// However small the spacing, the side stems stay the least gap from the
/// tone, on both sides of it, and the handle stands on the sum's stem.
#[test]
fn close_stems_stop_at_the_least_distance() {
    let width = crate::faces::transfer::own_plot_width(&RING, RING.face().unwrap().1, &[]);
    let gap = kudelma_style::DARK.chrome.space.gap;
    // A slow sine, and a difference folded back to beside the tone.
    for frequency in [0.1, 5.0, 879.0, 881.0] {
        let value = at(frequency, 1.0, false);
        let picture = picture(&value);
        for side in picture.sides {
            assert!((side - picture.tone).abs() * width >= gap - 1e-3, "{frequency}");
        }
        assert_eq!(value.handles[0].x, picture.sides[1]);
    }
}

/// While a drag holds the axis, the sum runs on past its end.
#[test]
fn a_held_axis_lets_the_sum_pass_its_end() {
    let (controller, id) = one(&RING);
    let mut node = controller.graph().node(id).unwrap().clone();
    let FaceDraw::Split(draw) = RING.face().unwrap().1.draws else {
        panic!("a split face");
    };
    let held = axis_end(&node, draw);
    node.params[param!(RING, "frequency").index()] = 1_000.0;
    let value = value(&RING, RING.face().unwrap().1, &node, false, Some(held));
    assert_eq!(held, 880.0);
    assert_eq!(picture(&value).tone, 0.5, "the tone stays");
    assert!(picture(&value).sides[1] > 1.0);
}

/// The modulated sum is drawn where the module plays it, and not where it
/// stands with the set one.
#[test]
fn a_modulated_sum_is_drawn_where_it_plays() {
    let FaceDraw::Split(draw) = RING.face().unwrap().1.draws else {
        panic!("a split face");
    };
    let set: Vec<f32> = RING.params.iter().map(|p| p.default).collect();
    let mut live = set.clone();
    assert!(live_points(&RING, draw, &set, &live).is_empty());
    live[param!(RING, "frequency").index()] = 300.0;
    assert_eq!(live_points(&RING, draw, &set, &live), [[740.0, 0.0], [740.0, 0.5]]);
}

/// Below 20 Hz the row under the axis and the words say tremolo and its
/// rate, except when dry, where nothing trembles.
#[test]
fn a_slow_spacing_reads_as_tremolo() {
    let slow = at(5.0, 0.5, false);
    assert!(
        picture(&slow).under.starts_with("Tremolo 5"),
        "{}",
        picture(&slow).under
    );
    assert!(slow.line.contains("Tremolo 5"), "{}", slow.line);
    assert_eq!(picture(&at(5.0, 0.0, false)).under, SPACING);
    assert_eq!(picture(&at(20.0, 0.5, false)).under, SPACING);
}

/// With a cable the side stems keep their spacing, dashed; the handle moves
/// up and down only; the row under the axis says what sets the spacing now;
/// and no word names Frequency.
#[test]
fn a_cable_takes_the_spacing_away() {
    let value = at(100.0, 1.0, true);
    assert!(picture(&value).unknown);
    assert_eq!(picture(&value).sides, picture(&at(100.0, 1.0, false)).sides);
    assert_eq!(picture(&value).under, CABLE_SPACING);
    assert_eq!(value.still, [0]);
    assert!(value.line.contains(CABLED), "{}", value.line);
    assert!(!value.line.to_lowercase().contains("frequency"), "{}", value.line);
    assert_ne!(value.key, at(100.0, 1.0, false).key);
}

/// The module's face finds the cable in the graph.
#[test]
fn the_face_sees_the_cable_in_the_graph() {
    let (mut controller, id) = one(&RING);
    let face = RING.face().unwrap().1;
    assert!(!cabled(controller.graph(), id, &RING, face));
    let osc = controller.add_module(&OSCILLATOR).unwrap();
    controller
        .connect_ports(osc, output!(OSCILLATOR, "out"), id, input!(RING, "modulator"))
        .unwrap();
    assert!(cabled(controller.graph(), id, &RING, face));
}

/// The whole spoken line at the defaults.
#[test]
fn the_line_says_both_settings() {
    assert_eq!(
        at(100.0, 1.0, false).line,
        "Ring Modulator sum and difference. Frequency 100 Hz, mix Ring."
    );
}

/// A Ring Modulator alone in a window at 100%, with an oscillator's cable in
/// Modulator when `cabled`.
fn window(cabled: bool) -> (Ui, u32) {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let ring = c.add_module(&RING).unwrap();
    if cabled {
        let osc = c.add_module(&OSCILLATOR).unwrap();
        c.connect_ports(osc, output!(OSCILLATOR, "out"), ring, input!(RING, "modulator"))
            .unwrap();
    }
    app.commit();
    let mut ui = Ui::with_app(app);
    ui.centre_on(ring.0);
    let middle = target(&mut ui, ring.0);
    ui.move_to(middle);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    ui.hold(Modifiers::NONE);
    assert_eq!(ui.canvas().camera.zoom, 1.0, "at 100%");
    (ui, ring.0)
}

/// The middle of the handle's target on screen.
fn target(ui: &mut Ui, ring: u32) -> Point {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == ring).unwrap();
    let handle = tile.widgets[0].handles[0];
    crate::faces::tests::on_screen(
        ui,
        Point::new(handle.x + handle.width / 2.0, handle.y + handle.height / 2.0),
    )
}

/// Frequency and Mix now.
fn settings(ui: &Ui, ring: u32) -> [f32; 2] {
    let node = ui.app().session.controller.graph().node(ModuleId(ring)).unwrap();
    [param!(RING, "frequency"), param!(RING, "mix")].map(|p| node.params[p.index()])
}

/// A drag to the right and down raises Frequency and lowers Mix; with a
/// cable in Modulator the same drag, and an arrow across, leave Frequency,
/// and a screen reader finds the Mix slider alone, and can focus it.
#[test]
fn a_cable_in_modulator_leaves_the_handle_mix_alone() {
    for cabled in [false, true] {
        let (mut ui, ring) = window(cabled);
        let [frequency, mix] = settings(&ui, ring);
        let handle = target(&mut ui, ring);
        ui.drag(handle, Point::new(handle.x + 30.0, handle.y + 30.0), 8);
        let [dragged, lower] = settings(&ui, ring);
        assert_eq!(dragged > frequency, !cabled, "the drag across, cabled {cabled}");
        assert!(lower < mix, "the drag down, cabled {cabled}");
        ui.tap(Key::Right, Modifiers::NONE);
        ui.tap(Key::Down, Modifiers::NONE);
        let [stepped, lowest] = settings(&ui, ring);
        assert_eq!(stepped > dragged, !cabled, "the arrow across, cabled {cabled}");
        assert!(lowest < lower, "the arrow down, cabled {cabled}");
        let face = tile_id(ring).with("face");
        let tree = ui.a11y_tree();
        let (along, up) = (face.clone().with("frequency"), face.with("mix"));
        assert_eq!(tree.has_part_under(&along), !cabled, "the Frequency slider");
        assert!(tree.has_part_under(&up), "the Mix slider");
        // A screen reader's Focus on a slider lands on one that is there.
        ui.a11y_action(&up, accesskit::Action::Focus);
        let _ = ui.redraw();
        let first = if cabled { &up } else { &along };
        assert_eq!(ui.a11y_tree().focused().ui_id(), Some(first), "cabled {cabled}");
    }
}

/// During a drag past the tone's frequency the axis holds still, and it
/// follows the sum once the handle is let go.
#[test]
fn the_axis_holds_still_during_a_drag() {
    let (mut ui, ring) = window(false);
    let end = |ui: &Ui| {
        let value = ui.app().session.values.get(ring, 0).unwrap();
        picture(value.face.as_ref().unwrap()).end
    };
    assert_eq!(end(&ui), 880.0);
    let handle = target(&mut ui, ring);
    ui.move_to(handle);
    ui.press();
    for step in 1..=8 {
        ui.move_to(Point::new(handle.x + 15.0 * step as f32, handle.y));
        assert_eq!(end(&ui), 880.0, "step {step}");
    }
    let [frequency, _] = settings(&ui, ring);
    assert!(frequency > 440.0, "past the tone: {frequency}");
    ui.release();
    assert_eq!(end(&ui), 440.0 + frequency);
}
