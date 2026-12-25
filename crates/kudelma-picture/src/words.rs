//! A level's structure in words, for a reader who does not see the picture.

use crate::{Level, LinkKind};
use std::collections::{BTreeMap, BTreeSet};

/// Says how many modules the level has, how its cables run, what modulates
/// what, and which modules nothing joins: "6 modules. MIDI Note to Add to
/// Oscillator to Amplifier to Audio Out. Oscillator feeds back to Add through Depth and Offset."
///
/// Each pair of tiles that cables join is said once.
pub fn describe(level: &Level) -> String {
    let titles: Vec<String> = level.tiles.iter().map(crate::LevelTile::title).collect();
    let places: BTreeMap<u32, usize> = level.tiles.iter().enumerate().map(|(at, tile)| (tile.id, at)).collect();
    let mut cables = vec![Vec::new(); titles.len()];
    let mut modulates: BTreeMap<(usize, bool), Vec<usize>> = BTreeMap::new();
    let mut joined = BTreeSet::new();
    for link in &level.links {
        let (Some(&from), Some(&to)) = (places.get(&link.from), places.get(&link.to)) else {
            continue;
        };
        joined.extend([from, to]);
        match link.kind {
            LinkKind::Cable { .. } => cables[from].push(to),
            LinkKind::Modulation { enabled } => modulates.entry((from, !enabled)).or_default().push(to),
        }
    }
    let name = |at: &usize| titles[*at].as_str();
    let mut sentences = vec![count(level)];
    for path in paths(&cables) {
        sentences.push(match path {
            Path::Forward(tiles) => tiles.iter().map(name).collect::<Vec<_>>().join(" to "),
            Path::Back(tiles) => {
                let (first, last) = (tiles[0], tiles[tiles.len() - 1]);
                let through = &tiles[1..tiles.len() - 1];
                let to = if first == last { "itself" } else { name(&last) };
                let mut sentence = format!("{} feeds back to {to}", name(&first));
                if !through.is_empty() {
                    sentence += " through ";
                    sentence += &list(through.iter().map(name));
                }
                sentence
            }
        });
    }
    for ((from, off), to) in &modulates {
        let to = list(to.iter().map(|to| if to == from { "itself" } else { name(to) }));
        let off = if *off { ", but this is switched off" } else { "" };
        sentences.push(format!("{} modulates {to}{off}", name(from)));
    }
    let alone: Vec<&str> = (0..titles.len())
        .filter(|at| !joined.contains(at))
        .map(|at| name(&at))
        .collect();
    if !alone.is_empty() && titles.len() > 1 {
        sentences.push(format!("Not connected: {}", list(alone.into_iter())));
    }
    sentences.join(". ") + "."
}

/// "1 module", or "3 modules and 2 sub-patches".
fn count(level: &Level) -> String {
    let some = |count: usize, one: &str, more: &str| format!("{count} {}", if count == 1 { one } else { more });
    let inside = level.tiles.iter().filter(|tile| tile.sub_patch).count();
    let modules = level.tiles.len() - inside;
    let sub_patches = some(inside, "sub-patch", "sub-patches");
    match (modules, inside) {
        (_, 0) => some(modules, "module", "modules"),
        (0, _) => sub_patches,
        _ => format!("{} and {sub_patches}", some(modules, "module", "modules")),
    }
}

/// "A", "A and B", or "A, B and C".
fn list<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// A run of tiles, each joined to the next by a cable.
enum Path {
    /// It runs with the signal.
    Forward(Vec<usize>),
    /// It is all in one loop, which its last step closes: at its own first
    /// tile, or at one that is not on the way.
    Back(Vec<usize>),
}

/// Splits the cables into runs that use each joined pair once, the longest
/// run from each start first.
fn paths(cables: &[Vec<usize>]) -> Vec<Path> {
    let (order, back) = flow(cables);
    // How many steps forward each tile is from the end of its longest run.
    let mut depth = vec![0_usize; cables.len()];
    for &at in order.iter().rev() {
        let steps = cables[at].iter().filter(|&&to| !back.contains(&(at, to)));
        depth[at] = steps.map(|&to| depth[to] + 1).max().unwrap_or(0);
    }
    let mut left: Vec<Vec<usize>> = cables.to_vec();
    // The shortest way on last, so each is taken off the end: a step back
    // after every step forward, and the first tile first among equals.
    for (at, steps) in left.iter_mut().enumerate() {
        steps.sort_by_key(|&to| {
            let ahead = if back.contains(&(at, to)) { 0 } else { depth[to] + 1 };
            (ahead, std::cmp::Reverse(to))
        });
    }
    let mut paths = Vec::new();
    for &start in &order {
        while !left[start].is_empty() {
            let mut path = vec![start];
            let mut at = start;
            let mut closes = false;
            while let Some(to) = left[at].pop() {
                path.push(to);
                if back.contains(&(at, to)) {
                    closes = true;
                    break;
                }
                at = to;
            }
            if !closes {
                paths.push(Path::Forward(path));
                continue;
            }
            let split = loop_start(cables, &path);
            if split > 0 {
                paths.push(Path::Forward(path[..=split].to_vec()));
            }
            paths.push(Path::Back(path.split_off(split)));
        }
    }
    paths
}

/// Where in `path`, whose last step closes a loop, the loop starts: at the
/// tile it goes back to, or, when that tile is not on the way there, at the
/// first one the loop holds. What comes before only leads into the loop.
fn loop_start(cables: &[Vec<usize>], path: &[usize]) -> usize {
    let Some((&target, way)) = path.split_last() else {
        return 0;
    };
    if let Some(at) = way.iter().position(|&at| at == target) {
        return at;
    }
    let mut reached = BTreeSet::from([target]);
    let mut open = vec![target];
    while let Some(at) = open.pop() {
        open.extend(cables[at].iter().copied().filter(|&to| reached.insert(to)));
    }
    way.iter().position(|at| reached.contains(at)).unwrap_or(0)
}

/// The tiles in signal order, and the steps that close a loop. It starts
/// from the tiles nothing feeds, so a loop is entered where the signal
/// enters it.
fn flow(cables: &[Vec<usize>]) -> (Vec<usize>, BTreeSet<(usize, usize)>) {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        Open,
        Done,
    }
    let fed: BTreeSet<usize> = cables.iter().flatten().copied().collect();
    // The last start comes first in the order, so the first tile goes last.
    let unfed = (0..cables.len()).rev().filter(|at| !fed.contains(at));
    let starts = unfed.chain(0..cables.len());
    let mut seen = vec![Seen::No; cables.len()];
    let mut back = BTreeSet::new();
    let mut order = Vec::new();
    for start in starts {
        if seen[start] != Seen::No {
            continue;
        }
        // A stack of its own, so a long patch cannot overflow the thread's.
        seen[start] = Seen::Open;
        let mut open = vec![(start, 0)];
        while let Some((at, next)) = open.last_mut() {
            let Some(&to) = cables[*at].get(*next) else {
                seen[*at] = Seen::Done;
                order.push(*at);
                open.pop();
                continue;
            };
            *next += 1;
            match seen[to] {
                Seen::No => {
                    seen[to] = Seen::Open;
                    open.push((to, 0));
                }
                Seen::Open => {
                    back.insert((*at, to));
                }
                Seen::Done => {}
            }
        }
    }
    order.reverse();
    (order, back)
}
