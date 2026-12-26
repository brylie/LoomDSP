//! A bar face: the beats of one bar as a row of cells, grouped as the time
//! signature counts them, that fill as the transport plays (module-faces.md,
//! The bar form); or a count of steps in rows of 16 (Counting steps), of
//! which one may be the pulse that goes through (Counting pulses). The
//! cells' places are the still picture; the fills, the white edge, the
//! handles, and the words are live, drawn by the overlay and the paint
//! list, so a playing bar builds no tile again.

use super::{FaceLayout, HandlePlace};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The still picture: one entry for each beat of the bar, true where a
/// group of the bar's pulses starts (clock.md, Signals derived from the
/// transport); or one for each step of a count.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BarPicture {
    /// For each beat, whether it starts a group. The first always does.
    /// In rows, each row groups as the first row does.
    pub starts: Vec<bool>,
    /// Cells in a row before the next row starts, or 0 for one row.
    pub row: usize,
    /// True for a count of steps, whose words are "Step 3" and "of 16"
    /// rather than the bar and the beat.
    pub steps: bool,
    /// For a count of pulses, the cell of the one that goes through; its
    /// words are "Pulse 3". `None` for every other row.
    pub fires: Option<usize>,
}

impl BarPicture {
    /// The most cells in a row of a count: four groups of four.
    pub const ROW: usize = 16;

    /// A count of `n` steps: rows of 16, a group every 4 cells.
    pub fn steps(n: usize) -> Self {
        Self {
            starts: (0..n).map(|i| i % 4 == 0).collect(),
            row: Self::ROW,
            steps: true,
            fires: None,
        }
    }

    /// A count of `n` pulses, of which pulse `fires`, from 0, goes through:
    /// a step past the last means the last.
    pub fn pulses(n: usize, fires: usize) -> Self {
        Self {
            fires: Some(fires.min(n.max(1) - 1)),
            ..Self::steps(n)
        }
    }

    /// True while a count of pulses has counted none yet.
    fn waits(&self, live: &BarLive) -> bool {
        self.fires.is_some() && live.step == 0
    }

    /// How many beats the bar has, or steps the count.
    pub fn beats(&self) -> usize {
        self.starts.len()
    }

    /// The cells in each row, and how many rows.
    fn rows(&self) -> (usize, usize) {
        let n = self.beats();
        if self.row == 0 || n <= self.row {
            return (n, 1);
        }
        (self.row, n.div_ceil(self.row))
    }
}

/// Where the transport is in the bar, which the overlay draws. A copy, so
/// the frame budget keeps it as drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BarLive {
    /// The bar, from 1, as a musician counts.
    pub bar: u32,
    /// The beat now, from 0, at most the last cell.
    pub beat: usize,
    /// How far through the beat, from 0 up to 1.
    pub fill: f32,
    /// True while the transport runs: only then is the fill's edge white,
    /// since white marks what happens now (module-faces.md, rule 4).
    pub running: bool,
    /// True with reduced motion: the beat now is filled whole, its edge
    /// stands still at its right end, and the row moves only from beat to
    /// beat.
    pub whole: bool,
    /// For a count, the exact step, from 1, which the words say: past the
    /// count when modulation raises it, while `beat` stays on the last
    /// cell. 0 for the transport.
    pub step: usize,
}

/// Each cell's place in `layout`'s plot, left to right and then row by
/// row: `faces.bar.cell` high in all at the plot's top, across its width,
/// `faces.bar.gap` apart and `faces.bar.group_gap` between groups; both
/// tight where the usual gaps would leave a cell narrower than the gap.
/// Rows share that height, `faces.bar.gap` apart, and their cells stand in
/// the first row's columns.
pub fn cells(layout: &FaceLayout, picture: &BarPicture, style: &Style) -> Vec<Rect> {
    let bar = &style.faces.bar;
    let (per, rows) = picture.rows();
    let plot = layout.plot;
    let height = bar.cell.min(plot.height);
    let row_height = ((height - (rows - 1) as f32 * bar.gap) / rows as f32).max(0.0);
    let columns = columns(plot, &picture.starts[..per], style);
    (0..picture.beats())
        .map(|i| {
            let (x, width) = columns[i % per];
            let y = plot.y + (i / per) as f32 * (row_height + bar.gap);
            Rect::new(Point::new(x, y), Size::new(width, row_height))
        })
        .collect()
}

/// Each column's left edge and width across `plot`, for one row whose
/// groups start where `starts` says.
fn columns(plot: Rect, starts: &[bool], style: &Style) -> Vec<(f32, f32)> {
    let bar = &style.faces.bar;
    let n = starts.len();
    if n == 0 {
        return Vec::new();
    }
    let groups = starts.iter().skip(1).filter(|&&s| s).count();
    let inner = n - 1 - groups;
    let width_with =
        |gap: f32, group_gap: f32| (plot.width - inner as f32 * gap - groups as f32 * group_gap) / n as f32;
    let (mut gap, mut group_gap) = (bar.gap, bar.group_gap);
    let mut width = width_with(gap, group_gap);
    if width < gap {
        (gap, group_gap) = (bar.tight_gap, bar.tight_group_gap);
        width = width_with(gap, group_gap);
    }
    let width = width.max(0.0);
    let mut x = plot.x;
    starts
        .iter()
        .enumerate()
        .map(|(i, &starts)| {
            if i > 0 {
                x += if starts { group_gap } else { gap };
            }
            let column = (x, width);
            x += width;
            column
        })
        .collect()
}

/// The corner radius of a cell: a small rounding, as a slot's.
fn radius(style: &Style) -> f32 {
    style.canvas.controls.track_radius
}

/// The share of `layout`'s plot at `point`, as a handle's place.
fn place_of(layout: &FaceLayout, point: Point) -> HandlePlace {
    let plot = layout.plot;
    HandlePlace {
        x: (point.x - plot.x) / plot.width.max(f32::EPSILON),
        y: 1.0 - (point.y - plot.y) / plot.height.max(f32::EPSILON),
        shown: true,
        lifted: None,
    }
}

/// Where the row ends: the right edge of its last cell, half way up, the
/// place of the handle for how many cells there are. In more than one row
/// the cells are lower than the handle, which would hide the last one, so
/// it is lifted (module-faces.md, The look of a handle).
pub fn end_place(layout: &FaceLayout, picture: &BarPicture, style: &Style) -> HandlePlace {
    cells(layout, picture, style)
        .last()
        .map(|cell| HandlePlace {
            lifted: (picture.rows().1 > 1).then_some(super::Lift::Swing),
            ..place_of(layout, Point::new(cell.x + cell.width, cell.center_y()))
        })
        .unwrap_or_default()
}

/// Where the handle of the pulse that goes through stands on each cell: at
/// its foot, clear of the row's end. Empty for more than one row, whose
/// cells are lower than a handle.
pub fn cell_places(layout: &FaceLayout, picture: &BarPicture, style: &Style) -> Vec<HandlePlace> {
    if picture.rows().1 > 1 {
        return Vec::new();
    }
    cells(layout, picture, style)
        .iter()
        .map(|cell| {
            let foot = cell.y + cell.height - super::HANDLE_SIZE * 0.5;
            place_of(layout, Point::new(cell.center_x(), foot))
        })
        .collect()
}

/// The edge round a count's cell, lit or not: its colour and width. It
/// passes 3:1 on the slot and on the well (WCAG 2.2, SC 1.4.11).
fn count_edge(style: &Style) -> (Color, f32) {
    (style.surfaces.text_dim, style.chrome.space.hair)
}

/// The still picture: every cell as a beat to come, in the slot colour, and
/// the pulse that goes through in the gate's. A count's cells have an edge,
/// so they can be counted: the slot is close to the well's own colour.
pub(crate) fn build(layout: &FaceLayout, picture: &BarPicture, style: &Style, shapes: &mut Vec<Shape>) {
    let r = radius(style);
    shapes.extend(cells(layout, picture, style).into_iter().enumerate().map(|(i, cell)| {
        if picture.fires == Some(i) {
            return Shape::new(cell, r, style.roles.gate, Color::TRANSPARENT, 0.0);
        }
        let (edge, width) = if picture.steps {
            count_edge(style)
        } else {
            (Color::TRANSPARENT, 0.0)
        };
        Shape::new(cell, r, style.surfaces.slot, edge, width)
    }));
}

/// The live marks: the beats played in this bar filled in the past tone,
/// the beat now filled from the left in the now tone, and the white edge
/// where its fill ends while the transport runs. A count lights only the
/// step now, in a neutral tone, since a step is not a gate. The pulse that
/// goes through keeps its colour, and only the edge passes over it; a count
/// of pulses with none counted yet draws nothing.
pub(crate) fn marks(layout: &FaceLayout, picture: &BarPicture, live: &BarLive, style: &Style) -> Vec<Shape> {
    let bar = &style.faces.bar;
    let r = radius(style);
    let cells = cells(layout, picture, style);
    let Some(last) = cells.len().checked_sub(1) else {
        return Vec::new();
    };
    if picture.waits(live) {
        return Vec::new();
    }
    let beat = live.beat.min(last);
    let through = picture.fires == Some(beat);
    // The neutral tone is under 3:1 on the slot, so its edge is what stands
    // apart (WCAG 2.2, SC 1.4.11).
    let (played, now, outline, outline_width) = if picture.steps {
        let (edge, width) = count_edge(style);
        (0, style.surfaces.control_track, edge, width)
    } else {
        (beat, bar.now, Color::TRANSPARENT, 0.0)
    };
    let mut shapes: Vec<Shape> = cells[..played]
        .iter()
        .map(|&cell| Shape::new(cell, r, bar.past, Color::TRANSPARENT, 0.0))
        .collect();
    let cell = cells[beat];
    let fill = if live.whole { 1.0 } else { live.fill.clamp(0.0, 1.0) };
    let width = cell.width * fill;
    if width > 0.0 && !through {
        let filled = Rect::new(Point::new(cell.x, cell.y), Size::new(width, cell.height));
        shapes.push(Shape::new(filled, r.min(width * 0.5), now, outline, outline_width));
    }
    // With reduced motion the edge stands still at the cell's right end,
    // so the beat now is told by white, not by the small step from the past
    // tone to the now tone (module designer, 2026-12-19).
    if live.running {
        let edge = bar.edge.min(cell.width);
        let x = (cell.x + width - edge * 0.5).clamp(cell.x, cell.x + cell.width - edge);
        // White on the gate's yellow is hard to see, so the edge there has a
        // dark line of its own width before it.
        if through {
            let before = Rect::new(Point::new((x - edge).max(cell.x), cell.y), Size::new(edge, cell.height));
            shapes.push(Shape::new(before, 0.0, style.surfaces.slot, Color::TRANSPARENT, 0.0));
        }
        let line = Rect::new(Point::new(x, cell.y), Size::new(edge, cell.height));
        shapes.push(Shape::new(line, 0.0, style.faces.now, Color::TRANSPARENT, 0.0));
    }
    shapes
}

/// The words under the row: "Bar 12" at the left and "beat 3 of 4" at the
/// right, or for a count "Step 3" and "of 16", or for pulses "Pulse 3",
/// "Pulse 4: through", or "Waiting" and "of 4", each with the point it stands
/// at, on the row's middle line below the cells. Past the set count the right
/// one is empty, since "of 4" is not true there.
pub fn words(layout: &FaceLayout, picture: &BarPicture, live: &BarLive, style: &Style) -> [(String, Point); 2] {
    let plot = layout.plot;
    let below = plot.y + style.faces.bar.cell.min(plot.height);
    let room = (plot.y + plot.height - below).max(0.0);
    let y = below + room * 0.5;
    let beats = picture.beats().max(1);
    let beat = live.beat.min(beats - 1) + 1;
    let of = if live.step > beats {
        String::new()
    } else {
        format!("of {beats}")
    };
    let (left, right) = if let Some(fires) = picture.fires {
        let left = match live.step {
            0 => "Waiting".to_string(),
            step if step == fires + 1 => format!("Pulse {step}: through"),
            step => format!("Pulse {step}"),
        };
        (left, of)
    } else if picture.steps {
        (format!("Step {}", live.step.max(beat)), of)
    } else {
        (format!("Bar {}", live.bar), format!("beat {beat} of {beats}"))
    };
    [
        (left, Point::new(plot.x, y)),
        (right, Point::new(plot.x + plot.width, y)),
    ]
}

#[cfg(test)]
mod tests;
