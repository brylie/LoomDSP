//! Choices go by name through copy and paste (ADR-0092,
//! port-and-parameter-text.md, Choices go by name).

use super::*;
use kudelma_core::SavedValue;

/// A patch with one sub-patch tile whose `Wave` is `param` of the inner module
/// `kind`, and is `wave` on the tile.
fn tile(kind: &str, param: &str, wave: &str) -> String {
    format!(
        r#"Patch(version: 1, subpatches: {{
            "voice": SubPatch(metadata: Metadata(name: "Voice"),
                exposed: [Exposed(name: "Wave", module: 1, param: "{param}")],
                modules: [PatchModule(id: 1, kind: "{kind}")]),
        }}, modules: [
            PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {{"Wave": {wave}}}),
        ])"#
    )
}

/// The text that a copy of every tile of `text` gives.
fn copied(text: &str) -> String {
    let patch = Patch::from_ron(text).unwrap();
    let mut c = parts().controller;
    let mut ids = kudelma_patch::FlatIds::new();
    patch.load_with_ids(&mut c, &mut ids).unwrap();
    let hierarchy = Hierarchy::from_patch(&patch, c.graph(), ids, c.registry()).unwrap();
    let selection: BTreeSet<u32> = patch.modules.iter().map(|m| m.id).collect();
    Group::from_selection(
        c.graph(),
        c.registry(),
        &hierarchy,
        &root(),
        &BTreeMap::new(),
        &selection,
        false,
    )
    .to_text(None)
}

/// Pastes `text` into an empty patch, and gives what a save then writes.
fn pasted(text: &str) -> Result<Patch, String> {
    let mut c = parts().controller;
    let mut hierarchy = flat(c.graph());
    let group = Group::from_text(text, c.registry(), None)?;
    let added = group.add(
        &mut c,
        &mut hierarchy,
        &root(),
        &mut BTreeMap::new(),
        &mut BTreeMap::new(),
        (0.0, 0.0),
    );
    if added.is_err() {
        assert_eq!(c.graph().nodes().count(), 0, "a refused paste adds nothing");
    }
    added?;
    Ok(hierarchy.unflatten(c.graph(), |_| Layout::default()))
}

/// The value of `Wave` on the only tile of `patch`.
fn wave(patch: &Patch) -> &SavedValue {
    &patch.modules.iter().find(|m| m.is_instance()).unwrap().params["Wave"]
}

/// A tile that exposes a choice carries its name through copy and paste.
#[test]
fn a_tile_keeps_its_choice() {
    let text = copied(&tile(&kudelma_modules::lfo::LFO.kind(), "shape", r#""Triangle""#));
    assert!(text.contains(r#""Wave": "Triangle""#), "{text}");
    assert_eq!(wave(&pasted(&text).unwrap()), &SavedValue::from("Triangle"));
}

/// A tile that exposes a parameter of a module this build does not know can be
/// copied and pasted, and keeps the value as it was: a name, or a number.
#[test]
fn a_tile_over_an_unknown_module_keeps_its_value() {
    for (value, kept) in [
        (r#""Ricochet""#, SavedValue::from("Ricochet")),
        ("0.25", SavedValue::Number(0.25)),
    ] {
        let text = copied(&tile("future.bow@1", "technique", value));
        let saved = pasted(&text).unwrap();
        assert_eq!(wave(&saved), &kept);
        assert_eq!(saved.modules.len(), 1);
    }
}

/// A value that does not fit refuses the paste, and the message names the module.
#[test]
fn a_refused_choice_names_its_module() {
    let lfo = kudelma_modules::lfo::LFO.kind();
    let name = pasted(&tile(&lfo, "shape", r#""Wobble""#)).unwrap_err();
    assert!(name.contains("module 2: `shape` has no choice \"Wobble\""), "{name}");
    let place = pasted(&tile(&lfo, "shape", "1.0")).unwrap_err();
    assert!(
        place.contains("module 2: `shape` takes the name of a choice, not 1"),
        "{place}"
    );
}

/// The Member of a select sub-patch is a number, and a name for it refuses the
/// paste as it refuses a load.
#[test]
fn a_name_for_a_member_is_refused() {
    let text = format!(
        r#"Patch(version: 1, subpatches: {{
            "pick": SubPatch(metadata: Metadata(name: "Pick"), mode: Select, modules: [
                PatchModule(id: 1, kind: "{0}"), PatchModule(id: 2, kind: "{0}"),
            ]),
        }}, modules: [
            PatchModule(id: 3, kind: "core.struct.subpatch@1", subpatch: Some("pick"), params: {{"member": "Second"}}),
        ])"#,
        osc::OSCILLATOR.kind()
    )
    .replace("\"member\"", &format!("{:?}", kudelma_patch::modes::MEMBER_PARAM));
    let refused = pasted(&text).unwrap_err();
    assert!(
        refused.contains("module 3: ") && refused.contains("takes a number, not \"Second\""),
        "{refused}"
    );
    let patch = Patch::from_ron(&text).unwrap();
    let load = patch
        .load_into(&mut parts().controller)
        .expect_err("a load refuses it too");
    assert!(refused.ends_with(&load.to_string()), "{refused} and {load}");
}
