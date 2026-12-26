//! Exposing, unexposing and renaming a whole crossing grid, with the
//! takeover of crossings exposed one by one (sub-patches.md, Exposing a
//! whole crossing grid).

use super::*;
use crate::{ExposedControl, ItemRef};

/// A sub-patch whose Matrix has two crossings exposed one by one, one of
/// them with a narrower range, and the front panel exposing that one again
/// as Wide.
const SINGLES: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Singles"),
    modules: [
        PatchModule(id: 2, kind: "core.struct.subpatch@1", params: {"In 1 to out 2": 0.25}, subpatch: Some("voice")),
    ],
    exposed: [
        Exposed(name: "Wide", module: 2, param: "In 1 to out 2"),
    ],
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 3, kind: "core.route.matrix@1"),
            ],
            exposed: [
                Exposed(name: "In 1 to out 2", module: 3, param: "in1_to_out2", range: Some((0.0, 0.5))),
                Exposed(name: "Mute 3", module: 3, param: "mute_in3_to_out3"),
            ],
        ),
    },
)"#;

/// The Voice level of [`SINGLES`].
fn voice() -> ModulePath {
    ModulePath::top(2)
}

/// The Matrix's `in1_to_out2` as it plays.
fn level_of(controller: &Controller, hierarchy: &Hierarchy) -> f32 {
    let node = controller.graph().node(matrix(hierarchy)).unwrap();
    node.params[param!(MATRIX, "in1_to_out2").index()]
}

/// [`SINGLES`] with the Matrix's grid exposed on Voice, synced.
fn exposed() -> (Controller, Hierarchy, ExposedControl) {
    let (mut controller, mut hierarchy) = load_text(SINGLES);
    let done = (hierarchy.expose_control(controller.graph(), &voice(), 3, "crossings")).expect("the grid exposes");
    hierarchy.sync(&mut controller).expect("the sync");
    (controller, hierarchy, done)
}

/// Exposing the grid takes over the crossings exposed one by one: their
/// items go, the grid has all 32 parts, the value that plays stays, the
/// front panel's Wide now reaches the grid's part, and the narrower range
/// is dropped and named. Saved and opened again, it is the same.
#[test]
fn exposing_a_grid_takes_over_its_single_crossings() {
    let (controller, hierarchy, done) = exposed();
    assert_eq!(done.taken, ["In 1 to out 2", "Mute 3"]);
    assert_eq!(done.ranges_dropped, ["In 1 to out 2"]);
    let items = hierarchy.surface_items(&voice());
    assert_eq!(items.len(), 32, "the grid's parts only");
    assert!(items.iter().all(|e| e.grid.is_some()), "no single crossing is left");
    assert!(items.iter().all(|e| e.range.is_none()), "every part has the full range");
    assert_eq!(level_of(&controller, &hierarchy), 0.25, "the value that plays stays");
    let part = format!("{} in1_to_out2", done.name);
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert_eq!(saved.subpatches["voice"].exposed.len(), 1, "one entry for the grid");
    assert_eq!(saved.exposed[0].item, ItemRef::param(&part), "Wide follows to the part");
    let values = &saved.modules[0].params;
    assert_eq!(values[&part], SavedValue::Number(0.25));
    let (again, reopened) = load(&saved);
    assert_eq!(level_of(&again, &reopened), 0.25);
    assert_eq!(text(&written(&reopened, &again, &Metadata::default())), text(&saved));
}

/// Exposing a grid that is exposed already changes nothing and gives its
/// name.
#[test]
fn exposing_a_grid_twice_changes_nothing() {
    let (controller, mut hierarchy, done) = exposed();
    let before = hierarchy.surface_items(&voice()).to_vec();
    let again = hierarchy
        .expose_control(controller.graph(), &voice(), 3, "crossings")
        .unwrap();
    assert_eq!(again.name, done.name);
    assert!(again.taken.is_empty());
    assert_eq!(hierarchy.surface_items(&voice()), before);
}

/// Exposing the grid again on the front panel, where Wide exposes one of
/// its crossings, takes Wide over the same way, level by level.
#[test]
fn exposing_a_grid_again_outside_takes_over_there_too() {
    let (mut controller, mut hierarchy, done) = exposed();
    let outer = hierarchy
        .expose_control(controller.graph(), &ModulePath::root(), 2, &done.name)
        .unwrap();
    hierarchy.sync(&mut controller).expect("the sync");
    assert_eq!(outer.taken, ["Wide"]);
    let top = hierarchy.surface_items(&ModulePath::root());
    assert_eq!(top.len(), 32);
    assert!(top.iter().all(|e| e.grid.as_ref().is_some_and(|g| g.key == done.name)));
    assert_eq!(level_of(&controller, &hierarchy), 0.25);
}

/// Unexpose takes every part off at once, and off the front panel, which
/// exposed one of them again; the value that plays stays.
#[test]
fn unexposing_a_grid_takes_every_part_off_at_every_level() {
    let (mut controller, mut hierarchy, done) = exposed();
    assert!(hierarchy.unexpose_control(&voice(), &done.name));
    hierarchy.sync(&mut controller).expect("the sync");
    assert!(hierarchy.surface_items(&voice()).is_empty());
    assert!(
        hierarchy.surface_items(&ModulePath::root()).is_empty(),
        "Wide went with it"
    );
    assert_eq!(level_of(&controller, &hierarchy), 0.25);
    assert!(
        !hierarchy.unexpose_control(&voice(), &done.name),
        "nothing is left to take off"
    );
}

/// Rename gives every part the new name, and the front panel follows; a
/// name another item has, or one a part would take, is refused.
#[test]
fn renaming_a_grid_renames_every_part_and_what_follows() {
    let (mut controller, mut hierarchy, done) = exposed();
    let renamed = hierarchy.rename_control(&voice(), &done.name, "  Mix ").unwrap();
    assert_eq!(renamed.as_deref(), Some("Mix"));
    hierarchy.sync(&mut controller).expect("the sync");
    let items = hierarchy.surface_items(&voice());
    assert!(
        items
            .iter()
            .all(|e| e.name.starts_with("Mix ") && e.grid.as_ref().unwrap().name == "Mix")
    );
    assert_eq!(
        hierarchy.surface_items(&ModulePath::root())[0].item,
        ItemRef::param("Mix in1_to_out2")
    );
    assert_eq!(level_of(&controller, &hierarchy), 0.25);
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert_eq!(saved.modules[0].params["Mix in1_to_out2"], SavedValue::Number(0.25));
    assert_eq!(hierarchy.rename_control(&voice(), "Mix", "Mix"), Ok(None));
    assert_eq!(
        hierarchy.rename_control(&voice(), "Gone", "Other"),
        Err(RenameRefusal::Gone)
    );
    assert!(matches!(
        hierarchy.rename_control(&voice(), "Mix", " "),
        Err(RenameRefusal::Empty(_))
    ));
}

/// A rename to a name that a part would make, which another item has, is
/// refused and changes nothing; the grid of a module this build does not
/// have is not exposed.
#[test]
fn a_taken_name_and_a_missing_module_are_refused() {
    let with_filter = SINGLES
        .replace(
            r#"                PatchModule(id: 3, kind: "core.route.matrix@1"),"#,
            r#"                PatchModule(id: 3, kind: "core.route.matrix@1"),
                PatchModule(id: 4, kind: "core.filter.multimode@2"),"#,
        )
        .replace(
            r#"Exposed(name: "Mute 3", module: 3, param: "mute_in3_to_out3"),"#,
            r#"Exposed(name: "Mute 3", module: 3, param: "mute_in3_to_out3"),
                Exposed(name: "Mix in1_to_out1", module: 4, param: "cutoff"),"#,
        );
    let (mut controller, mut hierarchy) = load_text(&with_filter);
    let done = hierarchy
        .expose_control(controller.graph(), &voice(), 3, "crossings")
        .unwrap();
    hierarchy.sync(&mut controller).expect("the sync");
    let before = hierarchy.surface_items(&voice()).to_vec();
    let refused = hierarchy.rename_control(&voice(), &done.name, "Mix");
    assert_eq!(refused, Err(RenameRefusal::Taken("Mix in1_to_out1".to_string())));
    assert_eq!(hierarchy.surface_items(&voice()), before, "nothing changed");
    let missing = SINGLES.replace(&MATRIX.kind(), "acme.future.router@1");
    let (controller, mut hierarchy) = load_text(&missing);
    let refused = hierarchy.expose_control(controller.graph(), &voice(), 3, "crossings");
    assert!(refused.unwrap_err().contains("is not in this build"));
}

/// [`SINGLES`] with a designed panel at Voice, a knob and a toggle for the
/// two singles, and one on the front panel, a knob for Wide.
fn designed() -> String {
    SINGLES
        .replace(
            r#"                Exposed(name: "Mute 3", module: 3, param: "mute_in3_to_out3"),
            ],"#,
            r#"                Exposed(name: "Mute 3", module: 3, param: "mute_in3_to_out3"),
            ],
            panel: Some(Panel(size: (12, 10), widgets: [
                Widget(kind: Knob, at: (0, 0), bind: "In 1 to out 2"),
                Widget(kind: Toggle, at: (3, 0), bind: "Mute 3"),
            ])),"#,
        )
        .replace(
            r#"        Exposed(name: "Wide", module: 2, param: "In 1 to out 2"),
    ],"#,
            r#"        Exposed(name: "Wide", module: 2, param: "In 1 to out 2"),
    ],
    panel: Some(Panel(size: (12, 10), widgets: [
        Widget(kind: Knob, at: (0, 0), bind: "Wide"),
    ])),"#,
        )
}

/// The names the widgets of the designed panel at `level` are bound to.
fn bound(hierarchy: &Hierarchy, level: &ModulePath) -> Vec<String> {
    let panel = hierarchy.panel_at(level).expect("a designed panel");
    let mut names: Vec<String> = panel.widgets.iter().map(|w| w.bind.clone()).collect();
    names.sort();
    names
}

/// On designed panels the singles' widgets go and the grid has one widget,
/// bound to its name, at each level that exposes it. It follows a rename,
/// and Unexpose takes it off every level, with no widget left behind.
#[test]
fn a_grid_on_designed_panels_has_one_widget_through_expose_rename_and_unexpose() {
    let (mut controller, mut hierarchy) = load_text(&designed());
    assert_eq!(bound(&hierarchy, &voice()), ["In 1 to out 2", "Mute 3"]);
    let done = hierarchy
        .expose_control(controller.graph(), &voice(), 3, "crossings")
        .unwrap();
    let outer = hierarchy
        .expose_control(controller.graph(), &ModulePath::root(), 2, &done.name)
        .unwrap();
    hierarchy.sync(&mut controller).expect("the sync");
    assert_eq!(bound(&hierarchy, &voice()), std::slice::from_ref(&done.name));
    assert_eq!(
        bound(&hierarchy, &ModulePath::root()),
        std::slice::from_ref(&outer.name)
    );
    let panel = hierarchy.panel_at(&voice()).unwrap();
    assert_eq!(
        panel.widget(&done.name).map(|w| w.kind),
        Some(crate::PanelKind::Crossings)
    );
    hierarchy.rename_control(&voice(), &done.name, "Mix").unwrap();
    hierarchy.sync(&mut controller).expect("the sync");
    assert_eq!(bound(&hierarchy, &voice()), ["Mix"]);
    assert_eq!(
        bound(&hierarchy, &ModulePath::root()),
        std::slice::from_ref(&outer.name),
        "the outer name stays"
    );
    assert!(hierarchy.unexpose_control(&voice(), "Mix"));
    hierarchy.sync(&mut controller).expect("the sync");
    assert!(bound(&hierarchy, &voice()).is_empty());
    assert!(bound(&hierarchy, &ModulePath::root()).is_empty());
    let saved = written(&hierarchy, &controller, &Metadata::default());
    let (again, reopened) = load(&saved);
    assert_eq!(text(&written(&reopened, &again, &Metadata::default())), text(&saved));
}

/// A MIDI mapping and an assignment from outside on the ranged single, and
/// a stack's spread on it: Expose keeps the value, the mapping and the
/// assignment on the same crossing, through save and load, and drops the
/// spread, which no grid part has, so the file still opens.
#[test]
fn a_takeover_keeps_mappings_and_assignments_and_drops_a_spread() {
    let oscillator = kudelma_modules::osc::OSCILLATOR.kind();
    let text = SINGLES
        .replace(
            "    subpatches: {",
            "    modulation: [PatchModulation(source: (4, \"out\"), target: (2, \"In 1 to out 2\"), depth: 0.25)],\n    midi: [PatchMidiMapping(target: (2, \"In 1 to out 2\"), channel: 0, controller: 7)],\n    subpatches: {",
        )
        .replace(
            "    modules: [\n",
            &format!("    modules: [\n        PatchModule(id: 4, kind: \"{oscillator}\"),\n"),
        )
        .replace(
            r#"metadata: Metadata(name: "Voice"),"#,
            r#"metadata: Metadata(name: "Voice"), mode: Stack, copies: 2, spread: {"In 1 to out 2": 0.5},"#,
        );
    let (mut controller, mut hierarchy) = load_text(&text);
    assert_eq!(level_of(&controller, &hierarchy), 0.25);
    let done = hierarchy
        .expose_control(controller.graph(), &voice(), 3, "crossings")
        .unwrap();
    hierarchy.sync(&mut controller).expect("the sync");
    assert_eq!(done.spreads_dropped, ["In 1 to out 2"]);
    assert_eq!(level_of(&controller, &hierarchy), 0.25);
    let reaches = |controller: &Controller, hierarchy: &Hierarchy| {
        let index = param!(MATRIX, "in1_to_out2").index();
        let (_, mapping) = controller.graph().midi_mappings().next().expect("the mapping");
        let (_, assignment) = controller.graph().assignments().next().expect("the assignment");
        let matrix = matrix(hierarchy);
        assert_eq!((mapping.target, mapping.param), (matrix, index));
        assert_eq!((assignment.target, assignment.param), (matrix, index));
    };
    reaches(&controller, &hierarchy);
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert!(saved.subpatches["voice"].spread.is_empty());
    let (again, reopened) = load(&saved);
    reaches(&again, &reopened);
    assert_eq!(level_of(&again, &reopened), 0.25);
}

/// No edit on a part of a whole grid can save a file that does not open
/// again: on a stack, a spread, a range, a rename, and an Unexpose on a
/// part are each refused, and the file saves and opens with the grid
/// whole and no spread.
#[test]
fn no_edit_on_a_grid_part_saves_a_file_that_does_not_open() {
    let stack = GRID.replace(
        r#"metadata: Metadata(name: "Voice"),"#,
        r#"metadata: Metadata(name: "Voice"), mode: Stack, copies: 2,"#,
    );
    let (mut controller, mut hierarchy) = load_text(&stack);
    let level = ModulePath::top(2);
    let tile = hierarchy.id_at(&ModulePath::root(), 2).expect("the Voice tile");
    let part = "Routing in1_to_out2";
    hierarchy.set_spread(tile, part, 0.5);
    let ranged = hierarchy.set_exposed_range(controller.graph(), &level, part, Some(0.0), Some(0.5));
    assert!(ranged.is_err(), "no range on a part");
    let renamed = hierarchy.rename_exposed(controller.graph(), controller.registry(), &level, part, "Wide");
    assert_eq!(renamed, Err(RenameRefusal::GridMember));
    assert!(!hierarchy.unexpose_name(&level, part), "no Unexpose of a part");
    hierarchy.sync(&mut controller).expect("the sync");
    let saved = written(&hierarchy, &controller, &Metadata::default());
    assert!(saved.subpatches["voice"].spread.is_empty(), "no spread on a part");
    let reopened = Patch::from_ron(&text(&saved)).expect("the file opens again");
    let (again, rehierarchy) = load(&reopened);
    assert_eq!(rehierarchy.surface_items(&level).len(), 32, "the grid is whole");
    assert_eq!(text(&written(&rehierarchy, &again, &Metadata::default())), text(&saved));
}

/// A grid is exposed by its caption, or by "Crossings" where its widget
/// has none, so a surface name is never empty.
#[test]
fn a_grids_name_is_its_caption_or_crossings() {
    let shown = crate::control_caption(&MATRIX, "crossings");
    assert!(!shown.trim().is_empty());
    let caption = (MATRIX.panel.widgets.iter()).find_map(|w| w.crossing_spec().and(w.caption));
    let caption = caption.filter(|c| !c.trim().is_empty());
    assert_eq!(shown, caption.unwrap_or(crate::CONTROL_NAME));
    assert_eq!(crate::control_caption(&MATRIX, "no such grid"), crate::CONTROL_NAME);
}
