use super::*;
use crate::{Exposed, ItemRef, PatchModule};
use kudelma_core::ModuleDescriptor;
use kudelma_modules::{display, env, filter};

/// A file with one sub-patch that exposes `items` (name, kind of module,
/// item) and has the panel `panel`.
fn file(items: &[(&str, &ModuleDescriptor, ItemRef)], panel: &str) -> Patch {
    let mut definition = SubPatch::new("Voice");
    for (index, (name, kind, item)) in items.iter().enumerate() {
        let id = index as u32 + 1;
        definition.modules.push(PatchModule::new(id, kind.kind()));
        definition.exposed.push(Exposed {
            hover: None,
            name: (*name).to_string(),
            module: id,
            item: item.clone(),
            range: None,
            grid: None,
        });
    }
    definition.panel = Some(ron::from_str(panel).expect("the panel reads"));
    let mut patch = Patch::new("P");
    patch.subpatches.insert("voice".to_string(), definition);
    patch
}

/// Settles the file's one panel. Settling it again changes nothing.
fn settle(patch: &mut Patch) -> Vec<PanelRepair> {
    let registry = kudelma_modules::registry();
    let mut notes = patch.settle_panels(&registry);
    let settled = patch.clone();
    assert!(
        patch.settle_panels(&registry).is_empty(),
        "the second time says nothing"
    );
    assert_eq!(*patch, settled, "and changes nothing");
    let text = patch.to_ron().unwrap();
    assert_eq!(Patch::from_ron(&text).unwrap(), settled, "it round-trips");
    match notes.pop() {
        Some(LoadWarning::PanelRepaired { name, repairs }) => {
            assert_eq!(name.as_deref(), Some("Voice"));
            repairs
        }
        Some(other) => panic!("{other}"),
        None => Vec::new(),
    }
}

/// The panel of the file's sub-patch.
fn panel(patch: &Patch) -> &DesignedPanel {
    patch.subpatches["voice"].panel.as_ref().unwrap()
}

/// The widget of `name`, as its place.
fn at(patch: &Patch, name: &str) -> (i64, i64) {
    panel(patch).widget(name).unwrap().at
}

/// A filter's cutoff, as an item called `name`.
fn knob(name: &str) -> (&str, &'static ModuleDescriptor, ItemRef) {
    (name, &filter::SVF, ItemRef::param("cutoff"))
}

/// A panel that matches its items is left as it is.
#[test]
fn a_good_panel_is_not_touched() {
    let mut patch = file(
        &[knob("A"), knob("B"), ("S", &display::SCOPE, ItemRef::output("out"))],
        r#"Panel(
            size: (20, 12),
            widgets: [
                Widget(kind: Knob, at: (1, 1), bind: "B", caption: Some("Bee"), slot: Some(16)),
                Widget(kind: HorizontalFader, at: (4, 1), bind: "A"),
                Widget(kind: Scope, at: (0, 4), bind: "S", size: Some((12, 8))),
            ],
            labels: [Label(at: (10, 1), text: "Hi")],
            frames: [Frame(at: (0, 0), size: (10, 4), title: Some("Filter")), Frame(at: (12, 0), size: (2, 2))],
        )"#,
    );
    let before = patch.clone();
    assert_eq!(settle(&mut patch), []);
    assert_eq!(patch, before);
}

/// A widget whose item is gone is dropped, a second widget of one item too,
/// and an item with no widget gets one at the first free place.
#[test]
fn every_item_has_exactly_one_widget() {
    let mut patch = file(
        &[knob("A"), knob("B")],
        r#"Panel(size: (6, 3), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "A"),
            Widget(kind: Knob, at: (3, 0), bind: "Lost"),
            Widget(kind: Knob, at: (6, 0), bind: "A"),
        ])"#,
    );
    assert_eq!(
        settle(&mut patch),
        [
            PanelRepair::Gone("Lost".into()),
            PanelRepair::Twice("A".into()),
            PanelRepair::Added("B".into()),
        ]
    );
    assert_eq!(at(&patch, "A"), (0, 0));
    assert_eq!(at(&patch, "B"), (3, 0));
}

/// A kind of another group, and one this build does not know, become the
/// item's own kind. A size on a widget that cannot grow goes, and one that
/// is too small becomes its own.
#[test]
fn kinds_and_sizes_are_put_right() {
    let mut patch = file(
        &[knob("A"), knob("B"), ("S", &display::SCOPE, ItemRef::output("out"))],
        r#"Panel(size: (9, 8), widgets: [
            Widget(kind: Toggle, at: (0, 0), bind: "A", size: Some((9, 9))),
            Widget(kind: Theremin, at: (3, 0), bind: "B"),
            Widget(kind: Scope, at: (0, 3), bind: "S", size: Some((2, 30))),
        ])"#,
    );
    assert_eq!(
        settle(&mut patch),
        [
            PanelRepair::Kind("A".into()),
            PanelRepair::Size("A".into(), (9, 9), (3, 3)),
            PanelRepair::Kind("B".into()),
            PanelRepair::Size("S".into(), (2, 30), (9, 30)),
        ]
    );
    assert_eq!(panel(&patch).widgets[0].kind, crate::PanelKind::Knob);
    assert_eq!(panel(&patch).widgets[0].size, None);
    assert_eq!(panel(&patch).widgets[2].size, Some((9, 30)));
    assert_eq!(panel(&patch).size, (9, 33));
}

/// Of two widgets that overlap the later one moves, to the nearest free
/// place. One off the panel comes back on.
#[test]
fn overlaps_and_lost_widgets_move() {
    let mut patch = file(
        &[knob("A"), knob("B"), knob("C")],
        r#"Panel(size: (3, 3), widgets: [
            Widget(kind: Knob, at: (4, 4), bind: "A"),
            Widget(kind: Knob, at: (5, 4), bind: "B"),
            Widget(kind: Knob, at: (-9, 4000), bind: "C"),
        ])"#,
    );
    assert_eq!(
        settle(&mut patch),
        [PanelRepair::Moved("B".into()), PanelRepair::Moved("C".into())]
    );
    assert_eq!(at(&patch, "A"), (4, 4));
    assert_eq!(at(&patch, "B"), (7, 4));
    assert_eq!(at(&patch, "C"), (0, 61));
    assert_eq!(panel(&patch).size, (10, 64));
}

/// A new widget goes outside every frame, and clear of every label.
#[test]
fn a_new_widget_joins_no_group() {
    let mut patch = file(
        &[knob("A")],
        r#"Panel(size: (12, 6),
            labels: [Label(at: (6, 0), text: "Hi")],
            frames: [Frame(at: (0, 0), size: (6, 6))])"#,
    );
    settle(&mut patch);
    assert_eq!(at(&patch, "A"), (7, 0));
}

/// A frame with no size goes, and so does a frame inside another, whichever
/// comes first. Its widgets stay. A frame too large for a panel is cut.
#[test]
fn frames_are_put_right() {
    let mut patch = file(
        &[knob("A")],
        r#"Panel(size: (64, 64), widgets: [Widget(kind: Knob, at: (1, 1), bind: "A")], frames: [
            Frame(at: (1, 1), size: (3, 3), title: Some("In")),
            Frame(at: (0, 0), size: (8, 8), title: Some("Out")),
            Frame(at: (9, 9), size: (0, 5), title: Some("Flat")),
            Frame(at: (9, 9), size: (2, 2), title: Some("One")),
            Frame(at: (9, 9), size: (2, 2), title: Some("Two")),
            Frame(at: (0, 20), size: (900, 2), title: Some("Wide")),
        ])"#,
    );
    let gone = |title: &str| PanelRepair::FrameGone(title.into());
    assert_eq!(
        settle(&mut patch),
        [
            gone("Flat"),
            PanelRepair::FrameSize("Wide".into(), (900, 2), (64, 2)),
            gone("In"),
            gone("Two"),
        ]
    );
    let titles: Vec<_> = panel(&patch).frames.iter().filter_map(|f| f.title.as_deref()).collect();
    assert_eq!(titles, ["Out", "One", "Wide"]);
    assert_eq!(at(&patch, "A"), (1, 1));
}

/// A label off the panel comes back on, and a controller slot that is none,
/// or that another widget has, goes.
#[test]
fn labels_and_slots_are_put_right() {
    let mut patch = file(
        &[knob("A"), knob("B"), knob("C")],
        r#"Panel(size: (12, 3), labels: [Label(at: (900, -2), text: "Hi")], widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "A", slot: Some(2), caption: Some("")),
            Widget(kind: Knob, at: (3, 0), bind: "B", slot: Some(2)),
            Widget(kind: Knob, at: (6, 0), bind: "C", slot: Some(99)),
        ])"#,
    );
    assert_eq!(
        settle(&mut patch),
        [
            PanelRepair::Slot("B".into()),
            PanelRepair::Slot("C".into()),
            PanelRepair::Label("Hi".into()),
        ]
    );
    assert_eq!(panel(&patch).labels[0].at, (63, 0));
    assert_eq!(panel(&patch).widgets[0].slot, Some(2));
    assert_eq!(panel(&patch).widgets[0].caption, None);
}

/// The panel is as large as what is on it, and a larger saved size stays up
/// to the limit.
#[test]
fn the_size_holds_everything() {
    let mut patch = file(
        &[knob("A")],
        r#"Panel(widgets: [Widget(kind: Knob, at: (2, 1), bind: "A")])"#,
    );
    assert_eq!(settle(&mut patch), [PanelRepair::PanelSize((0, 0), (5, 4))]);
    assert_eq!(panel(&patch).size, (5, 4));
    let mut patch = file(&[], "Panel(size: (300, 20))");
    assert_eq!(settle(&mut patch), [PanelRepair::PanelSize((300, 20), (64, 20))]);
    assert_eq!(panel(&patch).size, (64, 20));
}

/// A panel with no room grows taller on load, so every item keeps a widget,
/// and the note says so once.
#[test]
fn a_full_panel_grows_taller() {
    let names: Vec<String> = (0..450).map(|i| format!("K{i}")).collect();
    let items: Vec<_> = names.iter().map(|n| knob(n)).collect();
    let mut patch = file(&items, "Panel(size: (64, 64))");
    let repairs = settle(&mut patch);
    assert!(repairs.contains(&PanelRepair::Tall));
    assert_eq!(panel(&patch).widgets.len(), 450);
    assert!(panel(&patch).size.1 > 64);
    let facts = patch.item_facts(&kudelma_modules::registry(), "voice");
    assert!(!panel(&patch).has_room(&facts, &facts[0].1), "and Expose is refused");
}

/// The note names the sub-patch, lists the first repairs, and counts the
/// rest.
#[test]
fn the_note_lists_what_changed() {
    let mut patch = file(
        &[knob("A"), knob("B"), knob("C"), knob("D")],
        r#"Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "Lost")])"#,
    );
    let notes = patch.settle_panels(&kudelma_modules::registry());
    assert_eq!(
        notes[0].to_string(),
        "Voice: its panel was put right: \"Lost\" is not exposed, so its widget was removed; \
         \"A\" was added; \"B\" was added; and 2 more."
    );
    patch.panel = Some(ron::from_str(r#"Panel(widgets: [Widget(kind: Knob, bind: "X")])"#).unwrap());
    let notes = patch.settle_panels(&kudelma_modules::registry());
    assert_eq!(
        notes[0].to_string(),
        "The front panel was put right: \"X\" is not exposed, so its widget was removed."
    );
}

/// The front panel settles on what the patch itself exposes.
#[test]
fn the_front_panel_settles_too() {
    let mut patch = Patch::new("P");
    patch.modules.push(PatchModule::new(1, filter::SVF.kind()));
    patch.exposed.push(Exposed {
        hover: None,
        name: "Cutoff".into(),
        module: 1,
        item: ItemRef::param("cutoff"),
        range: None,
        grid: None,
    });
    patch.panel = Some(DesignedPanel::default());
    let notes = patch.settle_panels(&kudelma_modules::registry());
    assert_eq!(
        notes,
        [LoadWarning::PanelRepaired {
            name: None,
            repairs: vec![PanelRepair::Added("Cutoff".into())],
        }]
    );
    assert!(patch.settle_panels(&kudelma_modules::registry()).is_empty());
}

/// The words of a size repair say what it was and what it is now.
#[test]
fn a_size_repair_says_what_changed() {
    let mut patch = file(
        &[knob("A")],
        r#"Panel(size: (300, 20), widgets: [Widget(kind: Knob, bind: "A", size: Some((5, 5)))], frames: [
            Frame(at: (0, 4), size: (80, 2), title: Some("Wide")),
            Frame(at: (70, 8), size: (4, 2), title: Some("Off")),
        ])"#,
    );
    let said: Vec<String> = settle(&mut patch).iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "the size of \"A\" changed from 5 by 5 to 3 by 3",
            "the size of the frame \"Wide\" changed from 80 by 2 to 64 by 2",
            "the frame \"Off\" moved",
            "its size changed from 300 by 20 to 64 by 20",
        ]
    );
}

/// A panel that is only shorter than the file says has a note of it, beside
/// what else was put right.
#[test]
fn a_shorter_panel_is_said_beside_the_rest() {
    let mut patch = file(
        &[knob("A")],
        r#"Panel(size: (64, 200), widgets: [Widget(kind: Knob, bind: "A"), Widget(kind: Knob, bind: "Lost")])"#,
    );
    assert_eq!(
        settle(&mut patch),
        [
            PanelRepair::Gone("Lost".into()),
            PanelRepair::PanelSize((64, 200), (64, 64)),
        ]
    );
}

/// `count` lights, and an item for each.
fn lights(count: usize) -> Vec<PanelItem> {
    let patch = file(&[("L", &env::ENVELOPE, ItemRef::display("level"))], "Panel()");
    let light = patch.item_facts(&kudelma_modules::registry(), "voice")[0].1;
    (0..count).map(|index| (format!("L{index}"), light)).collect()
}

/// Any number of items costs little: past the last row a panel can have, an
/// item is refused without a search. A second settle, on a panel that is as
/// tall as one can be, reads less than one search of it per widget.
#[test]
fn many_items_take_a_bounded_search() {
    let items = lights(5_000);
    let mut panel = DesignedPanel::default();
    let (repairs, read) = panel.settle_counted(&items);
    let refused = |r: &PanelRepair| matches!(r, PanelRepair::NoRoom(_));
    assert_eq!(
        panel.widgets.len() + repairs.iter().filter(|r| refused(r)).count(),
        5_000
    );
    assert!(panel.widgets.len() > 1_750, "{}", panel.widgets.len());
    let bound = 2_000_000;
    assert!(read < bound, "{read}");
    let (_, again) = panel.settle_counted(&items);
    assert!(again < 20_000, "{again}");
    let (_, more) = DesignedPanel::default().settle_counted(&lights(50_000));
    assert!(more < read + 1_000, "ten times the items reads no more: {more}");
}

/// A panel keeps the first labels and frames of a file that has too many,
/// and the note counts the rest.
#[test]
fn too_many_labels_and_frames_are_cut() {
    let mut panel = DesignedPanel::default();
    for index in 0..10_000 {
        let (x, y) = (index % 60, index % 250);
        panel.labels.push(PanelLabel {
            at: (x, y),
            text: format!("{index}"),
            ..PanelLabel::default()
        });
        panel.frames.push(PanelFrame {
            at: (x, y),
            size: (2, 1 + index % 3),
            ..PanelFrame::default()
        });
    }
    let repairs = panel.settle(&[]);
    assert!(repairs.contains(&PanelRepair::LabelsCut(10_000 - MOST_MARKS)));
    assert!(repairs.contains(&PanelRepair::FramesCut(10_000 - MOST_MARKS)));
    assert_eq!(panel.labels.len(), MOST_MARKS);
    assert!(panel.frames.len() <= MOST_MARKS);
    assert_eq!(
        repairs[0].to_string(),
        "9744 labels past the 256 it can have were removed"
    );
    let said = |repair: PanelRepair| repair.to_string();
    assert_eq!(
        said(PanelRepair::LabelsCut(1)),
        "1 label past the 256 it can have was removed"
    );
    assert_eq!(
        said(PanelRepair::FramesCut(1)),
        "1 frame past the 256 it can have was removed"
    );
    assert!(panel.settle(&[]).is_empty());
}

/// Of two items with one name, the first decides, and settling is stable.
#[test]
fn of_two_items_with_one_name_the_first_counts() {
    let patch = file(&[knob("A"), ("B", &display::SCOPE, ItemRef::output("out"))], "Panel()");
    let mut items = patch.item_facts(&kudelma_modules::registry(), "voice");
    items[1].0 = "A".to_string();
    let mut panel = DesignedPanel::default();
    assert_eq!(panel.settle(&items), [PanelRepair::Added("A".into())]);
    assert_eq!(panel.widgets[0].kind, crate::PanelKind::Knob);
    assert!(panel.settle(&items).is_empty());
}
