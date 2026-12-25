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
    let form = draw.form.level().expect("the level form");
    let makeup = (form.makeup)(&node.params);
    let [x, y] = live(face, &node, Some([-12.0, -6.0])).dot.expect("a dot");
    assert!((x - 0.8).abs() < 1e-6);
    assert!((y - place(-18.0 + makeup, draw.range)).abs() < 1e-6);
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
/// axis named by the last line beside the plot, the words say so, and the dot stands at the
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
    assert_eq!(picture.lines.last().map(String::as_str), Some("Across: Sidechain"));
    assert!(picture.across.is_empty(), "no name under the square");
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
        (last - place(-18.0, draw.range)).abs() < 1e-6,
        "Range off above it: {last}"
    );
    assert!(value.line.contains(GAIN_WORDS) || value.parts.iter().any(|p| p == GAIN_WORDS));
    let [_, y] = live(face, &node, Some([-12.0, -18.0])).dot.expect("a dot");
    assert!((y - place(-18.0, draw.range)).abs() < 1e-6);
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

/// `d`'s signal-form face, its node with `params` set, and its value.
fn signal(d: &'static ModuleDescriptor, params: &[(&str, f32)]) -> (&'static FaceSpec, Node, FaceValue) {
    let (controller, id) = crate::faces::tests::one(d);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        let index = d.param_index(name).unwrap();
        node.params[index] = value;
    }
    let (_, face) = d.face().expect("a face");
    let value = value(d, face, &node);
    (face, node, value)
}

/// The Wave Shaper's face has its cross and its Bias handle at rest, which tells
/// it from the Drive's, whose picture has neither (module-faces.md, The
/// signal form).
#[test]
fn the_shapers_cross_tells_it_from_the_drive() {
    use kudelma_modules::distort::{drive::DRIVE, shaper::SHAPER};
    let (_, _, value) = signal(&SHAPER, &[]);
    let FacePicture::Transfer(picture) = &value.picture else {
        panic!("a transfer picture");
    };
    assert_eq!(picture.cross, Some([0.5, 0.5]));
    assert_eq!(picture.zero, Some(0.5));
    assert!(!picture.unity);
    assert_eq!(picture.lines, ["Drive +9 dB", "Bias +0.00", "Saturate"]);
    assert_eq!(value.handles.iter().filter(|h| h.shown).count(), 2);
    assert_eq!(value.curves[0].points.len(), SIGNAL_POINTS);
    let (_, _, value) = signal(&DRIVE, &[]);
    let FacePicture::Transfer(picture) = &value.picture else {
        panic!("a transfer picture");
    };
    assert_eq!(picture.cross, None);
    assert_eq!(picture.lines, ["Drive +12 dB", "Overdrive"]);
    assert_eq!(value.handles.len(), 1);
}

/// More Bias moves the curve's centre left, so its handle falls: a drag to
/// the left raises it, and the handle follows the pointer.
#[test]
fn the_bias_handle_follows_the_pointer() {
    use kudelma_modules::distort::shaper::SHAPER;
    let (_, _, rest) = signal(&SHAPER, &[]);
    let (_, _, moved) = signal(&SHAPER, &[("bias", 0.5)]);
    assert!(moved.handles[1].x < rest.handles[1].x);
    assert_eq!(rest.falls, [false, true]);
    let (_, _, negative) = signal(&SHAPER, &[("bias", -0.5)]);
    assert!(negative.line.contains("bias \u{2212}0.5"), "{}", negative.line);
}

/// The live part of the curve runs as far each way as the sound reaches,
/// never past the plot, and with no sound there is none.
#[test]
fn the_reach_follows_the_sound() {
    use kudelma_modules::distort::drive::DRIVE;
    let (face, node, _) = signal(&DRIVE, &[]);
    assert_eq!(live(face, &node, None).reach, None);
    assert_eq!(live(face, &node, Some([0.0, 0.0])).reach, None);
    let [low, high] = live(face, &node, Some([0.4, 0.0])).reach.expect("a reach");
    assert!((low - 0.3).abs() < 1e-6 && (high - 0.7).abs() < 1e-6, "{low} {high}");
    assert_eq!(live(face, &node, Some([3.0, 0.0])).reach, Some([0.0, 1.0]));
    assert_eq!(live_words(face, None), "No input.");
    assert_eq!(live_words(face, Some([0.4, 0.0])), "The input reaches 40%.");
}

/// A drag leaves Bias at a value with float noise, as -0.39999998: the
/// words under the plot and the spoken line say it as the knob does,
/// "−0.40", never with the noise (module-faces.md, rule 8).
#[test]
fn the_words_say_a_dragged_value_as_its_knob_does() {
    use kudelma_modules::distort::shaper::SHAPER;
    let dragged = 0.5_f32 - 0.9;
    assert_ne!(dragged, -0.4, "the value has float noise");
    let (_, node, value) = signal(&SHAPER, &[("bias", dragged)]);
    let bias = SHAPER.param_index("bias").unwrap();
    let knob = crate::param::format(&SHAPER.spec_at(bias, &node.params).unwrap(), dragged);
    assert_eq!(knob, "\u{2212}0.40");
    let FacePicture::Transfer(picture) = &value.picture else {
        panic!("a transfer picture");
    };
    assert!(picture.lines.contains(&format!("Bias {knob}")), "{:?}", picture.lines);
    assert!(value.line.contains(&format!("bias {knob},")), "{}", value.line);
    assert!(!value.line.contains("99"), "{}", value.line);
}

/// Every line a transfer face can write fits its column beside the plot, on
/// its own panel: each choice of each list, with every handle's parameter
/// at 21 places over its range, the ends and the default among them. So
/// the longest words, as the Dynamics' "Threshold −60.0 dB" or the Wave Shaper's
/// "Drive +36 dB", are never cut (module-faces.md, rule G8 on a transfer
/// face).
#[test]
fn the_longest_words_fit_beside_the_plot() {
    use kudelma_canvas::FaceLayout;
    use kudelma_style::{DARK, text::text_width};
    use kudelma_ui_core::{Point, Rect, Size};
    let grid = DARK.canvas.tile.grid;
    for d in kudelma_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        if !matches!(face.draws, FaceDraw::Transfer(_)) {
            continue;
        }
        let (w, h) = d.widget_size(&d.panel.widgets[index]);
        let defaults: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let view = crate::faces::view(d, face, w, h, &defaults);
        let rect = Rect::new(Point::ORIGIN, Size::new(f32::from(w) * grid, f32::from(h) * grid));
        let column = FaceLayout::new(rect, &view).words.expect("a column for the words");
        let choices: Vec<usize> = (0..d.params.len())
            .filter(|&i| !d.params[i].options.choices.is_empty())
            .collect();
        let handles: Vec<usize> = face
            .handles
            .iter()
            .flat_map(|h| h.params())
            .filter_map(|p| d.param_index(p))
            .collect();
        let (controller, id) = one(d);
        let mut node = controller.graph().node(id).unwrap().clone();
        let mut widest = (0.0_f32, String::new());
        for &choice in &choices {
            for pick in 0..d.params[choice].options.choices.len() {
                node.params.clone_from(&defaults);
                node.params[choice] = pick as f32;
                for &handle in &handles {
                    let spec = d.spec_at(handle, &node.params).unwrap();
                    for step in 0..=20 {
                        let at = node.params[handle];
                        node.params[handle] = spec.min + (spec.max - spec.min) * step as f32 / 20.0;
                        let FacePicture::Transfer(picture) = value(d, face, &node).picture else {
                            panic!("{}: a transfer picture", d.id);
                        };
                        for line in picture.lines {
                            let width = text_width(&line, DARK.canvas.text.label);
                            if width > widest.0 {
                                widest = (width, line);
                            }
                        }
                        node.params[handle] = at;
                    }
                }
            }
        }
        assert!(
            widest.0 <= column.width,
            "{}: \"{}\" is {} px in a {} px column",
            d.id,
            widest.1,
            widest.0,
            column.width
        );
    }
}

/// Drive set to 0 dB and held near +36 dB by modulation: the face draws the
/// live curve, and its cross at the values the module plays, which lies on
/// that steep curve, not on the gentle one at the knobs' values
/// (module-faces.md, The signal form).
#[test]
fn a_modulated_drive_puts_the_cross_on_the_live_curve() {
    use kudelma_modules::distort::shaper::SHAPER;
    let (face, node, _) = signal(&SHAPER, &[("drive", 0.0), ("bias", 0.3)]);
    let FaceDraw::Transfer(draw) = face.draws else {
        panic!("a transfer face");
    };
    let mut played = node.params.clone();
    played[SHAPER.param_index("drive").unwrap()] = 1.0;
    let live = live_points(draw, &node.params, &played);
    assert!(!live.is_empty(), "+36 dB draws a live curve");
    let [x, y] = cross_at(draw, &played).expect("the Wave Shaper has a cross");
    assert_ne!(Some([x, y]), cross_at(draw, &node.params));
    let pair = live
        .windows(2)
        .find(|pair| pair[0][0] <= x && x <= pair[1][0])
        .expect("on the axis");
    let along = (x - pair[0][0]) / (pair[1][0] - pair[0][0]);
    let on = pair[0][1] + (pair[1][1] - pair[0][1]) * along;
    assert!((y - on).abs() < 0.02, "the cross at {y} is off the live curve, at {on}");
}
