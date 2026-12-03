//! What the surfaces show, kept from one sync to the next: the same as
//! finding it in the definitions, after every edit.

use super::panels::DESIGNED;
use super::*;

/// Checks that every surface is read, and that what was read is what the
/// definitions say.
pub(super) fn check(hierarchy: &Hierarchy, controller: &Controller) {
    assert!(hierarchy.surfaces_are_read());
    let mut unread = hierarchy.clone();
    unread.surfaces = Surfaces::default();
    same(hierarchy, &unread, controller);
}

/// Checks that `a` and `b` give the same answers about every surface.
fn same(a: &Hierarchy, b: &Hierarchy, controller: &Controller) {
    let graph = controller.graph();
    for (path, id) in a.ids().paths().filter(|(path, _)| a.instances.contains_key(path)) {
        assert_eq!(a.surface_map(id), b.surface_map(id), "{path:?}");
        for (item, exposed) in a.exposed_items(id) {
            assert_eq!(a.shown_kind(graph, id, item), b.shown_kind(graph, id, item));
            assert_eq!(a.exposed_display(id, item), b.exposed_display(id, item));
            let widget = a.surface_map(id).widget(item).expect("every item has a widget");
            let bind = a.panel_of(id).map(|panel| panel.widgets[widget].bind.as_str());
            assert_eq!(bind.unwrap_or(&exposed.name), exposed.name);
            assert_eq!(a.surface_map(id).item(widget), Some(item));
        }
    }
}

/// A patch is read once when it opens, and a sync with nothing new reads
/// nothing again.
#[test]
fn surfaces_are_read_when_the_patch_opens() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    check(&hierarchy, &controller);
    let id = ModuleId(1);
    let map = hierarchy.surface_map(id);
    hierarchy.refresh_surfaces(controller.graph());
    assert!(
        std::sync::Arc::ptr_eq(&map, &hierarchy.surface_map(id)),
        "kept, not made again"
    );
    hierarchy.sync(&mut controller).unwrap();
    check(&hierarchy, &controller);
    let unknown = ItemIndex(100);
    assert_eq!(hierarchy.surface_map(id).widget(unknown), None);
    assert_eq!(hierarchy.exposed_display(id, unknown), None);
    assert!(hierarchy.surface_map(ModuleId(2)).is_empty(), "not a sub-patch");
}

/// Between an edit and the next sync, every answer comes from the
/// definitions: an old answer is never given. So it is after Undo puts an
/// older hierarchy back.
#[test]
fn an_old_answer_is_never_given() {
    let (mut controller, mut hierarchy) = load_text(DESIGNED);
    let before = hierarchy.clone();
    let voice = ModulePath::top(1);
    assert!(hierarchy.unexpose(&voice, 1, &ItemRef::display("level")));
    assert!(!hierarchy.surfaces_are_read());
    let mut unread = hierarchy.clone();
    unread.surfaces = Surfaces::default();
    let id = ModuleId(1);
    let items = hierarchy.exposed_items(id).count();
    assert_eq!(items, 4);
    for item in (0..items).map(ItemIndex) {
        assert_eq!(hierarchy.exposed_display(id, item), unread.find_display(id, item));
        assert_eq!(
            hierarchy.shown_kind(controller.graph(), id, item),
            unread.find_kind(controller.graph(), id, item)
        );
    }
    hierarchy.sync(&mut controller).unwrap();
    check(&hierarchy, &controller);
    hierarchy.restore(&before);
    same(&hierarchy, &before, &controller);
    hierarchy.sync(&mut controller).unwrap();
    check(&hierarchy, &controller);
}

/// Copies with the same content share what was read, and one that changes
/// takes its own.
#[test]
fn a_changed_copy_reads_its_own() {
    let (mut controller, hierarchy) = load_text(DESIGNED);
    let mut copy = hierarchy.clone();
    assert!(copy.surfaces_are_read());
    let voice = ModulePath::top(1);
    copy.expose(controller.graph(), &voice, 3, &ItemRef::param("resonance"))
        .unwrap();
    copy.sync(&mut controller).unwrap();
    check(&copy, &controller);
    check(&hierarchy, &controller);
    assert_eq!(copy.surface_map(ModuleId(1)).len(), 6);
    assert_eq!(hierarchy.surface_map(ModuleId(1)).len(), 5);
}
