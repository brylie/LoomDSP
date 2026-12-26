//! Tests for the note picture on the canvas: its bars, its marks, and its
//! words.

use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// A note picture's layout, 270 px wide and `height` px high.
fn layout(height: f32) -> FaceLayout {
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::Notes,
        width: 18,
        height: 4,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(270.0, height)), &view)
}

/// A note from `from` to `to` at height `y`, at full velocity.
fn note(from: f32, to: f32, y: f32) -> NoteMark {
    NoteMark {
        from,
        to: Some(to),
        y,
        velocity: 1.0,
    }
}

/// What a picture draws: its shapes, its lines, and what lies over them.
struct Drawn {
    shapes: Vec<Shape>,
    lines: Vec<Segment>,
    over: Vec<Shape>,
}

/// `picture` drawn on `layout` with one handle at `handle`.
fn drawn(layout: &FaceLayout, picture: &NotesPicture, handle: Option<HandlePlace>, full: bool) -> Drawn {
    let value = crate::face::FaceValue {
        handles: handle.into_iter().collect(),
        picture: super::super::FacePicture::Notes(picture.clone()),
        ..Default::default()
    };
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    build(layout, picture, &DARK, &mut out);
    if full {
        over.extend(crate::face::handle::tests::lit_marks(layout, &value, &DARK));
    }
    Drawn { shapes, lines, over }
}

/// A lifted dot stands straight over its note, and straight under one at the
/// top, wherever along the axis a drag takes it.
#[test]
fn a_lifted_dot_stands_straight_over_or_under_its_note() {
    let layout = layout(120.0);
    let lift = DARK.faces.handle.lift;
    for (y, side) in [(0.2, -lift), (1.0, lift)] {
        for x in [0.0, 0.3, 0.9, 1.0] {
            let place = HandlePlace {
                x,
                y,
                shown: true,
                lifted: Some(crate::Lift::Upright),
            };
            let (point, centre) = (layout.handle_point(place), layout.handle_centre(place));
            assert_eq!(centre.x, point.x, "at {x}");
            assert!((centre.y - point.y - side).abs() < 1e-3, "{point:?} {centre:?}");
        }
    }
}

/// A note that goes in is hollow with a grey edge, and one that comes out is
/// filled in the pitch colour, over it.
#[test]
fn notes_in_are_hollow_and_notes_out_are_filled() {
    let picture = NotesPicture {
        notes_in: vec![note(0.0, 0.5, 0.0)],
        notes_out: vec![note(0.2, 0.7, 1.0)],
        seconds: 1.0,
        ..NotesPicture::default()
    };
    let drawn = drawn(&layout(90.0), &picture, None, true);
    let [hollow, filled] = &drawn.shapes[..] else {
        panic!("{} shapes", drawn.shapes.len());
    };
    assert_eq!(hollow.fill(), packed(Color::TRANSPARENT));
    assert_eq!(filled.fill(), packed(DARK.roles.pitch));
}

/// A note that goes in keeps an opening between its edges, however close the
/// note that comes out is, or however soft it is.
#[test]
fn a_hollow_bar_keeps_its_opening() {
    let hollow = DARK.faces.notes.hollow;
    let crowded = NotesPicture {
        notes_in: vec![NoteMark {
            velocity: 0.0,
            ..note(0.0, 0.5, 0.5)
        }],
        notes_out: vec![note(0.1, 0.6, 0.51)],
        seconds: 1.0,
        ..NotesPicture::default()
    };
    let drawn = drawn(&layout(100.0), &crowded, None, true);
    assert_eq!(drawn.shapes[0].rect()[3], hollow * 3.0);
    assert_eq!(drawn.shapes[1].rect()[3], DARK.faces.notes.thin);
}

/// Nothing crowded takes the full height. Two notes that sound together and
/// stand close take their distance less the gap, a softer note is lower, and
/// none is under the least height.
#[test]
fn a_bars_height_is_its_velocity_in_the_room_it_has() {
    let layout = layout(90.0);
    let notes = &DARK.faces.notes;
    let heights = |notes_out: Vec<NoteMark>| -> Vec<f32> {
        let picture = NotesPicture {
            notes_out,
            seconds: 1.0,
            ..NotesPicture::default()
        };
        drawn(&layout, &picture, None, true)
            .shapes
            .iter()
            .map(|shape| shape.rect()[3])
            .collect()
    };
    assert_eq!(heights(vec![note(0.0, 0.5, 0.0), note(0.0, 0.5, 1.0)]), [notes.bar; 2]);
    // The same two heights, one after the other, crowd nothing.
    let near = 6.0 / layout.plot.height;
    assert_eq!(heights(vec![note(0.0, 0.4, 0.0), note(0.5, 0.9, near)]), [notes.bar; 2]);
    for height in heights(vec![note(0.0, 0.5, 0.0), note(0.0, 0.5, near)]) {
        assert!((height - (6.0 - notes.apart)).abs() < 1e-3, "{height}");
    }
    let touching = 1.0 / layout.plot.height;
    assert_eq!(
        heights(vec![note(0.0, 0.5, 0.0), note(0.0, 0.5, touching)]),
        [notes.thin; 2]
    );
    let soft = |velocity| NoteMark {
        velocity,
        ..note(0.0, 0.1, 0.5)
    };
    let falling = heights(vec![soft(1.0), soft(0.5), soft(0.0)]);
    assert!(falling[0] > falling[1] && falling[1] > falling[2], "{falling:?}");
    assert_eq!(falling[2], notes.thin);
}

/// The shortest note still shows.
#[test]
fn a_bar_is_never_narrower_than_the_least_width() {
    let picture = NotesPicture {
        notes_out: vec![note(0.0, 0.0001, 0.5)],
        seconds: 10.0,
        ..NotesPicture::default()
    };
    let drawn = drawn(&layout(60.0), &picture, None, true);
    assert_eq!(drawn.shapes[0].rect()[2], DARK.faces.notes.short);
}

/// A note with no end, one that ends past the axis, and a picture that more
/// notes follow each draw the chevron, two lines inside the face. A note
/// that ends on the axis draws none.
#[test]
fn a_note_that_goes_on_ends_in_a_chevron() {
    let layout = layout(60.0);
    let lines = |to: Option<f32>, goes_on: bool| {
        let picture = NotesPicture {
            notes_out: vec![NoteMark {
                to,
                ..note(0.0, 0.0, 0.0)
            }],
            goes_on,
            seconds: 1.0,
            ..NotesPicture::default()
        };
        drawn(&layout, &picture, None, true).lines.len()
    };
    assert_eq!(lines(Some(1.0), false), 0);
    assert_eq!(lines(None, false), 2);
    assert_eq!(lines(Some(1.5), false), 2);
    assert_eq!(lines(Some(0.5), true), 2);
    // Many copies past the end share one mark, at the last note drawn.
    let copies = NotesPicture {
        notes_out: (0_u8..16)
            .map(|n| note(f32::from(n) * 0.4, f32::from(n) * 0.4 + 0.1, f32::from(n) / 15.0))
            .collect(),
        seconds: 1.0,
        ..NotesPicture::default()
    };
    assert_eq!(drawn(&layout, &copies, None, true).lines.len(), 2);
    let [gap, width, _] = DARK.faces.notes.on;
    assert!(layout.plot.x + layout.plot.width + gap + width < layout.area.width - DARK.faces.well.inset);
}

/// The handle is the one every face has, at Full only, and with no guide
/// line over the notes. On its point past the end it stays at the end, and
/// the tip of the mark that its note goes on shows past it.
#[test]
fn the_handle_keeps_clear_of_the_mark_past_the_end() {
    let layout = layout(60.0);
    let picture = NotesPicture {
        seconds: 1.0,
        ..NotesPicture::default()
    };
    let place = |x| HandlePlace {
        x,
        y: 0.0,
        shown: true,
        lifted: None,
    };
    assert!(drawn(&layout, &picture, Some(place(0.5)), false).over.is_empty());
    let at_half = drawn(&layout, &picture, Some(place(0.5)), true).over;
    assert_eq!(at_half.len(), 2, "its gap and its dot");
    assert_eq!(at_half[1].fill(), packed(DARK.roles.value));
    let past = drawn(&layout, &picture, Some(place(1.5)), true).over;
    assert_eq!(past.len(), at_half.len(), "no second arrow");
    let [x, _, width, _] = past[0].rect();
    let [gap, across, _] = DARK.faces.notes.on;
    let tip = layout.plot.x + layout.plot.width + gap + across;
    assert!(tip - (x + width) >= DARK.faces.notes.clear - 1e-3);
}

/// Copies at one pitch that run into each other are drawn with room between
/// them, each still starting at its time. At another pitch, or with room of
/// their own, they keep their whole length.
#[test]
fn copies_end_to_end_keep_room_between_them() {
    let layout = layout(60.0);
    let bars = |notes_out: Vec<NoteMark>| -> Vec<[f32; 4]> {
        let picture = NotesPicture {
            notes_out,
            seconds: 1.0,
            ..NotesPicture::default()
        };
        let drawn = drawn(&layout, &picture, None, true);
        drawn.shapes.iter().map(|shape| shape.rect()).collect()
    };
    let whole = 0.2 * layout.plot.width;
    let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
    for end in [0.2, 0.3] {
        let run = bars(vec![note(0.0, end, 0.5), note(0.2, 0.4, 0.5)]);
        assert!(
            close(run[1][0] - (run[0][0] + run[0][2]), DARK.faces.notes.clear),
            "{run:?}"
        );
        assert!(
            close(run[1][0] - run[0][0], whole) && close(run[1][2], whole),
            "{run:?}"
        );
    }
    let steps = bars(vec![note(0.0, 0.2, 0.0), note(0.2, 0.4, 1.0)]);
    assert!(close(steps[0][2], whole), "{steps:?}");
}

/// A run has a column under each note that goes in, as high as its level. A
/// silent note's stays empty, and one stroke goes through the note. Its bars
/// keep their full height, however close they are.
#[test]
fn a_run_draws_its_levels_and_strikes_out_silent_notes() {
    let layout = layout(120.0);
    let notes = &DARK.faces.notes;
    let run = |levels: Vec<Option<f32>>| NotesPicture {
        notes_in: vec![note(0.0, 0.1, 0.7), note(0.5, 0.6, 0.7)],
        notes_out: vec![note(0.02, 0.12, 0.72)],
        levels,
        seconds: 1.0,
        ..NotesPicture::default()
    };
    let height = |shape: &Shape| shape.rect()[3];
    let half = drawn(&layout, &run(vec![Some(0.5), None]), None, true);
    // Two notes in, one out, an empty column and its filling, and one more
    // empty column.
    let [_, _, out, first, filling, second] = &half.shapes[..] else {
        panic!("{} shapes", half.shapes.len());
    };
    assert_eq!(height(out), notes.bar);
    assert!((height(filling) - height(first) * 0.5).abs() < 1e-3);
    assert_eq!(filling.fill(), packed(DARK.roles.pitch));
    assert_eq!(second.fill(), packed(Color::TRANSPARENT));
    for (column, from) in [(first, 0.0), (second, 0.5)] {
        assert!((column.rect()[0] - layout.at(from, 0.0).x).abs() < 1e-3);
    }
    assert!(
        first.rect()[1] > layout.at(0.0, LEVELS).y,
        "the columns stay under the pitches"
    );
    // The floor, and the stroke through the silent note.
    let played = drawn(&layout, &run(vec![Some(0.5), Some(1.0)]), None, true);
    assert_eq!((played.lines.len(), half.lines.len()), (1, 2));
}

/// On a run a line leads from the start to the handle, while the handle shows.
/// With the handle at the start, and on any other picture, there is none.
#[test]
fn a_line_leads_to_a_runs_handle() {
    let layout = layout(120.0);
    let lines = |x: f32, levels: Vec<Option<f32>>, full: bool| {
        let picture = NotesPicture {
            notes_in: vec![note(0.0, 0.1, 0.7)],
            levels,
            seconds: 1.0,
            ..NotesPicture::default()
        };
        let place = HandlePlace {
            x,
            y: 0.7,
            shown: true,
            lifted: Some(crate::Lift::Upright),
        };
        let over = drawn(&layout, &picture, Some(place), full).over;
        let dim = kudelma_ui::paint::packed(DARK.surfaces.text_dim);
        over.iter().filter(|shape| shape.fill() == dim).count()
    };
    let level = || vec![Some(1.0)];
    assert_eq!(lines(0.05, level(), true), 1);
    assert_eq!(lines(0.05, level(), false), 0);
    assert_eq!(lines(0.0, level(), true), 0);
    assert_eq!(lines(0.05, Vec::new(), true), 0);
}

/// The live line is dashed and has a triangle at its top, in the assignment
/// colour, and with nothing modulated there is none.
#[test]
fn the_live_line_has_dashes_and_a_triangle() {
    let layout = layout(90.0);
    let mut picture = NotesPicture {
        seconds: 0.5,
        ..NotesPicture::default()
    };
    let still = drawn(&layout, &picture, None, true);
    assert!(still.lines.is_empty() && still.over.is_empty());
    picture.live = vec![[0.25, 0.0]];
    let moved = drawn(&layout, &picture, None, true);
    assert!(moved.lines.len() > 1);
    assert!(!moved.over.is_empty());
    let middle = layout.at(0.5, 0.0).x;
    for shape in &moved.over {
        assert_eq!(shape.fill(), packed(DARK.roles.assignment));
        let [x, _, width, _] = shape.rect();
        assert!((x + width * 0.5 - middle).abs() < 1e-3);
    }
}

/// The words are the readout and the span, on one row, and "in" only where
/// the key has its own row.
#[test]
fn in_names_the_key_only_where_it_has_a_row() {
    let layout = layout(60.0);
    let mut picture = NotesPicture {
        notes_in: vec![note(0.0, 0.2, 1.0)],
        seconds: 0.5,
        readout: "As played".to_string(),
        span: "500 ms".to_string(),
        ..NotesPicture::default()
    };
    let words = |picture: &NotesPicture| -> Vec<String> {
        labels(&layout, picture, &DARK)
            .into_iter()
            .map(|(text, ..)| text.to_string())
            .collect()
    };
    assert_eq!(words(&picture), ["As played", "500 ms"]);
    picture.rows = true;
    assert_eq!(words(&picture), ["in", "As played", "500 ms"]);
}

/// On an axis of steps a line parts the keys from the steps. The step that
/// plays is white, and the two before it fade back to the notes' colour. With
/// reduced motion nothing fades, and at rest nothing is white.
#[test]
fn the_step_that_plays_is_white_and_the_ones_before_fade() {
    let layout = layout(84.0);
    let white = |steps: StepMarks| -> Vec<(f32, f32)> {
        let picture = NotesPicture {
            notes_out: (0_u8..5)
                .map(|step| {
                    let from = 0.2 + 0.1 * f32::from(step);
                    note(from, from + 0.05, 0.5)
                })
                .collect(),
            steps: Some(steps),
            ..NotesPicture::default()
        };
        let drawn = drawn(&layout, &picture, None, true);
        assert_eq!(drawn.lines.len(), 1, "the dividing line");
        let whites = [1.0, DARK.faces.notes.faded[0], DARK.faces.notes.faded[1]];
        drawn
            .shapes
            .iter()
            .filter_map(|shape| {
                let share = whites
                    .into_iter()
                    .find(|&share| shape.fill() == packed(DARK.faces.now.faded(share)))?;
                Some((shape.rect()[0], share))
            })
            .collect()
    };
    let marks = |now, fades| StepMarks {
        divide: 0.15,
        now,
        fades,
    };
    let playing = white(marks(Some(3), true));
    let shares: Vec<f32> = playing.iter().map(|mark| mark.1).collect();
    assert_eq!(shares, [DARK.faces.notes.faded[1], DARK.faces.notes.faded[0], 1.0]);
    assert!(playing.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(white(marks(Some(3), false)).len(), 1, "reduced motion");
    assert_eq!(white(marks(Some(0), true)).len(), 1, "the first step of a page");
    assert!(white(marks(None, true)).is_empty(), "at rest");
}

/// An axis of steps writes no length in time.
#[test]
fn an_axis_of_steps_has_no_length() {
    let picture = NotesPicture {
        steps: Some(StepMarks::default()),
        readout: "8 steps shown".to_string(),
        ..NotesPicture::default()
    };
    let words: Vec<&str> = labels(&layout(84.0), &picture, &DARK)
        .into_iter()
        .map(|word| word.0)
        .collect();
    assert_eq!(words, ["8 steps shown"]);
}
