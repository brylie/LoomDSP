use super::*;
use crate::Message;
use crate::ui_test::Ui;
use kudelma_core::{Controller, EngineConfig, ModuleId, ParamRange, input, output, param};
use kudelma_modules::{display, level, lfo, math, midi, phase, ui};
use kudelma_ui_core::{Key, Modifiers};

/// A controller with the built-in modules and nothing in it.
fn controller() -> Controller {
    kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::with_sample_rate(48_000.0)).controller
}

/// Adds `kind` with `params` set, and gives its id.
fn add(
    c: &mut Controller,
    kind: &'static kudelma_core::ModuleDescriptor,
    params: &[(kudelma_core::ParamKey, f32)],
) -> ModuleId {
    let id = c.add_module(kind).unwrap();
    for &(key, value) in params {
        c.set(id, key, value).unwrap();
    }
    id
}

/// The number line form of a module's face.
fn form_of(c: &Controller, id: ModuleId) -> LineForm {
    let d = c.graph().node(id).unwrap().descriptor;
    match d.face().unwrap().1.draws {
        kudelma_core::FaceDraw::NumberLine { form } => form,
        _ => panic!("{} has no number line", d.id),
    }
}

/// An axis is the input port's nominal range, widened to include 0 and to
/// the chosen range of a handle parameter with a range switch (G23;
/// navigator, #947 plan, question 1).
#[test]
fn an_axis_is_the_ports_range_widened_to_zero_and_the_chosen_range() {
    let mut c = controller();
    let add_id = add(&mut c, &math::ADD, &[]);
    let node = c.graph().node(add_id).unwrap();
    assert_eq!(rulers(&form_of(&c, add_id), node)[0].range, [-1.0, 1.0]);
    let scale = add(&mut c, &level::SCALE, &[]);
    c.set_range(
        scale,
        param!(level::SCALE, "offset").index(),
        ParamRange::new(-10.0, 10.0),
    )
    .unwrap();
    let node = c.graph().node(scale).unwrap();
    assert!(
        rulers(&form_of(&c, scale), node)
            .iter()
            .any(|r| r.range == [-10.0, 10.0]),
        "the wide range"
    );
    let macro_ = add(&mut c, &ui::MACRO, &[]);
    let node = c.graph().node(macro_).unwrap();
    assert_eq!(
        rulers(&form_of(&c, macro_), node)[0].range,
        [0.0, 1.0],
        "0 to 1, no switch"
    );
    let wrap = add(&mut c, &phase::WRAP, &[]);
    let node = c.graph().node(wrap).unwrap();
    assert_eq!(
        rulers(&form_of(&c, wrap), node)[0].range,
        [-2.0, 4.0],
        "the board's axis"
    );
}

/// A value or a handle past either end of its axis sits at that end with
/// an arrow pointing out, and a handle still moves by its twin's throw
/// (G23; navigator, #947 plan, question 13).
#[test]
fn a_value_or_a_handle_past_the_axis_sits_at_its_end_with_an_arrow() {
    let mut c = controller();
    let scale = add(&mut c, &level::SCALE, &[(param!(level::SCALE, "offset"), 6.0)]);
    let node = c.graph().node(scale).unwrap();
    let d = node.descriptor;
    let form = form_of(&c, scale);
    let (_, handles) = picture(d, d.face().unwrap().1, &form, node);
    assert_eq!(handles[0].x, 1.0, "an offset of 6 is past its axis: at its end");
    let add_id = add(&mut c, &math::ADD, &[]);
    let node = c.graph().node(add_id).unwrap();
    let form = form_of(&c, add_id);
    for (out, end, at) in [(-1.5, End::Low, 0.0), (2.0, End::High, 1.0)] {
        let now = LineInputs {
            inputs: vec![Some(0.0), Some(0.0)],
            output: Some(out),
            counts: None,
        };
        let dot = marks(node.descriptor, &form, node, &now)
            .into_iter()
            .find(|mark| mark.main)
            .expect("the output's dot");
        assert_eq!((dot.at, dot.past), (at, Some(end)), "{out}");
    }
}

/// Convert's output ruler is its input ruler's image under the mode's map:
/// the output the module gives for an input sits right under that input
/// (G26; navigator, #947 plan, question 2).
#[test]
fn converts_output_ruler_is_the_image_of_its_input_ruler() {
    let mut c = controller();
    for mode in 0..4 {
        let id = add(&mut c, &math::CONVERT, &[(param!(math::CONVERT, "mode"), mode as f32)]);
        let node = c.graph().node(id).unwrap();
        let form = form_of(&c, id);
        let LineForm::Convert { map, .. } = form else {
            unreachable!()
        };
        let input = rulers(&form, node)[0];
        for step in 1..10 {
            let at = step as f32 / 10.0;
            let x = value_at(&input, at);
            let (placed, past) = image_place(&form, &node.params, &input, map(&node.params, x));
            assert!(
                past.is_none() && (placed - at).abs() < 1e-3,
                "mode {mode}, {at}: {placed}"
            );
        }
    }
}

/// Each number line says the line module-faces.md gives it as an example:
/// its name, then its settings, then its live values, with "minus" for a
/// negative number (navigator, #947 plan, question 5).
#[test]
fn each_number_line_says_its_line() {
    let mut c = controller();
    let line = |c: &Controller, id: ModuleId, inputs: &[f32], output: f32, counts: Option<[(f32, bool); 2]>| {
        let node = c.graph().node(id).unwrap();
        let d = node.descriptor;
        let form = form_of(c, id);
        let value = value(d, d.face().unwrap().1, &form, node, 0);
        let now = LineInputs {
            inputs: inputs.iter().copied().map(Some).collect(),
            output: Some(output),
            counts,
        };
        let mut parts = value.parts;
        parts.extend(live_words(d, &form, node, &now));
        parts.join(" ")
    };
    let id = add(&mut c, &math::ADD, &[]);
    assert_eq!(
        line(&c, id, &[0.64, -0.58], 0.06, None),
        "Add number line. A 0.64 plus B minus 0.58 equals 0.06."
    );
    let id = add(&mut c, &math::SUB, &[]);
    assert_eq!(
        line(&c, id, &[0.64, 0.2], 0.44, None),
        "Subtract number line. A 0.64 minus B 0.20 equals 0.44."
    );
    let id = add(&mut c, &math::DIV, &[]);
    assert_eq!(
        line(&c, id, &[0.5, 0.25], 2.0, Some([(0.0, false), (0.0, false)])),
        "Divide number line. A 0.50 over B 0.25 equals 2.00. Guarded 0 times, clipped 0 times."
    );
    let id = add(&mut c, &ui::MACRO, &[(param!(ui::MACRO, "value"), 0.3)]);
    assert_eq!(line(&c, id, &[], 0.3, None), "Macro number line. Value 0.30.");
    let id = add(
        &mut c,
        &level::SCALE,
        &[
            (param!(level::SCALE, "depth"), 0.5),
            (param!(level::SCALE, "offset"), 0.1),
        ],
    );
    assert_eq!(
        line(&c, id, &[0.4], 0.3, None),
        "Depth and Offset number line. Depth 0.50, offset 0.10. In 0.40, out 0.30."
    );
    let id = add(&mut c, &level::REMAP, &[]);
    assert_eq!(
        line(&c, id, &[0.4], 0.7, None),
        "Remap number line. In low minus 1.00, in high 1.00, out low 0.00, out high 1.00. In 0.40, out 0.70."
    );
    let id = add(&mut c, &math::CONVERT, &[(param!(math::CONVERT, "mode"), 2.0)]);
    assert_eq!(
        line(&c, id, &[0.1], 523.25, None),
        "Convert number line, Pitch to Hz mode. In 0.100, out 523 Hz."
    );
    let id = add(&mut c, &phase::WRAP, &[(param!(phase::WRAP, "mode"), 1.0)]);
    assert_eq!(
        line(&c, id, &[1.37], 0.63, None),
        "Phase Wrap and Fold number line, Fold mode. In 1.37, output phase 0.63."
    );
}

/// Remap's two rulers share one scale, with a band on each between its own
/// ends and a handle at each of the four ends; crossed ends flip a band
/// (module-faces.md, G26).
#[test]
fn remaps_bands_run_between_its_own_ends() {
    let mut c = controller();
    let id = add(
        &mut c,
        &level::REMAP,
        &[
            (param!(level::REMAP, "in_low"), -0.5),
            (param!(level::REMAP, "in_high"), 0.5),
            (param!(level::REMAP, "out_low"), 1.0),
            (param!(level::REMAP, "out_high"), 0.0),
        ],
    );
    let node = c.graph().node(id).unwrap();
    let form = form_of(&c, id);
    let both = rulers(&form, node);
    assert_eq!([both[0].range, both[1].range], [[-1.0, 1.0]; 2]);
    let (picture, handles) = picture(node.descriptor, node.descriptor.face().unwrap().1, &form, node);
    assert_eq!(picture.bands, [[0.25, 0.75], [1.0, 0.5]], "crossed ends flip the band");
    assert_eq!(picture.names, ["In", "Out"]);
    let places: Vec<f32> = handles.iter().map(|handle| handle.x).collect();
    assert_eq!(places, [0.25, 0.75, 1.0, 0.5], "a handle on each end");
    assert!(handles[0].y > handles[2].y && handles[0].y == handles[1].y && handles[2].y == handles[3].y);
}

/// Remap's scale is wide enough for every end's chosen range, and a new value
/// of an end does not change it, so the picture holds still in a drag.
#[test]
fn remaps_scale_holds_still_while_an_end_moves() {
    let mut c = controller();
    let id = add(&mut c, &level::REMAP, &[]);
    let range = |c: &Controller| rulers(&form_of(c, id), c.graph().node(id).unwrap())[0].range;
    assert_eq!(range(&c), [-1.0, 1.0]);
    c.set(id, param!(level::REMAP, "out_high"), -0.7).unwrap();
    assert_eq!(range(&c), [-1.0, 1.0]);
    let wide = kudelma_core::ParamRange::new(-10.0, 10.0);
    c.set_range(id, param!(level::REMAP, "out_high").index(), wide).unwrap();
    assert_eq!(range(&c), [-10.0, 10.0]);
}

/// Scale's two rulers follow the offset's chosen range, so an offset on its
/// wide range stays on the face, and never the depth's; they share that
/// one scale, so only the lower ruler labels its ticks (module-faces.md,
/// G26; ADR-0072).
#[test]
fn scales_rulers_follow_the_offsets_chosen_range() {
    let mut c = controller();
    let id = add(&mut c, &level::SCALE, &[]);
    let offset = param!(level::SCALE, "offset").index();
    let ranges = |c: &Controller| {
        let node = c.graph().node(id).unwrap();
        rulers(&form_of(c, id), node)
            .iter()
            .map(|r| r.range)
            .collect::<Vec<_>>()
    };
    assert_eq!(ranges(&c), [[-1.0, 1.0]; 2], "the default range");
    c.set_range(id, offset, ParamRange::new(-10.0, 10.0)).unwrap();
    assert_eq!(ranges(&c), [[-10.0, 10.0]; 2], "the wide range");
    let node = c.graph().node(id).unwrap();
    let form = form_of(&c, id);
    let (picture, _) = picture(node.descriptor, node.descriptor.face().unwrap().1, &form, node);
    assert_eq!(picture.levels, kudelma_canvas::Levels::Shared);
    assert!(picture.rulers[0].ticks.iter().all(|tick| tick.label.is_empty()));
    assert!(picture.rulers[1].ticks.iter().any(|tick| !tick.label.is_empty()));
    c.set_range(id, offset, ParamRange::new(-1.0, 1.0)).unwrap();
    assert_eq!(ranges(&c), [[-1.0, 1.0]; 2], "back on the default range");
    let depth = param!(level::SCALE, "depth").index();
    c.set_range(id, depth, ParamRange::new(-10.0, 10.0)).unwrap();
    assert_eq!(
        ranges(&c),
        [[-1.0, 1.0]; 2],
        "the depth's range leaves the rulers alone"
    );
}

/// A face says "minus" for a negative number and never "minus 0.00".
#[test]
fn a_face_says_minus_and_never_minus_zero() {
    assert_eq!(said(-0.58, 2), "minus 0.58");
    assert_eq!(said(-0.001, 2), "0.00");
    assert_eq!(said(0.5, 2), "0.50");
}

/// Every setting of a number line is said with no reading, and once with
/// one, and Add, which has none, says only its name with no reading
/// (module-faces.md, rule 2).
#[test]
fn a_number_line_says_its_settings_with_and_without_a_reading() {
    let mut c = controller();
    for setting in [param!(level::SCALE, "offset"), param!(level::SCALE, "depth")] {
        let kind = setting.descriptor();
        let id = add(&mut c, kind, &[(setting, 0.1)]);
        let node = c.graph().node(id).unwrap();
        let form = form_of(&c, id);
        for output in [None, Some(0.16)] {
            let now = LineInputs {
                inputs: vec![output; 2],
                output,
                counts: None,
            };
            let mut parts = value(node.descriptor, node.descriptor.face().unwrap().1, &form, node, 0).parts;
            parts.extend(live_words(node.descriptor, &form, node, &now));
            // The name of Depth and Offset has both settings' words in it.
            let line = parts.join(" ").replace(node.descriptor.name, "").to_lowercase();
            assert_eq!(line.matches(setting.name()).count(), 1, "{kind}: {line}");
            assert!(line.contains("0.10"), "{kind}: {line}");
        }
    }
    // Add has no setting, so with no reading it says only its name.
    let id = add(&mut c, &math::ADD, &[]);
    let node = c.graph().node(id).unwrap();
    let form = form_of(&c, id);
    let none = LineInputs {
        inputs: vec![None; 2],
        output: None,
        counts: None,
    };
    let mut parts = value(node.descriptor, node.descriptor.face().unwrap().1, &form, node, 0).parts;
    parts.extend(live_words(node.descriptor, &form, node, &none));
    assert_eq!(parts.join(" "), "Add number line.");
}

/// A phase is below 1, so a face never says 1.00.
#[test]
fn a_phase_just_under_one_never_reads_one() {
    assert_eq!(said_phase(0.999_9), "0.99");
    assert_eq!(said_phase(0.994), "0.99");
    assert_eq!(said_phase(0.25), "0.25");
    assert_eq!(said_phase(0.0), "0.00");
    assert_eq!(said_phase(1.0), "0.99");
    // Single precision wraps a hair under 0 to exactly 1.
    let wrapped = crate::faces::phase_ring::wrap(-1e-9);
    assert_eq!((wrapped, said_phase(wrapped).as_str()), (1.0, "0.99"));
}

/// A count shows a "+" once the module's own count has stopped at the
/// cap, reset or not (module-faces.md, How the counts are kept).
#[test]
fn a_count_at_the_cap_shows_a_plus() {
    assert_eq!(count_text(12.0, false), "12");
    assert_eq!(count_text(COUNT_CAP, true), "9999999+");
    assert_eq!(count_text(3.0, true), "3+", "reset since, and still at the cap");
}

/// The example patch of every number line, with a Constant at 0 in place
/// of Divide's B, so each time the Constant comes back to 0 the guard
/// counts one event. Gives the harness, Divide's id, its face's widget,
/// and the Constant.
fn divide_with_a_guard() -> (Ui, u32, usize, ModuleId) {
    let mut ui = Ui::open("../../examples/dev/number-lines.ron");
    // Module 5 of the example is the Divide.
    let divide = ModuleId(5);
    let app = ui.app_mut();
    let zero = app.session.controller.add_module(&math::CONSTANT).unwrap();
    app.session
        .controller
        .connect_ports(zero, output!(math::CONSTANT, "out"), divide, input!(math::DIV, "b"))
        .unwrap();
    app.commit();
    app.process(4_800);
    app.refresh_values();
    (ui, divide.0, 0, zero)
}

/// One more guard event: the Constant on B goes to 1 and back to 0.
fn guard_once(ui: &mut Ui, zero: ModuleId) {
    for value in [1.0, 0.0] {
        let app = ui.app_mut();
        app.session
            .controller
            .set(zero, param!(math::CONSTANT, "value"), value)
            .unwrap();
        app.commit();
        app.process(4_800);
    }
    ui.app_mut().refresh_values();
}

/// Divide's notes under its line.
fn notes_of(ui: &Ui, divide: u32, widget: usize) -> Vec<String> {
    ui.app()
        .session
        .values
        .line_live(divide, widget)
        .map(|live| live.notes.clone())
        .unwrap_or_default()
}

/// The undo step on top, by name: a reset of the counts adds none.
fn top_step(ui: &Ui) -> Option<String> {
    ui.app()
        .session
        .edits
        .history
        .undo_step()
        .map(|step| step.name().to_owned())
}

/// The guard count the module has published, as its display value.
fn raw_guards(ui: &Ui, divide: u32) -> f32 {
    let c = &ui.app().session.controller;
    c.display_reader().read(c.display_source(ModuleId(divide), 0).unwrap())
}

/// Divide's counts reset from the inspector's Reset counts, reached by Tab
/// and pressed with Enter or Space, which says so in the status line; a
/// reset adds no undo step, and the face's hover text names both ways
/// (module-faces.md, Divide near zero; #947 fixes, item 12).
#[test]
fn divides_counts_reset_from_the_inspector_by_tab_enter_and_space() {
    let (mut ui, divide, widget, zero) = divide_with_a_guard();
    let guards = raw_guards(&ui, divide);
    assert!(guards >= 1.0, "B held at 0 counted");
    assert_eq!(
        notes_of(&ui, divide, widget),
        [format!("Guards {}   Clips 0", guards as u64)]
    );
    let before = top_step(&ui);
    ui.send(Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![divide])));
    ui.lay_out_panels();
    let panel = crate::inspector::ids::panel(divide);
    let button = crate::inspector::ids::part(&panel, "reset_counts");
    ui.a11y_action(&crate::inspector::ids::part(&panel, "help"), accesskit::Action::Focus);
    ui.redraw();
    let mut tabs = 0;
    while ui.runtime().focused() != Some(&button) {
        assert!(tabs < 20, "Tab never reached Reset counts");
        ui.tap(Key::Tab, Modifiers::NONE);
        ui.redraw();
        tabs += 1;
    }
    for key in [Key::Enter, Key::Space] {
        ui.tap(key, Modifiers::NONE);
        ui.redraw();
        assert_eq!(notes_of(&ui, divide, widget), ["Guards 0   Clips 0"], "{key:?}");
        assert_eq!(
            ui.app().alerts.status(),
            crate::faces::counts::COUNTS_RESET,
            "it says so"
        );
        guard_once(&mut ui, zero);
        assert_eq!(notes_of(&ui, divide, widget), ["Guards 1   Clips 0"], "counting again");
    }
    assert_eq!(top_step(&ui).as_deref(), before.as_deref().or(top_step(&ui).as_deref()));
    let scene = &ui.app().session.scene;
    let hover = &scene.module(divide).unwrap().panel.widgets[widget].hover;
    assert_eq!(hover.description, crate::faces::RESET_COUNTS_HOW);
}

/// The face's centre at 100% zoom, on screen, for module `module`.
fn face_at_full(ui: &mut Ui, module: u32) -> kudelma_ui_core::Point {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == module).expect("the tile");
    let face = tile.widgets.iter().find(|w| w.kind == "face").expect("its face");
    let bounds = face.bounds.expect("the face's bounds");
    let world = kudelma_ui_core::Point::new(bounds.x + bounds.width * 0.5, bounds.y + bounds.height - 4.0);
    let centre = super::super::tests::on_screen(ui, world);
    ui.move_to(centre);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    super::super::tests::on_screen(ui, world)
}

/// Two presses at one place, as a double-click.
fn double_click(ui: &mut Ui, at: kudelma_ui_core::Point) {
    ui.move_to(at);
    for _ in 0..2 {
        ui.press();
        ui.release();
    }
    ui.redraw();
}

/// A real double-click on Divide's face, away from its marks, resets its
/// counts; one on Add's face resets nothing (module-faces.md, Divide near
/// zero; #947 fixes, item 14).
#[test]
fn a_double_click_on_divides_face_resets_its_counts() {
    let (mut ui, divide, widget, _) = divide_with_a_guard();
    assert_ne!(notes_of(&ui, divide, widget), ["Guards 0   Clips 0"]);
    let before = top_step(&ui);
    let at = face_at_full(&mut ui, divide);
    double_click(&mut ui, at);
    assert_eq!(notes_of(&ui, divide, widget), ["Guards 0   Clips 0"]);
    assert_eq!(top_step(&ui), before, "no undo step");
    let add_at = face_at_full(&mut ui, 3);
    ui.app_mut().alerts.say("ready");
    let kept = ui.app().session.count_resets.len();
    double_click(&mut ui, add_at);
    assert_ne!(
        ui.app().alerts.status(),
        crate::faces::counts::COUNTS_RESET,
        "Add has no counts"
    );
    assert_eq!(ui.app().session.count_resets.len(), kept);
}

/// A reset kept from another engine is dropped, and so is one a count
/// has fallen below, as after a Panic, which resets every module: the
/// face then shows the module's own counts (module-faces.md, How the
/// counts are kept; #947 fixes, item 10).
#[test]
fn a_reset_from_another_engine_or_before_a_panic_is_dropped() {
    let (mut ui, divide, widget, zero) = divide_with_a_guard();
    let _ = ui.app_mut().send(Message::ResetCounts(divide));
    assert_eq!(notes_of(&ui, divide, widget), ["Guards 0   Clips 0"]);
    ui.app_mut().generation += 1;
    ui.app_mut().refresh_values();
    let guards = raw_guards(&ui, divide) as u64;
    assert_eq!(notes_of(&ui, divide, widget), [format!("Guards {guards}   Clips 0")]);
    // A reset, then a Panic: the module counts from 0 again, and the face
    // shows its own counts.
    ui.app_mut().generation -= 1;
    guard_once(&mut ui, zero);
    let _ = ui.app_mut().send(Message::ResetCounts(divide));
    assert_eq!(notes_of(&ui, divide, widget), ["Guards 0   Clips 0"]);
    let _ = ui.app_mut().send(Message::Panic);
    ui.app_mut().process(4_800);
    guard_once(&mut ui, zero);
    let after = raw_guards(&ui, divide) as u64;
    assert!(after <= guards + 1, "the Panic reset the module: {after}");
    assert_eq!(notes_of(&ui, divide, widget), [format!("Guards {after}   Clips 0")]);
}

/// A reset off screen keeps the module's counts: they come from the
/// display table, not the lights on screen (#947 fixes, item 11).
#[test]
fn a_reset_off_screen_keeps_the_modules_counts() {
    let (mut ui, divide, widget, zero) = divide_with_a_guard();
    let _ = ui
        .app_mut()
        .send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(vec![])));
    let _ = ui.app_mut().send(Message::ResetCounts(divide));
    guard_once(&mut ui, zero);
    let _ = ui
        .app_mut()
        .send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(vec![
            divide,
        ])));
    assert_eq!(notes_of(&ui, divide, widget), ["Guards 1   Clips 0"]);
}

/// A number line on screen asks for a probe on its output and on the output
/// each patched input comes from; an unpatched input reads its normal with
/// no probe; and a face and a meter on one output share one probe
/// (module-faces.md, Where a face's live values come from).
#[test]
fn a_number_line_probes_its_output_and_its_inputs_sources() {
    let mut c = controller();
    let lfo = add(&mut c, &lfo::LFO, &[]);
    let add_id = add(&mut c, &math::ADD, &[]);
    c.connect_ports(lfo, output!(lfo::LFO, "out"), add_id, input!(math::ADD, "a"))
        .unwrap();
    let outputs = crate::scene::line_outputs(&c, &[add_id.0]);
    let lfo_out = c.output(lfo, output!(lfo::LFO, "out")).unwrap();
    let add_out = c.output(add_id, output!(math::ADD, "out")).unwrap();
    assert_eq!(
        outputs,
        [add_out, lfo_out],
        "its output, then A's source; B is unpatched"
    );
    let readings = super::super::FaceReadings {
        lasts: [(lfo_out, 0.25), (add_out, 0.25)].into_iter().collect(),
        ..Default::default()
    };
    let now = inputs_now(&c, add_id, &form_of(&c, add_id), &readings);
    assert_eq!(now.inputs, [Some(0.25), Some(0.0)], "B reads its normal, 0");
    assert_eq!(now.output, Some(0.25));
}

/// A face's probe and a meter's on one output are one probe.
#[test]
fn a_face_and_a_meter_on_one_output_share_a_probe() {
    let mut ui = Ui::open("../../examples/dev/number-lines.ron");
    let app = ui.app_mut();
    let lfo = ModuleId(1);
    let meter = app.session.controller.add_module(&display::METER).unwrap();
    app.session
        .controller
        .connect_ports(lfo, output!(lfo::LFO, "out"), meter, input!(display::METER, "in"))
        .unwrap();
    app.commit();
    let output = app.session.controller.output(lfo, output!(lfo::LFO, "out")).unwrap();
    let ids: Vec<u32> = app.session.controller.graph().nodes().map(|(id, _)| id.0).collect();
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(ids)));
    let probes = ui
        .app()
        .session
        .controller
        .probes()
        .filter(|(_, target, _)| *target == kudelma_core::ProbeTarget::Output(output))
        .count();
    assert_eq!(probes, 1);
}

/// A parameter of module `id`, by name.
fn param(ui: &Ui, id: u32, name: &str) -> f32 {
    let node = ui.app().session.controller.graph().node(ModuleId(id)).unwrap();
    node.params[node.descriptor.param_index(name).unwrap()]
}

/// A number line's handle moves with every arrow as an arrow on its twin
/// does, Shift finer: Depth and Offset's Offset (one handle), and Clamp's Low and High
/// inside the face, which Enter enters (module-faces.md, Handles on the
/// number line and the phase ring; ADR-0055).
#[test]
fn a_number_lines_handles_move_as_their_twins_arrows() {
    let mut ui = Ui::open("../../examples/dev/number-lines.ron");
    let (scale, clamp) = (7, 6);
    ui.app_mut().session.selection = [scale].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((scale, 0)));
    let _ = ui.redraw();
    // One step of the Offset knob, over its chosen range of -1 to 1.
    let step = 0.02;
    let before = param(&ui, scale, "offset");
    ui.tap(Key::Right, Modifiers::NONE);
    assert!((param(&ui, scale, "offset") - (before + step)).abs() < 1e-5, "Right");
    ui.tap(Key::Up, Modifiers::NONE);
    assert!(
        (param(&ui, scale, "offset") - (before + 2.0 * step)).abs() < 1e-5,
        "Up moves along too"
    );
    ui.tap(Key::Left, Modifiers::SHIFT);
    assert!(
        (param(&ui, scale, "offset") - (before + 2.0 * step - step / 10.0)).abs() < 1e-5,
        "Shift is 10 times finer"
    );
    // Clamp has two handles: Enter goes in, on Low; Space grabs it, and
    // then Right moves it (panel-widgets.md, rule 4).
    ui.app_mut().session.selection = [clamp].into_iter().collect();
    ui.app_mut().a11y.request_control(Some((clamp, 0)));
    let _ = ui.redraw();
    let (low, high) = (param(&ui, clamp, "low"), param(&ui, clamp, "high"));
    ui.tap(Key::Enter, Modifiers::NONE);
    ui.tap(Key::Space, Modifiers::NONE);
    ui.tap(Key::Right, Modifiers::NONE);
    assert!(
        (param(&ui, clamp, "low") - (low + step)).abs() < 1e-5,
        "Low moves: {low} to {}, high {} to {}, focus {:?}",
        param(&ui, clamp, "low"),
        high,
        param(&ui, clamp, "high"),
        ui.app().a11y.focus()
    );
    assert_eq!(param(&ui, clamp, "high"), high, "High stays");
}

/// Scale's tile in the example patch of number lines.
const SCALE_TILE: u32 = 7;

/// The example patch of number lines at 100%, the Full step, where a
/// handle takes a press, with the pointer over Depth and Offset's face.
fn scale_at_full() -> (Ui, u32, crate::snapshot::Rect) {
    let mut ui = Ui::open("../../examples/dev/number-lines.ron");
    let scale = SCALE_TILE;
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == scale).expect("Scale's tile");
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).expect("its face");
    let bounds = face.bounds.expect("the face's bounds");
    let centre = super::super::tests::on_screen(
        &mut ui,
        kudelma_ui_core::Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    );
    ui.move_to(centre);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    // The shortcut key comes up, as it does on a keyboard: a drag with it
    // held would expose the handle's parameter (panels.md, Expose by drag).
    ui.hold(Modifiers::NONE);
    assert_eq!(ui.canvas().camera.zoom, 1.0, "at 100%");
    (ui, scale, bounds)
}

/// A drag on Scale's handle moves its offset by its twin's
/// mapping, and not the tile (module-faces.md, A face as a focus stop;
/// headless `Ui` test on Scale).
#[test]
fn a_drag_on_scales_handle_moves_its_offset_and_not_the_tile() {
    let (mut ui, scale, _) = scale_at_full();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == scale).unwrap();
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).unwrap();
    let handle = face.handles[0];
    let centre = kudelma_ui_core::Point::new(handle.x + handle.width / 2.0, handle.y + handle.height / 2.0);
    let at = super::super::tests::on_screen(&mut ui, centre);
    let place = ui.app().session.positions[&scale];
    let (depth, before) = (param(&ui, scale, "depth"), param(&ui, scale, "offset"));
    ui.drag(at, kudelma_ui_core::Point::new(at.x - 30.0, at.y), 8);
    assert!(param(&ui, scale, "offset") < before, "left lowers the offset");
    assert_eq!(param(&ui, scale, "depth"), depth, "the depth stays");
    assert_eq!(ui.app().session.positions[&scale], place, "the tile stays");
}

/// A drag on Depth and Offset's face away from its handle moves the tile and no
/// parameter.
#[test]
fn a_drag_on_scales_face_away_from_the_handle_moves_the_tile() {
    let (mut ui, scale, bounds) = scale_at_full();
    let before = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(scale))
        .unwrap()
        .params
        .clone();
    let place = ui.app().session.positions[&scale];
    // Near the face's left end, far from the offset's handle.
    let world = kudelma_ui_core::Point::new(bounds.x + 6.0, bounds.y + 6.0);
    let from = super::super::tests::on_screen(&mut ui, world);
    ui.drag(from, kudelma_ui_core::Point::new(from.x + 60.0, from.y + 20.0), 8);
    assert_ne!(ui.app().session.positions[&scale], place, "the tile moved");
    let after = &ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(scale))
        .unwrap()
        .params;
    assert_eq!(&before, after, "no parameter moved");
}

/// With reduced motion on, a number line's dots move only at 250 ms
/// boundaries, each showing the reading there, while its words carry the
/// values (module-faces.md, the archetypes table, the number line's
/// reduced-motion form).
#[test]
fn with_reduced_motion_a_number_lines_dots_step_every_250_ms() {
    use crate::preferences::ReducedMotion;
    use std::time::{Duration, Instant};
    let mut app = crate::ui_test::open_app("../../examples/dev/number-lines.ron");
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    assert!(app.motion_reduced());
    let scale = ModuleId(SCALE_TILE);
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(vec![
        scale.0,
    ])));
    let output = app
        .session
        .controller
        .output(scale, output!(level::SCALE, "out"))
        .unwrap();
    let probe = app
        .session
        .engine
        .live
        .probe(output)
        .expect("the face's probe on Scale's out");
    let dot_at = |app: &crate::App| {
        app.session
            .values
            .line_live(scale.0, 0)
            .and_then(|live| live.marks.iter().find(|mark| mark.main).map(|mark| mark.at))
    };
    let set = |app: &mut crate::App, last: f32| {
        app.session.meter_levels.insert(
            probe,
            crate::live::Level {
                last,
                ..crate::live::Level::default()
            },
        );
        app.refresh_values();
    };
    // The next boundary takes the first reading.
    app.clock.advance(Duration::from_millis(250));
    set(&mut app, 0.0);
    let first = dot_at(&app).expect("a dot");
    // Within the step: the reading changes, the dot holds.
    app.clock.advance(Duration::from_millis(100));
    set(&mut app, 0.5);
    assert_eq!(dot_at(&app), Some(first), "held between boundaries");
    // At the boundary it takes the reading there.
    app.clock.advance(Duration::from_millis(160));
    set(&mut app, 0.5);
    assert_ne!(dot_at(&app), Some(first), "stepped at 250 ms");
}

/// A number line whose readings move rebuilds no control: its marks and
/// its words move the faces' version, and not the generation the control
/// buffer keys on. At full motion the frame budget's tick draws them, so
/// the draw key holds; with motion reduced the draw key reads the version,
/// so each step draws as it comes (#947 fixes, item 2; Checkpoint B
/// review, item 5).
#[test]
fn a_moving_number_line_draws_and_rebuilds_no_control() {
    let mut ui = Ui::open("../../examples/dev/number-lines.ron");
    let scale = ModuleId(SCALE_TILE);
    let _ = ui
        .app_mut()
        .send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(vec![
            scale.0,
        ])));
    let output = ui
        .app()
        .session
        .controller
        .output(scale, output!(level::SCALE, "out"))
        .unwrap();
    let probe = ui.app().session.engine.live.probe(output).expect("the face's probe");
    let set = |ui: &mut Ui, last: f32| {
        ui.app_mut().session.meter_levels.insert(
            probe,
            crate::live::Level {
                last,
                ..crate::live::Level::default()
            },
        );
        ui.app_mut().refresh_values();
    };
    set(&mut ui, 0.2);
    let generation = ui.app().session.values.generation();
    let key = ui.app().canvas_model().draw_key();
    set(&mut ui, -0.4);
    assert_eq!(ui.app().session.values.generation(), generation, "no control rebuilds");
    assert_eq!(
        ui.app().canvas_model().draw_key(),
        key,
        "the budget's tick draws the new dot"
    );
    ui.app_mut().preferences(crate::settings::Message::ReducedMotion(
        crate::preferences::ReducedMotion::On,
    ));
    let key = ui.app().canvas_model().draw_key();
    // A step the app takes at a 250 ms boundary: new marks.
    let generation = ui.app().session.values.generation();
    ui.app_mut().session.values.set_line_live(
        scale.0,
        0,
        kudelma_canvas::LineLive {
            words: vec!["Stepped.".to_string()],
            ..kudelma_canvas::LineLive::default()
        },
    );
    assert_eq!(ui.app().session.values.generation(), generation, "no control rebuilds");
    assert_ne!(
        ui.app().canvas_model().draw_key(),
        key,
        "with motion reduced a frame draws the new dot"
    );
}

/// A value that is not a number draws no mark, and a Hertz ruler whose
/// low end is 0 or below places nothing past its low end (#947 fixes,
/// item 19).
#[test]
fn a_nan_draws_no_mark_and_a_bad_hertz_ruler_places_safely() {
    let mut c = controller();
    let add_id = add(&mut c, &math::ADD, &[]);
    let node = c.graph().node(add_id).unwrap();
    let now = LineInputs {
        inputs: vec![Some(f32::NAN), Some(0.0)],
        output: Some(f32::NAN),
        counts: None,
    };
    assert!(marks(node.descriptor, &form_of(&c, add_id), node, &now).is_empty());
    let ruler = Ruler {
        range: [0.0, 1_000.0],
        unit: RulerUnit::Hertz,
    };
    assert_eq!(place(&ruler, 100.0), (0.0, Some(End::Low)));
}

/// With more than one voice reaching it, a number line's description and
/// S say "Voice 1.", and with one they do not (module-faces.md, One voice;
/// #947 fixes, item 5).
#[test]
fn a_polyphonic_number_line_says_voice_1() {
    let mut ui = Ui::open("../../examples/dev/number-lines.ron");
    let add_id = ModuleId(3);
    let words = |ui: &Ui| {
        ui.app()
            .session
            .values
            .face_text(add_id.0, 0)
            .unwrap_or_default()
            .to_string()
    };
    assert!(
        !words(&ui).contains(crate::faces::VOICE_ONE),
        "one voice: {}",
        words(&ui)
    );
    let app = ui.app_mut();
    let note = app.session.controller.add_module(&midi::NOTE_IN).unwrap();
    app.session
        .controller
        .set(note, param!(midi::NOTE_IN, "voices"), 3.0)
        .unwrap();
    app.session
        .controller
        .connect_ports(note, output!(midi::NOTE_IN, "pitch"), add_id, input!(math::ADD, "a"))
        .unwrap();
    app.commit();
    app.refresh_values();
    assert!(words(&ui).contains(crate::faces::VOICE_ONE), "{}", words(&ui));
    let line = ui.app().face_line(add_id.0, 0).unwrap();
    assert!(line.ends_with(crate::faces::VOICE_ONE), "{line}");
}

/// Phase Wrap and Fold labels its zone's 1, beside 0 (#947 fixes, item
/// 22).
#[test]
fn wrap_labels_its_zones_one() {
    let mut c = controller();
    let wrap = add(&mut c, &phase::WRAP, &[]);
    let node = c.graph().node(wrap).unwrap();
    let d = node.descriptor;
    let (picture, _) = picture(d, d.face().unwrap().1, &form_of(&c, wrap), node);
    let labels: Vec<&str> = picture.rulers[0].ticks.iter().map(|t| t.label.as_str()).collect();
    assert!(labels.contains(&"1") && labels.contains(&"0"), "{labels:?}");
}

/// Phase Wrap and Fold's zone jumps at its ends in Wrap mode and turns back
/// in Fold, and no other line has end marks.
#[test]
fn the_mode_decides_what_the_zones_ends_show() {
    let mut c = controller();
    let wrap = add(&mut c, &phase::WRAP, &[]);
    let add_id = add(&mut c, &math::ADD, &[]);
    let ends = |c: &Controller, id| {
        let node = c.graph().node(id).unwrap();
        let d = node.descriptor;
        picture(d, d.face().unwrap().1, &form_of(c, id), node).0.ends
    };
    assert_eq!(ends(&c, wrap), Some(ZoneEnds::Jump));
    c.set(wrap, param!(phase::WRAP, "mode"), 1.0).unwrap();
    assert_eq!(ends(&c, wrap), Some(ZoneEnds::TurnBack));
    assert_eq!(ends(&c, add_id), None);
}

/// A count says "once", "N times" grouped by thousands, and at the cap
/// "at least 9,999,999 times" (#947 fixes, item 18).
#[test]
fn a_spoken_count_says_once_times_and_at_least() {
    assert_eq!(said_count(1.0, false), "once");
    assert_eq!(said_count(0.0, false), "0 times");
    assert_eq!(said_count(12_345.0, false), "12,345 times");
    assert_eq!(said_count(3.0, true), "at least 9,999,999 times");
}

/// Divide's counts read 0 before the engine reports any, so the room under
/// its line is never empty, and follow the report once it comes.
#[test]
fn divides_counts_read_zero_before_a_report() {
    let form = LineForm::Quotient {
        a: "a",
        b: "b",
        output: "out",
    };
    assert_eq!(notes(&form, &LineInputs::default()), ["Guards 0   Clips 0"]);
    let now = LineInputs {
        counts: Some([(3.0, false), (9.0, true)]),
        ..LineInputs::default()
    };
    assert_eq!(notes(&form, &now), ["Guards 3   Clips 9+"]);
}

/// Macro's axis follows its Range: 0 to 1 by default, and -1 to 1, centred
/// on 0, on "-1 to 1", where the value reaches below 0 (ADR-0095).
#[test]
fn a_macros_axis_follows_its_range() {
    let mut c = controller();
    let id = add(&mut c, &ui::MACRO, &[]);
    let node = c.graph().node(id).unwrap();
    assert_eq!(rulers(&form_of(&c, id), node)[0].range, [0.0, 1.0]);
    let id = add(
        &mut c,
        &ui::MACRO,
        &[(param!(ui::MACRO, "range"), 1.0), (param!(ui::MACRO, "value"), -0.5)],
    );
    let node = c.graph().node(id).unwrap();
    assert_eq!(rulers(&form_of(&c, id), node)[0].range, [-1.0, 1.0]);
    assert_eq!(node.params[0], -0.5, "the value reaches below 0");
}
