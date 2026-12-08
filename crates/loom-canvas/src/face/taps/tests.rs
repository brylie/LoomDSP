//! Tests for the taps face on the canvas: its layout, its handles' places,
//! its labels, and its still picture.

use super::*;
use crate::face::{Archetype, FaceView};
use loom_style::DARK;
use loom_ui::paint::Shape;

/// A taps face's view, 9 by 5 grid units, with one row of readouts.
fn view() -> FaceView {
    view_of(false)
}

/// A taps face's view, signed when `signed` is true, as the All-Pass's is.
fn view_of(signed: bool) -> FaceView {
    FaceView {
        archetype: Archetype::Taps(signed),
        width: 9,
        height: 5,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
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
            holds_handle: true,
        }],
        ..EchoPicture::default()
    }
}

/// What `build` puts in each list: the shapes under the lines, the lines,
/// and the shapes over them.
fn drawn(
    layout: &FaceLayout,
    picture: &EchoPicture,
    handles: &[HandlePlace],
    bands: &[[f32; 2]],
    full: bool,
) -> (Vec<Shape>, Vec<Segment>, Vec<Shape>) {
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = crate::face::Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    build(layout, picture, handles, bands, full, &DARK, &mut out);
    (shapes, lines, over)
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
    assert_eq!(Archetype::Taps(false).min_size(), DARK.faces.min.taps);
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
    let (shapes, lines, over) = drawn(&layout, &picture, &[place], &[], true);
    // Axis, four ticks, and one stem; the handle over them.
    assert_eq!(shapes.len(), 1 + 4 + 1);
    assert_eq!(over.len(), 1, "the handle");
    assert!(lines.is_empty(), "one stem merges with nothing");
    let audio = loom_ui::paint::packed(style.signal(SignalRole::Audio));
    let stem = shapes.iter().find(|s| s.fill() == audio).expect("the stem");
    let [left, top, width, height] = stem.rect();
    let x = layout.at(picture.stems[0].at, 0.0).x;
    assert!((left + width * 0.5 - x).abs() < 0.01);
    assert!((top - layout.plot.y).abs() < 0.01, "level 1 reaches the plot's top");
    assert!((top + height - axis_y(&layout)).abs() < 0.01);
    let white = loom_ui::paint::packed(Color::WHITE);
    assert!(
        shapes
            .iter()
            .chain(&over)
            .all(|s| s.fill() != white && s.border() != white)
    );
    let (reduced, _, reduced_over) = drawn(&layout, &picture, &[place], &[], false);
    assert_eq!(reduced.len(), 2, "the axis and the first stem");
    assert!(reduced_over.is_empty());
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
    let (shapes, _, _) = drawn(&layout, &picture, &[], &[band], true);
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
    let (reduced, _, _) = drawn(&layout, &picture, &[], &[band], false);
    assert!(reduced.iter().all(|s| s.fill() != fill));
}

/// The All-Pass's picture at a gain of 0.5 and 10 ms on 0.1 ms to 200 ms:
/// -0.5 at time 0, at the axis start, then 0.75 at 10 ms, which holds the
/// handle, and each later echo at half the one before.
fn all_pass() -> EchoPicture {
    let axis = [0.0001, 0.2];
    let mut stems = vec![EchoStem {
        at: 0.0,
        level: -0.5,
        faded: false,
        holds_handle: false,
    }];
    stems.extend((1..=10).map(|k| EchoStem {
        at: crate::face::log_position(0.01 * k as f32, axis),
        level: 0.75 * 0.5f32.powi(k - 1),
        faded: false,
        holds_handle: k == 1,
    }));
    EchoPicture {
        ends: ["0.1 ms".to_string(), "200 ms".to_string()],
        stems,
        first_echo: 1,
        ..EchoPicture::default()
    }
}

/// At the Reduced step the All-Pass keeps its stem at 0, hollow at the
/// axis start, which shows the sign, and its first echo, solid above the
/// axis at 10 ms, which says its time; no later echo, and no handle
/// (module-faces.md, The taps face, Drawing).
#[test]
fn a_reduced_all_pass_keeps_its_stem_at_0_and_its_first_echo() {
    let layout = FaceLayout::new(delay_line_rect(), &view_of(true));
    let axis = axis_y(&layout);
    let picture = all_pass();
    let place = HandlePlace {
        x: picture.stems[1].at,
        y: 0.75,
        shown: true,
    };
    let (shapes, lines, over) = drawn(&layout, &picture, &[place], &[], false);
    let audio = loom_ui::paint::packed(DARK.signal(SignalRole::Audio));
    let hollow: Vec<_> = shapes.iter().filter(|s| s.border() == audio).collect();
    assert_eq!(hollow.len(), 1, "the stem at 0");
    let [left, top, width, _] = hollow[0].rect();
    let start = layout.at(0.0, 0.0).x;
    assert!((left + width * 0.5 - start).abs() < 0.01, "at the axis start");
    assert!((top - axis).abs() < 0.01, "hanging from the axis");
    let solid: Vec<_> = shapes.iter().filter(|s| s.fill() == audio).collect();
    assert_eq!(solid.len(), 1, "the first echo, and no later one");
    let [left, top, width, height] = solid[0].rect();
    let at = layout.at(crate::face::log_position(0.01, [0.0001, 0.2]), 0.0).x;
    assert!((left + width * 0.5 - at).abs() < 0.01, "at T, 10 ms");
    assert!(top < axis && (top + height - axis).abs() < 0.01, "standing on the axis");
    assert!(lines.is_empty() && over.is_empty(), "no falling line and no handle");
}

/// A signed face puts its axis at the plot's middle, its labels still
/// under the plot; a negative stem hangs below the axis, hollow, and a
/// positive one stands above it, solid; its handle stays above the axis
/// (module-faces.md, The stems).
#[test]
fn a_signed_faces_negative_stem_hangs_below_its_axis_hollow() {
    let layout = FaceLayout::new(delay_line_rect(), &view_of(true));
    let middle = layout.plot.y + layout.plot.height * 0.5;
    assert_eq!(axis_y(&layout), middle);
    let picture = all_pass();
    let labels = super::labels(&layout, &picture);
    assert!(
        labels
            .iter()
            .all(|(_, at, _)| at.y > layout.plot.y + layout.plot.height)
    );
    let (shapes, _, _) = drawn(&layout, &picture, &[], &[], true);
    let audio = loom_ui::paint::packed(DARK.signal(SignalRole::Audio));
    let hollow = shapes.iter().find(|s| s.border() == audio).expect("the negative stem");
    let [_, top, width, height] = hollow.rect();
    assert_eq!(hollow.fill(), loom_ui::paint::packed(Color::TRANSPARENT));
    assert_eq!(width, DARK.faces.taps.hollow_width);
    assert!((top - middle).abs() < 0.01, "it hangs from the axis");
    assert!(
        (height - layout.plot.height * 0.25).abs() < 0.01,
        "-0.5 reaches halfway down"
    );
    let first = shapes.iter().find(|s| s.fill() == audio).expect("the first echo");
    let [_, top, _, height] = first.rect();
    assert!(
        (top + height - middle).abs() < 0.01 && top < middle,
        "it stands on the axis"
    );
    let handle = layout.handle_centre(HandlePlace {
        x: picture.stems[1].at,
        y: 0.75,
        shown: true,
    });
    assert!(handle.y + crate::face::HANDLE_SIZE * 0.5 <= middle + 0.01);
}

/// Stems closer than the gap merge into one dashed falling line through
/// their sizes, above the axis even where a level is negative, with a cap
/// at the last echo; a stem that holds a handle is drawn however close; and
/// no face draws more than 64 stems (module-faces.md, Close stems merge).
#[test]
fn close_stems_merge_into_a_falling_line_with_a_cap() {
    let layout = FaceLayout::new(delay_line_rect(), &view_of(true));
    let picture = all_pass();
    let drawn_flags = drawn_stems(&layout, &picture.stems);
    assert!(drawn_flags[1], "the stem that holds the handle");
    assert!(!drawn_flags[10], "90 ms and 100 ms are under 3 px apart here");
    let xs: Vec<f32> = picture.stems.iter().map(|stem| layout.at(stem.at, 0.0).x).collect();
    let kept: Vec<f32> = xs
        .iter()
        .zip(&drawn_flags)
        .filter(|(_, d)| **d)
        .map(|(x, _)| *x)
        .collect();
    for pair in kept.windows(2) {
        assert!(pair[1] - pair[0] >= DARK.faces.taps.stem_gap, "{kept:?}");
    }
    let (_, lines, over) = drawn(&layout, &picture, &[], &[], true);
    assert!(!lines.is_empty(), "the falling line");
    let axis = axis_y(&layout);
    assert!(lines.iter().all(|line| {
        let (from, to) = line.ends();
        from.y <= axis && to.y <= axis
    }));
    let last = layout.at(picture.stems[10].at, 0.0).x;
    assert!(over.iter().any(|cap| {
        let [left, _, width, height] = cap.rect();
        (left + width * 0.5 - last).abs() < 0.01 && (height - DARK.faces.taps.cap).abs() < 0.01
    }));
    // A thousand stems an equal step apart on the line's own axis: 64
    // drawn, the rest merged.
    let many: Vec<EchoStem> = (0..1000)
        .map(|i| EchoStem {
            at: i as f32 / 999.0,
            level: 0.5,
            faded: false,
            holds_handle: false,
        })
        .collect();
    let wide = Rect::new(Point::new(0.0, 0.0), Size::new(100_000.0, 75.0));
    let wide_layout = FaceLayout::new(wide, &view());
    let count = drawn_stems(&wide_layout, &many).iter().filter(|d| **d).count();
    assert_eq!(count, MAX_STEMS);
}

/// A signed face's axis does not move with the gain: at 0.5, 0, and -0.5
/// it is at the same y, the plot's middle; and a stem of level -1 reaches
/// the plot's bottom edge (module-faces.md, The stems).
#[test]
fn a_signed_faces_axis_stays_put_and_minus_one_reaches_the_bottom() {
    let layout = FaceLayout::new(delay_line_rect(), &view_of(true));
    let axes: Vec<f32> = [0.5f32, 0.0, -0.5]
        .into_iter()
        .map(|gain| {
            let picture = EchoPicture {
                stems: vec![EchoStem {
                    at: 0.0,
                    level: -gain,
                    faded: false,
                    holds_handle: false,
                }],
                ..all_pass()
            };
            let (shapes, _, _) = drawn(&layout, &picture, &[], &[], true);
            let axis = loom_ui::paint::packed(DARK.faces.line.axis);
            let [_, top, _, height] = shapes.iter().find(|s| s.fill() == axis).expect("the axis").rect();
            top + height * 0.5
        })
        .collect();
    assert!(axes.iter().all(|&y| (y - axes[0]).abs() < 0.01), "{axes:?}");
    assert!((axes[0] - (layout.plot.y + layout.plot.height * 0.5)).abs() < 0.01);
    let deepest = EchoPicture {
        stems: vec![EchoStem {
            at: 0.5,
            level: -1.0,
            faded: false,
            holds_handle: false,
        }],
        ..all_pass()
    };
    let (shapes, _, _) = drawn(&layout, &deepest, &[], &[], true);
    let audio = loom_ui::paint::packed(DARK.signal(SignalRole::Audio));
    let [_, top, _, height] = shapes.iter().find(|s| s.border() == audio).expect("the stem").rect();
    assert!((top + height - (layout.plot.y + layout.plot.height)).abs() < 0.01);
}

/// The hollow mark is a ring the size of every handle with an empty centre,
/// in the value colour, over a dashed guide in the dim token down to the
/// axis; a handle past an end has an arrow pointing out on its inner side,
/// inside the plot (module-faces.md, The handles; Marks outside the axis).
#[test]
fn the_hollow_mark_is_a_ring_over_a_guide_and_a_mark_past_the_end_points_out() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let picture = EchoPicture {
        hollow: Some(1),
        past: vec![None, Some(End::High)],
        ..delay_line()
    };
    let time = HandlePlace {
        x: picture.stems[0].at,
        y: 1.0,
        shown: true,
    };
    let feedback = HandlePlace {
        x: 1.0,
        y: 0.5,
        shown: true,
    };
    let (_, lines, over) = drawn(&layout, &picture, &[time, feedback], &[], true);
    let value = loom_ui::paint::packed(DARK.roles.value);
    let ring = over
        .iter()
        .find(|s| s.border() == value && s.fill() == loom_ui::paint::packed(Color::TRANSPARENT))
        .expect("the ring");
    let [left, top, width, _] = ring.rect();
    assert_eq!(width, crate::face::HANDLE_SIZE);
    let centre = layout.handle_centre(feedback);
    assert!((left + width * 0.5 - centre.x).abs() < 0.01);
    let dim = loom_ui::paint::packed(DARK.surfaces.text_dim);
    let guide: Vec<_> = lines.iter().filter(|line| line.colour() == dim).collect();
    assert!(!guide.is_empty(), "the dashed guide");
    assert!(guide.iter().all(|line| {
        let (from, to) = line.ends();
        (from.x - centre.x).abs() < 0.01 && from.y >= top && to.y <= axis_y(&layout) + 0.01
    }));
    let right = layout.plot.x + layout.plot.width;
    // The Time handle, the ring, then the arrow's two arms.
    assert_eq!(over.len(), 4);
    assert!(over[2..].iter().all(|arm| {
        let [left, _, width, _] = arm.rect();
        arm.fill() == value && left + width * 0.5 <= right
    }));
}

/// Beat ticks stand up from the axis, where the decade ticks hang below it,
/// in the same dim token; a tick closer than `beat_gap` to the one drawn
/// before it is left out, and at the Reduced step there are none
/// (module-faces.md, The taps face, Beat ticks).
#[test]
fn beat_ticks_hang_below_the_axis_at_least_their_gap_apart() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let axis = axis_y(&layout);
    // Five places: the second 1 px after the first, so it is left out.
    let first = 0.3;
    let px = 1.0 / layout.plot.width;
    let picture = EchoPicture {
        beats: vec![first, first + px, first + 0.1, first + 0.2, first + 0.2 + 3.0 * px],
        ..delay_line()
    };
    let drawn_x = beat_ticks(&layout, &picture.beats);
    assert_eq!(drawn_x.len(), 3, "the ticks 1 px and 3 px after another are left out");
    assert!(drawn_x.windows(2).all(|pair| pair[1] - pair[0] >= TAPS.beat_gap));
    let (shapes, _, _) = drawn(&layout, &picture, &[], &[], true);
    let dim = loom_ui::paint::packed(DARK.surfaces.text_dim);
    let (no_beats, _, _) = drawn(&layout, &delay_line(), &[], &[], true);
    let marks = |shapes: &[Shape]| -> Vec<[f32; 4]> {
        shapes
            .iter()
            .filter(|s| s.fill() == dim)
            .map(Shape::rect)
            .filter(|[_, top, _, height]| (top - axis).abs() < 0.01 && (height - BEAT_TICK).abs() < 0.01)
            .collect()
    };
    let below = marks(&shapes);
    assert!(marks(&no_beats).is_empty(), "no other mark is a beat tick's length");
    assert_eq!(below.len(), 3, "one tick hanging below the axis for each beat drawn");
    const { assert!(BEAT_TICK < LINE.tick, "shorter than a decade tick") };
    for ([left, _, width, _], x) in below.iter().zip(&drawn_x) {
        assert!((left + width * 0.5 - x).abs() < 0.01);
    }
    // No dim mark that is no stem rises above the axis: the stems of the
    // picture with no beats are the only ones there.
    let rising = |shapes: &[Shape]| {
        shapes
            .iter()
            .filter(|s| s.fill() == dim)
            .map(Shape::rect)
            .filter(|[_, top, _, _]| *top < axis - 0.01)
            .count()
    };
    assert_eq!(rising(&shapes), rising(&no_beats), "no beat tick rises above the axis");
    let (reduced, _, _) = drawn(&layout, &picture, &[], &[], false);
    assert_eq!(reduced.len(), 2, "the axis and the first stem, no beat ticks");
    let (none, _, _) = drawn(&layout, &delay_line(), &[], &[], true);
    assert_eq!(
        shapes.len(),
        none.len() + 3,
        "a picture with no beats has no beat ticks"
    );
}

/// The All-Pass at a gain of -0.95: its echoes alternate in sign, and the
/// merged ones fall into one line through their sizes above the axis,
/// which never crosses it (module-faces.md, Close stems merge).
#[test]
fn an_alternating_all_pass_merges_into_a_line_above_its_axis() {
    let axis_ends = [0.0001, 0.2];
    let gain = -0.95_f32;
    let mut stems = vec![EchoStem {
        at: 0.0,
        level: -gain,
        faded: false,
        holds_handle: false,
    }];
    stems.extend((1..=20).map(|k| EchoStem {
        at: crate::face::log_position(0.01 * k as f32, axis_ends),
        level: (1.0 - gain * gain) * gain.powi(k - 1),
        faded: false,
        holds_handle: k == 1,
    }));
    let picture = EchoPicture { stems, ..all_pass() };
    let layout = FaceLayout::new(delay_line_rect(), &view_of(true));
    let (_, lines, _) = drawn(&layout, &picture, &[], &[], true);
    assert!(!lines.is_empty(), "the close echoes merge");
    let axis = axis_y(&layout);
    assert!(lines.iter().all(|line| {
        let (from, to) = line.ends();
        from.y <= axis && to.y <= axis
    }));
}
