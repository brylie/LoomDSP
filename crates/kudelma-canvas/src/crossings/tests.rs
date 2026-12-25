//! Tests of the crossing grid's layout and shapes.

use super::*;
use kudelma_style::DARK;

/// A 4 × 4 grid, as the Matrix has.
fn matrix() -> CrossingsView {
    let names = |word: &str| (1..=4).map(|n| format!("{word} {n}")).collect::<Vec<_>>();
    CrossingsView {
        size: (12, 10),
        rows: names("In"),
        columns: names("Out"),
        names: (0..16).map(|n| format!("crossing {n}")).collect(),
        on_surface: false,
    }
}

/// The widget's area at the origin, from its size in grid units.
fn area(view: &CrossingsView) -> Rect {
    Rect::new(
        Point::new(0.0, 0.0),
        Size::new(f32::from(view.size.0) * GRID, f32::from(view.size.1) * GRID),
    )
}

/// Every cell lies inside the widget, right of the row headings and under
/// the column headings, and no two cells touch.
#[test]
fn the_cells_fit_beside_the_headings() {
    let view = matrix();
    let rect = area(&view);
    let headings = Point::new(f32::from(HEADING_COLUMNS) * GRID, f32::from(HEADING_ROWS) * GRID);
    for cell in 0..view.cells() {
        let at = place_rect(rect, &view, cell, &DARK);
        assert!(at.x >= headings.x && at.y >= headings.y, "cell {cell} at {at:?}");
        assert!(
            at.x + at.width <= rect.width && at.y + at.height <= rect.height,
            "cell {cell} at {at:?}"
        );
        assert_eq!(at.width, DARK.canvas.controls.crossing_cell);
    }
    let first = place_rect(rect, &view, 0, &DARK);
    let next = place_rect(rect, &view, 1, &DARK);
    assert_eq!(
        next.x - first.x,
        DARK.canvas.controls.crossing_cell + DARK.canvas.controls.crossing_gap
    );
}

/// A press at a cell's centre finds that cell, and a press in the gap
/// between two cells finds none.
#[test]
fn a_press_finds_the_cell_under_it() {
    let view = matrix();
    let rect = area(&view);
    for cell in 0..view.cells() {
        assert_eq!(
            cell_at(rect, &view, place_rect(rect, &view, cell, &DARK).center(), 0, &DARK),
            Some(cell)
        );
    }
    let first = place_rect(rect, &view, 0, &DARK);
    let gap = Point::new(
        first.x + first.width + DARK.canvas.controls.crossing_gap / 2.0,
        first.center_y(),
    );
    assert_eq!(cell_at(rect, &view, gap, 0, &DARK), None);
}

/// Rows count down and columns across, as the cells are stored.
#[test]
fn cells_are_stored_row_by_row() {
    let view = matrix();
    assert_eq!(view.place(6), (1, 2));
    assert_eq!(view.cell(1, 2), 6);
}

/// The line stands over the strip at the mapping's floor and the inset
/// under the cell's top at its top, so it never runs into the number or
/// the cell's edge.
#[test]
fn the_line_stays_over_the_number_strip() {
    let cell = Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 40.0));
    let half = DARK.canvas.controls.crossing_line / 2.0;
    assert_eq!(line_y(cell, 0.0, &DARK) + half, strip(cell, &DARK).y);
    assert_eq!(line_y(cell, 1.0, &DARK) - half, cell.y + inset(&DARK));
    assert!(line_y(cell, 0.5, &DARK) < line_y(cell, 0.25, &DARK));
}

/// The widest number, "−100", fits the strip in the small type, with the
/// inset kept on each side (panel-widgets.md, Crossing grid).
#[test]
fn the_widest_number_fits_its_strip() {
    let room = DARK.canvas.controls.crossing_cell - 2.0 * inset(&DARK);
    let width = crate::text_width("\u{2212}100", DARK.type_scale.small);
    assert!(width <= room, "−100 is {width} px in {room} px");
}

/// A silent crossing is a slot and a dot; a muted one is darkened and its
/// line is dashed, so muted and quiet differ by shape.
#[test]
fn silence_shows_a_dot_and_a_mute_dashes_the_line() {
    let view = CrossingsView {
        size: (6, 4),
        rows: vec!["In".into()],
        columns: vec!["Low".into(), "High".into()],
        names: vec!["a".into(), "b".into()],
        on_surface: false,
    };
    let cell = |muted, silent| CrossingCell {
        position: 0.5,
        number: "0".into(),
        text: "0.0 dB".into(),
        value: 1.0,
        muted,
        silent,
        ..CrossingCell::default()
    };
    let shown = |cells: Vec<CrossingCell>| {
        let value = crate::WidgetValue {
            crossings: Some(CrossingsValue {
                cells,
                ..CrossingsValue::default()
            }),
            ..crate::WidgetValue::default()
        };
        shapes(area(&view), &view, Some(&value), &DARK).len()
    };
    // Two slots and two dots.
    assert_eq!(shown(vec![cell(false, true), cell(false, true)]), 4);
    // A slot and a line, then a slot and a dot.
    assert_eq!(shown(vec![cell(false, false), cell(false, true)]), 4);
    // A muted cell: its slot, its darkening, and more than one dash.
    assert!(shown(vec![cell(true, false), cell(false, true)]) > 5);
    // A muted silent cell is darkened too, so its mute shows.
    assert_eq!(shown(vec![cell(true, true), cell(false, true)]), 5);
    // A modulated level adds its still bar in the assignment colour.
    let modulated = CrossingCell {
        modulated: true,
        ..cell(false, false)
    };
    assert_eq!(shown(vec![modulated, cell(false, true)]), 5);
}

/// The bar of what passes rises from the top of the strip, meets the line
/// at full scale, is at least `crossing_pass_least` high for a quiet
/// signal, and never enters the strip (panel-widgets.md, Crossing grid).
#[test]
fn the_pass_bar_rises_to_the_line_and_stays_out_of_the_strip() {
    let cell = Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 40.0));
    let controls = &DARK.canvas.controls;
    let foot = strip(cell, &DARK).y;
    let [x, top, _, height] = pass_bar(cell, 0.5, 1.0, &DARK).rect();
    assert_eq!(top + height, foot, "it stands on the strip");
    assert_eq!(top, line_y(cell, 0.5, &DARK), "it meets the line");
    assert_eq!(x, controls.crossing_pass_inset);
    let [_, top, _, height] = pass_bar(cell, 0.0, 1.0, &DARK).rect();
    assert_eq!(height, controls.crossing_pass_least, "a quiet signal shows");
    assert_eq!(top + height, foot);
}

/// A modulated level's bar runs from the lowest to the highest level the
/// assignments reach, and a mark crosses it at the live level, as on a
/// fader (panel-widgets.md, rule 3, and Crossing grid).
#[test]
fn the_modulation_bar_spans_its_reach_and_marks_the_live_level() {
    let cell = Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 40.0));
    let controls = &DARK.canvas.controls;
    let state = CrossingCell {
        modulated: true,
        reach: Some((0.25, 0.75)),
        live: Some(0.5),
        ..CrossingCell::default()
    };
    let shapes = modulation_bar(cell, &state, 1.0, &DARK);
    let [x, top, width, height] = shapes[0].rect();
    assert_eq!(
        (x, width),
        (controls.crossing_modulation_inset, controls.crossing_modulation)
    );
    assert_eq!(top, line_y(cell, 0.75, &DARK), "it reaches the highest");
    assert_eq!(top + height, line_y(cell, 0.25, &DARK), "from the lowest");
    let [_, mark, mark_width, thick] = shapes[1].rect();
    assert_eq!(
        mark + thick / 2.0,
        line_y(cell, 0.5, &DARK),
        "the mark is at the live level"
    );
    assert_eq!(mark_width, controls.crossing_modulation_mark);
    // With no range the bar runs the whole level area, still.
    let still = CrossingCell {
        modulated: true,
        ..CrossingCell::default()
    };
    let shapes = modulation_bar(cell, &still, 1.0, &DARK);
    assert_eq!(shapes.len(), 1);
    let [_, top, _, height] = shapes[0].rect();
    assert_eq!(top, controls.crossing_modulation_inset);
    assert_eq!(top + height, strip(cell, &DARK).y);
}

/// At rotation r, a crossing draws r columns to the right of its own,
/// wrapping, in its own row (panel-widgets.md, Crossing grid, Rotation).
#[test]
fn a_rotation_moves_each_crossing_right_and_wraps() {
    let view = matrix();
    assert_eq!(view.turned(0, 0), 0);
    assert_eq!(view.turned(0, 1), 1, "In 1 to out 1 draws under Out 2");
    assert_eq!(view.turned(3, 1), 0, "In 1 to out 4 wraps to Out 1");
    assert_eq!(view.turned(5, 3), view.cell(1, 0), "it keeps its row");
}

/// A fade draws the layout it leaves by `1 − mix` and the one it reaches
/// by `mix`, the one it reaches last; with no fade, one layout, whole.
#[test]
fn a_fade_draws_both_layouts_by_their_shares() {
    let still = Turn {
        rotation: 2,
        fading: 2,
        mix: 1.0,
    };
    assert_eq!(still.layouts(), vec![(2, 1.0)]);
    let fading = Turn {
        rotation: 1,
        fading: 0,
        mix: 0.25,
    };
    assert_eq!(fading.layouts(), vec![(0, 0.75), (1, 0.25)]);
    // Each layout draws its own line, so a fade draws two for a crossing,
    // and the empty dot stays only where both layouts leave the place
    // empty: never over the other layout's line.
    let view = matrix();
    let dots = |turn: Turn| {
        let cells = (0..16)
            .map(|n| CrossingCell {
                position: 0.5,
                silent: n != 0,
                ..CrossingCell::default()
            })
            .collect();
        let value = crate::WidgetValue {
            crossings: Some(CrossingsValue { cells, turn }),
            ..crate::WidgetValue::default()
        };
        let side = DARK.canvas.controls.cell_dot;
        let all = shapes(area(&view), &view, Some(&value), &DARK);
        let dots: Vec<[f32; 4]> = all
            .iter()
            .map(Shape::rect)
            .filter(|r| (r[2] - side).abs() < 1e-3)
            .collect();
        (all.len(), dots)
    };
    let (still_count, still_dots) = dots(still);
    let (fading_count, fading_dots) = dots(fading);
    assert_eq!(still_dots.len(), 15, "one line and 15 dots");
    assert_eq!(fading_dots.len(), 14, "two lines, and no dot under either");
    assert_eq!(fading_count, still_count, "a second line, and one dot fewer");
    for place in [0, 1] {
        let centre = place_rect(area(&view), &view, place, &DARK).center();
        assert!(
            !fading_dots
                .iter()
                .any(|r| (r[0] + r[2] / 2.0 - centre.x).abs() < 1e-3 && (r[1] + r[3] / 2.0 - centre.y).abs() < 1e-3),
            "no dot at place {place}, where a layout has a line"
        );
    }
}

/// A level whose assignments are all off shows the hollow ring and no bar
/// (panel-widgets.md, rule 3).
#[test]
fn assignments_all_off_show_a_hollow_ring() {
    let cell = Rect::new(Point::new(0.0, 0.0), Size::new(40.0, 40.0));
    let off = CrossingCell {
        assignments_off: true,
        ..CrossingCell::default()
    };
    let shapes = crossing_shapes(cell, &off, 1.0, &DARK);
    let rects: Vec<[f32; 4]> = shapes.iter().map(Shape::rect).collect();
    let ring = off_ring(cell, 1.0, &DARK);
    assert!(rects.contains(&ring.rect()), "the ring");
    assert_eq!(ring.fill()[3], 0.0, "hollow");
    assert!(ring.border_width() > 0.0);
    let bar = modulation_bar(cell, &off, 1.0, &DARK)[0].rect();
    assert!(!rects.contains(&bar), "no bar");
}

/// A turned crossing names the output it feeds now, in lower case after
/// "Now feeds"; an unturned one, or one turned all the way round, names
/// none.
#[test]
fn a_turned_crossing_names_the_output_it_feeds_now() {
    let view = matrix();
    assert_eq!(feeds_now(&view, 0, 0), None);
    assert_eq!(feeds_now(&view, 0, 1).as_deref(), Some("Now feeds out 2"));
    assert_eq!(feeds_now(&view, 3, 1).as_deref(), Some("Now feeds out 1"));
    assert_eq!(feeds_now(&view, 0, 4), None);
}
