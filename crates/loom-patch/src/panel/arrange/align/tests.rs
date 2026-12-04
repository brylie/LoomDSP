use super::super::Change;
use super::super::tests::{What, arranging, at, done, frame, knobs, refused, widget, widgets};
use super::*;
use crate::panel::DesignedPanel;

/// A knob, a light, and a meter, in rows and in columns of their own.
fn steps() -> super::super::Arranging {
    arranging(
        &[("k", What::Knob), ("l", What::Light), ("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [
            Widget(kind: Knob, at: (2, 1), bind: "k"),
            Widget(kind: Light, at: (10, 10), bind: "l"),
            Widget(kind: Meter, at: (20, 20), bind: "m", size: Some((8, 9))),
        ])"#,
    )
}

/// The corners of the three.
fn places(panel: &DesignedPanel) -> [(i64, i64); 3] {
    ["k", "l", "m"].map(|name| at(panel, name))
}

/// Each Align gives the items one edge, or one centre, of them all. A centre
/// between two units takes the one to the left, or above.
#[test]
fn each_align_lines_the_items_up() {
    let panel = steps();
    let all = widgets(&["k", "l", "m"]);
    let aligned = |edge| places(&done(&panel, &all, Change::Align(edge)).panel);
    // Around all: columns 2 to 28, rows 1 to 29.
    assert_eq!(aligned(Edge::Left), [(2, 1), (2, 10), (2, 20)]);
    assert_eq!(aligned(Edge::Right), [(25, 1), (25, 10), (20, 20)]);
    assert_eq!(aligned(Edge::Centre), [(13, 1), (13, 10), (11, 20)]);
    assert_eq!(aligned(Edge::Top), [(2, 1), (10, 1), (20, 1)]);
    assert_eq!(aligned(Edge::Bottom), [(2, 26), (10, 27), (20, 20)]);
    assert_eq!(aligned(Edge::Middle), [(2, 13), (10, 14), (20, 10)]);
}

/// Three knobs in different rows get one column.
#[test]
fn align_left_gives_three_rows_one_column() {
    let panel = knobs(&[(5, 0), (1, 4), (9, 8)]);
    let aligned = done(&panel, &widgets(&["a", "b", "c"]), Change::Align(Edge::Left)).panel;
    assert_eq!(["a", "b", "c"].map(|name| at(&aligned, name).0), [1; 3]);
}

/// Align is refused where widgets would overlap, with each other or with one
/// that is not selected, and says what to do.
#[test]
fn align_refuses_an_overlap() {
    let panel = knobs(&[(0, 0), (6, 1), (0, 20), (20, 2), (20, 30)]);
    let row = widgets(&["a", "b"]);
    let refuses = |selection: &[_], edge| refused(&panel, selection, Change::Align(edge));
    let rows = "These would overlap. Align them one row at a time.";
    for edge in [Edge::Left, Edge::Right, Edge::Centre] {
        assert_eq!(refuses(&row, edge), rows);
    }
    let column = widgets(&["a", "c"]);
    let columns = "These would overlap. Align them one column at a time.";
    for edge in [Edge::Top, Edge::Bottom, Edge::Middle] {
        assert_eq!(refuses(&column, edge), columns);
    }
    // A knob that is not selected is where e would go.
    let blocked = knobs(&[(0, 0), (20, 30), (20, 1)]);
    let refuses = refused(&blocked, &widgets(&["a", "b"]), Change::Align(Edge::Top));
    assert_eq!(refuses, columns);
    assert_eq!(
        refused(&panel, &widgets(&["a"]), Change::Align(Edge::Left)),
        "Select two or more items"
    );
}

/// A frame with its knob, a knob of its own, and one further down.
fn framed() -> super::super::Arranging {
    arranging(
        &[("in", What::Knob), ("out", What::Knob), ("low", What::Knob)],
        r#"Panel(size: (40, 30), widgets: [
            Widget(kind: Knob, at: (5, 2), bind: "in"),
            Widget(kind: Knob, at: (20, 3), bind: "out"),
            Widget(kind: Knob, at: (1, 20), bind: "low"),
        ], frames: [Frame(at: (4, 0), size: (8, 10), title: Some("Filter"))])"#,
    )
}

/// A frame aligns with what is in it, as one item, also when a widget in it
/// is selected too.
#[test]
fn a_frame_aligns_as_one() {
    let panel = framed();
    let filter = frame(panel.panel(), "Filter");
    let selection = [filter.clone(), widget("in"), widget("low")];
    let aligned = done(&panel, &selection, Change::Align(Edge::Left)).panel;
    assert_eq!(aligned.frames[0].at, (1, 0));
    assert_eq!(at(&aligned, "in"), (2, 2));
    assert_eq!(at(&aligned, "low"), (1, 20));
    // The frame and its own knob are one item, and one is not enough.
    let one = refused(&panel, &[filter, widget("in")], Change::Align(Edge::Left));
    assert_eq!(one, "Select two or more items");
}

/// No Align puts a widget into a frame: not the frame around it, and not the
/// widget into it.
#[test]
fn align_puts_nothing_into_a_frame() {
    let panel = framed();
    let filter = frame(panel.panel(), "Filter");
    let rows = "These would overlap. Align them one row at a time.";
    let taken = refused(&panel, &[filter.clone(), widget("out")], Change::Align(Edge::Centre));
    assert_eq!(taken, rows, "the two would meet halfway");
    let into = arranging(
        &[("a", What::Knob), ("b", What::Knob)],
        r#"Panel(size: (40, 30), widgets: [
            Widget(kind: Knob, at: (5, 20), bind: "a"),
            Widget(kind: Knob, at: (20, 3), bind: "b"),
        ], frames: [Frame(at: (4, 0), size: (8, 10), title: Some("Filter"))])"#,
    );
    let taken = refused(&into, &widgets(&["a", "b"]), Change::Align(Edge::Left));
    assert_eq!(taken, rows, "the frame was not selected");
}

/// Distribute gives equal gaps, to one unit, the larger first, each way. The
/// first and the last stay, and the order is that of their edges.
#[test]
fn distribute_makes_the_gaps_equal() {
    // Between column 0 and column 25 are 25 - 4 * 3 = 13 free columns, in
    // three gaps: 5, 4, and 4.
    let across = knobs(&[(0, 0), (22, 0), (4, 10), (8, 20)]);
    let all = widgets(&["d", "c", "b", "a"]);
    let done_across = done(&across, &all, Change::Distribute(Line::Horizontal)).panel;
    let columns = ["a", "c", "d", "b"].map(|name| at(&done_across, name).0);
    assert_eq!(columns, [0, 8, 15, 22]);
    let down = knobs(&[(0, 0), (0, 22), (10, 4), (20, 8)]);
    let done_down = done(&down, &all, Change::Distribute(Line::Vertical)).panel;
    let rows = ["a", "c", "d", "b"].map(|name| at(&done_down, name).1);
    assert_eq!(rows, [0, 8, 15, 22]);
}

/// Items that start at one column go in reading order.
#[test]
fn distribute_keeps_equals_in_reading_order() {
    let panel = knobs(&[(0, 0), (5, 20), (5, 10), (30, 0)]);
    let spread = done(
        &panel,
        &widgets(&["a", "b", "c", "d"]),
        Change::Distribute(Line::Horizontal),
    );
    let columns = ["a", "c", "b", "d"].map(|name| at(&spread.panel, name).0);
    assert_eq!(columns, [0, 10, 20, 30]);
}

/// Distribute is refused with less than no room, with what is in the way by
/// its name, and with too few items.
#[test]
fn distribute_refuses() {
    let spread = |panel: &super::super::Arranging, names: &[&str]| {
        refused(panel, &widgets(names), Change::Distribute(Line::Horizontal))
    };
    let tight = knobs(&[(0, 0), (1, 10), (4, 20)]);
    assert_eq!(
        spread(&tight, &["a", "b", "c"]),
        "Not enough room to distribute. Move the first and last apart, or select fewer."
    );
    assert_eq!(spread(&tight, &["a", "b"]), "Select three or more items");
    let blocked = knobs(&[(0, 0), (4, 0), (20, 0), (10, 1)]);
    assert_eq!(spread(&blocked, &["a", "b", "c"]), "d is in the way. Move it first.");
}

/// Distribute takes no widget into a frame, and says which frame, or which
/// widget, is in the way.
#[test]
fn distribute_puts_nothing_into_a_frame() {
    let panel = arranging(
        &[("a", What::Knob), ("b", What::Knob), ("c", What::Knob)],
        r#"Panel(size: (40, 30), widgets: [
            Widget(kind: Knob, at: (0, 3), bind: "a"),
            Widget(kind: Knob, at: (3, 3), bind: "b"),
            Widget(kind: Knob, at: (20, 3), bind: "c"),
        ], frames: [Frame(at: (8, 0), size: (8, 10))])"#,
    );
    let all = widgets(&["a", "b", "c"]);
    assert_eq!(
        refused(&panel, &all, Change::Distribute(Line::Horizontal)),
        "A frame is in the way. Move it first."
    );
}
