//! The rules that place tiles with no saved position, so a patch reads left
//! to right (`docs/design/auto-placement.md`, rules 1 to 5).
//!
//! The rules need only each tile's size and what feeds it, in any units, so
//! the app's canvas and the patch library's pictures share them.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet};

/// Left edge of each column: every column is as wide as its widest tile,
/// plus a gap for cables, so tiles in neighbouring columns never overlap.
fn column_starts(widths: &[f32], column_gap: f32) -> Vec<f32> {
    let mut x = 0.0;
    widths
        .iter()
        .map(|w| {
            let start = x;
            x += w + column_gap;
            start
        })
        .collect()
}

/// Each module's sources, as `(input index, source module)` in input
/// order. Cables from a module to itself are left out.
pub type Sources = BTreeMap<u32, Vec<(usize, u32)>>;

/// A tile as the auto layout places it: its size, and whether it is a
/// sink that goes in the last column (rule 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedTile {
    /// Its width, in the caller's units.
    pub width: f32,
    /// Its height, in the caller's units.
    pub height: f32,
    /// An audio output or a level's Sub-patch Output tile.
    pub sink: bool,
}

/// The space the caller keeps between tiles. Every value, and every tile's
/// size, is a whole number of the caller's grid units, so every position is
/// on the grid (rule 6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// Between two columns, for cables.
    pub column_gap: f32,
    /// Between two tiles of a column.
    pub gap: f32,
    /// The least width of a column, also of one with no tile.
    pub min_width: f32,
}

/// Places the tiles of one level that have no position, given each
/// tile's sources as `(input index, source tile)` (rules 1 to 5).
///
/// Columns run left to right by signal flow (`columns_by_flow`), and
/// sinks go in the last one. Each column is as wide as its widest tile
/// (even tiles that already have a position count), so a wide panel
/// never overlaps the next column. Within a column, tiles are sorted by the
/// average height of their placed sources, then, on a tie, of the targets
/// a first pass gave them, and each one lines up with its
/// main source (the one feeding its first connected input) when there is
/// room. New tiles go below the level's tiles that already have positions,
/// so nothing overlaps.
pub fn place(
    tiles: &BTreeMap<u32, PlacedTile>,
    mut sources: Sources,
    spacing: Spacing,
    positions: &mut BTreeMap<u32, (f32, f32)>,
) {
    for list in sources.values_mut() {
        list.sort_unstable();
    }
    let mut depth = columns_by_flow(&sources);

    // Rule 3: sinks go in the last column, one right of everything else.
    let is_sink = |id: u32| tiles.get(&id).is_some_and(|tile| tile.sink);
    let last = depth
        .iter()
        .filter(|(id, _)| !is_sink(**id))
        .map(|(_, d)| d + 1)
        .max()
        .unwrap_or(0);
    for (id, d) in depth.iter_mut() {
        if is_sink(*id) {
            *d = last;
        }
    }

    let columns = depth.values().max().map_or(0, |d| d + 1);
    let mut widths = vec![spacing.min_width; columns];
    let mut by_column: Vec<Vec<u32>> = vec![Vec::new(); columns];
    for (&id, tile) in tiles {
        let column = depth.get(&id).copied().unwrap_or(0);
        widths[column] = widths[column].max(tile.width);
        if !positions.contains_key(&id) {
            by_column[column].push(id);
        }
    }
    let starts = column_starts(&widths, spacing.column_gap);

    // Below every placed tile of the level, by its own height: a tile is
    // many grid units tall, more with many ports.
    let top = tiles
        .iter()
        .filter_map(|(id, tile)| positions.get(id).map(|p| p.1 + tile.height + spacing.gap))
        .fold(0.0, f32::max);
    let fill = |positions: &mut BTreeMap<u32, (f32, f32)>, targets: &BTreeMap<u32, f32>| {
        for (column, ids) in by_column.iter().enumerate() {
            // Rule 4: near the tiles that feed it, then, among tiles that
            // tie, near the tiles it feeds. Tiles with no placed source
            // come last.
            let mut keyed: Vec<(Option<f32>, Option<f32>, u32)> = ids
                .iter()
                .map(|&id| (mean_source_y(&sources[&id], positions), targets.get(&id).copied(), id))
                .collect();
            keyed.sort_by(|(a, a_to, a_id), (b, b_to, b_id)| {
                by_height(*a, *b).then(by_height(*a_to, *b_to)).then(a_id.cmp(b_id))
            });
            let mut next_y = top;
            for (_, _, id) in keyed {
                // Rule 5: level with the main source, or lower if a tile
                // above is in the way.
                let main = sources[&id].iter().find_map(|(_, s)| positions.get(s)).map(|p| p.1);
                let y = main.map_or(next_y, |y| y.max(next_y));
                positions.insert(id, (starts[column], y));
                next_y = y + tiles[&id].height + spacing.gap;
            }
        }
    };
    // A first pass places every new tile by its sources alone. Where two
    // tiles of a column tie, a second pass orders them by the average
    // height their targets had in the first pass (rule 4).
    fill(positions, &BTreeMap::new());
    let targets = mean_target_ys(&sources, positions, by_column.iter().flatten().copied());
    for id in by_column.iter().flatten() {
        positions.remove(id);
    }
    fill(positions, &targets);
}

/// Orders two average heights: the one nearer the top first, and a
/// missing one last.
fn by_height(a: Option<f32>, b: Option<f32>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// The average top of each tile's targets that have a position, for the
/// tiles in `ids` that feed at least one. A target is a tile with a cable
/// from the tile.
fn mean_target_ys(
    sources: &Sources,
    positions: &BTreeMap<u32, (f32, f32)>,
    ids: impl Iterator<Item = u32>,
) -> BTreeMap<u32, f32> {
    let mut sums: BTreeMap<u32, (f32, usize)> = ids.map(|id| (id, (0.0, 0))).collect();
    for (target, list) in sources {
        let Some(&(_, y)) = positions.get(target) else {
            continue;
        };
        let mut seen: Vec<u32> = list.iter().map(|(_, s)| *s).collect();
        seen.sort_unstable();
        seen.dedup();
        for source in seen {
            if let Some((sum, n)) = sums.get_mut(&source) {
                *sum += y;
                *n += 1;
            }
        }
    }
    sums.into_iter()
        .filter(|(_, (_, n))| *n > 0)
        .map(|(id, (sum, n))| (id, sum / n as f32))
        .collect()
}

/// The column of every module: one right of its furthest-right source,
/// and 0 for a module with no sources (rule 1).
///
/// A module is given its column once all of its sources have one. When
/// every module left is waiting on a feedback loop, the next one is the
/// module with the most sources already placed, lowest ID on a tie, so the
/// loop is opened where the signal enters it (rule 2).
fn columns_by_flow(sources: &Sources) -> BTreeMap<u32, usize> {
    // How many of each module's sources have a column, which modules each
    // source feeds, and the modules whose sources all have one. A placement
    // then updates only the modules it feeds, so a long chain is placed in
    // one pass rather than one scan of every module for each.
    let mut placed: BTreeMap<u32, usize> = sources.keys().map(|&id| (id, 0)).collect();
    let mut feeds: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (&id, list) in sources {
        for &(_, source) in list {
            feeds.entry(source).or_default().push(id);
        }
    }
    let mut ready: BTreeSet<u32> = sources
        .iter()
        .filter(|(_, list)| list.is_empty())
        .map(|(&id, _)| id)
        .collect();
    let mut depth: BTreeMap<u32, usize> = BTreeMap::new();
    while depth.len() < sources.len() {
        let next = ready.pop_first().or_else(|| {
            sources
                .keys()
                .filter(|id| !depth.contains_key(id))
                .max_by_key(|id| (placed[id], Reverse(**id)))
                .copied()
        });
        let Some(id) = next else {
            break;
        };
        let d = sources[&id]
            .iter()
            .filter_map(|(_, s)| depth.get(s))
            .map(|d| d + 1)
            .max()
            .unwrap_or(0);
        depth.insert(id, d);
        for consumer in feeds.get(&id).into_iter().flatten() {
            if depth.contains_key(consumer) {
                continue;
            }
            let count = placed.get_mut(consumer).expect("every consumer has sources");
            *count += 1;
            if *count == sources[consumer].len() {
                ready.insert(*consumer);
            }
        }
    }
    depth
}

/// The average top of the sources in `list` that already have a position,
/// or `None` if none has.
fn mean_source_y(list: &[(usize, u32)], positions: &BTreeMap<u32, (f32, f32)>) -> Option<f32> {
    let ys: Vec<f32> = list.iter().filter_map(|(_, s)| positions.get(s)).map(|p| p.1).collect();
    (!ys.is_empty()).then(|| ys.iter().sum::<f32>() / ys.len() as f32)
}

#[cfg(test)]
mod tests;
