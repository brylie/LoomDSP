use super::*;
use crate::face::{Archetype, FaceView, HandlePlace};
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// Three dots: one value at the left, split into two at the right.
static DOTS: [[f32; 2]; 3] = [[0.0, 0.5], [1.0, 0.2], [1.0, 0.8]];

/// A split picture of 8 by 6 grid units.
fn view() -> FaceView {
    FaceView {
        bars_below: 0,
        archetype: Archetype::Splits,
        width: 8,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    }
}

/// A split picture's layout, 120 by 90 px.
fn layout() -> FaceLayout {
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(120.0, 90.0)), &view())
}

/// The picture's lines and what lies over them, with its handle at `x` and
/// its control now at `live`.
fn drawn(x: f32, live: Option<f32>, full: bool) -> (Vec<Segment>, Vec<Shape>) {
    let picture = SplitsPicture {
        signal: SignalRole::Audio,
        dots: &DOTS,
        live: live.map_or_else(Vec::new, |x| vec![[x, 0.0], [x, 1.0]]),
    };
    let value = FaceValue {
        handles: vec![HandlePlace {
            x,
            y: 0.0,
            shown: true,
            lifted: None,
        }],
        picture: super::super::FacePicture::Splits(picture.clone()),
        ..FaceValue::default()
    };
    let (mut shapes, mut lines, mut over) = (Vec::new(), Vec::new(), Vec::new());
    let mut out = Picture {
        shapes: &mut shapes,
        lines: &mut lines,
        over: &mut over,
    };
    build(&layout(), &value, &picture, full, &DARK, &mut out);
    if full {
        over.extend(crate::face::handle::tests::lit_marks(&layout(), &value, &DARK));
    }
    (lines, over)
}

/// The smallest strip still draws its picture, and its dots are dots: none
/// are joined.
#[test]
fn a_dot_for_each_value_and_none_joined() {
    assert!(layout().fits);
    let (lines, _) = drawn(0.5, None, true);
    assert_eq!(lines.len(), DOTS.len());
    assert!(lines.iter().all(|line| line.ends().0 == line.ends().1));
}

/// The line stands at the control's value, as high as the plot, with the
/// handle at its foot and over it.
#[test]
fn the_line_stands_at_the_value_with_the_handle_at_its_foot() {
    let (_, over) = drawn(0.62, None, true);
    let plot = layout().plot;
    let x = layout().at(0.62, 0.0).x;
    let [left, _, wide, high] = over[0].rect();
    assert!((left + wide * 0.5 - x).abs() < 1e-3);
    assert!((high - plot.height).abs() < 1e-3);
    let fills = [&over[0], &over[1]].map(Shape::fill);
    let colours = [DARK.surfaces.text_dim, DARK.roles.value].map(packed);
    assert_eq!(fills, colours, "grey at rest, and orange over it for the handle");
    let [left, top, wide, high] = over.last().expect("a handle").rect();
    assert!((left + wide * 0.5 - x).abs() < 1e-3);
    assert!((top + high * 0.5 - (plot.y + plot.height)).abs() < 1e-3);
}

/// While the control is modulated, a dashed line in the assignment colour
/// stands where it is now, and the set line keeps its place.
#[test]
fn a_modulated_value_has_a_dashed_line() {
    let (still, set) = drawn(0.2, None, true);
    let (moved, over) = drawn(0.2, Some(0.7), true);
    assert_eq!(over[0].rect(), set[0].rect());
    let dashes = &moved[still.len()..];
    assert!(dashes.len() > 1, "dashed, not one line");
    let x = layout().at(0.7, 0.0).x;
    for dash in dashes {
        assert_eq!(dash.colour(), packed(DARK.roles.assignment));
        assert!((dash.ends().0.x - x).abs() < 1e-3);
    }
}

/// At the Reduced step the dots are all that is drawn.
#[test]
fn the_reduced_step_keeps_the_dots() {
    let (lines, over) = drawn(0.2, Some(0.7), false);
    assert_eq!(lines.len(), DOTS.len());
    assert!(over.is_empty());
}

/// The dots pass 3:1 against the well, as a mark must.
#[test]
fn a_dot_is_a_mark_on_the_well() {
    let dot = DARK.face_fade(SignalRole::Audio, DARK.faces.splits.shade);
    let ratio = kudelma_style::measure::contrast_ratio(dot, DARK.surfaces.face_well);
    assert!(ratio >= 3.0, "{ratio}");
}

/// The well has the same top and bottom as the scope beside it, on the same
/// grid rows (module-faces.md, The split picture).
#[test]
fn the_well_is_level_with_the_scope_beside_it() {
    let layout = layout();
    let well = super::super::well_rect(&layout, &view());
    let beside = Rect::new(Point::new(-90.0, layout.area.y), Size::new(90.0, layout.area.height));
    let scope = crate::trace::trace_draw_area(
        beside,
        &crate::WidgetViewKind::XyScope {
            signal: SignalRole::Audio,
        },
        false,
    );
    assert_eq!((well.y, well.height), (scope.y, scope.height));
}
