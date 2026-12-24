//! Choices in a patch file go by name (ADR-0092).

use crate::{FlatIds, Hierarchy, Layout, Patch, PatchError};
use kudelma_core::{Controller, EngineConfig, ParamSpec, SavedValue, create_engine, param_index};
use kudelma_modules::filter::slope::SLOPE as HELD;
use kudelma_modules::lfo::LFO;

/// Loads `text`.
fn load(text: &str) -> Result<(Controller, Hierarchy), PatchError> {
    let patch = Patch::from_ron(text)?;
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids)?;
    let hierarchy = Hierarchy::from_patch(&patch, parts.controller.graph(), ids, parts.controller.registry())?;
    Ok((parts.controller, hierarchy))
}

/// The patch a save writes.
fn written((controller, hierarchy): &(Controller, Hierarchy)) -> Patch {
    hierarchy.unflatten(controller.graph(), |_| Layout::default())
}

/// One LFO with these parameters.
fn lfo(params: &str) -> String {
    format!(r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.mod.lfo@1", params: {{{params}}})])"#)
}

/// The refusal of one LFO with these parameters.
fn refused(params: &str) -> String {
    match load(&lfo(params)) {
        Ok(_) => panic!("{params} loaded"),
        Err(error) => error.to_string(),
    }
}

/// A choice is read by its name, and saved by it, next to plain numbers.
#[test]
fn a_choice_is_saved_by_its_name() {
    let saved = written(&load(&lfo(r#""shape": "Triangle", "rate": 2.5"#)).unwrap());
    assert_eq!(saved.modules[0].params["shape"], SavedValue::from("Triangle"));
    assert_eq!(saved.modules[0].params["rate"], SavedValue::Number(2.5));
    let text = saved.to_ron().unwrap();
    assert!(text.contains(r#""shape": "Triangle""#), "{text}");
    assert!(text.contains(r#""rate": 2.5"#), "{text}");
    assert_eq!(Patch::from_ron(&text).unwrap(), saved);
}

/// A choice that does not exist, a place in the list, and a name on a knob
/// are each refused, with the module, the parameter, and what it takes.
#[test]
fn a_value_that_does_not_fit_is_refused() {
    let unknown = refused(r#""shape": "Wobble""#);
    assert!(
        unknown.starts_with("module 1: `shape` has no choice \"Wobble\": it is one of \"Sine\""),
        "{unknown}"
    );
    let place = refused(r#""shape": 1.0"#);
    assert!(
        place.starts_with("module 1: `shape` takes the name of a choice, not 1"),
        "{place}"
    );
    assert_eq!(
        refused(r#""rate": "Fast""#),
        "module 1: `rate` takes a number, not \"Fast\""
    );
    assert!(refused(r#""shape": ["Sine"]"#).contains("a number, or the name of a choice in quotes"));
}

/// A module this build does not know keeps its names as they were.
#[test]
fn an_unknown_module_keeps_its_names() {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "future.bow@1", params: {"technique": "Ricochet", "size": 0.9})])"#;
    let saved = written(&load(text).unwrap());
    assert_eq!(saved.modules[0].params["technique"], SavedValue::from("Ricochet"));
    assert_eq!(saved.modules[0].params["size"], SavedValue::Number(0.9));
}

/// Two levels around an LFO, each exposing its Shape. The inner one offers
/// the second to the third choice.
fn nested(outer: &str) -> String {
    format!(
        r#"Patch(version: 1, subpatches: {{
            "in": SubPatch(metadata: Metadata(name: "In"),
                exposed: [Exposed(name: "Wave", module: 1, param: "shape", range: Some((1.0, 2.0)))],
                modules: [PatchModule(id: 1, kind: "core.mod.lfo@1", params: {{"shape": "Sine"}})]),
            "out": SubPatch(metadata: Metadata(name: "Out"),
                exposed: [Exposed(name: "Form", module: 1, param: "Wave")],
                modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("in"))]),
        }}, modules: [
            PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("out"), params: {{{outer}}}),
        ])"#
    )
}

/// A sub-patch's tile saves the choice behind it by name, through any depth,
/// and a range on the way holds it.
#[test]
fn a_sub_patch_saves_the_choice_behind_it() {
    const SHAPE: ParamSpec = LFO.params[param_index!(LFO, "shape")];
    let shapes = SHAPE.options.choices;
    for (asked, plays) in [(shapes[1], 1), (shapes[2], 2), (shapes[0], 1), (shapes[3], 2)] {
        let loaded = load(&nested(&format!(r#""Form": {asked:?}"#))).unwrap();
        let saved = written(&loaded);
        assert_eq!(
            saved.modules[0].params["Form"],
            SavedValue::from(shapes[plays]),
            "{asked}"
        );
        let inner = &saved.subpatches["in"].modules[0];
        assert_eq!(inner.params["shape"], SavedValue::from("Sine"), "the definition's own");
        let playing = loaded.0.graph().nodes().next().unwrap().1.params[param_index!(LFO, "shape")];
        assert_eq!(playing, plays as f32, "{asked}");
    }
    let error = load(&nested(r#""Form": "Wobble""#))
        .err()
        .expect("no such choice")
        .to_string();
    assert!(error.contains("`shape` has no choice \"Wobble\""), "{error}");
    assert!(load(&nested(r#""Form": 1.0"#)).is_err(), "a place in the list");
}

/// A slot with an empty part that holds a filter with these parameters.
fn holding(params: &str) -> String {
    format!(
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.struct.slot@1",
            slot: Some(Slot(role: "core.role.filter@1", held: {{
                Module("core.filter.HELD"): Held(params: {{{params}}}),
            }})))])"#
    )
    .replace("core.filter.HELD", &HELD.kind())
}

/// What a slot holds for a part that is out goes by name too, and a value
/// that does not fit is found when the patch loads.
#[test]
fn a_slot_holds_choices_by_name() {
    let list = HELD
        .params
        .iter()
        .find(|spec| !spec.options.choices.is_empty())
        .unwrap();
    let choice = list.options.choices[1];
    let text = holding(&format!("{:?}: {choice:?}", list.name));
    let saved = written(&load(&text).unwrap());
    let held = &saved.modules[0].slot.as_ref().unwrap().held;
    assert_eq!(
        held.values().next().unwrap().params[list.name],
        SavedValue::from(choice)
    );
    let place = load(&holding(&format!("{:?}: 1.0", list.name)))
        .err()
        .unwrap()
        .to_string();
    assert!(place.contains("takes the name of a choice, not 1"), "{place}");
}

/// A part that goes out of its slot and comes back has the choice it had.
#[test]
fn a_part_keeps_its_choice_through_a_swap() {
    let list = HELD
        .params
        .iter()
        .find(|spec| !spec.options.choices.is_empty())
        .unwrap();
    let choice = list.options.choices[1];
    assert_ne!(list.saved(list.default), SavedValue::from(choice));
    let text = format!(
        r#"Patch(version: 1, modules: [
            PatchModule(id: 1, kind: {:?}, params: {{{:?}: {choice:?}}}),
            PatchModule(id: 2, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(1)))),
        ])"#,
        HELD.kind(),
        list.name
    );
    let (mut controller, mut hierarchy) = load(&text).unwrap();
    let slot = hierarchy.id_at(&crate::ModulePath::root(), 2).unwrap();
    let layout = |_: u32| Layout::default();
    for kind in [kudelma_modules::filter::SVF.kind(), HELD.kind()] {
        hierarchy.swap_to_module(&mut controller, &layout, slot, &kind).unwrap();
        hierarchy.finish_all_fades(&mut controller);
        hierarchy.sync(&mut controller).unwrap();
        controller.commit().unwrap();
    }
    let saved = written(&(controller, hierarchy));
    let part = saved.modules.iter().find(|m| m.kind == HELD.kind()).unwrap();
    assert_eq!(part.params[list.name], SavedValue::from(choice));
}

/// An empty filter slot that has this as well as its role.
fn empty_slot(rest: &str) -> String {
    format!(
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.struct.slot@1",
            slot: Some(Slot(role: "core.role.filter@1", {rest})))])"#
    )
}

/// A value that an empty slot keeps for its next part has to fit one of the parts
/// that can go in it, or the patch does not load. After a part that this build does
/// not know, nobody can say, so the value stays.
#[test]
fn an_empty_slot_refuses_a_value_that_fits_no_part() {
    assert!(load(&empty_slot(r#"values: {"cutoff": 640.0}"#)).is_ok());
    let error = load(&empty_slot(r#"values: {"cutoff": "Wobble"}"#))
        .err()
        .expect("no filter has it")
        .to_string();
    assert!(
        error.contains("slot 1: ") && error.contains("`cutoff` takes a number, not \"Wobble\""),
        "{error}"
    );
    let unknown = r#"held: {Module("future.filter@1"): Held()}, values: {"cutoff": "Wobble"}"#;
    let saved = written(&load(&empty_slot(unknown)).unwrap());
    let kept = &saved.modules[0].slot.as_ref().unwrap().values;
    assert_eq!(kept["cutoff"], SavedValue::from("Wobble"));
}

/// A bowed string's Technique is a name too. The list has changed its order once,
/// so a patch that still has a place in it is refused, and never plays another
/// technique.
#[test]
fn a_technique_by_number_is_refused() {
    let text = |params: &str| {
        format!(
            r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.acoustic.bowed-string@1", params: {{{params}}})])"#
        )
    };
    let (controller, _) = load(&text("")).unwrap();
    let descriptor = controller.graph().nodes().next().unwrap().1.descriptor;
    let spec = descriptor.params.iter().find(|spec| spec.name == "technique").unwrap();
    assert!(!spec.options.choices.is_empty());
    for (place, name) in spec.options.choices.iter().enumerate() {
        let (playing, _) = load(&text(&format!(r#""technique": {name:?}"#))).unwrap();
        let value = playing.graph().nodes().next().unwrap().1.saved_param("technique");
        assert_eq!(value, Some(SavedValue::from(*name)));
        let refused = load(&text(&format!(r#""technique": {place}.0"#)))
            .err()
            .expect("a place in the list");
        assert!(refused.to_string().contains("takes the name of a choice"), "{refused}");
    }
}

/// One Macro with these parameters.
fn macro_knob(params: &str) -> String {
    format!(r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.control.macro@1", params: {{{params}}})])"#)
}

/// A Macro saved before Range existed loads with "0 to 1", and a Macro on
/// "-1 to 1" keeps a negative value and saves its Range by name (ADR-0095).
#[test]
fn a_macro_keeps_its_range_by_name() {
    let range = param_index!(kudelma_modules::ui::MACRO, "range");
    let value = param_index!(kudelma_modules::ui::MACRO, "value");
    let old = load(&macro_knob(r#""value": 0.3"#)).unwrap();
    let params = &old.0.graph().nodes().next().unwrap().1.params;
    assert_eq!((params[range], params[value]), (0.0, 0.3));
    let bipolar = load(&macro_knob(r#""value": -0.5, "range": "-1 to 1""#)).unwrap();
    let params = &bipolar.0.graph().nodes().next().unwrap().1.params;
    assert_eq!((params[range], params[value]), (1.0, -0.5));
    let saved = written(&bipolar);
    assert_eq!(saved.modules[0].params["range"], SavedValue::from("-1 to 1"));
    assert_eq!(saved.modules[0].params["value"], SavedValue::Number(-0.5));
}
