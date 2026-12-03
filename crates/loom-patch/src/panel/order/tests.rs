use super::*;
use crate::{Exposed, ItemRef, Patch, PatchModule, SubPatch};

/// A patch whose one panel is `panel`, with one knob exposed for each of
/// `names`, settled, and its items.
fn settled(names: &[&str], panel: &str) -> (DesignedPanel, Vec<PanelItem>) {
    let mut definition = SubPatch::new("Voice");
    for (index, name) in names.iter().enumerate() {
        let id = index as u32 + 1;
        definition.modules.push(PatchModule::new(id, "loom.filter.svf@1"));
        definition.exposed.push(Exposed {
            name: (*name).to_string(),
            module: id,
            item: ItemRef::param("cutoff"),
            range: None,
        });
    }
    definition.panel = Some(ron::from_str(panel).expect("the panel reads"));
    let mut patch = Patch::new("P");
    patch.subpatches.insert("voice".to_string(), definition);
    let registry = loom_modules::registry();
    assert!(
        patch.settle_panels(&registry).is_empty(),
        "another order is nothing wrong"
    );
    let items = patch.item_facts(&registry, "voice");
    (patch.subpatches["voice"].panel.clone().unwrap(), items)
}

/// The names of the widgets, in order.
fn names(panel: &DesignedPanel) -> Vec<&str> {
    panel.widgets.iter().map(|w| w.bind.as_str()).collect()
}

/// A settled panel lists its widgets by rows and then columns, whatever the
/// order in the file.
#[test]
fn widgets_are_listed_in_reading_order() {
    let (panel, _) = settled(
        &["a", "b", "c"],
        r#"Panel(size: (12, 6), widgets: [
            Widget(kind: Knob, at: (0, 3), bind: "a"),
            Widget(kind: Knob, at: (6, 0), bind: "b"),
            Widget(kind: Knob, at: (0, 0), bind: "c"),
        ])"#,
    );
    assert_eq!(names(&panel), ["c", "b", "a"]);
}

/// A frame's widgets are read together, where the frame is, and before a
/// widget beside the frame on an earlier row than some of them.
#[test]
fn a_frames_widgets_are_read_together() {
    let (panel, items) = settled(
        &["in 2", "beside", "in 1", "below"],
        r#"Panel(size: (12, 12), widgets: [
            Widget(kind: Knob, at: (0, 4), bind: "in 2"),
            Widget(kind: Knob, at: (6, 1), bind: "beside"),
            Widget(kind: Knob, at: (0, 1), bind: "in 1"),
            Widget(kind: Knob, at: (0, 9), bind: "below"),
        ], frames: [Frame(at: (0, 0), size: (4, 8), title: Some("Filter"))])"#,
    );
    assert_eq!(names(&panel), ["in 1", "in 2", "beside", "below"]);
    let reading = panel.reading(&items);
    assert_eq!(reading.frames, vec![0..2; 1]);
    assert_eq!(reading.widgets[2], Area::new((6, 1), (3, 3)));
}

/// Widgets in one row read along the row, also where a frame around some of
/// them starts above it, as its title does.
#[test]
fn a_row_reads_along_the_row_through_its_frames() {
    let (panel, items) = settled(
        &["left", "in 1", "in 2", "right"],
        r#"Panel(size: (20, 8), widgets: [
            Widget(kind: Knob, at: (16, 2), bind: "right"),
            Widget(kind: Knob, at: (9, 2), bind: "in 2"),
            Widget(kind: Knob, at: (5, 2), bind: "in 1"),
            Widget(kind: Knob, at: (0, 2), bind: "left"),
        ], frames: [
            Frame(at: (4, 0), size: (9, 6), title: Some("Filter")),
        ])"#,
    );
    assert_eq!(names(&panel), ["left", "in 1", "in 2", "right"]);
    assert_eq!(panel.reading(&items).frames, vec![1..3; 1]);
}

/// Widgets beside a tall frame read by rows among themselves, after it, and
/// what is in the rows above and below it reads before and after both.
#[test]
fn widgets_beside_a_frame_read_by_rows() {
    let (panel, _) = settled(
        &["above", "in", "a", "b", "c", "d", "below"],
        r#"Panel(size: (20, 16), widgets: [
            Widget(kind: Knob, at: (0, 12), bind: "below"),
            Widget(kind: Knob, at: (11, 8), bind: "d"),
            Widget(kind: Knob, at: (7, 8), bind: "c"),
            Widget(kind: Knob, at: (11, 4), bind: "b"),
            Widget(kind: Knob, at: (7, 4), bind: "a"),
            Widget(kind: Knob, at: (1, 6), bind: "in"),
            Widget(kind: Knob, at: (11, 0), bind: "above"),
        ], frames: [Frame(at: (0, 3), size: (6, 9), title: Some("Filter"))])"#,
    );
    assert_eq!(names(&panel), ["above", "in", "a", "b", "c", "d", "below"]);
}

/// Beside frames that start at different rows, a widget reads after the
/// nearest frame to its left, and before the nearest to its right.
#[test]
fn a_widget_beside_staggered_frames_reads_next_to_the_nearest() {
    let (panel, _) = settled(
        &["left", "a", "between", "b", "right"],
        r#"Panel(size: (30, 12), widgets: [
            Widget(kind: Knob, at: (25, 4), bind: "right"),
            Widget(kind: Knob, at: (18, 5), bind: "b"),
            Widget(kind: Knob, at: (12, 4), bind: "between"),
            Widget(kind: Knob, at: (6, 2), bind: "a"),
            Widget(kind: Knob, at: (0, 4), bind: "left"),
        ], frames: [
            Frame(at: (5, 0), size: (6, 8), title: Some("A")),
            Frame(at: (17, 3), size: (6, 6), title: Some("B")),
        ])"#,
    );
    assert_eq!(names(&panel), ["left", "a", "between", "b", "right"]);
}

/// A widget only partly inside a frame does not belong to it.
#[test]
fn a_widget_across_a_border_is_in_no_frame() {
    let (panel, items) = settled(
        &["across"],
        r#"Panel(size: (12, 6), widgets: [Widget(kind: Knob, at: (2, 1), bind: "across")],
            frames: [Frame(at: (0, 0), size: (4, 6))])"#,
    );
    assert_eq!(panel.frame_of(&Area::new((2, 1), (3, 3))), None);
    assert_eq!(panel.reading(&items).frames, vec![0..0; 1]);
}

/// A label is read before the widget that follows it, and belongs to the
/// frame it is inside.
#[test]
fn a_label_is_read_where_it_stands() {
    let (panel, items) = settled(
        &["a", "b"],
        r#"Panel(size: (12, 12), widgets: [
            Widget(kind: Knob, at: (0, 1), bind: "a"),
            Widget(kind: Knob, at: (0, 8), bind: "b"),
        ], labels: [
            Label(at: (0, 11), text: "End"),
            Label(at: (1, 5), text: "In"),
            Label(at: (0, 0), text: "Top"),
        ], frames: [Frame(at: (0, 1), size: (6, 6))])"#,
    );
    let texts: Vec<&str> = panel.labels.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["Top", "In", "End"]);
    let reading = panel.reading(&items);
    let places: Vec<_> = (reading.labels.iter())
        .map(|label| (label.before, label.frames_before, label.frame))
        .collect();
    assert_eq!(places, [(0, 0, None), (1, 0, Some(0)), (2, 1, None)]);
    assert_eq!(reading.frames, vec![0..1; 1]);
}

/// A label above or below a frame with no widgets is read before it or after
/// it, though no widget is between them.
#[test]
fn a_label_is_read_around_an_empty_frame() {
    let (panel, items) = settled(
        &["a"],
        r#"Panel(size: (12, 20), widgets: [
            Widget(kind: Knob, at: (0, 16), bind: "a"),
        ], labels: [
            Label(at: (0, 0), text: "Above"),
            Label(at: (1, 6), text: "Inside"),
            Label(at: (0, 10), text: "Between"),
            Label(at: (0, 15), text: "Below"),
        ], frames: [
            Frame(at: (0, 2), size: (6, 6), title: Some("First")),
            Frame(at: (0, 12), size: (6, 2), title: Some("Second")),
        ])"#,
    );
    let reading = panel.reading(&items);
    assert_eq!(reading.frames, [0..0, 0..0]);
    let places: Vec<_> = (reading.labels.iter())
        .map(|label| (label.before, label.frames_before))
        .collect();
    assert_eq!(places, [(0, 0), (0, 0), (0, 1), (0, 2)]);
}
