//! Cuts a panel's blocks into the order they are read in
//! (`docs/design/panels.md`, Focus order): first between rows, then at the
//! side of a frame, and where neither cut is clear, one block at a time.
//!
//! Cutting a page into parts by the empty space across it, and reading the
//! parts in turn, is a known way to find a page's reading order (Nagy and
//! Seth, ICPR 1984; Meunier, ICDAR 2005; cited by their records). Ours cuts
//! rows first, and columns only at a frame, so a panel with no frame reads
//! by row and then column.

use super::Area;

/// One block: a frame with what is in it, or something in no frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Block {
    /// Where it is.
    pub area: Area,
    /// It is a frame.
    pub frame: bool,
}

impl Block {
    /// True when the two have a column in common.
    fn shares_columns(&self, other: &Self) -> bool {
        self.area.x < other.area.right() && other.area.x < self.area.right()
    }

    /// True when the two have a row in common.
    fn shares_rows(&self, other: &Self) -> bool {
        self.area.y < other.area.bottom() && other.area.y < self.area.bottom()
    }

    /// True when this block is read before `other`, whatever else is there:
    /// it is above it, or to its left in the same rows with a frame as one
    /// of the two.
    fn leads(&self, other: &Self) -> bool {
        let above = self.area.bottom() <= other.area.y && self.shares_columns(other);
        let left = self.area.right() <= other.area.x && self.shares_rows(other);
        above || (left && (self.frame || other.frame))
    }
}

/// The order blocks are read in.
#[derive(Debug)]
pub(super) struct Read {
    /// The number of each block, in the order they are read.
    pub order: Vec<usize>,
    /// How many times a block was looked at, for a test of what it costs.
    pub looks: usize,
    /// How many blocks were read one at a time, for the same test.
    pub singles: usize,
}

/// The blocks not read yet of one part of the panel.
struct Rest {
    /// Their numbers, which is by row.
    rows: Vec<usize>,
    /// Their numbers, by column.
    columns: Vec<usize>,
}

/// What has been read, and what waits for it.
struct Reader<'a> {
    blocks: &'a [Block],
    /// For each block, how many that lead it are not read yet.
    waits: Vec<usize>,
    read: Read,
}

impl Reader<'_> {
    /// Reads `block`: those it leads wait for one less.
    fn take(&mut self, block: usize) {
        self.read.order.push(block);
        self.read.looks += self.blocks.len();
        for (other, waits) in self.waits.iter_mut().enumerate() {
            if self.blocks[block].leads(&self.blocks[other]) {
                *waits -= 1;
            }
        }
    }

    /// The parts above and below the first line between two rows that no
    /// block of `rest` crosses.
    fn cut_rows(&mut self, rest: &Rest) -> Option<(Rest, Rest)> {
        self.read.looks += rest.rows.len();
        let mut bottom = i64::MIN;
        let at = rest.rows.iter().position(|block| {
            let area = self.blocks[*block].area;
            let clear = bottom != i64::MIN && area.y >= bottom;
            bottom = bottom.max(area.bottom());
            clear
        })?;
        self.read.looks += rest.rows.len() + rest.columns.len();
        let first = rest.rows[at];
        let (above, below) = rest.columns.iter().partition(|block| **block < first);
        let (rows, below_rows) = rest.rows.split_at(at);
        Some((
            Rest {
                rows: rows.to_vec(),
                columns: above,
            },
            Rest {
                rows: below_rows.to_vec(),
                columns: below,
            },
        ))
    }

    /// The parts left and right of the leftmost side of a frame that no
    /// block of `rest` crosses and that has a block on both sides.
    fn cut_columns(&mut self, rest: &Rest) -> Option<(Rest, Rest)> {
        self.read.looks += rest.columns.len();
        let blocks = self.blocks;
        let mut starts_looked_at = 0;
        // The rightmost side so far, of any block and of a frame.
        let (mut right, mut frames_right) = (i64::MIN, i64::MIN);
        let at = rest.columns.iter().enumerate().position(|(at, block)| {
            let x = blocks[*block].area.x;
            let clear = right != i64::MIN && x >= right;
            let mut starts = rest.columns[at..]
                .iter()
                .take_while(|block| blocks[**block].area.x == x)
                .inspect(|_| starts_looked_at += 1);
            let cut = clear && (frames_right == right || starts.any(|block| blocks[*block].frame));
            right = right.max(blocks[*block].area.right());
            if blocks[*block].frame {
                frames_right = frames_right.max(blocks[*block].area.right());
            }
            cut
        });
        self.read.looks += starts_looked_at;
        let at = at?;
        self.read.looks += rest.rows.len() + rest.columns.len() + blocks.len();
        let (left, after) = rest.columns.split_at(at);
        let mut is_left = vec![false; blocks.len()];
        for block in left {
            is_left[*block] = true;
        }
        let (left_rows, rows) = rest.rows.iter().partition(|block| is_left[**block]);
        Some((
            Rest {
                rows: left_rows,
                columns: left.to_vec(),
            },
            Rest {
                rows,
                columns: after.to_vec(),
            },
        ))
    }
}

/// The order `blocks` are read in. They are sorted by row, then column, and
/// then by what decides between two at one place.
pub(super) fn read(blocks: &[Block]) -> Read {
    let mut read = Read {
        order: Vec::with_capacity(blocks.len()),
        looks: 0,
        singles: 0,
    };
    if !blocks.iter().any(|block| block.frame) {
        read.order.extend(0..blocks.len());
        return read;
    }
    read.looks += blocks.len() * blocks.len();
    let waits = blocks
        .iter()
        .map(|block| blocks.iter().filter(|other| other.leads(block)).count())
        .collect();
    let mut columns: Vec<usize> = (0..blocks.len()).collect();
    columns.sort_by_key(|block| blocks[*block].area.x);
    let mut reader = Reader { blocks, waits, read };
    // What is not read yet, the next part last.
    let mut parts = vec![Rest {
        rows: (0..blocks.len()).collect(),
        columns,
    }];
    while let Some(mut rest) = parts.pop() {
        reader.read.looks += rest.rows.len();
        if !rest.rows.iter().any(|block| blocks[*block].frame) {
            for block in rest.rows {
                reader.take(block);
            }
            continue;
        }
        let cut = reader.cut_rows(&rest).or_else(|| reader.cut_columns(&rest));
        if let Some((first, second)) = cut {
            parts.push(second);
            parts.push(first);
            continue;
        }
        reader.read.singles += 1;
        let ready = rest.rows.iter().position(|block| reader.waits[*block] == 0);
        // To find it, and to take it out of both lists.
        reader.read.looks += ready.unwrap_or(rest.rows.len()) + rest.rows.len() + rest.columns.len();
        if let Some(block) = rest.rows.get(ready.unwrap_or(0)).copied() {
            reader.take(block);
            rest.rows.retain(|other| *other != block);
            rest.columns.retain(|other| *other != block);
            parts.push(rest);
        }
    }
    reader.read
}

#[cfg(test)]
mod tests;
