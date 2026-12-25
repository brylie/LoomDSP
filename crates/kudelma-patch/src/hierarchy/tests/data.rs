//! Module data in stacks, slots, and library items (module-data.md, Copies and
//! Modules that go away).

use super::*;
use crate::flatten::COPY_STEP;
use crate::{Mode, PartKey, PatchData};
use kudelma_core::{
    Buffer, Curve, CurvePoint, EngineConfig, EngineParts, Note, Notes, Pattern, Registry, SlotData, Step,
    create_engine, data,
};
use kudelma_modules::{osc, test_modules};
use std::path::Path;
use std::sync::Arc;

/// A patch with a stack of two `voice`s, each with one `test.data`, and a
/// Source slot that plays another.
const PATCH: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Data"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            mode: Stack,
            copies: 2,
            modules: [
                PatchModule(id: 1, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 2, kind: "test.data@1"),
            ],
            cables: [PatchCable(from: (2, "out"), to: (1, "in"))],
        ),
    },
    modules: [
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 8, kind: "test.data@1"),
        PatchModule(id: 10, kind: "test.data@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.source@1", part: Some(10)))),
    ],
    cables: [
        PatchCable(from: (7, "out"), to: (3, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)"#;

/// An engine with the test modules too, and `PATCH` in it.
fn load() -> (EngineParts, Hierarchy) {
    load_text(PATCH)
}

/// An engine with the test modules too, and the patch `text` in it.
fn load_text(text: &str) -> (EngineParts, Hierarchy) {
    let mut registry = Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    kudelma_modules::test_modules::register(&mut registry).unwrap();
    let mut parts = create_engine(Arc::new(registry), EngineConfig::default());
    let patch = Patch::from_ron(text).unwrap();
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let graph = parts.controller.graph();
    let hierarchy = Hierarchy::from_patch(&patch, graph, ids, parts.controller.registry()).unwrap();
    (parts, hierarchy)
}

/// Syncs and commits, and plays one block.
fn commit(parts: &mut EngineParts, hierarchy: &mut Hierarchy) {
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);
}

/// The audio of `module`'s first slot.
fn audio(parts: &EngineParts, module: ModuleId) -> Option<Arc<Buffer>> {
    let value = parts.controller.graph().node(module)?.data(0)?;
    value.buffer().cloned()
}

/// Some audio.
fn some_audio() -> Arc<Buffer> {
    Arc::new(Buffer::new(vec![vec![0.5; 4]], 48_000.0))
}

/// Puts `buffer` in `module`'s first slot.
fn set(parts: &mut EngineParts, module: ModuleId, buffer: &Arc<Buffer>) {
    let value = SlotData::Buffer(Arc::clone(buffer));
    parts.controller.set_data(module, 0, value).unwrap();
}

/// Every copy of a stack reads the one allocation copy 0 has: copies there when
/// the audio comes, and copies added later. A patch written back holds it once.
#[test]
fn stack_copies_share_one_allocation() {
    let (mut parts, mut hierarchy) = load();
    let id = |hierarchy: &Hierarchy, path: &[u32]| hierarchy.ids().get(&ModulePath(path.to_vec()));
    let first = id(&hierarchy, &[7, 2]).unwrap();
    let buffer = some_audio();
    set(&mut parts, first, &buffer);
    commit(&mut parts, &mut hierarchy);
    hierarchy.set_copies(ModuleId(7), 4).unwrap();
    commit(&mut parts, &mut hierarchy);
    for copy in 1..4 {
        let copy = id(&hierarchy, &[7, COPY_STEP + copy, 2]).unwrap();
        assert!(Arc::ptr_eq(&audio(&parts, copy).unwrap(), &buffer));
    }
    let patch = hierarchy.unflatten(parts.controller.graph(), |_| Layout::default());
    assert_eq!(patch.subpatches["voice"].modules[1].data.len(), 1);

    // A clear reaches every copy too, and so does a change of mode and back.
    parts.controller.set_data(first, 0, SlotData::Empty).unwrap();
    commit(&mut parts, &mut hierarchy);
    let copy = id(&hierarchy, &[7, COPY_STEP + 3, 2]).unwrap();
    assert!(audio(&parts, copy).is_none());
    set(&mut parts, first, &buffer);
    let name = |kind: &str| kind.to_string();
    for mode in [Mode::Single, Mode::Stack] {
        let graph = parts.controller.graph();
        hierarchy.set_mode(graph, ModuleId(7), mode, &name).unwrap();
        commit(&mut parts, &mut hierarchy);
    }
    hierarchy.set_copies(ModuleId(7), 2).unwrap();
    commit(&mut parts, &mut hierarchy);
    let copy = id(&hierarchy, &[7, COPY_STEP + 1, 2]).unwrap();
    assert!(Arc::ptr_eq(&audio(&parts, copy).unwrap(), &buffer));
}

/// A part keeps its audio while its slot plays another part, also through a
/// file, and plays it again when it comes back.
#[test]
fn a_swap_and_back_keeps_the_audio() {
    let (mut parts, mut hierarchy) = load();
    let layout = |_: u32| Layout::default();
    let slot = ModuleId(9);
    let buffer = some_audio();
    let part = hierarchy.part_of_slot(slot).unwrap();
    set(&mut parts, part, &buffer);
    commit(&mut parts, &mut hierarchy);
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &osc::OSCILLATOR.kind())
        .unwrap();
    commit(&mut parts, &mut hierarchy);
    hierarchy.finish_all_fades(&mut parts.controller);
    commit(&mut parts, &mut hierarchy);
    let key = PartKey::Module(test_modules::DATA.kind());
    let held = &hierarchy.slot(slot).unwrap().held[&key].data;
    assert!(matches!(&held["audio"], PatchData::Buffer(held) if held.audio.as_ref() == Some(&buffer)));
    let mut patch = hierarchy.unflatten(parts.controller.graph(), |_| Layout::default());
    let mut names = Vec::new();
    patch.each_data(|place, _, _| names.push(crate::data::name::file_of(place, 1)));
    assert_eq!(names, ["a-9.held.test%2Edata%401-audio.1.flac"]);

    let back = hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &test_modules::DATA.kind())
        .unwrap();
    commit(&mut parts, &mut hierarchy);
    assert!(Arc::ptr_eq(&audio(&parts, back.part).unwrap(), &buffer));
}

/// Audio a library item names is looked for in the library's folder, not next
/// to the open patch.
#[test]
fn a_library_item_keeps_its_folder() {
    let (mut parts, mut hierarchy) = load();
    let mut item = Patch::from_ron(
        r#"Patch(version: 1, metadata: Metadata(name: "Item"), modules: [
            PatchModule(id: 1, kind: "core.struct.output@1", label: Some("out")),
            PatchModule(id: 2, kind: "test.data@1", data: {"audio": Buffer(file: "Item.audio/a-2-audio.1.flac")}),
        ], cables: [PatchCable(from: (2, "out"), to: (1, "in"))])"#,
    )
    .unwrap();
    item.set_data_base(Path::new("/library"));
    let inserted = hierarchy
        .insert(&mut parts.controller, &ModulePath(Vec::new()), &item, Some("Item"))
        .unwrap();
    commit(&mut parts, &mut hierarchy);
    let inside = hierarchy.ids().get(&ModulePath(vec![inserted.instance.0, 2])).unwrap();
    let node = parts.controller.graph().node(inside).unwrap();
    let file = node.data(0).unwrap().file().unwrap();
    assert_eq!(file.file, "Item.audio/a-2-audio.1.flac");
    assert_eq!(file.base.as_deref(), Some(Path::new("/library")));
}

/// A curve, a pattern, and a clip, as slot data, with their slots in
/// `test.sequence`.
fn drawn() -> [(usize, SlotData); 3] {
    let points = vec![CurvePoint::new(0.0, 0.5), CurvePoint::new(1.0, 0.5)];
    let step = Step {
        value: 0.25,
        ..Step::DEFAULT
    };
    let note = Note {
        pitch: 0.1,
        start: 1.0,
        length: 0.5,
        velocity: 0.8,
        chance: 1.0,
    };
    [
        (
            data!(test_modules::SEQUENCE, "curve").index(),
            SlotData::Curve(Arc::new(Curve::new(points, []).0)),
        ),
        (
            data!(test_modules::SEQUENCE, "pattern").index(),
            SlotData::Pattern(Arc::new(Pattern::empty().with_step(0, 3, step).unwrap())),
        ),
        (
            data!(test_modules::SEQUENCE, "clip").index(),
            SlotData::Notes(Arc::new(Notes::new(vec![note]).0)),
        ),
    ]
}

/// Whether `module` holds exactly the allocations of `values`.
fn holds(parts: &EngineParts, module: ModuleId, values: &[(usize, SlotData)]) -> bool {
    let node = parts.controller.graph().node(module).unwrap();
    values
        .iter()
        .all(|(slot, value)| match (node.data(*slot).unwrap(), value) {
            (SlotData::Curve(held), SlotData::Curve(value)) => Arc::ptr_eq(held, value),
            (SlotData::Pattern(held), SlotData::Pattern(value)) => Arc::ptr_eq(held, value),
            (SlotData::Notes(held), SlotData::Notes(value)) => Arc::ptr_eq(held, value),
            _ => false,
        })
}

/// Every copy of a stack reads the one curve, pattern, and clip that copy 0 has,
/// and a patch written back holds each once.
#[test]
fn stack_copies_share_drawn_data() {
    let (mut parts, mut hierarchy) =
        load_text(&PATCH.replace(&test_modules::DATA.kind(), &test_modules::SEQUENCE.kind()));
    let id = |hierarchy: &Hierarchy, path: &[u32]| hierarchy.ids().get(&ModulePath(path.to_vec())).unwrap();
    let first = id(&hierarchy, &[7, 2]);
    let values = drawn();
    for (slot, value) in &values {
        parts.controller.set_data(first, *slot, value.clone()).unwrap();
    }
    commit(&mut parts, &mut hierarchy);
    hierarchy.set_copies(ModuleId(7), 4).unwrap();
    commit(&mut parts, &mut hierarchy);
    for copy in 1..4 {
        assert!(holds(&parts, id(&hierarchy, &[7, COPY_STEP + copy, 2]), &values));
    }
    let patch = hierarchy.unflatten(parts.controller.graph(), |_| Layout::default());
    let text = patch.to_ron().unwrap();
    assert_eq!(
        ["Curve(", "Pattern(", "Notes("].map(|kind| text.matches(kind).count()),
        [1; 3],
        "{text}"
    );
}

/// A part keeps its curve, pattern, and clip while its slot plays another part,
/// also through a file, and plays them again when it comes back.
#[test]
fn a_swap_and_back_keeps_drawn_data() {
    let (mut parts, mut hierarchy) =
        load_text(&PATCH.replace(&test_modules::DATA.kind(), &test_modules::SEQUENCE.kind()));
    let layout = |_: u32| Layout::default();
    let slot = ModuleId(9);
    let values = drawn();
    let part = hierarchy.part_of_slot(slot).unwrap();
    for (index, value) in &values {
        parts.controller.set_data(part, *index, value.clone()).unwrap();
    }
    commit(&mut parts, &mut hierarchy);
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &osc::OSCILLATOR.kind())
        .unwrap();
    commit(&mut parts, &mut hierarchy);
    hierarchy.finish_all_fades(&mut parts.controller);
    commit(&mut parts, &mut hierarchy);
    let saved = hierarchy.unflatten(parts.controller.graph(), |_| Layout::default());
    let saved = saved.to_ron().unwrap();

    let back = hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &test_modules::SEQUENCE.kind())
        .unwrap();
    commit(&mut parts, &mut hierarchy);
    assert!(holds(&parts, back.part, &values));

    // From the file, the same values.
    let (mut parts, mut hierarchy) = load_text(&saved);
    let back = hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &test_modules::SEQUENCE.kind())
        .unwrap();
    commit(&mut parts, &mut hierarchy);
    let node = parts.controller.graph().node(back.part).unwrap();
    for (index, value) in &values {
        assert_eq!(node.data(*index), Some(value));
    }
}

/// The places that the hierarchy gives are those of the patch that is written back:
/// for modules, at every level, for a stack, which is one place, and for a part that a
/// slot holds.
#[test]
fn places_are_those_of_the_patch() {
    let (mut parts, mut hierarchy) = load();
    let id = |hierarchy: &Hierarchy, path: &[u32]| hierarchy.ids().get(&ModulePath(path.to_vec())).unwrap();
    let modules = [id(&hierarchy, &[7, 2]), ModuleId(8), ModuleId(10)];
    for module in modules {
        set(&mut parts, module, &some_audio());
    }
    commit(&mut parts, &mut hierarchy);
    let layout = |_: u32| Layout::default();
    let swap = hierarchy.swap_to_module(&mut parts.controller, &layout, ModuleId(9), &osc::OSCILLATOR.kind());
    swap.unwrap();
    hierarchy.finish_fade(&mut parts.controller, ModuleId(9));
    commit(&mut parts, &mut hierarchy);

    let mut held = Vec::new();
    hierarchy.each_held_data(&mut |entry, _| {
        assert_eq!(entry.kind, test_modules::DATA.kind());
        held.push(entry.place.clone());
    });
    assert_eq!(held.len(), 1);
    let live = modules[..2]
        .iter()
        .map(|&module| hierarchy.data_place(module, "audio").unwrap());
    let mut places: Vec<_> = live.chain(held).collect();
    places.sort();
    let mut patch = hierarchy.unflatten(parts.controller.graph(), |_| Layout::default());
    let mut written = Vec::new();
    patch.each_data(|place, _, _| written.push(place.clone()));
    assert_eq!(places.len(), 3);
    assert_eq!(places, written, "in the order of the patch too");

    let copy = id(&hierarchy, &[7, COPY_STEP + 1, 2]);
    assert_eq!(
        hierarchy.data_place(copy, "audio"),
        hierarchy.data_place(modules[0], "audio")
    );
}
