//! A plucked string: its line bends at the pluck by the live swing, in place
//! of a band (module-faces.md, The body form, A plucked string).

use super::super::*;
use crate::face::Archetype;
use kudelma_style::DARK;
use kudelma_ui_core::Color;

/// A plucked string's layout, 200 by 100 px with one row of readouts.
fn layout() -> FaceLayout {
    let face = crate::face::FaceView {
        bars_below: 0,
        archetype: Archetype::Body { round: false },
        width: 16,
        height: 7,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(10.0, 20.0), Size::new(200.0, 100.0)), &face)
}

/// Where it is plucked, as a share from the bridge.
const PLACE: f32 = 0.2;

/// The overlay's shapes of a plucked string at `swing`, with its handle.
fn drawn(swing: f32) -> Vec<Shape> {
    let value = FaceValue {
        picture: FacePicture::Body(BodyPicture {
            shape: BodyShape::String,
            place: PLACE,
            glow: 0.5,
            hardness: Some(0.5),
            ..BodyPicture::default()
        }),
        handles: vec![handle_place(BodyShape::String, PLACE, true)],
        ..FaceValue::default()
    };
    let live = BodyLive {
        swing,
        ..BodyLive::default()
    };
    marks(&layout(), &value, &live, true, &DARK)
}

/// The two ends of a piece of line. A piece draws as a capsule, which
/// reaches half its width past each end.
fn ends(shape: &Shape) -> [Point; 2] {
    let [x, y, width, height] = shape.rect();
    let (middle, half) = (Point::new(x + width * 0.5, y + height * 0.5), (width - height) * 0.5);
    let (dx, dy) = (shape.angle().cos() * half, shape.angle().sin() * half);
    [
        Point::new(middle.x - dx, middle.y - dy),
        Point::new(middle.x + dx, middle.y + dy),
    ]
}

/// A colour as a shape uploads it.
fn paint(color: Color) -> [f32; 4] {
    Shape::new(Rect::default(), 0.0, color, Color::TRANSPARENT, 0.0).fill()
}

/// The string's own pieces among `shapes`: the body's width in its colour.
fn line(shapes: &[Shape]) -> Vec<[Point; 2]> {
    let text = paint(DARK.surfaces.text);
    shapes
        .iter()
        .filter(|shape| shape.fill() == text && (shape.rect()[3] - DARK.faces.body.line).abs() < 1e-3)
        .map(ends)
        .collect()
}

/// At rest the overlay draws the string straight, from the bridge to the
/// nut; struck, it bends up at the pluck, deeper the more it swings, with
/// its ends where they were; and no band is drawn.
#[test]
fn a_plucked_string_bends_at_the_pluck() {
    let plot = layout().plot;
    let middle = plot.y + plot.height * 0.5;
    let corner = plot.x + plot.width * PLACE;
    let rest = line(&drawn(0.0));
    assert_eq!(rest.len(), 2, "two pieces");
    for piece in &rest {
        for end in piece {
            assert!((end.y - middle).abs() < 1e-3, "straight: {end:?}");
        }
    }
    let depth = |swing| {
        let pieces = line(&drawn(swing));
        assert_eq!(pieces.len(), 2);
        let top = pieces.iter().flatten().fold(f32::MAX, |top, end| top.min(end.y));
        let peak = pieces
            .iter()
            .flatten()
            .find(|end| (end.y - top).abs() < 1e-3)
            .copied()
            .unwrap();
        assert!((peak.x - corner).abs() < 1e-3, "the corner is at the pluck: {peak:?}");
        for end in pieces.iter().flatten().filter(|end| (end.y - top).abs() >= 1e-3) {
            assert!(
                (end.y - middle).abs() < 1e-3 && [plot.x, plot.x + plot.width].iter().any(|x| (end.x - x).abs() < 1e-3)
            );
        }
        middle - top
    };
    assert!(depth(0.3) > 0.0 && depth(0.9) > depth(0.3));
    let band = paint(DARK.faces.body.band);
    assert!(
        drawn(0.9).iter().all(|shape| shape.fill() != band),
        "the bend replaces the band"
    );
}

/// The picture at rest has the body behind and the mallet's ring round the
/// handle, but not the line, which the overlay draws.
#[test]
fn a_plucked_strings_line_is_in_the_overlay() {
    let mut shapes = Vec::new();
    let picture = BodyPicture {
        shape: BodyShape::String,
        place: PLACE,
        glow: 0.5,
        hardness: Some(0.5),
        ..BodyPicture::default()
    };
    build(&layout(), &picture, true, &DARK, &mut shapes);
    assert!(line(&shapes).is_empty());
    let struck = layout().handle_centre(handle_place(BodyShape::String, PLACE, true));
    let ring = shapes
        .iter()
        .find(|shape| {
            let [x, y, width, height] = shape.rect();
            (x + width * 0.5 - struck.x).abs() < 1e-3 && (y + height * 0.5 - struck.y).abs() < 1e-3
        })
        .expect("a ring round the handle");
    assert!(ring.rect()[2] * 0.5 >= DARK.faces.handle.size * 0.5 + 2.0);
}
