//! Tests for the taps face on the canvas: its layout, its handles' places,
//! its labels, and its still picture.

use super::*;
use crate::face::{Archetype, FaceView};
use loom_style::DARK;

/// A taps face's view, `width` by `height` grid units, with one row of
/// readouts.
fn view() -> FaceView {
    FaceView {
        archetype: Archetype::Taps,
        width: 9,
        height: 5,
        handles: Vec::new(),
        readout_rows: 1,
        legend: Vec::new(),
        measured: false,
        name: "Delay Line taps".to_string(),
    }
}

/// The Delay Line's face at 100% zoom: 9 by 5 units.
fn delay_line_rect() -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(135.0, 75.0))
}

/// The Delay Line's picture: one stem at 200 ms on 0.1 ms to 2 s.
fn delay_line() -> EchoPicture {
    let at = crate::face::log_position(0.2, [0.0001, 2.0]);
    EchoPicture {
        ends: ["0.1 ms".to_string(), "2 s".to_string()],
        decades: [(0.001, "1 ms"), (0.01, "10 ms"), (0.1, "100 ms"), (1.0, "1 s")]
            .into_iter()
            .map(|(seconds, label)| Decade {
                at: crate::face::log_position(seconds, [0.0001, 2.0]),
                label: label.to_string(),
            })
            .collect(),
        stems: vec![EchoStem {
            at,
            level: 1.0,
            faded: false,
        }],
    }
}

/// The plot keeps a row under the axis for its ticks and their labels,
/// above the readouts, and a face under 120 by 64 leaves its readouts out
/// (module-faces.md, The taps face, Readouts).
#[test]
fn a_taps_face_keeps_a_label_row_and_drops_its_readouts_when_small() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let row = layout.readouts.expect("135 by 75 shows its readouts");
    assert!(
        axis_y(&layout) + LABEL_BAND <= row.y + 0.01,
        "the labels lie above the readouts"
    );
    assert!(layout.fits);
    let small = Rect::new(Point::new(0.0, 0.0), Size::new(120.0, 56.0));
    let layout = FaceLayout::new(small, &view());
    assert!(layout.fits, "120 by 56 is the smallest a taps face draws");
    assert_eq!(layout.readouts, None, "under 120 by 64 the readouts go");
    let smaller = Rect::new(Point::new(0.0, 0.0), Size::new(120.0, 55.0));
    assert!(!FaceLayout::new(smaller, &view()).fits);
    assert_eq!(Archetype::Taps.min_size(), DARK.faces.min.taps);
}

/// A handle stays one handle radius inside the plot, top and bottom: at
/// level 1 it sits under the plot's top, and at 0 above the axis
/// (module-faces.md, Every handle stays inside the plot).
#[test]
fn a_handle_stays_one_radius_inside_the_plot() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let radius = crate::face::HANDLE_SIZE * 0.5;
    let top = layout.handle_centre(HandlePlace {
        x: 0.5,
        y: 1.0,
        shown: true,
    });
    assert_eq!(top.y, layout.plot.y + radius);
    let bottom = layout.handle_centre(HandlePlace {
        x: 0.5,
        y: 0.0,
        shown: true,
    });
    assert_eq!(bottom.y, axis_y(&layout) - radius);
    assert_eq!(top.x, layout.at(0.5, 0.0).x, "x is its place on the axis");
}

/// The end labels always show, at the axis's ends; a decade label shows
/// only with room on both sides, so on the Delay Line's narrow face the
/// labels never touch (module-faces.md, Decade ticks).
#[test]
fn the_end_labels_show_and_a_decade_label_keeps_its_room() {
    let picture = delay_line();
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let labels = labels(&layout, &picture);
    assert_eq!(labels[0].0, "0.1 ms");
    assert_eq!(labels[0].2, Side::Start);
    assert_eq!(labels[1].0, "2 s");
    assert_eq!(labels[1].2, Side::End);
    let size = crate::tile_text::LABEL_SIZE;
    let boxes: Vec<[f32; 2]> = labels
        .iter()
        .map(|(text, at, side)| {
            let width = crate::scene::text_width(text, size);
            match side {
                Side::Start => [at.x, at.x + width],
                Side::Centre => [at.x - width * 0.5, at.x + width * 0.5],
                Side::End => [at.x - width, at.x],
            }
        })
        .collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            let gap = (b[0] - a[1]).max(a[0] - b[1]);
            assert!(
                gap >= DARK.faces.taps.label_room - 0.01 || i == 0 && boxes.len() == 2,
                "{labels:?}"
            );
        }
    }
    // A wide face, the Delay's 360 px, has room for more of them.
    let wide = Rect::new(Point::new(0.0, 0.0), Size::new(360.0, 90.0));
    let wide_layout = FaceLayout::new(wide, &view());
    assert!(super::labels(&wide_layout, &picture).len() > labels.len());
}

/// The picture: the axis, a tick at each decade, the stem from the axis to
/// its level in the audio colour, and the handle; at the Reduced step, the
/// axis and the first stem only. No part is white.
#[test]
fn the_stem_stands_on_the_axis_at_its_level() {
    let picture = delay_line();
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let place = HandlePlace {
        x: picture.stems[0].at,
        y: 1.0,
        shown: true,
    };
    let style = &DARK;
    let mut shapes = Vec::new();
    build(&layout, &picture, &[place], &[], true, style, &mut shapes);
    // Axis, four ticks, one stem, one handle.
    assert_eq!(shapes.len(), 1 + 4 + 1 + 1);
    let audio = loom_ui::paint::packed(style.signal(SignalRole::Audio));
    let stem = shapes.iter().find(|s| s.fill() == audio).expect("the stem");
    let [left, top, width, height] = stem.rect();
    let x = layout.at(picture.stems[0].at, 0.0).x;
    assert!((left + width * 0.5 - x).abs() < 0.01);
    assert!((top - layout.plot.y).abs() < 0.01, "level 1 reaches the plot's top");
    assert!((top + height - axis_y(&layout)).abs() < 0.01);
    let white = loom_ui::paint::packed(Color::WHITE);
    assert!(shapes.iter().all(|s| s.fill() != white && s.border() != white));
    let mut reduced = Vec::new();
    build(&layout, &picture, &[place], &[], false, style, &mut reduced);
    assert_eq!(reduced.len(), 2, "the axis and the first stem");
}

/// A band is drawn first, under the axis and the stem, from one place on
/// the axis to the other, the plot's height, with its two edge lines; at
/// the Reduced step there is none (module-faces.md, The band shows
/// modulation).
#[test]
fn a_band_lies_under_the_stem_from_its_anchor_to_the_time_used() {
    let picture = delay_line();
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let style = &DARK;
    let band = [0.4, 0.7];
    let mut shapes = Vec::new();
    build(&layout, &picture, &[], &[band], true, style, &mut shapes);
    let fill = loom_ui::paint::packed(style.face_band());
    let at = shapes.iter().position(|s| s.fill() == fill).expect("the band");
    assert_eq!(at, 0, "the band is under every other mark");
    let [left, top, width, height] = shapes[at].rect();
    assert!((left - layout.at(band[0], 0.0).x).abs() < 0.01);
    assert!((left + width - layout.at(band[1], 0.0).x).abs() < 0.01);
    assert!((top - layout.plot.y).abs() < 0.01 && (top + height - axis_y(&layout)).abs() < 0.01);
    let edge = loom_ui::paint::packed(style.roles.assignment);
    assert_eq!(
        shapes.iter().filter(|s| s.fill() == edge).count(),
        2,
        "an edge at each end"
    );
    let mut reduced = Vec::new();
    build(&layout, &picture, &[], &[band], false, style, &mut reduced);
    assert!(reduced.iter().all(|s| s.fill() != fill));
}
