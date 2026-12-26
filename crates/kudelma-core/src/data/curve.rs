//! Curve data: points with a bend between each two
//! (`docs/design/panel-widgets.md`, Curve).

use super::Cut;
use crate::descriptor::CurveSpec;
use kudelma_dsp::monotone::{self, Piece};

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
    /// True for a smooth point, where the line passes through with one slope.
    /// False for a corner. It has no effect in some places
    /// ([`Curve::is_smooth`]).
    pub smooth: bool,
}

impl CurvePoint {
    /// A corner whose segment is straight.
    pub const fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            bend: 0.0,
            smooth: false,
        }
    }

    /// The same point with the curve turned upside down around its centre.
    fn turned(self) -> Self {
        Self {
            x: 1.0 - self.x,
            y: 1.0 - self.y,
            bend: 0.0,
            smooth: self.smooth,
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
    /// The player unpinned its ends, or they stand elsewhere than its slot pins
    /// them. Never set in a slot that pins none.
    loose: bool,
    /// The slot repeats it, and its two ends, one point of the repeat, are
    /// smooth.
    joined: bool,
    /// The slope at both ends of each segment that a smooth point shapes, in
    /// units of the straight line's. Worked out from the points when the curve
    /// is made. Empty for a curve with no smooth point.
    slopes: Vec<Option<[f64; 2]>>,
    /// It was made from fewer than two points.
    short: bool,
}

impl Curve {
    /// Most points a curve has.
    pub const MAX_POINTS: usize = 64;

    /// The straight curve.
    pub const fn straight() -> Self {
        Self {
            points: Vec::new(),
            markers: Vec::new(),
            loose: false,
            joined: false,
            slopes: Vec::new(),
            short: false,
        }
    }

    /// The curve through `points`, cut to fit, with what that changed. Fewer
    /// than two points make no curve ([`Curve::is_short`]), which the slot counts.
    /// Control thread only, as it allocates.
    pub fn new(mut points: Vec<CurvePoint>, markers: impl IntoIterator<Item = (String, usize)>) -> (Self, Cut) {
        let mut cut = Cut::default();
        let count = points.len();
        if count < 2 {
            let short = Self {
                short: true,
                ..Self::straight()
            };
            return (short, cut);
        }
        if count > Self::MAX_POINTS {
            cut.points = count - Self::MAX_POINTS;
            points.drain(Self::MAX_POINTS - 1..count - 1);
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
                smooth: point.smooth,
            };
            left = point.x;
        }
        let mut kept = Vec::new();
        for (name, index) in markers {
            match index {
                _ if index >= count => cut.markers += 1,
                _ if index == count - 1 => kept.push((name, last)),
                _ if index < last => kept.push((name, index)),
                _ => cut.markers += 1,
            }
        }
        kept.sort();
        kept.dedup_by(|a, b| a.0 == b.0);
        (Self::of(points, kept, [false; 2]), cut)
    }

    /// The curve of `points` that are known to fit. `loose` when its ends are
    /// not pinned, and `joined` when a slot repeats it and both its ends are
    /// smooth.
    fn of(points: Vec<CurvePoint>, markers: Vec<(String, usize)>, [loose, joined]: [bool; 2]) -> Self {
        let points = if points == STRAIGHT { Vec::new() } else { points };
        let mut curve = Self {
            points,
            markers,
            loose,
            joined,
            slopes: Vec::new(),
            short: false,
        };
        curve.slopes = curve.worked_out_slopes();
        curve
    }

    /// This curve with its ends unpinned, or pinned where its slot pins them
    /// (panel-widgets.md, Curve, Pinned ends). [`Curve::fit`] then keeps the
    /// choice where it has an effect.
    #[must_use]
    pub fn unpinned(self, unpinned: bool) -> Self {
        Self {
            loose: unpinned,
            ..self
        }
    }

    /// Whether the player unpinned the ends of this curve: what a patch file
    /// keeps.
    pub fn is_unpinned(&self) -> bool {
        self.loose
    }

    /// Whether both ends are held where a slot with `spec` pins them.
    pub fn is_pinned(&self, spec: &CurveSpec) -> bool {
        let points = self.points();
        !self.loose && spec.pins == Some([points[0].y, points[points.len() - 1].y])
    }

    /// Whether point `point` plays as a smooth one. A point set to smooth
    /// plays as a corner beside a jump, and at an end of a curve that does not
    /// repeat, where the line has one side only.
    pub fn is_smooth(&self, point: usize) -> bool {
        self.points().get(point).is_some_and(|at| at.smooth) && self.sides(point).is_some()
    }

    /// Whether point `point` can be smooth in a slot with `spec`: it has a
    /// line on both sides, and is not at a jump.
    pub fn can_be_smooth(&self, point: usize, spec: &CurveSpec) -> bool {
        point < self.points().len() && sides_of(self.points(), point, spec.wrap).is_some()
    }

    /// Whether the bend of segment `segment` shapes it: both its ends are
    /// corners, and it is neither a jump nor flat.
    pub fn bends_at(&self, segment: usize) -> bool {
        let points = self.points();
        let (Some(from), Some(to)) = (points.get(segment), points.get(segment + 1)) else {
            return false;
        };
        from.x < to.x && from.y != to.y && !self.is_smooth(segment) && !self.is_smooth(segment + 1)
    }

    /// The straight lines on both sides of point `point`, when it can be
    /// smooth here.
    fn sides(&self, point: usize) -> Option<[Piece; 2]> {
        sides_of(self.points(), point, self.joined)
    }

    /// What [`Self::slopes`] holds for these points.
    fn worked_out_slopes(&self) -> Vec<Option<[f64; 2]>> {
        let points = self.points();
        let slopes: Vec<_> = (0..points.len())
            .map(|point| {
                let [left, right] = self.sides(point).filter(|_| points[point].smooth)?;
                Some(monotone::slope_at(left, right))
            })
            .collect();
        if slopes.iter().all(Option::is_none) {
            return Vec::new();
        }
        (0..points.len() - 1)
            .map(|segment| {
                let own = piece(points[segment], points[segment + 1])?.slope;
                // A level segment is flat, whatever its ends are.
                if own == 0.0 {
                    return None;
                }
                let (from, to) = match (slopes[segment], slopes[segment + 1]) {
                    (Some(from), Some(to)) => (from, to),
                    (Some(from), None) => (from, monotone::free_slope(own, from)),
                    (None, Some(to)) => (monotone::free_slope(own, to), to),
                    (None, None) => return None,
                };
                Some([from / own, to / own])
            })
            .collect()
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

    /// The curve's value at `x`, from 0 to 1 (panel-widgets.md, Curve, The
    /// bend's shape). An `x` outside 0 to 1 is held at the end, and NaN counts
    /// as 0. At two points with one `x`, a jump, it is the right one's value.
    /// It searches the points by halves, takes no memory, and keeps no state,
    /// so the audio thread may call it.
    #[must_use]
    pub fn value_at(&self, x: f32) -> f32 {
        let points = self.points();
        let x = held(x);
        self.segment_value(last_at_or_left(points, x), x)
    }

    /// [`Curve::value_at`] for a reader whose `x` mostly rises, as a phase
    /// does: it walks on from the segment in `hint` and leaves the one it read
    /// there, and searches by halves only when `x` went back. It gives the same
    /// bits as [`Curve::value_at`] for every `x` and any `hint`.
    #[must_use]
    pub fn value_from(&self, x: f32, hint: &mut usize) -> f32 {
        let points = self.points();
        let x = held(x);
        let mut at = (*hint).min(points.len() - 1);
        if points[at].x > x {
            at = last_at_or_left(points, x);
        } else {
            while points.get(at + 1).is_some_and(|next| next.x <= x) {
                at += 1;
            }
        }
        *hint = at;
        self.segment_value(at, x)
    }

    /// The value at `x` on the segment that starts at point `at`, or that
    /// point's own value when it is the last. The segment is
    /// `y0 + (y1 - y0) g(t)`. With a smooth end, `g` is the cubic of its
    /// slopes ([`monotone::ease`]). Between two corners it is the phase warp's
    /// bend ([`kudelma_dsp::phase::warp::bend_within`]), with its amount turned
    /// by the sign of the rise, so that a positive bend lies above the straight
    /// line whichever way the segment goes. The sums are in `f64`, so each end
    /// is its point's value exactly, and rounded once.
    #[inline]
    fn segment_value(&self, at: usize, x: f32) -> f32 {
        let points = self.points();
        let start = points[at];
        let Some(end) = points.get(at + 1) else {
            return start.y;
        };
        let span = f64::from(end.x) - f64::from(start.x);
        if span <= 0.0 {
            return end.y;
        }
        let t = (f64::from(x) - f64::from(start.x)) / span;
        let rise = f64::from(end.y) - f64::from(start.y);
        let along = if let Some(&Some([from, to])) = self.slopes.get(at) {
            monotone::ease(t, from, to)
        } else {
            // The warp's positive amount starts slowly, which is below the
            // line on a rise and above it on a fall.
            let amount = if rise > 0.0 { -start.bend } else { start.bend };
            kudelma_dsp::phase::warp::bend_within(t, amount)
        };
        (f64::from(start.y) + rise * along) as f32
    }

    /// True when the curve was made from fewer than two points. A slot puts its
    /// own default in its place.
    pub fn is_short(&self) -> bool {
        self.short
    }

    /// This curve as a slot with `spec` needs it: with wrap, the last point's
    /// value and kind are the first's; with odd symmetry, the left half is the right
    /// half turned around the centre; and only `spec`'s markers stay. What an
    /// editor calls after each edit (panel-widgets.md, Curve, Options).
    /// Control thread only, as it allocates.
    #[must_use]
    pub fn fit(&self, spec: &CurveSpec) -> Self {
        self.fitted(spec).map_or_else(|| self.clone(), |(curve, _)| curve)
    }

    /// The curve through `points` with `markers`, cut to fit, with no word of
    /// what was cut: for an editor whose edits keep the limits already.
    /// Control thread only, as it allocates.
    #[must_use]
    pub fn of_points(points: Vec<CurvePoint>, markers: Vec<(String, usize)>) -> Self {
        Self::new(points, markers).0
    }

    /// This curve as a slot with `spec` needs it, with what that changed, or
    /// `None` when it fits as it is.
    pub(crate) fn fitted(&self, spec: &CurveSpec) -> Option<(Self, Cut)> {
        let mut cut = Cut::default();
        let mut points = self.points().to_vec();
        let last = points.len() - 1;
        if spec.wrap {
            points[last].y = if spec.odd { 0.5 } else { points[0].y };
            points[last].smooth = points[0].smooth;
        }
        let mut places: Vec<_> = (0..points.len()).map(Some).collect();
        if spec.odd && !is_odd(&points) {
            (points, places) = turned_around(&points);
        }
        if points != self.points() {
            let moved = |(old, place): (&CurvePoint, &Option<usize>)| place.is_some_and(|place| points[place] != *old);
            cut.points = places.iter().filter(|place| place.is_none()).count();
            cut.limited = self.points().iter().zip(&places).filter(|pair| moved(*pair)).count();
            if cut.is_nothing() {
                // Only points that were not there before.
                cut.limited = 1;
            }
        }
        let mut markers = Vec::new();
        for (name, point) in &self.markers {
            match places[*point] {
                Some(place) if spec.marker(name).is_some() => markers.push((name.clone(), place)),
                _ => cut.markers += 1,
            }
        }
        // Smooth ends have an effect only where the slot repeats the curve, so
        // one that comes from another slot is made again. Nothing is cut.
        let last = points.len() - 1;
        let joined = spec.wrap && points[0].smooth && points[last].smooth;
        // Ends that stand elsewhere than the slot pins them are unpinned, so no
        // shape changes. Where a slot pins none, there is nothing to unpin.
        let loose = spec
            .pins
            .is_some_and(|pins| self.loose || pins != [points[0].y, points[last].y]);
        let changed = !cut.is_nothing() || joined != self.joined || loose != self.loose;
        changed.then(|| (Self::of(points, markers, [loose, joined]), cut))
    }
}

/// `x` from 0 to 1, with NaN as 0.
#[inline]
fn held(x: f32) -> f32 {
    if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) }
}

/// The number of the last point at or left of `x`: at a jump, the right one.
/// The first point is at 0, so there is always one.
#[inline]
fn last_at_or_left(points: &[CurvePoint], x: f32) -> usize {
    points.partition_point(|point| point.x <= x).saturating_sub(1)
}

/// The straight line from `from` to `to`, or `None` for a jump.
fn piece(from: CurvePoint, to: CurvePoint) -> Option<Piece> {
    let width = f64::from(to.x) - f64::from(from.x);
    (width > 0.0).then(|| Piece {
        width,
        slope: (f64::from(to.y) - f64::from(from.y)) / width,
    })
}

/// The straight lines on both sides of point `point` of `points`, or `None`
/// where a side is a jump or is not there. When the curve repeats (`joined`),
/// its two ends are one point, with the first segment after it and the last
/// before it.
fn sides_of(points: &[CurvePoint], point: usize, joined: bool) -> Option<[Piece; 2]> {
    let last = points.len() - 1;
    let (left, right) = match point {
        _ if point > 0 && point < last => (point - 1, point),
        _ if joined => (last - 1, 0),
        _ => return None,
    };
    let of = |segment: usize| piece(points[segment], points[segment + 1]);
    Some([of(left)?, of(right)?])
}

/// Whether two numbers are the same but for how they were rounded.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0e-6
}

/// Whether `points` are the same turned around their centre.
fn is_odd(points: &[CurvePoint]) -> bool {
    let last = points.len() - 1;
    points.iter().enumerate().all(|(index, point)| {
        let twin = points[last - index].turned();
        let bend = if index == last {
            true
        } else if last - index - 1 == index {
            // The segment across the centre is its own twin. One that goes
            // straight up has no room for a bend.
            point.bend == 0.0 || point.x == points[index + 1].x
        } else {
            same(point.bend, -points[last - index - 1].bend)
        };
        same(point.x, twin.x) && same(point.y, twin.y) && point.smooth == twin.smooth && bend
    })
}

/// The right half of `points`, with the same upside down to its left, and where
/// each old point is now.
fn turned_around(points: &[CurvePoint]) -> (Vec<CurvePoint>, Vec<Option<usize>>) {
    /// Most points in one half, so that both and two in the centre are 64.
    const HALF: usize = (Curve::MAX_POINTS - 2) / 2;
    // The last point in the centre is where the right half starts.
    let centre = points.iter().rposition(|point| point.x == 0.5);
    let jumps = points.iter().filter(|point| point.x == 0.5).count() > 1;
    let mut right: Vec<usize> = (0..points.len()).filter(|&index| points[index].x > 0.5).collect();
    if right.len() > HALF {
        right.drain(HALF - 1..right.len() - 1);
    }
    let mut all: Vec<CurvePoint> = right.iter().rev().map(|&index| points[index].turned()).collect();
    let mut places = vec![None; points.len()];
    // The segment from the last point of the left half is the centre's, or, with
    // no point there, the one that crosses the centre, which can only be straight.
    if let Some(centre) = centre {
        let mut point = points[centre];
        if jumps {
            all.push(point.turned());
        } else {
            point.y = 0.5;
        }
        places[centre] = Some(all.len());
        all.push(point);
    }
    for index in right {
        places[index] = Some(all.len());
        all.push(points[index]);
    }
    // Each segment of the left half bends the other way from its twin.
    let last = all.len() - 1;
    for index in 0..all.len() / 2 {
        let twin = last - 1 - index;
        if twin > index {
            all[index].bend = 0.0 - all[twin].bend;
        } else if twin == index {
            all[index].bend = 0.0;
        }
    }
    // A point of the left half goes on as the new one at its place, if any.
    let half = all.len() / 2;
    for (point, place) in points.iter().zip(&mut places) {
        if place.is_none() && point.x <= 0.5 {
            let at = |new: &CurvePoint| same(new.x, point.x);
            let exact = all[..half].iter().position(|new| at(new) && same(new.y, point.y));
            *place = exact.or_else(|| all[..half].iter().position(at));
        }
    }
    (all, places)
}

#[cfg(test)]
mod tests;
