use super::*;
use crate::{Exposed, ItemRef, Patch, PatchModule, SubPatch};
use kudelma_modules::filter;

/// A patch whose one panel is `panel`, with one knob exposed for each of
/// `names`, settled, and its items.
fn settled(names: &[&str], panel: &str) -> (DesignedPanel, Vec<PanelItem>) {
    let mut definition = SubPatch::new("Voice");
    for (index, name) in names.iter().enumerate() {
        let id = index as u32 + 1;
        definition.modules.push(PatchModule::new(id, filter::SVF.kind()));
        definition.exposed.push(Exposed {
            hover: None,
            name: (*name).to_string(),
            module: id,
            item: ItemRef::param("cutoff"),
            range: None,
            grid: None,
        });
    }
    definition.panel = Some(ron::from_str(panel).expect("the panel reads"));
    let mut patch = Patch::new("P");
    patch.subpatches.insert("voice".to_string(), definition);
    let registry = kudelma_modules::registry();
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

/// Frames that start at different rows, with widgets beside and between
/// them, read from left to right.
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

/// Four frames two by two with one uneven row, each with a knob, and a
/// label in, above, between, and below them: the panel lists all three in
/// the order they are read, and each label knows its place in it.
#[test]
fn frames_and_labels_are_listed_in_reading_order() {
    let (panel, items) = settled(
        &["a", "b", "c", "d"],
        r#"Panel(size: (20, 20), widgets: [
            Widget(kind: Knob, at: (9, 12), bind: "d"),
            Widget(kind: Knob, at: (1, 13), bind: "c"),
            Widget(kind: Knob, at: (9, 3), bind: "b"),
            Widget(kind: Knob, at: (1, 3), bind: "a"),
        ], labels: [
            Label(at: (0, 18), text: "Last"),
            Label(at: (9, 10), text: "In D"),
            Label(at: (0, 10), text: "Mid"),
            Label(at: (0, 0), text: "Top"),
        ], frames: [
            Frame(at: (8, 9), size: (6, 8), title: Some("D")),
            Frame(at: (0, 11), size: (6, 6), title: Some("C")),
            Frame(at: (8, 2), size: (6, 6), title: Some("B")),
            Frame(at: (0, 2), size: (6, 8), title: Some("A")),
        ])"#,
    );
    let titles: Vec<_> = panel.frames.iter().filter_map(|f| f.title.as_deref()).collect();
    assert_eq!(titles, ["A", "C", "B", "D"]);
    assert_eq!(names(&panel), ["a", "c", "b", "d"]);
    let texts: Vec<&str> = panel.labels.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["Top", "Mid", "In D", "Last"]);
    let reading = panel.reading(&items);
    assert_eq!(reading.frames, [0..1, 1..2, 2..3, 3..4]);
    let places: Vec<_> = (reading.labels.iter())
        .map(|label| (label.before, label.frames_before, label.frame))
        .collect();
    assert_eq!(places, [(0, 0, None), (1, 1, None), (3, 3, Some(3)), (4, 4, None)]);
}

/// A label below an empty frame beside a tall one is read after both, and a
/// label above the empty one before it.
#[test]
fn a_label_below_a_small_frame_is_read_after_it() {
    let (panel, items) = settled(
        &["cutoff"],
        r#"Panel(size: (20, 12), widgets: [Widget(kind: Knob, at: (1, 2), bind: "cutoff")],
        labels: [Label(at: (8, 7), text: "Below"), Label(at: (8, 3), text: "Above")],
        frames: [
            Frame(at: (8, 4), size: (6, 2), title: Some("Empty")),
            Frame(at: (0, 0), size: (7, 10), title: Some("Filter")),
        ])"#,
    );
    let places: Vec<_> = (panel.labels.iter())
        .zip(panel.reading(&items).labels)
        .map(|(label, place)| (label.text.clone(), place.before, place.frames_before))
        .collect();
    assert_eq!(places, [("Above".to_string(), 1, 1), ("Below".to_string(), 1, 2)]);
}

/// Two frames with one corner, where neither holds the other, share a
/// widget. Whatever the file's order, the order read, and the frame that
/// holds the widget, are the same, and settling again changes nothing.
#[test]
fn the_files_order_never_matters() {
    let wide = r#"Frame(at: (0, 0), size: (8, 4), title: Some("Wide"))"#;
    let high = r#"Frame(at: (0, 0), size: (4, 8), title: Some("High"))"#;
    let widget = |name: &str, at: &str| format!(r#"Widget(kind: Knob, at: ({at}), bind: "{name}")"#);
    let (both, right) = (widget("both", "0, 1"), widget("right", "5, 1"));
    let text = |frames: [&str; 2], widgets: [&str; 2]| {
        format!(
            "Panel(size: (12, 12), widgets: [{}], frames: [{}])",
            widgets.join(", "),
            frames.join(", ")
        )
    };
    let mut panels = Vec::new();
    for frames in [[wide, high], [high, wide]] {
        for widgets in [[both.as_str(), right.as_str()], [right.as_str(), both.as_str()]] {
            let (panel, items) = settled(&["both", "right"], &text(frames, widgets));
            let saved = ron::to_string(&panel).expect("it is written");
            let (again, _) = settled(&["both", "right"], &saved);
            assert_eq!(again, panel, "settled again");
            let reading = panel.reading(&items);
            panels.push((panel, reading));
        }
    }
    let (panel, reading) = &panels[0];
    let titles: Vec<_> = panel.frames.iter().filter_map(|f| f.title.as_deref()).collect();
    assert_eq!(titles, ["High", "Wide"], "the narrower first");
    assert_eq!(names(panel), ["both", "right"]);
    assert_eq!(reading.frames, [0..1, 1..2]);
    assert!(panels.iter().all(|other| other == &panels[0]), "{panels:#?}");
}

/// Two labels at one place, with words of one length, are read, and listed,
/// in one order whatever the file's: by their words, with a frame on the
/// panel or with none.
#[test]
fn two_labels_at_one_place_have_one_order() {
    let label = |words: &str| format!(r#"Label(at: (6, 2), text: "{words}")"#);
    for frames in ["", r#"Frame(at: (0, 0), size: (4, 8), title: Some("High"))"#] {
        let mut panels = Vec::new();
        for words in [["Delay", "Early"], ["Early", "Delay"]] {
            let (first, second) = (label(words[0]), label(words[1]));
            let text = format!(
                r#"Panel(size: (12, 12), widgets: [Widget(kind: Knob, at: (9, 1), bind: "time")],
                frames: [{frames}], labels: [{first}, {second}])"#
            );
            let (panel, items) = settled(&["time"], &text);
            let reading = panel.reading(&items);
            panels.push((panel, reading));
        }
        let words: Vec<_> = panels[0].0.labels.iter().map(|label| label.text.as_str()).collect();
        assert_eq!(words, ["Delay", "Early"], "by their words");
        assert_eq!(panels[0], panels[1]);
    }
}

/// The example patches with frames keep their orders.
#[test]
fn the_example_panels_keep_their_orders() {
    let registry = kudelma_modules::registry();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in ["patch-library/patches/polysynth.ron", "examples/dev/gallery-panel.ron"] {
        let text = std::fs::read_to_string(root.join(file)).expect("the example");
        let mut patch: Patch = ron::from_str(&text).expect("it reads");
        let panels = |patch: &Patch| {
            let definitions = patch.subpatches.values().filter_map(|d| d.panel.clone());
            definitions.chain(patch.panel.clone()).collect::<Vec<_>>()
        };
        let before = panels(&patch);
        assert!(before.iter().any(|panel| !panel.frames.is_empty()), "{file} has frames");
        assert!(patch.settle_panels(&registry).is_empty(), "{file}");
        assert_eq!(panels(&patch), before, "{file}");
    }
}

/// A panel that is not settled has a widget with no item. Its place is read
/// as one unit, and every other widget keeps its own.
#[test]
fn a_widget_with_no_item_moves_no_other_widgets_place() {
    let (panel, items) = settled(
        &["a", "b"],
        r#"Panel(size: (12, 6), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "a"),
            Widget(kind: Knob, at: (6, 0), bind: "b"),
        ])"#,
    );
    let without: Vec<PanelItem> = items.into_iter().filter(|item| item.0 != "a").collect();
    let widgets = panel.reading(&without).widgets;
    assert_eq!(widgets, [Area::new((0, 0), (1, 1)), Area::new((6, 0), (3, 3))]);
}
