//! Attractor's face: the still shape each system moves on, and the words
//! for where the point is (living-systems.md, Attractor, rules 5 and 7).
//! The shape runs the module's own arithmetic, so the picture and the sound
//! cannot differ. It runs on the control thread.

use super::{Attractor, HENON};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, StateDraw, StateLook, StatePath, StateRun, StateView};
use kudelma_dsp::systems::attractor::{Attractor as Systems, Point};

/// How many turns round Lorenz's lobes the path shows: enough to see it
/// change lobes, and few enough to follow it over the still shape.
const LORENZ_TRAIL: u16 = 3;

/// How many of Hénon's steps the path shows.
const HENON_TRAIL: u16 = 16;

/// The steps of Lorenz's path the still shape is chosen from: about 125
/// turns, enough to find one that ends near its start.
const LORENZ_STEPS: usize = 16_000;

/// The first of them, which a path that never settles leaves out: the way in
/// from the start.
const LORENZ_WARM_UP: usize = 2_000;

/// How many turns of a path that never settles the still shape shows. With
/// its mirror image that is both wings and their open eyes; more turns lie
/// so close that they fill in.
const LORENZ_TURNS: usize = 8;

/// How many turns of the way in the still shape shows, for a path that
/// settles.
const WAY_IN_TURNS: usize = 12;

/// Lorenz's path has settled when its last turns reach the same height,
/// within this, in the system's own units (its Z goes from 0 to about 48).
const SETTLED: f64 = 0.5;

/// How far the shape's line turns from one of its points to the next: 10
/// degrees, so a wide bend at the tip of a lobe is as round as a small one,
/// in a few hundred points and not a thousand.
const LORENZ_TURN: f32 = std::f32::consts::PI / 18.0;

/// The same for a line longer than [`LONG_LINE`]: 4 degrees, since a corner
/// between two long lines shows more than one between short ones.
const LONG_TURN: f32 = std::f32::consts::PI / 45.0;

/// How long a line of the shape is to count as long, on a picture 2 wide:
/// about 7 px at 100% zoom.
const LONG_LINE: f32 = 0.06;

/// How many of Hénon's steps the still shape shows.
const HENON_POINTS: usize = 2_000;

/// Hénon's first steps, which the shape leaves out: the map jumps in from
/// its start, and those few dots are not on the shape.
const HENON_WARM_UP: usize = 100;

/// Which view: Lorenz's X against Z, or Hénon's X against Y.
fn view(params: &[f32]) -> usize {
    usize::from(is_henon(params))
}

/// Whether System is Hénon.
fn is_henon(params: &[f32]) -> bool {
    params[Attractor::SYSTEM].round() as u32 == HENON
}

/// The still shape at these parameters' Chaos. For Lorenz it is a stretch of
/// the path ([`stretch`]) and its mirror image: the equations stay the same
/// when X and Y change sign together, so from another place the point may
/// move on the other lobe. For Hénon it is the set of points the map lands
/// on, each once.
fn shape(params: &[f32]) -> Vec<StateRun> {
    let chaos = f64::from(params[Attractor::CHAOS]);
    let mut systems = Systems::new();
    if is_henon(params) {
        for _ in 0..HENON_WARM_UP {
            systems.henon(chaos);
        }
        let mut dots: Vec<[f32; 2]> = Vec::with_capacity(HENON_POINTS);
        dots.extend((0..HENON_POINTS).map(|_| {
            let [x, y, _] = Attractor::scaled(systems.henon(chaos), true);
            [x, y]
        }));
        // A cycle lands on the same few points again and again.
        dots.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        dots.dedup_by(|a, b| (a[0] - b[0]).abs() < SAME && (a[1] - b[1]).abs() < SAME);
        return vec![StateRun {
            look: StateLook::Dots,
            points: dots,
        }];
    }
    let steps: Vec<Point> = (0..LORENZ_STEPS).map(|_| systems.lorenz(1.0, chaos)).collect();
    let path = bends(stretch(&steps).into_iter().map(|point| {
        let [x, _, z] = Attractor::scaled(point, false);
        [x, z]
    }));
    let mirror = path.iter().map(|&[x, z]| [-x, z]).collect();
    [path, mirror]
        .map(|points| StateRun {
            look: StateLook::Faint,
            points,
        })
        .into()
}

/// The stretch of Lorenz's `path` that its still shape draws.
///
/// A path that settles gives its way in, from the start. One that never
/// settles gives [`LORENZ_TURNS`] turns that end nearly where they began and
/// reach far out, so the shape is a closed line with no loose ends. The gap
/// left, a few px at most, is spread over the whole stretch.
fn stretch(path: &[Point]) -> Vec<Point> {
    // Where each turn is at its top.
    let tops: Vec<usize> = (0..path.len()).filter(|&i| path[i].step).collect();
    let late: Vec<usize> = tops.iter().copied().filter(|&i| i >= LORENZ_WARM_UP).collect();
    let last = &late[late.len().saturating_sub(20)..];
    let (low, high) = last.iter().fold((f64::MAX, f64::MIN), |(low, high), &i| {
        (low.min(path[i].z), high.max(path[i].z))
    });
    if late.len() <= LORENZ_TURNS * 4 || high - low < SETTLED {
        let end = tops.get(WAY_IN_TURNS).copied().unwrap_or(path.len() - 1);
        return path[..=end].to_vec();
    }
    // A stretch is better the nearer its ends are and the farther out it
    // reaches.
    let score = |from: usize, to: usize| {
        let (a, b) = (path[from], path[to]);
        let gap = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt();
        gap - path[from..=to].iter().fold(0.0, |far: f64, p| far.max(p.x.abs()))
    };
    let best = late
        .iter()
        .zip(&late[LORENZ_TURNS..])
        .map(|(&from, &to)| (score(from, to), from, to))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, from, to)) = best else {
        return path.to_vec();
    };
    let (start, end) = (path[from], path[to]);
    path[from..=to]
        .iter()
        .enumerate()
        .map(|(i, point)| {
            let share = i as f64 / (to - from) as f64;
            Point {
                x: point.x + (start.x - end.x) * share,
                y: point.y + (start.y - end.y) * share,
                z: point.z + (start.z - end.z) * share,
                step: point.step,
            }
        })
        .collect()
}

/// The points of `path` where its line has turned [`LORENZ_TURN`] since the
/// last one kept, or [`LONG_TURN`] when that one is far behind, with its
/// first and last point. A point nearer than [`SAME`] to the last one kept
/// has no direction and is left out.
fn bends(mut path: impl Iterator<Item = [f32; 2]>) -> Vec<[f32; 2]> {
    let Some(first) = path.next() else {
        return Vec::new();
    };
    let (mut kept, mut before) = (vec![first], first);
    let mut heading: Option<f32> = None;
    for now in path {
        let [x, y] = [now[0] - before[0], now[1] - before[1]];
        if x.hypot(y) < SAME {
            continue;
        }
        let to = y.atan2(x);
        let turned = heading.map_or(0.0, |from| (to - from).sin().atan2((to - from).cos()).abs());
        let last = kept[kept.len() - 1];
        let long = (before[0] - last[0]).hypot(before[1] - last[1]) >= LONG_LINE;
        let bend = if long { LONG_TURN } else { LORENZ_TURN };
        if turned >= bend {
            kept.push(before);
            heading = Some(to);
        }
        heading = heading.or(Some(to));
        before = now;
    }
    kept.push(before);
    kept
}

/// Two dots nearer than this on both axes are one: a tenth of a pixel at
/// 100% zoom.
const SAME: f32 = 1e-3;

/// The name of the place the point is in, as the Side output has it: high
/// on the right.
fn place(params: &[f32], [x, _]: [f32; 2]) -> String {
    let name = match (is_henon(params), x > 0.0) {
        (false, false) => "Left wing",
        (false, true) => "Right wing",
        (true, false) => "Left half",
        (true, true) => "Right half",
    };
    name.to_string()
}

/// Attractor's face (module-faces.md, The shape form).
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::StateSpace,
    handles: &[],
    reads: &[],
    mode: Some("system"),
    draws: FaceDraw::StateSpace(StateDraw {
        views: &[
            StateView {
                x: "x",
                y: "z",
                frame: [-1.0, 1.0],
                path: StatePath::Line,
                arms: None,
                cycles: LORENZ_TRAIL,
            },
            // Hénon's map is a set of points, not a path: dots.
            StateView {
                x: "x",
                y: "y",
                frame: [-1.0, 1.0],
                path: StatePath::Dots,
                arms: None,
                cycles: HENON_TRAIL,
            },
        ],
        view,
        shape,
        rule: None,
        rate: "rate",
        place,
        handle: None,
        tether: None,
        live: None,
        image: None,
    }),
};

#[cfg(test)]
mod tests;
