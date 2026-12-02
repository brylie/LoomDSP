use super::*;
use crate::face::{Archetype, FaceView};

/// A number line face's layout in a face 11 by 3 grid units at 100%.
fn layout() -> FaceLayout {
    let face = FaceView {
        archetype: Archetype::NumberLine,
        width: 11,
        height: 3,
        handles: Vec::new(),
        readout_rows: 0,
        measured: false,
        name: "Add number line".to_string(),
    };
    FaceLayout::new(Rect::new(Point::ORIGIN, Size::new(165.0, 45.0)), &face)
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
    let style = &loom_style::DARK;
    let (layout, picture) = (layout(), picture());
    let mut full = Vec::new();
    build(&layout, &picture, &[], true, style, &mut full);
    let mut reduced = Vec::new();
    build(&layout, &picture, &[], false, style, &mut reduced);
    // Full: the zone, the axis, three ticks, the guard line.
    assert_eq!(full.len(), 6);
    assert_eq!(reduced.len(), 1, "the axis alone");
    let live = [dot(0.2, false), dot(0.7, true)];
    assert_eq!(marks(&layout, &picture, &live, true, style).len(), 2);
    let main = marks(&layout, &picture, &live, false, style);
    assert_eq!(main.len(), 1, "the output's dot");
}

/// A constant's dot is its handle: at the Full step the handle shows it,
/// so the live dot is not drawn over it; at the Reduced step, with no
/// handle, the dot is the face's main mark.
#[test]
fn a_constants_dot_is_its_handle_at_full() {
    let style = &loom_style::DARK;
    let picture = LinePicture {
        dot_is_handle: true,
        ..picture()
    };
    let live = [dot(0.7, true)];
    assert!(marks(&layout(), &picture, &live, true, style).is_empty());
    assert_eq!(marks(&layout(), &picture, &live, false, style).len(), 1);
}

/// A value past an end adds an arrow at that end, two arms, so a player
/// sees it is off the axis (G23).
#[test]
fn a_value_past_an_end_draws_an_arrow_there() {
    let style = &loom_style::DARK;
    let past = LineMark {
        past: Some(End::High),
        ..dot(1.0, true)
    };
    assert_eq!(
        marks(&layout(), &picture(), &[past], true, style).len(),
        3,
        "a dot and two arms"
    );
}

/// B is dashed in its tint and A solid in its signal colour, so they differ
/// by line and lightness, never by hue (G24); neither is red.
#[test]
fn b_is_dashed_in_its_tint_and_a_is_solid() {
    let style = &loom_style::DARK;
    let arrow = |second| LineMark {
        kind: MarkKind::Arrow { from: 0.0 },
        second,
        ..dot(1.0, false)
    };
    let a = marks(&layout(), &picture(), &[arrow(false)], true, style);
    let b = marks(&layout(), &picture(), &[arrow(true)], true, style);
    assert!(
        a.iter()
            .all(|s| s.fill() == loom_ui::paint::packed(style.roles.modulation))
    );
    assert!(
        b.iter()
            .all(|s| s.fill() == loom_ui::paint::packed(style.roles.modulation_text))
    );
    assert!(b.len() > a.len(), "dashes");
    assert!(
        a.iter()
            .chain(&b)
            .all(|s| s.fill() != loom_ui::paint::packed(style.roles.warning))
    );
}

/// A limit is an orange bracket: a bar and two arms (G25).
#[test]
fn a_limit_is_an_orange_bracket() {
    let style = &loom_style::DARK;
    let picture = LinePicture {
        brackets: true,
        zone: None,
        zero: None,
        ..picture()
    };
    let place = handle_place(0.25, 0, 1);
    let mut shapes = Vec::new();
    build(&layout(), &picture, &[place], true, style, &mut shapes);
    let orange = shapes
        .iter()
        .filter(|s| s.fill() == loom_ui::paint::packed(style.roles.value))
        .count();
    assert_eq!(orange, 3);
}

/// No tick label meets the arrow a value past either end draws: a label
/// at an end moves in until its box lies inside the ruler's span, and an
/// end arrow lies past the ruler's end (navigator, #947 Checkpoint A).
#[test]
fn no_tick_label_meets_an_end_arrow() {
    let style = &loom_style::DARK;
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
            anchor.x - half >= left - 0.01 && anchor.x + half <= right + 0.01,
            "{text} stays inside the ruler"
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
