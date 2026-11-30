//! A jack's shape and the sizes worked out from it (visual-system.md, How
//! a jack is drawn). The rings are worked out, not stored: each follows
//! from the jack's farthest outside point and two tokens, so a restyle that
//! changes a jack moves its rings with it.

use crate::Style;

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
