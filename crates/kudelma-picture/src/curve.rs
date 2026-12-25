//! The curves of the lines: each is one cable with at most one point between
//! its ends (patch-library.md, Squares, names, and lines).

use kudelma_ui_core::{Point, Rect};

/// How many points of each half of a line are looked at.
const POINTS: usize = 32;
/// The least space between a line and a square or name it passes.
const CLEAR: f32 = 3.0;
/// How far a line's middle point may be outside the heights of its ends.
const OUTSIDE: f32 = 110.0;
/// The space between two heights tried for a middle point.
const RUNG: f32 = 12.0;
/// The least length of a handle at the middle point, as a part of the way to
/// that end.
const HANDLE: f32 = 0.25;
/// How many of the first tries are then made better.
const KEPT: usize = 8;
/// How much the extra length of a line counts against how much it bends.
const LENGTH: f32 = 20.0;
/// The same for a line that goes back, which has to be longer.
const BACK: f32 = 8.0;
/// How much it counts that a line leaves the heights between its ends.
const SWING: f32 = 25.0;
/// How far outside counts as much as `SWING`. Twice as far counts four times
/// as much, so that a small way round is cheap and a wide one is not.
const FAR: f32 = 90.0;
/// The shapes tried for the round ends of a loop: how far out of the tile its
/// two handles there reach. The last ones keep a wide loop off the corners.
const ENDS: [(f32, f32); 5] = [(34.0, 14.0), (26.0, 8.0), (20.0, 4.0), (28.0, 32.0), (26.0, 48.0)];
/// The least space between two loops that run under the same tiles.
const APART: f32 = 7.0;
/// From this length on, a longer line may turn as tightly as this one.
const LONG: f32 = 120.0;
/// How much it counts to cross one line.
const CROSSING: f32 = 12.0;
/// How much smoother a line with a middle point must be than one without,
/// to be used in its place.
const WORTH: f32 = 1.6;

/// What lines go round: a square with its name above it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tile {
    /// The whole of it.
    pub(crate) rect: Rect,
    /// Where the square starts, under the name.
    pub(crate) square: f32,
}

/// The place a line is drawn in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Field<'a> {
    pub(crate) tiles: &'a [Tile],
    /// The lines that are already plain, each as a few of its points.
    pub(crate) plain: &'a [Vec<Point>],
    /// The picture's size.
    pub(crate) size: (f32, f32),
}

/// One curve: where it starts, its two control points, and where it ends.
pub(crate) type Curve = [Point; 4];

/// A line with one point between its ends: where the point is, which way
/// the line goes through it, and the length of the four handles in order.
#[derive(Debug, Clone, Copy)]
struct Through {
    x: f32,
    y: f32,
    angle: f32,
    handles: [f32; 4],
}

impl Through {
    /// Its two curves.
    fn curves(&self, start: Point, end: Point) -> [Curve; 2] {
        let at = Point::new(self.x, self.y);
        let (up, along) = self.angle.sin_cos();
        let [a, b, c, d] = self.handles;
        // Long handles in the middle keep it from being a corner.
        let long = |end: Point| HANDLE * (end.x - at.x).hypot(end.y - at.y);
        let (b, c) = (b.max(long(start)), c.max(long(end)));
        [
            [
                start,
                Point::new(start.x + a, start.y),
                Point::new(at.x - b * along, at.y - b * up),
                at,
            ],
            [
                at,
                Point::new(at.x + c * along, at.y + c * up),
                Point::new(end.x - d, end.y),
                end,
            ],
        ]
    }

    /// The same line with one of its seven measures moved by `by`, where an
    /// angle counts as a turn of the handles.
    fn moved(mut self, which: usize, by: f32) -> Self {
        match which {
            0 => self.x += by,
            1 => self.y += by,
            2 => self.angle += by / 60.0,
            at => self.handles[at - 3] = (self.handles[at - 3] + by).max(10.0),
        }
        self
    }
}

impl Field<'_> {
    /// The curve a cable makes when nothing is in its way, if nothing is.
    pub(crate) fn plain(&self, start: Point, end: Point, ends: (usize, usize)) -> Option<Curve> {
        let half = (end.x - start.x) / 2.0;
        let curve = [
            start,
            Point::new(start.x + half, start.y),
            Point::new(end.x - half, end.y),
            end,
        ];
        (half > 0.0 && self.hidden(&[curve], ends) == 0.0).then_some(curve)
    }

    /// How much it counts that a line crosses plain ones.
    fn crossed(&self, curves: &[Curve]) -> f32 {
        let line: Vec<Point> = curves.iter().flat_map(some).collect();
        // Only a line whose box meets this one's can cross it: the check is
        // exact, and it spares most pairs of points in a large picture.
        let around = bounds(&line);
        let crossings = self
            .plain
            .iter()
            .filter(|other| meet(around, bounds(other)) && cross(&line, other))
            .count();
        CROSSING * crossings as f32
    }

    /// The line between two tiles where the plain one is not clear: one
    /// curve when that does nearly as well, and otherwise two that meet in
    /// one point and share its direction there. It leaves and arrives level.
    /// Of all the lines tried, it is the one that counts least: for how it
    /// bends, how far it goes, and what it hides or crosses.
    pub(crate) fn line(&self, start: Point, end: Point, ends: (usize, usize)) -> Vec<Curve> {
        let forward = end.x > start.x;
        let mut plain = None;
        if forward {
            let along = end.x - start.x;
            let curve = |out: f32, back: f32| {
                [
                    start,
                    Point::new(start.x + out * along, start.y),
                    Point::new(end.x - back * along, end.y),
                    end,
                ]
            };
            let reaches = (3..=18).flat_map(|out| (3..=18).map(move |back| (out as f32 / 20.0, back as f32 / 20.0)));
            for (out, back) in reaches {
                let curve = [curve(out, back)];
                let bends = bends(&curve);
                if plain.is_none_or(|(_, best)| bends < best) {
                    let cost = bends + self.hidden(&curve, ends) + self.crossed(&curve);
                    if plain.is_none_or(|(_, best)| cost < best) {
                        plain = Some((curve[0], cost));
                    }
                }
            }
        }
        let (through, cost) = self.through(start, end, ends);
        match plain {
            Some((curve, alone)) if alone < WORTH * cost => vec![curve],
            _ => through.curves(start, end).to_vec(),
        }
    }

    /// The loop of a line that goes back: level and low in its middle, with
    /// two round ends. It keeps off the `loops` over the same place, each
    /// given as its left, its right, and how low it runs. `None` when none of
    /// those tried is clear.
    pub(crate) fn round(
        &self,
        start: Point,
        end: Point,
        ends: (usize, usize),
        loops: &[(f32, f32, f32)],
    ) -> Option<[Curve; 2]> {
        let middle = (start.x + end.x) / 2.0;
        let p = Point::new;
        let under = start.y.max(end.y);
        (30..=110).step_by(2).find_map(|deep| {
            let low = under + deep as f32;
            let beside = |&(left, right, other): &(f32, f32, f32)| {
                left < start.x && end.x < right && (other - low).abs() < APART
            };
            if loops.iter().any(beside) {
                return None;
            }
            ENDS.into_iter().find_map(|(out, inner)| {
                let curves = [
                    [
                        start,
                        p(start.x + out, start.y),
                        p(start.x + inner, low),
                        p(middle, low),
                    ],
                    [p(middle, low), p(end.x - inner, low), p(end.x - out, end.y), end],
                ];
                (self.hidden(&curves, ends) == 0.0).then_some(curves)
            })
        })
    }

    /// The best line with one point in the middle, and its cost.
    fn through(&self, start: Point, end: Point, ends: (usize, usize)) -> (Through, f32) {
        let cost = |line: &Through, best: f32| {
            let curves = line.curves(start, end);
            let bends = bends(&curves);
            // No need to look at what it passes if it bends more anyway.
            if bends >= best {
                return bends;
            }
            let cost = bends + self.hidden(&curves, ends);
            if cost < best {
                cost + self.crossed(&curves)
            } else {
                cost
            }
        };
        let mut tries: Vec<(Through, f32)> = Vec::new();
        let (mut top, bottom) = (start.y.min(end.y) - OUTSIDE, start.y.max(end.y) + OUTSIDE);
        if end.x <= start.x {
            // A line that goes back runs under the two tiles.
            top = start.y.max(end.y) + 2.0 * RUNG;
        }
        let rungs = ((bottom - top) / RUNG) as usize;
        let forward = end.x > start.x;
        for part in [0.2, 0.35, 0.5, 0.65, 0.8] {
            for rung in 0..=rungs {
                let (x, y) = (start.x + part * (end.x - start.x), top + rung as f32 * RUNG);
                let straight = ((end.y - start.y) / (end.x - start.x).abs().max(1.0)).atan();
                let angles = if forward {
                    [0.0, 0.7 * straight, 1.3 * straight]
                } else {
                    [std::f32::consts::PI; 3]
                };
                for angle in angles.into_iter().take(if forward { 3 } else { 1 }) {
                    let (before, after) = ((x - start.x).abs(), (end.x - x).abs());
                    let outer = |long: f32| if forward { 0.45 * long } else { 24.0 };
                    let handles = [outer(before), 0.4 * before, 0.4 * after, outer(after)];
                    let line = Through { x, y, angle, handles };
                    tries.push((line, cost(&line, f32::INFINITY)));
                }
            }
        }
        tries.sort_by(|a, b| a.1.total_cmp(&b.1));
        // Tries close to a better one would end in the same place.
        let mut kept: Vec<(Through, f32)> = Vec::new();
        for line in tries {
            let far = |other: &(Through, f32)| (other.0.y - line.0.y).abs() > 2.5 * RUNG;
            if kept.iter().all(far) {
                kept.push(line);
            }
            if kept.len() == KEPT {
                break;
            }
        }
        for (line, best) in &mut kept {
            let mut by = 24.0;
            while by > 0.5 {
                let mut better = false;
                for (first, by, second, along) in moves(by) {
                    let next = line.moved(first, by).moved(second, along);
                    let cost = cost(&next, *best);
                    if cost < *best - 1e-4 {
                        (*line, *best, better) = (next, cost, true);
                    }
                }
                if !better {
                    by /= 2.0;
                }
            }
        }
        kept.into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .expect("at least one height is tried")
    }

    /// How much of a line is behind a tile, too near to one, or outside the
    /// picture. Behind a square counts most, then a name.
    fn hidden(&self, curves: &[Curve], ends: (usize, usize)) -> f32 {
        let mut total = 0.0;
        let mut last: Option<Point> = None;
        // A curve stays inside the box round its four points.
        let around = curves.iter().flatten();
        let (left, top) = around
            .clone()
            .fold((f32::INFINITY, f32::INFINITY), |(x, y), p| (x.min(p.x), y.min(p.y)));
        let (right, bottom) = around.fold((0.0_f32, 0.0_f32), |(x, y), p| (x.max(p.x), y.max(p.y)));
        let near = |rect: &Rect| {
            rect.x < right + CLEAR
                && rect.x + rect.width > left - CLEAR
                && rect.y < bottom + CLEAR
                && rect.y + rect.height > top - CLEAR
        };
        let tiles: Vec<(usize, &Tile)> = self
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| near(&tile.rect))
            .collect();
        for at in curves.iter().flat_map(points) {
            let long = last.map_or(0.0, |last| (at.x - last.x).hypot(at.y - last.y));
            last = Some(at);
            if at.x < CLEAR || at.y < CLEAR || at.x > self.size.0 - CLEAR || at.y > self.size.1 - CLEAR {
                total += 12.0 * long;
            }
            for &(index, tile) in &tiles {
                let Rect { x, y, width, height } = tile.rect;
                // The line touches the two it joins.
                let room = if index == ends.0 || index == ends.1 {
                    -0.5
                } else {
                    CLEAR
                };
                if at.x <= x - room || at.x >= x + width + room || at.y <= y - room || at.y >= y + height + room {
                    continue;
                }
                let behind = at.x > x && at.x < x + width && at.y > y && at.y < y + height;
                total += long
                    * match behind {
                        true if at.y > tile.square => 12.0,
                        true => 1.0,
                        // Points are up to 8 px apart, so a line can cut a corner
                        // between two of them: near a square counts as a name does.
                        false if at.y > tile.square => 1.0,
                        false => 0.3,
                    };
            }
        }
        total
    }
}

/// A few points of a curve, to see what it crosses.
pub(crate) fn some(curve: &Curve) -> impl Iterator<Item = Point> + use<> {
    points(curve).step_by(4)
}

/// The left, top, right, and bottom of `points`.
fn bounds(points: &[Point]) -> [f32; 4] {
    points.iter().fold(
        [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY],
        |[left, top, right, bottom], p| [left.min(p.x), top.min(p.y), right.max(p.x), bottom.max(p.y)],
    )
}

/// True when two boxes from [`bounds`] share any point.
fn meet(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// True when two lines of points cross. Two that only share an end do not.
fn cross(a: &[Point], b: &[Point]) -> bool {
    let side = |p: Point, q: Point, at: Point| (q.x - p.x) * (at.y - p.y) - (q.y - p.y) * (at.x - p.x);
    a.windows(2).any(|one| {
        b.windows(2).any(|two| {
            side(one[0], one[1], two[0]) * side(one[0], one[1], two[1]) < 0.0
                && side(two[0], two[1], one[0]) * side(two[0], two[1], one[1]) < 0.0
        })
    })
}

/// Each way to move one or two of a line's seven measures by `by`. Two at
/// once find a way past a corner where no single move helps.
fn moves(by: f32) -> impl Iterator<Item = (usize, f32, usize, f32)> {
    let signs = [(by, by), (by, -by), (-by, by), (-by, -by)];
    let one = (0..7).flat_map(move |at| [(at, by, at, 0.0), (at, -by, at, 0.0)]);
    let two = (0..7).flat_map(move |first| (first + 1..7).map(move |second| (first, second)));
    one.chain(two.flat_map(move |(first, second)| signs.map(|(a, b)| (first, a, second, b))))
}

/// The points of a curve that are looked at.
fn points(&[p, a, b, q]: &Curve) -> impl Iterator<Item = Point> + use<> {
    (0..=POINTS).map(move |at| {
        let t = at as f32 / POINTS as f32;
        let u = 1.0 - t;
        let mix =
            |p: f32, a: f32, b: f32, q: f32| u * u * u * p + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * q;
        Point::new(mix(p.x, a.x, b.x, q.x), mix(p.y, a.y, b.y, q.y))
    })
}

/// How much a line bends and how much longer it is than the straight way.
/// A sharp bend counts far more than a gentle one that turns as much: it is
/// the square of the curvature, added up along the line, for a line of the
/// same shape at any size.
fn bends(curves: &[Curve]) -> f32 {
    let (Some(first), Some(last)) = (curves.first(), curves.last()) else {
        return 0.0;
    };
    let straight = (last[3].x - first[0].x).hypot(last[3].y - first[0].y).max(1.0);
    let (mut bend, mut long) = (0.0, 0.0);
    let (top, bottom) = (first[0].y.min(last[3].y), first[0].y.max(last[3].y));
    let mut swing: f32 = 0.0;
    // A line leaves and arrives level, so a turn right at an end counts too.
    let level = Point::new(1.0, 0.0);
    let mut before: Option<(Point, f32)> = None;
    let turn = |a: Point, b: Point| (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y);
    let mut from: Option<Point> = None;
    for at in curves.iter().flat_map(points) {
        if let Some(from) = from {
            let way = Point::new(at.x - from.x, at.y - from.y);
            let step = way.x.hypot(way.y);
            if step < 0.01 {
                continue;
            }
            let (last, size) = before.unwrap_or((level, step));
            bend += turn(last, way).powi(2) / ((step + size) / 2.0);
            swing = swing.max(top - at.y).max(at.y - bottom);
            before = Some((way, step));
            long += step;
        }
        from = Some(at);
    }
    if let Some((way, step)) = before {
        bend += turn(way, level).powi(2) / step;
    }
    let bend = bend * straight.min(LONG);
    if last[3].x <= first[0].x {
        // A line that goes back has to turn round and leave those heights.
        return bend + BACK * long / straight;
    }
    bend + LENGTH * (long / straight - 1.0) + SWING * (swing / FAR).powi(2)
}
