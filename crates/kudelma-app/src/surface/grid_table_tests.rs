//! Every edit on a tile with a whole crossing grid, with its module present
//! and missing, and with the grid exposed once or again further out: each
//! with an assignment and a MIDI mapping by a part's name, saved and
//! opened again (sub-patches.md, Exposing a whole crossing grid). Graph and
//! file only, no audio.

use super::app_tests::app_of;
use crate::App;
use kudelma_core::{SavedValue, param};
use kudelma_modules::route::MATRIX;

/// The kind a missing module has in these files.
const MISSING: &str = "acme.future.router@1";

/// A patch with tile 1, a Sine 5 that modulates it, and a MIDI mapping on
/// it, both by the part's name. `nested` puts the Matrix one level further
/// in, its grid exposed again outside as Mixer. `missing` makes the
/// Matrix a module this build does not have.
fn fixture(nested: bool, missing: bool) -> String {
    let matrix = if missing { MISSING.to_string() } else { MATRIX.kind() };
    let sine = kudelma_modules::osc::OSCILLATOR.kind();
    let voice = format!(
        r#""voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [PatchModule(id: 3, kind: "{matrix}", position: Some((0.0, 0.0)))],
            exposed: [Exposed(name: "Routing", module: 3, control: "crossings")],
        ),"#
    );
    let (part, outer, key) = match nested {
        false => ("Routing in1_to_out2", String::new(), "voice"),
        true => (
            "Mixer in1_to_out2",
            r#""rack": SubPatch(
            metadata: Metadata(name: "Rack"),
            modules: [PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((0.0, 0.0)))],
            exposed: [Exposed(name: "Mixer", module: 2, control: "Routing")],
        ),"#
            .to_string(),
            "rack",
        ),
    };
    format!(
        r#"Patch(
    version: 1,
    metadata: Metadata(name: "Grid"),
    subpatches: {{
        {voice}
        {outer}
    }},
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", params: {{"{part}": 0.5}}, subpatch: Some("{key}"), position: Some((0.0, 0.0))),
        PatchModule(id: 4, kind: "core.clock.transport@1", position: Some((0.0, 400.0))),
        PatchModule(id: 5, kind: "{sine}", position: Some((0.0, 800.0))),
    ],
    modulation: [PatchModulation(source: (5, "out"), target: (1, "{part}"), depth: 0.25)],
    midi: [PatchMidiMapping(target: (1, "{part}"), channel: 0, controller: 7)],
)"#
    )
}

/// What `app` holds of the grid: In 1 to out 2 on every Matrix or missing
/// module in id order, then how many assignments and mappings it has.
fn state(app: &App) -> (Vec<Option<SavedValue>>, usize, usize) {
    let graph = app.session.controller.graph();
    let routers = graph.nodes().filter(|(_, node)| {
        node.descriptor.id == MATRIX.id || node.unknown.as_ref().is_some_and(|u| u.kind == MISSING)
    });
    let values = routers.map(|(_, node)| node.saved_param("in1_to_out2")).collect();
    (values, graph.assignments().count(), graph.midi_mappings().count())
}

/// [`fixture`] with one exposed crossing, In 1 to out 2, in place of each
/// grid: what a grid must behave as.
fn single(nested: bool, missing: bool) -> String {
    fixture(nested, missing)
        .replace(r#"control: "crossings""#, r#"param: "in1_to_out2""#)
        .replace(r#"control: "Routing""#, r#"param: "Routing""#)
        .replace(" in1_to_out2\"", "\"")
}

/// The state of the patch `saved` once its missing module is back.
fn with_the_module_back(saved: &str) -> (Vec<Option<SavedValue>>, usize, usize) {
    state(&app_of(&saved.replace(MISSING, &MATRIX.kind())))
}

/// Checks `app` after `edit`: it saves, the saved file opens to the same
/// state and saves the same text, and, with the module back, it plays as
/// `like`, the same edit on one exposed crossing, does, and every
/// assignment and mapping reaches In 1 to out 2.
fn check(app: &App, like: &App, edit: &str, case: &str) {
    let what = format!("{edit}, {case}");
    let before = state(app);
    assert!(before.1 >= 1 && before.2 >= 1, "{what}: the links stay: {before:?}");
    let saved = app.current_patch().to_ron().expect("the patch saves");
    let again = app_of(&saved);
    assert_eq!(state(&again), before, "{what}: opens the same: {saved}");
    let resaved = again.current_patch().to_ron().expect("it saves again");
    assert_eq!(resaved, saved, "{what}: saves the same");
    assert_eq!(before, state(like), "{what}: as one crossing");
    let like_saved = like.current_patch().to_ron().expect("the single patch saves");
    let expected = with_the_module_back(&like_saved);
    assert!(!expected.0.is_empty(), "{what}: a Matrix: {saved}");
    assert_eq!(
        with_the_module_back(&saved),
        expected,
        "{what}: plays as one crossing: {saved}"
    );
    let back = app_of(&saved.replace(MISSING, &MATRIX.kind()));
    let crossing = param!(MATRIX, "in1_to_out2").index();
    let graph = back.session.controller.graph();
    let at_matrix = |id: kudelma_core::ModuleId| graph.node(id).is_some_and(|n| n.descriptor.id == MATRIX.id);
    for (_, a) in graph.assignments() {
        assert!(at_matrix(a.target) && a.param == crossing, "{what}: assignment {a:?}");
    }
    for (_, m) in graph.midi_mappings() {
        assert!(at_matrix(m.target) && m.param == crossing, "{what}: mapping {m:?}");
    }
}

/// Sends a mode change for tile 1.
fn mode(app: &mut App, mode: kudelma_patch::Mode) {
    let _ = app.send(crate::Message::Mode(crate::modes::Message::SetMode { tile: 1, mode }));
}

/// An edit on tile 1, by name.
type Edit = (&'static str, fn(&mut App));

/// The edits, by name.
const EDITS: [Edit; 8] = [
    ("nothing", |_| {}),
    ("make sub-patch", |app| {
        let _ = app.send(crate::Message::MakeSubPatch(1));
    }),
    ("layer and back", |app| {
        mode(app, kudelma_patch::Mode::Layer);
        mode(app, kudelma_patch::Mode::Single);
    }),
    ("select and back", |app| {
        mode(app, kudelma_patch::Mode::Select);
        mode(app, kudelma_patch::Mode::Single);
    }),
    ("layer with a second member", |app| {
        mode(app, kudelma_patch::Mode::Layer);
        let _ = app.send(crate::Message::Mode(crate::modes::Message::AddMember(1)));
    }),
    ("dissolve", |app| {
        let _ = app.send(crate::Message::DissolveSubPatch(1));
    }),
    ("copy and paste", |app| {
        app.session.selection = std::collections::BTreeSet::from([1, 5]);
        let text = app.copy().expect("the tiles copy");
        app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
        app.paste(
            kudelma_ui_core::Point::new(600.0, 0.0),
            kudelma_ui::ClipboardText::Text(text),
        );
    }),
    ("delete and undo", |app| {
        let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Delete(vec![1])));
        let _ = app.send(crate::Message::Undo);
    }),
];

/// Every edit, with the module present and missing, and the grid once and
/// nested, keeps the file whole: it saves, opens the same, and plays as
/// one exposed crossing does, once the module is back.
#[test]
fn every_edit_keeps_a_grid_whole_present_or_missing_once_or_nested() {
    let mut failures = Vec::new();
    for nested in [false, true] {
        for missing in [false, true] {
            let case = format!("nested {nested}, missing {missing}");
            for (edit, apply) in EDITS {
                let mut app = app_of(&fixture(nested, missing));
                apply(&mut app);
                let mut like = app_of(&single(nested, missing));
                apply(&mut like);
                let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&app, &like, edit, &case)));
                if let Err(panic) = run {
                    let text = panic
                        .downcast_ref::<String>()
                        .cloned()
                        .unwrap_or_else(|| "a panic".to_string());
                    failures.push(text.chars().take(400).collect::<String>());
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} cases fail:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
