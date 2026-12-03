use super::super::tests::{What, arranging, at, done, frame, knobs, label, refused, widget, widgets};
use super::super::{Arranged, Change};
use super::*;

/// The rectangle of the frame that was added.
fn added(arranged: &Arranged) -> Area {
    let part = arranged.added.as_ref().expect("a frame was added");
    let panel = &arranged.panel;
    assert_eq!(panel.part_name(part).as_deref(), Some("Group"));
    panel.area_of(part, &[]).unwrap()
}

/// Group draws a frame around the selection with a row for the title.
#[test]
fn group_leaves_a_row_for_the_title() {
    let panel = knobs(&[(2, 5), (8, 9), (30, 30)]);
    let grouped = done(&panel, &widgets(&["a", "b"]), Change::Group);
    assert_eq!(added(&grouped), Area::wide((2, 4), (9, 8)));
    assert_eq!(grouped.note, None);
    assert_eq!(at(&grouped.panel, "a"), (2, 5));
}

/// A selection at the top moves down one row for the title, and its labels
/// move with it.
#[test]
fn group_at_the_top_moves_the_selection_down() {
    let panel = arranging(
        &[("a", What::Knob), ("b", What::Knob)],
        r#"Panel(size: (20, 20), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "a"),
            Widget(kind: Knob, at: (6, 2), bind: "b"),
        ], labels: [Label(at: (3, 1), text: "Hi")])"#,
    );
    let mut all = widgets(&["a", "b"]);
    all.push(label(panel.panel(), "Hi"));
    let grouped = done(&panel, &all, Change::Group);
    assert_eq!(added(&grouped), Area::wide((0, 0), (9, 6)));
    assert_eq!(grouped.note, Some(ChangeNote::MovedDown(2)));
    assert_eq!(["a", "b"].map(|name| at(&grouped.panel, name)), [(0, 1), (6, 3)]);
    assert_eq!(grouped.panel.labels[0].at, (3, 2));
}

/// Group is refused with no widget, around a frame, and with the name of what
/// is in the way.
#[test]
fn group_says_why_it_cannot() {
    let panel = arranging(
        &[
            ("a", What::Knob),
            ("b", What::Knob),
            ("between", What::Knob),
            ("in", What::Knob),
        ],
        r#"Panel(size: (40, 40), widgets: [
            Widget(kind: Knob, at: (0, 10), bind: "a"),
            Widget(kind: Knob, at: (9, 10), bind: "b"),
            Widget(kind: Knob, at: (4, 10), bind: "between", caption: Some("Drive")),
            Widget(kind: Knob, at: (21, 11), bind: "in"),
        ], labels: [Label(at: (0, 30), text: "Hi")], frames: [Frame(at: (20, 10), size: (6, 6), title: Some("Amp"))])"#,
    );
    let group = |selection: &[_]| refused(&panel, selection, Change::Group);
    let amp = frame(panel.panel(), "Amp");
    assert_eq!(group(&[label(panel.panel(), "Hi")]), "Select a control");
    assert_eq!(group(&[]), "Select a control");
    assert_eq!(group(&[widget("a"), amp]), "A frame cannot hold a frame");
    assert_eq!(group(&widgets(&["a", "b"])), "Drive is in the way. Move it first.");
    assert_eq!(group(&widgets(&["in"])), "Amp is in the way. Move it first.");
    assert_eq!(group(&widgets(&["b", "in"])), "Amp is in the way. Move it first.");
}

/// What is in the way is looked for after the move down, and a selection that
/// cannot move down is refused.
#[test]
fn group_looks_after_the_move_down() {
    let panel = knobs(&[(0, 0), (0, 3)]);
    let below = refused(&panel, &widgets(&["a"]), Change::Group);
    assert_eq!(below, "b is in the way. Move it first.");
    let tall = arranging(
        &[("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [Widget(kind: Meter, at: (0, 0), bind: "m", size: Some((3, 64)))])"#,
    );
    assert_eq!(refused(&tall, &[widget("m")], Change::Group), "No room below");
}

/// Ungroup takes the frame away and keeps its widgets, and Delete on a frame
/// does too.
#[test]
fn ungroup_keeps_the_widgets() {
    let panel = arranging(
        &[("a", What::Knob)],
        r#"Panel(size: (20, 20), widgets: [Widget(kind: Knob, at: (1, 1), bind: "a")],
            labels: [Label(at: (1, 5), text: "Hi")],
            frames: [Frame(at: (0, 0), size: (6, 8), title: Some("Amp"))])"#,
    );
    let selection = [frame(panel.panel(), "Amp"), label(panel.panel(), "Hi"), widget("a")];
    let ungrouped = done(&panel, &selection, Change::Ungroup).panel;
    assert!(ungrouped.frames.is_empty());
    assert_eq!(ungrouped.labels.len(), 1);
    assert_eq!(at(&ungrouped, "a"), (1, 1));
    let deleted = done(&panel, &selection, Change::RemoveMarks).panel;
    assert!(deleted.frames.is_empty() && deleted.labels.is_empty());
    assert_eq!(at(&deleted, "a"), (1, 1));
    assert_eq!(refused(&panel, &[widget("a")], Change::Ungroup), "Select a frame");
}
