//! A jack's shape and the sizes worked out from it (visual-system.md, How
//! a jack is drawn). The rings are worked out, not stored: each follows
//! from the jack's farthest outside point and two tokens, so a restyle that
//! changes a jack moves its rings with it.

use crate::Style;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// One box of a drawn jack: its place, its corner radius, how far it is
/// turned, and its fill and outline. A jack is one box, or two for Phase's
/// ring and hand; the canvas and the inspector draw the same boxes
/// (visual-system.md, How a jack is drawn; The inspector).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JackBox {
    /// Its place, before it is turned.
    pub rect: Rect,
    /// Its corners' radius.
    pub radius: f32,
    /// How far it is turned about its centre, clockwise: the diamond's
    /// quarter of a half turn, else 0.
    pub angle: f32,
    /// Its fill.
    pub fill: Color,
    /// Its outline's colour.
    pub border: Color,
    /// Its outline's width: the jack's stroke, or 0 for the hand.
    pub border_width: f32,
}

/// A jack's shape: the second cue of its signal type, after its colour
/// (ADR-0052, rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JackShape {
    /// Audio: a circle.
    Circle,
    /// Modulation: a diamond.
    Diamond,
    /// Pitch: a pill, taller than wide.
    Pill,
    /// Gate: a square.
    Square,
    /// Phase: the circle, with a hand.
    PhaseRing,
}

impl JackShape {
    /// Every shape, in the role table's order.
    pub const ALL: [Self; 5] = [Self::Circle, Self::Diamond, Self::Pill, Self::Square, Self::PhaseRing];
}

impl Style {
    /// The boxes of a jack of `shape` at `centre`, in `colour`: its shape's
    /// box at its outside size, stroke included, outlined in `colour` and
    /// filled in it when `patched`; and Phase's hand, in the jack's colour
    /// on a hollow jack and in `ground`, what the jack sits on, on a filled
    /// one. The diamond is a square turned a quarter of a half turn.
    pub fn jack_boxes(
        &self,
        shape: JackShape,
        centre: Point,
        colour: Color,
        patched: bool,
        ground: Color,
    ) -> Vec<JackBox> {
        let tokens = &self.canvas.jack;
        let (width, height) = match shape {
            JackShape::Diamond => (self.diamond_side(), self.diamond_side()),
            _ => self.jack_size(shape),
        };
        let rect = Rect::new(
            Point::new(centre.x - width * 0.5, centre.y - height * 0.5),
            Size::new(width, height),
        );
        let (radius, angle) = match shape {
            JackShape::Circle | JackShape::PhaseRing => (width * 0.5, 0.0),
            JackShape::Pill => (width.min(height) * 0.5, 0.0),
            JackShape::Square => (tokens.corner, 0.0),
            JackShape::Diamond => (tokens.corner, std::f32::consts::FRAC_PI_4),
        };
        let mut boxes = vec![JackBox {
            rect,
            radius,
            angle,
            fill: if patched { colour } else { Color::TRANSPARENT },
            border: colour,
            border_width: tokens.stroke,
        }];
        if shape == JackShape::PhaseRing {
            // From half the hand's width below the centre to the outline's
            // inner edge above it.
            let top = centre.y - (height * 0.5 - tokens.stroke);
            let bottom = centre.y + tokens.hand * 0.5;
            boxes.push(JackBox {
                rect: Rect::new(
                    Point::new(centre.x - tokens.hand * 0.5, top),
                    Size::new(tokens.hand, bottom - top),
                ),
                radius: tokens.hand * 0.5,
                angle: 0.0,
                fill: if patched { ground } else { colour },
                border: Color::TRANSPARENT,
                border_width: 0.0,
            });
        }
        boxes
    }

    /// A jack's outside width and height as drawn, stroke included: the
    /// diamond's are tip to tip.
    pub fn jack_size(&self, shape: JackShape) -> (f32, f32) {
        let jack = &self.canvas.jack;
        match shape {
            JackShape::Circle | JackShape::PhaseRing => (jack.circle, jack.circle),
            JackShape::Diamond => (jack.diamond, jack.diamond),
            JackShape::Pill => (jack.pill[0], jack.pill[1]),
            JackShape::Square => (jack.square, jack.square),
        }
    }

    /// The side of the square that, with its corners rounded by
    /// `canvas.jack.corner` and turned 45°, is the diamond: its tips are the
    /// diamond's size apart.
    pub fn diamond_side(&self) -> f32 {
        let jack = &self.canvas.jack;
        (jack.diamond + 2.0 * jack.corner * (std::f32::consts::SQRT_2 - 1.0)) / std::f32::consts::SQRT_2
    }

    /// How far a jack's farthest outside point is from its centre. The
    /// square's corner is taken as sharp, so no ring comes closer to it.
    pub fn jack_reach(&self, shape: JackShape) -> f32 {
        let (width, height) = self.jack_size(shape);
        match shape {
            JackShape::Square => width * std::f32::consts::SQRT_2 * 0.5,
            _ => width.max(height) * 0.5,
        }
    }

    /// The activity ring's outer diameter round a jack of `shape`: twice
    /// the jack's reach, the ring's gap, and its width, so the gap is
    /// `canvas.ring.gap` where it is smallest.
    pub fn activity_ring(&self, shape: JackShape) -> f32 {
        let ring = &self.canvas.ring;
        2.0 * (self.jack_reach(shape) + ring.gap + ring.width)
    }

    /// The hover ring's outer diameter round a jack of `shape`, in world
    /// units, when one screen pixel is `px` world units (1 over the zoom):
    /// the activity ring's, which grows with the jack, and the hover ring's
    /// gap and width on each side, which are screen pixels, so the gap
    /// stays its token's size at every zoom. At 100%, `px` is 1.
    pub fn hover_ring(&self, shape: JackShape, px: f32) -> f32 {
        let ring = &self.canvas.hover_ring;
        self.activity_ring(shape) + 2.0 * (ring.gap + ring.width) * px
    }
}

#[cfg(test)]
mod tests;
