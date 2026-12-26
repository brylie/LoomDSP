//! Drifting Cells' face: the cells as they drift, the probe with its cell
//! lit, and how far it is from the edge (living-systems.md, Drifting Cells,
//! rule 9).

use super::{VORONOI_STREAMS, VoronoiField, seeds_from};
use crate::rand::seed_from;
use kudelma_core::{
    FaceDraw, FaceKind, FaceSpec, Handle, StateDraw, StateLive, StateLook, StateNow, StatePath, StateRun, StateView,
};
use kudelma_dsp::systems::voronoi::{MOST_SEEDS, Voronoi as Plane, wrap};

/// A place on the plane, or a way from one to another.
type Place = [f32; 2];

/// The four sides of the plane, as half planes: `p . side <= 1`.
const SIDES: [Place; 4] = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];

/// Shorter than this is no way at all: two places on one spot.
const NOTHING: f32 = 1e-6;

/// A corner of a cell, and the seed point on the other side of the edge that
/// leaves it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Corner {
    at: Place,
    beyond: usize,
}

/// `a . b`.
fn dot(a: Place, b: Place) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// `a` moved by `way`.
fn moved(a: Place, way: Place) -> Place {
    [a[0] + way[0], a[1] + way[1]]
}

/// The short way around the plane from `a` to `b`.
fn way(a: Place, b: Place) -> Place {
    [0, 1].map(|axis| wrap(f64::from(b[axis] - a[axis])) as f32)
}

/// The nine ways to the plane's own copies, itself in the middle: the plane
/// wraps, so what leaves on one side comes back on the other.
fn copies() -> impl Iterator<Item = Place> {
    (0..9).map(|i| [(i % 3) as f32 * 2.0 - 2.0, (i / 3) as f32 * 2.0 - 2.0])
}

/// The part of `shape`, which has no hollows, where `p . side <= reach`. The
/// new edge has `beyond` on its other side.
fn cut(shape: &[Corner], side: Place, reach: f32, beyond: usize) -> Vec<Corner> {
    let past = |corner: &Corner| dot(corner.at, side) - reach;
    let mut kept = Vec::with_capacity(shape.len() + 1);
    for (i, a) in shape.iter().enumerate() {
        let b = &shape[(i + 1) % shape.len()];
        let (from, to) = (past(a), past(b));
        let across = |beyond| {
            let share = from / (from - to);
            Corner {
                at: [0, 1].map(|axis| a.at[axis] + (b.at[axis] - a.at[axis]) * share),
                beyond,
            }
        };
        if from <= 0.0 {
            kept.push(*a);
            if to > 0.0 {
                kept.push(across(beyond));
            }
        } else if to <= 0.0 {
            kept.push(across(a.beyond));
        }
    }
    kept
}

/// The cell of seed point `own`, its corners as ways from that point: the
/// places nearer to it than to any other, and to any copy of one.
fn cell(seeds: &[Place], own: usize) -> Vec<Corner> {
    let mut shape: Vec<Corner> = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        .map(|at| Corner { at, beyond: own })
        .to_vec();
    for (other, &seed) in seeds.iter().enumerate().filter(|&(other, _)| other != own) {
        let near = way(seeds[own], seed);
        for copy in copies() {
            let to = moved(near, copy);
            let square = dot(to, to);
            if square > NOTHING {
                shape = cut(&shape, to, square * 0.5, other);
            }
        }
    }
    shape
}

/// The part of the line from `a` to `b` on the plane, if any of it is.
fn inside(a: Place, b: Place) -> Option<[Place; 2]> {
    let (mut start, mut end) = (0.0f32, 1.0f32);
    for side in SIDES {
        let (from, to) = (dot(a, side) - 1.0, dot(b, side) - 1.0);
        if from > 0.0 && to > 0.0 {
            return None;
        }
        if from > 0.0 {
            start = start.max(from / (from - to));
        } else if to > 0.0 {
            end = end.min(from / (from - to));
        }
    }
    let at = |share: f32| [0, 1].map(|axis| a[axis] + (b[axis] - a[axis]) * share);
    (start < end).then(|| [at(start), at(end)])
}

/// The line from `from` along `along`, wrapped around the plane, as a run for
/// each piece of it.
fn line(look: StateLook, from: Place, along: Place) -> impl Iterator<Item = StateRun> {
    let to = moved(from, along);
    let pieces = copies().filter_map(move |copy| inside(moved(from, copy), moved(to, copy)));
    pieces.map(move |piece| StateRun {
        look,
        points: piece.to_vec(),
    })
}

/// Every edge between two cells, once, and each seed point.
fn cells(seeds: &[Place]) -> Vec<StateRun> {
    let mut runs = Vec::new();
    for (own, &seed) in seeds.iter().enumerate() {
        let shape = cell(seeds, own);
        for (i, corner) in shape.iter().enumerate().filter(|(_, corner)| corner.beyond >= own) {
            let next = shape[(i + 1) % shape.len()].at;
            let along = [next[0] - corner.at[0], next[1] - corner.at[1]];
            runs.extend(line(StateLook::Edge, moved(seed, corner.at), along));
        }
    }
    runs.push(StateRun {
        look: StateLook::Marks,
        points: seeds.to_vec(),
    });
    runs
}

/// The probe's cell lit, and the white line from the probe to the nearest
/// edge, as long as the Edge output's distance: the module's own arithmetic,
/// from the nearest two seed points.
fn reading(seeds: &[Place], probe: Place) -> (Vec<StateRun>, Vec<StateRun>) {
    let mut near: Vec<(f32, usize, Place)> = seeds
        .iter()
        .enumerate()
        .map(|(index, &seed)| {
            let to = way(probe, seed);
            (dot(to, to), index, to)
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [(first, own, to_own), (second, _, to_other), ..] = near[..] else {
        return (Vec::new(), Vec::new());
    };
    let shape = cell(seeds, own);
    let lit = copies().filter_map(|copy| {
        let start = moved(seeds[own], copy);
        let mut part: Vec<Corner> = shape
            .iter()
            .map(|corner| Corner {
                at: moved(start, corner.at),
                ..*corner
            })
            .collect();
        for side in SIDES {
            part = cut(&part, side, 1.0, own);
        }
        (part.len() > 2).then(|| StateRun {
            look: StateLook::Lit,
            points: part.iter().map(|corner| corner.at).collect(),
        })
    });
    let gap = [to_other[0] - to_own[0], to_other[1] - to_own[1]];
    let apart = dot(gap, gap);
    let reach = if apart > NOTHING {
        let share = (second - first) / (2.0 * apart);
        line(StateLook::Reach, probe, gap.map(|v| v * share)).collect()
    } else {
        Vec::new()
    };
    (lit.collect(), reach)
}

/// The settings X and Y, where the handle is.
fn set(params: &[f32]) -> Place {
    [params[VoronoiField::X], params[VoronoiField::Y]]
}

/// The picture now, from the seed points and then the probe. The dashed line
/// from the handle goes the short way around, as the jacks may carry the
/// probe over an edge.
fn now(params: &[f32], points: &[Place]) -> StateNow {
    let Some((&probe, seeds)) = points.split_last() else {
        return StateNow {
            runs: Vec::new(),
            path: Vec::new(),
            named: None,
        };
    };
    let (mut runs, reach) = reading(seeds, probe);
    runs.extend(cells(seeds));
    // One edge of the plane is the other one, so a handle on an edge has two
    // places for its probe: the one under the handle is drawn.
    let shift = way(set(params), probe);
    let shown = if dot(shift, shift) > NOTHING {
        runs.extend(line(StateLook::Shift, set(params), shift));
        probe
    } else {
        set(params)
    };
    runs.extend(reach);
    StateNow {
        runs,
        path: vec![shown],
        named: None,
    }
}

/// The cells where they start, by Seeds and Seed: the still shape.
fn start(params: &[f32]) -> Vec<StateRun> {
    let plane = Plane::new(VORONOI_STREAMS.word(seed_from(params[VoronoiField::SEED]), 0, 0));
    let seeds: Vec<Place> = (0..seeds_from(params[VoronoiField::SEEDS]))
        .map(|index| {
            let (x, y) = plane.place(index);
            [x as f32, y as f32]
        })
        .collect();
    cells(&seeds)
}

/// Drifting Cells' face (module-faces.md, The shape form).
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::StateSpace,
    handles: &[Handle::both("x", "y")],
    reads: &[],
    mode: None,
    draws: FaceDraw::StateSpace(StateDraw {
        views: &[StateView {
            x: "x",
            y: "y",
            frame: [-1.0, 1.0],
            path: StatePath::Point,
            arms: None,
            cycles: 1,
        }],
        view: |_| 0,
        shape: start,
        rule: None,
        live: Some(StateLive {
            points: MOST_SEEDS + 1,
            draw: now,
        }),
        image: None,
        rate: "drift",
        place: |_, _| String::new(),
        handle: Some(|params, _| set(params)),
        tether: None,
    }),
};

#[cfg(test)]
mod tests;
