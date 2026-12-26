//! Tests for the split face on the canvas: its stems, its handle, and the
//! words that have room.

use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_ui::paint::packed;

/// The Ring Modulator's face, 13 by 7 units.
fn layout() -> FaceLayout {
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::Split,
        width: 13,
        height: 7,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    let grid = DARK.canvas.tile.grid;
    FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(13.0 * grid, 7.0 * grid)),
        &view,
    )
}

/// A tone in the middle with sides `spacing` of the axis away.
fn picture(spacing: f32, kept: f32, level: f32) -> SplitPicture {
    SplitPicture {
        end: 880.0,
        tone: 0.5,
        kept,
        sides: [0.5 - spacing, 0.5 + spacing],
        level,
        folded: false,
        unknown: false,
        names: ["In 440 Hz", "Difference", "Sum"].map(String::from),
        under: "Under".to_string(),
        live: Vec::new(),
    }
}

/// What the face draws under its handle, as each shape's rectangle and
/// colour.
fn drawn(picture: &SplitPicture) -> Vec<([f32; 4], [f32; 4])> {
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    build(&layout(), &FaceValue::default(), picture, true, &DARK, &mut out);
    shapes.iter().map(|shape| (shape.rect(), shape.fill())).collect()
}

/// The tone goes in at full height, faint, and what is left of it is bright
/// over it; each side stem has its own height.
#[test]
fn the_stems_stand_at_their_levels() {
    let layout = layout();
    let stems = drawn(&picture(0.2, 0.5, 0.25));
    assert_eq!(stems.len(), 5, "the axis, the tone twice, and two sides");
    let (bright, faint) = (
        packed(DARK.signal(SignalRole::Audio)),
        packed(DARK.trace_faint(SignalRole::Audio)),
    );
    for (stem, colour, share) in [(1, faint, 1.0), (2, bright, 0.5), (3, bright, 0.25), (4, bright, 0.25)] {
        let ([.., height], fill) = stems[stem];
        assert!((height - layout.plot.height * share).abs() < 1e-3, "stem {stem}");
        assert_eq!(fill, colour, "stem {stem}");
    }
}

/// Ring keeps none of the tone, and Dry has no side stems.
#[test]
fn a_silent_part_has_no_stem() {
    assert_eq!(drawn(&picture(0.2, 0.0, 0.5)).len(), 4);
    assert_eq!(drawn(&picture(0.2, 1.0, 0.0)).len(), 3);
}

/// A sum past the axis's end stands at the end with an arrow over the
/// handle, and a difference past it is not drawn or named.
#[test]
fn a_sum_past_the_end_has_an_arrow() {
    let layout = layout();
    let inside = picture(0.5, 0.0, 0.5);
    let past = SplitPicture {
        sides: [1.4, 1.8],
        folded: true,
        ..inside.clone()
    };
    let over = |picture: &SplitPicture| {
        let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
        let mut out = Picture {
            shapes: &mut shapes,
            lines: &mut lines,
            over: &mut over,
        };
        build(&layout, &FaceValue::default(), picture, true, &DARK, &mut out);
        over.len()
    };
    assert_eq!(over(&inside), 0);
    assert!(over(&past) > 0, "the arrow");
    assert_eq!(stems(&layout, &past)[2], layout.at(1.0, 0.0).x);
    assert_eq!(drawn(&past).len(), 3, "the axis, the tone, and the sum");
    // Its name clears the arrow, whose tip is half a handle inside the end.
    let named = labels(&layout, &past);
    let (_, at, side) = named.iter().find(|(text, ..)| *text == "Sum").expect("room for it");
    assert_eq!(*side, Side::End);
    let tip = layout.at(1.0, 0.0).x - crate::face::HANDLE_SIZE * 0.5 - LINE.arrow_width;
    assert!(
        at.x <= tip - LINE.arrow_head - LINE.arrow_width * 0.5,
        "{} against {tip}",
        at.x
    );
    assert!(labels(&layout, &past).iter().all(|(text, ..)| *text != "Difference"));
}

/// The modulated sum is dashed in the assignment colour, at its place in Hz,
/// and in the set one's place while a cable's frequency is not known.
#[test]
fn the_modulated_sum_is_dashed() {
    let layout = layout();
    let live = |unknown: bool| {
        let picture = SplitPicture {
            unknown,
            live: vec![[600.0, 0.0], [600.0, 0.4]],
            ..picture(0.3, 0.0, 0.5)
        };
        let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
        let mut out = Picture {
            shapes: &mut shapes,
            lines: &mut lines,
            over: &mut over,
        };
        build(&layout, &FaceValue::default(), &picture, true, &DARK, &mut out);
        lines
    };
    assert!(!live(false).is_empty());
    assert_ne!(live(false), live(true), "each at its own place");
}

/// A folded difference is faint, and with no known spacing both sides are
/// dashed: more pieces, each no taller than a dash.
#[test]
fn a_fold_is_faint_and_an_unknown_spacing_is_dashed() {
    let folded = SplitPicture {
        folded: true,
        ..picture(0.2, 0.0, 0.5)
    };
    assert_eq!(drawn(&folded)[2].1, packed(DARK.trace_faint(SignalRole::Audio)));
    let unknown = SplitPicture {
        unknown: true,
        ..picture(0.2, 0.0, 0.5)
    };
    let pieces = &drawn(&unknown)[2..];
    assert!(pieces.len() > 4, "{}", pieces.len());
    assert!(pieces.iter().all(|([.., height], _)| *height <= LINE.dash[0] + 1e-3));
}

/// The words never cross a stem or each other, stay inside the face, and
/// say nothing of parts that make no sound.
#[test]
fn the_names_keep_clear_of_every_stem() {
    let layout = layout();
    let size = crate::tile_text::LABEL_SIZE;
    for tone in [0.02, 0.2, 0.5] {
        for step in 0..=20 {
            let spacing = 0.5 * step as f32 / 20.0;
            let mut picture = picture(spacing, 0.5, 0.25);
            picture.tone = tone;
            let xs = stems(&layout, &picture);
            for (text, at, side) in labels(&layout, &picture).into_iter().skip(2) {
                let width = crate::scene::text_width(text, size);
                let from = if side == Side::End { at.x - width } else { at.x };
                assert!(from >= layout.area.x && from + width <= layout.area.x + layout.area.width);
                assert!(
                    xs.iter().all(|x| *x <= from || *x >= from + width),
                    "{text} at {tone} and {spacing}"
                );
            }
        }
    }
    let names = |picture: &SplitPicture| labels(&layout, picture).len();
    assert_eq!(names(&picture(0.12, 0.0, 0.5)), 4, "every name at the default");
    assert_eq!(names(&picture(0.12, 1.0, 0.0)), 2, "Dry names the tone alone");
}
