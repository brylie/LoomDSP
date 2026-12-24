//! Elementary cellular automata: a row of live and dead cells grows the next
//! row by a rule over each cell and its two neighbours.
//!
//! S. Wolfram, "Statistical Mechanics of Cellular Automata", Reviews of
//! Modern Physics 55, 1983, pages 601 to 644, numbers the 256 rules: the
//! three cells (left, centre, right), live as 1, read as a binary number give
//! a case from 0 to 7, and bit k of the rule is the next state in case k.
//!
//! A row here is a bit mask: bit i is cell i. The row closes into a ring, so
//! the left neighbour of cell 0 is the last cell. One growth is a few shifts
//! and a table of eight masks, so it allocates nothing and takes the same
//! time for every rule.
//!
//! ```
//! use kudelma_dsp::automaton::grow;
//!
//! // Rule 90 makes each cell the exclusive or of its neighbours.
//! assert_eq!(grow(0b0000_1000, 8, 90), 0b0001_0100);
//! ```

/// The most cells a row can have.
pub const MAX_WIDTH: u32 = 64;

/// The mask of the first `width` cells. `width` from 1 to [`MAX_WIDTH`].
#[inline]
pub fn mask(width: u32) -> u64 {
    debug_assert!((1..=MAX_WIDTH).contains(&width), "a row has 1 to 64 cells");
    if width >= MAX_WIDTH {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

/// The next row of `cells`, a ring of `width` cells (1 to [`MAX_WIDTH`]),
/// under `rule`. Cells past `width` are ignored, and are dead in the result.
#[inline]
pub fn grow(cells: u64, width: u32, rule: u8) -> u64 {
    let mask = mask(width);
    let centre = cells & mask;
    let last = width - 1;
    // Bit i of `left` holds cell i - 1, and of `right` cell i + 1, round the
    // ring. With one cell, both are the cell itself.
    let left = ((centre << 1) | (centre >> last)) & mask;
    let right = ((centre >> 1) | (centre << last)) & mask;
    let pick = |live: bool, row: u64| if live { row } else { !row };
    (0..8u8).filter(|case| rule >> case & 1 == 1).fold(0, |next, case| {
        next | (pick(case & 4 != 0, left) & pick(case & 2 != 0, centre) & pick(case & 1 != 0, right))
    }) & mask
}

/// `cells` made `to` cells wide (1 to [`MAX_WIDTH`]): new cells at the end
/// are dead, and a narrower row is cut from the end.
#[inline]
pub fn resize(cells: u64, to: u32) -> u64 {
    cells & mask(to)
}

#[cfg(test)]
mod tests;
