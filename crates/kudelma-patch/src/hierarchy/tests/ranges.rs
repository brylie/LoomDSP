//! The narrower range of an exposed item (panels.md, Edit, the Low and High
//! rows).

use super::panels::settled;
use super::*;
use crate::slot::tests::SLOT_FILE;
use crate::{Mode, RangeChange, RangeRefusal};
use kudelma_core::{MidiControl, MidiEvent, ParamRange, param};
use kudelma_modules::{filter, gate, level};

/// The Voice's path in [`SLOT_FILE`].
fn voice() -> ModulePath {
    ModulePath::top(2)
}

/// [`SLOT_FILE`] with the Comb in the Filter slot, its cutoff from 200 to
/// 2000 Hz, and the Voice's as `outer` says.
fn comb_in_the_slot(outer: &str) -> String {
    let text = SLOT_FILE
        .replace(
            r#"kind: "core.filter.ladder@1", params: {"cutoff": 800.0, "drive": 0.3}"#,
            r#"kind: "core.struct.subpatch@1", subpatch: Some("comb")"#,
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
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads the parameter the sub-patch file exposes (ADR-0080)"
)]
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
        assert_eq!(
            instance.params["cutoff"],
            kudelma_core::SavedValue::Number(span.1),
            "{outer}"
        );
    }
}

/// An empty slot has nothing further in.
#[test]
fn an_empty_slot_has_no_range_inside() {
    let text = comb_in_the_slot("Some((100.0, 500.0))").replace("part: Some(3)", "part: None");
    let text = text.replace(
        "                PatchModule(id: 3, kind: \"core.struct.subpatch@1\", subpatch: Some(\"comb\")),\n",
        "",
    );
    let (_, hierarchy) = load_text(&text);
    let exposed = hierarchy.definition_at(&voice()).unwrap().exposed[0].clone();
    assert_eq!(hierarchy.exposed_range(&voice(), &exposed), Some((100.0, 500.0)));
}

/// The front panel's level.
fn root() -> ModulePath {
    ModulePath::root()
}

/// The nested example, with a Filter in a Voice, and `cutoff` on the front
/// panel. Its value is 1000 Hz, and no level narrows it.
fn nested() -> (EngineParts, Hierarchy) {
    let mut file = nested_example();
    for key in ["voice", "filter"] {
        file.subpatches.get_mut(key).unwrap().exposed[0].range = None;
    }
    let voice = file.modules.iter_mut().find(|m| m.id == 2).unwrap();
    voice.params.insert("cutoff".into(), 1000.0_f32.into());
    file.exposed.push(Exposed {
        hover: None,
        name: "Tone".into(),
        module: 2,
        item: ItemRef::param("cutoff"),
        range: None,
        grid: None,
    });
    parts(&file)
}

/// `patch` in an engine of its own.
fn parts(patch: &Patch) -> (EngineParts, Hierarchy) {
    let mut parts = create_engine(kudelma_modules::registry(), EngineConfig::default());
    let mut ids = FlatIds::new();
    patch.load_with_ids(&mut parts.controller, &mut ids).unwrap();
    let graph = parts.controller.graph();
    let hierarchy = Hierarchy::from_patch(patch, graph, ids, parts.controller.registry()).unwrap();
    (parts, hierarchy)
}

/// Patch text with one module, `kind`, and what the front panel exposes.
fn one(kind: &str, params: &str, exposed: &str) -> (EngineParts, Hierarchy) {
    let text = format!(
        r#"Patch(version: 1, metadata: Metadata(name: "One"),
            modules: [PatchModule(id: 1, kind: "{kind}@1", params: {{{params}}})],
            exposed: [{exposed}])"#
    );
    parts(&Patch::from_ron(&text).unwrap())
}

/// Plays a block.
fn play(parts: &mut EngineParts) {
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    parts.engine.process(&mut left, &mut right);
    parts.controller.sync_midi();
}

/// Gives the item called `name` on the surface of `level` a range, and does
/// all that follows, as the editor does.
fn set(
    parts: &mut EngineParts,
    hierarchy: &mut Hierarchy,
    level: &ModulePath,
    name: &str,
    ends: (Option<f32>, Option<f32>),
) -> RangeChange {
    let graph = parts.controller.graph();
    let change = hierarchy.set_exposed_range(graph, level, name, ends.0, ends.1).unwrap();
    follow(parts, hierarchy, level, name, &change);
    change
}

/// What follows a new range.
fn follow(parts: &mut EngineParts, hierarchy: &mut Hierarchy, level: &ModulePath, name: &str, change: &RangeChange) {
    let (module, index) = (change.item.module, change.item.index);
    if let Some(control) = change.control {
        parts.controller.set_range(module, index, control).unwrap();
    }
    hierarchy.sync(&mut parts.controller).unwrap();
    parts.controller.commit().unwrap();
    finish(parts, hierarchy, level, name);
}

/// The value that is set after the commit.
fn finish(parts: &mut EngineParts, hierarchy: &Hierarchy, level: &ModulePath, name: &str) {
    let item = hierarchy.item_range(parts.controller.graph(), level, name).unwrap();
    if let Some(value) = hierarchy.value_to_set(parts.controller.graph(), level, name) {
        parts.controller.set_param(item.module, item.index, value).unwrap();
    }
}

/// The value behind the item called `name` on the surface of `level`.
fn value(parts: &EngineParts, hierarchy: &Hierarchy, level: &ModulePath, name: &str) -> f32 {
    let item = hierarchy.item_range(parts.controller.graph(), level, name).unwrap();
    parts.controller.graph().node(item.module).unwrap().params[item.index]
}

/// A range on each level moves a value outside it, keeps one inside, and is
/// what MIDI sweeps. Undo, Redo, and a save keep it.
#[test]
fn a_range_moves_a_value_outside_it() {
    let levels = [
        (root(), "Tone"),
        (ModulePath::top(2), "cutoff"),
        (ModulePath::top(2).child(5), "cutoff"),
    ];
    for (level, name) in levels {
        for (low, high, moved) in [(200.0, 2000.0, 1000.0), (2000.0, 4000.0, 2000.0), (50.0, 500.0, 500.0)] {
            let (mut parts, mut hierarchy) = nested();
            let before = settled(&mut hierarchy, &mut parts.controller);
            let first = hierarchy.clone();
            let change = set(&mut parts, &mut hierarchy, &level, name, (Some(low), Some(high)));
            assert!(change.changed && !change.low_moved && !change.high_moved);
            assert_eq!(change.item.range, Some((low, high)));
            assert_eq!(change.item.ends, (20.0, 20000.0));
            assert_eq!(value(&parts, &hierarchy, &level, name), moved, "{level}");
            let after = settled(&mut hierarchy, &mut parts.controller);
            assert_eq!(
                limit(&parts.controller, &hierarchy, FRONT_PANEL, 0),
                Some((low, high)),
                "{level}"
            );
            let second = hierarchy.clone();
            // Undo, and then Redo, put a copy back.
            hierarchy = first;
            parts
                .controller
                .set_param(change.item.module, change.item.index, 1000.0)
                .unwrap();
            assert_eq!(text(&settled(&mut hierarchy, &mut parts.controller)), text(&before));
            assert_eq!(limit(&parts.controller, &hierarchy, FRONT_PANEL, 0), None);
            hierarchy = second;
            parts
                .controller
                .set_param(change.item.module, change.item.index, moved)
                .unwrap();
            assert_eq!(text(&settled(&mut hierarchy, &mut parts.controller)), text(&after));
        }
    }
}

/// A mapped control that sends during the change, also one whose control
/// change the engine has not seen yet: what it put outside the range is moved
/// in, and the next control change lands at its place in it.
#[test]
fn a_mapped_control_ends_inside_the_new_range() {
    let control = MidiControl {
        channel: 0,
        controller: 20,
    };
    let send = |parts: &mut EngineParts, value| {
        assert!(parts.midi.send(MidiEvent::control_change(0, 0, 20, value)));
        play(parts);
    };
    for (level, name) in [(root(), "Tone"), (ModulePath::top(2), "cutoff")] {
        // A control change before the sync, the commit, and the value, and
        // one that waits while these two are sent.
        for at in 0..4 {
            let (mut parts, mut hierarchy) = nested();
            let item = hierarchy.item_range(parts.controller.graph(), &level, name).unwrap();
            parts.controller.map_midi(control, item.module, item.index).unwrap();
            parts.controller.commit().unwrap();
            play(&mut parts);
            let graph = parts.controller.graph();
            hierarchy
                .set_exposed_range(graph, &level, name, Some(200.0), Some(2000.0))
                .unwrap();
            if at == 0 {
                send(&mut parts, 127);
                assert_eq!(value(&parts, &hierarchy, &level, name), 20000.0);
            }
            hierarchy.sync(&mut parts.controller).unwrap();
            if at == 1 {
                send(&mut parts, 127);
            }
            if at == 3 {
                assert!(parts.midi.send(MidiEvent::control_change(0, 0, 20, 127)));
            }
            parts.controller.commit().unwrap();
            if at == 2 {
                send(&mut parts, 0);
            }
            finish(&mut parts, &hierarchy, &level, name);
            play(&mut parts);
            let now = value(&parts, &hierarchy, &level, name);
            assert!((200.0..=2000.0).contains(&now), "{now} at {at}");
            for (sent, expected) in [(127, 2000.0), (0, 200.0)] {
                send(&mut parts, sent);
                let now = value(&parts, &hierarchy, &level, name);
                assert!((now - expected).abs() < 0.01, "{now} at {at}");
            }
        }
    }
}

/// An empty end is the one a level further in gives, and an end past that
/// one is moved to it. A range equal to it is none.
#[test]
fn the_ends_are_those_of_the_level_further_in() {
    let (mut parts, mut hierarchy) = nested();
    let filter = ModulePath::top(2).child(5);
    set(
        &mut parts,
        &mut hierarchy,
        &filter,
        "cutoff",
        (Some(200.0), Some(2000.0)),
    );
    let item = hierarchy
        .item_range(parts.controller.graph(), &voice(), "cutoff")
        .unwrap();
    assert_eq!(
        (item.range, item.ends, item.span()),
        (None, (200.0, 2000.0), (200.0, 2000.0))
    );
    let mut given = |low, high| {
        let change = set(&mut parts, &mut hierarchy, &voice(), "cutoff", (low, high));
        (change.item.range, change.low_moved, change.high_moved)
    };
    assert_eq!(given(Some(300.0), None), (Some((300.0, 2000.0)), false, false));
    assert_eq!(given(Some(300.0), Some(9000.0)), (Some((300.0, 2000.0)), false, true));
    assert_eq!(given(Some(5.0), Some(1500.0)), (Some((200.0, 1500.0)), true, false));
    assert_eq!(given(Some(5.0), Some(90000.0)), (None, true, true));
    assert_eq!(given(None, Some(500.0)), (Some((200.0, 500.0)), false, false));
    assert_eq!(given(None, None), (None, false, false));
    // The Filter's own ends are the full range, with or without the Voice's.
    given(Some(300.0), None);
    let item = hierarchy
        .item_range(parts.controller.graph(), &filter, "cutoff")
        .unwrap();
    assert_eq!((item.range, item.ends), (Some((200.0, 2000.0)), (20.0, 20000.0)));
    // A sub-patch that fills a slot is a level further in too.
    let (controller, hierarchy) = load_text(&comb_in_the_slot("None"));
    let item = hierarchy.item_range(controller.graph(), &voice(), "cutoff").unwrap();
    assert_eq!(item.ends, (200.0, 2000.0));
}

/// The value of an inner item stays inside the range of a surface around it.
#[test]
fn a_moved_value_stays_inside_the_outer_range() {
    let (mut parts, mut hierarchy) = nested();
    set(&mut parts, &mut hierarchy, &root(), "Tone", (Some(900.0), Some(3000.0)));
    let filter = ModulePath::top(2).child(5);
    set(
        &mut parts,
        &mut hierarchy,
        &filter,
        "cutoff",
        (Some(1500.0), Some(9000.0)),
    );
    assert_eq!(value(&parts, &hierarchy, &filter, "cutoff"), 1500.0);
    set(
        &mut parts,
        &mut hierarchy,
        &filter,
        "cutoff",
        (Some(20.0), Some(1000.0)),
    );
    assert_eq!(value(&parts, &hierarchy, &filter, "cutoff"), 1000.0);
    assert_eq!(
        limit(&parts.controller, &hierarchy, FRONT_PANEL, 0),
        Some((900.0, 1000.0))
    );
}

/// Low at or above High is refused, also when both were moved to one end,
/// and so is a number that is none. The same range again is no change.
#[test]
fn low_must_be_below_high() {
    let (mut parts, mut hierarchy) = nested();
    set(&mut parts, &mut hierarchy, &root(), "Tone", (Some(200.0), Some(2000.0)));
    let before = hierarchy.clone();
    for (low, high) in [(500.0, 500.0), (600.0, 500.0), (30000.0, 40000.0), (f32::NAN, 500.0)] {
        let graph = parts.controller.graph();
        let why = hierarchy.set_exposed_range(graph, &root(), "Tone", Some(low), Some(high));
        assert_eq!(why, Err(RangeRefusal::Crossed));
        assert_eq!(hierarchy, before);
    }
    assert_eq!(RangeRefusal::Crossed.to_string(), "Low must be below High.");
    let change = set(&mut parts, &mut hierarchy, &root(), "Tone", (Some(200.0), Some(2000.0)));
    assert!(!change.changed);
    assert_eq!(hierarchy, before);
}

/// A whole number is rounded, then moved, then compared.
#[test]
fn a_whole_number_is_rounded_first() {
    let exposed = r#"Exposed(name: "Steps", module: 1, param: "steps")"#;
    let (mut parts, mut hierarchy) = one(gate::EUCLID.id, "", exposed);
    let item = hierarchy
        .item_range(parts.controller.graph(), &root(), "Steps")
        .unwrap();
    let (low, high) = item.ends;
    let change = set(&mut parts, &mut hierarchy, &root(), "Steps", (Some(3.4), Some(7.5)));
    assert_eq!(
        (change.item.range, change.low_moved, change.high_moved),
        (Some((3.0, 8.0)), false, false)
    );
    let change = set(
        &mut parts,
        &mut hierarchy,
        &root(),
        "Steps",
        (Some(low - 0.4), Some(high + 0.6)),
    );
    assert_eq!(
        (change.item.range, change.low_moved, change.high_moved),
        (None, false, true)
    );
    let graph = parts.controller.graph();
    let why = hierarchy.set_exposed_range(graph, &root(), "Steps", Some(3.6), Some(4.4));
    assert_eq!(why, Err(RangeRefusal::Crossed), "both are 4");
}

/// A range the selected control range does not hold selects the smallest one
/// that does, or the full one. One it holds keeps it, and so does no range.
#[test]
fn a_range_selects_a_control_range_that_holds_it() {
    let exposed = r#"Exposed(name: "Gain", module: 1, param: "depth")"#;
    for (ends, control) in [
        ((Some(-0.5), Some(0.5)), None),
        ((Some(0.5), Some(4.0)), Some((-5.0, 5.0))),
        ((Some(2.0), Some(5.0)), Some((-5.0, 5.0))),
        ((Some(-7.0), Some(8.0)), Some((-10.0, 10.0))),
        ((None, None), None),
    ] {
        for mapped in [false, true] {
            let (mut parts, mut hierarchy) = one(level::SCALE.id, "\"depth\": 0.25", exposed);
            let item = hierarchy.item_range(parts.controller.graph(), &root(), "Gain").unwrap();
            if mapped {
                let control = MidiControl {
                    channel: 0,
                    controller: 20,
                };
                parts.controller.map_midi(control, item.module, item.index).unwrap();
                parts.controller.commit().unwrap();
            }
            let change = set(&mut parts, &mut hierarchy, &root(), "Gain", ends);
            let control = control.map(|(min, max)| ParamRange::new(min, max));
            assert_eq!(change.control, control, "{ends:?}");
            let node = parts.controller.graph().node(item.module).unwrap();
            assert_eq!(
                node.range(item.index),
                Some(control.unwrap_or(ParamRange::new(-1.0, 1.0)))
            );
            let (low, high) = change.item.span();
            assert_eq!(
                value(&parts, &hierarchy, &root(), "Gain"),
                0.25f32.clamp(low, high),
                "{ends:?}"
            );
            settled(&mut hierarchy, &mut parts.controller);
            if mapped {
                parts.midi.send(MidiEvent::control_change(0, 0, 20, 127));
                play(&mut parts);
                let top = if change.item.range.is_some() { high } else { 1.0 };
                assert_eq!(value(&parts, &hierarchy, &root(), "Gain"), top, "{ends:?}");
            }
        }
    }
}

/// The two parameters of a range widget get the same control range, which
/// holds the other one's value and its own narrower range too.
#[test]
fn both_parameters_of_a_range_widget_get_one_control_range() {
    let exposed = r#"
        Exposed(name: "Low", module: 1, param: "low"),
        Exposed(name: "High", module: 1, param: "high"),
    "#;
    let (mut parts, mut hierarchy) = one(level::CLAMP.id, "", exposed);
    let item = hierarchy.item_range(parts.controller.graph(), &root(), "High").unwrap();
    let change = set(&mut parts, &mut hierarchy, &root(), "High", (Some(2.0), Some(4.0)));
    // From 0 to 5 is smaller, and would move the Low of -1.
    assert_eq!(change.control, Some(ParamRange::new(-5.0, 5.0)));
    let node = |parts: &EngineParts| {
        let node = parts.controller.graph().node(item.module).unwrap();
        let partner = node.descriptor.range_partner(item.index).unwrap();
        (node.range(item.index), node.range(partner), node.params[partner])
    };
    let five = Some(ParamRange::new(-5.0, 5.0));
    assert_eq!(node(&parts), (five, five, -1.0));
    let change = set(&mut parts, &mut hierarchy, &root(), "Low", (Some(-8.0), Some(-6.0)));
    assert_eq!(
        change.control,
        Some(ParamRange::new(-10.0, 10.0)),
        "High's 2 to 4 stays inside"
    );
    settled(&mut hierarchy, &mut parts.controller);
}

/// A named choice, on and off, a display, the Member control of a select, an
/// unknown module, an empty slot, and a name that is not there have no range.
/// The Member control exposed again further out has one.
#[test]
fn some_items_have_no_range() {
    let exposed = r#"
        Exposed(name: "Choice", module: 1, param: "colour"),
        Exposed(name: "Level", module: 2, display: "level"),
        Exposed(name: "Unknown", module: 3, param: "cutoff"),
        Exposed(name: "Switch", module: 4, param: "on"),
    "#;
    let text = format!(
        r#"Patch(version: 1, metadata: Metadata(name: "None"), modules: [
            PatchModule(id: 1, kind: "core.osc.noise@1"),
            PatchModule(id: 2, kind: "core.mod.envelope@1"),
            PatchModule(id: 3, kind: "com.example.lost@1", params: {{"cutoff": 1.0}}),
            PatchModule(id: 4, kind: "core.control.button@1"),
        ], exposed: [{exposed}])"#
    );
    let (parts, mut hierarchy) = parts(&Patch::from_ron(&text).unwrap());
    let names: Vec<&str> = hierarchy
        .surface_items(&root())
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, ["Choice", "Level", "Unknown", "Switch"], "all are exposed");
    for name in ["Choice", "Level", "Unknown", "Switch", "Gone"] {
        let graph = parts.controller.graph();
        let why = hierarchy.set_exposed_range(graph, &root(), name, Some(0.1), Some(0.9));
        assert_eq!(why, Err(RangeRefusal::NoRange), "{name}");
    }
    let empty = comb_in_the_slot("None").replace("part: Some(3)", "part: None");
    let (controller, hierarchy) = load_text(&empty);
    assert_eq!(hierarchy.item_range(controller.graph(), &voice(), "cutoff"), None);

    let (mut controller, mut hierarchy) = load(&nested_example());
    hierarchy
        .set_mode(controller.graph(), ModuleId(2), Mode::Select, &|kind: &str| {
            kind.to_string()
        })
        .unwrap();
    settled(&mut hierarchy, &mut controller);
    assert_eq!(
        hierarchy.item_range(controller.graph(), &ModulePath::top(2), MEMBER_PARAM),
        None
    );
    let member = ItemRef::param(MEMBER_PARAM);
    let name = hierarchy.expose(controller.graph(), &root(), 2, &member).unwrap();
    assert!(hierarchy.item_range(controller.graph(), &root(), &name).is_some());
}

/// The range of the item called `name` on the surface of `level`.
fn range_of(hierarchy: &Hierarchy, level: &ModulePath, name: &str) -> Option<(f32, f32)> {
    let items = hierarchy.surface_items(level);
    items.iter().find(|e| e.name == name).expect("an item").range
}

/// What was cleared, in words.
fn cleared(change: &RangeChange) -> Vec<String> {
    change.cleared.iter().map(ToString::to_string).collect()
}

/// A range that leaves nothing of one further out clears that one, on every
/// surface out, and no other. Undo brings both back, and Undo, Redo, and a
/// save keep what they say. No sync clears anything.
#[test]
fn a_range_that_leaves_nothing_of_an_outer_one_clears_it() {
    let (voice, filter) = (ModulePath::top(2), ModulePath::top(2).child(5));
    let (mut parts, mut hierarchy) = nested();
    set(
        &mut parts,
        &mut hierarchy,
        &root(),
        "Tone",
        (Some(1000.0), Some(3000.0)),
    );
    let change = set(
        &mut parts,
        &mut hierarchy,
        &voice,
        "cutoff",
        (Some(500.0), Some(4000.0)),
    );
    assert!(change.cleared.is_empty(), "they meet");
    let before = settled(&mut hierarchy, &mut parts.controller);
    let first = hierarchy.clone();
    // It meets the Voice's, and not the front panel's.
    let change = set(
        &mut parts,
        &mut hierarchy,
        &filter,
        "cutoff",
        (Some(200.0), Some(800.0)),
    );
    assert_eq!(
        cleared(&change),
        ["The front panel's range of Tone did not meet it, so it is cleared."]
    );
    assert_eq!(range_of(&hierarchy, &root(), "Tone"), None);
    assert_eq!(range_of(&hierarchy, &voice, "cutoff"), Some((500.0, 4000.0)));
    assert_eq!(value(&parts, &hierarchy, &filter, "cutoff"), 800.0);
    assert_eq!(
        limit(&parts.controller, &hierarchy, FRONT_PANEL, 0),
        Some((500.0, 800.0))
    );
    let after = settled(&mut hierarchy, &mut parts.controller);
    let second = hierarchy.clone();
    hierarchy.restore(&first);
    let item = hierarchy
        .item_range(parts.controller.graph(), &filter, "cutoff")
        .unwrap();
    parts.controller.set_param(item.module, item.index, 1000.0).unwrap();
    assert_eq!(text(&settled(&mut hierarchy, &mut parts.controller)), text(&before));
    hierarchy.restore(&second);
    parts.controller.set_param(item.module, item.index, 800.0).unwrap();
    assert_eq!(text(&settled(&mut hierarchy, &mut parts.controller)), text(&after));
    // The Voice's goes now, and the front panel's was gone.
    let change = set(&mut parts, &mut hierarchy, &filter, "cutoff", (Some(50.0), Some(500.0)));
    let voice_name = hierarchy.definition_at(&voice).unwrap().metadata.name.clone();
    assert_eq!(
        cleared(&change),
        [format!(
            "{voice_name}'s range of cutoff did not meet it, so it is cleared."
        )]
    );
    assert_eq!(range_of(&hierarchy, &voice, "cutoff"), None);
    assert!(hierarchy.take_panel_notes().is_empty());
}

/// A new range leaves an outer one that had nothing in common with it
/// before: a part in a slot made it wait, and the first part is to find it.
#[test]
fn a_new_range_leaves_one_that_waits() {
    let text = comb_in_the_slot("Some((3000.0, 9000.0))");
    let (mut parts, mut hierarchy) = parts(&Patch::from_ron(&text).unwrap());
    settled(&mut hierarchy, &mut parts.controller);
    let slot = hierarchy.id_at(&voice(), 9).unwrap();
    let part = hierarchy.part_of_slot(slot).expect("the Comb");
    let comb = hierarchy.path_of(part);
    for high in [1500.0, 5000.0] {
        let change = set(&mut parts, &mut hierarchy, &comb, "cutoff", (Some(200.0), Some(high)));
        assert!(change.cleared.is_empty(), "{high}");
        assert_eq!(range_of(&hierarchy, &voice(), "cutoff"), Some((3000.0, 9000.0)));
    }
    // They met, so the next one clears it.
    let change = set(&mut parts, &mut hierarchy, &comb, "cutoff", (Some(200.0), Some(1500.0)));
    assert_eq!(
        cleared(&change),
        ["Voice's range of cutoff did not meet it, so it is cleared."]
    );
}

/// A file can hold ranges that never met. An edit elsewhere leaves them, and
/// so does a rename on either surface.
#[test]
fn ranges_that_never_met_stay() {
    let (parts_, hierarchy) = nested();
    let mut file = written(&hierarchy, &parts_.controller, &Metadata::default());
    file.exposed[0].range = Some((5000.0, 9000.0));
    file.subpatches.get_mut("filter").unwrap().exposed[0].range = Some((200.0, 800.0));
    let (mut parts, mut hierarchy) = parts(&file);
    let voice = ModulePath::top(2);
    hierarchy.sync(&mut parts.controller).unwrap();
    for (level, from, to) in [(root(), "Tone", "Shade"), (voice.clone(), "cutoff", "Bite")] {
        hierarchy.rename_item(&level, from, to);
        hierarchy.sync(&mut parts.controller).unwrap();
    }
    // Both renames took effect: the Voice's item is Bite, and Shade now
    // stands for it.
    let names: Vec<_> = (hierarchy.surface_items(&voice).iter())
        .map(|item| item.name.clone())
        .collect();
    assert_eq!(names, ["Bite"]);
    let items = hierarchy.surface_items(&root());
    let shade = items.iter().find(|item| item.name == "Shade").expect("Shade");
    assert_eq!(shade.item, ItemRef::param("Bite"));
    assert_eq!(range_of(&hierarchy, &root(), "Shade"), Some((5000.0, 9000.0)));
}

/// Undo, by [`Hierarchy::restore`], brings back ranges that never met, and
/// the sync after it keeps them. Redo, a save, and an open keep what they
/// say.
#[test]
fn undo_brings_back_ranges_that_never_met() {
    let (parts_, hierarchy) = nested();
    let mut file = written(&hierarchy, &parts_.controller, &Metadata::default());
    file.exposed[0].range = Some((5000.0, 9000.0));
    file.subpatches.get_mut("filter").unwrap().exposed[0].range = Some((200.0, 800.0));
    let (mut parts, mut hierarchy) = parts(&file);
    let filter = ModulePath::top(2).child(5);
    settled(&mut hierarchy, &mut parts.controller);
    let first = hierarchy.clone();
    // They meet now.
    set(
        &mut parts,
        &mut hierarchy,
        &filter,
        "cutoff",
        (Some(200.0), Some(8000.0)),
    );
    let second = hierarchy.clone();
    assert_eq!(range_of(&hierarchy, &root(), "Tone"), Some((5000.0, 9000.0)));
    let item = hierarchy
        .item_range(parts.controller.graph(), &filter, "cutoff")
        .unwrap();
    let after = value(&parts, &hierarchy, &filter, "cutoff");
    for (snapshot, inner, plays) in [(&first, (200.0, 800.0), 800.0), (&second, (200.0, 8000.0), after)] {
        hierarchy.restore(snapshot);
        parts.controller.set_param(item.module, item.index, plays).unwrap();
        hierarchy.sync(&mut parts.controller).unwrap();
        assert_eq!(range_of(&hierarchy, &root(), "Tone"), Some((5000.0, 9000.0)));
        assert_eq!(range_of(&hierarchy, &filter, "cutoff"), Some(inner));
        let written = settled(&mut hierarchy, &mut parts.controller);
        let (mut again, mut opened) = load(&written);
        assert_eq!(text(&settled(&mut opened, &mut again)), text(&written), "{inner:?}");
    }
}

/// Removing members of a select leaves an outer range that has nothing left,
/// also through a save and an open.
#[test]
fn a_removed_member_clears_no_range() {
    let text = r#"Patch(version: 1, metadata: Metadata(name: "Front"), subpatches: {
        "one 1": SubPatch(metadata: Metadata(name: "One")),
        "one 2": SubPatch(metadata: Metadata(name: "One")),
        "one 3": SubPatch(metadata: Metadata(name: "One")),
        "one 4": SubPatch(metadata: Metadata(name: "One")),
        "pick": SubPatch(metadata: Metadata(name: "Pick"), mode: Select, members: [1, 2, 3, 4], modules: [
            PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("one 1")),
            PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("one 2")),
            PatchModule(id: 3, kind: "core.struct.subpatch@1", subpatch: Some("one 3")),
            PatchModule(id: 4, kind: "core.struct.subpatch@1", subpatch: Some("one 4")),
        ]),
    }, modules: [PatchModule(id: 7, kind: "core.struct.subpatch@1", subpatch: Some("pick"))],
    exposed: [Exposed(name: "Choice", module: 7, param: "member", range: Some((3.0, 4.0)))])"#;
    let (mut parts, mut hierarchy) = parts(&Patch::from_ron(text).unwrap());
    settled(&mut hierarchy, &mut parts.controller);
    for member in [3, 4] {
        let id = hierarchy.id_at(&ModulePath::top(7), member).unwrap();
        let removed = hierarchy.remove(parts.controller.graph(), id);
        hierarchy.sync_without(&mut parts.controller, &removed.modules).unwrap();
    }
    assert_eq!(range_of(&hierarchy, &root(), "Choice"), Some((3.0, 4.0)));
    assert!(hierarchy.take_panel_notes().is_empty());
    let (_, opened) = load(&settled(&mut hierarchy, &mut parts.controller));
    assert_eq!(range_of(&opened, &root(), "Choice"), Some((3.0, 4.0)));
}

/// Checks that a save and an open keep the Tone's range, the value that
/// plays, and what MIDI sweeps.
fn opens_the_same(parts: &mut EngineParts, hierarchy: &mut Hierarchy) {
    let now = |controller: &Controller, hierarchy: &Hierarchy| {
        let item = hierarchy.item_range(controller.graph(), &root(), "Tone").unwrap();
        let value = controller.graph().node(item.module).unwrap().params[item.index];
        (item.range, value, limit(controller, hierarchy, FRONT_PANEL, 0))
    };
    let saved = settled(hierarchy, &mut parts.controller);
    let (controller, opened) = load(&saved);
    assert_eq!(now(&controller, &opened), now(&parts.controller, hierarchy));
}

/// A part that is swapped into a slot clears no range around it, and neither
/// does an empty slot. While they do not meet, the part's range counts. The
/// outer one counts again when the first part is back.
#[test]
fn a_swapped_part_clears_no_range() {
    let layout = |_: u32| Layout::default();
    let text = SLOT_FILE.replace(
        r#"Exposed(name: "cutoff", module: 3, param: "cutoff")"#,
        r#"Exposed(name: "cutoff", module: 3, param: "cutoff", range: Some((200.0, 8000.0)))"#,
    );
    let mut file = Patch::from_ron(&text).unwrap();
    file.exposed = vec![Exposed {
        hover: None,
        name: "Tone".into(),
        module: 2,
        item: ItemRef::param("cutoff"),
        range: Some((10_000.0, 20_000.0)),
        grid: None,
    }];
    let (mut parts, mut hierarchy) = parts(&file);
    settled(&mut hierarchy, &mut parts.controller);
    let front = |parts: &EngineParts, hierarchy: &Hierarchy| limit(&parts.controller, hierarchy, FRONT_PANEL, 0);
    let slot = hierarchy.id_at(&voice(), 9).unwrap();
    let first = front(&parts, &hierarchy);
    assert_eq!(first, Some((10_000.0, 20_000.0)));
    hierarchy
        .swap_to_held_subpatch(&mut parts.controller, &layout, slot, "comb")
        .unwrap();
    settled(&mut hierarchy, &mut parts.controller);
    assert_eq!(front(&parts, &hierarchy), Some((200.0, 8000.0)));
    opens_the_same(&mut parts, &mut hierarchy);
    hierarchy.swap_to_empty(&mut parts.controller, &layout, slot).unwrap();
    settled(&mut hierarchy, &mut parts.controller);
    hierarchy
        .swap_to_module(&mut parts.controller, &layout, slot, &filter::LADDER.kind())
        .unwrap();
    settled(&mut hierarchy, &mut parts.controller);
    assert_eq!(front(&parts, &hierarchy), first);
    assert_eq!(range_of(&hierarchy, &root(), "Tone"), Some((10_000.0, 20_000.0)));
    assert!(hierarchy.take_panel_notes().is_empty());
    opens_the_same(&mut parts, &mut hierarchy);
}

/// The value that a swap carries to a sub-patch is moved inside the range
/// this one gives it, so the patch plays the same after a save and an open.
#[test]
fn a_swap_carries_a_value_into_the_parts_range() {
    let text = SLOT_FILE.replace(
        r#"Exposed(name: "cutoff", module: 3, param: "cutoff")"#,
        r#"Exposed(name: "cutoff", module: 3, param: "cutoff", range: Some((200.0, 800.0)))"#,
    );
    let layout = |_: u32| Layout::default();
    let (mut parts, mut hierarchy) = parts(&Patch::from_ron(&text).unwrap());
    let slot = hierarchy.id_at(&voice(), 9).unwrap();
    assert_eq!(value(&parts, &hierarchy, &voice(), "cutoff"), 1200.0);
    hierarchy
        .swap_to_held_subpatch(&mut parts.controller, &layout, slot, "comb")
        .unwrap();
    let saved = settled(&mut hierarchy, &mut parts.controller);
    assert_eq!(value(&parts, &hierarchy, &voice(), "cutoff"), 800.0);
    let (controller, again) = load(&saved);
    let item = again.item_range(controller.graph(), &voice(), "cutoff").unwrap();
    assert_eq!(controller.graph().node(item.module).unwrap().params[item.index], 800.0);
}

/// [`SLOT_FILE`] with a Comb that holds its filter one level further in:
/// the Comb's item spans `outer`, and the level inside it spans `inner`.
fn two_level_comb(outer: (f32, f32), inner: (f32, f32)) -> String {
    let comb = r#"PatchModule(id: 3, kind: "core.filter.gentle@1", params: {"cutoff": 500.0}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),
                PatchCable(from: (2, "out"), to: (3, "in")),
                PatchCable(from: (3, "low_pass"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 3, param: "cutoff")],"#;
    let nested = format!(
        r#"PatchModule(id: 3, kind: "core.struct.subpatch@1", subpatch: Some("inner")),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "in")),
                PatchCable(from: (2, "out"), to: (3, "in")),
                PatchCable(from: (3, "out"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 3, param: "cutoff", range: Some(({:?}, {:?})))],"#,
        outer.0, outer.1
    );
    let inner_patch = format!(
        r#"subpatches: {{
        "inner": SubPatch(
            metadata: Metadata(name: "Inner"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("in")),
                PatchModule(id: 3, kind: "core.filter.gentle@1", params: {{"cutoff": 500.0}}),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (3, "in")),
                PatchCable(from: (3, "low_pass"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "cutoff", module: 3, param: "cutoff", range: Some(({:?}, {:?})))],
        ),"#,
        inner.0, inner.1
    );
    assert!(SLOT_FILE.contains(comb), "the Comb as the slot file has it");
    SLOT_FILE
        .replacen(comb, &nested, 1)
        .replacen("subpatches: {", &inner_patch, 1)
}

/// A swap carries a value through each level of the new part's ranges,
/// outer first, as a save and an open do. Ranges that never met, 1000 to
/// 3000 Hz outside and 200 to 800 Hz inside, take 400 Hz to 1000 Hz and
/// then to 800 Hz, so the patch plays the same after a save and an open.
#[test]
fn a_swap_clamps_a_carried_value_at_each_level_outer_first() {
    let text = two_level_comb((1000.0, 3000.0), (200.0, 800.0));
    let layout = |_: u32| Layout::default();
    let (mut parts, mut hierarchy) = parts(&Patch::from_ron(&text).unwrap());
    let item = hierarchy
        .item_range(parts.controller.graph(), &voice(), "cutoff")
        .unwrap();
    parts.controller.set_param(item.module, item.index, 400.0).unwrap();
    assert_eq!(value(&parts, &hierarchy, &voice(), "cutoff"), 400.0);
    let slot = hierarchy.id_at(&voice(), 9).unwrap();
    hierarchy
        .swap_to_held_subpatch(&mut parts.controller, &layout, slot, "comb")
        .unwrap();
    let saved = settled(&mut hierarchy, &mut parts.controller);
    assert_eq!(value(&parts, &hierarchy, &voice(), "cutoff"), 800.0, "as played");
    let (controller, again) = load(&saved);
    let item = again.item_range(controller.graph(), &voice(), "cutoff").unwrap();
    let opened = controller.graph().node(item.module).unwrap().params[item.index];
    assert_eq!(opened, 800.0, "as opened");
}

/// A voice whose surface shows a Depth and Offset's depth, and the Clamp's two ends.
fn gain_patch(amount: &str, ranges: &str, params: &str) -> String {
    let text = r#"Patch(version: 1, metadata: Metadata(name: "Gain"), subpatches: {
        "voice": SubPatch(metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.level.depth-offset@1", RANGES),
                PatchModule(id: 2, kind: "core.level.clamp@1"),
            ],
            exposed: [
                Exposed(name: "Amount", module: 1, param: "depth", range: AMOUNT),
                Exposed(name: "Floor", module: 2, param: "low"),
            ]),
    }, modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"), params: {PARAMS})])"#;
    text.replace("AMOUNT", amount)
        .replace("RANGES", ranges)
        .replace("PARAMS", params)
}

/// The control range of the item `name` of the voice, and what MIDI sweeps.
fn control_and_sweep(controller: &Controller, hierarchy: &Hierarchy, name: &str) -> (ParamRange, (f32, f32)) {
    let item = hierarchy
        .item_range(controller.graph(), &ModulePath::top(1), name)
        .unwrap();
    let node = controller.graph().node(item.module).unwrap();
    let spec = node.midi_spec(item.index).unwrap();
    (node.range(item.index).unwrap(), (spec.min, spec.max))
}

/// A range that a wide control range holds has one after a save and an open
/// too, so the knob and a MIDI control reach both ends, whatever the value
/// is.
#[test]
fn a_saved_range_opens_with_a_control_range_that_holds_it() {
    let voice = ModulePath::top(1);
    for (name, value, ends, control) in [
        ("Amount", 0.25, (0.0, 4.0), (-5.0, 5.0)),
        ("Amount", 1.0, (0.0, 4.0), (-5.0, 5.0)),
        ("Amount", 0.25, (0.0, 0.5), (-1.0, 1.0)),
    ] {
        let case = format!("{name} at {value}, {ends:?}");
        let text = gain_patch("None", "", &format!("{name:?}: {value:?}"));
        let (mut parts, mut hierarchy) = parts(&Patch::from_ron(&text).unwrap());
        settled(&mut hierarchy, &mut parts.controller);
        set(&mut parts, &mut hierarchy, &voice, name, (Some(ends.0), Some(ends.1)));
        let saved = settled(&mut hierarchy, &mut parts.controller);
        let expected = (ParamRange::new(control.0, control.1), ends);
        assert_eq!(
            control_and_sweep(&parts.controller, &hierarchy, name),
            expected,
            "{case}"
        );
        let (mut controller, again) = load(&saved);
        assert_eq!(control_and_sweep(&controller, &again, name), expected, "{case}");
        let item = again.item_range(controller.graph(), &voice, name).unwrap();
        assert_eq!(controller.graph().node(item.module).unwrap().params[item.index], value);
        for end in [ends.0, ends.1] {
            controller.set_param(item.module, item.index, end).unwrap();
            let node = controller.graph().node(item.module).unwrap();
            assert_eq!(node.params[item.index], end, "{case}");
        }
    }
}

/// A file written by hand, at the top level and inside: a range with no saved
/// control range gets one that holds the value and the range, or the full one
/// where none on the list does. A saved one that holds the value stays.
#[test]
fn a_range_written_by_hand_opens_with_a_control_range_that_holds_it() {
    for (amount, ranges, params, control, sweep) in [
        ("Some((0.0, 4.0))", "", "\"Amount\": 0.25", (-5.0, 5.0), (0.0, 4.0)),
        ("Some((0.0, 4.0))", "", "", (-5.0, 5.0), (0.0, 4.0)),
        ("Some((0.0, 0.05))", "", "\"Amount\": 0.01", (-1.0, 1.0), (0.0, 0.05)),
        (
            "Some((-50.0, 0.0))",
            "",
            "\"Amount\": -0.5",
            (-10.0, 10.0),
            (-10.0, 0.0),
        ),
        ("Some((20.0, 50.0))", "", "", (-1.0, 1.0), (-1.0, 1.0)),
        // Dropped with the value the instance gives, and kept without one.
        (
            "Some((0.0, 4.0))",
            "ranges: {\"depth\": (-0.1, 0.1)}",
            "\"Amount\": 0.05",
            (-5.0, 5.0),
            (0.0, 4.0),
        ),
        (
            "Some((0.0, 4.0))",
            "params: {\"depth\": 0.05}, ranges: {\"depth\": (-0.1, 0.1)}",
            "",
            (-0.1, 0.1),
            (0.0, 0.1),
        ),
    ] {
        let case = format!("{amount} {ranges} {params}");
        let (controller, hierarchy) = load_text(&gain_patch(amount, ranges, params));
        let expected = (ParamRange::new(control.0, control.1), sweep);
        assert_eq!(control_and_sweep(&controller, &hierarchy, "Amount"), expected, "{case}");
    }
    let front = r#"Patch(version: 1, metadata: Metadata(name: "Gain"),
        modules: [PatchModule(id: 1, kind: "core.level.depth-offset@1", params: {"depth": 0.25})],
        exposed: [Exposed(name: "Amount", module: 1, param: "depth", range: Some((0.0, 4.0)))])"#;
    let (controller, _) = load_text(front);
    let node = controller.graph().node(ModuleId(1)).unwrap();
    let gain = param!(level::SCALE, "depth").index();
    assert_eq!(node.range(gain), Some(ParamRange::new(-5.0, 5.0)));
    assert_eq!(node.params[gain], 0.25);
}

/// With one parameter of a range widget exposed, the file saves the control
/// range they share for the other one only. Both open with it, and nothing is
/// reported.
#[test]
fn a_range_widget_opens_with_the_control_range_of_the_one_that_is_not_exposed() {
    let voice = ModulePath::top(1);
    let (mut parts, mut hierarchy) = parts(&Patch::from_ron(&gain_patch("None", "", "\"Floor\": -1.0")).unwrap());
    settled(&mut hierarchy, &mut parts.controller);
    set(&mut parts, &mut hierarchy, &voice, "Floor", (Some(-4.0), Some(0.0)));
    let saved = settled(&mut hierarchy, &mut parts.controller);
    let shared = ParamRange::new(-5.0, 5.0);
    let flat = saved.flatten(parts.controller.registry(), &mut FlatIds::new()).unwrap();
    assert!(flat.warnings.is_empty(), "{:?}", flat.warnings);
    let (controller, again) = load(&saved);
    let (control, sweep) = control_and_sweep(&controller, &again, "Floor");
    assert_eq!((control, sweep), (shared, (-4.0, 0.0)));
    let item = again.item_range(controller.graph(), &voice, "Floor").unwrap();
    let node = controller.graph().node(item.module).unwrap();
    let partner = node.descriptor.range_partner(item.index).unwrap();
    assert_eq!(node.range(partner), Some(shared));
    assert_eq!(node.params[item.index], -1.0);
}

/// What a file saves for the two parameters of a range widget, with one of
/// them exposed and given a value. The control range of the other one is kept
/// for both when it holds both values, whatever the definition has for the
/// exposed one. One that does not, and one that is not on the list, is
/// reported, and the smallest that holds both values loads.
#[test]
fn a_range_widget_opens_with_a_warning_for_a_range_it_cannot_keep() {
    for (ranges, floor, control, reported) in [
        // The exposed one's own is dropped, with the other's and without.
        ("\"low\": (-5.0, 5.0), \"high\": (-5.0, 5.0)", -1.0, (-5.0, 5.0), false),
        (
            "\"low\": (-10.0, 10.0), \"high\": (-5.0, 5.0)",
            -1.0,
            (-5.0, 5.0),
            false,
        ),
        ("\"low\": (-5.0, 5.0)", -1.0, (-1.0, 1.0), false),
        ("\"high\": (-5.0, 5.0)", -1.0, (-5.0, 5.0), false),
        // Not both values, and not on the list.
        ("\"high\": (-5.0, 5.0)", -8.0, (-10.0, 10.0), true),
        ("\"low\": (-5.0, 5.0), \"high\": (-5.0, 5.0)", -8.0, (-10.0, 10.0), true),
        ("\"high\": (-3.0, 3.0)", -1.0, (-1.0, 1.0), true),
    ] {
        let case = format!("{ranges} at {floor}");
        let text = gain_patch("None", "", &format!("\"Floor\": {floor:?}")).replace(
            "\"core.level.clamp@1\"",
            &format!("\"core.level.clamp@1\", ranges: {{{ranges}}}"),
        );
        let patch = Patch::from_ron(&text).unwrap();
        let flat = patch
            .flatten(&kudelma_modules::registry(), &mut FlatIds::new())
            .unwrap();
        let notes: Vec<String> = flat.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(notes.len(), usize::from(reported), "{case}: {notes:?}");
        assert!(notes.iter().all(|note| note.contains("share a range")), "{notes:?}");
        let (controller, hierarchy) = load(&patch);
        let (range, _) = control_and_sweep(&controller, &hierarchy, "Floor");
        assert_eq!(range, ParamRange::new(control.0, control.1), "{case}");
        let item = hierarchy
            .item_range(controller.graph(), &ModulePath::top(1), "Floor")
            .unwrap();
        let node = controller.graph().node(item.module).unwrap();
        assert_eq!(
            node.range(node.descriptor.range_partner(item.index).unwrap()),
            Some(range),
            "{case}"
        );
        assert_eq!(node.params[item.index], floor, "{case}");
    }
}

/// A pair whose control range the player changes after the file was opened
/// keeps it, though the definition still has the exposed parameter's old one.
#[test]
fn a_range_widget_opens_with_the_control_range_that_was_chosen_last() {
    let ranges = "\"core.level.clamp@1\", ranges: {\"low\": (-5.0, 5.0), \"high\": (-5.0, 5.0)}";
    let text = gain_patch("None", "", "\"Floor\": -1.0").replace("\"core.level.clamp@1\"", ranges);
    let (mut parts, mut hierarchy) = parts(&Patch::from_ron(&text).unwrap());
    settled(&mut hierarchy, &mut parts.controller);
    let voice = ModulePath::top(1);
    let item = hierarchy.item_range(parts.controller.graph(), &voice, "Floor").unwrap();
    let node = parts.controller.graph().node(item.module).unwrap();
    let partner = node.descriptor.range_partner(item.index).unwrap();
    for chosen in [ParamRange::new(-10.0, 10.0), ParamRange::new(-1.0, 1.0)] {
        // The Range list of the one that is not exposed.
        parts.controller.set_range(item.module, partner, chosen).unwrap();
        let saved = settled(&mut hierarchy, &mut parts.controller);
        let flat = saved.flatten(parts.controller.registry(), &mut FlatIds::new()).unwrap();
        assert!(flat.warnings.is_empty(), "{:?}", flat.warnings);
        let (controller, again) = load(&saved);
        let item = again.item_range(controller.graph(), &voice, "Floor").unwrap();
        let node = controller.graph().node(item.module).unwrap();
        assert_eq!(node.range(item.index), Some(chosen));
        assert_eq!(node.range(partner), Some(chosen));
    }
}

/// A stack of three around a Depth and Offset's depth, or the Clamp's low end, and an
/// outer stack of two around that where `nested`, with the front panel's
/// range.
fn stack_patch(nested: bool, range: &str) -> String {
    let inside = r#""voice": SubPatch(metadata: Metadata(name: "Voice"), mode: Stack, copies: 3,
        modules: [PatchModule(id: 1, kind: "core.level.depth-offset@1")],
        exposed: [Exposed(name: "Amount", module: 1, param: "depth")]),"#;
    let outer = r#""choir": SubPatch(metadata: Metadata(name: "Choir"), mode: Stack, copies: 2,
        modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice"))],
        exposed: [Exposed(name: "Amount", module: 1, param: "Amount")]),"#;
    let (outer, key) = if nested { (outer, "choir") } else { ("", "voice") };
    format!(
        r#"Patch(version: 1, metadata: Metadata(name: "Stack"), subpatches: {{ {inside} {outer} }},
        modules: [PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("{key}"), params: {{"Amount": 0.25}})],
        exposed: [Exposed(name: "Amount", module: 1, param: "Amount", range: {range})])"#
    )
}

/// The control range and the value of the front panel's Amount in every copy.
fn in_every_copy(controller: &Controller, hierarchy: &Hierarchy) -> Vec<(ParamRange, f32)> {
    let item = hierarchy
        .item_range(controller.graph(), &ModulePath::root(), "Amount")
        .unwrap();
    let copies = hierarchy.copies_of(item.module).iter().map(|(copy, _)| *copy);
    std::iter::once(item.module)
        .chain(copies)
        .map(|id| {
            let node = controller.graph().node(id).unwrap();
            (node.range(item.index).unwrap(), node.params[item.index])
        })
        .collect()
}

/// Sets the front panel's Amount in every copy, as its knob does.
fn turn(controller: &mut Controller, hierarchy: &Hierarchy, value: f32) {
    let item = hierarchy
        .item_range(controller.graph(), &ModulePath::root(), "Amount")
        .unwrap();
    let copies = hierarchy.copies_of(item.module).iter().map(|(copy, _)| *copy);
    for id in std::iter::once(item.module).chain(copies) {
        controller.set_param(id, item.index, value).unwrap();
    }
}

/// A range outside a stack reaches every copy of it, so the knob moves all of
/// them from one end to the other, before and after a save and an open.
#[test]
fn an_outer_range_reaches_every_stack_copy() {
    for (nested, count) in [(false, 3), (true, 6)] {
        let patch = Patch::from_ron(&stack_patch(nested, "Some((0.0, 4.0))")).unwrap();
        let (mut parts, mut hierarchy) = parts(&patch);
        let wide = ParamRange::new(-5.0, 5.0);
        let all = |value: f32| vec![(wide, value); count];
        assert_eq!(in_every_copy(&parts.controller, &hierarchy), all(0.25), "{nested}");
        let saved = settled(&mut hierarchy, &mut parts.controller);
        assert_eq!(in_every_copy(&parts.controller, &hierarchy), all(0.25), "{nested}");
        let (mut controller, again) = load(&saved);
        for end in [4.0, 0.0] {
            turn(&mut parts.controller, &hierarchy, end);
            assert_eq!(in_every_copy(&parts.controller, &hierarchy), all(end), "{nested}");
            turn(&mut controller, &again, end);
            assert_eq!(in_every_copy(&controller, &again), all(end), "{nested}");
        }
    }
}

/// The control range selected in copy 0 is every copy's after a sync, also of
/// the copies a larger stack gets, and the file keeps none of it for the
/// exposed parameter.
#[test]
fn the_copies_have_the_control_range_of_copy_0() {
    for nested in [false, true] {
        let (mut parts, mut hierarchy) = parts(&Patch::from_ron(&stack_patch(nested, "None")).unwrap());
        settled(&mut hierarchy, &mut parts.controller);
        let item = hierarchy
            .item_range(parts.controller.graph(), &ModulePath::root(), "Amount")
            .unwrap();
        for wide in [ParamRange::new(-10.0, 10.0), ParamRange::new(-5.0, 5.0)] {
            parts.controller.set_range(item.module, item.index, wide).unwrap();
            settled(&mut hierarchy, &mut parts.controller);
            let copies = in_every_copy(&parts.controller, &hierarchy);
            assert!(copies.iter().all(|copy| *copy == (wide, 0.25)), "{copies:?}");
        }
        let tile = hierarchy.id_at(&ModulePath::root(), 1).unwrap();
        hierarchy.set_copies(tile, 4).unwrap();
        settled(&mut hierarchy, &mut parts.controller);
        let copies = in_every_copy(&parts.controller, &hierarchy);
        assert_eq!(copies.len(), if nested { 12 } else { 4 });
        let wide = ParamRange::new(-5.0, 5.0);
        assert!(copies.iter().all(|copy| *copy == (wide, 0.25)), "{copies:?}");
    }
}

/// A saved control range that is not kept is no reason to load one that does
/// not hold the narrower range. The warning names the one that loads. One that
/// is kept stays.
#[test]
fn a_saved_control_range_that_is_not_kept_opens_with_one_that_holds_the_range() {
    let gain = |ranges: &str| format!("params: {{\"depth\": 0.25}}, ranges: {{\"depth\": {ranges}}}");
    for (ranges, control, said) in [
        ("(-3.0, 3.0)", (-5.0, 5.0), Some("loads with -5 to 5")),
        ("(-0.1, 0.1)", (-5.0, 5.0), Some("loads with -5 to 5")),
        ("(-1.0, 1.0)", (-1.0, 1.0), None),
        ("(-10.0, 10.0)", (-10.0, 10.0), None),
    ] {
        let patch = Patch::from_ron(&gain_patch("Some((0.0, 4.0))", &gain(ranges), "")).unwrap();
        let flat = patch
            .flatten(&kudelma_modules::registry(), &mut FlatIds::new())
            .unwrap();
        let notes: Vec<String> = flat.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(notes.len(), usize::from(said.is_some()), "{ranges}: {notes:?}");
        assert!(said.is_none_or(|said| notes[0].ends_with(said)), "{notes:?}");
        let (controller, hierarchy) = load(&patch);
        let (range, _) = control_and_sweep(&controller, &hierarchy, "Amount");
        assert_eq!(range, ParamRange::new(control.0, control.1), "{ranges}");
    }
}

/// So it is on a range widget: one of the two that is the one that loads is
/// not kept, where the other one's is another.
#[test]
fn a_saved_pair_that_is_not_kept_opens_with_one_that_holds_the_range() {
    let ranges = "\"core.level.clamp@1\", ranges: {\"low\": (-1.0, 1.0), \"high\": (-5.0, 5.0)}";
    let text = gain_patch("None", "", "")
        .replace("\"core.level.clamp@1\"", ranges)
        .replace("param: \"low\")", "param: \"low\", range: Some((-4.0, 0.0)))");
    let patch = Patch::from_ron(&text).unwrap();
    let flat = patch
        .flatten(&kudelma_modules::registry(), &mut FlatIds::new())
        .unwrap();
    let notes: Vec<String> = flat.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].ends_with("they load with -5 to 5"), "{notes:?}");
    let (controller, hierarchy) = load(&patch);
    let (range, sweep) = control_and_sweep(&controller, &hierarchy, "Floor");
    assert_eq!((range, sweep), (ParamRange::new(-5.0, 5.0), (-4.0, 0.0)));
}
