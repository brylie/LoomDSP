//! Curve data: points with a bend between each two
//! (`docs/design/panel-widgets.md`, Curve).

use super::Cut;
use crate::descriptor::CurveSpec;

/// One point of a [`Curve`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    /// From 0 to 1. No point is left of the one before it.
    pub x: f32,
    /// From 0 to 1.
    pub y: f32,
    /// How the segment that starts here bends, from -1 to 1. At 0 it is
    /// straight. The last point's is 0.
    pub bend: f32,
}

impl CurvePoint {
    /// A point whose segment is straight.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y, bend: 0.0 }
    }

    /// The same point with the curve turned upside down around its centre.
    fn turned(self) -> Self {
        Self {
            x: 1.0 - self.x,
            y: 1.0 - self.y,
            bend: 0.0,
        }
    }
}

/// The curve a new slot holds: straight from (0, 0) to (1, 1).
const STRAIGHT: [CurvePoint; 2] = [CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.0)];

/// A drawn curve. It always has 2 to [`Curve::MAX_POINTS`] points, and all its
/// numbers are in range, so a module can read it without a check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Curve {
    /// Empty for [`STRAIGHT`], so one value stands for it and needs no memory.
    points: Vec<CurvePoint>,
    /// Marker names with their points' numbers, in the names' order.
    markers: Vec<(String, usize)>,
}

impl Curve {
    /// Most points a curve has.
    pub const MAX_POINTS: usize = 64;

    /// The straight curve.
    pub const fn straight() -> Self {
        Self {
            points: Vec::new(),
            markers: Vec::new(),
        }
    }

    /// The curve through `points`, cut to fit, with what that changed. Control
    /// thread only, as it allocates.
    pub fn new(mut points: Vec<CurvePoint>, markers: impl IntoIterator<Item = (String, usize)>) -> (Self, Cut) {
        let mut cut = Cut::default();
        let count = points.len();
        if count > Self::MAX_POINTS {
            cut.points = count - Self::MAX_POINTS;
            points.drain(Self::MAX_POINTS - 1..count - 1);
        }
        if count < 2 {
            cut.points = count;
            points = STRAIGHT.to_vec();
        }
        let last = points.len() - 1;
        let mut left = 0.0;
        for (index, point) in points.iter_mut().enumerate() {
            let (min, max) = match index {
                0 => (0.0, 0.0),
                _ if index == last => (1.0, 1.0),
                _ => (left, 1.0),
            };
            *point = CurvePoint {
                x: cut.limit(point.x, min, max),
                y: cut.limit(point.y, 0.0, 1.0),
                bend: if index == last {
                    0.0
                } else {
                    cut.limit(point.bend, -1.0, 1.0)
                },
            };
            left = point.x;
        }
        let mut kept = Vec::new();
        for (name, index) in markers {
            match index {
                _ if count < 2 || index >= count => cut.markers += 1,
                _ if index == count - 1 => kept.push((name, last)),
                _ if index < last => kept.push((name, index)),
                _ => cut.markers += 1,
            }
        }
        kept.sort();
        kept.dedup_by(|a, b| a.0 == b.0);
        (Self::of(points, kept), cut)
    }

    /// The curve of `points` that are known to fit.
    fn of(points: Vec<CurvePoint>, markers: Vec<(String, usize)>) -> Self {
        let points = if points == STRAIGHT { Vec::new() } else { points };
        Self { points, markers }
    }

    /// The points, from left to right.
    #[inline]
    pub fn points(&self) -> &[CurvePoint] {
        if self.points.is_empty() {
            &STRAIGHT
        } else {
            &self.points
        }
    }

    /// The number of the point that marker `name` is on, when it is set.
    pub fn marker(&self, name: &str) -> Option<usize> {
        let found = self.markers.iter().find(|(marker, _)| marker == name);
        found.map(|&(_, point)| point)
    }

    /// Every marker that is set, with its point's number, in the names' order.
    pub fn markers(&self) -> &[(String, usize)] {
        &self.markers
    }

    /// This curve as a slot with `spec` needs it, with what that changed, or
    /// `None` when it fits as it is.
    pub(crate) fn fitted(&self, spec: &CurveSpec) -> Option<(Self, Cut)> {
        let mut cut = Cut::default();
        let mut points = self.points().to_vec();
        let last = points.len() - 1;
        if spec.wrap {
            points[last].y = if spec.odd { 0.5 } else { points[0].y };
        }
        if spec.odd {
            points = turned_around(&points);
        }
        if points != self.points() {
            let paired = points.iter().zip(self.points());
            cut.limited = paired.filter(|(new, old)| new != old).count().max(1);
            cut.points = self.points().len().saturating_sub(points.len());
        }
        let mut markers = self.markers.clone();
        markers.retain(|(name, point)| spec.markers.contains(&name.as_str()) && *point < points.len());
        cut.markers = self.markers.len() - markers.len();
        (!cut.is_nothing()).then(|| (Self::of(points, markers), cut))
    }
}

/// The right half of `points`, with the same upside down to its left.
fn turned_around(points: &[CurvePoint]) -> Vec<CurvePoint> {
    /// Most points in one half, so both and the centre are at most 64.
    const HALF: usize = (Curve::MAX_POINTS - 1) / 2;
    let centre = points.iter().find(|point| point.x == 0.5);
    let mut right: Vec<CurvePoint> = points.iter().copied().filter(|point| point.x > 0.5).collect();
    if right.len() > HALF {
        right.drain(HALF - 1..right.len() - 1);
    }
    let mut all: Vec<CurvePoint> = right.iter().rev().map(|point| point.turned()).collect();
    // The segment from the last point of the left half is the centre's, or, with
    // no point there, the one that crosses the centre, which can only be straight.
    if let Some(centre) = centre {
        all.push(CurvePoint {
            x: 0.5,
            y: 0.5,
            bend: centre.bend,
        });
    }
    let left = right.len();
    all.extend(right);
    // Each segment of the left half bends the other way from its twin.
    let last = all.len() - 1;
    for index in 0..left.min(last) {
        let twin = last - 1 - index;
        if twin > index {
            all[index].bend = 0.0 - all[twin].bend;
        } else if twin == index {
            all[index].bend = 0.0;
        }
    }
    all
}

#[cfg(test)]
mod tests;
