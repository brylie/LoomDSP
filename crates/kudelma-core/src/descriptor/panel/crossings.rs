//! The crossing grid (panel-widgets.md, Crossing grid): rows of inputs,
//! columns of outputs, and in each cell one crossing's level and mute.

use super::{ModuleDescriptor, ParamMapping, Widget, WidgetKind};

/// One crossing of a crossing grid: the parameters of its level and its
/// mute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crossing {
    /// The level, on the decibel mapping.
    pub level: &'static str,
    /// The mute, a parameter of Off and On.
    pub mute: &'static str,
}

/// What a crossing grid shows: its rows, its columns, and a crossing for
/// each place where a row meets a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossingSpec {
    /// The grid's key: what a patch file names when it exposes the whole
    /// grid (sub-patches.md, Exposing a whole crossing grid). Stable, as a
    /// parameter's name is, and unique on its panel.
    pub key: &'static str,
    /// The input of each row, by port name, from the top. Its label is the
    /// row's heading.
    pub rows: &'static [&'static str],
    /// The output of each column, by port name, from the left. Its label is
    /// the column's heading.
    pub columns: &'static [&'static str],
    /// The crossings, row by row: the first row's from left to right, then
    /// the next row's.
    pub cells: &'static [Crossing],
    /// Width in grid units, the row headings' column included.
    pub width: u8,
    /// Height in grid units, the column headings' row included.
    pub height: u8,
    /// The display values that turn the grid, if the module turns its
    /// columns: the grid then draws each column of settings under the
    /// output it feeds now (panel-widgets.md, Crossing grid, Rotation).
    pub turns: Option<Turns>,
}

/// The three display values a turning crossing grid reads, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turns {
    /// How many columns every row has moved right, from 0.
    pub rotation: &'static str,
    /// The rotation a fade leaves; the rotation itself when no fade runs.
    pub fading: &'static str,
    /// How far the fade has gone, from 0 to 1; 1 when no fade runs.
    pub mix: &'static str,
}

impl Turns {
    /// Its display names: the rotation, the one a fade leaves, and the mix.
    pub const fn names(&self) -> [&'static str; 3] {
        [self.rotation, self.fading, self.mix]
    }
}

impl CrossingSpec {
    /// Width and height in grid units.
    pub const fn size(&self) -> (u8, u8) {
        (self.width, self.height)
    }

    /// The crossing where row `row` meets column `column`, both from 0.
    /// `None` when either is past the grid's end.
    pub fn cell(&self, row: usize, column: usize) -> Option<&Crossing> {
        if row >= self.rows.len() || column >= self.columns.len() {
            return None;
        }
        self.cells.get(row * self.columns.len() + column)
    }

    /// Every parameter it binds: each crossing's level, then its mute.
    pub fn params(&self) -> impl Iterator<Item = &'static str> + use<> {
        self.cells.iter().flat_map(|cell| [cell.level, cell.mute])
    }
}

impl Widget {
    /// A crossing grid at (`x`, `y`) (panel-widgets.md, Crossing grid). Its
    /// `bind` is the first crossing's level.
    pub const fn crossings(x: u8, y: u8, spec: &'static CrossingSpec) -> Self {
        let mut widget = Self::knob(x, y, spec.cells[0].level);
        widget.kind = WidgetKind::Crossings { spec };
        widget
    }

    /// The crossing grid's spec, if this widget is one.
    pub const fn crossing_spec(&self) -> Option<&'static CrossingSpec> {
        match self.kind {
            WidgetKind::Crossings { spec } => Some(spec),
            _ => None,
        }
    }
}

impl ModuleDescriptor {
    /// The crossing grid whose key is `key`, if the panel has one.
    pub fn crossing_grid(&self, key: &str) -> Option<&'static CrossingSpec> {
        let mut grids = self.panel.widgets.iter().filter_map(Widget::crossing_spec);
        grids.find(|spec| spec.key == key)
    }

    /// Checks a crossing grid: it has a key no other grid of the panel has,
    /// its rows name inputs and its columns outputs,
    /// it has one crossing for each place they meet, each level is on the
    /// decibel mapping, each mute is Off and On, and no parameter is bound
    /// twice.
    pub(super) fn check_crossings(&self, spec: &CrossingSpec) -> Result<(), &'static str> {
        if spec.key.is_empty() {
            return Err("a crossing grid needs a key");
        }
        let grids = self.panel.widgets.iter().filter_map(Widget::crossing_spec);
        if grids.filter(|other| other.key == spec.key).count() > 1 {
            return Err("two crossing grids on one panel have the same key");
        }
        if spec.rows.is_empty() || spec.columns.is_empty() {
            return Err("a crossing grid needs a row and a column");
        }
        if spec.rows.iter().any(|row| !self.inputs.iter().any(|p| p.name == *row)) {
            return Err("a crossing grid's row names an input this module does not have");
        }
        if spec
            .columns
            .iter()
            .any(|column| !self.outputs.iter().any(|p| p.name == *column))
        {
            return Err("a crossing grid's column names an output this module does not have");
        }
        if spec.cells.len() != spec.rows.len() * spec.columns.len() {
            return Err("a crossing grid needs one crossing for each row and column");
        }
        for cell in spec.cells {
            let Some(level) = self.param_index(cell.level).map(|i| &self.params[i]) else {
                return Err("a crossing's level names no parameter");
            };
            if !matches!(level.options.mapping, ParamMapping::Decibels { .. }) {
                return Err("a crossing's level must be on the decibel mapping");
            }
            let Some(mute) = self.param_index(cell.mute).map(|i| &self.params[i]) else {
                return Err("a crossing's mute names no parameter");
            };
            if !mute.is_off_on() {
                return Err("a crossing's mute must be a parameter of Off and On");
            }
        }
        if let Some(turns) = spec.turns
            && turns.names().iter().any(|name| self.display_index(name).is_none())
        {
            return Err("a crossing grid's turns name a display value this module does not have");
        }
        for (i, name) in spec.params().enumerate() {
            if spec.params().skip(i + 1).any(|other| other == name) {
                return Err("a crossing grid binds a parameter twice");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
