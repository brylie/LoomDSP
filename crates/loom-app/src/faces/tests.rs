//! Tests for the faces in the app: names, curves, handle places, the
//! spoken line, and the band (module-faces.md).

use super::*;
use loom_core::{Controller, EngineConfig};

/// The frequency axis at 48 kHz.
const HZ_48K: BandAxis = BandAxis::Hz { sample_rate: 48_000.0 };

/// The tempo a face is built at in these tests: the transport's default.
pub(super) const TEMPO: loom_core::Tempo = loom_core::Tempo {
    bpm: 120.0,
    quarters_per_bar: 4.0,
};

mod readouts;

/// A controller with one module of `id`, and its module ID.
pub(super) fn one(id: &str) -> (Controller, ModuleId) {
    let parts = loom_core::create_engine(loom_modules::registry(), EngineConfig::with_sample_rate(48_000.0));
    let mut controller = parts.controller;
    let module = controller.add_module(id).unwrap();
    controller.commit().unwrap();
    (controller, module)
}

/// The face of `node`'s module.
fn face_of(node: &Node) -> &'static FaceSpec {
    node.descriptor.face().expect("a face").1
}

/// A face's name is its module, its kind, and its mode, and no value: a
/// parameter that moves never renames it (module-faces.md, rule 2).
#[test]
fn a_faces_name_is_stable_and_names_its_mode() {
    let (mut controller, ladder) = one("loom.filter.ladder");
    let node = controller.graph().node(ladder).unwrap();
    let d = node.descriptor;
    assert_eq!(
        name(d, face_of(node), &node.params),
        "Ladder response curve, 24 dB slope"
    );
    controller.set_param_named(ladder, "cutoff", 300.0).unwrap();
    let node = controller.graph().node(ladder).unwrap();
    assert_eq!(
        name(d, face_of(node), &node.params),
        "Ladder response curve, 24 dB slope"
    );
    controller.set_param_named(ladder, "slope", 0.0).unwrap();
    let node = controller.graph().node(ladder).unwrap();
    assert_eq!(
        name(d, face_of(node), &node.params),
        "Ladder response curve, 12 dB slope"
    );
    let (controller, svf) = one("loom.filter.multimode");
    let node = controller.graph().node(svf).unwrap();
    assert_eq!(name(node.descriptor, face_of(node), &node.params), "SVF response curve");
}

/// SVF draws each patched output's response, and the low-pass when none is
/// patched; its spoken line names every response drawn, then the settings
/// in the knobs' words (module-faces.md, SVF's responses; G8).
#[test]
fn svf_draws_its_patched_responses_and_says_them() {
    let (controller, svf) = one("loom.filter.multimode");
    let node = controller.graph().node(svf).unwrap();
    let d = node.descriptor;
    let face = face_of(node);
    let none = value(d, face, node, 48_000.0, TEMPO, &|_| false);
    assert_eq!(none.curves.len(), 1);
    assert_eq!(none.curves[0].name, "Low-pass");
    let two = value(d, face, node, 48_000.0, TEMPO, &|output| {
        matches!(output, "low_pass" | "band_pass")
    });
    let names: Vec<&str> = two.curves.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Low-pass", "Band-pass"]);
    assert_eq!(two.parts[0], "SVF response curve.");
    assert_eq!(two.parts[1], "Low-pass and band-pass.");
    assert!(two.parts[2].starts_with("Cutoff "), "{:?}", two.parts);
    assert!(two.parts[2].contains(", resonance "), "{:?}", two.parts);
    assert!(!two.line.contains(" Q "), "no Q: the knob's words (G8)");
}

/// A handle's x is its frequency on the 20 Hz to 20 kHz log axis, at the
/// axis's end for One-Pole's 1 Hz; its y is the twin's mapping, or the
/// curve's height for a handle with no y (module-faces.md, Where the
/// handle sits).
#[test]
fn a_handle_sits_at_its_frequency_on_the_axis() {
    let (mut controller, svf) = one("loom.filter.multimode");
    controller.set_param_named(svf, "resonance", 0.25).unwrap();
    let node = controller.graph().node(svf).unwrap();
    let place = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false).handles[0];
    assert!((place.x - axis_position(1_000.0)).abs() < 1e-6, "{place:?}");
    assert!(
        (place.y - 0.25).abs() < 1e-6,
        "resonance through its knob's mapping: {place:?}"
    );
    let (mut controller, one_pole) = one("loom.filter.one-pole");
    controller.set_param_named(one_pole, "cutoff", 1.0).unwrap();
    let node = controller.graph().node(one_pole).unwrap();
    let value = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
    assert_eq!(value.handles[0].x, 0.0, "1 Hz sits at the axis's left end");
    let on_curve = value.curves[0].points[0][1];
    assert!((value.handles[0].y - on_curve).abs() < 1e-3, "on the curve");
}

/// A response past the axis keeps its height, so its line is cut at its own
/// slope, and every sample is finite and at most one graph past an edge. A
/// handle stays on the graph (module-faces.md, Past the axis).
#[test]
fn a_response_past_the_axis_keeps_its_height() {
    for id in ["loom.filter.multimode", "loom.filter.ladder"] {
        let (mut controller, filter) = one(id);
        controller.set_param_named(filter, "resonance", 1.0).unwrap();
        let node = controller.graph().node(filter).unwrap();
        let value = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
        let points = &value.curves[0].points;
        if id == "loom.filter.multimode" {
            assert!(points.iter().any(|p| p[1] > 1.0), "its peak is over the top");
        }
        assert!(
            points.iter().any(|p| p[1] < 0.0),
            "{id}: its slope goes under the floor"
        );
        assert!(points.iter().all(|p| (-1.0..=2.0).contains(&p[1])), "{id}: {points:?}");
        assert!(value.handles.iter().all(|h| (0.0..=1.0).contains(&h.y)), "{id}");
    }
    assert_eq!(height_at(&[[0.0, -1.0], [1.0, -1.0]], 0.5), 0.0);
    assert_eq!(height_at(&[[0.0, 0.5], [1.0, 2.0]], 1.0), 1.0);
    assert_eq!(height_at(&[[0.0, 2.0]], 0.0), 1.0);
    assert_eq!(height_at(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]], 0.25), 0.5);
    // Every response of a filter at the end of the axis is finite too.
    let (mut controller, svf) = one("loom.filter.multimode");
    controller.set_param_named(svf, "cutoff", 20_000.0).unwrap();
    let node = controller.graph().node(svf).unwrap();
    let all = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| true);
    for curve in &all.curves {
        assert!(curve.points.iter().flatten().all(|y| y.is_finite()), "{}", curve.name);
    }
}

/// A level on the axis is at its place, one past it keeps its height up to
/// one graph past the edge, and an infinite level or a NaN is finite
/// (module-faces.md, Past the axis).
#[test]
fn every_level_has_a_finite_height() {
    for (db, expected) in [
        (-24.0, 0.0),
        (0.0, 0.5),
        (24.0, 1.0),
        (36.0, 1.25),
        (-48.0, -0.5),
        (72.0, 2.0),
        (1_000.0, 2.0),
        (-1_000.0, -1.0),
        (f32::INFINITY, 2.0),
        (f32::NEG_INFINITY, -1.0),
        (f32::NAN, -1.0),
    ] {
        assert_eq!(height(db, [-24.0, 24.0]), expected, "{db} dB");
    }
}

/// EQ with `params` set, and what its face shows.
fn eq(params: &[(&str, f32)]) -> FaceValue {
    let (mut controller, eq) = one("loom.filter.eq");
    for &(param, to) in params {
        controller.set_param_named(eq, param, to).unwrap();
    }
    let node = controller.graph().node(eq).unwrap();
    value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false)
}

/// Half a curve's stroke as a height on EQ's face, or less: the graph is
/// lower than the face's box.
fn half_a_stroke() -> f32 {
    let (controller, eq) = one("loom.filter.eq");
    let node = controller.graph().node(eq).unwrap();
    let widget = &node.descriptor.panel.widgets[node.descriptor.face().unwrap().0];
    let WidgetKind::Face { height, .. } = widget.kind else {
        panic!("a face")
    };
    loom_style::DARK.faces.curve.width * 0.5 / (f32::from(height) * loom_canvas::GRID)
}

/// A shelf at exactly the axis's maximum is drawn to the graph's end, and so
/// is one that a neighbour lifts over it by less than half a stroke
/// (module-faces.md, Past the axis).
#[test]
fn a_shelf_at_the_top_of_the_axis_is_one_line() {
    let alone = eq(&[("high_gain", 24.0), ("high_freq", 1_000.0)]);
    let lifted = eq(&[
        ("mid_gain", 24.0),
        ("mid_q", 10.0),
        ("high_gain", 24.0),
        ("high_freq", 1_000.0),
    ]);
    let heights = |value: &FaceValue| value.curves[0].points.iter().map(|p| p[1]).collect::<Vec<_>>();
    let top = |value: &FaceValue| heights(value).into_iter().fold(f32::MIN, f32::max);
    // The last bits differ from one system's maths library to the next.
    let rounding = 1e-5;
    assert!((top(&alone) - 1.0).abs() <= rounding, "{}", top(&alone));
    for (value, over) in [(alone, false), (lifted, true)] {
        // The shelf's end, right of the mid band's peak.
        let shelf = &heights(&value)[80..];
        assert!(
            shelf.iter().all(|y| *y > 0.97 && *y - 1.0 < half_a_stroke()),
            "{shelf:?}"
        );
        assert_eq!(shelf.iter().any(|y| *y > 1.0 + rounding), over, "{shelf:?}");
    }
}

/// A handle whose line is cut under it stays on the graph, and its readout
/// and the spoken line still give its value (module-faces.md, Past the
/// axis).
#[test]
fn a_handle_whose_line_is_cut_still_gives_its_value() {
    let value = eq(&[
        ("mid_gain", 24.0),
        ("mid_q", 0.1),
        ("high_gain", 12.0),
        ("high_freq", 1_000.0),
    ]);
    let mid = value.handles[2];
    let under = value.curves[0].points.iter().find(|p| p[0] == mid.x).unwrap()[1];
    assert!(under > 1.0 + 2.0 * half_a_stroke(), "the line is cut there: {under}");
    assert!((0.0..=1.0).contains(&mid.y), "{mid:?}");
    for (label, words) in [("Mid freq", "1.0 kHz"), ("Mid gain", "+24.0 dB")] {
        let readout = value.readouts.iter().find(|(of, _)| of == label);
        assert_eq!(readout.map(|(_, words)| words.as_str()), Some(words));
        let spoken = format!("{} {words}", label.to_lowercase());
        assert!(value.line.contains(&spoken), "{spoken}: {}", value.line);
    }
}

/// A curve has a point at each shown handle, so a peak much narrower than
/// the even points' spacing reaches its handle, wherever it is
/// (module-faces.md, The curve's points).
#[test]
fn a_narrow_peak_reaches_its_handle() {
    for freq in [100.0, 1_000.0, 1_017.0, 9_876.0] {
        for gain in [24.0, -24.0] {
            let value = eq(&[("mid_freq", freq), ("mid_gain", gain), ("mid_q", 10.0)]);
            let mid = value.handles[2];
            let points = &value.curves[0].points;
            let peak = points.iter().find(|p| p[0] == mid.x).expect("a point there");
            assert!(
                (peak[1] - mid.y).abs() < 0.01,
                "{freq} Hz, {gain} dB: {peak:?}, {mid:?}"
            );
            assert!(points.windows(2).all(|pair| pair[0][0] < pair[1][0]), "left to right");
            assert!((points[0][0], points[points.len() - 1][0]) == (0.0, 1.0));
        }
    }
}

/// A handle that does not show adds no point: Crossover's High split, with
/// two bands.
#[test]
fn a_hidden_handle_adds_no_point() {
    let (mut controller, crossover) = one("loom.filter.crossover");
    let count = |controller: &Controller| {
        let node = controller.graph().node(crossover).unwrap();
        let value = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
        value.curves[0].points.len()
    };
    // Off the even points, which have no second point at their places.
    for (split, hz) in [("low_split", 230.0), ("high_split", 2_300.0)] {
        controller.set_param_named(crossover, split, hz).unwrap();
    }
    controller.set_param_named(crossover, "bands", 1.0).unwrap();
    let three = count(&controller);
    controller.set_param_named(crossover, "bands", 0.0).unwrap();
    assert_eq!(count(&controller), three - 1);
}

/// Crossover draws every band its mode has, and with two bands no mid band
/// and no High split handle (module-faces.md, Modes).
#[test]
fn crossover_draws_the_bands_of_its_mode() {
    let (mut controller, crossover) = one("loom.filter.crossover");
    let node = controller.graph().node(crossover).unwrap();
    let three = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
    assert_eq!(three.curves.len(), 3);
    assert!(three.handles.iter().all(|h| h.shown));
    controller.set_param_named(crossover, "bands", 0.0).unwrap();
    let node = controller.graph().node(crossover).unwrap();
    let two = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
    let names: Vec<&str> = two.curves.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Low", "High"]);
    assert!(two.handles[0].shown && !two.handles[1].shown);
    assert!(!two.line.contains("High split"), "{}", two.line);
}

/// The band runs from the knob's frequency to the one the module uses, and
/// is none while they agree, while nothing moves it (a knob's glide), and
/// where the module holds its cutoff at its ceiling (module-faces.md, The
/// band).
#[test]
fn the_band_runs_from_the_knob_to_what_the_module_uses() {
    let cable = BandSources {
        input: true,
        assignments: 0,
    };
    let nothing = BandSources {
        input: false,
        assignments: 0,
    };
    assert_eq!(band(cable, 1_000.0, Some([1_000.0, 1_000.0]), HZ_48K), None);
    assert_eq!(band(cable, 1_000.0, None, HZ_48K), None);
    assert_eq!(band(cable, 1_000.0, Some([f32::NAN, f32::NAN]), HZ_48K), None);
    assert_eq!(
        band(nothing, 1_000.0, Some([1_400.0, 1_400.0]), HZ_48K),
        None,
        "a glide is no band"
    );
    assert_eq!(
        band(
            cable,
            20_000.0,
            Some([44_100.0 * 0.45, 44_100.0 * 0.45]),
            BandAxis::Hz { sample_rate: 44_100.0 }
        ),
        None,
        "Ladder at its ceiling"
    );
    let [from, to] = band(cable, 1_000.0, Some([2_000.0, 2_000.0]), HZ_48K).expect("a band");
    assert!((from - axis_position(1_000.0)).abs() < 1e-6);
    assert!((to - axis_position(2_000.0)).abs() < 1e-6);
}

/// On a taps face's time axis the band runs from the time the module moves
/// to, the anchor, to its `time_now`, on the log axis, with no ceiling; a
/// time past an end sits at that end (module-faces.md, The taps face).
#[test]
fn a_time_band_runs_from_the_anchor_on_a_log_axis() {
    let cable = BandSources {
        input: true,
        assignments: 0,
    };
    let axis = BandAxis::Seconds { ends: [0.0001, 2.0] };
    let [from, to] = band(cable, 0.2, Some([0.34, 0.34]), axis).expect("a band");
    assert!((from - loom_canvas::log_position(0.2, [0.0001, 2.0])).abs() < 1e-6);
    assert!((to - loom_canvas::log_position(0.34, [0.0001, 2.0])).abs() < 1e-6);
    let [_, to] = band(cable, 0.2, Some([0.000_04, 0.000_04]), axis).expect("a band");
    assert_eq!(to, 0.0, "the 2-sample floor sits at the axis start");
    assert_eq!(band(cable, 0.2, Some([0.2, 0.2]), axis), None);
    let spec = loom_modules::ALL
        .iter()
        .find(|d| d.id == "loom.fx.delay-line")
        .map(|d| d.params[0])
        .unwrap();
    assert_eq!(
        band_sentence(cable, &spec, 0.2, Some([0.34, 0.34]), axis).as_deref(),
        Some("Time input moves the time 200 to 340 ms.")
    );
}

/// Lists read as a sentence does.
#[test]
fn lists_join_with_and() {
    let words = |items: &[&str]| join_and(&items.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(words(&["a"]), "a");
    assert_eq!(words(&["a", "b"]), "a and b");
    assert_eq!(words(&["a", "b", "c"]), "a, b, and c");
    assert_eq!(sentence_case("lowpass"), "Lowpass");
}

use crate::a11y::tree::tile_id;
use crate::ui_test::{Ui, key_press};
use loom_ui_core::{Key, Modifiers};

/// The SVF in `subtractive.ron`, whose first widget is its face.
const SVF_TILE: u32 = 4;

/// Every node under `node`, depth first.
fn all<'a>(node: crate::ui_test::A11yNode<'a>, out: &mut Vec<crate::ui_test::A11yNode<'a>>) {
    for child in node.children() {
        out.push(child);
        all(child, out);
    }
}

/// A face is a group in the tree, named by its module and its kind, a name
/// that stays while values move; its description holds its settings and
/// ends "Press S to hear the whole state."; each handle axis is a slider
/// named with "handle", which shares no name with its knob; and it sits
/// between the ports and the controls (module-faces.md, Its accessibility
/// nodes).
#[test]
fn a_face_is_a_stable_group_with_a_slider_for_each_handle_axis() {
    let mut ui = Ui::open("subtractive.ron");
    let node = ui.app().session.controller.graph().node(ModuleId(SVF_TILE)).unwrap();
    assert_eq!(node.descriptor.id, "loom.filter.multimode");
    let face_id = tile_id(SVF_TILE).with("face");
    let tree = ui.a11y_tree();
    let face = tree.node_by_id(&face_id);
    assert_eq!(face.role(), accesskit::Role::Group);
    assert_eq!(face.name(), Some("SVF response curve"));
    let before = face.description().expect("a description").to_string();
    assert!(before.ends_with(PRESS_S), "{before}");
    assert!(before.contains("Cutoff "), "{before}");
    for (param, name) in [("cutoff", "Cutoff handle"), ("resonance", "Resonance handle")] {
        let slider = tree.node_by_id(&face_id.clone().with(param));
        assert_eq!(slider.role(), accesskit::Role::Slider, "{param}");
        assert_eq!(slider.name(), Some(name));
    }
    // Between the ports and the controls, in the tile's reading order.
    let children: Vec<String> = tree
        .node_by_id(&tile_id(SVF_TILE))
        .children()
        .iter()
        .filter_map(|child| child.ui_id().map(|id| id.to_string()))
        .collect();
    let face_at = children.iter().position(|id| id.ends_with("/face")).expect("the face");
    let last_port = children
        .iter()
        .rposition(|id| id.contains("/output/"))
        .expect("an output");
    let first_control = children
        .iter()
        .position(|id| id.contains("/param/"))
        .expect("a control");
    assert!(last_port < face_at && face_at < first_control, "{children:?}");
    // A value that moves never renames it.
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(loom_canvas::CanvasEvent::SetControl {
            module: SVF_TILE,
            widget: 1,
            position: 0.2,
            part: loom_canvas::ControlPart::Main,
        }));
    let tree = ui.a11y_tree();
    let face = tree.node_by_id(&face_id);
    assert_eq!(face.name(), Some("SVF response curve"));
    assert_ne!(face.description(), Some(before.as_str()), "its settings moved");
}

/// S on a focused face posts its whole line as a status of its own kind,
/// `reading`, a new node for each press with the same words; a held S posts
/// once; the line goes at the next message or after 10 s; S on a knob
/// posts nothing (module-faces.md, Reading a face's whole state).
#[test]
fn s_reads_a_face_once_per_press_into_the_status_line() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().session.selection = [SVF_TILE].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((SVF_TILE, 0)));
    let _ = ui.redraw();
    let s = |repeat| key_press(Key::Character('s'), Modifiers::NONE, Some("s"), repeat);
    let status_nodes = |ui: &mut Ui| {
        let tree = ui.a11y_tree();
        let mut nodes = Vec::new();
        all(tree.root(), &mut nodes);
        nodes
            .iter()
            .filter(|n| n.role() == accesskit::Role::Status)
            .filter_map(|n| Some((n.ui_id()?.to_string(), n.name()?.to_string())))
            .filter(|(id, _)| id.contains("/reading/"))
            .collect::<Vec<_>>()
    };
    ui.step(&[s(false)]);
    assert_eq!(ui.app().alerts.severity(), crate::alerts::Severity::Reading);
    let first = status_nodes(&mut ui);
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first[0].1.starts_with("SVF response curve."), "{first:?}");
    ui.step(&[s(true)]);
    assert_eq!(status_nodes(&mut ui), first, "a held S posts nothing more");
    ui.step(&[s(false)]);
    let second = status_nodes(&mut ui);
    assert_eq!(second.len(), 1);
    assert_ne!(second[0].0, first[0].0, "a new node");
    assert_eq!(second[0].1, first[0].1, "the same words");
    let _ = ui.wake_after(crate::alerts::READING_LASTS);
    assert!(status_nodes(&mut ui).is_empty(), "gone after 10 s");
    assert_eq!(ui.app().alerts.severity(), crate::alerts::Severity::Normal);
    // S on a knob reads nothing.
    ui.app_mut().a11y.request_control(Some((SVF_TILE, 1)));
    let _ = ui.redraw();
    ui.step(&[s(false)]);
    assert!(status_nodes(&mut ui).is_empty());
}

/// Every built-in face's area at 100% zoom is at least its kind's minimum
/// size, a number line's under its row of notes, and a taps face on its
/// own panel at least the size that shows its readouts (module-faces.md,
/// The registry checks it: the size check lives here, beside the style
/// definition; The taps face, open point 14).
#[test]
fn every_built_in_face_is_at_least_its_minimum_size() {
    let grid = loom_style::DARK.canvas.tile.grid;
    let mut faces = [0; 4];
    for d in loom_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        let widget = &d.panel.widgets[index];
        let (w, h) = d.widget_size(widget);
        let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let view = view(d, face, w, h, &values);
        let notes = f32::from(view.readout_rows) * loom_style::DARK.faces.readout_row
            + f32::from(view.legend_rows()) * loom_style::DARK.faces.legend.row;
        let ([width, height], kind) = match face.kind {
            loom_core::FaceKind::ResponseCurve => (loom_style::DARK.faces.min.response_curve, 0),
            loom_core::FaceKind::NumberLine => (loom_style::DARK.faces.min.number_line, 1),
            loom_core::FaceKind::PhaseRing => {
                let two = matches!(
                    face.draws,
                    loom_core::FaceDraw::PhaseRing {
                        form: loom_core::RingForm::Two { .. }
                    }
                );
                let across = if two {
                    loom_style::DARK.faces.min.phase_ring_two
                } else {
                    loom_style::DARK.faces.min.phase_ring_one
                };
                ([across, across], 2)
            }
            loom_core::FaceKind::Taps => (loom_style::DARK.faces.min.taps_readouts, 3),
            other => panic!("{}: no minimum for {other:?}", d.id),
        };
        let notes = if kind == 1 { notes } else { 0.0 };
        assert!(
            f32::from(w) * grid >= width && f32::from(h) * grid - notes >= height,
            "{}: {w} by {h} units",
            d.id
        );
        faces[kind] += 1;
    }
    assert_eq!(faces[0], 6, "SVF, One-Pole, Ladder, EQ, Crossover, and Spectrum");
    assert_eq!(
        faces[1], 12,
        "the number lines of module-faces.md's table, Phase Wrap and Fold with them"
    );
    assert_eq!(faces[3], 3, "the Delay, the Delay Line, and the All-Pass");
    // The All-Pass is the one signed face: each half has half the plot, so
    // its face is a row taller and a stem at gain 0 shows under its handle.
    // Each panel has its Quality list under the face (delay.md, rule 11).
    for (id, size) in [("loom.fx.delay-line", (9, 10)), ("loom.filter.all-pass", (9, 11))] {
        let d = loom_modules::registry().get(id).expect(id);
        assert_eq!((d.panel.width, d.panel.height), size, "{id}'s panel");
    }
}

/// Every lookup of the control for a handle's parameter lands on its knob
/// twin, never on the face, and the control channel names the face `face`
/// (module-faces.md, A face is not a control).
#[test]
fn a_handles_parameter_is_found_on_its_twin() {
    let ui = Ui::open("subtractive.ron");
    let graph = ui.app().session.controller.graph();
    let h = &ui.app().session.hierarchy;
    let cutoff = crate::targets::find(graph, h, SVF_TILE, "cutoff");
    assert_eq!(cutoff, Ok(crate::targets::Part::Control(SVF_TILE, 1)));
    assert_eq!(
        crate::targets::find(graph, h, SVF_TILE, "face"),
        Ok(crate::targets::Part::Display(SVF_TILE, 0))
    );
    assert_eq!(
        crate::targets::name(graph, h, crate::targets::Part::Display(SVF_TILE, 0)).as_deref(),
        Some("4:face")
    );
    for d in loom_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        let widget = &d.panel.widgets[index];
        for param in face.handle_params() {
            assert!(!widget.binds(param), "{}: the face binds {param}", d.id);
            let control = d.panel.widgets.iter().position(|w| w.is_control() && w.binds(param));
            assert!(control.is_some_and(|c| c != index), "{}: {param} has a twin", d.id);
        }
    }
}

/// An EQ added to `ui`, selected and redrawn, with its id.
fn with_eq(ui: &mut Ui) -> u32 {
    let eq = ui.app_mut().session.controller.add_module("loom.filter.eq").unwrap().0;
    ui.app_mut().commit();
    ui.app_mut().session.selection = [eq].into_iter().collect();
    ui.centre_on(eq);
    let _ = ui.redraw();
    eq
}

/// The picked handle's axis slider is the focused node: the keys inside
/// EQ's face move the tree's focus from slider to slider, and a screen
/// reader's Focus on a slider picks its handle (module-faces.md, Its
/// accessibility nodes).
#[test]
fn the_picked_handle_is_the_focused_node() {
    let mut ui = Ui::open("subtractive.ron");
    let eq = with_eq(&mut ui);
    ui.app_mut().a11y.request_control(Some((eq, 0)));
    let _ = ui.redraw();
    let face = tile_id(eq).with("face");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&face), "the face, outside");
    ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&face.clone().with("low_cut")));
    ui.tap(Key::Right, Modifiers::NONE);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&face.clone().with("low_freq")));
    // A screen reader's Focus on another handle's slider picks that handle.
    let mid_gain = face.clone().with("mid_gain");
    ui.a11y_action(&mid_gain, accesskit::Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.app().a11y.handle, Some(2), "the mid section's handle");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&face.with("mid_freq")));
}

/// A face's words move as a live value: a new reading moves the live
/// generation and leaves the steady one, so the picture and the canvas's
/// nodes are not rebuilt for it (module-faces.md, rule 2).
#[test]
fn a_faces_words_are_a_live_value() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().session.lights.insert((SVF_TILE, 0, 0), 300.0);
    ui.app_mut().refresh_values();
    let (steady, live) = (
        ui.app().session.values.steady_generation(),
        ui.app().session.values.live_generation(),
    );
    ui.app_mut().session.lights.insert((SVF_TILE, 0, 0), 1_900.0);
    ui.app_mut().refresh_values();
    assert_eq!(ui.app().session.values.steady_generation(), steady, "the picture stays");
    assert_ne!(ui.app().session.values.live_generation(), live, "the words move");
    let text = ui.app().session.values.face_text(SVF_TILE, 0).unwrap().to_string();
    assert!(text.contains("to 1.9 kHz") || text.contains("1900"), "{text}");
}

/// End to end: with a cable into SVF's cutoff input, the engine's
/// reading reaches the band and the description; with an assignment on
/// EQ's mid frequency, the modulated value does; and with neither, there
/// is no band (module-faces.md, The band).
#[test]
fn a_band_follows_a_cable_and_an_assignment() {
    use crate::Message;
    use loom_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let up = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(up, "value", 0.1).unwrap();
    let eq = c.add_module("loom.filter.eq").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    app.commit();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![svf.0, eq.0])));
    app.process(4_800);
    let _ = app.send(Message::Lights(app.watched_lights().expect("the face's read").read()));
    assert_eq!(app.session.values.band(svf.0, 0, "cutoff"), None, "nothing moves it");

    app.session.controller.connect_named(up, "out", svf, "cutoff").unwrap();
    app.commit();
    app.process(4_800);
    let _ = app.send(Message::Lights(app.watched_lights().expect("the face's read").read()));
    let [from, to] = app
        .session
        .values
        .band(svf.0, 0, "cutoff")
        .expect("a band from the cable");
    assert!((from - axis_position(1_000.0)).abs() < 1e-3 && (to - axis_position(2_000.0)).abs() < 1e-3);
    let words = app.session.values.face_text(svf.0, 0).unwrap();
    assert!(words.contains("Cutoff input moves the cutoff"), "{words}");

    app.session
        .controller
        .add_assignment_named(lfo, "out", eq, "mid_freq", 0.5)
        .unwrap();
    app.commit();
    app.process(9_600);
    let _ = app.send(Message::Lights(app.watched_lights().expect("the face's read").read()));
    app.refresh_values();
    assert!(
        app.session.values.band(eq.0, 0, "mid_freq").is_some(),
        "a band from the assignment"
    );
    let words = app.session.values.face_text(eq.0, 0).unwrap();
    assert!(words.contains("1 assignment moves the mid freq"), "{words}");
}

/// Every built-in face has room for every readout it shows: one row where
/// they fit at 11 px, else a row each, and a face tall enough for its
/// rows above the minimum curve, so no readout on a built-in face is cut
/// (G8).
#[test]
fn every_built_in_face_has_room_for_its_readouts() {
    let padding = loom_style::DARK.faces.well.padding;
    let row = loom_style::DARK.faces.readout_row;
    for d in loom_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        // A number line has no readouts (navigator, #947 plan, question 4).
        if face.kind != loom_core::FaceKind::ResponseCurve {
            continue;
        }
        let (width, height) = d.widget_size(&d.panel.widgets[index]);
        let rows = readout_rows(d, face, width);
        let room = f32::from(width) * loom_canvas::GRID - 2.0 * padding;
        let lines = widest_readouts(d, face);
        let shown = if rows > 1 {
            lines.clone()
        } else {
            vec![lines.join("   ")]
        };
        for line in shown.iter().filter(|line| !line.is_empty()) {
            let wide = loom_canvas::text_width(line, LABEL_SIZE);
            assert!(wide <= room, "{}: {line:?} is {wide} wide in {room}", d.id);
        }
        let legend = legend(d, face).len().div_ceil(loom_canvas::LEGEND_COLUMNS);
        let curve = f32::from(height) * loom_canvas::GRID
            - f32::from(rows) * row
            - legend as f32 * loom_style::DARK.faces.legend.row;
        assert!(
            curve >= loom_style::DARK.faces.min.response_curve[1],
            "{}: {curve}",
            d.id
        );
    }
}

/// A taps face counts the readouts it shows together, Time or Note with
/// Feedback on the Delay, at their widest short forms: on its panel they
/// share one row, and at 120 px wide each takes its own, so Feedback is
/// never cut after Note. The rows follow the width the face is drawn at,
/// so a face a designed panel makes narrow takes them too. Two rows need
/// one row's height more, so at 120 × 75 px the Delay leaves them out and
/// at 120 × 90 shows both (module-faces.md, The taps face, Readouts).
#[test]
fn a_taps_face_has_a_row_for_each_readout_that_does_not_share_one() {
    let padding = loom_style::DARK.faces.well.padding;
    for d in loom_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        if face.kind != loom_core::FaceKind::Taps {
            continue;
        }
        let (width, _) = d.widget_size(&d.panel.widgets[index]);
        let lines = widest_readouts(d, face);
        let room = f32::from(width) * loom_canvas::GRID - 2.0 * padding;
        assert_eq!(readout_rows(d, face, width), 1, "{}: {lines:?}", d.id);
        let line = lines.join("   ");
        assert!(loom_canvas::text_width(&line, LABEL_SIZE) <= room, "{}: {line:?}", d.id);
    }
    let delay = &loom_modules::fx::delay::DELAY;
    let face = delay.face().expect("the Delay's face").1;
    let lines = widest_readouts(delay, face);
    assert_eq!(lines.len(), 2, "Note length or Time, and Feedback: {lines:?}");
    assert!(
        lines[0].starts_with("Note length ") && lines[0].ends_with(", held"),
        "{lines:?}"
    );
    assert!(lines[1].starts_with("Feedback "), "{lines:?}");
    // The worst case, "Note length 2 bars dotted, held", is wider than a
    // row at 120 px, so it wraps between its label and its value: two rows
    // for it and one for Feedback (module-faces.md, The taps face,
    // Readouts). Its label and its value each fit a row, so nothing is cut.
    assert_eq!(lines[0], "Note length 2 bars dotted, held");
    assert_eq!(readout_rows(delay, face, 8), 3);
    let narrow = 8.0 * loom_canvas::GRID - 2.0 * padding;
    let (label, value) = lines[0].split_at("Note length".len());
    for part in [label, value.trim_start(), lines[1].as_str()] {
        let wide = loom_canvas::text_width(part, LABEL_SIZE);
        assert!(wide <= narrow, "{part:?} is {wide} wide in {narrow}");
    }
    // The view at the panel's own size, drawn at 120 px wide, as a
    // designed panel gives it: the rows follow the drawn width, and the
    // readouts show only where the picture keeps at least its own minimum
    // height over them.
    let (index, _) = delay.face().expect("the Delay's face");
    let (width, height) = delay.widget_size(&delay.panel.widgets[index]);
    let view = view(delay, face, width, height, &delay.default_params());
    let grid = loom_canvas::GRID;
    let row = loom_style::DARK.faces.readout_row;
    let [_, picture] = loom_style::DARK.faces.min.taps;
    let mut seen = false;
    for rows in 4..=12 {
        let rect = loom_ui_core::Rect::new(
            loom_ui_core::Point::ORIGIN,
            loom_ui_core::Size::new(8.0 * grid, rows as f32 * grid),
        );
        let layout = loom_canvas::FaceLayout::new(rect, &view);
        let height = layout.readouts.map_or(0.0, |r| r.height);
        assert!(height == 0.0 || height == 3.0 * row, "{rows} rows: {height}");
        if height > 0.0 {
            seen = true;
            assert!(
                rect.height - height >= picture,
                "{rows} rows: the picture keeps {picture} px"
            );
        }
    }
    assert!(seen, "some height shows all three rows");
}

/// A handle axis's slider node lies at its handle: its bounds are the
/// handle's target, inside the face, not the face's whole area
/// (module-faces.md, Its accessibility nodes).
#[test]
fn a_sliders_bounds_are_its_handles_target() {
    let mut ui = Ui::open("subtractive.ron");
    let face_id = tile_id(SVF_TILE).with("face");
    let tree = ui.a11y_tree();
    let face = tree.node_by_id(&face_id).bounds().expect("the face's bounds");
    let slider = tree
        .node_by_id(&face_id.clone().with("cutoff"))
        .bounds()
        .expect("the slider's bounds");
    assert!(slider.width() < face.width() / 2.0, "{slider:?} in {face:?}");
    assert!(slider.x0 >= face.x0 && slider.x1 <= face.x1 && slider.y0 >= face.y0 && slider.y1 <= face.y1);
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == SVF_TILE).unwrap();
    assert_eq!(tile.widgets[0].handles.len(), 1, "one handle's target in the snapshot");
}

/// Spectrum's words: the peak in the face's fixed formats, "Silent." with
/// none, and the drawing's settings only while each is on
/// (module-faces.md, Spectrum's face).
#[test]
fn spectrum_says_its_peak_or_silent() {
    assert_eq!(
        spectrum_words(Some([220.0, -12.3]), false, false),
        ["Peak at 220 Hz, minus 12 dB."]
    );
    assert_eq!(
        spectrum_words(Some([1_234.0, 0.2]), false, false),
        ["Peak at 1.2 kHz, 0 dB."]
    );
    assert_eq!(
        spectrum_words(None, true, true),
        ["Silent.", "Tilt 4.5 dB per octave.", "Hold on."]
    );
}

/// A face's picture is cached on its parameters, its patched outputs, and
/// the sample rate: the key moves with each, and with none of them it
/// stays, so a refresh samples no curve again.
#[test]
fn a_faces_picture_is_cached_on_what_it_draws_from() {
    let (mut controller, svf) = one("loom.filter.multimode");
    let node = controller.graph().node(svf).unwrap();
    let d = node.descriptor;
    let none = |_: &str| false;
    let key = value_key(d, node, 48_000.0, &none);
    assert_eq!(value_key(d, node, 48_000.0, &none), key, "nothing changed");
    assert_ne!(value_key(d, node, 44_100.0, &none), key, "the rate");
    assert_ne!(
        value_key(d, node, 48_000.0, &|o: &str| o == "band_pass"),
        key,
        "a patched output"
    );
    controller.set_param_named(svf, "cutoff", 400.0).unwrap();
    let node = controller.graph().node(svf).unwrap();
    assert_ne!(value_key(d, node, 48_000.0, &none), key, "a parameter");
    assert_eq!(
        value(d, face_of(node), node, 48_000.0, TEMPO, &none).key,
        value_key(d, node, 48_000.0, &none)
    );
}

/// Tab from a tile's last followed port lands on its face, and Tab again on
/// its first control, on SVF and on EQ (module-faces.md, A face as a focus
/// stop).
#[test]
fn tab_from_the_last_port_lands_on_the_face_then_the_first_control() {
    for eq in [false, true] {
        let mut ui = Ui::open("subtractive.ron");
        let id = if eq { with_eq(&mut ui) } else { SVF_TILE };
        let outputs = ui.app().session.scene.module(id).unwrap().outputs.len();
        ui.app_mut().session.selection = [id].into_iter().collect();
        let port = loom_canvas::PortRef {
            module: id,
            output: true,
            index: outputs - 1,
        };
        let tile = tile_id(id).with("output").with(
            ui.app()
                .session
                .controller
                .graph()
                .node(ModuleId(id))
                .unwrap()
                .descriptor
                .outputs[outputs - 1]
                .name,
        );
        // A screen reader's Focus on the port follows it, and the keys
        // reach it: the outline's `]` does the same.
        ui.a11y_action(&tile, accesskit::Action::Focus);
        ui.app_mut().focus_by_key = true;
        let _ = ui.redraw();
        assert_eq!(ui.app().focused_port(), Some(port), "eq {eq}");
        ui.tap(Key::Tab, Modifiers::NONE);
        assert_eq!(ui.app().a11y.focus(), Some((id, 0)), "the face, eq {eq}");
        ui.tap(Key::Tab, Modifiers::NONE);
        assert_eq!(ui.app().a11y.focus(), Some((id, 1)), "the first control, eq {eq}");
    }
}

/// A screen reader's Focus on a face moves the canvas's focus there.
#[test]
fn a_screen_readers_focus_on_a_face_focuses_it() {
    let mut ui = Ui::open("subtractive.ron");
    ui.a11y_action(&tile_id(SVF_TILE).with("face"), accesskit::Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.app().a11y.focus(), Some((SVF_TILE, 0)));
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&tile_id(SVF_TILE).with("face")));
}

/// With the face focused, Home is the canvas's: it frames the patch, as
/// from a focused knob (module-faces.md, The response curve's handle).
#[test]
fn home_on_a_focused_face_frames_the_patch() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().session.selection = [SVF_TILE].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((SVF_TILE, 0)));
    let _ = ui.redraw();
    let messages = ui.tap(Key::Home, Modifiers::NONE);
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, crate::Message::Canvas(loom_canvas::CanvasEvent::Camera(_)))),
        "Home framed the patch: {messages:?}"
    );
    assert_eq!(ui.app().a11y.focus(), Some((SVF_TILE, 0)), "the face keeps its focus");
}

/// S's reading goes at the next message; S with a port or a tile focused
/// posts nothing; and the snapshot reports the reading's kind as `reading`
/// (module-faces.md, Reading a face's whole state).
#[test]
fn a_reading_goes_at_the_next_message_and_only_a_face_reads() {
    let mut ui = Ui::open("subtractive.ron");
    let s = || key_press(Key::Character('s'), Modifiers::NONE, Some("s"), false);
    ui.app_mut().session.selection = [SVF_TILE].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((SVF_TILE, 0)));
    let _ = ui.redraw();
    ui.step(&[s()]);
    let snapshot = serde_json::to_value(ui.app().ui_snapshot()).unwrap();
    assert_eq!(snapshot["status_severity"], "reading");
    ui.app_mut().alerts.say("Saved");
    assert_eq!(ui.app().alerts.reading(), None, "the next message replaces it");
    // A tile, then a port, with the keys: S reads nothing.
    ui.app_mut().a11y.request_control(None);
    let _ = ui.redraw();
    ui.step(&[s()]);
    assert_eq!(ui.app().alerts.severity(), crate::alerts::Severity::Normal, "a tile");
    ui.a11y_action(
        &tile_id(SVF_TILE).with("output").with("low_pass"),
        accesskit::Action::Focus,
    );
    let _ = ui.redraw();
    ui.step(&[s()]);
    assert_eq!(ui.app().alerts.severity(), crate::alerts::Severity::Normal, "a port");
}

/// The spoken line of each of the six faces: its name with its mode, the
/// responses drawn where the module has several outputs, and its settings
/// in the knobs' words; Spectrum's peak, or Silent (module-faces.md, the
/// archetype table, rule 2).
#[test]
fn each_face_says_its_line() {
    let mut app = crate::tests::app();
    let mut add = |kind: &str| app.session.controller.add_module(kind).unwrap();
    let svf = add("loom.filter.multimode");
    let one_pole = add("loom.filter.one-pole");
    let ladder = add("loom.filter.ladder");
    let eq = add("loom.filter.eq");
    let crossover = add("loom.filter.crossover");
    let spectrum = add("loom.display.spectrum");
    app.commit();
    let line = |id: ModuleId| app.face_line(id.0, 0).expect("a face");
    assert_eq!(
        line(svf),
        "SVF response curve. Low-pass. Cutoff 1.0 kHz, resonance 0.20."
    );
    assert_eq!(line(one_pole), "One-Pole response curve. Low-pass. Cutoff 1.0 kHz.");
    assert_eq!(
        line(ladder),
        "Ladder response curve, 24 dB slope. Cutoff 1.0 kHz, resonance 0.20."
    );
    assert!(line(eq).starts_with("EQ response curve. Low cut "), "{}", line(eq));
    assert!(
        line(crossover)
            == "Crossover response curve, Three bands. Low, mid, and high. Low split 200 Hz, high split 2.0 kHz.",
        "{}",
        line(crossover)
    );
    assert_eq!(line(spectrum), "Spectrum response curve. Silent.");
}

/// A face that reads no display value, EQ's, has its band moved by an
/// assignment on each live frame, with no light reading and no full
/// refresh (module-faces.md, The band).
#[test]
fn an_assignment_moves_a_faces_band_on_each_live_frame() {
    use crate::Message;
    use loom_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let eq = c.add_module("loom.filter.eq").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "rate", 2.0).unwrap();
    c.add_assignment_named(lfo, "out", eq, "mid_freq", 0.5).unwrap();
    app.commit();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![eq.0])));
    let mut bands = Vec::new();
    for _ in 0..8 {
        app.process(2_400);
        let _ = app.send(Message::LiveFrame);
        bands.push(app.session.values.band(eq.0, 0, "mid_freq"));
    }
    assert!(bands.iter().all(Option::is_some), "a band on every frame: {bands:?}");
    assert!(bands.windows(2).any(|pair| pair[0] != pair[1]), "it follows the LFO");
    // Its moving end is the frequency the assignment gives, in Hz, not the
    // knob position `Controller::modulated` reads.
    let node = app.session.controller.graph().node(eq).unwrap();
    let hz = modulated_hz(&app.session.controller, eq, node, eq_param(&app, eq, "mid_freq")).unwrap();
    let [_, to] = bands.last().copied().flatten().unwrap();
    assert!((to - axis_position(hz)).abs() < 1e-3, "{to} against {hz} Hz");
}

/// With reduced motion on, a modulated knob's live dot and a face's band
/// move only at 250 ms boundaries under an LFO at 8 Hz, each showing its
/// value there, and the band covers the last second's range, so it holds
/// the LFO's sweep as a still shape (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_a_live_dot_and_a_band_step_every_250_ms() {
    use crate::Message;
    use crate::preferences::ReducedMotion;
    use loom_canvas::CanvasEvent;
    use std::time::{Duration, Instant};
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let eq = c.add_module("loom.filter.eq").unwrap();
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "rate", 8.0).unwrap();
    c.add_assignment_named(lfo, "out", eq, "mid_freq", 0.5).unwrap();
    c.add_assignment_named(lfo, "out", svf, "resonance", 0.5).unwrap();
    app.commit();
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    assert!(app.motion_reduced());
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![eq.0, svf.0])));
    let knob = svf_widget(&app, svf, "resonance");
    let frame = Duration::from_millis(33);
    let samples = (48_000.0 * 0.033) as usize;
    let (mut dots, mut bands, mut used) = (Vec::new(), Vec::new(), Vec::new());
    for n in 0..60_u64 {
        app.process(samples);
        let _ = app.send(Message::LiveFrame);
        let ms = n * 33;
        let dot = app.session.values.get(svf.0, knob).and_then(|v| v.live);
        if dots.last().is_none_or(|(_, last)| *last != dot) {
            dots.push((ms, dot));
        }
        let band = app.session.values.band(eq.0, 0, "mid_freq");
        if bands.last().is_none_or(|(_, last)| *last != band) {
            bands.push((ms, band));
        }
        let mid = eq_param(&app, eq, "mid_freq");
        let node = app.session.controller.graph().node(eq).unwrap();
        used.push(modulated_hz(&app.session.controller, eq, node, mid).unwrap_or(0.0));
        app.clock.advance(frame);
    }
    assert!(
        dots.len() <= 9 && dots.len() >= 4,
        "steps four times a second: {dots:?}"
    );
    for (ms, _) in &dots[1..] {
        assert!(ms % 250 < 33, "a dot moves only at a boundary, at {ms} ms");
    }
    assert!(
        bands.len() <= 9,
        "the band steps at most four times a second: {bands:?}"
    );
    for (ms, _) in &bands[1..] {
        assert!(ms % 250 < 33, "the band moves only as a quarter ends, at {ms} ms");
    }
    let [from, to] = bands.last().and_then(|(_, band)| *band).expect("a band");
    let second = &used[20..52];
    let low = axis_position(second.iter().copied().fold(f32::MAX, f32::min));
    let high = axis_position(second.iter().copied().fold(f32::MIN, f32::max));
    assert!(
        from.min(to) <= low + 0.02 && from.max(to) >= high - 0.02,
        "the band {from} to {to} holds the sweep {low} to {high}"
    );
}

/// Lights that arrive between two 250 ms boundaries refresh every value,
/// and a modulated knob's live dot still keeps to the boundaries
/// (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_lights_between_steps_leave_the_live_dot() {
    use crate::Message;
    use crate::preferences::ReducedMotion;
    use std::time::{Duration, Instant};
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "rate", 8.0).unwrap();
    c.add_assignment_named(lfo, "out", svf, "resonance", 0.5).unwrap();
    app.commit();
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    let knob = svf_widget(&app, svf, "resonance");
    let mut dots = Vec::new();
    for n in 0..60_u64 {
        app.process(1_584);
        let _ = app.send(Message::LiveFrame);
        let _ = app.send(Message::Lights(Vec::new().into()));
        let dot = app.session.values.get(svf.0, knob).and_then(|v| v.live);
        if dots.last().is_none_or(|(_, last)| *last != dot) {
            dots.push((n * 33, dot));
        }
        app.clock.advance(Duration::from_millis(33));
    }
    assert!(dots.len() >= 4, "the dot still moves: {dots:?}");
    for (ms, _) in &dots[1..] {
        assert!(ms % 250 < 33, "a dot moves only at a boundary, at {ms} ms");
    }
}

/// With reduced motion on, a new engine's live dot shows none until that
/// engine has run, and then its own value, never one held from the engine
/// before it.
#[test]
fn with_reduced_motion_a_new_engine_shows_no_held_dot() {
    use crate::Message;
    use crate::preferences::ReducedMotion;
    use std::time::Instant;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let source = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(source, "value", 0.2).unwrap();
    c.add_assignment_named(source, "out", svf, "resonance", 0.5).unwrap();
    app.commit();
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    let knob = svf_widget(&app, svf, "resonance");
    app.process(4_800);
    let _ = app.send(Message::LiveFrame);
    let dot = |app: &crate::App| app.session.values.get(svf.0, knob).and_then(|v| v.live);
    let old = dot(&app).expect("a dot");

    app.session.controller.set_param_named(source, "value", 0.8).unwrap();
    let rate = app.session.engine.stream.sample_rate();
    app.session.engine.stream.prepare(rate);
    app.keep_engine_idle();
    assert_eq!(dot(&app), None, "this engine has not run");
    app.process(4_800);
    let _ = app.send(Message::Lights(Vec::new().into()));
    let new = dot(&app).expect("a dot again");
    let param = app
        .session
        .controller
        .graph()
        .node(svf)
        .unwrap()
        .descriptor
        .param_index("resonance")
        .unwrap();
    assert_eq!(Some(new), app.session.controller.modulated(svf, param));
    assert!(new > old, "its own value: {new} after {old}");
}

/// A new engine that has run before the first refresh, as a device's may
/// before the app draws again, has a live value at once. So only its number
/// tells that a held position is another engine's (module-faces.md, Reduced
/// motion).
#[test]
fn with_reduced_motion_a_new_engine_that_ran_first_shows_its_own_dot() {
    use crate::Message;
    use crate::preferences::ReducedMotion;
    use std::time::Instant;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let svf = c.add_module("loom.filter.multimode").unwrap();
    let source = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(source, "value", 0.2).unwrap();
    c.add_assignment_named(source, "out", svf, "resonance", 0.5).unwrap();
    app.commit();
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    let knob = svf_widget(&app, svf, "resonance");
    app.process(4_800);
    let _ = app.send(Message::LiveFrame);
    let dot = |app: &crate::App| app.session.values.get(svf.0, knob).and_then(|v| v.live);
    let old = dot(&app).expect("a dot");

    // As `App::play` does: the new engine takes its number, and its stream
    // plays before the refresh. The clock does not move.
    app.session.controller.set_param_named(source, "value", 0.8).unwrap();
    let config = *app.session.controller.config();
    let mut parts = app.session.controller.stage_rebuild(config).unwrap();
    parts.commit_initial().unwrap();
    let (mut left, mut right) = ([0.0; 480], [0.0; 480]);
    for _ in 0..10 {
        parts.engine.process(&mut left, &mut right);
    }
    app.generation += 1;
    app.session.controller = parts.controller;
    let rate = app.session.engine.stream.sample_rate();
    app.session.engine.stream.prepare(rate);
    app.session.engine.stream.keep_idle(parts.engine);
    app.refresh_values();
    let c = &app.session.controller;
    let param = c
        .graph()
        .node(svf)
        .unwrap()
        .descriptor
        .param_index("resonance")
        .unwrap();
    let new = dot(&app).expect("a dot");
    assert_eq!(Some(new), c.modulated(svf, param));
    assert!(new > old, "its own value: {new} after {old}");
}

/// The index of the SVF widget bound to `name`.
fn svf_widget(app: &crate::App, svf: ModuleId, name: &str) -> usize {
    let d = app.session.controller.graph().node(svf).unwrap().descriptor;
    d.panel.widgets.iter().position(|w| w.binds(name)).unwrap()
}

/// The index of EQ's parameter `name`.
fn eq_param(app: &crate::App, eq: ModuleId, name: &str) -> usize {
    let d = app.session.controller.graph().node(eq).unwrap().descriptor;
    d.param_index(name).unwrap()
}

/// Every display of every module is large enough, at the size its module
/// gives it, for its picture to keep more than half of its height over its
/// age, and for an XY square of at least four grid units. A tile never gets
/// smaller than that size (panels.md, Resizable tiles); a designed panel
/// may, and a display too small for the row has none (module-faces.md, The
/// age row).
#[test]
fn every_display_keeps_its_picture_over_its_age() {
    let mut seen = 0;
    for d in crate::registry(true).iter() {
        for widget in d.panel.widgets {
            let (width, height) = d.widget_size(widget);
            let face = d.face().filter(|(_, face)| face.measured_output().is_some());
            let kind = match widget.kind {
                WidgetKind::Scope => loom_canvas::WidgetViewKind::Scope {
                    signal: loom_style::SignalRole::Audio,
                },
                WidgetKind::LevelHistory => loom_canvas::WidgetViewKind::LevelHistory,
                WidgetKind::Spectrum => loom_canvas::WidgetViewKind::Spectrum,
                WidgetKind::XyScope { .. } => loom_canvas::WidgetViewKind::XyScope,
                WidgetKind::Face { .. } if face.is_some() => {
                    let (_, face) = face.unwrap();
                    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
                    loom_canvas::WidgetViewKind::Face(Box::new(view(d, face, width, height, &values)))
                }
                _ => continue,
            };
            seen += 1;
            let rect = loom_ui_core::Rect::new(
                loom_ui_core::Point::ORIGIN,
                loom_ui_core::Size::new(
                    f32::from(width) * loom_canvas::GRID,
                    f32::from(height) * loom_canvas::GRID,
                ),
            );
            let whole = loom_canvas::trace_draw_area(rect, &kind, false);
            let aged = loom_canvas::trace_draw_area(rect, &kind, true);
            assert!(aged.height < whole.height, "{}: it has the row", d.id);
            assert!(aged.height > whole.height * 0.5, "{}: {aged:?} of {whole:?}", d.id);
            if kind == loom_canvas::WidgetViewKind::XyScope {
                assert!(aged.width >= 4.0 * loom_canvas::GRID, "{}: {aged:?}", d.id);
            }
        }
    }
    assert!(seen >= 5, "{seen}");
}

/// With reduced motion on, the scope, the level history, the XY Scope, the
/// Spectrum widget, and Spectrum's face each show "1 s ago"; a display's
/// description holds the age and why after its values, and a face's before
/// its closing sentence; Off takes them away at once (module-faces.md,
/// Reduced motion, The age label says why).
#[test]
fn with_reduced_motion_each_snapshot_says_its_age_and_why() {
    use crate::preferences::ReducedMotion;
    use loom_canvas::{CanvasEvent, Trace};
    let mut ui = Ui::open("subtractive.ron");
    let mut add = |kind: &str| ui.app_mut().session.controller.add_module(kind).unwrap();
    let scope = add("loom.display.scope");
    let meter = add("loom.display.meter");
    let xy = add("loom.display.xy");
    let spectrum = add("loom.display.spectrum");
    // The level history shows in the meter's second view.
    ui.app_mut()
        .session
        .controller
        .set_param_named(meter, "view", 1.0)
        .unwrap();
    ui.app_mut().commit();
    let shown = vec![scope.0, meter.0, xy.0, spectrum.0];
    ui.send(crate::Message::Canvas(CanvasEvent::VisibleDisplays(shown.clone())));
    let ages = |ui: &Ui| -> Vec<(u32, String)> {
        ui.app()
            .ui_snapshot()
            .tiles
            .iter()
            .filter(|tile| shown.contains(&tile.id))
            .flat_map(|tile| {
                tile.widgets
                    .iter()
                    .filter_map(|w| w.age.clone().map(|age| (tile.id, age)))
            })
            .collect()
    };
    assert!(ages(&ui).is_empty(), "full motion: no label");
    let choose = |ui: &mut Ui, choice| {
        ui.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
            choice,
        )));
    };
    choose(&mut ui, ReducedMotion::On);
    let labelled: std::collections::BTreeSet<u32> = ages(&ui).into_iter().map(|(id, _)| id).collect();
    assert_eq!(
        labelled,
        shown.iter().copied().collect(),
        "each of the four, and the face"
    );
    assert!(ages(&ui).iter().all(|(_, age)| age == Trace::SNAPSHOT_AGE));

    let face = ui.app().session.values.face_text(spectrum.0, 0).unwrap().to_string();
    let why = format!("{}. {}", Trace::SNAPSHOT_AGE, Trace::REDUCED_MOTION);
    assert!(face.ends_with(&format!("{why} {PRESS_S}")), "{face}");
    let tree = ui.a11y_tree();
    for display in [scope, meter, xy] {
        let mut nodes = Vec::new();
        all(tree.node_by_id(&tile_id(display.0)), &mut nodes);
        assert!(
            nodes
                .iter()
                .any(|node| node.description().is_some_and(|words| words.ends_with(&why))),
            "module {} says its age and why after its values",
            display.0
        );
    }
    let face_words = tree
        .node_by_id(&tile_id(spectrum.0).with("face"))
        .description()
        .unwrap_or_default();
    assert!(face_words.ends_with(&format!("{why} {PRESS_S}")), "{face_words}");

    choose(&mut ui, ReducedMotion::Off);
    assert!(ages(&ui).is_empty(), "Off applies at once");
    let face = ui.app().session.values.face_text(spectrum.0, 0).unwrap().to_string();
    assert!(!face.contains(Trace::REDUCED_MOTION), "{face}");
}

/// A face is a group in the tree with or without handles, as Spectrum's
/// has none, and each handle axis is a slider whose step is its knob
/// twin's (module-faces.md, Its accessibility nodes).
#[test]
fn a_face_is_a_group_with_or_without_handles_and_a_slider_steps_as_its_twin() {
    let mut ui = Ui::open("subtractive.ron");
    let spectrum = ui
        .app_mut()
        .session
        .controller
        .add_module("loom.display.spectrum")
        .unwrap();
    ui.app_mut().commit();
    let tree = ui.a11y_tree();
    let face = tree.node_by_id(&tile_id(spectrum.0).with("face"));
    assert_eq!(face.role(), accesskit::Role::Group);
    assert!(
        face.children()
            .iter()
            .all(|child| child.role() != accesskit::Role::Slider),
        "no handle, no slider"
    );
    let svf_face = tile_id(SVF_TILE).with("face");
    for param in ["cutoff", "resonance"] {
        let slider = tree.node_by_id(&svf_face.clone().with(param));
        let knob = tree.node_by_id(&tile_id(SVF_TILE).with("param").with(param));
        assert_eq!(slider.numeric_step(), knob.numeric_step(), "{param}");
        assert_eq!(slider.range(), knob.range(), "{param}");
    }
}

/// While the frame budget has any face stepped down, the status line says
/// so once, and the note goes when the last steps back up, unless another
/// message took its place (module-faces.md, rule 5).
#[test]
fn the_status_line_says_when_faces_are_simplified() {
    use crate::Message;
    use loom_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    let _ = app.send(Message::Canvas(CanvasEvent::FacesSimplified(true)));
    assert_eq!(app.alerts.status(), SIMPLIFIED_NOTE);
    let _ = app.send(Message::Canvas(CanvasEvent::FacesSimplified(false)));
    assert_eq!(app.alerts.status(), "");
    let _ = app.send(Message::Canvas(CanvasEvent::FacesSimplified(true)));
    app.alerts.say("Saved.");
    let _ = app.send(Message::Canvas(CanvasEvent::FacesSimplified(false)));
    assert_eq!(app.alerts.status(), "Saved.", "another message stays");
}

/// With reduced motion, the band runs over the last second's range and the
/// knob's frequency: a sweep on both sides of the knob is the range itself,
/// a sweep above it runs from the knob, and a still offset keeps its band
/// from the knob to the reading, as with full motion (module-faces.md, The
/// band).
#[test]
fn the_reduced_band_covers_the_range_and_the_knob() {
    let cable = BandSources {
        input: true,
        assignments: 0,
    };
    let at = |hz: f32| axis_position(hz);
    let close = |band: Option<[f32; 2]>, from: f32, to: f32| {
        let [a, b] = band.expect("a band");
        assert!((a - at(from)).abs() < 1e-4 && (b - at(to)).abs() < 1e-4, "{a} to {b}");
    };
    close(band(cable, 1_000.0, Some([600.0, 1_600.0]), HZ_48K), 600.0, 1_600.0);
    close(band(cable, 1_000.0, Some([1_200.0, 1_800.0]), HZ_48K), 1_000.0, 1_800.0);
    close(band(cable, 1_000.0, Some([400.0, 700.0]), HZ_48K), 400.0, 1_000.0);
    // A still offset: the one reading twice.
    close(band(cable, 1_000.0, Some([2_000.0, 2_000.0]), HZ_48K), 1_000.0, 2_000.0);
}

/// Every built-in face with more than one response has a legend with a slot
/// for each, in output order, whose names fit their slots, and draws at
/// most four, so each line style means one output; a face with one response
/// has none (module-faces.md, H2 and H3).
#[test]
fn every_built_in_faces_legend_has_a_slot_for_each_output() {
    let mut legends = Vec::new();
    for d in loom_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        let loom_core::FaceDraw::ResponseCurve { responses, .. } = face.draws else {
            assert!(legend(d, face).is_empty(), "{}", d.id);
            continue;
        };
        let slots = legend(d, face);
        if responses.len() < 2 {
            assert!(slots.is_empty(), "{}: one response has no legend", d.id);
            continue;
        }
        assert!(responses.len() <= 4, "{}: four line styles", d.id);
        let outputs: Vec<&str> = slots.iter().map(|slot| d.outputs[slot.output].name).collect();
        assert_eq!(outputs, responses, "{}", d.id);
        let (width, height) = d.widget_size(&d.panel.widgets[index]);
        let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let view = view(d, face, width, height, &values);
        let rect = loom_ui_core::Rect::new(
            loom_ui_core::Point::ORIGIN,
            loom_ui_core::Size::new(
                f32::from(width) * loom_canvas::GRID,
                f32::from(height) * loom_canvas::GRID,
            ),
        );
        let layout = loom_canvas::FaceLayout::new(rect, &view);
        assert!(
            layout.plot.height >= 50.0,
            "{}: the legend takes no room from the graph, {}",
            d.id,
            layout.plot.height
        );
        let tokens = loom_style::DARK.faces.legend;
        for (index, slot) in slots.iter().enumerate() {
            let room = layout.legend_slot(index).expect("its slot").width - tokens.sample - tokens.gap;
            let wide = loom_canvas::text_width(&slot.name, LABEL_SIZE);
            assert!(wide <= room, "{}: {} is {wide} wide in {room}", d.id, slot.name);
        }
        legends.push(d.id);
    }
    legends.sort_unstable();
    assert_eq!(
        legends,
        ["loom.filter.crossover", "loom.filter.multimode", "loom.filter.one-pole"]
    );
}

/// A frequency reads the same on a knob and on its face, in one format:
/// "600 Hz" below 1 kHz and "1.2 kHz" above, across SVF, Ladder, One-Pole,
/// EQ, and Crossover (module-faces.md, rule 8; G8, G17).
#[test]
fn a_knob_and_its_face_say_a_frequency_alike() {
    let mut app = crate::tests::app();
    let kinds = [
        "loom.filter.multimode",
        "loom.filter.ladder",
        "loom.filter.one-pole",
        "loom.filter.eq",
        "loom.filter.crossover",
    ];
    let ids: Vec<ModuleId> = kinds
        .iter()
        .map(|kind| app.session.controller.add_module(kind).unwrap())
        .collect();
    app.commit();
    let mut checked = 0;
    for id in ids {
        let node = app.session.controller.graph().node(id).unwrap();
        let d = node.descriptor;
        let (face_index, face) = d.face().expect("a face");
        let readouts = &app
            .session
            .values
            .get(id.0, face_index)
            .and_then(|value| value.face.as_ref())
            .expect("the face's value")
            .readouts;
        for (axis, param) in face.handle_params().enumerate() {
            let spec = &d.params[d.param_index(param).unwrap()];
            if spec.unit != "Hz" {
                continue;
            }
            let twin = d.panel.widgets.iter().position(|w| w.is_twin_of(param)).unwrap();
            let knob = &app.session.values.get(id.0, twin).unwrap().text;
            assert_eq!(&readouts[axis].1, knob, "{}: {param}", d.id);
            assert!(
                knob.ends_with(" kHz") || knob.ends_with(" Hz") && !knob.contains('.'),
                "{}: {knob}",
                d.id
            );
            checked += 1;
        }
    }
    assert!(checked >= 9, "every Hz handle of the five: {checked}");
}

/// A clock for the timed frame: each read 4 ms after the last, so a
/// canvas prepare between two reads takes 4 ms.
fn four_ms_clock() -> std::time::Instant {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    static READS: AtomicU32 = AtomicU32::new(0);
    let reads = READS.fetch_add(1, Ordering::Relaxed);
    *START.get_or_init(std::time::Instant::now) + std::time::Duration::from_millis(4) * reads
}

/// The shell's time for a canvas frame reaches the frame budget: a frame
/// the window shows, timed by the clock the shell hands down, is in the
/// canvas's next moment, and the budget learns a unit's cost from it and
/// the units that frame built (ui-layer.md, section 3, rule 9).
#[test]
fn the_shells_frame_time_reaches_the_frame_budget() {
    let mut ui = Ui::open("subtractive.ron");
    assert_eq!(ui.canvas_parts().0.unit_cost(), None, "no frame timed yet");
    if !ui.draw_timed(four_ms_clock) {
        eprintln!("skipped: no GPU adapter");
        return;
    }
    let built = ui.canvas_parts().1.built();
    assert!(built > 0, "the first frame builds everything");
    // Any event the canvas hears carries the moment.
    let centre = ui.canvas().bounds.center();
    ui.move_to(centre);
    let cost = ui.canvas_parts().0.unit_cost().expect("a unit's cost");
    let expected = std::time::Duration::from_millis(4) / built;
    assert!(
        cost.abs_diff(expected) < std::time::Duration::from_nanos(2),
        "{cost:?} against {expected:?}"
    );
}

/// The window point of a world point on the canvas, as the window shows it.
pub(super) fn on_screen(ui: &mut Ui, world: loom_ui_core::Point) -> loom_ui_core::Point {
    let view = ui.canvas();
    let at = view.camera.to_screen(world);
    loom_ui_core::Point::new(view.bounds.x + at.x, view.bounds.y + at.y)
}

/// The example patch at 100%, the Full step, where a face's handle takes a
/// press, with the pointer over SVF's face.
fn svf_at_full() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == SVF_TILE).expect("the SVF tile");
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).expect("the face");
    let bounds = face.bounds.expect("the face's bounds");
    let centre = on_screen(
        &mut ui,
        loom_ui_core::Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    );
    ui.move_to(centre);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    // The shortcut key comes up, as it does on a keyboard: a drag with it
    // held would expose the handle's parameters (panels.md, Expose by drag).
    ui.hold(Modifiers::NONE);
    assert_eq!(ui.canvas().camera.zoom, 1.0, "at 100%");
    ui
}

/// The SVF tile's face handle, as its target's centre, and its tile's place.
fn svf_handle(ui: &mut Ui) -> (loom_ui_core::Point, (f32, f32)) {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == SVF_TILE).expect("the SVF tile");
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).expect("the face");
    let target = face.handles[0];
    let centre = loom_ui_core::Point::new(target.x + target.width / 2.0, target.y + target.height / 2.0);
    let place = ui.app().session.positions[&SVF_TILE];
    (on_screen(ui, centre), place)
}

/// A drag on SVF's handle moves its twins, the cutoff and the resonance, by
/// their mappings, and not the tile (module-faces.md, How a handle moves;
/// headless `Ui` test on SVF).
#[test]
fn a_drag_on_svfs_handle_moves_its_twins_and_not_the_tile() {
    let mut ui = svf_at_full();
    let svf = ModuleId(SVF_TILE);
    let param = |ui: &Ui, name: &str| {
        let node = ui.app().session.controller.graph().node(svf).unwrap();
        node.params[node.descriptor.param_index(name).unwrap()]
    };
    let (cutoff, resonance) = (param(&ui, "cutoff"), param(&ui, "resonance"));
    let (handle, place) = svf_handle(&mut ui);
    ui.drag(handle, loom_ui_core::Point::new(handle.x + 40.0, handle.y - 30.0), 8);
    assert!(param(&ui, "cutoff") > cutoff, "right raises the cutoff");
    assert!(param(&ui, "resonance") > resonance, "up raises the resonance");
    assert_eq!(ui.app().session.positions[&SVF_TILE], place, "the tile stays");
}

/// A drag on SVF's face away from its handle moves the tile and no
/// parameter (module-faces.md, A face as a focus stop).
#[test]
fn a_drag_on_svfs_face_away_from_the_handle_moves_the_tile() {
    let mut ui = svf_at_full();
    let svf = ModuleId(SVF_TILE);
    let before = ui.app().session.controller.graph().node(svf).unwrap().params.clone();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == SVF_TILE).unwrap();
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).unwrap();
    let bounds = face.bounds.expect("the face's bounds");
    // The face's left edge, inside, at its middle: far from the handle.
    let world = loom_ui_core::Point::new(bounds.x + 12.0, bounds.y + bounds.height / 2.0);
    let (handle, place) = svf_handle(&mut ui);
    let from = on_screen(&mut ui, world);
    assert!((from.x - handle.x).abs() > 40.0, "away from the handle");
    ui.drag(from, loom_ui_core::Point::new(from.x + 60.0, from.y + 20.0), 8);
    assert_ne!(ui.app().session.positions[&SVF_TILE], place, "the tile moved");
    let after = &ui.app().session.controller.graph().node(svf).unwrap().params;
    assert_eq!(&before, after, "no parameter moved");
}

/// The band's sentence says a unit both ends share once, after the second,
/// and keeps each end's own unit when they differ (module-faces.md, The
/// band).
#[test]
fn a_shared_unit_is_said_once() {
    assert_eq!(span_words("1.2 kHz", "1.8 kHz"), "1.2 to 1.8 kHz");
    assert_eq!(span_words("200 ms", "340 ms"), "200 to 340 ms");
    assert_eq!(span_words("800 Hz", "1.2 kHz"), "800 Hz to 1.2 kHz");
    assert_eq!(span_words("375 ms", "1.5 s"), "375 ms to 1.5 s");
    assert_eq!(span_words("0.25", "0.50"), "0.25 to 0.50");
}

/// A face's readout says a percent as the knob does, at every value of
/// every built-in percent parameter: 0.055 is "5%" on both, and a small
/// negative value is "0%", never "-0%" (module-faces.md, rule 8).
#[test]
fn a_percent_readout_reads_as_its_knob() {
    for d in loom_modules::registry().iter() {
        for spec in d.params.iter().filter(|spec| spec.options.percent) {
            for value in [0.055_f32, 0.125, 0.335, -0.001, spec.min, spec.max, spec.default] {
                let knob = crate::param::format(spec, value);
                assert_eq!(value_words(spec, value), knob, "{}.{} at {value}", d.id, spec.name);
            }
        }
    }
    let delay = &loom_modules::fx::delay::DELAY;
    let feedback = &delay.params[delay.param_index("feedback").expect("the Delay's feedback")];
    assert_eq!(value_words(feedback, 0.055), "5%");
    assert_eq!(value_words(feedback, -0.001), "0%");
}
