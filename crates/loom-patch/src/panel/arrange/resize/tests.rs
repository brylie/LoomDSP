use super::super::tests::{What, arranging, done, frame, knobs, label, refused, widget, widgets};
use super::super::{Change, PanelPart};
use super::*;

/// A meter with a knob to its right and one below, and room around.
fn meter() -> Arranging {
    arranging(
        &[("m", What::Meter), ("right", What::Knob), ("below", What::Knob)],
        r#"Panel(size: (40, 40), widgets: [
            Widget(kind: Meter, at: (0, 0), bind: "m", size: Some((6, 8))),
            Widget(kind: Knob, at: (12, 2), bind: "right"),
            Widget(kind: Knob, at: (2, 20), bind: "below"),
        ])"#,
    )
}

/// The size of `part`.
fn size(panel: &DesignedPanel, part: &PanelPart, items: &[crate::PanelItem]) -> (i64, i64) {
    let area = panel.area_of(part, items).unwrap();
    (area.w, area.h)
}

/// A grip makes the width as large as it can go, then the height, and stops
/// at what is in the way. It never makes a widget smaller than its own size.
#[test]
fn a_grip_stops_at_what_is_in_the_way() {
    let panel = meter();
    let drawn = |by| {
        let drawn = done(&panel, &[widget("m")], Change::Resize(by)).panel;
        size(&drawn, &widget("m"), panel.items())
    };
    assert_eq!(drawn((2, 3)), (8, 11));
    assert_eq!(drawn((20, 0)), (12, 8), "at the right knob");
    assert_eq!(drawn((20, 20)), (12, 20), "at the knob below too");
    assert_eq!(drawn((-20, -20)), (3, 6), "its own size");
    // Shorter first would go past the knob at the right: the width goes
    // first, so it does not.
    let low = drawn((20, -20));
    assert_eq!(low, (12, 6));
    let alone = arranging(
        &[("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [Widget(kind: Meter, at: (50, 50), bind: "m")])"#,
    );
    let most = done(&alone, &[widget("m")], Change::Resize((i64::MAX, 100))).panel;
    assert_eq!(size(&most, &widget("m"), alone.items()), (14, 14), "at the edge");
}

/// The keys change one unit, and say why they cannot.
#[test]
fn the_keys_resize_one_unit_or_say_why_not() {
    let panel = meter();
    let keyed = |way| {
        let keyed = done(&panel, &[widget("m")], Change::Grow(way)).panel;
        size(&keyed, &widget("m"), panel.items())
    };
    assert_eq!(keyed(Way::Right), (7, 8));
    assert_eq!(keyed(Way::Left), (5, 8));
    assert_eq!(keyed(Way::Down), (6, 9));
    assert_eq!(keyed(Way::Up), (6, 7));
    let grow = |panel: &Arranging, names: &[&str], way| refused(panel, &widgets(names), Change::Grow(way));
    assert_eq!(grow(&panel, &["right"], Way::Right), "right has one size.");
    assert_eq!(
        grow(&panel, &["m", "right"], Way::Right),
        "Select one control or frame that can grow"
    );
    let tight = arranging(
        &[("m", What::Meter), ("k", What::Knob)],
        r#"Panel(size: (64, 64), widgets: [
            Widget(kind: Meter, at: (0, 58), bind: "m"),
            Widget(kind: Knob, at: (3, 58), bind: "k", caption: Some("Cutoff")),
        ])"#,
    );
    assert_eq!(grow(&tight, &["m"], Way::Right), "Cannot resize: Cutoff is in the way.");
    assert_eq!(grow(&tight, &["m"], Way::Down), "No room below");
    assert_eq!(grow(&tight, &["m"], Way::Left), "Already at its smallest size.");
    assert_eq!(grow(&tight, &["m"], Way::Up), "Already at its smallest size.");
}

/// A label has one size.
#[test]
fn a_label_has_one_size() {
    let panel = arranging(&[], r#"Panel(size: (12, 12), labels: [Label(at: (0, 0), text: "Hi")])"#);
    let hi = label(panel.panel(), "Hi");
    assert_eq!(refused(&panel, &[hi], Change::Grow(Way::Right)), "Hi has one size.");
}

/// What a frame took in is counted from where many changes began: two
/// widgets taken in one at a time are two, and one taken in and left out
/// again is none.
#[test]
fn took_in_counts_from_the_start() {
    let panel = arranging(
        &[("in", What::Knob), ("near", What::Knob), ("far", What::Knob)],
        r#"Panel(size: (40, 20), widgets: [
            Widget(kind: Knob, at: (1, 1), bind: "in"),
            Widget(kind: Knob, at: (6, 1), bind: "near"),
            Widget(kind: Knob, at: (10, 1), bind: "far"),
        ], frames: [
            Frame(at: (0, 0), size: (5, 5), title: Some("Filter")),
        ])"#,
    );
    let filter = frame(panel.panel(), "Filter");
    let PanelPart::Frame(key) = filter else { unreachable!() };
    let drawn = |by| done(&panel, std::slice::from_ref(&filter), Change::Resize(by)).panel;
    assert_eq!(panel.took_in(&drawn((4, 0)), key), 1);
    assert_eq!(panel.took_in(&drawn((9, 0)), key), 2);
    assert_eq!(panel.took_in(&drawn((0, 0)), key), 0);
    assert_eq!(panel.took_in(&drawn((-40, -40)), key), 0, "it lets go of what it held");
}

/// A frame stops at another frame, is at least 2 by 2, and says how many more
/// widgets it holds. A widget left outside stays where it is.
#[test]
fn a_frame_takes_in_what_it_is_drawn_around() {
    let panel = arranging(
        &[("in", What::Knob), ("near", What::Knob), ("far", What::Knob)],
        r#"Panel(size: (40, 20), widgets: [
            Widget(kind: Knob, at: (1, 1), bind: "in"),
            Widget(kind: Knob, at: (6, 1), bind: "near"),
            Widget(kind: Knob, at: (10, 1), bind: "far"),
        ], frames: [
            Frame(at: (0, 0), size: (5, 5), title: Some("Filter")),
            Frame(at: (20, 2), size: (5, 5), title: Some("Amp")),
        ])"#,
    );
    let filter = frame(panel.panel(), "Filter");
    let PanelPart::Frame(key) = filter else { unreachable!() };
    let drawn = |by| {
        let drawn = done(&panel, std::slice::from_ref(&filter), Change::Resize(by));
        (size(&drawn.panel, &filter, panel.items()), drawn.note)
    };
    assert_eq!(drawn((3, 0)), ((8, 5), None), "half of it is not inside");
    assert_eq!(drawn((4, 0)), ((9, 5), Some(ChangeNote::TookIn(key, 1))));
    assert_eq!(drawn((40, 0)), ((20, 5), Some(ChangeNote::TookIn(key, 2))));
    assert_eq!(drawn((-40, -40)), ((2, 2), None));
    let small = done(&panel, std::slice::from_ref(&filter), Change::Resize((-40, -40))).panel;
    assert_eq!(small.widget("in").unwrap().at, (1, 1));
    let wide = done(&panel, std::slice::from_ref(&filter), Change::Resize((15, 0))).panel;
    let keys = [Change::Grow(Way::Right)].map(|change| {
        let again = Arranging::new(Some(&wide), panel.items().to_vec());
        refused(&again, std::slice::from_ref(&filter), change)
    });
    assert_eq!(keys, ["Cannot resize: Amp is in the way."]);
}

/// Frames that overlap in the file do not stop each other, and neither goes
/// around the other.
#[test]
fn frames_that_overlap_in_the_file_do_not_nest() {
    let panel = arranging(
        &[],
        r#"Panel(size: (40, 20), frames: [
            Frame(at: (0, 0), size: (8, 8), title: Some("One")),
            Frame(at: (6, 6), size: (4, 4), title: Some("Two")),
        ])"#,
    );
    let one = frame(panel.panel(), "One");
    let drawn = done(&panel, std::slice::from_ref(&one), Change::Resize((20, 20))).panel;
    assert_eq!(drawn.frames.len(), 2);
    assert_eq!(size(&drawn, &one, &[]), (28, 9));
}

/// The panel goes from what its items need to 64 by 64, and says when it can
/// go no further.
#[test]
fn the_panel_is_as_large_as_its_grip_was_drawn() {
    let panel = knobs(&[(0, 0), (12, 9)]);
    let drawn = |by| done(&panel, &[], Change::ResizePanel(by)).panel.size;
    assert_eq!(drawn((-4, -5)), (60, 59));
    assert_eq!(drawn((-100, i64::MIN)), (15, 12), "its items");
    assert_eq!(drawn((i64::MAX, 100)), (64, 64));
    let grow = |panel: &Arranging, way| done(panel, &[], Change::GrowPanel(way)).panel.size;
    assert_eq!(grow(&panel, Way::Left), (63, 64));
    assert_eq!(grow(&panel, Way::Up), (64, 63));
    assert_eq!(
        refused(&panel, &[], Change::GrowPanel(Way::Right)),
        "No room to the right"
    );
    assert_eq!(refused(&panel, &[], Change::GrowPanel(Way::Down)), "No room below");
    let small = arranging(
        &[("a", What::Knob)],
        r#"Panel(size: (3, 3), widgets: [Widget(kind: Knob, at: (0, 0), bind: "a")])"#,
    );
    let still = done(&small, &[], Change::ResizePanel((0, 0))).panel;
    assert_eq!(still, *small.panel(), "a grip that was not drawn changes nothing");
    let least = "Already at its smallest size.";
    assert_eq!(refused(&small, &[], Change::GrowPanel(Way::Left)), least);
    assert_eq!(refused(&small, &[], Change::GrowPanel(Way::Up)), least);
    // A tile is never narrower than 10, so the first step wider is to 11.
    assert_eq!(grow(&small, Way::Right), (11, 3));
    assert_eq!(grow(&small, Way::Down), (10, 4));
}

/// A panel saved smaller than it is shown keeps its saved size when the
/// grip is drawn smaller still: what is shown does not change, so nothing
/// is changed. Drawn larger, it takes the new size.
#[test]
fn a_grip_that_cannot_shrink_the_panel_changes_nothing() {
    let small = arranging(
        &[("a", What::Knob)],
        r#"Panel(size: (3, 3), widgets: [Widget(kind: Knob, at: (0, 0), bind: "a")])"#,
    );
    let drawn = |by| done(&small, &[], Change::ResizePanel(by)).panel;
    assert_eq!(drawn((-1, 0)), *small.panel(), "shown at 10 by 3, it stays");
    assert_eq!(drawn((-1, -1)), *small.panel());
    assert_eq!(drawn((1, 0)).size, (11, 3));
}
