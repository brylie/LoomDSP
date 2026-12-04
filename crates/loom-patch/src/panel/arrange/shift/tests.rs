use super::super::tests::{What, arranging, at, dice, done, frame, knobs, label, refused, widget, widgets};
use super::super::{Change, Places};
use super::*;

/// A drag far longer than any pointer can make: about a million units.
const FAR: i64 = 1 << 20;

/// A drop on a free place lands there, and one on another widget at the
/// nearest free place, where the first by row, then column, wins. The other
/// stays.
#[test]
fn a_drop_on_a_widget_takes_the_nearest_free_place() {
    let panel = knobs(&[(20, 20), (0, 0)]);
    let drop = |by| at(&done(&panel, &[widget("b")], Change::Drag(by)).panel, "b");
    assert_eq!(drop((8, 9)), (8, 9));
    // Four places are three units away. The one above comes first.
    assert_eq!(drop((20, 20)), (20, 17));
    assert_eq!(drop((21, 20)), (23, 20));
    assert_eq!(drop((19, 20)), (17, 20));
    assert_eq!(drop((20, 22)), (20, 23));
    let other = done(&panel, &[widget("b")], Change::Drag((20, 20))).panel;
    assert_eq!(at(&other, "a"), (20, 20));
}

/// A drop outside the panel lands on it, nearest to where it was asked to
/// go.
#[test]
fn a_drop_outside_lands_on_the_panel() {
    let panel = knobs(&[(20, 20)]);
    let drop = |by| at(&done(&panel, &[widget("a")], Change::Drag(by)).panel, "a");
    assert_eq!(drop((-100, -5)), (0, 15));
    assert_eq!(drop((100, 100)), (61, 61));
    assert_eq!(drop((i64::MAX, i64::MIN)), (61, 0));
}

/// Nearest is counted from where the item's corner was asked to go, also for
/// a wide item that was grabbed at its right end.
#[test]
fn a_wide_item_lands_nearest_to_where_it_was_drawn() {
    let panel = arranging(
        &[("wide", What::Meter), ("k", What::Knob)],
        r#"Panel(size: (64, 64), widgets: [
            Widget(kind: Meter, at: (0, 0), bind: "wide", size: Some((30, 6))),
            Widget(kind: Knob, at: (40, 20), bind: "k"),
        ])"#,
    );
    // Asked to go to (12, 19), it ends at column 42, on the knob. It goes
    // two to the left, and not below the knob by its grabbed end.
    let drop = done(&panel, &[widget("wide")], Change::Drag((12, 19))).panel;
    assert_eq!(at(&drop, "wide"), (10, 19));
}

/// Several items keep their shape, and go to the nearest place where all
/// fit.
#[test]
fn several_items_keep_their_shape() {
    let panel = knobs(&[(0, 0), (6, 0), (6, 20)]);
    let both = widgets(&["a", "b"]);
    let moved = done(&panel, &both, Change::Drag((0, 20))).panel;
    let (a, b) = (at(&moved, "a"), at(&moved, "b"));
    assert_eq!((b.0 - a.0, b.1 - a.1), (6, 0));
    assert_eq!(a, (0, 17), "above c, and not onto it");
}

/// With no place where all fit, nothing moves.
#[test]
fn with_no_place_nothing_moves() {
    let panel = arranging(
        &[("m", What::Meter), ("n", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [
            Widget(kind: Meter, at: (0, 0), bind: "m", size: Some((64, 40))),
            Widget(kind: Meter, at: (0, 40), bind: "n", size: Some((64, 24))),
        ])"#,
    );
    // It can stay where it is, so a drag does that.
    let stays = done(&panel, &[widget("n")], Change::Drag((3, -9))).panel;
    assert_eq!(stays, *panel.panel());
    assert_eq!(
        refused(&panel, &[widget("n")], Change::Step(Way::Up, 1)),
        "No room above"
    );
}

/// A label blocks nothing and is blocked by nothing.
#[test]
fn a_label_is_in_nobodys_way() {
    let panel = arranging(
        &[("a", What::Knob)],
        r#"Panel(size: (20, 20), widgets: [Widget(kind: Knob, at: (0, 0), bind: "a")],
            labels: [Label(at: (10, 10), text: "Hi")])"#,
    );
    let on = done(&panel, &[widget("a")], Change::Drag((10, 10))).panel;
    assert_eq!(at(&on, "a"), (10, 10));
    let hi = label(panel.panel(), "Hi");
    let on = done(&panel, &[hi], Change::Drag((-9, -9))).panel;
    assert_eq!(on.labels[0].at, (1, 1));
}

/// A filter frame with a knob and a label, and a knob beside it.
fn framed() -> super::super::Arranging {
    arranging(
        &[("in", What::Knob), ("out", What::Knob)],
        r#"Panel(size: (40, 20), widgets: [
            Widget(kind: Knob, at: (1, 1), bind: "in"),
            Widget(kind: Knob, at: (20, 1), bind: "out"),
        ], labels: [Label(at: (1, 5), text: "Hi")], frames: [
            Frame(at: (0, 0), size: (8, 8), title: Some("Filter")),
            Frame(at: (30, 0), size: (8, 8), title: Some("Amp")),
        ])"#,
    )
}

/// A frame moves with its widgets and labels, also when some of them are
/// selected with it.
#[test]
fn a_frame_moves_with_what_is_in_it() {
    let panel = framed();
    let filter = frame(panel.panel(), "Filter");
    for selection in [vec![filter.clone()], vec![widget("in"), filter.clone()]] {
        let moved = done(&panel, &selection, Change::Step(Way::Down, 10)).panel;
        assert_eq!(moved.area_of(&filter, panel.items()).unwrap().y, 10);
        assert_eq!(at(&moved, "in"), (1, 11));
        assert_eq!(moved.labels[0].at, (1, 15));
        assert_eq!(at(&moved, "out"), (20, 1));
    }
}

/// A moved frame lands on no frame, and takes in no widget from outside: by
/// drag and by keys.
#[test]
fn a_moved_frame_takes_nothing_in() {
    let panel = framed();
    let filter = frame(panel.panel(), "Filter");
    let place = |change| {
        let moved = done(&panel, std::slice::from_ref(&filter), change).panel;
        let area = moved.area_of(&filter, panel.items()).unwrap();
        assert_eq!(moved.frame_of(&Area::new(at(&moved, "out"), (3, 3))), None);
        (area.x, area.y)
    };
    // Dropped around the knob: the nearest place cuts it, and its own knob is
    // beside that one.
    assert_eq!(place(Change::Drag((18, 0))), (16, 2));
    // Half over the knob is inside nothing, and stays where it was dropped.
    assert_eq!(place(Change::Drag((14, 0))), (14, 0));
    // The keys go on beyond what takes it in and beyond the other frame.
    assert_eq!(place(Change::Step(Way::Right, 16)), (22, 0));
    assert_eq!(place(Change::Step(Way::Right, 23)), (38, 0));
}

/// Two frames that overlap in a file stay, and neither goes inside the
/// other.
#[test]
fn frames_that_overlap_in_the_file_stay() {
    let panel = arranging(
        &[("a", What::Knob)],
        r#"Panel(size: (40, 20), widgets: [Widget(kind: Knob, at: (30, 0), bind: "a")], frames: [
            Frame(at: (0, 0), size: (8, 8), title: Some("One")),
            Frame(at: (6, 6), size: (4, 4), title: Some("Two")),
        ])"#,
    );
    let other = done(&panel, &[widget("a")], Change::Step(Way::Down, 1)).panel;
    assert_eq!(other.frames, panel.panel().frames);
    let two = frame(panel.panel(), "Two");
    let moved = done(&panel, std::slice::from_ref(&two), Change::Drag((-1, -1))).panel;
    assert_eq!(moved.frames.len(), 2);
    let place = moved.area_of(&two, &[]).unwrap();
    assert_eq!((place.x, place.y), (8, 5), "the nearest place beside the other");
}

/// An arrow moves one unit, goes on beyond what is in the way, and ends at
/// the edge.
#[test]
fn an_arrow_goes_on_beyond_what_is_in_the_way() {
    let panel = knobs(&[(0, 0), (3, 0), (6, 0), (0, 30)]);
    let step = |name, way, by| at(&done(&panel, &[widget(name)], Change::Step(way, by)).panel, name);
    assert_eq!(step("c", Way::Right, 1), (7, 0));
    assert_eq!(step("a", Way::Right, 1), (9, 0), "beyond b and c");
    let free = knobs(&[(0, 0), (30, 0), (20, 0)]);
    let far = done(&free, &[widget("b")], Change::Step(Way::Left, 10)).panel;
    assert_eq!(at(&far, "b"), (17, 0), "ten units, and on beyond c");
}

/// Ten units past the edge end at the edge, where the way is free, and an
/// item at the edge stays.
#[test]
fn a_step_past_the_edge_ends_at_the_edge() {
    let panel = knobs(&[(5, 58), (0, 0)]);
    let step = |way, by| at(&done(&panel, &[widget("a")], Change::Step(way, by)).panel, "a");
    assert_eq!(step(Way::Down, 10), (5, 61));
    assert_eq!(step(Way::Left, 10), (0, 58));
    assert_eq!(step(Way::Right, 100), (61, 58));
    let refuses = |way| refused(&panel, &[widget("b")], Change::Step(way, 10));
    assert_eq!(refuses(Way::Left), "No room to the left");
    assert_eq!(refuses(Way::Up), "No room above");
}

/// With the edge taken, ten units end at the furthest free place before it.
/// Against what is in the way there is none.
#[test]
fn a_long_step_goes_as_far_as_it_can() {
    let far = |panel: &super::super::Arranging, way| at(&done(panel, &[widget("a")], Change::Step(way, 10)).panel, "a");
    assert_eq!(far(&knobs(&[(8, 0), (0, 0)]), Way::Left), (3, 0));
    assert_eq!(far(&knobs(&[(5, 0), (0, 0)]), Way::Left), (3, 0));
    assert_eq!(far(&knobs(&[(50, 0), (61, 0)]), Way::Right), (58, 0));
    assert_eq!(far(&knobs(&[(0, 9), (0, 0)]), Way::Up), (0, 3));
    let against = knobs(&[(3, 0), (0, 0)]);
    for by in [1, 10] {
        let refuses = refused(&against, &[widget("a")], Change::Step(Way::Left, by));
        assert_eq!(refuses, "No room to the left");
    }
    // A step of ten that does not reach the edge, and finds nothing beyond.
    let rows = arranging(
        &[("a", What::Knob), ("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "a"),
            Widget(kind: Meter, at: (8, 0), bind: "m", size: Some((56, 6))),
        ])"#,
    );
    assert_eq!(far(&rows, Way::Right), (5, 0));
}

/// One step of a drag on a panel with as much on it as there can be looks at
/// few things.
#[test]
fn a_drag_on_a_full_panel_looks_at_few_things() {
    let items: Vec<(String, What)> = (0..682).map(|i| (format!("l{i}"), What::Light)).collect();
    let light = |i: i64| (3 * (i % 21), 2 * (i / 21));
    let lights: String = (0..651)
        .map(|i| format!("Widget(kind: Light, at: {:?}, bind: \"l{i}\"),", light(i)))
        .collect();
    let frames: String = (0..256)
        .map(|i| format!("Frame(at: ({}, {}), size: (4, 4)),", 4 * (i % 16), 4 * (i / 16)))
        .collect();
    let text = format!("Panel(size: (64, 64), widgets: [{lights}], frames: [{frames}])");
    let panel: super::super::DesignedPanel = ron::from_str(&text).unwrap();
    let panel = super::super::Arranging::new(Some(&panel), super::super::tests::facts(&items[..651]));
    let now = Places::of(panel.panel(), panel.items());
    let selected = (0..256).map(Part::Frame).collect();
    let (_, looked) = Moving::of(&now, &selected).unwrap().corners_counted(&now);
    assert!(looked < 12_000_000, "{looked}");
}

/// The nearest place is the nearest of all places, and everything is free
/// there, on panels of every kind.
#[test]
fn the_nearest_place_is_the_nearest_of_all() {
    let mut seed = 3;
    for _ in 0..30 {
        let places: Vec<(i64, i64)> = (0..20)
            .map(|_| (4 * dice(&mut seed, 6), 4 * dice(&mut seed, 6)))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let panel = knobs(&places);
        let now = Places::of(panel.panel(), panel.items());
        let selected = BTreeSet::from([Part::Widget(0), Part::Widget(1)]);
        let moving = Moving::of(&now, &selected).unwrap();
        let corners = moving.corners(&now);
        let fits = |at| {
            let then = moving.put(&now, at);
            let area = |index: usize| then.widgets[index];
            (0..2).all(|index| {
                let clear = (2..then.widgets.len()).all(|other| !area(other).overlaps(&area(index)));
                area(index).fits() && clear
            })
        };
        let wanted = (dice(&mut seed, 80) - 8, dice(&mut seed, 80) - 8);
        let mut best: Option<(i64, (i64, i64))> = None;
        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(corners.has((x, y)), fits((x, y)), "at {x}, {y}");
                let far = (x - wanted.0).pow(2) + (y - wanted.1).pow(2);
                if fits((x, y)) && best.is_none_or(|(least, _)| far < least) {
                    best = Some((far, (x, y)));
                }
            }
        }
        let wanted = (i128::from(wanted.0), i128::from(wanted.1));
        assert_eq!(corners.nearest(wanted), best.map(|(_, at)| at));
    }
}

/// A drag far past the panel keeps its direction: twice as far right as
/// down lands where that line meets the free places, not on a diagonal.
#[test]
fn a_very_long_drag_keeps_its_direction() {
    let panel = arranging(
        &[("k", What::Knob), ("m", What::Meter)],
        r#"Panel(size: (64, 64), widgets: [
            Widget(kind: Knob, at: (0, 0), bind: "k"),
            Widget(kind: Meter, at: (60, 58), bind: "m", size: Some((4, 6))),
        ])"#,
    );
    let drop = done(&panel, &[widget("k")], Change::Drag((4 * FAR, 2 * FAR))).panel;
    assert_eq!(at(&drop, "k"), (61, 55));
    // Not two to one: the place is nearest to the whole corner asked for,
    // not to a shortened one, which would give (61, 55) again.
    let drop = done(&panel, &[widget("k")], Change::Drag((2 * FAR, 1_398_130))).panel;
    assert_eq!(at(&drop, "k"), (57, 61));
    // The longest drag of all neither overflows nor loses its way.
    let drop = done(&panel, &[widget("k")], Change::Drag((i64::MAX, i64::MIN))).panel;
    assert_eq!(at(&drop, "k"), (61, 0));
}

/// A step of any size stops at the edge, and never overflows.
#[test]
fn a_huge_step_stops_at_the_edge() {
    let panel = knobs(&[(5, 5), (0, 0)]);
    let step = |way| at(&done(&panel, &[widget("a")], Change::Step(way, i64::MAX)).panel, "a");
    assert_eq!(step(Way::Right), (61, 5));
    assert_eq!(step(Way::Down), (5, 61));
    assert_eq!(step(Way::Left), (0, 5));
    assert_eq!(step(Way::Up), (5, 0));
}
