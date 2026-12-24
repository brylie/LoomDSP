//! Tests for putting right what the front panel of a file exposes.

use super::*;
use crate::{FlatIds, LoadWarning, PanelKind, SubPatch};
use kudelma_modules::filter;

/// A file with a filter, a module this build does not know, an empty slot,
/// a select, and `extra` fields.
fn file(extra: &str) -> Patch {
    Patch::from_ron(&format!(
        r#"Patch(version: 1, metadata: Metadata(name: "Front"), subpatches: {{
            "one": SubPatch(
                metadata: Metadata(name: "One"),
                modules: [PatchModule(id: 1, kind: "core.filter.multimode@2")],
            ),
            "pick": SubPatch(
                metadata: Metadata(name: "Pick"),
                mode: Select,
                members: [1],
                modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("one"))],
            ),
        }}, modules: [
            PatchModule(id: 1, kind: "core.filter.multimode@2"),
            PatchModule(id: 2, kind: "future.shimmer@1"),
            PatchModule(id: 3, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter"))),
            PatchModule(id: 4, kind: "core.struct.subpatch@1", subpatch: Some("pick")),
        ], {extra})"#
    ))
    .unwrap()
}

/// What was put right on the front panel of `patch`.
fn settle(patch: &mut Patch) -> Vec<PanelRepair> {
    let mut notes = patch.settle_panels(&kudelma_modules::registry());
    match notes.pop() {
        Some(LoadWarning::PanelRepaired { name: None, repairs }) => {
            assert!(notes.is_empty(), "{notes:?}");
            repairs
        }
        None => Vec::new(),
        other => panic!("{other:?}"),
    }
}

/// The names on the front panel of `patch`.
fn names(patch: &Patch) -> Vec<&str> {
    patch.exposed.iter().map(|e| e.name.as_str()).collect()
}

/// Every kind of item that stands for something stays, and the flattener
/// agrees: it has nothing to say of them.
#[test]
fn what_stands_for_something_stays() {
    let mut patch = file(
        r#"exposed: [
            Exposed(name: "Cutoff", module: 1, param: "cutoff"),
            Exposed(name: "Out", module: 1, output: "low_pass"),
            Exposed(name: "Drive", module: 2, param: "drive"),
            Exposed(name: "Glow", module: 2, display: "glow"),
            Exposed(name: "Slot", module: 3, param: "cutoff"),
            Exposed(name: "Member", module: 4, param: "member"),
        ]"#,
    );
    let before = patch.exposed.clone();
    assert_eq!(settle(&mut patch), []);
    assert_eq!(patch.exposed, before);
    let flat = patch
        .flatten(&kudelma_modules::registry(), &mut FlatIds::new())
        .unwrap();
    assert!(!flat.warnings.iter().any(LoadWarning::is_repair), "{:?}", flat.warnings);
}

/// A module of an older version is one this build does not know, as the
/// loader says: its items stay, with no repair, and are saved.
#[test]
fn the_items_of_an_older_module_stay() {
    // rename-keys: old on purpose. Version 1 of the Multimode is the older one.
    let mut patch = file(r#"exposed: [Exposed(name: "Drive", module: 5, param: "drive")]"#);
    let mut older = patch.modules[0].clone();
    older.id = 5;
    // Kept as text (ADR-0080): an older version, on purpose.
    // ast-grep-ignore: module-id-literal
    older.kind = "core.filter.multimode@1".into();
    patch.modules.push(older);
    assert_eq!(settle(&mut patch), []);
    assert_eq!(names(&patch), ["Drive"]);
    let registry = kudelma_modules::registry();
    let flat = patch.flatten(&registry, &mut FlatIds::new()).unwrap();
    assert!(!flat.warnings.iter().any(LoadWarning::is_repair), "{:?}", flat.warnings);
    let saved = Patch::from_ron(&patch.to_ron().unwrap()).unwrap();
    assert_eq!(names(&saved), ["Drive"]);
}

/// What stands for nothing is left out before the panel is settled: no widget
/// comes for it, none of its own stays, and the panel keeps its size. The
/// flattener has nothing more to say.
#[test]
fn what_stands_for_nothing_goes_before_the_panel_settles() {
    let dead = r#"
        Exposed(name: "Gone", module: 9, param: "cutoff"),
        Exposed(name: "Wrong", module: 1, param: "nothing"),
        Exposed(name: "Dark", module: 1, display: "nothing"),
        Exposed(name: "Lit", module: 3, display: "level"),
        Exposed(name: "Slotted", module: 3, param: "nothing"),
        Exposed(name: "Inner", module: 4, param: "nothing"),
        Exposed(name: "Reserved", module: 4294967295, param: "cutoff"),
    "#;
    let mut patch = file(&format!(
        r#"exposed: [{dead} Exposed(name: "Cutoff", module: 1, param: "cutoff")],
        panel: Some(Panel(size: (6, 3), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "Gone"),
            Widget(kind: Knob, at: (3, 0), bind: "Cutoff"),
        ]))"#
    ));
    let flat = patch
        .flatten(&kudelma_modules::registry(), &mut FlatIds::new())
        .unwrap();
    let said: Vec<_> = flat.warnings.iter().filter(|note| note.is_repair()).collect();
    let nothing: Vec<PanelRepair> = ["Gone", "Wrong", "Dark", "Lit", "Slotted", "Inner", "Reserved"]
        .map(|name| PanelRepair::Nothing(name.to_string()))
        .into();
    assert_eq!(
        said,
        [&LoadWarning::PanelRepaired {
            name: None,
            repairs: nothing.clone()
        }],
        "the flattener finds the same"
    );
    assert_eq!(settle(&mut patch), nothing);
    assert_eq!(names(&patch), ["Cutoff"]);
    let panel = patch.panel.as_ref().unwrap();
    assert_eq!(panel.size, (6, 3));
    assert_eq!((panel.widgets.len(), panel.widgets[0].at), (1, (3, 0)));
    let flat = patch
        .flatten(&kudelma_modules::registry(), &mut FlatIds::new())
        .unwrap();
    assert!(!flat.warnings.iter().any(LoadWarning::is_repair));
    assert_eq!(settle(&mut patch), [], "a second time changes nothing");
}

/// The note lists the first three and counts the rest, however many there
/// are.
#[test]
fn the_note_of_many_items_is_short() {
    let mut patch = file("");
    patch.exposed = (0..10_000)
        .map(|i| Exposed {
            hover: None,
            name: format!("Gone {i}"),
            module: 9,
            item: ItemRef::param("cutoff"),
            range: None,
            grid: None,
        })
        .collect();
    let notes = patch.settle_panels(&kudelma_modules::registry());
    assert_eq!(notes.len(), 1);
    assert_eq!(
        notes[0].to_string(),
        "The front panel was put right: \"Gone 0\" stands for nothing in the patch, so it was left out; \
         \"Gone 1\" stands for nothing in the patch, so it was left out; \
         \"Gone 2\" stands for nothing in the patch, so it was left out; and 9997 more."
    );
}

/// Two items with one name: the first keeps it and its widget, and the
/// second gets a free name and a widget of its own.
#[test]
fn every_item_has_a_name_of_its_own() {
    let mut patch = file(
        r#"exposed: [
            Exposed(name: "Cutoff", module: 1, param: "cutoff"),
            Exposed(name: "Cutoff", module: 3, param: "cutoff"),
            Exposed(name: "Cutoff 2", module: 1, param: "resonance"),
            Exposed(name: "Cutoff", module: 3, param: "resonance"),
        ],
        panel: Some(Panel(size: (6, 3), widgets: [
            Widget(kind: Fader, at: (0, 0), bind: "Cutoff"),
            Widget(kind: Knob, at: (3, 0), bind: "Cutoff 2"),
        ]))"#,
    );
    let repairs = settle(&mut patch);
    assert_eq!(names(&patch), ["Cutoff", "Cutoff 3", "Cutoff 2", "Cutoff 4"]);
    assert_eq!(
        repairs[..2],
        [
            PanelRepair::Renamed("Cutoff".into(), "Cutoff 3".into()),
            PanelRepair::Renamed("Cutoff".into(), "Cutoff 4".into()),
        ]
    );
    assert_eq!(repairs[0].to_string(), "another \"Cutoff\" is now \"Cutoff 3\"");
    let panel = patch.panel.as_ref().unwrap();
    assert_eq!(panel.widgets.len(), 4);
    assert_eq!(panel.widget("Cutoff").unwrap().kind, PanelKind::Fader);
    assert!(panel.widget("Cutoff 4").is_some());
    assert_eq!(settle(&mut patch), []);
    // The file can now be a library item.
    let (definition, _) = SubPatch::from_patch(&patch, &kudelma_modules::registry(), None);
    assert_eq!(definition.exposed.len(), 4);
}

/// A range that is none is cleared, so the patch equals itself and the file
/// can be a library item.
#[test]
fn a_range_that_is_none_is_cleared() {
    for range in ["(5.0, 1.0)", "(1.0, 1.0)", "(NaN, 1.0)", "(0.0, inf)"] {
        let mut patch = file(&format!(
            r#"exposed: [
                Exposed(name: "Cutoff", module: 1, param: "cutoff", range: Some({range})),
                Exposed(name: "Resonance", module: 1, param: "resonance", range: Some((0.1, 0.5))),
            ]"#
        ));
        assert_eq!(settle(&mut patch), [PanelRepair::Range("Cutoff".into())], "{range}");
        assert_eq!(patch.exposed[0].range, None);
        assert_eq!(patch.exposed[1].range, Some((0.1, 0.5)));
        assert_eq!(patch.clone(), patch);
    }
}

/// A file with many items that all have one name opens in a moment: each item
/// and each module is looked at once.
#[test]
fn many_items_with_one_name_are_each_named_once() {
    let mut patch = file("");
    patch.modules = (0..20_000).map(|id| PatchModule::new(id, filter::SVF.kind())).collect();
    patch.exposed = (0..20_000)
        .map(|id| Exposed {
            hover: None,
            name: "Cutoff".to_string(),
            module: id,
            item: ItemRef::param("cutoff"),
            range: None,
            grid: None,
        })
        .collect();
    assert_eq!(settle(&mut patch).len(), 19_999);
    assert_eq!(patch.exposed[19_999].name, "Cutoff 20000");
}
