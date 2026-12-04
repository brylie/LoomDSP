//! Renaming an exposed item (panels.md, Edit, the Name row).

use super::panels::{DESIGNED, settled};
use super::*;
use crate::{Mode, RenameRefusal, clean_name};

/// The Voice's path.
fn voice() -> ModulePath {
    ModulePath::top(1)
}

/// The front panel's level.
fn root() -> ModulePath {
    ModulePath::root()
}

/// Renames and expects the new name.
fn rename(hierarchy: &mut Hierarchy, level: &ModulePath, from: &str, to: &str) -> String {
    hierarchy.rename_exposed(level, from, to).unwrap().expect("a new name")
}

/// Why a rename of the Voice's Cutoff is refused. Nothing changes then.
fn refused(typed: &str) -> String {
    let (_, mut hierarchy) = load_text(DESIGNED);
    let before = hierarchy.clone();
    let why = hierarchy.rename_exposed(&voice(), "Cutoff", typed).unwrap_err();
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
                size: (20, 12),"#,
            r#"            mode: Stack,
            copies: 2,
            spread: {"Cutoff": 0.5},
            midi: [PatchMidiMapping(channel: 1, controller: 20, target: (3, "cutoff"))],
            panel: Some(Panel(
                size: (20, 12),"#,
        );
    assert!(text.contains("controller: 20"));
    let (mut controller, mut hierarchy) = load_text(&text);
    let svf = hierarchy.id_at(&voice(), 3).unwrap();
    let cutoff = controller.graph().node(svf).unwrap().parameter_index("cutoff").unwrap();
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
    assert_eq!(rename(&mut hierarchy, &voice(), "Cutoff", " Tone "), "Tone");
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
    assert_eq!(after.modules[0].params.get("Tone"), Some(&640.0), "the value");
    assert!(!after.modules[0].params.contains_key("Cutoff"));
    assert_eq!(after.subpatches["voice"].midi, before.subpatches["voice"].midi);
    let target = hierarchy.exposed_target(FRONT_PANEL, ItemIndex(0)).unwrap();
    assert_eq!(target.param, "cutoff");
    // Undo, and then Redo, put a copy back.
    let renamed = hierarchy.clone();
    hierarchy = first;
    assert_eq!(text(&settled(&mut hierarchy, &mut controller)), text(&before));
    hierarchy = renamed;
    assert_eq!(text(&settled(&mut hierarchy, &mut controller)), text(&after));
}

/// The front panel's own item is renamed there alone: its widget follows,
/// and the sub-patch keeps its name.
#[test]
fn a_rename_on_the_front_panel_stays_there() {
    let (mut controller, mut hierarchy) = with_front();
    let before = settled(&mut hierarchy, &mut controller);
    assert_eq!(rename(&mut hierarchy, &root(), "Voice cutoff", "Tone"), "Tone");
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
    assert_eq!(rename(&mut hierarchy, &env, "Attack", "Rise"), "Rise");
    let after = settled(&mut hierarchy, &mut controller);
    let outer = &after.subpatches["voice"].exposed[3];
    assert_eq!((outer.name.as_str(), &outer.item), ("Attack", &ItemRef::param("Rise")));
    assert_eq!(after.exposed, before.exposed, "the front panel names the Voice's item");
    assert_eq!(rename(&mut hierarchy, &env, "Level", "Glow"), "Glow");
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
    rename(&mut hierarchy, &voice().child(4), "Attack", "Rise");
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
    rename(&mut hierarchy, &voice(), "Cutoff", "Tone");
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
    let (_, mut hierarchy) = load_text(DESIGNED);
    assert_eq!(
        hierarchy.rename_exposed(&voice(), "Nothing", "Tone"),
        Err(RenameRefusal::Gone)
    );
    assert_eq!(
        hierarchy.rename_exposed(&voice().child(3), "Cutoff", "Tone"),
        Err(RenameRefusal::Gone),
        "a module has no surface"
    );
    rename(&mut hierarchy, &voice(), "Cutoff", &"é".repeat(80));
    rename(&mut hierarchy, &voice(), "Attack", "attack");
    rename(&mut hierarchy, &voice(), "Level", "Attack");
}

/// The name an item has is no new name, however it is typed.
#[test]
fn the_same_name_changes_nothing() {
    let (_, mut hierarchy) = load_text(DESIGNED);
    let before = hierarchy.clone();
    for same in ["Cutoff", " Cutoff ", "Cut\u{200b}off"] {
        assert_eq!(hierarchy.rename_exposed(&voice(), "Cutoff", same), Ok(None));
    }
    assert_eq!(hierarchy, before);
}

/// A name is one line with no hidden marks, and keeps the two joiners.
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
    let name = rename(&mut hierarchy, &voice(), "Cutoff", "Low \"pass\"\nfilter\u{202e}");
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
    assert_eq!(hierarchy.rename_exposed(&voice(), &long, &long), Ok(None));
    let why = hierarchy.rename_exposed(&voice(), &long, "").unwrap_err().to_string();
    assert_eq!(why, format!("A name needs text. Kept \"{}…\".", "x".repeat(80)));
    rename(&mut hierarchy, &voice(), &long, "Cutoff");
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
        hierarchy.rename_exposed(&voice(), MEMBER_PARAM, "Tone"),
        Err(RenameRefusal::Member)
    );
    assert_eq!(
        hierarchy.rename_exposed(&voice(), "Cutoff", MEMBER_PARAM),
        Err(RenameRefusal::Taken(MEMBER_PARAM.to_string()))
    );
    rename(&mut hierarchy, &root(), &name, "Choice");
    let after = settled(&mut hierarchy, &mut controller);
    assert_eq!(after.exposed[0].item, member);
    assert_eq!(after.exposed[0].name, "Choice");
}
