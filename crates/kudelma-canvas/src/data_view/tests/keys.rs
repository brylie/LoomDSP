//! Tests for a step grid's keys layout: where its keys are, and the root's
//! bar (panel-widgets.md, Step grid, Layouts, Keys).

use super::*;
use crate::data_view::keys::{KEYS_UNITS, passed};

/// One gate lane as the keys of an octave.
fn keys() -> GridView {
    GridView {
        layout: GridLayout::Keys,
        lanes: vec![lane("Scale", LaneForm::Gates)],
        across: 12,
        steps: 12,
        larger: false,
        notes: crate::NoteSet::Rooted,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    }
}

/// The 12 keys, all off, with `root` marked.
fn key_data(root: Option<usize>) -> GridData {
    GridData {
        lanes: vec![vec![GridCell::new(false, 0.0); 12]],
        notes: Some(GridNotes {
            names: Vec::new(),
            numbered: false,
            root,
            name: String::new(),
        }),
        ..GridData::default()
    }
}

/// Every key is a whole rectangle of at least 24 px each way that no other
/// key lies over, inside the layout's 14 by 7 units, and is found anywhere
/// in it. The keys rise from left to right in pitch order.
#[test]
fn every_key_is_a_whole_target_in_pitch_order() {
    let (view, data) = (keys(), key_data(None));
    let place = GridPlace::new(Point::new(40.0, 25.0), 0);
    let room = Rect::new(
        place.origin,
        Size::new(f32::from(KEYS_UNITS.0) * GRID, f32::from(KEYS_UNITS.1) * GRID),
    );
    let rects: Vec<Rect> = (0..12).map(|key| view.cell_rect(place, 0, key)).collect();
    for (key, rect) in rects.iter().enumerate() {
        assert!(rect.width >= 24.0 && rect.height >= 24.0, "{key}: {rect:?}");
        assert!(rect.x >= room.x && rect.x + rect.width <= room.x + room.width, "{key}");
        assert!(rect.y >= room.y + GRID, "{key}: a row of marks over the keys");
        assert!(
            rect.y + rect.height <= room.y + room.height - GRID,
            "{key}: and under them"
        );
        for corner in [(0.5, 0.5), (rect.width - 0.5, 0.5), (0.5, rect.height - 0.5)] {
            let at = Point::new(rect.x + corner.0, rect.y + corner.1);
            assert_eq!(view.cell_at(place, &data, at), Some((0, key)));
        }
        let over = rects[..key].iter().any(|other| {
            let across = rect.x < other.x + other.width && other.x < rect.x + rect.width;
            across && rect.y < other.y + other.height && other.y < rect.y + rect.height
        });
        assert!(!over, "{key} lies over another key");
        if key > 0 {
            assert!(
                rect.center_x() > rects[key - 1].center_x(),
                "{key} is right of the one before"
            );
        }
    }
    assert_eq!(view.cell_at(place, &data, Point::new(room.x + 1.0, room.y + 1.0)), None);
    assert_eq!(view.beside(place, room.x - 50.0), 0, "it never scrolls");
    assert_eq!(view.size(), (14, 8), "with the caption's row");
    assert_eq!(view.enlarged().larger_size(), Some(room.size()));
}

/// The root's bar is on the outer side of its key, over an upper one and
/// under a lower one, its gap away, inside the grid's rows of marks, and it is
/// there when the root is off.
#[test]
fn the_root_s_bar_is_on_the_key_s_outer_side() {
    let view = keys();
    let place = GridPlace::new(Point::ORIGIN, 0);
    let bars = |root| {
        let with = grid_picture(&view, &key_data(root), place, &DARK).shapes;
        with.last().map(|shape| (with.len(), shape.rect()))
    };
    let plain = bars(None).unwrap().0;
    for root in 0..12 {
        let (count, [x, y, width, height]) = bars(Some(root)).unwrap();
        assert_eq!(count, plain + 1, "one bar");
        let drawn = view.cell_rect(place, 0, root).expand(-DARK.canvas.controls.cell_inset);
        assert_eq!([width, height], DARK.canvas.controls.root_bar);
        assert!((x + width / 2.0 - drawn.center_x()).abs() < 1e-3);
        let gap = if [1, 3, 6, 8, 10].contains(&root) {
            drawn.y - (y + height)
        } else {
            y - (drawn.y + drawn.height)
        };
        assert!((gap - DARK.canvas.controls.root_bar_gap).abs() < 1e-3, "{root}: {gap}");
        assert!(y >= 0.0 && y + height <= f32::from(KEYS_UNITS.1) * GRID, "{root}");
    }
}

/// A drag takes the keys under its way and no others: along the lower row
/// it takes no upper key, and a fast one skips none.
#[test]
fn a_drag_passes_the_keys_under_its_way() {
    let view = keys();
    let place = GridPlace::new(Point::ORIGIN, 0);
    let at = |key| view.cell_rect(place, 0, key).center();
    assert_eq!(passed(&view, place, at(0), at(11)), [0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(passed(&view, place, at(3), at(1)), [3, 1]);
    assert_eq!(passed(&view, place, at(1), at(2)), [1, 2]);
    assert_eq!(
        passed(&view, place, Point::new(-90.0, -90.0), Point::new(-80.0, -90.0)),
        []
    );
}

/// A tuning of `steps` steps, not 12, as a tile draws it, and its cells.
fn note_row(steps: u8, root: Option<usize>) -> (GridView, GridData) {
    let view = GridView {
        layout: GridLayout::NoteRow,
        across: steps.min(crate::NOTES_ACROSS),
        steps,
        scrolls: steps > crate::NOTES_ACROSS,
        ..keys()
    };
    let mut data = key_data(root);
    data.lanes = vec![vec![GridCell::new(false, 0.0); usize::from(steps)]];
    (view, data)
}

/// A row of notes takes the keys' room at every number of notes: 7 whole
/// targets in view and a scrollbar, or fewer with none, in the middle.
#[test]
fn a_row_of_notes_is_as_large_as_the_keys() {
    let origin = Point::new(40.0, 25.0);
    let room = Size::new(f32::from(KEYS_UNITS.0) * GRID, f32::from(KEYS_UNITS.1) * GRID);
    for steps in [1, 5, 7, 19, 41, 64] {
        let (view, data) = note_row(steps, None);
        assert_eq!(view.size(), keys().size(), "{steps}");
        let last = view.last_first(&data);
        for first in [0, last] {
            let place = GridPlace::new(origin, first);
            let shown = view.in_view(place, &data, 0);
            assert_eq!(shown.len(), usize::from(steps.min(7)), "{steps}");
            let rects: Vec<Rect> = shown.clone().map(|step| view.cell_rect(place, 0, step)).collect();
            for (step, rect) in shown.zip(&rects) {
                assert_eq!(rect.size(), Size::new(2.0 * GRID, 2.0 * GRID));
                assert_eq!(view.cell_at(place, &data, rect.center()), Some((0, step)));
            }
            let (left, right) = (rects[0].x, rects[rects.len() - 1].x + 2.0 * GRID);
            assert!(left >= origin.x && right <= origin.x + room.width);
            assert_eq!(left - origin.x, origin.x + room.width - right, "{steps}: in the middle");
        }
        let bar = view.bar_parts(GridPlace::new(origin, 0), &data, 8.0, 20.0);
        assert_eq!(bar.is_some(), steps > 7, "{steps}");
        if let Some(bar) = bar {
            assert_eq!(bar.row.x, origin.x);
            assert_eq!(bar.row.width, room.width);
            assert_eq!(bar.row.y + bar.row.height, origin.y + room.height);
        }
    }
}

/// In the row the root's bar stands under its cell, 6 px away and over the
/// scrollbar, and goes out of view with its cell.
#[test]
fn a_row_s_root_bar_is_under_its_cell() {
    let style = &kudelma_style::DARK;
    let controls = &style.canvas.controls;
    let (view, data) = note_row(19, Some(4));
    let bars = |first: usize| {
        let picture = grid_picture(&view, &data, GridPlace::new(Point::ORIGIN, first), style);
        let [width, height] = controls.root_bar;
        let bars = (picture.shapes.iter())
            .map(|shape| shape.rect())
            .map(|[x, y, width, height]| Rect::new(Point::new(x, y), Size::new(width, height)));
        bars.filter(|rect| rect.width == width && rect.height == height)
            .collect::<Vec<_>>()
    };
    let shown = bars(0);
    assert_eq!(shown.len(), 1);
    let cell = view
        .cell_rect(GridPlace::new(Point::ORIGIN, 0), 0, 4)
        .expand(-controls.cell_inset);
    assert_eq!(shown[0].y, cell.y + cell.height + controls.root_bar_gap);
    assert_eq!(shown[0].center_x(), cell.center_x());
    let scrollbar = view.bar_row(Point::ORIGIN).expect("a scrollbar");
    assert!(shown[0].y + shown[0].height <= scrollbar.y);
    assert!(bars(5).is_empty(), "note 4 is out of view");
}

/// The larger view of a tuning is a ring up to 32 notes, and blocks of 16
/// above that, with every note of the tuning and no more.
#[test]
fn a_tuning_s_larger_view_is_a_ring_or_blocks() {
    for (steps, layout) in [
        (5, GridLayout::Ring),
        (31, GridLayout::Ring),
        (32, GridLayout::Ring),
        (33, GridLayout::Rows),
        (53, GridLayout::Rows),
    ] {
        let view = note_row(steps, None).0.enlarged();
        assert_eq!((view.layout, view.across), (layout, steps));
        assert!(!view.scrolls);
    }
    assert_eq!(keys().enlarged().layout, GridLayout::Keys);
}

/// A ring with a root has room for its bar between the cells and the step
/// numbers, and one with none is as large as a ring of steps.
#[test]
fn a_ring_has_room_for_a_root_only_where_it_can_have_one() {
    let style = &kudelma_style::DARK;
    let controls = &style.canvas.controls;
    let rooted = note_row(19, Some(4)).0.enlarged();
    let plain = GridView {
        notes: crate::NoteSet::Plain,
        ..rooted.clone()
    };
    let steps = GridView {
        notes: crate::NoteSet::No,
        ..rooted.clone()
    };
    let out = |view: &GridView| {
        let (centre, number) = (view.ring_centre(Point::ORIGIN), view.number_at(Point::ORIGIN, 0));
        centre.y - number.y
    };
    assert_eq!(out(&plain), out(&steps));
    assert_eq!(plain.larger_size(), steps.larger_size());
    assert!(out(&rooted) > out(&steps), "room for the bar");
    let data = note_row(19, Some(4)).1;
    let picture = grid_picture(&rooted, &data, GridPlace::new(Point::ORIGIN, 0), style);
    let without = grid_picture(&rooted, &note_row(19, None).1, GridPlace::new(Point::ORIGIN, 0), style);
    assert_eq!(picture.arcs.len(), without.arcs.len() + 1, "one bar");
    let reach = rooted.sector(Point::ORIGIN, 0, 4, 0.0).outer + controls.root_bar_gap + controls.root_bar[1];
    assert!(reach <= rooted.ring_centre(Point::ORIGIN).x, "inside the square");
    assert!(reach <= out(&rooted) - GRID * 0.5, "clear of the numbers");
}

/// A step counts from 1, and a note of a tuning from 0, as Root does.
#[test]
fn notes_count_from_0_and_steps_from_1() {
    let (view, data) = note_row(19, None);
    assert_eq!((view.number(0), view.number(18)), (0, 18));
    assert_eq!((data.number(0), data.number(18)), (0, 18));
    assert_eq!(GridData::default().number(0), 1);
    let steps = GridView {
        notes: crate::NoteSet::No,
        ..view
    };
    assert_eq!(steps.number(0), 1);
}
