//! Renaming an exposed item (panels.md, Edit, the Name row).

use super::panels::{DESIGNED, settled};
use super::*;
use crate::slot::tests::SLOT_FILE;
use crate::{Mode, RenameRefusal, clean_name};
use kudelma_core::param;
use kudelma_modules::filter;

/// The Voice's path.
fn voice() -> ModulePath {
    ModulePath::top(1)
}

/// The front panel's level.
fn root() -> ModulePath {
    ModulePath::root()
}

/// Renames, or says why not.
fn try_rename(
    hierarchy: &mut Hierarchy,
    controller: &Controller,
    level: &ModulePath,
    from: &str,
    to: &str,
) -> Result<Option<String>, RenameRefusal> {
    hierarchy.rename_exposed(controller.graph(), controller.registry(), level, from, to)
}

/// Renames and expects the new name.
fn rename(hierarchy: &mut Hierarchy, controller: &Controller, level: &ModulePath, from: &str, to: &str) -> String {
    try_rename(hierarchy, controller, level, from, to)
        .unwrap()
        .expect("a new name")
}

/// Why a rename of the Voice's Cutoff is refused. Nothing changes then.
fn refused(typed: &str) -> String {
    let (controller, mut hierarchy) = load_text(DESIGNED);
    let before = hierarchy.clone();
    let why = try_rename(&mut hierarchy, &controller, &voice(), "Cutoff", typed).unwrap_err();
    assert_eq!(hierarchy, before, "{typed:?}");
    why.to_string()
}

/// The front panel with the Voice's Cutoff on it, under a name of its own,
/// its Attack, which is the Env's, and a spread and a mapping on Cutoff.
fn with_front() -> (Controller, Hierarchy) {
    let text = DESIGNED
        .replace(
            "    cables: [PatchCable(from: (1, \"out\"), to: (2, \"in\"))],\n)",
            r#"
                cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
                exposed: [
                    Exposed(name: "Voice cutoff", module: 1, param: "Cutoff"),
                    Exposed(name: "Attack", module: 1, param: "Attack"),
                ],
                panel: Some(Panel(size: (6, 3), widgets: [
                    Widget(kind: Knob, at: (0, 0), bind: "Voice cutoff", caption: Some("Cut"), slot: Some(4)),
                    Widget(kind: Knob, at: (3, 0), bind: "Attack"),
                ])),
            )"#,
        )
        .replace(
            r#"            panel: Some(Panel(
                size: (20, 14),"#,
            r#"            mode: Stack,
            copies: 2,
            spread: {"Cutoff": 0.5},
            midi: [PatchMidiMapping(channel: 1, controller: 20, target: (3, "cutoff"))],
            panel: Some(Panel(
                size: (20, 14),"#,
        );
    assert!(text.contains("controller: 20"));
    let (mut controller, mut hierarchy) = load_text(&text);
    let svf = hierarchy.id_at(&voice(), 3).unwrap();
    let cutoff = param!(filter::SVF, "cutoff").index();
    controller.set_param(svf, cutoff, 640.0).unwrap();
    settled(&mut hierarchy, &mut controller);
    (controller, hierarchy)
}

/// A rename inside a sub-patch takes the widget, the spread, and the front
/// panel's item with it. The value, the mapping, the caption, and the
/// controller slot stay, and Undo, Redo, and a save keep it all.
#[test]
fn a_rename_takes_everything_that_names_the_item_with_it() {
    let (mut controller, mut hierarchy) = with_front();
    let before = settled(&mut hierarchy, &mut controller);
    let first = hierarchy.clone();
    assert_eq!(
        rename(&mut hierarchy, &controller, &voice(), "Cutoff", " Tone "),
        "Tone"
    );
    let after = settled(&mut hierarchy, &mut controller);
    let definition = hierarchy.definition_at(&voice()).unwrap();
    assert_eq!(definition.exposed[0].name, "Tone");
    assert_eq!(definition.modes.spread.get("Tone"), Some(&0.5));
    assert_eq!(definition.modes.spread.get("Cutoff"), None);
    let widget = definition.panel.as_ref().unwrap().widget("Tone").unwrap();
    assert_eq!((widget.caption.as_deref(), widget.slot), (Some("Cut"), Some(2)));
    assert_eq!(after.exposed[0].name, "Voice cutoff", "the outer name is its own");
    assert_eq!(after.exposed[0].item, ItemRef::param("Tone"));
    assert_eq!(after.panel, before.panel, "and so is the outer panel");
    assert_eq!(
        after.modules[0].params.get("Tone"),
        Some(&kudelma_core::SavedValue::Number(640.0)),
        "the value"
    );
    assert!(!after.modules[0].params.contains_key("Cutoff"));
    assert_eq!(after.subpatches["voice"].midi, before.subpatches["voice"].midi);
    let target = hierarchy.exposed_target(FRONT_PANEL, ItemIndex(0)).unwrap();
    assert_eq!(target.param, "cutoff");
    // Undo, and then Redo, put a copy back.
    let renamed = hierarchy.clone();
    hierarchy.restore(&first);
    assert_eq!(text(&settled(&mut hierarchy, &mut controller)), text(&before));
    hierarchy.restore(&renamed);
    assert_eq!(text(&settled(&mut hierarchy, &mut controller)), text(&after));
}

/// An assignment from outside onto the item is saved by its new name.
#[test]
fn an_assignment_from_outside_follows_a_rename() {
    let text = DESIGNED.replace(
        "        PatchModule(id: 3, kind: \"core.clock.transport@1\"),\n    ],",
        r#"        PatchModule(id: 3, kind: "core.clock.transport@1"),
            PatchModule(id: 4, kind: "core.mod.envelope@1"),
        ],
        modulation: [PatchModulation(source: (4, "out"), target: (1, "Cutoff"), depth: 0.5)],"#,
    );
    assert_ne!(text, DESIGNED);
    let (mut controller, mut hierarchy) = load_text(&text);
    rename(&mut hierarchy, &controller, &voice(), "Cutoff", "Tone");
    let after = settled(&mut hierarchy, &mut controller);
    assert_eq!(after.modulation[0].target, (1, "Tone".to_string()));
    assert_eq!(after.modulation[0].depth, 0.5);
}

/// The front panel's own item is renamed there alone: its widget follows,
/// and the sub-patch keeps its name.
#[test]
fn a_rename_on_the_front_panel_stays_there() {
    let (mut controller, mut hierarchy) = with_front();
    let before = settled(&mut hierarchy, &mut controller);
    assert_eq!(
        rename(&mut hierarchy, &controller, &root(), "Voice cutoff", "Tone"),
        "Tone"
    );
    let after = settled(&mut hierarchy, &mut controller);
    assert_eq!(after.exposed[0].name, "Tone");
    assert_eq!(after.exposed[0].item, ItemRef::param("Cutoff"));
    let widget = after.panel.as_ref().unwrap().widget("Tone").unwrap();
    assert_eq!((widget.caption.as_deref(), widget.slot), (Some("Cut"), Some(4)));
    assert_eq!(after.subpatches, before.subpatches);
    assert_eq!(after.modules, before.modules);
}

/// A rename two levels down reaches the surface around it, which keeps its
/// own name, and nothing further out. The display beside it stays.
#[test]
fn a_rename_two_levels_down_changes_the_surface_around_it() {
    let (mut controller, mut hierarchy) = with_front();
    let env = voice().child(4);
    let before = settled(&mut hierarchy, &mut controller);
    assert_eq!(rename(&mut hierarchy, &controller, &env, "Attack", "Rise"), "Rise");
    let after = settled(&mut hierarchy, &mut controller);
    let outer = &after.subpatches["voice"].exposed[3];
    assert_eq!((outer.name.as_str(), &outer.item), ("Attack", &ItemRef::param("Rise")));
    assert_eq!(after.exposed, before.exposed, "the front panel names the Voice's item");
    assert_eq!(rename(&mut hierarchy, &controller, &env, "Level", "Glow"), "Glow");
    let after = settled(&mut hierarchy, &mut controller);
    let outer = &after.subpatches["voice"].exposed[4];
    assert_eq!(
        (outer.name.as_str(), &outer.item),
        ("Inner level", &ItemRef::display("Glow"))
    );
    let target = hierarchy.exposed_target(FRONT_PANEL, ItemIndex(1)).unwrap();
    assert_eq!(target.param, "attack");
}

/// What the definition stores for an item a nested sub-patch has goes with
/// the item.
#[test]
fn the_stored_value_of_a_nested_item_follows_its_name() {
    let (mut controller, mut hierarchy) = with_front();
    let key = (4, "Attack".to_string());
    let stored = hierarchy.definition_at(&voice()).unwrap().defaults.get(&key).cloned();
    let stored = stored.expect("the definition stores a value");
    rename(&mut hierarchy, &controller, &voice().child(4), "Attack", "Rise");
    settled(&mut hierarchy, &mut controller);
    let defaults = &hierarchy.definition_at(&voice()).unwrap().defaults;
    assert_eq!(defaults.get(&(4, "Rise".to_string())), Some(&stored));
    assert!(!defaults.contains_key(&key));
}

/// An automatic panel stays automatic.
#[test]
fn a_rename_leaves_an_automatic_panel_automatic() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    assert!(hierarchy.set_panel(&voice(), None));
    settled(&mut hierarchy, &mut controller);
    rename(&mut hierarchy, &controller, &voice(), "Cutoff", "Tone");
    settled(&mut hierarchy, &mut controller);
    assert_eq!(hierarchy.panel_at(&voice()), None);
}

/// The refusals, in the words the player reads. None changes anything.
#[test]
fn a_name_that_cannot_be_given_says_why() {
    for empty in ["", "  \t ", "\u{200b}", "\n", "\u{200d}", "\u{202e}\u{2066}", "\u{ad}"] {
        assert_eq!(refused(empty), "A name needs text. Kept \"Cutoff\".", "{empty:?}");
    }
    assert_eq!(refused("Attack"), "Attack is on the panel already.");
    assert_eq!(refused(" Inner  level "), "Inner level is on the panel already.");
    assert_eq!(refused(&"é".repeat(81)), "A name has at most 80 characters.");
    let (controller, mut hierarchy) = load_text(DESIGNED);
    assert_eq!(
        try_rename(&mut hierarchy, &controller, &voice(), "Nothing", "Tone"),
        Err(RenameRefusal::Gone)
    );
    assert_eq!(
        try_rename(&mut hierarchy, &controller, &voice().child(3), "Cutoff", "Tone"),
        Err(RenameRefusal::Gone),
        "a module has no surface"
    );
    rename(&mut hierarchy, &controller, &voice(), "Cutoff", &"é".repeat(80));
    rename(&mut hierarchy, &controller, &voice(), "Attack", "attack");
    rename(&mut hierarchy, &controller, &voice(), "Level", "Attack");
}

/// The name an item has is no new name, however it is typed.
#[test]
fn the_same_name_changes_nothing() {
    let (controller, mut hierarchy) = load_text(DESIGNED);
    let before = hierarchy.clone();
    for same in ["Cutoff", " Cutoff ", "Cut\u{200b}off"] {
        assert_eq!(
            try_rename(&mut hierarchy, &controller, &voice(), "Cutoff", same),
            Ok(None)
        );
    }
    assert_eq!(hierarchy, before);
}

/// A name is one line with no hidden marks, and keeps the two joiners: a
/// Persian word keeps its zero-width non-joiner.
#[test]
fn a_name_is_cleaned() {
    for (typed, name) in [
        ("  Tone  ", "Tone"),
        ("Low\npass", "Low pass"),
        ("Low\r\n\tpass", "Low pass"),
        ("Low\u{2028}pass\u{2029}", "Low pass"),
        ("a \u{200b} b", "a b"),
        ("ab\u{202e}cd\u{2069}", "abcd"),
        ("\u{feff}a\u{2060}b\u{7}", "ab"),
        // A soft hyphen and the other marks no one sees go too, so
        // "To\u{ad}ne" is "Tone" and meets the Tone already there.
        ("To\u{ad}ne", "Tone"),
        ("a\u{34f}b\u{61c}c", "abc"),
        ("می\u{200c}خواهم", "می\u{200c}خواهم"),
        ("👩\u{200d}🎤", "👩\u{200d}🎤"),
    ] {
        assert_eq!(clean_name(typed), name, "{typed:?}");
        assert_eq!(clean_name(name), name, "a clean name stays");
    }
}

/// A name pasted with a line break saves and opens as the same name.
#[test]
fn a_pasted_name_saves_and_opens_the_same() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let name = rename(
        &mut hierarchy,
        &controller,
        &voice(),
        "Cutoff",
        "Low \"pass\"\nfilter\u{202e}",
    );
    assert_eq!(name, "Low \"pass\" filter");
    let after = settled(&mut hierarchy, &mut controller);
    let (_, again) = load(&Patch::from_ron(&text(&after)).unwrap());
    assert_eq!(again.definition_at(&voice()).unwrap().exposed[0].name, name);
}

/// A name from a file can be any text. It opens as it is, a message shows
/// it clean and cut, and it is cleaned when it is renamed.
#[test]
fn a_long_name_from_a_file_opens_and_is_renamed() {
    let long = format!("{}\u{202e}", "x".repeat(200));
    let (mut controller, mut hierarchy) = load_text(&DESIGNED.replace("\"Cutoff\"", &format!("{long:?}")));
    let file = settled(&mut hierarchy, &mut controller);
    assert_eq!(file.subpatches["voice"].exposed[0].name, long);
    assert_eq!(
        try_rename(&mut hierarchy, &controller, &voice(), &long, &long),
        Ok(None)
    );
    let why = try_rename(&mut hierarchy, &controller, &voice(), &long, "")
        .unwrap_err()
        .to_string();
    assert_eq!(why, format!("A name needs text. Kept \"{}…\".", "x".repeat(80)));
    rename(&mut hierarchy, &controller, &voice(), &long, "Cutoff");
    settled(&mut hierarchy, &mut controller);
}

/// The Member control of a select keeps its name. Exposed again further out
/// it is an ordinary item, and is renamed there.
#[test]
fn the_member_control_keeps_its_name() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    hierarchy
        .set_mode(controller.graph(), ModuleId(1), Mode::Select, &|kind: &str| {
            kind.to_string()
        })
        .unwrap();
    settled(&mut hierarchy, &mut controller);
    let member = ItemRef::param(MEMBER_PARAM);
    let name = hierarchy.expose(controller.graph(), &root(), 1, &member).unwrap();
    assert_eq!(
        try_rename(&mut hierarchy, &controller, &voice(), MEMBER_PARAM, "Tone"),
        Err(RenameRefusal::Member)
    );
    assert_eq!(
        try_rename(&mut hierarchy, &controller, &voice(), "Cutoff", MEMBER_PARAM),
        Err(RenameRefusal::Taken(MEMBER_PARAM.to_string()))
    );
    rename(&mut hierarchy, &controller, &root(), &name, "Choice");
    let after = settled(&mut hierarchy, &mut controller);
    assert_eq!(after.exposed[0].item, member);
    assert_eq!(after.exposed[0].name, "Choice");
}

/// A Comb that shows its cutoff, a time called Tone, and a frequency called
/// Mix. It is in the Voice's Filter slot, or on its own, as `filled` says.
fn comb(filled: bool) -> (Controller, Hierarchy) {
    let exposed = r#"Exposed(name: "cutoff", module: 3, param: "cutoff")"#;
    assert!(SLOT_FILE.contains(exposed));
    let text = SLOT_FILE
        .replace(
            exposed,
            &format!(
                r#"{exposed}, Exposed(name: "Tone", module: 2, param: "time"),
                    Exposed(name: "Mix", module: 5, param: "cutoff")"#
            ),
        )
        .replace(
            r#"PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),"#,
            r#"PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
                PatchModule(id: 5, kind: "core.filter.multimode@2"),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),"#,
        )
        .replace(r#"SubPatch("comb"): Held(params: {"cutoff": 800.0}),"#, "");
    assert!(text.contains("id: 5, kind: \"core.filter.multimode@2\""));
    let text = if filled {
        text.replace(
            r#"kind: "core.filter.ladder@1", params: {"cutoff": 800.0, "drive": 0.3}"#,
            r#"kind: "core.struct.subpatch@1", subpatch: Some("comb")"#,
        )
    } else {
        text.replace(
            r#"PatchModule(id: 1, kind: "core.osc.noise@1"),"#,
            r#"PatchModule(id: 1, kind: "core.osc.noise@1"),
            PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("comb")),"#,
        )
    };
    load_text(&text)
}

/// Where the Comb is.
fn comb_level(filled: bool) -> ModulePath {
    if filled {
        ModulePath::top(2).child(3)
    } else {
        ModulePath::top(7)
    }
}

/// A name that a role of the sub-patch has is not renamed while the sub-patch
/// fits the role, in a slot and out of one, and none takes one for another
/// kind of control. Another name is free to change, and Unexpose still works.
#[test]
fn a_name_that_a_role_uses_stays() {
    for filled in [true, false] {
        let (mut controller, mut hierarchy) = comb(filled);
        let level = comb_level(filled);
        let before = hierarchy.clone();
        let mut refused = |from: &str, to: &str| {
            try_rename(&mut hierarchy, &controller, &level, from, to)
                .unwrap_err()
                .to_string()
        };
        assert_eq!(
            refused("cutoff", "Brightness"),
            "Comb fills Filter, which uses \"cutoff\". Kept \"cutoff\"."
        );
        assert_eq!(
            refused("Mix", "resonance"),
            "Comb fills Filter, where \"resonance\" is another kind of control. Kept \"Mix\"."
        );
        assert_eq!(hierarchy, before);
        assert_eq!(rename(&mut hierarchy, &controller, &level, "Tone", "Time"), "Time");
        settled(&mut hierarchy, &mut controller);
        assert!(hierarchy.unexpose(&level, 3, &ItemRef::param("cutoff")));
        hierarchy.sync(&mut controller).unwrap();
    }
}

/// A part in a slot that no longer fits its role still refuses a rename
/// that adds another kind of control under one of the role's names, since
/// the slot finds its controls by those names. A rename that leaves what
/// does not fit as it was is free.
#[test]
fn a_part_that_no_longer_fits_takes_no_role_name_for_another_kind() {
    let (mut controller, mut hierarchy) = comb(true);
    let level = comb_level(true);
    // Without its cutoff, the Comb no longer fits the Filter role.
    assert!(hierarchy.unexpose(&level, 3, &ItemRef::param("cutoff")));
    hierarchy.sync(&mut controller).unwrap();
    let before = hierarchy.clone();
    let refused = try_rename(&mut hierarchy, &controller, &level, "Mix", "resonance").unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Comb fills Filter, where \"resonance\" is another kind of control. Kept \"Mix\"."
    );
    assert_eq!(hierarchy, before);
    assert_eq!(rename(&mut hierarchy, &controller, &level, "Tone", "Time"), "Time");
}

/// An optional name of the role stays too. So does one in a part that fills a
/// slot without declaring the role.
#[test]
fn an_optional_name_and_an_undeclared_role_count() {
    let (controller, mut hierarchy) = comb(true);
    let level = comb_level(true);
    let key = hierarchy.instances[&level].key.clone();
    let item = &mut hierarchy.definitions.get_mut(&key).unwrap().exposed[2];
    item.name = "resonance".into();
    item.item = ItemRef::param("resonance");
    assert_eq!(
        try_rename(&mut hierarchy, &controller, &level, "resonance", "Ring")
            .unwrap_err()
            .to_string(),
        "Comb fills Filter, which uses \"resonance\". Kept \"resonance\"."
    );
    hierarchy.definitions.get_mut(&key).unwrap().roles.clear();
    let why = try_rename(&mut hierarchy, &controller, &level, "cutoff", "Brightness");
    assert!(matches!(why, Err(RenameRefusal::RoleUses(..))));
}

/// A display with the name of a role's parameter is not what the slot finds,
/// so it is free to change.
#[test]
fn a_display_with_a_roles_name_is_renamed() {
    for filled in [true, false] {
        let (controller, mut hierarchy) = comb(filled);
        let level = comb_level(filled);
        let key = hierarchy.instances[&level].key.clone();
        let items = &mut hierarchy.definitions.get_mut(&key).unwrap().exposed;
        items.retain(|item| item.name != "resonance");
        let module = items[0].module;
        items.push(Exposed {
            hover: None,
            name: "resonance".into(),
            module,
            item: ItemRef::output("out"),
            range: None,
            grid: None,
        });
        assert_eq!(rename(&mut hierarchy, &controller, &level, "resonance", "Ring"), "Ring");
    }
}

/// A rename that makes a sub-patch fit the role it declares is allowed, and
/// so is one of a role's name while it does not fit.
#[test]
fn a_rename_that_makes_a_sub_patch_fit_is_allowed() {
    let (mut controller, mut hierarchy) = comb(false);
    let level = comb_level(false);
    let key = hierarchy.instances[&level].key.clone();
    hierarchy.definitions.get_mut(&key).unwrap().exposed[0].name = "Brightness".into();
    rename(&mut hierarchy, &controller, &level, "Tone", "resonance");
    rename(&mut hierarchy, &controller, &level, "resonance", "Tone");
    rename(&mut hierarchy, &controller, &level, "Brightness", "cutoff");
    settled(&mut hierarchy, &mut controller);
    let why = try_rename(&mut hierarchy, &controller, &level, "cutoff", "Brightness");
    assert!(matches!(why, Err(RenameRefusal::RoleUses(..))));
}
