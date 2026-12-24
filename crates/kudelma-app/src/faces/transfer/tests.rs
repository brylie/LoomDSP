use super::*;
use crate::faces::tests::one;
use kudelma_modules::dynamics::DYNAMICS;

/// A Dynamics node with its defaults, and then `params` set.
fn node(params: &[(&str, f32)]) -> Node {
    let (controller, id) = one(&DYNAMICS);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        let index = DYNAMICS.param_index(name).unwrap();
        node.params[index] = value;
    }
    node
}

/// The Dynamics' face.
fn face() -> &'static FaceSpec {
    DYNAMICS.panel.widgets.iter().find_map(|w| w.face_spec()).unwrap()
}

/// The curve runs across the whole axis, and the Threshold handle stands
/// on it at the threshold.
#[test]
fn the_curve_spans_the_axis_and_the_knee_handle_stands_on_it() {
    let node = node(&[("threshold", -30.0)]);
    let value = value(&DYNAMICS, face(), &node);
    let points = &value.curves[0].points;
    assert_eq!(points.len(), CURVE_POINTS);
    assert_eq!(points[0][0], 0.0);
    assert_eq!(points[CURVE_POINTS - 1][0], 1.0);
    let knee = value.handles[0];
    assert!((knee.x - 0.5).abs() < 1e-6, "-30 dB is halfway: {knee:?}");
    assert!(knee.shown);
}

/// With no reading, or a level under the axis, there is no dot; with one,
/// the dot stands at the level across and the level less the reduction up.
#[test]
fn the_dot_stands_where_the_input_lands() {
    let node = node(&[("make_up", 0.0)]);
    let face = face();
    assert_eq!(live(face, &node, None).dot, None);
    assert_eq!(live(face, &node, Some([-90.0, 0.0])).dot, None);
    let FaceDraw::Transfer(draw) = face.draws else {
        panic!("a transfer face");
    };
    let makeup = (draw.makeup)(&node.params);
    let [x, y] = live(face, &node, Some([-12.0, -6.0])).dot.expect("a dot");
    assert!((x - 0.8).abs() < 1e-6);
    assert!((y - place(-18.0 + makeup, draw.range_db)).abs() < 1e-6);
}

/// The live words say the input level and what is taken off, or that
/// nothing comes in.
#[test]
fn the_live_words_say_the_level_and_the_reduction() {
    let face = face();
    assert_eq!(live_words(face, None), "No input.");
    assert_eq!(live_words(face, Some([-12.0, 0.0])), "Input \u{2212}12 dB.");
    assert_eq!(
        live_words(face, Some([-12.0, -3.4])),
        "Input \u{2212}12 dB, reduced by 3 dB."
    );
}

/// The Ratio handle falls as Ratio rises with Manual make-up, and rises
/// with Auto make-up, where the curve pivots on 0 dB; Threshold's handle
/// is no level handle and never falls.
#[test]
fn the_ratio_handle_says_which_way_it_moves_now() {
    let manual = value(&DYNAMICS, face(), &node(&[("make_up", 0.0)]));
    assert_eq!(manual.falls, vec![false, true]);
    let auto = value(&DYNAMICS, face(), &node(&[("make_up", 1.0)]));
    assert_eq!(auto.falls, vec![false, false]);
}

/// With a cable into the sidechain the spoken line ends "Level from the
/// sidechain.", so a listener knows why the dot does not follow the input;
/// without one it does not say so.
#[test]
fn a_patched_sidechain_is_said() {
    use kudelma_modules::math;
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let dynamics = c.add_module(&DYNAMICS).unwrap();
    let source = c.add_module(&math::CONSTANT).unwrap();
    app.commit();
    let widget = DYNAMICS
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    let line = |app: &crate::App| app.face_line(dynamics.0, widget).unwrap();
    assert!(!line(&app).contains(SIDECHAIN_WORDS), "{}", line(&app));
    app.session
        .controller
        .connect_ports(
            source,
            kudelma_core::output!(math::CONSTANT, "out"),
            dynamics,
            kudelma_core::input!(DYNAMICS, "sidechain"),
        )
        .unwrap();
    app.commit();
    assert!(line(&app).ends_with(SIDECHAIN_WORDS), "{}", line(&app));
}

/// In Compress the face draws the level that leaves, with the 1:1 line,
/// and its ends under the plot, and names no axis.
#[test]
fn a_level_curve_has_the_diagonal_and_its_ends() {
    let value = value(&DYNAMICS, face(), &node(&[("mode", 0.0)]));
    let FacePicture::Transfer(picture) = &value.picture else {
        panic!("a transfer picture");
    };
    assert!(picture.unity);
    assert_eq!(picture.ends, ["\u{2212}60 dB".to_string(), "0 dB".to_string()]);
    assert!(picture.across.is_empty());
}

/// In Duck the face draws the gain against the sidechain's level: 0 dB at
/// the top up to the threshold, then a drop by Range; no 1:1 line, the
/// axis named "Sidechain", the words say so, and the dot stands at the
/// gain taken off now (module-faces.md, Gain against the key).
#[test]
fn duck_draws_the_gain_against_the_sidechain() {
    let node = node(&[("mode", 4.0), ("threshold", -30.0), ("range", 18.0), ("make_up", 0.0)]);
    let face = face();
    let value = value(&DYNAMICS, face, &node);
    let FacePicture::Transfer(picture) = &value.picture else {
        panic!("a transfer picture");
    };
    assert!(!picture.unity);
    assert_eq!(picture.across, "Sidechain");
    let points = &value.curves[0].points;
    let FaceDraw::Transfer(draw) = face.draws else {
        panic!("a transfer face");
    };
    assert!(
        (points[0][1] - 1.0).abs() < 1e-6,
        "no gain taken off below the threshold"
    );
    let last = points[CURVE_POINTS - 1][1];
    assert!(
        (last - place(-18.0, draw.range_db)).abs() < 1e-6,
        "Range off above it: {last}"
    );
    assert!(value.line.contains(GAIN_WORDS) || value.parts.iter().any(|p| p == GAIN_WORDS));
    let [_, y] = live(face, &node, Some([-12.0, -18.0])).dot.expect("a dot");
    assert!((y - place(-18.0, draw.range_db)).abs() < 1e-6);
}

/// Where the Ratio point would stand closer to the knee point than a
/// handle's side and the gap, as at a threshold near 0 dB, the face moves
/// it along the curve until they are that far apart, both inside the plot.
#[test]
fn the_handles_keep_apart() {
    let node = node(&[("mode", 0.0), ("threshold", -2.0), ("make_up", 0.0)]);
    let room = handle_room(&DYNAMICS, face(), &node.params);
    assert!(room > 0.0);
    let value = value(&DYNAMICS, face(), &node);
    let [knee, slope] = [value.handles[0], value.handles[1]];
    let apart = (knee.x - slope.x).hypot(knee.y - slope.y);
    assert!(apart >= room - 1e-3, "{apart} < {room}");
    for h in [knee, slope] {
        assert!((0.0..=1.0).contains(&h.x) && (0.0..=1.0).contains(&h.y), "{h:?}");
    }
}
