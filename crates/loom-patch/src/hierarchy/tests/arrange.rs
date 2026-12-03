//! Arranging panels in the live patch: what holds a label or a frame, the
//! first change of a derived panel, and what Delete takes.

use super::panels::{DESIGNED, settled};
use super::*;
use crate::panel::arrange::{Arranging, Change, PanelPart, Way};
use crate::{DesignedPanel, Mode};

/// The level of the Voice.
fn voice() -> ModulePath {
    ModulePath::top(1)
}

/// The panel of the Voice, to be changed.
fn arranging(hierarchy: &Hierarchy, controller: &Controller) -> Arranging {
    hierarchy.arranging(controller.graph(), &voice()).expect("a level")
}

/// The keys of the frames on the Voice's panel.
fn frames(hierarchy: &Hierarchy) -> Vec<PanelPart> {
    let panel = hierarchy.panel_at(&voice()).expect("a designed panel");
    panel.frames.iter().map(|f| PanelPart::Frame(f.key)).collect()
}

/// Two frames with one title on the Voice's panel.
fn two_groups() -> (Controller, Hierarchy) {
    let text = DESIGNED.replace(
        "frames: [Frame(at: (0, 0), size: (8, 4), title: Some(\"Filter\"))]",
        "frames: [Frame(at: (0, 0), size: (8, 4), title: Some(\"Group\")), \
         Frame(at: (30, 0), size: (8, 4), title: Some(\"Group\"))]",
    );
    assert_ne!(text, DESIGNED);
    let (mut controller, mut hierarchy) = load_text(&text);
    settled(&mut hierarchy, &mut controller);
    (controller, hierarchy)
}

/// A frame keeps its key when another one goes past it, and through Undo and
/// Redo, also where both have one title.
#[test]
fn a_frame_keeps_its_key_through_a_new_order_undo_and_redo() {
    let (mut controller, mut hierarchy) = two_groups();
    let before = hierarchy.clone();
    let [left, right] = frames(&hierarchy).try_into().expect("two frames");
    let moved = arranging(&hierarchy, &controller)
        .change(std::slice::from_ref(&right), &Change::Drag((-30, 30)))
        .unwrap();
    assert!(hierarchy.set_panel(&voice(), Some(moved.panel().clone())));
    settled(&mut hierarchy, &mut controller);
    let place = |hierarchy: &Hierarchy, part: &PanelPart| {
        let panel = hierarchy.panel_at(&voice()).unwrap();
        panel.area_of(part, &[]).map(|area| (area.x, area.y))
    };
    assert_eq!(place(&hierarchy, &right), Some((0, 30)));
    assert_eq!(place(&hierarchy, &left), Some((0, 0)));
    let after = hierarchy.clone();
    // Undo, and then Redo, put a copy back.
    hierarchy = before;
    settled(&mut hierarchy, &mut controller);
    assert_eq!(place(&hierarchy, &right), Some((30, 0)));
    hierarchy = after;
    settled(&mut hierarchy, &mut controller);
    assert_eq!(place(&hierarchy, &right), Some((0, 30)));
}

/// A key that was given is never given again, also after Undo.
#[test]
fn undo_gives_no_key_a_second_time() {
    let (controller, hierarchy) = two_groups();
    let before = hierarchy.clone();
    let add = |hierarchy: &Hierarchy| {
        let arranged = arranging(hierarchy, &controller)
            .change(&[], &Change::AddFrame)
            .unwrap();
        arranged.added.expect("a frame")
    };
    let first = add(&hierarchy);
    let second = add(&before);
    assert_ne!(first, second);
    assert!(!frames(&before).contains(&first));
}

/// What is read from a file, inserted, or pasted has keys of its own, so what
/// held a frame before holds none of it.
#[test]
fn what_comes_in_gets_keys_of_its_own() {
    let (mut controller, mut hierarchy) = two_groups();
    let held = frames(&hierarchy);
    // The clipboard copies the definition as it is, keys and all.
    let copied = hierarchy.unflatten(controller.graph(), |_| Layout::default());
    let inserted = hierarchy
        .insert_definition(
            &mut controller,
            &ModulePath::root(),
            copied.subpatches["voice"].clone(),
            copied.subpatches.clone(),
            None,
            None,
            Vec::new(),
        )
        .unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let new = hierarchy.panel_of(inserted.instance).unwrap();
    assert_eq!(new.frames.len(), 2);
    assert!(!new.lacks_keys());
    let new: Vec<PanelPart> = new.frames.iter().map(|f| PanelPart::Frame(f.key)).collect();
    assert!(new.iter().all(|part| !held.contains(part)));
    assert_eq!(frames(&hierarchy), held, "the first one keeps its own");
}

/// A linked file is read anew when its patch is opened again. What held a
/// frame before then holds none, and Delete removes nothing.
#[test]
fn a_patch_opened_again_drops_what_held_its_frames() {
    let (_, before) = two_groups();
    let held = frames(&before);
    let (mut controller, mut hierarchy) = two_groups();
    let removed = hierarchy.remove_parts(controller.graph(), &voice(), &held);
    assert_eq!(removed, RemovedParts::default());
    settled(&mut hierarchy, &mut controller);
    assert_eq!(frames(&hierarchy).len(), 2);
    assert!(frames(&hierarchy).iter().all(|part| !held.contains(part)));
}

/// A change that moves nothing leaves the panel as it was: a derived one
/// derived, and a designed one unchanged.
#[test]
fn a_change_that_moves_nothing_changes_nothing() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    settled(&mut hierarchy, &mut controller);
    let cutoff = [PanelPart::Widget("Cutoff".to_string())];
    for derived in [false, true] {
        if derived {
            assert!(hierarchy.set_panel(&voice(), None));
            settled(&mut hierarchy, &mut controller);
        }
        let saved = hierarchy.panel_at(&voice()).cloned();
        assert_eq!(saved.is_none(), derived);
        let start = arranging(&hierarchy, &controller);
        let away = start.change(&cutoff, &Change::Drag((30, 20))).unwrap();
        assert!(hierarchy.set_panel(&voice(), start.to_save(&away)));
        settled(&mut hierarchy, &mut controller);
        let back = start.change(&cutoff, &Change::Drag((0, 0))).unwrap();
        assert_eq!(start.to_save(&back), saved);
        assert!(hierarchy.set_panel(&voice(), start.to_save(&back)));
        settled(&mut hierarchy, &mut controller);
        assert!(!hierarchy.set_panel(&voice(), start.to_save(&back)));
        // A grip drawn back to where it was is no change either.
        let stays = start.change(&cutoff, &Change::ResizePanel((0, 0))).unwrap();
        assert_eq!(start.to_save(&stays), saved);
    }
}

/// The first change of a derived panel makes it a designed one, and nothing
/// before that does. Reset derives it again.
#[test]
fn the_first_change_makes_a_panel_designed() {
    let text = DESIGNED
        .split("            panel: Some(Panel(\n                size: (20, 12)")
        .next()
        .unwrap();
    let rest = DESIGNED.split_once("        \"env\": SubPatch(").unwrap().1;
    let (mut controller, mut hierarchy) = load_text(&format!("{text}        ),\n        \"env\": SubPatch({rest}"));
    settled(&mut hierarchy, &mut controller);
    let start = arranging(&hierarchy, &controller);
    assert!(start.was_derived());
    assert_eq!(hierarchy.panel_at(&voice()), None, "to look at it changes nothing");
    let moved = start
        .change(&[PanelPart::Widget("Cutoff".to_string())], &Change::Step(Way::Down, 10))
        .unwrap();
    assert!(hierarchy.set_panel(&voice(), Some(moved.panel().clone())));
    let saved = settled(&mut hierarchy, &mut controller);
    assert_eq!(saved.subpatches["voice"].panel.as_ref(), Some(moved.panel()));
    assert!(!arranging(&hierarchy, &controller).was_derived());
    assert!(
        !hierarchy.set_panel(&voice(), Some(moved.panel().clone())),
        "the same again is no change"
    );
    assert!(hierarchy.set_panel(&voice(), None));
    let saved = settled(&mut hierarchy, &mut controller);
    assert_eq!(saved.subpatches["voice"].panel, None);
}

/// Delete takes a selection of every kind at once. A frame leaves its widgets
/// where they are.
#[test]
fn delete_takes_widgets_labels_and_frames() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    settled(&mut hierarchy, &mut controller);
    let panel = hierarchy.panel_at(&voice()).unwrap();
    let parts = [
        PanelPart::Widget("Attack".to_string()),
        PanelPart::Widget("gone".to_string()),
        PanelPart::Label(panel.labels[0].key),
        PanelPart::Frame(panel.frames[0].key),
    ];
    let removed = hierarchy.remove_parts(controller.graph(), &voice(), &parts);
    let counts = RemovedParts {
        controls: 1,
        labels: 1,
        frames: 1,
        moved: 0,
    };
    assert_eq!(removed, counts);
    let saved = settled(&mut hierarchy, &mut controller);
    let panel = saved.subpatches["voice"].panel.as_ref().unwrap();
    assert!(panel.labels.is_empty() && panel.frames.is_empty());
    assert!(panel.widget("Attack").is_none());
    assert_eq!(panel.widget("Cutoff").unwrap().at, (1, 1));
}

/// Delete on a derived panel takes the items and leaves it derived.
#[test]
fn delete_leaves_a_derived_panel_derived() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    assert!(hierarchy.set_panel(&voice(), None));
    settled(&mut hierarchy, &mut controller);
    let parts = [PanelPart::Widget("Attack".to_string())];
    let removed = hierarchy.remove_parts(controller.graph(), &voice(), &parts);
    assert_eq!(removed.controls, 1);
    assert_eq!(hierarchy.panel_at(&voice()), None);
    settled(&mut hierarchy, &mut controller);
}

/// A select's Member control stays on the panel, since nothing can take it
/// off.
#[test]
fn delete_leaves_a_selects_member_control() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let role = |name: &str| name.to_string();
    let graph = controller.graph();
    hierarchy.set_mode(graph, ModuleId(1), Mode::Select, &role).unwrap();
    settled(&mut hierarchy, &mut controller);
    let member = hierarchy.surface_items(&voice())[0].name.clone();
    let removed = hierarchy.remove_parts(controller.graph(), &voice(), &[PanelPart::Widget(member.clone())]);
    assert_eq!(removed, RemovedParts::default());
    assert!(hierarchy.panel_at(&voice()).unwrap().widget(&member).is_some());
}

/// The front panel is arranged as a sub-patch's is.
#[test]
fn the_front_panel_is_arranged_too() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let root = ModulePath::root();
    let item = crate::ItemRef::param("Cutoff");
    let name = hierarchy.expose(controller.graph(), &root, 1, &item).unwrap();
    hierarchy.sync(&mut controller).unwrap();
    let start = hierarchy.arranging(controller.graph(), &root).unwrap();
    let grouped = start.change(&[PanelPart::Widget(name)], &Change::Group).unwrap();
    assert!(hierarchy.set_panel(&root, start.to_save(&grouped)));
    let saved = settled(&mut hierarchy, &mut controller);
    assert_eq!(saved.panel.as_ref().unwrap().frames.len(), 1);
    assert!(!hierarchy.panel_at(&root).unwrap().lacks_keys());
    assert!(hierarchy.arranging(controller.graph(), &ModulePath::top(99)).is_none());
    assert!(!hierarchy.set_panel(&ModulePath::top(99), Some(DesignedPanel::default())));
}
