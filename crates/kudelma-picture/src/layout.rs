//! Where each tile of a picture goes, and the way of each line
//! (patch-library.md, Layout): the steps of layered graph drawing. Open the
//! loops, give each tile a column, give each line that passes a column a
//! lane there, order each column to reduce crossings, then give each tile
//! and lane a height.
//!
//! It knows no names and draws nothing. A tile is its index, in the order
//! of the modules' IDs, and every tie goes to the lower one.

use std::cmp::Reverse;
use std::collections::BTreeSet;

/// How often the columns are ordered by what they join, alternating from
/// the left and from the right.
const ORDER_PASSES: usize = 30;
/// How often the heights are evened out, alternating the same way.
const HEIGHT_PASSES: usize = 40;

/// A pair of tiles with a line between them: where it starts and ends.
pub(crate) type Pair = (usize, usize);

/// A line between two tiles, as the layout reads it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Edge {
    /// Where it starts and ends.
    pub(crate) pair: Pair,
    /// True for a cable, false for modulation.
    pub(crate) cable: bool,
}

/// The column of each tile, and which lines go back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Columns {
    /// Each tile's column. A tile with no lines has none.
    pub(crate) of: Vec<Option<usize>>,
    /// The pairs whose line runs forwards, in order.
    pub(crate) forward: Vec<Pair>,
    /// The pairs whose line closes a loop, in order.
    pub(crate) back: Vec<Pair>,
}

impl Columns {
    /// How many columns there are.
    pub(crate) fn count(&self) -> usize {
        self.of.iter().flatten().max().map_or(0, |last| last + 1)
    }

    /// Gives every tile its column: one right of its furthest-right source,
    /// the sinks in the last, and a tile with nothing coming in just before
    /// the first it feeds.
    pub(crate) fn new(sinks: &[bool], edges: &[Edge]) -> Self {
        let count = sinks.len();
        let (forward, back) = open_loops(count, edges);
        let mut of: Vec<Option<usize>> = vec![None; count];
        for &(from, to) in forward.iter().chain(&back) {
            of[from] = Some(0);
            of[to] = Some(0);
        }
        let order = sorted(count, &forward);
        let mut feeds = vec![Vec::new(); count];
        let mut fed = vec![false; count];
        for &(from, to) in &forward {
            feeds[from].push(to);
            fed[to] = true;
        }
        for &from in &order {
            for &to in &feeds[from] {
                of[to] = of[to].max(of[from].map(|column| column + 1));
            }
        }
        let last = of.iter().flatten().max().copied();
        for (column, _) in of
            .iter_mut()
            .zip(sinks)
            .filter(|(column, sink)| **sink && column.is_some())
        {
            *column = last;
        }
        for tile in (0..count).filter(|&tile| !fed[tile]) {
            if let Some(first) = feeds[tile].iter().filter_map(|&to| of[to]).min() {
                of[tile] = Some(first.saturating_sub(1));
            }
        }
        Self { of, forward, back }
    }
}

/// The lines that run forwards, and those that close a loop.
///
/// The cables come first, so a loop made by modulation is opened at the
/// modulation. A loop of cables alone is opened at the tile most of whose
/// sources are placed already: where the signal enters it.
fn open_loops(count: usize, edges: &[Edge]) -> (Vec<Pair>, Vec<Pair>) {
    let cables: BTreeSet<Pair> = edges.iter().filter(|e| e.cable).map(|e| e.pair).collect();
    let others: BTreeSet<Pair> = edges
        .iter()
        .map(|e| e.pair)
        .filter(|pair| !cables.contains(pair))
        .collect();
    let mut back: BTreeSet<Pair> = cables.iter().chain(&others).copied().filter(|(a, b)| a == b).collect();
    let ahead: Vec<Pair> = cables.difference(&back).copied().collect();
    let feeds = targets(count, ahead.iter().copied());
    let sources = targets(count, ahead.iter().map(|&(from, to)| (to, from)));
    let mut placed = vec![false; count];
    // How many sources of each tile are not placed yet.
    let mut waits: Vec<usize> = sources.iter().map(Vec::len).collect();
    let mut ready: BTreeSet<usize> = (0..count).filter(|&tile| waits[tile] == 0).collect();
    // Every tile under this one is placed.
    let mut first = 0;
    loop {
        while first < count && placed[first] {
            first += 1;
        }
        if first == count {
            break;
        }
        let next = ready.pop_first().unwrap_or_else(|| {
            // Which such loop goes first changes nothing: none leads into
            // another.
            let entered = |tile: usize| sources[tile].iter().filter(|&&from| placed[from]).count();
            let looped = first_loop(&sources, &placed, first);
            let most = looped.into_iter().max_by_key(|&tile| (entered(tile), Reverse(tile)));
            most.unwrap_or(first)
        });
        back.extend(
            sources[next]
                .iter()
                .filter(|&&from| !placed[from])
                .map(|&from| (from, next)),
        );
        placed[next] = true;
        for &to in feeds[next].iter().filter(|&&to| !placed[to]) {
            waits[to] -= 1;
            if waits[to] == 0 {
                ready.insert(to);
            }
        }
    }
    let mut forward: BTreeSet<Pair> = cables.difference(&back).copied().collect();
    let mut feeds = targets(count, forward.iter().copied());
    for &(from, to) in &others {
        if from == to || leads(&feeds, to, from) {
            back.insert((from, to));
        } else {
            forward.insert((from, to));
            feeds[from].push(to);
        }
    }
    (forward.into_iter().collect(), back.into_iter().collect())
}

/// For each tile, what the pairs that start at it end at.
fn targets(count: usize, pairs: impl Iterator<Item = Pair>) -> Vec<Vec<usize>> {
    let mut targets = vec![Vec::new(); count];
    for (from, to) in pairs {
        targets[from].push(to);
    }
    targets
}

/// The tiles of a loop that no other loop leads into, found by going from
/// `start` to its sources, and to theirs, among the tiles not placed yet.
///
/// The tiles found so far are in parts, each a loop or a tile alone, and
/// each fed by the next. A way back to an earlier part joins all the parts
/// from there on into one. The last part is the answer once nothing more
/// feeds it. Each cable is followed once.
fn first_loop(sources: &[Vec<usize>], placed: &[bool], start: usize) -> Vec<usize> {
    let mut place = vec![None; sources.len()];
    let mut found = Vec::new();
    // The sources still to follow.
    let mut open = Vec::new();
    // Where each part starts in `found` and in `open`.
    let mut parts: Vec<(usize, usize)> = Vec::new();
    let mut next = start;
    loop {
        match place[next] {
            None => {
                place[next] = Some(found.len());
                parts.push((found.len(), open.len()));
                found.push(next);
                open.extend(sources[next].iter().copied().filter(|&from| !placed[from]));
            }
            Some(at) => {
                while parts.last().is_some_and(|&(first, _)| first > at) {
                    parts.pop();
                }
            }
        }
        let (first, followed) = parts.last().copied().unwrap_or_default();
        match open.pop() {
            Some(from) if open.len() >= followed => next = from,
            _ => return found.split_off(first),
        }
    }
}

/// True when the lines lead from `start` to `end`.
fn leads(feeds: &[Vec<usize>], start: usize, end: usize) -> bool {
    let mut seen = vec![false; feeds.len()];
    let mut open = vec![start];
    while let Some(tile) = open.pop() {
        if tile == end {
            return true;
        }
        if !std::mem::replace(&mut seen[tile], true) {
            open.extend(&feeds[tile]);
        }
    }
    false
}

/// The tiles with every source before what it feeds. `pairs` has no loop.
fn sorted(count: usize, pairs: &[Pair]) -> Vec<usize> {
    let mut waits = vec![0usize; count];
    for &(_, to) in pairs {
        waits[to] += 1;
    }
    let mut ready: BTreeSet<usize> = (0..count).filter(|&tile| waits[tile] == 0).collect();
    let feeds = targets(count, pairs.iter().copied());
    let mut order = Vec::with_capacity(count);
    while let Some(tile) = ready.pop_first() {
        order.push(tile);
        for &to in &feeds[tile] {
            waits[to] -= 1;
            if waits[to] == 0 {
                ready.insert(to);
            }
        }
    }
    order
}

/// The room one tile needs in its column, in whole pixels from the height
/// its lines are at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Room {
    /// Up to the top of its name.
    pub(crate) above: f32,
    /// Down to its square's bottom edge, or to the loop under it.
    pub(crate) below: f32,
}

/// The distances the heights keep, in whole pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spaces {
    /// Between the middles of two squares, at least.
    pub(crate) row: f32,
    /// Between two lanes.
    pub(crate) lane: f32,
    /// Between a lane and a tile's room.
    pub(crate) clear: f32,
}

/// The height of everything in the columns, in whole pixels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Heights {
    /// The middle of each tile's square. A tile with no lines is at 0.
    pub(crate) tiles: Vec<f32>,
    /// For each forward pair, its lane's height in each column it passes.
    pub(crate) lanes: Vec<Vec<f32>>,
    /// For each pair that goes back, how far down it runs. A tile's line to
    /// itself runs under its own square, and has none.
    pub(crate) back: Vec<Option<f32>>,
}

/// Something with a height in a column: a tile, or the lane of a line that
/// passes the column.
struct Item {
    column: usize,
    /// Its tile, or `None` for a lane.
    tile: Option<usize>,
    /// What it joins one column to the left.
    left: Vec<usize>,
    /// What it joins one column to the right.
    right: Vec<usize>,
}

/// The items in their columns.
struct Grid {
    items: Vec<Item>,
    /// Each column's items, from the top.
    columns: Vec<Vec<usize>>,
    /// Each forward pair's lanes.
    lanes: Vec<Vec<usize>>,
}

impl Heights {
    /// Orders the columns, then gives everything in them a height.
    pub(crate) fn new(columns: &Columns, rooms: &[Room], spaces: Spaces) -> Self {
        let mut grid = Grid::new(columns);
        grid.order();
        let heights = grid.heights(rooms, spaces);
        let mut tiles = vec![0.0; rooms.len()];
        for (item, height) in grid.items.iter().zip(&heights) {
            if let Some(tile) = item.tile {
                tiles[tile] = *height;
            }
        }
        let mut floors: Vec<f32> = grid
            .columns
            .iter()
            .map(|column| {
                let bottom = |&item: &usize| {
                    let below = grid.items[item].tile.map_or(0.0, |tile| rooms[tile].below);
                    heights[item] + below
                };
                column.iter().map(bottom).fold(f32::NEG_INFINITY, f32::max)
            })
            .collect();
        let mut back = vec![None; columns.back.len()];
        let span = |&(from, to): &Pair| {
            let ends = (columns.of[from].unwrap_or(0), columns.of[to].unwrap_or(0));
            (ends.0.min(ends.1), ends.0.max(ends.1))
        };
        let mut shortest: Vec<usize> = (0..columns.back.len())
            .filter(|&at| columns.back[at].0 != columns.back[at].1)
            .collect();
        shortest.sort_by_key(|&at| {
            let (first, last) = span(&columns.back[at]);
            (last - first, at)
        });
        for at in shortest {
            let (first, last) = span(&columns.back[at]);
            let floor = floors[first..=last].iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let height = floor + spaces.lane;
            floors[first..=last].fill(height);
            back[at] = Some(height);
        }
        Self {
            tiles,
            lanes: grid
                .lanes
                .iter()
                .map(|lanes| lanes.iter().map(|&item| heights[item]).collect())
                .collect(),
            back,
        }
    }
}

impl Grid {
    /// The tiles, and a lane in each column a forward line passes.
    fn new(columns: &Columns) -> Self {
        let item = |column, tile| Item {
            column,
            tile,
            left: Vec::new(),
            right: Vec::new(),
        };
        let mut items = Vec::new();
        let mut at = vec![usize::MAX; columns.of.len()];
        for (tile, column) in columns.of.iter().enumerate() {
            if let Some(column) = column {
                at[tile] = items.len();
                items.push(item(*column, Some(tile)));
            }
        }
        let mut lanes = Vec::with_capacity(columns.forward.len());
        for &(from, to) in &columns.forward {
            let (start, end) = (at[from], at[to]);
            let passed = items[start].column + 1..items[end].column;
            let mut before = start;
            let mut way = Vec::with_capacity(passed.len());
            for column in passed {
                let lane = items.len();
                items.push(item(column, None));
                items[before].right.push(lane);
                items[lane].left.push(before);
                way.push(lane);
                before = lane;
            }
            items[before].right.push(end);
            items[end].left.push(before);
            lanes.push(way);
        }
        let mut grid = vec![Vec::new(); columns.count()];
        for (at, item) in items.iter().enumerate() {
            grid[item.column].push(at);
        }
        Self {
            items,
            columns: grid,
            lanes,
        }
    }

    /// Orders each column by the average place of what it joins, from one
    /// side and then the other, and keeps the order with the fewest
    /// crossings.
    fn order(&mut self) {
        let mut places = self.places();
        let mut best = (self.crossings(), self.columns.clone());
        for pass in 0..ORDER_PASSES {
            let from_left = pass % 2 == 0;
            let count = self.columns.len();
            for step in 0..count {
                let column = if from_left { step } else { count - 1 - step };
                let wanted = |&item: &usize| {
                    let joined = self.joined(item, from_left);
                    let sum: usize = joined.iter().map(|&other| places[other]).sum();
                    match joined.len() {
                        0 => places[item] as f32,
                        count => sum as f32 / count as f32,
                    }
                };
                let mut keyed: Vec<(f32, usize)> = self.columns[column].iter().map(|i| (wanted(i), *i)).collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
                self.columns[column] = keyed.into_iter().map(|(_, item)| item).collect();
                for (place, &item) in self.columns[column].iter().enumerate() {
                    places[item] = place;
                }
            }
            let crossings = self.crossings();
            if crossings < best.0 {
                best = (crossings, self.columns.clone());
            }
        }
        self.columns = best.1;
    }

    /// What an item joins on one side.
    fn joined(&self, item: usize, left: bool) -> &[usize] {
        let item = &self.items[item];
        if left { &item.left } else { &item.right }
    }

    /// Each item's place in its column.
    fn places(&self) -> Vec<usize> {
        let mut places = vec![0; self.items.len()];
        for column in &self.columns {
            for (place, &item) in column.iter().enumerate() {
                places[item] = place;
            }
        }
        places
    }

    /// How many pairs of lines cross between two columns.
    fn crossings(&self) -> usize {
        let places = self.places();
        let between = |column: &Vec<usize>| {
            // From the top on the left, so a line crosses each earlier one
            // that ends below it.
            let mut ends: Vec<usize> = Vec::new();
            let mut crossings = 0;
            for &item in column {
                let mut right: Vec<usize> = self.items[item].right.iter().map(|&to| places[to]).collect();
                right.sort_unstable();
                for &end in &right {
                    crossings += ends.len() - ends.partition_point(|&other| other <= end);
                }
                for end in right {
                    ends.insert(ends.partition_point(|&other| other <= end), end);
                }
            }
            crossings
        };
        self.columns.iter().map(between).sum()
    }

    /// Each item's height: near the middle of what it joins, in its
    /// column's order, with the room it needs.
    fn heights(&self, rooms: &[Room], spaces: Spaces) -> Vec<f32> {
        let gap = |a: usize, b: usize| match (self.items[a].tile, self.items[b].tile) {
            (Some(a), Some(b)) => spaces.row.max(rooms[a].below + rooms[b].above),
            (Some(a), None) => rooms[a].below + spaces.clear,
            (None, Some(b)) => spaces.clear + rooms[b].above,
            (None, None) => spaces.lane,
        };
        // Each item's distance from the first of its column when the column
        // is packed.
        let mut packed = vec![0.0; self.items.len()];
        for column in &self.columns {
            for pair in column.windows(2) {
                packed[pair[1]] = packed[pair[0]] + gap(pair[0], pair[1]);
            }
        }
        let mut heights = packed.clone();
        for pass in 0..HEIGHT_PASSES {
            let from_left = pass % 2 == 0;
            let count = self.columns.len();
            for step in 0..count {
                let column = &self.columns[if from_left { step } else { count - 1 - step }];
                let shifts = column.iter().map(|&item| {
                    let mut joined: Vec<f32> = self.joined(item, from_left).iter().map(|&o| heights[o]).collect();
                    joined.sort_by(f32::total_cmp);
                    let wanted = match joined.len() {
                        0 => heights[item],
                        count => joined[(count - 1) / 2],
                    };
                    wanted - packed[item]
                });
                for (&item, shift) in column.iter().zip(rising(shifts)) {
                    heights[item] = packed[item] + shift;
                }
            }
        }
        // The packed distances are whole, and a column's shifts never fall,
        // so rounding keeps every distance.
        heights
            .iter()
            .zip(&packed)
            .map(|(at, packed)| (at - packed + 0.5).floor() + packed)
            .collect()
    }
}

/// The nearest numbers to `wanted`, in least squares, that never fall: each
/// run that would fall takes its average.
fn rising(wanted: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut runs: Vec<(f32, usize)> = Vec::new();
    for number in wanted {
        let mut run = (number, 1);
        while let Some(&(before, count)) = runs.last() {
            if before <= run.0 {
                break;
            }
            runs.pop();
            let both = count + run.1;
            run = ((before * count as f32 + run.0 * run.1 as f32) / both as f32, both);
        }
        runs.push(run);
    }
    runs.into_iter()
        .flat_map(|(number, count)| std::iter::repeat_n(number, count))
        .collect()
}

#[cfg(test)]
mod tests;
