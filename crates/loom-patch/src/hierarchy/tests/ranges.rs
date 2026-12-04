//! The narrower range of an exposed item (panels.md, Edit, the Low and High
//! rows).

use super::panels::settled;
use super::*;
use crate::slot::tests::SLOT_FILE;

/// The Voice's path in [`SLOT_FILE`].
fn voice() -> ModulePath {
    ModulePath::top(2)
}

/// [`SLOT_FILE`] with the Comb in the Filter slot, its cutoff from 200 to
/// 2000 Hz, and the Voice's as `outer` says.
fn comb_in_the_slot(outer: &str) -> String {
    let text = SLOT_FILE
        .replace(
            r#"kind: "loom.filter.ladder@1", params: {"cutoff": 800.0, "drive": 0.3}"#,
            r#"kind: "loom.struct.subpatch@1", subpatch: Some("comb")"#,
        )
        .replace(r#"SubPatch("comb"): Held(params: {"cutoff": 800.0}),"#, "")
        .replace(
            r#"Exposed(name: "cutoff", module: 3, param: "cutoff")"#,
            r#"Exposed(name: "cutoff", module: 3, param: "cutoff", range: Some((200.0, 2000.0)))"#,
        )
        .replace(
            r#"Exposed(name: "cutoff", module: 9, param: "cutoff")"#,
            &format!(r#"Exposed(name: "cutoff", module: 9, param: "cutoff", range: {outer})"#),
        );
    assert_eq!(text.matches("range:").count(), 2);
    text
}

/// What MIDI sweeps on the flat parameter behind the `index`th item of
/// `tile`.
fn limit(controller: &Controller, hierarchy: &Hierarchy, tile: ModuleId, index: usize) -> Option<(f32, f32)> {
    let target = hierarchy.exposed_target(tile, ItemIndex(index)).unwrap();
    let node = controller.graph().node(target.module).unwrap();
    let range = node.limit(node.parameter_index(&target.param).unwrap())?;
    Some((range.min, range.max))
}

/// A sub-patch that fills a slot is a level further in: its range narrows
/// the control around it, the value a file writes through it, and what MIDI
/// sweeps, on the Voice and on the front panel.
#[test]
fn a_range_inside_a_slots_part_counts() {
    for (outer, span) in [
        ("None", (200.0, 2000.0)),
        ("Some((100.0, 500.0))", (200.0, 500.0)),
        ("Some((20.0, 20000.0))", (200.0, 2000.0)),
    ] {
        let text = comb_in_the_slot(outer).replace("params: {\"cutoff\": 1200.0}", "params: {\"cutoff\": 9000.0}");
        let (mut controller, mut hierarchy) = load_text(&text);
        let range = |hierarchy: &Hierarchy| hierarchy.exposed_target(ModuleId(2), ItemIndex(0)).unwrap().range;
        assert_eq!(range(&hierarchy), Some(span), "{outer}");
        assert_eq!(
            limit(&controller, &hierarchy, ModuleId(2), 0),
            Some(span),
            "{outer}, loaded"
        );
        let cutoff = ItemRef::param("cutoff");
        hierarchy
            .expose(controller.graph(), &ModulePath::root(), 2, &cutoff)
            .unwrap();
        let saved = settled(&mut hierarchy, &mut controller);
        assert_eq!(
            limit(&controller, &hierarchy, ModuleId(2), 0),
            Some(span),
            "{outer}, synced"
        );
        assert_eq!(
            limit(&controller, &hierarchy, FRONT_PANEL, 0),
            Some(span),
            "{outer}, front"
        );
        let instance = saved.modules.iter().find(|m| m.id == 2).unwrap();
        assert_eq!(instance.params["cutoff"], span.1, "{outer}");
    }
}

/// An empty slot has nothing further in.
#[test]
fn an_empty_slot_has_no_range_inside() {
    let text = comb_in_the_slot("Some((100.0, 500.0))").replace("part: Some(3)", "part: None");
    let text = text.replace(
        "                PatchModule(id: 3, kind: \"loom.struct.subpatch@1\", subpatch: Some(\"comb\")),\n",
        "",
    );
    let (_, hierarchy) = load_text(&text);
    let exposed = hierarchy.definition_at(&voice()).unwrap().exposed[0].clone();
    assert_eq!(hierarchy.exposed_range(&voice(), &exposed), Some((100.0, 500.0)));
}
