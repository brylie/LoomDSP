//! A drum's skin in the body form: a circle seen from above, so the distance
//! from the rim to the middle reads the same in every direction
//! (module-faces.md, The body form, A struck skin).

use super::{BodyLive, BodyPicture, PIECES, Station};
use crate::face::{FaceLayout, HandlePlace};
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size, Vector};

/// The skin's radius, as a share of the plot's shorter side.
pub(super) const RADIUS: f32 = 0.46;

/// Where the two wires lie under a skin, below its middle, as shares of its
/// radius.
pub(super) const WIRES: [f32; 2] = [0.3, 0.55];

/// How far a wire reaches towards the rim, as a share of the chord there.
const WIRES_REACH: f32 = 0.9;

/// The skin's middle and its radius in `plot`.
pub(super) fn circle(plot: Rect) -> (Point, f32) {
    let middle = Point::new(plot.x + plot.width * 0.5, plot.y + plot.height * 0.5);
    (middle, RADIUS * plot.width.min(plot.height))
}

/// The point `t` of the way round the rim, once round from the left. It
/// stands still.
pub(super) fn station(plot: Rect, t: f32) -> Station {
    let (middle, radius) = circle(plot);
    let angle = std::f32::consts::PI * (1.0 + 2.0 * t);
    Station {
        at: Point::new(middle.x + radius * angle.cos(), middle.y + radius * angle.sin()),
        out: Vector::new(0.0, 0.0),
        share: 0.0,
    }
}

/// The point of a skin's handle in `layout`: `place.x` across the skin's
/// width from its left rim, on the line through its middle.
pub(crate) fn handle_centre(layout: &FaceLayout, place: HandlePlace) -> Point {
    let (middle, radius) = circle(layout.plot);
    Point::new(middle.x + radius * (2.0 * place.x - 1.0), middle.y)
}

/// The wires under a skin, `width` wide: two straight lines across it, below
/// its middle.
pub(super) fn wire_lines(plot: Rect, width: f32, color: Color) -> [Shape; 2] {
    let (middle, radius) = circle(plot);
    WIRES.map(|down| {
        let y = middle.y + radius * down;
        let half = WIRES_REACH * radius * (1.0 - down * down).sqrt();
        super::super::chain::segment(
            Point::new(middle.x - half, y),
            Point::new(middle.x + half, y),
            width,
            color,
        )
    })
}

/// The mallet's ring round the handle, at `struck`, for the picture's
/// Hardness; none on a module with no mallet.
pub(super) fn mallet(plot: Rect, picture: &BodyPicture, struck: Point, style: &Style) -> Option<Shape> {
    let hardness = picture.hardness?;
    // It keeps clear of the handle and its gap, so it never hides under it.
    let clear = style.faces.handle.size * 0.5 + style.faces.handle.gap;
    let radius = super::super::mallet::radius(plot.height, hardness, clear);
    Some(super::super::mallet::ring(struck, radius, hardness, style))
}

/// The rim made smaller by `by`, from 1, round the place `struck`: at 0 it is that
/// place. Every size lies inside the larger ones, as a wave that spreads from
/// there does, so it stays inside the rim.
pub(super) fn spread(rim: &[Station], struck: Point, by: f32) -> Vec<Point> {
    rim.iter()
        .map(|station| {
            let out = station.at - struck;
            Point::new(struck.x + out.x * by, struck.y + out.y * by)
        })
        .collect()
}

/// The overlay's shapes of a struck skin: its wires, thicker the more they are
/// thrown, and over them an area round the place it is struck, with a ring at
/// its edge and one halfway, which reach farther the more it swings.
pub(super) fn marks(
    plot: Rect,
    rim: &[Station],
    struck: Point,
    live: &BodyLive,
    full: bool,
    style: &Style,
) -> Vec<Shape> {
    let body = &style.faces.body;
    let audio = style.signal(SignalRole::Audio);
    let swing = live.swing.clamp(0.0, 1.0);
    let mut shapes = Vec::new();
    let thrown = live.rattle.clamp(0.0, 1.0) * circle(plot).1 * (WIRES[1] - WIRES[0]);
    if thrown > body.edge {
        shapes.extend(wire_lines(plot, thrown, audio));
    }
    let edge = spread(rim, struck, swing);
    // The rim goes round once from the left, so the same step from either end is
    // the same place across, above and below.
    for n in 0..PIECES / 2 {
        let (above, below) = (&edge[n..=n + 1], &edge[PIECES - n - 1..=PIECES - n]);
        let width = above[1].x - above[0].x;
        let top = (above[0].y + above[1].y) * 0.5;
        let bottom = (below[0].y + below[1].y) * 0.5;
        shapes.push(Shape::new(
            Rect::new(Point::new(above[0].x, top), Size::new(width, bottom - top)),
            0.0,
            body.band,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    if full {
        for ring in [edge, spread(rim, struck, swing * 0.5)] {
            for pair in ring.windows(2) {
                shapes.push(super::super::chain::segment(pair[0], pair[1], body.edge, audio));
            }
        }
    }
    shapes
}
