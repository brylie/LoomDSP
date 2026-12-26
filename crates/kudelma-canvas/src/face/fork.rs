//! A fork: the two ways an event can go, as a path that leaves an input's
//! row and forks to two outputs' rows, with the way taken lit
//! (module-faces.md, The fork form). The face's area is the space between
//! the input's label and the outputs' labels, over the rows it joins. The
//! dark path is the still picture; the lit branch is live, drawn by the
//! overlay, so a choice builds no tile again.

use super::{Archetype, FaceLayout};
use crate::face::phase_ring::segment;
use crate::scene::{ModuleView, ROW, WidgetViewKind};
use crate::tile_text::{LABEL_SIZE, LABEL_WEIGHT};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Size};

/// Where the fork stands, as a share of the area's width from its left:
/// right of the tile's middle for a tile whose labels are short, so the
/// curve never runs under the label of the row it crosses.
pub const FORK_AT: f32 = 0.65;

/// How many straight pieces draw the curve: enough to read as a curve at
/// the closest zoom.
const PIECES: usize = 16;

/// The still picture: which of the area's rows the path joins, counted
/// from its top.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ForkPicture {
    /// The rows the area spans: its height.
    pub rows: usize,
    /// The row the path leaves and runs straight on in, to the first way.
    pub straight: usize,
    /// The row the curve ends in: the second way's.
    pub turn: usize,
}

/// The middle of `row`, counted from the area's top.
fn row_y(layout: &FaceLayout, picture: &ForkPicture, row: usize) -> f32 {
    let rows = picture.rows.max(1);
    let high = layout.area.height / rows as f32;
    layout.area.y + high * (row as f32 + 0.5)
}

/// The path's three parts as points: the trunk from the area's left to the
/// fork, the straight branch from the fork to the right, and the curve
/// from the fork to the second way's row, as points along it.
pub fn path(layout: &FaceLayout, picture: &ForkPicture) -> [Vec<Point>; 3] {
    let area = layout.area;
    let (left, right) = (area.x, area.x + area.width);
    let fork = left + area.width * FORK_AT;
    let (top, bottom) = (
        row_y(layout, picture, picture.straight),
        row_y(layout, picture, picture.turn),
    );
    // A cubic that leaves the fork level and arrives level, so it meets
    // both rows without a corner.
    let reach = right - fork;
    let ends = [
        Point::new(fork, top),
        Point::new(fork + reach * 0.5, top),
        Point::new(right - reach * 0.5, bottom),
        Point::new(right, bottom),
    ];
    let curve = (0..=PIECES)
        .map(|i| {
            let t = i as f32 / PIECES as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            Point::new(
                a * ends[0].x + b * ends[1].x + c * ends[2].x + d * ends[3].x,
                a * ends[0].y + b * ends[1].y + c * ends[2].y + d * ends[3].y,
            )
        })
        .collect();
    [
        vec![Point::new(left, top), Point::new(fork, top)],
        vec![Point::new(fork, top), Point::new(right, top)],
        curve,
    ]
}

/// The path's width: `faces.fork.line`, at least 1 px of the area.
fn width(layout: &FaceLayout, style: &Style) -> f32 {
    style.faces.fork.line.min(layout.area.height).max(1.0)
}

/// The pieces of one line through `points`, `width` wide.
fn line(points: &[Point], width: f32, colour: kudelma_ui_core::Color) -> impl Iterator<Item = Shape> + '_ {
    points
        .windows(2)
        .map(move |ends| segment(ends[0], ends[1], width, colour))
}

/// The still picture: the whole path, dark, in `faces.fork.idle`. Both
/// branches have the same width (module-faces.md, The fork form).
pub(crate) fn build(layout: &FaceLayout, picture: &ForkPicture, style: &Style, shapes: &mut Vec<Shape>) {
    let width = width(layout, style);
    let idle = style.faces.fork.idle;
    for part in &path(layout, picture) {
        shapes.extend(line(part, width, idle));
    }
}

/// The live marks: each way lit by how lit its lamp is, from the fork to
/// its end, in the light colour. The trunk never lights: lit with the
/// straight branch it would be one line, and the fork would disappear.
/// `live.fills` holds the first way's light, then the second's.
pub(crate) fn marks(layout: &FaceLayout, picture: &ForkPicture, live: &crate::LampsLive, style: &Style) -> Vec<Shape> {
    let width = width(layout, style);
    let [_, straight, curve] = path(layout, picture);
    [straight, curve]
        .iter()
        .zip(live.fills)
        .filter(|(_, fill)| *fill > 0.0)
        .flat_map(|(points, fill)| line(points, width, style.lamp_fill(fill.min(1.0))).collect::<Vec<_>>())
        .collect()
}

impl ModuleView {
    /// The fork's area: from past the input's label to short of the
    /// outputs' labels, a word gap clear of each, over the rows from the
    /// highest of its ports to the lowest (module-faces.md, The fork form,
    /// Where it stands). `None` when the tile has no fork.
    pub(crate) fn fork_bounds(&self) -> Option<Rect> {
        let (from, ways) = self.fork_ports()?;
        let gap = kudelma_style::DARK.chrome.space.gap;
        let label = |output: bool, index: usize| self.label_end(output, index);
        let left = self.input_position(from).x + label(false, from) + gap;
        let right = ways
            .iter()
            .map(|&way| self.output_position(way).x - label(true, way) - gap)
            .fold(f32::INFINITY, f32::min);
        // The rows' heights from their middles, not from `port_row`, which
        // ends each row at the fork.
        let rows = [
            self.port_y(false, from),
            self.port_y(true, ways[0]),
            self.port_y(true, ways[1]),
        ];
        let top = rows.iter().fold(f32::INFINITY, |y, row| y.min(*row)) - ROW * 0.5;
        let bottom = rows.iter().fold(f32::NEG_INFINITY, |y, row| y.max(*row)) + ROW * 0.5;
        Some(Rect::new(
            Point::new(left, top),
            Size::new((right - left).max(0.0), (bottom - top).max(ROW)),
        ))
    }

    /// How far a port's label ends from its jack's centre, its clock mark
    /// included: where the text stops, or where the row cuts it.
    fn label_end(&self, output: bool, index: usize) -> f32 {
        let port = if output {
            self.outputs.get(index)
        } else {
            self.inputs.get(index)
        };
        let text = port.map_or(0.0, |port| {
            kudelma_style::text::text_width_in(&port.label, LABEL_SIZE, LABEL_WEIGHT)
        });
        self.label_start(output, index) + text.min(self.label_width(output, index))
    }

    /// Where port `index`'s row stops on a tile with a fork, so no row,
    /// focus box, hover outline or pointer target reaches the path
    /// (module-faces.md, The fork form, Where it stands). An output's row,
    /// and the row of the input the path leaves, stop at the fork's near
    /// edge. Another input's row is crossed only by the curve, right of the
    /// fork point, so it reaches a word gap past its own label, and at
    /// least the fork's edge, but never the fork point. `None` when the
    /// tile has no fork.
    pub fn fork_edge(&self, output: bool, index: usize) -> Option<f32> {
        let fork = self.fork_bounds()?;
        let (from, _) = self.fork_ports()?;
        if output {
            return Some(fork.x + fork.width);
        }
        if index == from {
            return Some(fork.x);
        }
        let gap = kudelma_style::DARK.chrome.space.gap;
        let own = self.input_position(index).x + self.label_end(false, index) + gap;
        Some(own.max(fork.x).min(fork.x + fork.width * FORK_AT))
    }

    /// The tile's fork, if its face is one: the input it leaves and the two
    /// outputs it reaches.
    pub fn fork_ports(&self) -> Option<(usize, [usize; 2])> {
        self.panel.widgets.iter().find_map(|widget| match &widget.kind {
            WidgetViewKind::Face(face) => match face.archetype {
                Archetype::Fork { from, ways } => Some((usize::from(from), ways.map(usize::from))),
                _ => None,
            },
            _ => None,
        })
    }
}

/// The lit marks of a face lit from the lamps' live store: a lamp column's
/// lamps, or a fork's ways and their lamps. Any other picture has none.
pub(crate) fn lit_marks(
    layout: &FaceLayout,
    picture: &super::FacePicture,
    live: &crate::LampsLive,
    style: &Style,
) -> Vec<Shape> {
    match picture {
        super::FacePicture::Lamps(lamps) => super::lamps::marks(layout, lamps, live, style),
        super::FacePicture::Fork(fork) => marks(layout, fork, live, style),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
