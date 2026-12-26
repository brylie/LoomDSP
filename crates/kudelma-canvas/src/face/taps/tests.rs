//! Tests for the taps face on the canvas: its layout, its handles' places,
//! its labels, and its still picture.

use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;
use kudelma_ui::paint::Shape;

/// A taps face's view, 9 by 5 grid units, with one row of readouts.
fn view() -> FaceView {
    view_of(false)
}

/// A taps face's view, signed when `signed` is true, as the All-Pass's is.
fn view_of(signed: bool) -> FaceView {
    FaceView {
        archetype: Archetype::Taps { signed, band: 0 },
        width: 9,
        height: 5,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Simple Delay taps".to_string(),
    }
}

/// The Simple Delay's face at 100% zoom: 9 by 5 units.
fn delay_line_rect() -> Rect {
    Rect::new(Point::new(0.0, 0.0), Size::new(180.0, 100.0))
}

/// The Simple Delay's picture: one stem at 200 ms on 0.1 ms to 2 s.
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
            kind: EchoKind::Plain,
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
    build(layout, picture, bands, full, &DARK, &mut out);
    if full {
        let value = crate::face::FaceValue {
            handles: handles.to_vec(),
            picture: crate::face::FacePicture::Taps(picture.clone()),
            ..Default::default()
        };
        over.extend(crate::face::handle::tests::lit_marks(layout, &value, &DARK));
    }
    (shapes, lines, over)
}

/// The plot keeps a row under the axis for its ticks and their labels,
/// above the readouts, and a face under 160 by 86 leaves its readouts out
/// (module-faces.md, The taps face, Readouts).
#[test]
fn a_taps_face_keeps_a_label_row_and_drops_its_readouts_when_small() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let row = layout.readouts.expect("180 by 100 shows its readouts");
    assert!(
        axis_y(&layout) + LABEL_BAND <= row.y + 0.01,
        "the labels lie above the readouts"
    );
    assert!(layout.fits);
    let small = Rect::new(Point::new(0.0, 0.0), Size::new(160.0, 75.0));
    let layout = FaceLayout::new(small, &view());
    assert!(layout.fits, "160 by 75 is the smallest a taps face draws");
    assert_eq!(layout.readouts, None, "under 160 by 86 the readouts go");
    let smaller = Rect::new(Point::new(0.0, 0.0), Size::new(160.0, 74.0));
    assert!(!FaceLayout::new(smaller, &view()).fits);
    assert_eq!(
        Archetype::Taps { signed: false, band: 0 }.min_size(),
        DARK.faces.min.taps
    );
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
        lifted: None,
    });
    assert_eq!(top.y, layout.plot.y + radius);
    let bottom = layout.handle_centre(HandlePlace {
        x: 0.5,
        y: 0.0,
        shown: true,
        lifted: None,
    });
    assert_eq!(bottom.y, axis_y(&layout) - radius);
    assert_eq!(top.x, layout.at(0.5, 0.0).x, "x is its place on the axis");
}

/// The end labels always show, at the axis's ends; a decade label shows
/// only with room on both sides, so on the Simple Delay's narrow face the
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
        lifted: None,
    };
    let style = &DARK;
    let (shapes, lines, over) = drawn(&layout, &picture, &[place], &[], true);
    // Axis, four ticks, and one stem; the handle over them.
    assert_eq!(shapes.len(), 1 + 4 + 1);
    assert_eq!(over.len(), 2, "the handle and its gap");
    assert!(lines.is_empty(), "one stem merges with nothing");
    let audio = kudelma_ui::paint::packed(style.signal(SignalRole::Audio));
    let stem = shapes.iter().find(|s| s.fill() == audio).expect("the stem");
    let [left, top, width, height] = stem.rect();
    let x = layout.at(picture.stems[0].at, 0.0).x;
    assert!((left + width * 0.5 - x).abs() < 0.01);
    assert!((top - layout.plot.y).abs() < 0.01, "level 1 reaches the plot's top");
    assert!((top + height - axis_y(&layout)).abs() < 0.01);
    let white = kudelma_ui::paint::packed(Color::WHITE);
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
    let fill = kudelma_ui::paint::packed(style.face_band());
    let at = shapes.iter().position(|s| s.fill() == fill).expect("the band");
    assert_eq!(at, 0, "the band is under every other mark");
    let [left, top, width, height] = shapes[at].rect();
    assert!((left - layout.at(band[0], 0.0).x).abs() < 0.01);
    assert!((left + width - layout.at(band[1], 0.0).x).abs() < 0.01);
    assert!((top - layout.plot.y).abs() < 0.01 && (top + height - axis_y(&layout)).abs() < 0.01);
    let edge = kudelma_ui::paint::packed(style.roles.assignment);
    assert_eq!(
        shapes.iter().filter(|s| s.fill() == edge).count(),
        2,
        "an edge at each end"
    );
    let (reduced, _, _) = drawn(&layout, &picture, &[], &[band], false);
    assert!(reduced.iter().all(|s| s.fill() != fill));
}

/// The All-Pass's picture at a gain of 0.5 and 10 ms on 0.1 ms to 200 ms:
/// -0.5 at time 0, before the axis, then 0.75 at 10 ms, which holds the
/// handle, and each later echo at half the one before.
fn all_pass() -> EchoPicture {
    let axis = [0.0001, 0.2];
    let mut stems = vec![EchoStem {
        at: BEFORE_AXIS,
        level: -0.5,
        faded: false,
        kind: EchoKind::Plain,
        holds_handle: false,
    }];
    stems.extend((1..=10).map(|k| EchoStem {
        at: crate::face::log_position(0.01 * k as f32, axis),
        level: 0.75 * 0.5f32.powi(k - 1),
        faded: false,
        kind: EchoKind::Plain,
        holds_handle: k == 1,
    }));
    EchoPicture {
        ends: ["0.1 ms".to_string(), "200 ms".to_string()],
        stems,
        first_echo: 1,
        ..EchoPicture::default()
    }
}

/// At the Reduced step the All-Pass keeps its stem at 0, hollow in its
/// own column, which shows the sign, and its first echo, solid above the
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
        lifted: None,
    };
    let (shapes, lines, over) = drawn(&layout, &picture, &[place], &[], false);
    let audio = kudelma_ui::paint::packed(DARK.signal(SignalRole::Audio));
    let hollow: Vec<_> = shapes.iter().filter(|s| s.border() == audio).collect();
    assert_eq!(hollow.len(), 1, "the stem at 0");
    let [left, top, width, _] = hollow[0].rect();
    let column = layout.well().x + TAPS.direct[0];
    assert!((left + width * 0.5 - column).abs() < 0.01, "in its column");
    assert!(column + width < layout.plot.x, "before the axis");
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
    let audio = kudelma_ui::paint::packed(DARK.signal(SignalRole::Audio));
    let hollow = shapes.iter().find(|s| s.border() == audio).expect("the negative stem");
    let [_, top, width, height] = hollow.rect();
    assert_eq!(hollow.fill(), kudelma_ui::paint::packed(Color::TRANSPARENT));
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
        lifted: None,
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
            kind: EchoKind::Plain,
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
                    kind: EchoKind::Plain,
                    holds_handle: false,
                }],
                ..all_pass()
            };
            let (shapes, _, _) = drawn(&layout, &picture, &[], &[], true);
            let axis = kudelma_ui::paint::packed(DARK.faces.line.axis);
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
            kind: EchoKind::Plain,
            holds_handle: false,
        }],
        ..all_pass()
    };
    let (shapes, _, _) = drawn(&layout, &deepest, &[], &[], true);
    let audio = kudelma_ui::paint::packed(DARK.signal(SignalRole::Audio));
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
        lifted: None,
    };
    let feedback = HandlePlace {
        x: 1.0,
        y: 0.5,
        shown: true,
        lifted: None,
    };
    let (_, _, over) = drawn(&layout, &picture, &[time, feedback], &[], true);
    let value = kudelma_ui::paint::packed(DARK.roles.value);
    let ring = over
        .iter()
        .find(|s| s.border() == value && s.fill() == kudelma_ui::paint::packed(Color::TRANSPARENT))
        .expect("the ring");
    let [left, top, width, _] = ring.rect();
    assert_eq!(width, crate::face::HANDLE_SIZE);
    let centre = layout.handle_centre(feedback);
    assert!((left + width * 0.5 - centre.x).abs() < 0.01);
    let dim = kudelma_ui::paint::packed(DARK.surfaces.text_dim);
    let guide: Vec<_> = over.iter().filter(|dash| dash.fill() == dim).collect();
    assert!(!guide.is_empty(), "the dashed guide");
    assert!(guide.iter().all(|dash| {
        let dash = box_of(dash);
        (dash.center_x() - centre.x).abs() < 0.01 && dash.y >= top && dash.y + dash.height <= axis_y(&layout) + 1.0
    }));
    let marks: Vec<_> = over.iter().filter(|shape| shape.fill() != dim).collect();
    let right = layout.plot.x + layout.plot.width;
    // The Time handle and the ring, each with its gap, then the arrow's
    // two arms.
    assert_eq!(marks.len(), 6);
    assert!(marks[4..].iter().all(|arm| {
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
    let dim = kudelma_ui::paint::packed(DARK.surfaces.text_dim);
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
        kind: EchoKind::Plain,
        holds_handle: false,
    }];
    stems.extend((1..=20).map(|k| EchoStem {
        at: crate::face::log_position(0.01 * k as f32, axis_ends),
        level: (1.0 - gain * gain) * gain.powi(k - 1),
        faded: false,
        kind: EchoKind::Plain,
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

/// A Reverb-like picture: one early stem and a tail falling from 0.3 to
/// 0.9 across the axis, bright for its first half.
fn with_tail() -> EchoPicture {
    EchoPicture {
        tail: Some(EchoTail {
            points: vec![[0.3, 1.0], [0.6, 0.5], [0.9, 0.0]],
            bright: 0.5,
        }),
        ..delay_line()
    }
}

/// The tail is part of the still picture: one line piece per pair of
/// points, the first in the audio colour and the last faded toward the dim
/// token, as Damping dims the tail (reverb.md, The taps face).
#[test]
fn the_tail_fades_from_bright_to_dim() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let (_, plain, _) = drawn(&layout, &delay_line(), &[], &[], true);
    let (_, lines, _) = drawn(&layout, &with_tail(), &[], &[], true);
    assert_eq!(lines.len(), plain.len() + 2);
    let audio = kudelma_ui::paint::packed(DARK.signal(kudelma_style::SignalRole::Audio));
    assert!(lines.iter().any(|line| line.colour() == audio));
    assert!(
        lines
            .iter()
            .all(|line| line.colour() != kudelma_ui::paint::packed(DARK.surfaces.text))
    );
}

/// The fade is measured along the drawn line, not in time: the time axis
/// is a log scale, so a fade in time would crowd into the last few px.
/// Points even in time crowd to the right on a log axis; with half the
/// tail bright, a piece 40% of the way in time is already past half the
/// drawn length, so it is dimmed.
#[test]
fn the_fade_runs_along_the_drawn_tail() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let last = 19.0_f32;
    let points = (0..20)
        .map(|i| {
            let share = i as f32 / last;
            [0.3 + 0.6 * (1.0 + 9.0 * share).log10(), 1.0 - share]
        })
        .collect();
    let picture = EchoPicture {
        tail: Some(EchoTail { points, bright: 0.5 }),
        ..delay_line()
    };
    let (_, lines, _) = drawn(&layout, &picture, &[], &[], true);
    let tail = &lines[lines.len() - 19..];
    let audio = kudelma_ui::paint::packed(DARK.signal(kudelma_style::SignalRole::Audio));
    assert_eq!(tail[0].colour(), audio);
    assert_ne!(tail[7].colour(), audio, "40% of the time is past half the line");
    let dim = kudelma_ui::paint::packed(DARK.surfaces.text_dim);
    assert_eq!(tail[tail.len() - 1].colour(), dim, "the damped end is dim");
    assert_eq!(tail[tail.len() / 2 + 3].colour(), dim, "past the short fade, dim");
}

/// The running edge is one white dot on the tail while it runs, and
/// nothing while it rests or when the face has no tail.
#[test]
fn the_edge_is_one_dot_on_the_tail_while_it_runs() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let picture = with_tail();
    assert!(marks(&layout, &picture, &TapsLive::default(), &DARK).is_empty());
    let running = TapsLive {
        edge: Some(0.5),
        ..TapsLive::default()
    };
    assert!(marks(&layout, &delay_line(), &running, &DARK).is_empty());
    let shapes = marks(&layout, &picture, &running, &DARK);
    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].fill(), kudelma_ui::paint::packed(DARK.faces.now));
    let [x, _, width, _] = shapes[0].rect();
    let middle = layout.at(0.6, 0.0).x;
    assert!((x + width * 0.5 - middle).abs() < 1e-3, "halfway along the tail");
}

/// With reduced motion the edge does not run: while sound comes in, the
/// tail's first tenth is lit white, by a few still dots on the line; at
/// rest nothing is drawn and the face asks for no frames.
#[test]
fn with_reduced_motion_the_tails_start_glows_still() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let picture = with_tail();
    let glow = TapsLive {
        glow: true,
        ..TapsLive::default()
    };
    assert!(glow.shows());
    assert!(!TapsLive::default().shows(), "at rest");
    let shapes = marks(&layout, &picture, &glow, &DARK);
    assert!(shapes.len() > 2, "{}", shapes.len());
    // Joined: each dot overlaps the next, so they read as one segment.
    for pair in shapes.windows(2) {
        let ([a, ay, w, _], [b, by, _, _]) = (pair[0].rect(), pair[1].rect());
        assert!(((b - a).powi(2) + (by - ay).powi(2)).sqrt() < w, "a gap");
    }
    let now = kudelma_ui::paint::packed(DARK.faces.now);
    assert!(shapes.iter().all(|shape| shape.fill() == now));
    let start = layout.at(0.3, 0.0).x;
    let [x, _, width, _] = shapes[0].rect();
    assert!((x + width * 0.5 - start).abs() < 1e-3, "from the tail's start");
}

/// A face with a title band shows its line as text when its plot would be
/// shorter than `faces.min.band_plot`, even above its kind's minimum size:
/// the band and the readouts take the room a plot needs (module-faces.md,
/// The title band). Prints the least height that keeps the picture at the
/// least width, for the minimum sizes table.
#[test]
fn a_banded_face_too_short_for_its_plot_shows_text() {
    let view = FaceView {
        archetype: Archetype::Taps { signed: false, band: 2 },
        ..view()
    };
    let at = |height: f32| FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(160.0, height)), &view);
    assert!(!at(140.0).fits, "160 by 140 leaves too short a plot");
    assert!(at(400.0).fits);
    let least = (100..400).map(|h| h as f32).find(|h| at(*h).fits).unwrap();
    assert!(at(least).plot.height >= kudelma_style::DARK.faces.min.band_plot);
    println!("least banded taps height at 160 wide: {least}");
}

/// A taps face with no band, the Reverb's since its Mode moved under it,
/// draws its picture at 160 by 80, its smallest size with readouts left
/// out, where the band once left too short a plot (module-faces.md, The
/// band; module designer, 2026-12-21).
#[test]
fn a_face_without_a_band_draws_its_picture_at_160_by_80() {
    let view = FaceView {
        readout_rows: 1,
        ..view()
    };
    let layout = FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(160.0, 80.0)), &view);
    assert!(layout.fits, "{layout:?}");
    assert!(layout.plot.height > 0.0);
}

/// A face whose heights are in dB says so with its floor's label, at the
/// plot's bottom left, just above the axis; a face without one draws none.
#[test]
fn a_face_in_db_labels_its_floor() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    assert!(
        labels(&layout, &delay_line())
            .iter()
            .all(|(text, _, _)| !text.contains("dB"))
    );
    let picture = EchoPicture {
        floor: Some("\u{2212}60 dB".to_string()),
        ..with_tail()
    };
    let shown = labels(&layout, &picture);
    let (_, at, side) = shown.iter().find(|(text, _, _)| *text == "\u{2212}60 dB").unwrap();
    assert_eq!(*side, Side::Start);
    assert!(at.y < layout.at(0.0, 0.0).y, "above the axis");
    assert!(
        at.x >= layout.plot.x && at.x < layout.plot.x + 12.0,
        "at the plot's left"
    );
    // A tap standing under it leaves the label out.
    let mut under = picture.clone();
    under.stems.insert(
        0,
        EchoStem {
            at: 0.01,
            level: 0.8,
            ..EchoStem::default()
        },
    );
    assert!(labels(&layout, &under).iter().all(|(text, _, _)| !text.contains("dB")));
}

/// A shape's box.
fn box_of(shape: &Shape) -> Rect {
    let [x, y, width, height] = shape.rect();
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// Two stems of `kind` at a quarter and three quarters of the axis, after
/// the dry sound, named.
fn copies(kind: EchoKind) -> EchoPicture {
    let stem = |at: f32, level: f32, kind: EchoKind| EchoStem {
        at,
        level,
        faded: true,
        kind,
        holds_handle: false,
    };
    EchoPicture {
        stems: vec![
            stem(0.0, 1.0, EchoKind::Plain),
            stem(0.4, 0.5, kind),
            stem(0.8, 0.25, kind),
        ],
        direct: Some("Dry"),
        first_echo: 1,
        ..delay_line()
    }
}

/// The shapes of `picture` whose middle is within 10 px of `at` and above
/// the axis: its stem, then its dot if it has one.
fn stem_at(layout: &FaceLayout, picture: &EchoPicture, at: f32) -> Vec<Shape> {
    let (shapes, ..) = drawn(layout, picture, &[], &[], true);
    let x = layout.at(at, 0.0).x;
    let near = |shape: &Shape| (box_of(shape).x + box_of(shape).width * 0.5 - x).abs() < 10.0;
    let above = |shape: &Shape| box_of(shape).y + box_of(shape).height * 0.5 < axis_y(layout) - 1.0;
    shapes.into_iter().filter(|s| near(s) && above(s)).collect()
}

/// Each kind of copy has its own shape: a plain stem with nothing on
/// its top, a thinner one for a dulled copy, a wide bar for a smeared one, and
/// a stem off its even place, with a tick there, for one adrift.
#[test]
fn each_kind_of_copy_has_its_own_shape() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let middle = |shape: &Shape| box_of(shape).x + box_of(shape).width * 0.5;
    let x = layout.at(0.4, 0.0).x;

    let plain = stem_at(&layout, &copies(EchoKind::Plain), 0.4);
    assert_eq!(plain.len(), 1, "a line and no dot");
    assert!((box_of(&plain[0]).width - TAPS.stem_width).abs() < 1e-3);

    let dulled = stem_at(&layout, &copies(EchoKind::Dulled(0.5)), 0.4);
    let half = (TAPS.crowd_width + TAPS.stem_width) * 0.5;
    assert!((box_of(&dulled[0]).width - half).abs() < 1e-3);

    let smeared = stem_at(&layout, &copies(EchoKind::Smeared(1.0)), 0.4);
    assert_eq!(smeared.len(), 1);
    assert!((box_of(&smeared[0]).width - TAPS.smear).abs() < 1e-3);

    let picture = copies(EchoKind::Adrift(-1.0));
    let early = stem_at(&layout, &picture, 0.4);
    assert!((middle(&early[0]) - (x - TAPS.adrift)).abs() < 1e-3);
    let (shapes, ..) = drawn(&layout, &picture, &[], &[], true);
    let tick = shapes
        .iter()
        .any(|s| box_of(s).y == axis_y(&layout) && (middle(s) - x).abs() < 1e-3);
    assert!(tick, "its even place keeps a tick below the axis");
}

/// A very quiet copy still shows, at the least height, and a silent one draws
/// nothing (module-faces.md, The taps face, The stems).
#[test]
fn a_very_low_stem_keeps_a_least_height() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let mut picture = copies(EchoKind::Plain);
    let high = |picture: &EchoPicture| {
        let (shapes, ..) = drawn(&layout, picture, &[], &[], true);
        let x = layout.at(0.4, 0.0).x;
        let mut stems = shapes.iter().map(box_of);
        stems
            .find(|at| (at.x + at.width * 0.5 - x).abs() < 1e-3 && at.y < axis_y(&layout) - 0.01)
            .map_or(0.0, |at| at.height)
    };
    let stem = picture.stems.iter().position(|stem| stem.at == 0.4).unwrap();
    picture.stems[stem].level = 0.001;
    assert!((high(&picture) - TAPS.stem_least).abs() < 1e-3);
    picture.stems[stem].level = 0.0;
    assert_eq!(high(&picture), 0.0);
}

/// A copy that merged into the falling line keeps no tick at its even
/// place: a crowd of ticks would be a grey bar under the axis.
#[test]
fn a_merged_copy_adrift_has_no_tick() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let mut picture = copies(EchoKind::Adrift(1.0));
    let ticks = |picture: &EchoPicture| {
        let middle = |shape: &Shape| box_of(shape).x + box_of(shape).width * 0.5;
        let places: Vec<f32> = picture.stems[1..].iter().map(|s| layout.at(s.at, 0.0).x).collect();
        let (shapes, ..) = drawn(&layout, picture, &[], &[], true);
        shapes
            .iter()
            .filter(|s| box_of(s).y == axis_y(&layout) && places.iter().any(|x| (middle(s) - x).abs() < 1e-3))
            .count()
    };
    assert_eq!(ticks(&picture), 2);
    picture.stems[2].at = picture.stems[1].at + TAPS.stem_gap * 0.5 / layout.plot.width;
    assert_eq!(ticks(&picture), 0);
}

/// The dry sound is named beside its stem, and not where another stem
/// comes under the name.
#[test]
fn the_dry_sounds_name_gives_way_to_a_stem() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let mut picture = copies(EchoKind::Plain);
    let named = |picture: &EchoPicture| labels(&layout, picture).iter().any(|(text, ..)| *text == "Dry");
    assert!(named(&picture));
    picture.stems[1].at = 0.05;
    assert!(!named(&picture));
}

/// A sweep draws its band behind the stems, and a white stem for each copy
/// there is now, none at rest.
#[test]
fn a_sweep_draws_its_band_and_each_copy_now() {
    let layout = FaceLayout::new(delay_line_rect(), &view());
    let picture = EchoPicture {
        sweep: Some(EchoSweep {
            band: [0.3, 0.6],
            level: 0.5,
        }),
        ..copies(EchoKind::Plain)
    };
    let (shapes, ..) = drawn(&layout, &picture, &[], &[], true);
    let band = box_of(&shapes[0]);
    assert!((band.x - layout.at(0.3, 0.0).x).abs() < 1e-3);
    assert!((band.x + band.width - layout.at(0.6, 0.0).x).abs() < 1e-3);

    let mut live = TapsLive::default();
    assert!(!live.shows());
    assert!(marks(&layout, &picture, &live, &DARK).is_empty());
    live.copies[..2].copy_from_slice(&[0.35, 0.55]);
    assert!(live.shows());
    let drawn = marks(&layout, &picture, &live, &DARK);
    assert_eq!(drawn.len(), 4, "a line and a dot for each of two copies");
    assert!(
        (box_of(&drawn[0]).y - layout.at(0.35, 0.5).y).abs() < 1e-3,
        "at a copy's level"
    );
}

/// On a signed face the level handle on the direct sound is a short bar on
/// its stem's side of the axis, also at a feedback of 0.
#[test]
fn the_direct_sounds_handle_is_a_bar_below_the_axis() {
    let layout = FaceLayout::new(delay_line_rect(), &view_of(true));
    let picture = EchoPicture {
        bars: vec![true],
        ..all_pass()
    };
    let axis = axis_y(&layout);
    for level in [-0.0, -0.5, -0.95] {
        let place = HandlePlace {
            x: 0.0,
            y: level,
            shown: true,
            lifted: None,
        };
        assert!(handle_centre(&layout, place).y > axis, "level {level}");
        let shape = handle_shape(&layout, &picture, 0, place, &DARK).rect;
        assert_eq!([shape.width, shape.height], DARK.faces.handle.bar);
    }
}

/// A Reverb's picture on a wide face: a gap, five reflections of which the
/// middle three stand close, and a tail grey for its last half.
fn reverb() -> (FaceLayout, EchoPicture) {
    let layout = FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 140.0)),
        &FaceView {
            width: 20,
            height: 7,
            ..view()
        },
    );
    let step = |px: f32| px / layout.plot.width;
    let stem = |at: f32, level: f32| EchoStem {
        at,
        level,
        ..EchoStem::default()
    };
    let picture = EchoPicture {
        stems: vec![
            stem(0.35, 0.8),
            stem(0.42, 0.7),
            stem(0.42 + step(1.0), 0.75),
            stem(0.42 + step(4.0), 0.6),
            stem(0.5, 0.6),
        ],
        tail: Some(EchoTail {
            points: vec![[0.3, 1.0], [0.6, 0.9], [0.8, 0.5], [0.95, 0.0]],
            bright: 0.5,
        }),
        names: Some(&EchoNames {
            gap: "Pre-delay",
            early: "Early reflections",
            tail: "Tail",
            damping: "Damping",
        }),
        ..EchoPicture::default()
    };
    (layout, picture)
}

/// A reverb's crowd stays thin stems with no dash: of two that would touch
/// only the louder is drawn (reverb.md, A crowd of reflections stays stems).
#[test]
fn a_reverbs_crowd_stays_thin_stems() {
    let (layout, picture) = reverb();
    let drawn_alone = drawn_stems(&layout, &picture.stems);
    assert_eq!(drawn_alone, [true, false, false, false, true]);
    assert_eq!(
        crowd(&layout, &picture.stems, &drawn_alone),
        [2, 3],
        "the louder of two"
    );
    let (shapes, lines, _) = drawn(&layout, &picture, &[], &[], true);
    let thin = shapes
        .iter()
        .filter(|s| box_of(s).width == TAPS.crowd_width && box_of(s).height > LINE.tick)
        .count();
    assert_eq!(thin, 2);
    let pieces = picture.tail.as_ref().unwrap().points.len() - 1;
    assert_eq!(lines.len(), pieces, "the tail alone, and no falling line");
}

/// A name shows where it fits and gives way where a mark comes under it:
/// the tail's line lies under "Early reflections" here, a short gap has no
/// room for "Pre-delay", and with no damping nothing is grey to name.
#[test]
fn a_reverbs_names_show_only_where_they_fit() {
    let (layout, mut picture) = reverb();
    let names = |picture: &EchoPicture| -> Vec<&str> {
        part_names(&layout, picture)
            .into_iter()
            .map(|(name, ..)| name)
            .collect()
    };
    assert_eq!(names(&picture), ["Pre-delay", "Tail", "Damping"]);
    let tail = picture.tail.as_mut().unwrap();
    tail.points[0][0] = 0.05;
    tail.bright = 1.0;
    assert_eq!(names(&picture), ["Tail"]);
    assert!(
        damping_line(&layout, &picture, &DARK).is_none(),
        "no line without its word"
    );
}

/// A tail that runs past the axis has an arrow at its handle, and
/// "Damping" and its line stop before the arrow.
#[test]
fn damping_stops_before_the_arrow_past_the_end() {
    let (layout, mut picture) = reverb();
    let tail = picture.tail.as_mut().unwrap();
    tail.points = vec![[0.3, 1.0], [0.99, 0.9], [1.0, 0.0]];
    picture.past = vec![Some(End::High)];
    let place = HandlePlace {
        x: 1.0,
        y: 0.0,
        shown: true,
        lifted: None,
    };
    let mark = handle_shape(&layout, &picture, 0, place, &DARK);
    let arrow = handle_mark(&layout, &picture, (0, place), mark, DARK.roles.value, &DARK)
        .iter()
        .map(|shape| box_of(shape).x)
        .fold(f32::MAX, f32::min);
    let word = damping_place(&layout, &picture).expect("there is room for the word");
    assert!(word.x <= arrow, "{} meets the arrow at {arrow}", word.x);
    let line = box_of(&damping_line(&layout, &picture, &DARK).expect("its line"));
    assert!(line.x + line.width <= arrow);
}

/// "Direct" stands under its column in the row of the axis's labels, at
/// every feedback, also with no stem at 0, and clear of the axis's first
/// label (module-faces.md, The taps face, The direct sound's column).
#[test]
fn direct_is_named_under_its_column() {
    let layout = FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(240.0, 120.0)),
        &FaceView {
            width: 12,
            height: 6,
            ..view_of(true)
        },
    );
    let mut picture = EchoPicture {
        direct: Some("Direct"),
        ..all_pass()
    };
    for silent in [false, true] {
        if silent {
            picture.stems.remove(0);
        }
        let labels = labels(&layout, &picture);
        let named = |text: &str| labels.iter().find(|label| label.0 == text).unwrap().1;
        let (direct, start) = (named("Direct"), named("0.1 ms"));
        assert_eq!(direct.y, start.y, "one row");
        let half = crate::scene::text_width("Direct", crate::tile_text::LABEL_SIZE) * 0.5;
        assert!(direct.x + half < start.x, "clear of the first label");
        assert!(direct.x - half > layout.well().x, "inside the well");
    }
}

/// On a narrow face the direct sound's column leaves no room for both end
/// labels, so the first is left out and nothing runs into the last.
#[test]
fn a_narrow_signed_face_leaves_out_its_first_end_label() {
    let layout = FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(160.0, 120.0)),
        &FaceView {
            width: 8,
            height: 6,
            ..view_of(true)
        },
    );
    let picture = EchoPicture {
        direct: Some("Direct"),
        ..all_pass()
    };
    let texts: Vec<&str> = labels(&layout, &picture).iter().map(|label| label.0).collect();
    assert_eq!(texts, ["200 ms", "Direct"]);
}
