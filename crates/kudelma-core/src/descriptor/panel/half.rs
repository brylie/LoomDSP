//! Half-unit placement: a row of widgets that stands half a grid unit right
//! of its columns, so a row whose widths leave an odd margin can centre, as
//! four 3-unit boxes do on a 15-unit panel (panels.md, Half a unit).

use super::{Panel, Widget};

impl Panel {
    /// The same panel, with the widgets whose top row is one of `rows`
    /// standing half a grid unit right of their column. The registry checks
    /// that each still fits the panel and overlaps nothing.
    pub const fn half_right(mut self, rows: &'static [u8]) -> Self {
        self.half_right = rows;
        self
    }

    /// Where `widget` starts, in half grid units from the panel's left: twice
    /// its column, and one more on a row that stands half a unit right.
    pub fn half_column(&self, widget: &Widget) -> u16 {
        2 * u16::from(widget.x) + u16::from(self.half_right.contains(&widget.y))
    }

    /// Where `widget` of `size` stands, as its column, row, width, and
    /// height, with the column and the width in half grid units, so the
    /// panel's checks place a moved row exactly.
    pub fn half_span(&self, widget: &Widget, size: (u8, u8)) -> (u16, u16, u16, u16) {
        let (width, height) = size;
        (
            self.half_column(widget),
            u16::from(widget.y),
            2 * u16::from(width),
            u16::from(height),
        )
    }
}

#[cfg(test)]
mod tests;
