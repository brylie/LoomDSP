//! A sub-patch port takes the label its inner input has in the saved mode
//! (port-and-parameter-text.md, A label that follows a mode).

use crate::flatten::{FlatIds, ModulePath};
use crate::hierarchy::Hierarchy;
use crate::{INPUT_KIND, Patch, SubPatch};
use kudelma_core::{EngineConfig, EngineParts, create_engine};

/// The Transport's beat into a Memory in Data mode, whose second input is
/// then its Clock.
const DATA: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Data"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.logic.memory@1", params: {"mode": "Data"}),
    ],
    cables: [
        PatchCable(from: (1, "on_beat"), to: (2, "b")),
    ],
)"#;

/// A dropped patch loses its Transport, and the port that takes its place
/// is named Clock.
#[test]
fn a_dropped_patch_names_its_port_by_the_mode() {
    let file = Patch::from_ron(DATA).unwrap();
    let (definition, _) = SubPatch::from_patch(&file, &kudelma_modules::registry(), None);
    let names: Vec<_> = definition
        .modules
        .iter()
        .filter(|m| m.kind == INPUT_KIND)
        .map(|m| m.label.as_deref().unwrap())
        .collect();
    assert_eq!(names, ["Clock"]);
}

/// Collapsing the Memory names the new port Clock too.
#[test]
fn a_collapse_names_its_port_by_the_mode() {
    let patch = Patch::from_ron(DATA).unwrap();
    let EngineParts { mut controller, .. } = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut controller, &mut ids).unwrap();
    let mut hierarchy = Hierarchy::from_patch(&patch, controller.graph(), ids, controller.registry()).unwrap();
    let made = hierarchy
        .collapse(controller.graph(), &ModulePath::root(), &[2])
        .unwrap();
    let (inputs, _) = hierarchy.instance_ports(made.instance);
    assert_eq!(inputs[0].1, "Clock");
}
