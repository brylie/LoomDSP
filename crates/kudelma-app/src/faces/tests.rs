//! Tests for the faces in the app: names, curves, handle places, the
//! spoken line, and the band (module-faces.md).

use super::*;
use band::{BandAxis, span_words};
use kudelma_core::{Controller, EngineConfig, input, output, param, param_index};

/// The frequency axis at 48 kHz.
const HZ_48K: BandAxis = BandAxis::Hz { sample_rate: 48_000.0 };

/// The tempo a face is built at in these tests: the transport's default.
pub(super) const TEMPO: kudelma_core::Tempo = kudelma_core::Tempo {
    bpm: 120.0,
    quarters_per_bar: 4.0,
};

mod drag;
mod frequency_marks;
mod modulated_count;
mod readouts;
mod snapshot_age;

/// A controller with one module of `id`, and its module ID.
pub(super) fn one(id: &'static kudelma_core::ModuleDescriptor) -> (Controller, ModuleId) {
    let parts = kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(48_000.0));
    let mut controller = parts.controller;
    let module = controller.add_module(id).unwrap();
    controller.commit().unwrap();
    (controller, module)
}

/// The face of `node`'s module.
pub(super) fn face_of(node: &Node) -> &'static FaceSpec {
    node.descriptor.face().expect("a face").1
}

/// A face's name is its module, its kind, and its mode, and no value: a
/// parameter that moves never renames it (module-faces.md, rule 2).
#[test]
fn a_faces_name_is_stable_and_names_its_mode() {
    let (mut controller, ladder) = one(&filter::LADDER);
    let node = controller.graph().node(ladder).unwrap();
    let d = node.descriptor;
    assert_eq!(
        name(d, face_of(node), &node.params),
        "Ladder response curve, 24 dB slope"
    );
    controller.set(ladder, param!(filter::LADDER, "cutoff"), 300.0).unwrap();
    let node = controller.graph().node(ladder).unwrap();
    assert_eq!(
        name(d, face_of(node), &node.params),
        "Ladder response curve, 24 dB slope"
    );
    controller.set(ladder, param!(filter::LADDER, "slope"), 0.0).unwrap();
    let node = controller.graph().node(ladder).unwrap();
    assert_eq!(
        name(d, face_of(node), &node.params),
        "Ladder response curve, 12 dB slope"
    );
    let (controller, svf) = one(&filter::SVF);
    let node = controller.graph().node(svf).unwrap();
    assert_eq!(
        name(node.descriptor, face_of(node), &node.params),
        "Multimode Filter response curve"
    );
}

/// Multimode Filter draws each patched output's response, and the low-pass when none is
/// patched; its spoken line names every response drawn, then the settings
/// in the knobs' words (module-faces.md, Multimode Filter's responses; G8).
#[test]
fn svf_draws_its_patched_responses_and_says_them() {
    let (controller, svf) = one(&filter::SVF);
    let node = controller.graph().node(svf).unwrap();
    let d = node.descriptor;
    let face = face_of(node);
    let none = value(d, face, node, 48_000.0, TEMPO, &|_| false);
    assert_eq!(none.curves.len(), 1);
    assert_eq!(none.curves[0].name, "Low-pass");
    let two = value(d, face, node, 48_000.0, TEMPO, &|port| {
        matches!(port, Port::Out("low_pass" | "band_pass"))
    });
    let names: Vec<&str> = two.curves.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Low-pass", "Band-pass"]);
    assert_eq!(two.parts[0], "Multimode Filter response curve.");
    assert_eq!(two.parts[1], "Low-pass and band-pass.");
    assert!(two.parts[2].starts_with("Cutoff "), "{:?}", two.parts);
    assert!(two.parts[2].contains(", resonance "), "{:?}", two.parts);
    assert!(!two.line.contains(" Q "), "no Q: the knob's words (G8)");
}

/// A handle's x is its frequency on the 20 Hz to 20 kHz log axis, at the
/// axis's end for Gentle Filter's 1 Hz; its y is the twin's mapping, or the
/// curve's height for a handle with no y (module-faces.md, Where the
/// handle sits).
#[test]
fn a_handle_sits_at_its_frequency_on_the_axis() {
    let (mut controller, svf) = one(&filter::SVF);
    controller.set(svf, param!(filter::SVF, "resonance"), 0.25).unwrap();
    let node = controller.graph().node(svf).unwrap();
    let place = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false).handles[0];
    assert!((place.x - axis_position(1_000.0)).abs() < 1e-6, "{place:?}");
    assert!(
        (place.y - 0.25).abs() < 1e-6,
        "resonance through its knob's mapping: {place:?}"
    );
    let (mut controller, one_pole) = one(&filter::ONEPOLE);
    controller
        .set(one_pole, param!(filter::ONEPOLE, "cutoff"), 1.0)
        .unwrap();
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
    for id in [&filter::SVF, &filter::LADDER] {
        let (mut controller, filter) = one(id);
        controller.set_param_named(filter, "resonance", 1.0).unwrap();
        let node = controller.graph().node(filter).unwrap();
        let value = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
        let points = &value.curves[0].points;
        if id.id == filter::SVF.id {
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
    let (mut controller, svf) = one(&filter::SVF);
    controller.set(svf, param!(filter::SVF, "cutoff"), 20_000.0).unwrap();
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
    let (mut controller, eq) = one(&eq::EQ);
    for &(param, to) in params {
        controller.set_param_named(eq, param, to).unwrap();
    }
    let node = controller.graph().node(eq).unwrap();
    value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false)
}

/// Half a curve's stroke as a height on EQ's face, or less: the graph is
/// lower than the face's box.
fn half_a_stroke() -> f32 {
    let (controller, eq) = one(&eq::EQ);
    let node = controller.graph().node(eq).unwrap();
    let widget = &node.descriptor.panel.widgets[node.descriptor.face().unwrap().0];
    let WidgetKind::Face { height, .. } = widget.kind else {
        panic!("a face")
    };
    kudelma_style::DARK.faces.curve.width * 0.5 / (f32::from(height) * kudelma_canvas::GRID)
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
    let (mut controller, crossover) = one(&filter::CROSSOVER);
    let count = |controller: &Controller| {
        let node = controller.graph().node(crossover).unwrap();
        let value = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
        value.curves[0].points.len()
    };
    // Off the even points, which have no second point at their places.
    for (split, hz) in [("low_split", 230.0), ("high_split", 2_300.0)] {
        controller.set_param_named(crossover, split, hz).unwrap();
    }
    controller
        .set(crossover, param!(filter::CROSSOVER, "bands"), 1.0)
        .unwrap();
    let three = count(&controller);
    controller
        .set(crossover, param!(filter::CROSSOVER, "bands"), 0.0)
        .unwrap();
    assert_eq!(count(&controller), three - 1);
}

/// Crossover draws every band its mode has, and with two bands no mid band
/// and no High split handle (module-faces.md, Modes).
#[test]
fn crossover_draws_the_bands_of_its_mode() {
    let (mut controller, crossover) = one(&filter::CROSSOVER);
    let node = controller.graph().node(crossover).unwrap();
    let three = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
    assert_eq!(three.curves.len(), 3);
    assert!(three.handles.iter().all(|h| h.shown));
    controller
        .set(crossover, param!(filter::CROSSOVER, "bands"), 0.0)
        .unwrap();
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
        note: false,
        assignments: 0,
    };
    let nothing = BandSources {
        input: false,
        note: false,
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
        note: false,
        assignments: 0,
    };
    let axis = BandAxis::Seconds { ends: [0.0001, 2.0] };
    let [from, to] = band(cable, 0.2, Some([0.34, 0.34]), axis).expect("a band");
    assert!((from - kudelma_canvas::log_position(0.2, [0.0001, 2.0])).abs() < 1e-6);
    assert!((to - kudelma_canvas::log_position(0.34, [0.0001, 2.0])).abs() < 1e-6);
    let [_, to] = band(cable, 0.2, Some([0.000_04, 0.000_04]), axis).expect("a band");
    assert_eq!(to, 0.0, "the 2-sample floor sits at the axis start");
    assert_eq!(band(cable, 0.2, Some([0.2, 0.2]), axis), None);
    let spec = kudelma_modules::ALL
        .iter()
        .find(|d| d.id == time::DELAY.id)
        .map(|d| d.params[param_index!(time::DELAY, "time")])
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
use kudelma_modules::{display, eq, filter, fx, lfo, math, time};
use kudelma_ui_core::{Key, Modifiers};

/// The Multimode Filter in `subtractive.ron`, whose first widget is its face.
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
    assert_eq!(node.descriptor.id, filter::SVF.id);
    let face_id = tile_id(SVF_TILE).with("face");
    let tree = ui.a11y_tree();
    let face = tree.node_by_id(&face_id);
    assert_eq!(face.role(), accesskit::Role::Group);
    assert_eq!(face.name(), Some("Multimode Filter response curve"));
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
        .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::SetControl {
            module: SVF_TILE,
            widget: 1,
            position: 0.2,
            part: kudelma_canvas::ControlPart::Main,
        }));
    let tree = ui.a11y_tree();
    let face = tree.node_by_id(&face_id);
    assert_eq!(face.name(), Some("Multimode Filter response curve"));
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
    assert!(first[0].1.starts_with("Multimode Filter response curve."), "{first:?}");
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
/// own panel at least the size that shows its readouts, and a chain face
/// at least its own minimum, and a time trace at least its own, taller
/// with a lane (module-faces.md,
/// The registry checks it: the size check lives here, beside the style
/// definition; The taps face, open point 14).
#[test]
fn every_built_in_face_is_at_least_its_minimum_size() {
    let grid = kudelma_style::DARK.canvas.tile.grid;
    // A lamp cell fits the port row it stands on.
    const { assert!(kudelma_style::DARK.faces.lamp.cell <= kudelma_canvas::ROW) };
    // A key is wider than a cell, so the name "C#" fits inside it.
    const { assert!(kudelma_style::DARK.faces.keys.width >= kudelma_style::DARK.faces.lamp.cell) };
    // A part cell fits its part's two rows, as a pair of rows stands.
    const { assert!(kudelma_style::DARK.faces.parts.height <= 2.0 * kudelma_canvas::ROW) };
    let mut faces = [0; 25];
    for d in kudelma_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        let widget = &d.panel.widgets[index];
        let (w, h) = d.widget_size(widget);
        // A lamp column stands on its ports' rows, with no panel size: each
        // cell fits its row, checked once above (module-faces.md, The lamp
        // column).
        if face.kind == kudelma_core::FaceKind::Lamps {
            faces[11] += 1;
            continue;
        }
        // So does a fork, between its ports' labels (module-faces.md, The
        // fork form).
        if face.kind == kudelma_core::FaceKind::Fork {
            faces[22] += 1;
            continue;
        }
        // And part cells, beside their parts' rows (module-faces.md, The
        // part cells).
        if face.kind == kudelma_core::FaceKind::Parts {
            faces[23] += 1;
            continue;
        }
        let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let view = view(d, face, w, h, &values);
        let notes = f32::from(view.readout_rows) * kudelma_style::DARK.faces.readout_row
            + f32::from(view.legend_rows()) * kudelma_style::DARK.faces.legend.row;
        let ([width, height], kind) = match face.kind {
            kudelma_core::FaceKind::ResponseCurve if matches!(face.draws, kudelma_core::FaceDraw::Stems(_)) => {
                (kudelma_style::DARK.faces.min.stems, 0)
            }
            kudelma_core::FaceKind::ResponseCurve => (kudelma_style::DARK.faces.min.response_curve, 0),
            kudelma_core::FaceKind::Slice => (kudelma_style::DARK.faces.min.slice, 24),
            kudelma_core::FaceKind::NumberLine => (kudelma_style::DARK.faces.min.number_line, 1),
            kudelma_core::FaceKind::PhaseRing => {
                let two = matches!(
                    face.draws,
                    kudelma_core::FaceDraw::PhaseRing {
                        form: kudelma_core::RingForm::Two { .. }
                    }
                );
                let across = if two {
                    kudelma_style::DARK.faces.min.phase_ring_two
                } else {
                    kudelma_style::DARK.faces.min.phase_ring_one
                };
                ([across, across], 2)
            }
            kudelma_core::FaceKind::Taps if view.readout_rows > 0 => (kudelma_style::DARK.faces.min.taps_readouts, 3),
            kudelma_core::FaceKind::Taps => (kudelma_style::DARK.faces.min.taps, 3),
            kudelma_core::FaceKind::Chain => (kudelma_style::DARK.faces.min.chain, 4),
            kudelma_core::FaceKind::ChordKeys => (kudelma_style::DARK.faces.min.chord_keys, 21),
            kudelma_core::FaceKind::Body => (kudelma_style::DARK.faces.min.body, 5),
            kudelma_core::FaceKind::Contour => (kudelma_style::DARK.faces.min.contour, 6),
            kudelma_core::FaceKind::Bar => (kudelma_style::DARK.faces.min.bar, 7),
            kudelma_core::FaceKind::Waveform => (kudelma_style::DARK.faces.min.waveform, 8),
            kudelma_core::FaceKind::TimeTrace if face.time_trace().is_some_and(|t| t.has_lane()) => {
                (kudelma_style::DARK.faces.min.time_trace_lane, 9)
            }
            kudelma_core::FaceKind::TimeTrace => (kudelma_style::DARK.faces.min.time_trace, 9),
            kudelma_core::FaceKind::Transfer => (kudelma_style::DARK.faces.min.contour, 10),
            kudelma_core::FaceKind::Notes => (kudelma_style::DARK.faces.min.notes, 12),
            kudelma_core::FaceKind::StateSpace => ([kudelma_style::DARK.faces.min.state_space; 2], 13),
            kudelma_core::FaceKind::Voices => (kudelma_style::DARK.faces.min.voices, 14),
            kudelma_core::FaceKind::Fan => (kudelma_style::DARK.faces.min.fan, 15),
            kudelma_core::FaceKind::Splits => (kudelma_style::DARK.faces.min.splits, 16),
            kudelma_core::FaceKind::Rows => (kudelma_style::DARK.faces.min.rows, 17),
            kudelma_core::FaceKind::Split => (kudelma_style::DARK.faces.min.taps, 18),
            kudelma_core::FaceKind::Slopes => (kudelma_style::DARK.faces.min.taps, 19),
            kudelma_core::FaceKind::Sweep => (kudelma_style::DARK.faces.min.waveform, 20),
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
    assert_eq!(
        faces[0], 12,
        "Multimode Filter, Gentle Filter, Ladder, Slope, Comb, Filter Bank, All-Pass Stage, EQ, Crossover, Spectrum, Formant, and Resonant Body"
    );
    assert_eq!(
        faces[1], 10,
        "the number lines of module-faces.md's table, with Phase Wrap and Fold, Pitch Math, and Pitch Quantiser; Clamp has its range"
    );
    assert_eq!(
        faces[3], 5,
        "the Delay, the Simple Delay, the Diffuser, the Modulated Delay, and the Reverb"
    );
    assert_eq!(faces[4], 1, "Melody Chain");
    assert_eq!(
        faces[5], 8,
        "Bars, Bells, Bowed String, Cymbal, Drum, Plucked String, Shaker, and String Section"
    );
    assert_eq!(faces[6], 1, "the Envelope");
    assert_eq!(faces[7], 3, "the Transport, the Counter, and Clock Divide");
    assert_eq!(
        faces[8], 7,
        "the LFO, Phase Mirror, the Oscillator, the Additive, Wavetable, Subharmonic, and Bit Reducer"
    );
    assert_eq!(faces[9], 5, "Compare, Slew, Sample and Hold, Random, and Multiply");
    assert_eq!(faces[10], 3, "the Dynamics, the Drive, and the Wave Shaper");
    assert_eq!(faces[18], 1, "the Ring Modulator");
    assert_eq!(faces[19], 1, "Noise");
    assert_eq!(faces[20], 1, "the Swept Sine");
    assert_eq!(
        faces[11], 9,
        "Step Select, the Selector, the Distributor, State Machine, Number to Bits, Bits to Number, Notes to Gates, Logic, and Voice Split"
    );
    assert_eq!(faces[24], 1, "Stutter");
    assert_eq!(
        faces[12], 5,
        "Strum, Note Hold, Note Repeat, Note Variation, and the Arpeggiator"
    );
    assert_eq!(
        faces[13], 5,
        "Attractor, Chaos Steps, Pendulum, Drifting Cells, and the fractal"
    );
    assert_eq!(faces[14], 1, "Voice Merge");
    assert_eq!(faces[15], 1, "Voice Spread");
    assert_eq!(faces[16], 1, "the Chaotic Source");
    assert_eq!(faces[17], 1, "Growing Pattern");
    assert_eq!(faces[21], 1, "Chord");
    assert_eq!(faces[22], 1, "Chance");
    assert_eq!(faces[23], 1, "Chord Parts");
    // The Simple Delay's face is 5 rows, so its readouts fit under its plot.
    // The Diffuser, the one signed face, has half the plot in each half, so
    // its face is a row taller, and a column wider for both its readouts. Each panel has its Quality list under the face (delay.md,
    // rule 11).
    for (id, size) in [(time::DELAY.id, (13, 11)), (time::ALLPASS.id, (12, 12))] {
        let d = kudelma_modules::registry().get(id).expect(id);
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
    for d in kudelma_modules::registry().iter() {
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
    let eq = ui.app_mut().session.controller.add_module(&eq::EQ).unwrap().0;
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

/// End to end: with a cable into Multimode Filter's cutoff input, the engine's
/// reading reaches the band and the description, with motion reduced; with
/// an assignment on EQ's mid frequency, the modulated value does; and with
/// neither, there is no band (module-faces.md, The band).
#[test]
fn a_band_follows_a_cable_and_an_assignment() {
    use crate::Message;
    use kudelma_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let svf = c.add_module(&filter::SVF).unwrap();
    let up = c.add_module(&math::CONSTANT).unwrap();
    c.set(up, param!(math::CONSTANT, "value"), 0.1).unwrap();
    let eq = c.add_module(&eq::EQ).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    app.commit();
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        crate::preferences::ReducedMotion::On,
    )));
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![svf.0, eq.0])));
    app.process(4_800);
    let _ = app.send(Message::Lights(app.watched_lights().expect("the face's read").read()));
    assert_eq!(app.session.values.band(svf.0, 0, "cutoff"), None, "nothing moves it");

    app.session
        .controller
        .connect_ports(up, output!(math::CONSTANT, "out"), svf, input!(filter::SVF, "cutoff"))
        .unwrap();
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
        .assign(lfo, output!(lfo::LFO, "out"), eq, param!(eq::EQ, "mid_freq"), 0.5)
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
    let padding = kudelma_style::DARK.faces.well.padding;
    let row = kudelma_style::DARK.faces.readout_row;
    for d in kudelma_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        // A number line has no readouts (navigator, #947 plan, question 4).
        if face.kind != kudelma_core::FaceKind::ResponseCurve {
            continue;
        }
        let (width, height) = d.widget_size(&d.panel.widgets[index]);
        let rows = readout_rows(d, face, width);
        let room = f32::from(width) * kudelma_canvas::GRID - 2.0 * padding;
        let lines = widest_readouts(d, face);
        let shown = if rows > 1 {
            lines.clone()
        } else {
            vec![lines.join("   ")]
        };
        for line in shown.iter().filter(|line| !line.is_empty()) {
            let wide = kudelma_canvas::text_width(line, LABEL_SIZE);
            assert!(wide <= room, "{}: {line:?} is {wide} wide in {room}", d.id);
        }
        let legend = legend(d, face).len().div_ceil(kudelma_canvas::LEGEND_COLUMNS);
        let curve = f32::from(height) * kudelma_canvas::GRID
            - f32::from(rows) * row
            - legend as f32 * kudelma_style::DARK.faces.legend.row;
        assert!(
            curve >= kudelma_style::DARK.faces.min.response_curve[1],
            "{}: {curve}",
            d.id
        );
    }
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
    let (mut controller, svf) = one(&filter::SVF);
    let node = controller.graph().node(svf).unwrap();
    let d = node.descriptor;
    let none = |_: Port<'_>| false;
    let key = value_key(d, node, 48_000.0, &none);
    assert_eq!(value_key(d, node, 48_000.0, &none), key, "nothing changed");
    assert_ne!(value_key(d, node, 44_100.0, &none), key, "the rate");
    assert_ne!(
        value_key(d, node, 48_000.0, &|port| port == Port::Out("band_pass")),
        key,
        "a patched output"
    );
    controller.set(svf, param!(filter::SVF, "cutoff"), 400.0).unwrap();
    let node = controller.graph().node(svf).unwrap();
    assert_ne!(value_key(d, node, 48_000.0, &none), key, "a parameter");
    assert_eq!(
        value(d, face_of(node), node, 48_000.0, TEMPO, &none).key,
        value_key(d, node, 48_000.0, &none)
    );
}

/// Tab from a tile's last followed port lands on its face, and Tab again on
/// its first control, on Multimode Filter and on EQ (module-faces.md, A face as a focus
/// stop).
#[test]
fn tab_from_the_last_port_lands_on_the_face_then_the_first_control() {
    for eq in [false, true] {
        let mut ui = Ui::open("subtractive.ron");
        let id = if eq { with_eq(&mut ui) } else { SVF_TILE };
        let outputs = ui.app().session.scene.module(id).unwrap().outputs.len();
        ui.app_mut().session.selection = [id].into_iter().collect();
        let port = kudelma_canvas::PortRef {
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
/// from a focused knob. In a window this large the subtractive patch fits
/// as tiles, so the face keeps its focus (module-faces.md, The response
/// curve's handle).
#[test]
fn home_on_a_focused_face_frames_the_patch() {
    let mut ui = Ui::open("subtractive.ron");
    ui.resize(2560.0, 1600.0);
    ui.app_mut().session.selection = [SVF_TILE].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((SVF_TILE, 0)));
    let _ = ui.redraw();
    let messages = ui.tap(Key::Home, Modifiers::NONE);
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, crate::Message::Canvas(kudelma_canvas::CanvasEvent::Camera(_)))),
        "Home framed the patch: {messages:?}"
    );
    assert!(!ui.app().session.icons.shown, "the patch fits as tiles");
    assert_eq!(ui.app().a11y.focus(), Some((SVF_TILE, 0)), "the face keeps its focus");
}

/// Home on a focused face in a patch too large for tiles at the edge
/// shows icons view: the face's module's icon holds the focus, and the
/// face has it again on the way back in (zoom-to-icons.md, rule 18).
#[test]
fn home_on_a_focused_face_in_a_large_patch_gives_the_focus_to_its_icon() {
    let mut ui = Ui::open("polysynth-large.ron");
    let (module, face) = ui
        .app()
        .session
        .scene
        .modules()
        .iter()
        .find_map(|tile| {
            let face = tile.panel.widgets.iter().position(|widget| widget.face().is_some())?;
            Some((tile.id, face))
        })
        .expect("a module with a face");
    ui.app_mut().session.selection = [module].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((module, face)));
    let _ = ui.redraw();
    assert_eq!(ui.app().a11y.focus(), Some((module, face)), "the face has the focus");
    let _ = ui.tap(Key::Home, Modifiers::NONE);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "the patch is shown as icons");
    assert_eq!(
        ui.a11y_tree().focused().ui_id(),
        Some(&tile_id(module)),
        "the icon has the focus"
    );
    ui.zoom_canvas(1.0);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    let _ = ui.redraw();
    assert!(!ui.app().session.icons.shown, "tiles view is back");
    assert_eq!(
        ui.app().a11y.focus(),
        Some((module, face)),
        "the face has the focus again"
    );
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
    let mut add = |kind: &'static kudelma_core::ModuleDescriptor| app.session.controller.add_module(kind).unwrap();
    let svf = add(&filter::SVF);
    let one_pole = add(&filter::ONEPOLE);
    let ladder = add(&filter::LADDER);
    let eq = add(&eq::EQ);
    let crossover = add(&filter::CROSSOVER);
    let spectrum = add(&display::SPECTRUM);
    app.commit();
    let line = |id: ModuleId| app.face_line(id.0, 0).expect("a face");
    assert_eq!(
        line(svf),
        "Multimode Filter response curve. Low-pass. Cutoff 1.0 kHz, resonance 0.20."
    );
    assert_eq!(
        line(one_pole),
        "Gentle Filter response curve. Low-pass. Cutoff 1.0 kHz."
    );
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

/// With reduced motion on, a modulated knob's live dot and a face's band
/// move only at 250 ms boundaries under an LFO at 8 Hz, each showing its
/// value there, and the band covers the last second's range, so it holds
/// the LFO's sweep as a still shape (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_a_live_dot_and_a_band_step_every_250_ms() {
    use crate::Message;
    use crate::preferences::ReducedMotion;
    use kudelma_canvas::CanvasEvent;
    use std::time::{Duration, Instant};
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let eq = c.add_module(&eq::EQ).unwrap();
    let svf = c.add_module(&filter::SVF).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 8.0).unwrap();
    c.assign(lfo, output!(lfo::LFO, "out"), eq, param!(eq::EQ, "mid_freq"), 0.5)
        .unwrap();
    c.assign(
        lfo,
        output!(lfo::LFO, "out"),
        svf,
        param!(filter::SVF, "resonance"),
        0.5,
    )
    .unwrap();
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
    let svf = c.add_module(&filter::SVF).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 8.0).unwrap();
    c.assign(
        lfo,
        output!(lfo::LFO, "out"),
        svf,
        param!(filter::SVF, "resonance"),
        0.5,
    )
    .unwrap();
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
    let svf = c.add_module(&filter::SVF).unwrap();
    let source = c.add_module(&math::CONSTANT).unwrap();
    c.set(source, param!(math::CONSTANT, "value"), 0.2).unwrap();
    c.assign(
        source,
        output!(math::CONSTANT, "out"),
        svf,
        param!(filter::SVF, "resonance"),
        0.5,
    )
    .unwrap();
    app.commit();
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    let knob = svf_widget(&app, svf, "resonance");
    app.process(4_800);
    let _ = app.send(Message::LiveFrame);
    let dot = |app: &crate::App| app.session.values.get(svf.0, knob).and_then(|v| v.live);
    let old = dot(&app).expect("a dot");

    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), 0.8)
        .unwrap();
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
    let svf = c.add_module(&filter::SVF).unwrap();
    let source = c.add_module(&math::CONSTANT).unwrap();
    c.set(source, param!(math::CONSTANT, "value"), 0.2).unwrap();
    c.assign(
        source,
        output!(math::CONSTANT, "out"),
        svf,
        param!(filter::SVF, "resonance"),
        0.5,
    )
    .unwrap();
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
    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), 0.8)
        .unwrap();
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
    let param = param!(filter::SVF, "resonance").index();
    let new = dot(&app).expect("a dot");
    assert_eq!(Some(new), c.modulated(svf, param));
    assert!(new > old, "its own value: {new} after {old}");
}

/// The index of the Multimode Filter widget bound to `name`.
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
                WidgetKind::Scope => kudelma_canvas::WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                WidgetKind::LevelHistory => kudelma_canvas::WidgetViewKind::LevelHistory,
                WidgetKind::Spectrum => kudelma_canvas::WidgetViewKind::Spectrum,
                WidgetKind::XyScope { .. } => kudelma_canvas::WidgetViewKind::XyScope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                WidgetKind::Face { .. } if face.is_some() => {
                    let (_, face) = face.unwrap();
                    let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
                    kudelma_canvas::WidgetViewKind::Face(Box::new(view(d, face, width, height, &values)))
                }
                _ => continue,
            };
            seen += 1;
            let rect = kudelma_ui_core::Rect::new(
                kudelma_ui_core::Point::ORIGIN,
                kudelma_ui_core::Size::new(
                    f32::from(width) * kudelma_canvas::GRID,
                    f32::from(height) * kudelma_canvas::GRID,
                ),
            );
            let whole = kudelma_canvas::trace_draw_area(rect, &kind, false);
            let aged = kudelma_canvas::trace_draw_area(rect, &kind, true);
            assert!(aged.height < whole.height, "{}: it has the row", d.id);
            assert!(aged.height > whole.height * 0.5, "{}: {aged:?} of {whole:?}", d.id);
            if matches!(kind, kudelma_canvas::WidgetViewKind::XyScope { .. }) {
                assert!(aged.width >= 4.0 * kudelma_canvas::GRID, "{}: {aged:?}", d.id);
            }
        }
    }
    assert!(seen >= 5, "{seen}");
}

/// A face is a group in the tree with or without handles, as Spectrum's
/// has none, and each handle axis is a slider whose step is its knob
/// twin's (module-faces.md, Its accessibility nodes).
#[test]
fn a_face_is_a_group_with_or_without_handles_and_a_slider_steps_as_its_twin() {
    let mut ui = Ui::open("subtractive.ron");
    let spectrum = ui.app_mut().session.controller.add_module(&display::SPECTRUM).unwrap();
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
    use kudelma_canvas::CanvasEvent;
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
        note: false,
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
    for d in kudelma_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        let kudelma_core::FaceDraw::ResponseCurve { responses, .. } = face.draws else {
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
        let rect = kudelma_ui_core::Rect::new(
            kudelma_ui_core::Point::ORIGIN,
            kudelma_ui_core::Size::new(
                f32::from(width) * kudelma_canvas::GRID,
                f32::from(height) * kudelma_canvas::GRID,
            ),
        );
        let layout = kudelma_canvas::FaceLayout::new(rect, &view);
        assert!(
            layout.plot.height >= 50.0,
            "{}: the legend takes no room from the graph, {}",
            d.id,
            layout.plot.height
        );
        let tokens = kudelma_style::DARK.faces.legend;
        for (index, slot) in slots.iter().enumerate() {
            let room = layout.legend_slot(index).expect("its slot").width - tokens.sample - tokens.gap;
            let wide = kudelma_canvas::text_width(&slot.name, LABEL_SIZE);
            assert!(wide <= room, "{}: {} is {wide} wide in {room}", d.id, slot.name);
        }
        legends.push(d.id);
    }
    legends.sort_unstable();
    assert_eq!(legends, [filter::CROSSOVER.id, filter::ONEPOLE.id, filter::SVF.id]);
}

/// A frequency reads the same on a knob and on its face, in one format:
/// "600 Hz" below 1 kHz and "1.2 kHz" above, across Multimode Filter, Ladder, Gentle Filter,
/// EQ, and Crossover (module-faces.md, rule 8; G8, G17).
#[test]
fn a_knob_and_its_face_say_a_frequency_alike() {
    let mut app = crate::tests::app();
    let kinds = [
        &filter::SVF,
        &filter::LADDER,
        &filter::ONEPOLE,
        &eq::EQ,
        &filter::CROSSOVER,
    ];
    let ids: Vec<ModuleId> = kinds
        .iter()
        .map(|&kind| app.session.controller.add_module(kind).unwrap())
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
pub(super) fn on_screen(ui: &mut Ui, world: kudelma_ui_core::Point) -> kudelma_ui_core::Point {
    let view = ui.canvas();
    let at = view.camera.to_screen(world);
    kudelma_ui_core::Point::new(view.bounds.x + at.x, view.bounds.y + at.y)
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
    for d in kudelma_modules::registry().iter() {
        for spec in d.params.iter().filter(|spec| spec.options.percent) {
            for value in [0.055_f32, 0.125, 0.335, -0.001, spec.min, spec.max, spec.default] {
                let knob = crate::param::format(spec, value);
                assert_eq!(value_words(spec, value), knob, "{}.{} at {value}", d.id, spec.name);
            }
        }
    }
    let delay = &fx::delay::DELAY;
    let feedback = &delay.params[param_index!(fx::delay::DELAY, "feedback")];
    assert_eq!(value_words(feedback, 0.055), "5%");
    assert_eq!(value_words(feedback, -0.001), "0%");
}

/// Formant's face has a tick at each peak, at the places its curve adds a
/// point, and the same ticks at Depth 0, where the curve is flat. EQ's has
/// none (module-faces.md, The curve's points).
#[test]
fn formant_ticks_each_peak() {
    let (mut controller, formant) = one(&kudelma_modules::filter::formant::FORMANT);
    let node = controller.graph().node(formant).unwrap();
    let shown = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
    assert_eq!(shown.ticks.len(), 3, "{:?}", shown.ticks);
    assert!(shown.ticks.windows(2).all(|pair| pair[0] < pair[1]));
    // The middle peak is at Center, 1.4 kHz.
    assert!((shown.ticks[1] - axis_position(1_400.0)).abs() < 1e-4);
    controller.set_param_named(formant, "depth", 0.0).unwrap();
    let node = controller.graph().node(formant).unwrap();
    let flat = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
    assert_eq!(flat.ticks, shown.ticks);
    assert!(eq(&[]).ticks.is_empty());
}

/// What the Comb Filter's face shows with `params` set.
fn comb(params: &[(&str, f32)]) -> FaceValue {
    let (mut controller, comb) = one(&filter::comb::COMB);
    for &(param, to) in params {
        controller.set_param_named(comb, param, to).unwrap();
    }
    let node = controller.graph().node(comb).unwrap();
    value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false)
}

/// The Comb Filter's handle goes up and down by Feedback in Peaks and by
/// Depth in Notches, and the readouts name the one in use only
/// (filters.md, rule 20).
#[test]
fn the_combs_handle_takes_the_modes_own_amount() {
    let set = [("feedback", -0.5), ("depth", 0.75)];
    for (form, label, hidden, y) in [(0.0, "Feedback", 2, 0.25), (1.0, "Depth", 1, 0.75)] {
        let shown = comb(&[("form", form), set[0], set[1]]);
        assert_eq!(shown.handles.len(), 1);
        assert!(shown.handles[0].shown);
        assert!((shown.handles[0].y - y).abs() < 1e-3, "{label}: {:?}", shown.handles[0]);
        let labels: Vec<&str> = shown.readouts.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels.len(), 3, "one for each axis: {labels:?}");
        assert_eq!((labels[0], labels[3 - hidden]), ("Frequency", label));
        assert_eq!(shown.readouts[hidden], (String::new(), String::new()));
    }
}

/// Every peak of a Comb Filter reaches its full level on its face, 0 dB with
/// no damping, however close the teeth are, and every floor its own: on the
/// line where the teeth have room, and as the foot of the fill where they
/// crowd (module-faces.md, A curve with many teeth).
#[test]
fn the_combs_teeth_are_all_drawn() {
    let zero = height(0.0, [-48.0, 24.0]);
    // A floor is 0.1 / 1.9 of a peak, -25.6 dB.
    let foot = height(20.0 * (0.1f32 / 1.9).log10(), [-48.0, 24.0]);
    let near = |level: f32, expected: f32| (level - expected).abs() < 1e-3;
    for frequency in [20.0, 220.0, 5_000.0] {
        let shown = comb(&[("frequency", frequency), ("feedback", 0.9), ("damping", 0.0)]);
        let curve = &shown.curves[0];
        assert!(
            curve.points.windows(2).all(|pair| pair[0][0] < pair[1][0]),
            "left to right"
        );
        assert!(curve.points.len() <= 2 * teeth::COLUMNS, "however many teeth");
        let crowded = curve.columns.first().map_or(1.0, |column| column[0]);
        assert_eq!(curve.columns.is_empty(), frequency == 5_000.0, "four teeth have room");
        let on_line = |x: f32, level: f32| {
            curve
                .points
                .iter()
                .any(|point| (point[0] - x).abs() < 1e-4 && near(point[1], level))
        };
        assert!(
            curve
                .points
                .iter()
                .filter(|point| point[0] >= crowded)
                .all(|point| crowded == 1.0 || near(point[1], zero)),
            "{frequency} Hz: no dip among crowded teeth"
        );
        assert!(
            curve
                .columns
                .iter()
                .all(|column| near(column[2], foot) && near(column[3], zero)),
            "{frequency} Hz: an even band among crowded teeth"
        );
        for tooth in 1..(20_000.0 / frequency) as usize {
            let [peak, floor] = [0.0, 0.5].map(|half| axis_position(frequency * (tooth as f32 + half)));
            if floor < crowded {
                assert!(on_line(peak, zero), "{frequency} Hz, peak {tooth}");
                assert!(on_line(floor, foot), "{frequency} Hz, floor {tooth}");
            }
        }
    }
}

/// As Frequency moves slowly, the place where the line changes from the teeth
/// to their peaks stays at one tooth, at that peak's full height, and glides
/// with it, also while the last teeth leave the right edge. So no tooth
/// flips between the two drawings (module-faces.md, A curve with many teeth).
#[test]
fn the_change_to_the_peaks_never_jumps() {
    let zero = height(0.0, [-48.0, 24.0]);
    let step = 1.000_5f32;
    // Low, then past the frequency whose tenth and ninth peaks leave the axis.
    for (feedback, tooth) in [(0.9, 9.0), (-0.9, 8.5)] {
        for (low, high) in [(60.0, 66.0), (1_900.0, 2_500.0)] {
            let (mut frequency, mut edge) = (low, None::<f32>);
            while frequency < high {
                let shown = comb(&[("frequency", frequency), ("feedback", feedback)]);
                let curve = &shown.curves[0];
                let on_axis = tooth * frequency < 20_000.0 * 0.999_9;
                if on_axis {
                    let change = curve.columns[0][0];
                    let expected = axis_position(tooth * frequency);
                    assert!(
                        (change - expected).abs() < 1e-4,
                        "{frequency} Hz: at {change}, not {expected}"
                    );
                    for point in curve.points.iter().filter(|point| point[0] >= change) {
                        assert!((point[1] - zero).abs() < 1e-3, "{frequency} Hz: {point:?}");
                    }
                }
                let end = curve.points.last().unwrap()[1];
                if let Some(before) = edge {
                    assert!(
                        (end - before).abs() < 0.06,
                        "{frequency} Hz: the edge from {before} to {end}"
                    );
                }
                edge = Some(end);
                frequency *= step;
            }
        }
    }
}

/// A notch of full depth goes to silence, past the bottom of the axis, so the
/// line itself reaches the edge there, with no fill below a line that stops
/// halfway (module-faces.md, A curve with many teeth).
#[test]
fn a_full_notch_reaches_the_bottom_of_the_axis() {
    let shown = comb(&[("form", 1.0), ("frequency", 220.0), ("depth", 1.0), ("damping", 0.0)]);
    let curve = &shown.curves[0];
    let crowded = curve.columns[0][0];
    for notch in [0.5, 1.5, 2.5] {
        let x = axis_position(220.0 * notch);
        assert!(x < crowded, "notch {notch} has room");
        let reaches = curve
            .points
            .iter()
            .any(|point| (point[0] - x).abs() < 1e-4 && point[1] <= 0.0);
        assert!(reaches, "notch {notch}");
    }
}

/// The Slope Filter's handle lies on its curve, 3 dB down at the cutoff at
/// every slope (filters.md, rule 14).
#[test]
fn the_slope_filters_handle_is_on_its_curve() {
    let (mut controller, slope) = one(&filter::slope::SLOPE);
    let expected = height(-3.01, [-48.0, 24.0]);
    for response in [0.0, 1.0] {
        for steep in [0.0, 1.0, 2.0, 3.0] {
            controller.set_param_named(slope, "response", response).unwrap();
            controller.set_param_named(slope, "slope", steep).unwrap();
            let node = controller.graph().node(slope).unwrap();
            let shown = value(node.descriptor, face_of(node), node, 48_000.0, TEMPO, &|_| false);
            assert!((shown.handles[0].y - expected).abs() < 2e-3, "{:?}", shown.handles[0]);
            assert!(shown.curves[0].columns.is_empty(), "one line, no fill");
        }
    }
}
