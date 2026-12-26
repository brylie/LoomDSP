use super::*;
use crate::face::{Archetype, FaceView};

/// A number line face, 11 by 3 grid units.
fn face() -> FaceView {
    FaceView {
        archetype: Archetype::NumberLine { named: false },
        width: 11,
        height: 3,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        bars_below: 0,
        name: "Add number line".to_string(),
    }
}

/// Its layout at 100%.
fn layout() -> FaceLayout {
    let face = face();
    FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(220.0, 60.0)), &face)
}

/// One ruler from -1 to 1, ticked at its ends and at 0.
fn picture() -> LinePicture {
    LinePicture {
        rulers: vec![RulerView {
            ticks: [0.0, 0.5, 1.0]
                .into_iter()
                .map(|at| Tick {
                    at,
                    label: String::new(),
                })
                .collect(),
        }],
        zone: Some([0.3, 0.5]),
        zero: Some(0.5),
        ..LinePicture::default()
    }
}

/// A dot at `at` on the first ruler.
fn dot(at: f32, main: bool) -> LineMark {
    LineMark {
        ruler: 0,
        kind: MarkKind::Dot,
        at,
        past: None,
        role: SignalRole::Modulation,
        second: false,
        main,
    }
}

/// A value's place runs from 0 at the ruler's low end to 1 at its high
/// end; past either end it sits there and says which (G23).
#[test]
fn a_place_past_an_end_says_which() {
    assert_eq!(place(0.0, [-1.0, 1.0]), (0.5, None));
    assert_eq!(place(-3.0, [-1.0, 1.0]), (0.0, Some(End::Low)));
    assert_eq!(place(3.0, [-1.0, 1.0]), (1.0, Some(End::High)));
    assert_eq!(place(f32::NAN, [-1.0, 1.0]), (0.0, None));
}

/// A number line meets the minimum size of its own kind, not a response
/// curve's: 120 by 32 px (module-faces.md, A face on a tile).
#[test]
fn a_number_line_fits_at_its_own_minimum() {
    assert!(layout().fits);
}

/// At the Full step the picture has its axis, ticks, zone, and guard line;
/// at the Reduced step only its axis, and of the live marks only the
/// output's dot (rule 7).
#[test]
fn at_the_reduced_step_a_number_line_draws_its_main_mark_only() {
    let style = &kudelma_style::DARK;
    let (layout, picture) = (layout(), picture());
    let mut full = Vec::new();
    build(&layout, &picture, &[], true, style, &mut full);
    let mut reduced = Vec::new();
    build(&layout, &picture, &[], false, style, &mut reduced);
    // Full: the zone, the axis, three ticks, the guard line.
    assert_eq!(full.len(), 6);
    assert_eq!(
        reduced.len(),
        2,
        "the axis, and Divide's guard line, part of its main mark"
    );
    let live = [dot(0.2, false), dot(0.7, true)];
    assert_eq!(
        marks(&layout, &picture, &live, true, style).len(),
        3,
        "an input's dot, the output's ring and dot"
    );
    let main = marks(&layout, &picture, &live, false, style);
    assert_eq!(main.len(), 2, "the output's ring and dot");
}

/// A constant's dot is its handle: at the Full step the handle shows it,
/// so the live dot is not drawn over it; at the Reduced step, with no
/// handle, the dot is the face's main mark.
#[test]
fn a_constants_dot_is_its_handle_at_full() {
    let style = &kudelma_style::DARK;
    let picture = LinePicture {
        dot_is_handle: true,
        ..picture()
    };
    let live = [dot(0.7, true)];
    assert!(marks(&layout(), &picture, &live, true, style).is_empty());
    assert_eq!(marks(&layout(), &picture, &live, false, style).len(), 2);
}

/// A value past an end adds an arrow at that end, two arms, so a player
/// sees it is off the axis (G23).
#[test]
fn a_value_past_an_end_draws_an_arrow_there() {
    let style = &kudelma_style::DARK;
    let past = LineMark {
        past: Some(End::High),
        ..dot(1.0, true)
    };
    assert_eq!(
        marks(&layout(), &picture(), &[past], true, style).len(),
        4,
        "the output's ring and dot, and two arms"
    );
}

/// The arrow of a value past either end stays inside the face's well, both
/// arms, and still lies past the ruler's end.
#[test]
fn an_end_arrow_stays_inside_the_well() {
    let style = &kudelma_style::DARK;
    let layout = layout();
    let area = layout.well();
    for (end, at) in [(End::Low, 0.0), (End::High, 1.0)] {
        let past = LineMark {
            past: Some(end),
            ..dot(at, true)
        };
        let shapes = marks(&layout, &picture(), &[past], true, style);
        let arms: Vec<_> = shapes.iter().filter(|shape| shape.angle() != 0.0).collect();
        assert_eq!(arms.len(), 2, "two arms");
        for arm in arms {
            let [x, y, w, h] = arm.rect();
            let (sin, cos) = arm.angle().sin_cos();
            // A capsule: its core line, turned, and half its width round it.
            let core = (w - h) * 0.5;
            let (across, down) = (core * cos.abs() + h * 0.5, core * sin.abs() + h * 0.5);
            let (middle, level) = (x + w * 0.5, y + h * 0.5);
            assert!(middle - across >= area.x, "past the left edge");
            assert!(middle + across <= area.x + area.width, "past the right edge");
            assert!(level + down <= area.y + area.height, "past the bottom edge");
            let ring = layout.at(at, LEVEL_ONE).y + LINE.output_dot * 0.5;
            assert!(level - down >= ring, "clear of the output's ring");
        }
    }
}

/// Scale's rulers and offset at `to`, ticked at both ends and at 0.
fn scale(to: f32) -> LinePicture {
    let tick = |(at, label): (f32, &str)| Tick {
        at,
        label: label.to_string(),
    };
    let ruler = |labels: [&str; 3]| RulerView {
        ticks: [0.0, 0.5, 1.0].into_iter().zip(labels).map(tick).collect(),
    };
    LinePicture {
        rulers: vec![ruler([""; 3]), ruler(["\u{2212}1", "0", "1"])],
        offset: Some((1, [0.5, to])),
        levels: Levels::Shared,
        ..LinePicture::default()
    }
}

/// On Scale's face the handle hangs straight under its point, so it never
/// reads as another value: clear of the output's ring there, and inside the
/// well with its glow.
#[test]
fn scales_handle_hangs_clear_at_its_true_place() {
    let (layout, handle) = (layout(), &DARK.faces.handle);
    for at in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let place = handle_place(at, 1, 2, Levels::Shared);
        let (point, centre) = (layout.handle_point(place), layout.handle_centre(place));
        assert_eq!(centre.x, point.x, "at its true place across");
        let ring = LINE.output_dot * 0.5;
        assert!(centre.y - point.y >= ring + handle.size * 0.5 + handle.gap);
        let reach = handle.size * 0.5 + handle.gap + handle.glow;
        let well = layout.well();
        assert!(centre.y + reach < well.y + well.height, "the glow is inside the well");
    }
}

/// The number the handle hangs over gives way to it, an end's too, and the
/// others stay.
#[test]
fn a_number_gives_way_to_the_handle_over_it() {
    let layout = layout();
    let shown = |to: f32| -> Vec<String> {
        let picture = scale(to);
        let labels = shown_tick_labels(&layout, &picture, None, &[]);
        labels.map(|(text, _)| text.to_string()).collect()
    };
    assert_eq!(shown(0.5), ["\u{2212}1", "1"]);
    assert_eq!(shown(0.0), ["0", "1"]);
    assert_eq!(shown(1.0), ["\u{2212}1", "0"]);
    assert_eq!(shown(0.75), ["\u{2212}1", "0", "1"]);
}

/// The input's dot and its link stand on the ruler above the numbers, so they
/// hide none of the output's: both end numbers stay with the input at either
/// end.
#[test]
fn the_inputs_dot_hides_no_number_of_the_output() {
    let layout = layout();
    for from in [0.0, 0.05, 0.5, 0.95, 1.0] {
        let link = LineMark {
            kind: MarkKind::Link { from },
            ruler: 1,
            ..dot(0.5, false)
        };
        let input = LineMark {
            ruler: 0,
            ..dot(from, false)
        };
        let output = LineMark {
            ruler: 1,
            ..dot(0.5, true)
        };
        let (picture, marks) = (scale(0.5), [link, input, output]);
        let shown: Vec<&str> = shown_tick_labels(&layout, &picture, None, &marks)
            .map(|(text, _)| text)
            .collect();
        assert_eq!(shown, ["\u{2212}1", "1"], "the input at {from}");
    }
}

/// The arrow of a value past an end keeps clear of a handle that hangs
/// there, and stays inside the well.
#[test]
fn an_end_arrow_keeps_clear_of_the_handle() {
    let layout = layout();
    let well = layout.well();
    for (end, at) in [(End::Low, 0.0), (End::High, 1.0)] {
        for off in [0.0, 0.02, 0.05, 0.1, 0.3] {
            let to = f32::abs(at - off);
            let past = LineMark {
                past: Some(end),
                ruler: 1,
                ..dot(at, true)
            };
            let handle = layout.handle_centre(handle_place(to, 1, 2, Levels::Shared)).x;
            let room = DARK.faces.handle.size * 0.5 + DARK.faces.handle.gap;
            let shapes = marks(&layout, &scale(to), &[past], true, &DARK);
            for arm in shapes.iter().filter(|shape| shape.angle() != 0.0) {
                let [x, _, w, h] = arm.rect();
                let across = (w - h) * 0.5 * arm.angle().cos().abs() + h * 0.5;
                let (left, right) = (x + w * 0.5 - across, x + w * 0.5 + across);
                assert!(left >= well.x && right <= well.x + well.width, "in the well");
                assert!(
                    right <= handle - room || left >= handle + room,
                    "{end:?}, handle at {to}"
                );
            }
        }
    }
}

/// "voice 1" shares its row with the handle and never touches it.
#[test]
fn the_voice_label_keeps_clear_of_the_handle() {
    let layout = layout();
    let half = crate::scene::text_width(VOICE_ONE, crate::tile_text::LABEL_SIZE) * 0.5;
    let mut drawn = 0;
    for out in 0..=20 {
        for to in 0..=20 {
            let (out, to) = (out as f32 / 20.0, to as f32 / 20.0);
            let mark = LineMark {
                ruler: 1,
                ..dot(out, true)
            };
            let Some(label) = voice_label(&layout, &scale(to), &[mark]) else {
                continue;
            };
            drawn += 1;
            let handle = layout.handle_centre(handle_place(to, 1, 2, Levels::Shared)).x;
            let apart = (label.x - handle).abs() - half - DARK.faces.handle.size * 0.5;
            assert!(apart > 0.0, "output {out}, handle {to}: {apart}");
        }
    }
    assert!(drawn > 300, "it is drawn in most places: {drawn} of 441");
}

/// B is dashed in its tint and A solid in its signal colour, so they differ
/// by line and lightness, never by hue (G24); neither is red.
#[test]
fn b_is_dashed_in_its_tint_and_a_is_solid() {
    let style = &kudelma_style::DARK;
    let arrow = |second| LineMark {
        kind: MarkKind::Arrow { from: 0.0 },
        second,
        ..dot(1.0, false)
    };
    let a = marks(&layout(), &picture(), &[arrow(false)], true, style);
    let b = marks(&layout(), &picture(), &[arrow(true)], true, style);
    assert!(
        a.iter()
            .all(|s| s.fill() == kudelma_ui::paint::packed(style.roles.modulation))
    );
    assert!(
        b.iter()
            .all(|s| s.fill() == kudelma_ui::paint::packed(style.roles.modulation_text))
    );
    assert!(b.len() > a.len(), "dashes");
    assert!(
        a.iter()
            .chain(&b)
            .all(|s| s.fill() != kudelma_ui::paint::packed(style.roles.warning))
    );
}

/// No still mark reaches down into the tick labels' row: Divide's guard
/// line ends at the ticks' ends. Letters are no taller than the size's
/// capitals, about 0.72 of it.
#[test]
fn no_still_mark_meets_a_tick_label() {
    let style = &kudelma_style::DARK;
    let layout = layout();
    let size = crate::tile_text::LABEL_SIZE;
    let picture = LinePicture {
        zone: None,
        ..picture()
    };
    let mut shapes = Vec::new();
    build(&layout, &picture, &[], true, style, &mut shapes);
    let letters = label_row(&picture, point(&layout, &picture, 0, 0.0)) - 0.36 * size;
    for shape in &shapes {
        let [_, y, width, height] = shape.rect();
        let (sin, cos) = shape.angle().sin_cos();
        let half = 0.5 * (width * sin.abs() + height * cos.abs());
        let centre = y + 0.5 * height;
        assert!(centre + half <= letters, "{shape:?} ends over {letters}");
    }
}

/// No tick label meets the arrow a value past either end draws: a label
/// at an end moves in until its box lies inside the ruler's span, and an
/// end arrow lies past the ruler's end (navigator, #947 Checkpoint A).
#[test]
fn no_tick_label_meets_an_end_arrow() {
    let style = &kudelma_style::DARK;
    let layout = layout();
    let picture = LinePicture {
        rulers: vec![RulerView {
            ticks: [(0.0, "C-1"), (0.5, "C4"), (0.97, "1.0 kHz"), (1.0, "C9")]
                .into_iter()
                .map(|(at, label)| Tick {
                    at,
                    label: label.to_string(),
                })
                .collect(),
        }],
        ..LinePicture::default()
    };
    let (left, right) = (layout.at(0.0, 0.0).x, layout.at(1.0, 0.0).x);
    let size = crate::tile_text::LABEL_SIZE;
    for (text, anchor) in tick_labels(&layout, &picture) {
        let half = crate::scene::text_width(text, size) * 0.5;
        assert!(
            anchor.x - half >= left + 2.0 && anchor.x + half <= right - 2.0,
            "{text} stays 2 px or more inside the ruler"
        );
    }
    // Every arm of the end arrows lies past the ruler's ends.
    let past = |end, at| LineMark {
        past: Some(end),
        ..dot(at, true)
    };
    let shapes = marks(
        &layout,
        &picture,
        &[past(End::Low, 0.0), past(End::High, 1.0)],
        true,
        style,
    );
    let arms: Vec<_> = shapes
        .iter()
        .filter(|shape| shape.radius() < style.faces.line.dot * 0.5)
        .collect();
    assert_eq!(arms.len(), 4, "two arms at each end");
    for arm in arms {
        let [x, _, w, _] = arm.rect();
        let centre = x + w * 0.5;
        assert!(centre < left || centre > right, "an arm at {centre} lies past an end");
    }
}

/// A, B, and the output read apart by form, not colour alone: B's dot is
/// a hollow ring, drawn first so A's draws over it at a shared place, and
/// the output's dot is larger and ringed (WCAG 2.2, SC 1.4.1; #947 fixes,
/// item 3).
#[test]
fn a_b_and_the_output_differ_by_form() {
    let style = &kudelma_style::DARK;
    let well = kudelma_ui::paint::packed(style.surfaces.face_well);
    let a = dot(0.5, false);
    let b = LineMark {
        second: true,
        ..dot(0.5, false)
    };
    let out = dot(0.5, true);
    let shapes = marks(&layout(), &picture(), &[a, b, out], true, style);
    // B first, hollow: filled with the well, edged.
    assert_eq!(shapes[0].fill(), well, "B is a hollow ring, under A");
    assert_ne!(shapes[1].fill(), well, "A is filled, over B");
    let [_, _, side_a, _] = shapes[1].rect();
    let [_, _, side_out, _] = shapes[2].rect();
    assert!(side_out > side_a, "the output's ring is larger than an input's dot");
    assert_eq!(shapes[2].fill(), well, "the output's ring");
}

/// B's arrow walks one lane above A's, so a B that walks back is never
/// hidden under A; a value past an end draws its marker below the axis,
/// apart from a walk's head above it; an arrow shorter than its head
/// keeps a stub (#947 fixes, items 6, 7, and 21).
#[test]
fn overlapping_arrows_take_two_lanes_and_end_markers_sit_below() {
    let style = &kudelma_style::DARK;
    let layout = layout();
    let axis = layout.at(0.5, LEVEL_ONE).y;
    let a = LineMark {
        kind: MarkKind::Arrow { from: 0.5 },
        ..dot(0.9, false)
    };
    let b = LineMark {
        kind: MarkKind::Arrow { from: 0.9 },
        second: true,
        ..dot(0.6, false)
    };
    let centre_y = |shape: &Shape| {
        let [_, y, _, h] = shape.rect();
        y + h * 0.5
    };
    let a_shapes = marks(&layout, &picture(), &[a], true, style);
    let b_shapes = marks(&layout, &picture(), &[b], true, style);
    let a_lane = centre_y(&a_shapes[0]);
    let b_lane = centre_y(&b_shapes[0]);
    assert!(
        a_lane < axis && b_lane < a_lane,
        "A above the axis, B above A: {axis} {a_lane} {b_lane}"
    );
    let past = LineMark {
        past: Some(End::High),
        ..dot(1.0, false)
    };
    let shapes = marks(&layout, &picture(), &[past], true, style);
    assert!(
        shapes[1..].iter().all(|arm| centre_y(arm) > axis),
        "the end marker below the axis"
    );
    let short = LineMark {
        kind: MarkKind::Arrow { from: 0.5 },
        ..dot(0.5, false)
    };
    assert_eq!(marks(&layout, &picture(), &[short], true, style).len(), 1, "a stub");
}

/// The offset draws as its own orange arrow, from 0 to the offset, its
/// head at the handle; Divide's guard line draws at the Reduced step too,
/// as part of its main mark (module-faces.md, the number line; #947 fixes,
/// items 4 and 8).
#[test]
fn the_offset_is_its_own_arrow_and_the_guard_line_stays_at_reduced() {
    let style = &kudelma_style::DARK;
    let orange = kudelma_ui::paint::packed(style.roles.value);
    let red = kudelma_ui::paint::packed(style.roles.warning);
    let with_offset = LinePicture {
        offset: Some((0, [0.5, 0.8])),
        zone: None,
        zero: None,
        ..picture()
    };
    let mut shapes = Vec::new();
    build(
        &layout(),
        &with_offset,
        &[handle_place(0.8, 0, 1, Levels::Two)],
        true,
        style,
        &mut shapes,
    );
    assert_eq!(
        shapes.iter().filter(|s| s.fill() == orange).count(),
        5,
        "the arrow, its two arms, the handle, and its line to its point"
    );
    let mut reduced = Vec::new();
    build(&layout(), &picture(), &[], false, style, &mut reduced);
    assert_eq!(
        reduced.iter().filter(|s| s.fill() == red).count(),
        1,
        "the guard line at Reduced"
    );
}

/// "voice 1" sits beside the output's dot, a label gap from it, on the
/// side away from the offset's handle where it fits; an end label, the
/// range, is never hidden; an inner tick label closer to it than a label
/// gap is; and with one voice none is (module-faces.md, One voice; #947
/// Checkpoint B review, item 6).
#[test]
fn the_voice_label_sits_beside_the_dot_and_never_hides_an_end_label() {
    let layout = layout();
    let size = crate::tile_text::LABEL_SIZE;
    let gap = size * 0.5;
    let mut picture = picture();
    for (tick, label) in picture.rulers[0].ticks.iter_mut().zip(["-1", "0", "1"]) {
        tick.label = label.to_string();
    }
    let half = crate::scene::text_width(VOICE_ONE, size) * 0.5;
    let beside = DARK.faces.line.output_dot * 0.5 + gap + half;
    let mut hidden = 0;
    let mut beside_count = 0;
    for handle in [0.3, 0.8] {
        picture.offset = Some((0, [0.5, handle]));
        for n in 0..=20 {
            let place = n as f32 / 20.0;
            let anchor = voice_label(&layout, &picture, &[dot(place, true)]).expect("room for the label");
            let dot_x = layout.at(place, LEVEL_ONE).x;
            if ((anchor.x - dot_x).abs() - beside).abs() < 0.01 {
                beside_count += 1;
            }
            let shown: Vec<_> = shown_tick_labels(&layout, &picture, Some(anchor), &[]).collect();
            for end in ["-1", "1"] {
                assert!(
                    shown.iter().any(|(text, _)| *text == end),
                    "at {place}: the end label {end} shows"
                );
            }
            for (text, at) in &shown {
                let apart = (at.x - anchor.x).abs() - crate::scene::text_width(text, size) * 0.5 - half;
                assert!(
                    apart >= gap - 0.01,
                    "at {place}: \"{text}\" shows {apart} from the label"
                );
            }
            hidden += 3 - shown.len();
        }
    }
    assert!(hidden > 0, "an inner tick the label covers is hidden");
    assert!(beside_count >= 21, "beside the dot where it fits: {beside_count} of 42");
    // Away from the handle: a dot in the middle with its handle to the right
    // takes the left side.
    picture.offset = Some((0, [0.5, 0.8]));
    let anchor = voice_label(&layout, &picture, &[dot(0.5, true)]).expect("a label");
    assert!(anchor.x < layout.at(0.5, LEVEL_ONE).x, "away from the handle");
    assert_eq!(
        shown_tick_labels(&layout, &picture, None, &[]).count(),
        3,
        "one voice hides none"
    );
}

/// The picture's one ruler with its ticks labelled `labels`, in order.
fn labelled(labels: [&str; 3]) -> LinePicture {
    let mut picture = picture();
    for (tick, label) in picture.rulers[0].ticks.iter_mut().zip(labels) {
        tick.label = label.to_string();
    }
    picture
}

/// The texts of the tick labels that show with `marks` on the face.
fn shown_texts<'a>(layout: &'a FaceLayout, picture: &'a LinePicture, marks: &'a [LineMark]) -> Vec<&'a str> {
    shown_tick_labels(layout, picture, None, marks)
        .map(|(text, _)| text)
        .collect()
}

/// A dot on a tick label hides it, an end label too, so the dot's place
/// stands for it; a dot more than a label width away hides none (D3a look
/// review, navigator, 2026-12-06).
#[test]
fn a_dot_on_a_tick_label_hides_it() {
    let layout = layout();
    let picture = labelled(["-1", "0", "1"]);
    assert_eq!(shown_texts(&layout, &picture, &[]), ["-1", "0", "1"]);
    assert_eq!(shown_texts(&layout, &picture, &[dot(0.5, true)]), ["-1", "1"]);
    assert_eq!(shown_texts(&layout, &picture, &[dot(1.0, false)]), ["-1", "0"]);
    assert_eq!(shown_texts(&layout, &picture, &[dot(0.0, true)]), ["0", "1"]);
    assert_eq!(shown_texts(&layout, &picture, &[dot(0.25, true)]), ["-1", "0", "1"]);
    // A mark with no place hides nothing.
    assert_eq!(shown_texts(&layout, &picture, &[dot(f32::NAN, true)]), ["-1", "0", "1"]);
}

/// A link from the input's dot hides the label under the input's ruler
/// where its line crosses that row, as well as at its start.
#[test]
fn a_links_line_hides_the_label_it_crosses() {
    let layout = layout();
    let mut picture = labelled(["-1", "0", "1"]);
    picture.rulers.push(RulerView { ticks: Vec::new() });
    let link = |from: f32, to: f32| LineMark {
        ruler: 1,
        kind: MarkKind::Link { from },
        ..dot(to, false)
    };
    assert_eq!(shown_texts(&layout, &picture, &[link(0.5, 0.75)]), ["-1", "1"]);
    assert_eq!(shown_texts(&layout, &picture, &[link(0.25, 0.25)]), ["-1", "0", "1"]);
}

/// A ruler whose two ends are one value says it once, centred, so the two
/// labels never print on one spot (D3a look review, item 2).
#[test]
fn equal_ends_draw_one_centred_label() {
    let layout = layout();
    let picture = labelled(["-10", "", "-10"]);
    let shown: Vec<_> = tick_labels(&layout, &picture).collect();
    assert_eq!(shown.len(), 1, "{shown:?}");
    let middle = (layout.at(0.0, LEVEL_ONE).x + layout.at(1.0, LEVEL_ONE).x) * 0.5;
    assert!((shown[0].1.x - middle).abs() < 0.01, "centred: {shown:?}");
}

/// A label a ruler repeats that is not one of two equal ends is dropped
/// where it comes again, and the first stays at its end: a ruler from just
/// below 0 to 1 labels "0", "0", and "1", and its "0" stays at the left
/// (architecture review, #1073).
#[test]
fn a_repeated_label_that_is_not_both_ends_keeps_its_place() {
    let layout = layout();
    let picture = labelled(["0", "0", "1"]);
    let shown: Vec<_> = tick_labels(&layout, &picture).collect();
    let texts: Vec<_> = shown.iter().map(|(text, _)| *text).collect();
    assert_eq!(texts, ["0", "1"]);
    let middle = (layout.at(0.0, LEVEL_ONE).x + layout.at(1.0, LEVEL_ONE).x) * 0.5;
    assert!(shown[0].1.x < middle - 20.0, "the 0 stays at the left end: {shown:?}");
}

/// Scale's two rulers share one scale, so only the lower one labels its
/// ticks, and at the shared heights those labels stay inside the face's
/// focus ring, 2 px in from its edge, on its 11 by 3 face (module-faces.md,
/// A face as a focus stop; G26). At the heights of two rulers that each
/// label their ticks, the lower row of labels would reach under the ring.
#[test]
fn scales_shared_labels_stay_inside_the_focus_ring() {
    let layout = layout();
    let inner = layout.area.expand(-crate::face::FOCUS_INSET);
    let half = crate::tile_text::LABEL_SIZE * 0.5;
    let ruler = |labelled: bool| RulerView {
        ticks: [(0.0, "-1"), (0.5, "0"), (1.0, "1")]
            .into_iter()
            .map(|(at, text)| Tick {
                at,
                label: if labelled { text.to_string() } else { String::new() },
            })
            .collect(),
    };
    let bottom = |levels: Levels| {
        let picture = LinePicture {
            rulers: vec![ruler(false), ruler(true)],
            levels,
            ..LinePicture::default()
        };
        let labels: Vec<_> = tick_labels(&layout, &picture).collect();
        assert_eq!(labels.len(), 3, "only the lower ruler is labelled");
        labels.iter().map(|(_, at)| at.y + half).fold(f32::MIN, f32::max)
    };
    let floor = inner.y + inner.height;
    assert!(
        bottom(Levels::Shared) <= floor + 1e-4,
        "{} under {floor}",
        bottom(Levels::Shared)
    );
    assert!(bottom(Levels::Two) > floor, "the unshared heights would cross the ring");
}

/// Wrap and Fold draw different marks at the zone's ends, over the axis for
/// the high end and under it for the low one, clear of the output's ring,
/// above the labels, and inside the face; none at the Reduced step.
#[test]
fn a_zones_ends_show_what_happens_past_them() {
    let face = FaceView {
        bars_below: 0,
        archetype: Archetype::NumberLine { named: false },
        width: 11,
        height: 5,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: "Phase Wrap and Fold number line".to_string(),
    };
    let layout = FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(220.0, 100.0)), &face);
    let style = &DARK;
    let colour = kudelma_ui::paint::packed(style.roles.phase_text);
    let mut drawn = Vec::new();
    for ends in [ZoneEnds::Jump, ZoneEnds::TurnBack] {
        let picture = LinePicture {
            ends: Some(ends),
            zero: None,
            ..picture()
        };
        let axis = point(&layout, &picture, 0, 0.0);
        let labels = label_row(&picture, axis) - 0.36 * crate::tile_text::LABEL_SIZE;
        let mut shapes = Vec::new();
        build(&layout, &picture, &[], true, style, &mut shapes);
        let marks: Vec<Point> = shapes
            .iter()
            .filter(|shape| shape.fill() == colour)
            .map(|shape| {
                let [x, y, width, height] = shape.rect();
                Point::new(x + width * 0.5, y + height * 0.5)
            })
            .collect();
        let clear = LINE.output_dot * 0.5;
        assert!(marks.iter().any(|at| at.y < axis.y) && marks.iter().any(|at| at.y > axis.y));
        for at in &marks {
            assert!((at.y - axis.y).abs() > clear, "{ends:?}: {at:?} meets the output's dot");
            assert!(at.y > layout.area.y && at.y < labels, "{ends:?}: {at:?}");
        }
        let mut reduced = Vec::new();
        build(&layout, &picture, &[], false, style, &mut reduced);
        assert!(reduced.iter().all(|shape| shape.fill() != colour));
        drawn.push(marks);
    }
    assert_ne!(drawn[0], drawn[1], "a jump and a turn back differ by form");
}

/// With marks at the zone's ends the labels are below them, so a dot hides
/// none wherever it is: the numbers stand still while the phase moves.
#[test]
fn a_zones_labels_stand_still_while_the_dot_moves() {
    let layout = layout();
    let picture = LinePicture {
        ends: Some(ZoneEnds::Jump),
        ..labelled(["-1", "0", "1"])
    };
    for n in 0..=100 {
        let marks = [dot(n as f32 / 100.0, true), dot(0.5, false)];
        assert_eq!(shown_texts(&layout, &picture, &marks), ["-1", "0", "1"], "at {n}%");
    }
}

/// On a pitch line the input is a hollow dot over the line, with a line down
/// to the output's dot.
#[test]
fn a_raised_dot_drops_to_the_line() {
    let layout = layout();
    let live = [
        LineMark {
            kind: MarkKind::Drop { from: 0.25 },
            ..dot(0.5, false)
        },
        LineMark {
            kind: MarkKind::Raised,
            ..dot(0.25, false)
        },
        dot(0.5, true),
    ];
    let shapes = marks(&layout, &picture(), &live, true, &DARK);
    let raised = shapes[1].rect();
    let line = point(&layout, &picture(), 0, 0.25);
    assert!((raised[0] + raised[2] * 0.5 - line.x).abs() < 1e-3);
    assert!((raised[1] + raised[3] * 0.5 - (line.y - RAISED)).abs() < 1e-3);
    assert!(raised[1] >= layout.area.y, "it stays inside the well");
    assert_eq!(shapes.len(), 4, "the line, the hollow dot, and the ringed dot");
}

/// An input past an end is a hollow dot over that end, and its arrow stands
/// clear of the dot, inside the well.
#[test]
fn a_raised_dots_end_arrow_keeps_clear_of_it() {
    let layout = layout();
    for (at, end) in [(0.0, End::Low), (1.0, End::High)] {
        let live = [LineMark {
            kind: MarkKind::Raised,
            past: Some(end),
            ..dot(at, false)
        }];
        let shapes = marks(&layout, &picture(), &live, true, &DARK);
        assert_eq!(shapes.len(), 3, "the hollow dot and the arrow's two arms");
        let raised = shapes[0].rect();
        let line = point(&layout, &picture(), 0, at);
        for arm in &shapes[1..] {
            // An arm is a turned bar: its middle, and how far it reaches.
            let [x, y, w, h] = arm.rect();
            let (middle, reach) = (x + w * 0.5, (LINE.arrow_head + LINE.arrow_width) * 0.5);
            let clear = (middle - line.x).abs() - reach - raised[2] * 0.5;
            assert!(clear > 0.0, "{end:?}: {clear}");
            assert!(middle - reach > layout.well().x && middle + reach < layout.well().x + layout.well().width);
            assert!(y + h * 0.5 < line.y, "it stands over the line");
        }
    }
}

/// Low and High are plain dots: clearly wider than a tick, and smaller than
/// the result's own dot, so the result still reads first.
#[test]
fn a_small_dot_is_between_a_tick_and_the_result() {
    let live = [
        LineMark {
            kind: MarkKind::Small,
            ..dot(0.25, false)
        },
        dot(0.5, true),
    ];
    let shapes = marks(&layout(), &picture(), &live, true, &DARK);
    let width = |at: usize| shapes[at].rect()[2];
    assert_eq!(shapes.len(), 3, "the small dot, the ring, and the result's dot");
    assert!(width(0) >= LINE.tick_width * 4.0, "{}", width(0));
    assert!(width(0) < width(2), "{} against {}", width(0), width(2));
}

/// A threshold is drawn clear of the ticks only, so it never reads as one.
#[test]
fn a_threshold_keeps_clear_of_the_ticks() {
    let layout = layout();
    let shown = |at: f32| {
        let live = [LineMark {
            kind: MarkKind::Threshold,
            ..dot(at, false)
        }];
        marks(&layout, &picture(), &live, true, &DARK).len()
    };
    assert_eq!(shown(0.25), 1);
    let near = DARK.faces.line.threshold_gap * 0.5 / layout.plot.width;
    assert_eq!(shown(0.5 + near), 0);
}

/// Remap's 17 by 5 face: two named rulers with a band on each.
fn band_layout() -> FaceLayout {
    let grid = DARK.canvas.tile.grid;
    let view = crate::face::FaceView {
        bars_below: 0,
        archetype: Archetype::NumberLine { named: true },
        width: 17,
        height: 5,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: "Remap number line".to_string(),
    };
    let area = Rect::new(Point::new(0.0, 0.0), Size::new(17.0 * grid, 5.0 * grid));
    FaceLayout::new(area, &view)
}

/// Two named rulers with a band on each: the names
/// stand left of the plot, level with their rulers, clear of the output's ring
/// at a low end, and the labels stay inside the face's focus ring.
#[test]
fn band_names_and_labels_stay_clear() {
    let layout = band_layout();
    let area = layout.area;
    let tick = |at: f32, label: &str| Tick {
        at,
        label: label.to_string(),
    };
    let picture = LinePicture {
        rulers: vec![
            RulerView { ticks: Vec::new() },
            RulerView {
                ticks: vec![tick(0.0, "-1"), tick(0.5, "0"), tick(1.0, "1")],
            },
        ],
        levels: Levels::Bands,
        bands: vec![[0.0, 1.0], [1.0, 0.0]],
        names: vec!["In", "Out"],
        ..LinePicture::default()
    };
    for (index, (name, at)) in names(&layout, &picture).enumerate() {
        assert!(at.x >= area.x, "{name} inside the face");
        let end = at.x + crate::scene::text_width(name, crate::tile_text::LABEL_SIZE);
        assert!(end < layout.plot.x - LINE.output_dot * 0.5, "{name} clear of the ring");
        assert_eq!(at.y, point(&layout, &picture, index, 0.0).y);
    }
    let floor = area.height - crate::face::FOCUS_INSET;
    for (text, at) in tick_labels(&layout, &picture) {
        assert!(at.y + crate::tile_text::LABEL_SIZE * 0.5 <= floor, "{text}");
    }
}

/// The dashed lines join each end of the first band to the same end of the
/// second, and the Reduced step keeps the bands without them.
#[test]
fn bands_keep_their_place_at_the_reduced_step_without_their_lines() {
    let layout = layout();
    let picture = LinePicture {
        rulers: vec![RulerView { ticks: Vec::new() }, RulerView { ticks: Vec::new() }],
        bands: vec![[0.25, 0.75], [1.0, 0.0]],
        ..LinePicture::default()
    };
    let drawn = |full: bool| {
        let mut shapes = Vec::new();
        build(&layout, &picture, &[], full, &DARK, &mut shapes);
        shapes
    };
    assert_eq!(drawn(false).len(), 4, "two rulers and two bands");
    assert!(drawn(true).len() > 4 + 4, "and dashes at the Full step");
}

/// A number that a band's handle hangs over gives way to it, an end label
/// too, and "voice 1" keeps clear of both handles. A handle on the ruler
/// above hides nothing.
#[test]
fn a_bands_handles_hide_the_numbers_they_cover() {
    let layout = layout();
    let picture = |band: [f32; 2]| LinePicture {
        rulers: vec![
            RulerView { ticks: Vec::new() },
            labelled(["-1", "0", "1"]).rulers.remove(0),
        ],
        bands: vec![[0.0, 1.0], band],
        ..LinePicture::default()
    };
    let shown = |band: [f32; 2]| {
        shown_tick_labels(&layout, &picture(band), None, &[])
            .map(|(text, _)| text.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(shown([0.5, 1.0]), ["-1"]);
    assert_eq!(shown([0.0, 1.0]), ["0"]);
    assert_eq!(shown([0.25, 0.75]), ["-1", "0", "1"]);
    let half = crate::scene::text_width(VOICE_ONE, crate::tile_text::LABEL_SIZE) * 0.5;
    for out in 0..=20 {
        let mark = LineMark {
            ruler: 1,
            ..dot(out as f32 / 20.0, true)
        };
        let picture = picture([0.25, 0.75]);
        let Some(label) = voice_label(&layout, &picture, &[mark]) else {
            continue;
        };
        for handle in hanging(&layout, &picture, 1) {
            assert!(
                (label.x - handle).abs() >= half + DARK.faces.handle.size * 0.5,
                "output {out}"
            );
        }
    }
}

/// With the input at an end of its band the output is on an Out handle's
/// point. The output's ring stands clear of the handle that hangs there, by
/// the handle's own gap.
#[test]
fn the_outputs_ring_keeps_clear_of_a_handle_under_it() {
    let layout = band_layout();
    let handle = &DARK.faces.handle;
    for at in [0.0, 0.5, 1.0] {
        let place = handle_place(at, 1, 2, Levels::Bands);
        let (ring, dot) = (layout.at(at, place.y), layout.handle_centre(place));
        assert_eq!(ring.x, dot.x);
        let between = dot.y - ring.y - (LINE.output_dot + handle.size) * 0.5;
        assert!(between >= handle.gap - 1e-3, "at {at}: {between}");
        let upper = layout.handle_centre(handle_place(at, 0, 2, Levels::Bands));
        assert!(
            upper.y + handle.size * 0.5 < ring.y - LINE.output_dot * 0.5,
            "over the ring"
        );
    }
}

/// A focused handle at the high end keeps its whole ring inside the well.
#[test]
fn a_focused_handle_at_the_high_end_stays_in_the_well() {
    let (layout, well) = (band_layout(), band_layout().well());
    let reach = DARK.faces.handle.size * 0.5 + DARK.chrome.focus.gap + DARK.chrome.focus.width;
    for ruler in [0, 1] {
        let centre = layout.handle_centre(handle_place(1.0, ruler, 2, Levels::Bands));
        assert!(centre.x + reach <= well.x + well.width, "ruler {ruler}");
        assert!(centre.y + reach <= well.y + well.height, "ruler {ruler}");
    }
}
