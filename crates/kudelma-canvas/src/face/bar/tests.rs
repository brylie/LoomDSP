use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// A bar face's layout in the Transport's 12 by 4 unit face.
fn layout() -> FaceLayout {
    let grid = DARK.canvas.tile.grid;
    let view = FaceView {
        archetype: Archetype::Bar,
        width: 12,
        height: 4,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: String::new(),
    };
    FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(12.0 * grid, 4.0 * grid)),
        &view,
    )
}

/// The picture of a bar of `beats` over `unit`, grouped as the transport
/// counts it (clock.md, The beats of a bar fall in groups); the canvas
/// does not know the rule, so it is written out here.
fn picture(beats: u32, unit: u32) -> BarPicture {
    let starts = |beat: u32| {
        if beat == 0 || !matches!(unit, 8 | 16) {
            true
        } else if beats >= 6 && beats.is_multiple_of(3) {
            beat.is_multiple_of(3)
        } else if beats >= 5 && !beats.is_multiple_of(2) {
            (beat < beats - 3 && beat.is_multiple_of(2)) || beat == beats - 3
        } else {
            true
        }
    };
    BarPicture {
        starts: (0..beats).map(starts).collect(),
        ..BarPicture::default()
    }
}

/// True when `inner` lies inside `outer`, to a hundredth of a pixel.
fn inside(inner: [f32; 4], outer: Rect) -> bool {
    let [x, y, width, height] = inner;
    x >= outer.x - 0.01
        && y >= outer.y - 0.01
        && x + width <= outer.x + outer.width + 0.01
        && y + height <= outer.y + outer.height + 0.01
}

/// The gaps between neighbouring cells, left to right.
fn gaps(cells: &[Rect]) -> Vec<f32> {
    cells
        .windows(2)
        .map(|pair| pair[1].x - (pair[0].x + pair[0].width))
        .collect()
}

/// In 4/4 the bar is four cells of one width, as high as
/// `faces.bar.cell`, that fill the plot's width exactly. A simple meter
/// groups every beat alone, so they stand `faces.bar.group_gap` apart.
#[test]
fn four_four_is_four_even_cells() {
    let layout = layout();
    let cells = cells(&layout, &picture(4, 4), &DARK);
    assert_eq!(cells.len(), 4);
    for cell in &cells {
        assert!((cell.width - cells[0].width).abs() < 1e-3);
        assert_eq!(cell.height, DARK.faces.bar.cell);
    }
    for gap in gaps(&cells) {
        assert!((gap - DARK.faces.bar.group_gap).abs() < 1e-3, "{gap}");
    }
    let last = cells[3];
    assert!((last.x + last.width - (layout.plot.x + layout.plot.width)).abs() < 1e-3);
}

/// A group starts after the wider `faces.bar.group_gap`: 6/8 in two threes,
/// 7/8 as two, two and three (clock.md, The beats of a bar fall in groups).
#[test]
fn groups_stand_apart() {
    let layout = layout();
    let (gap, group) = (DARK.faces.bar.gap, DARK.faces.bar.group_gap);
    let close = |found: Vec<f32>, wanted: &[f32]| {
        found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-3)
    };
    let six = gaps(&cells(&layout, &picture(6, 8), &DARK));
    assert!(close(six.clone(), &[gap, gap, group, gap, gap]), "{six:?}");
    let seven = gaps(&cells(&layout, &picture(7, 8), &DARK));
    assert!(close(seven.clone(), &[gap, group, gap, group, gap, gap]), "{seven:?}");
    // 24/16 in eights of three, at the tight gaps.
    let (tight, tight_group) = (DARK.faces.bar.tight_gap, DARK.faces.bar.tight_group_gap);
    let twenty_four = gaps(&cells(&layout, &picture(24, 16), &DARK));
    let wanted: Vec<f32> = (1..24)
        .map(|beat| if beat % 3 == 0 { tight_group } else { tight })
        .collect();
    assert!(close(twenty_four.clone(), &wanted), "{twenty_four:?}");
}

/// The longest bar, 32 beats alone, takes the tight gaps, since the usual ones
/// would leave a cell narrower than a gap; every cell stays in the plot,
/// with a width of its own.
#[test]
fn thirty_two_beats_take_the_tight_gaps_and_stay_in_the_plot() {
    let layout = layout();
    let cells = cells(&layout, &picture(32, 4), &DARK);
    assert_eq!(cells.len(), 32);
    for gap in gaps(&cells) {
        assert!((gap - DARK.faces.bar.tight_group_gap).abs() < 1e-3, "{gap}");
    }
    for cell in &cells {
        assert!(cell.width > 0.0);
        assert!(
            inside([cell.x, cell.y, cell.width, cell.height], layout.plot),
            "{cell:?}"
        );
    }
}

/// While the transport runs, the beats played are in the past tone, the
/// beat now fills from the left in the now tone, and one white edge stands
/// where its fill ends, inside the cell.
#[test]
fn running_the_past_the_fill_and_the_edge() {
    let layout = layout();
    let picture = picture(4, 4);
    let cells = cells(&layout, &picture, &DARK);
    let live = BarLive {
        bar: 12,
        beat: 2,
        fill: 0.5,
        running: true,
        whole: false,
        step: 0,
    };
    let shapes = marks(&layout, &picture, &live, &DARK);
    let fills: Vec<[f32; 4]> = shapes.iter().map(|shape| shape.fill()).collect();
    assert_eq!(
        fills,
        [
            packed(DARK.faces.bar.past),
            packed(DARK.faces.bar.past),
            packed(DARK.faces.bar.now),
            packed(DARK.faces.now),
        ]
    );
    let [x, _, width, _] = shapes[2].rect();
    assert!((x - cells[2].x).abs() < 1e-3);
    assert!((width - cells[2].width * 0.5).abs() < 1e-3);
    let edge = shapes[3].rect();
    assert_eq!(edge[2], DARK.faces.bar.edge);
    assert!(inside(edge, cells[2]));
}

/// Stopped, the cells show where the transport stands, with nothing white:
/// white marks only what happens now (module-faces.md, rule 4). Before any
/// reading, at bar 1, the row is empty.
#[test]
fn stopped_nothing_is_white() {
    let layout = layout();
    let picture = picture(4, 4);
    let live = BarLive {
        bar: 3,
        beat: 1,
        fill: 0.4,
        running: false,
        whole: false,
        step: 0,
    };
    let shapes = marks(&layout, &picture, &live, &DARK);
    assert_eq!(shapes.len(), 2, "one beat past and the fill");
    assert!(shapes.iter().all(|shape| shape.fill() != packed(DARK.faces.now)));
    assert!(marks(&layout, &picture, &BarLive::default(), &DARK).is_empty());
}

/// With reduced motion the beat now is filled whole, and its white edge
/// stands still at the cell's right end while the transport runs, so white,
/// not the small step between the two warm tones, tells the beat now.
#[test]
fn reduced_motion_fills_the_beat_whole_with_the_edge_at_its_end() {
    let layout = layout();
    let picture = picture(4, 4);
    let cells = cells(&layout, &picture, &DARK);
    let live = BarLive {
        bar: 1,
        beat: 0,
        fill: 0.1,
        running: true,
        whole: true,
        step: 0,
    };
    let shapes = marks(&layout, &picture, &live, &DARK);
    assert_eq!(shapes.len(), 2);
    assert_eq!(shapes[0].rect()[2], cells[0].width);
    assert_eq!(shapes[0].fill(), packed(DARK.faces.bar.now));
    let [x, _, width, _] = shapes[1].rect();
    assert!((x + width - (cells[0].x + cells[0].width)).abs() < 1e-3);
    assert_eq!(shapes[1].fill(), packed(DARK.faces.now));
    // Stopped, still no white.
    let stopped = BarLive { running: false, ..live };
    assert_eq!(marks(&layout, &picture, &stopped, &DARK).len(), 1);
}

/// A beat past the last cell, as a signature cut short mid-bar gives for a
/// moment, draws at the last cell, inside the plot, and does not panic.
#[test]
fn a_beat_past_the_last_cell_stays_in_the_row() {
    let layout = layout();
    let picture = picture(3, 4);
    let live = BarLive {
        bar: 1,
        beat: 9,
        fill: 2.0,
        running: true,
        whole: false,
        step: 0,
    };
    let shapes = marks(&layout, &picture, &live, &DARK);
    for shape in &shapes {
        assert!(inside(shape.rect(), layout.plot), "{:?}", shape.rect());
    }
    let [(_, _), (beat, _)] = words(&layout, &picture, &live, &DARK);
    assert_eq!(beat, "beat 3 of 3");
    assert!(marks(&layout, &BarPicture::default(), &live, &DARK).is_empty());
}

/// The words under the row: the bar at the plot's left edge and the beat
/// at its right, below the cells.
#[test]
fn the_words_say_the_bar_and_the_beat() {
    let layout = layout();
    let live = BarLive {
        bar: 12,
        beat: 2,
        ..BarLive::default()
    };
    let [(bar, left), (beat, right)] = words(&layout, &picture(4, 4), &live, &DARK);
    assert_eq!(bar, "Bar 12");
    assert_eq!(beat, "beat 3 of 4");
    assert_eq!(left.x, layout.plot.x);
    assert_eq!(right.x, layout.plot.x + layout.plot.width);
    assert!(left.y > layout.plot.y + DARK.faces.bar.cell);
}

/// A count of 64 steps draws 4 rows of 16, the rows in the same columns,
/// a group gap every 4 cells, each cell at least 6 px high and wider than
/// its gap, all inside the one row's height (module-faces.md, Counting
/// steps).
#[test]
fn sixty_four_steps_are_four_rows_of_sixteen_in_groups_of_four() {
    let layout = layout();
    let cells = cells(&layout, &BarPicture::steps(64), &DARK);
    assert_eq!(cells.len(), 64);
    let rows: Vec<f32> = cells.chunks(16).map(|row| row[0].y).collect();
    assert_eq!(rows.len(), 4);
    assert!(rows.windows(2).all(|pair| pair[1] > pair[0]), "{rows:?}");
    for row in cells.chunks(16) {
        for (cell, top) in row.iter().zip(&cells[..16]) {
            assert!((cell.x - top.x).abs() < 1e-3 && (cell.width - top.width).abs() < 1e-3);
        }
        let gaps = gaps(row);
        for (i, gap) in gaps.iter().enumerate() {
            let group = (i + 1) % 4 == 0;
            let want = if group {
                DARK.faces.bar.group_gap
            } else {
                DARK.faces.bar.gap
            };
            assert!((gap - want).abs() < 1e-3, "gap {i}: {gap}");
        }
    }
    for cell in &cells {
        assert!(cell.height >= 6.0 - 1e-3, "{}", cell.height);
        assert!(cell.width > DARK.faces.bar.gap, "{}", cell.width);
    }
    let bottom = cells[63].y + cells[63].height;
    assert!(bottom <= layout.plot.y + DARK.faces.bar.cell + 1e-3, "{bottom}");
}

/// Up to 16 steps the count is one row at the bar's full cell height, and
/// a count that fills part of a row leaves the rest of that row empty.
#[test]
fn a_count_of_sixteen_or_fewer_is_one_row() {
    let layout = layout();
    let one = cells(&layout, &BarPicture::steps(16), &DARK);
    assert!(one.iter().all(|cell| (cell.y - one[0].y).abs() < 1e-3));
    assert!((one[0].height - DARK.faces.bar.cell).abs() < 1e-3);
    let twenty = cells(&layout, &BarPicture::steps(20), &DARK);
    assert_eq!(twenty.len(), 20);
    assert!(twenty[16].y > twenty[15].y);
    assert!((twenty[16].x - twenty[0].x).abs() < 1e-3);
}

/// A count lights the step now and no other, in a neutral tone and never a
/// gate's, with its white edge.
#[test]
fn a_count_lights_only_its_step_now() {
    let layout = layout();
    let picture = BarPicture::steps(4);
    let live = BarLive {
        beat: 2,
        fill: 1.0,
        whole: true,
        running: true,
        step: 3,
        ..BarLive::default()
    };
    let shapes = marks(&layout, &picture, &live, &DARK);
    let fills: Vec<[f32; 4]> = shapes.iter().map(|shape| shape.fill()).collect();
    assert_eq!(fills, [packed(DARK.surfaces.control_track), packed(DARK.faces.now)]);
    // The tone is close to the slot's, so an edge sets the cell apart.
    assert_eq!(shapes[0].border(), packed(DARK.surfaces.text_dim));
    assert!(shapes[0].border_width() > 0.0);
    let cell = cells(&layout, &picture, &DARK)[2];
    assert!((shapes[0].rect()[0] - cell.x).abs() < 1e-3);
}

/// A count's words are "Step 3" and "of 16", and a step past the set
/// count says its exact step alone, "Step 6".
#[test]
fn a_counts_words_say_the_step_of_the_steps() {
    let live = BarLive {
        beat: 2,
        whole: true,
        running: true,
        ..BarLive::default()
    };
    let [(left, _), (right, _)] = words(&layout(), &BarPicture::steps(16), &live, &DARK);
    assert_eq!((left.as_str(), right.as_str()), ("Step 3", "of 16"));
    // Modulation raises the count to 6 over a set 4: the last cell, and the
    // exact step in the words.
    let past = BarLive {
        beat: 3,
        step: 6,
        ..live
    };
    let [(left, _), (right, _)] = words(&layout(), &BarPicture::steps(4), &past, &DARK);
    assert_eq!((left.as_str(), right.as_str()), ("Step 6", ""));
}

/// In a count of pulses the one that goes through is yellow in the still
/// picture and stays so when it is past or now; another is lit in a
/// neutral tone only while it is the one now, as a count's step is. Before the first pulse nothing is lit.
#[test]
fn the_pulse_that_goes_through_stays_yellow() {
    let layout = layout();
    let picture = BarPicture::pulses(4, 1);
    let mut still = Vec::new();
    build(&layout, &picture, &DARK, &mut still);
    let yellow: Vec<usize> = (0..still.len())
        .filter(|&i| still[i].fill() == packed(DARK.roles.gate))
        .collect();
    assert_eq!(yellow, [1]);
    let at = |step: usize| {
        let live = BarLive {
            bar: 1,
            beat: step.max(1) - 1,
            fill: 1.0,
            running: true,
            whole: true,
            step,
        };
        let fills: Vec<[f32; 4]> = marks(&layout, &picture, &live, &DARK)
            .iter()
            .map(|shape| shape.fill())
            .collect();
        let [(left, _), (right, _)] = words(&layout, &picture, &live, &DARK);
        (fills, left, right)
    };
    let now = packed(DARK.surfaces.control_track);
    let (white, dark) = (packed(DARK.faces.now), packed(DARK.surfaces.slot));
    assert_eq!(at(0), (vec![], "Waiting".to_string(), "of 4".to_string()));
    // Its own cell: only the white edge, on its dark line.
    assert_eq!(
        at(2),
        (vec![dark, white], "Pulse 2: through".to_string(), "of 4".to_string())
    );
    assert_eq!(at(3), (vec![now, white], "Pulse 3".to_string(), "of 4".to_string()));
    // Modulation raises the count over the set 4: the pulse alone.
    assert_eq!(at(7), (vec![now, white], "Pulse 7".to_string(), String::new()));
}

/// The row's handles: the count's at the last cell's end, half way up, and
/// a place for the pulse that goes through at the foot of each cell; in
/// more than one row the cells have none.
#[test]
fn a_rows_handles_stand_at_its_end_and_on_its_cells() {
    let layout = layout();
    for n in [1, 4, 16] {
        let picture = BarPicture::pulses(n, 0);
        let cells = cells(&layout, &picture, &DARK);
        let end = layout.handle_centre(end_place(&layout, &picture, &DARK));
        let last = cells[n - 1];
        assert!((end.x - (last.x + last.width)).abs() < 1e-2, "{n}: {end:?}");
        assert!((end.y - last.center_y()).abs() < 1e-2, "{n}: {end:?}");
        let places = cell_places(&layout, &picture, &DARK);
        assert_eq!(places.len(), n);
        for (cell, place) in cells.iter().zip(places) {
            let at = layout.handle_centre(place);
            assert!((at.x - cell.center_x()).abs() < 1e-2, "{n}: {at:?}");
            assert!(at.y < cell.y + cell.height && at.y > cell.center_y(), "{n}: {at:?}");
        }
    }
    // In more than one row the handle at the end is lifted, clear of the
    // middle of the last cell, and still moves the row's end.
    for n in [17, 64] {
        let picture = BarPicture::pulses(n, 0);
        assert!(cell_places(&layout, &picture, &DARK).is_empty());
        let last = cells(&layout, &picture, &DARK)[n - 1];
        let place = end_place(&layout, &picture, &DARK);
        let point = layout.handle_point(place);
        assert!((point.x - (last.x + last.width)).abs() < 1e-2, "{n}: {point:?}");
        let dot = layout.handle_rect(place);
        let middle = Point::new(last.center_x(), last.center_y());
        assert!(
            place.lifted.is_some() && !dot.contains(middle),
            "{n}: {dot:?} over {last:?}"
        );
    }
}

/// Every unlit cell of a count has the lit cell's edge, so the cells can be
/// counted. The pulse that goes through needs none, and a bar's beats have
/// none.
#[test]
fn a_counts_unlit_cells_have_an_edge() {
    let edges = |picture: BarPicture| {
        let mut shapes = Vec::new();
        build(&layout(), &picture, &DARK, &mut shapes);
        let edge = packed(DARK.surfaces.text_dim);
        let edged = |shape: &Shape| shape.border() == edge && shape.border_width() > 0.0;
        shapes.iter().map(edged).collect::<Vec<bool>>()
    };
    assert_eq!(edges(BarPicture::steps(4)), [true; 4]);
    assert_eq!(edges(BarPicture::pulses(4, 1)), [true, false, true, true]);
    assert_eq!(edges(picture(4, 4)), [false; 4]);
}
