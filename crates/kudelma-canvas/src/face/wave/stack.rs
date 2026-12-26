//! A table's waves on a waveform face, one behind another: the first in
//! front, at the bottom right, each next one a little left of it and higher,
//! with the part under a nearer wave hidden, and the wave Position sets white
//! and whole over them. A rail at the left holds the handle, level with
//! that wave (module-faces.md, A table's waves).

use super::super::{FaceLayout, HandlePlace, Picture};
use crate::trace::Segment;
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// A table's waves and its words. The wave that plays is the face's one
/// curve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StackPicture {
    /// The waves that do not play, first to last, each as points on the plot, as
    /// [`point`] places them.
    pub waves: Vec<Vec<[f32; 2]>>,
    /// The table's name, at the right of the row under the picture.
    pub name: String,
    /// Which wave plays, at the left of the row under the picture.
    pub words: String,
}

/// The height of the middle of the wave at `place` in the table, from 0 for
/// its first wave to 1 for its last: 1 is the plot's top.
fn middle(place: f32) -> f32 {
    let height = DARK.faces.stack.height;
    height + place.clamp(0.0, 1.0) * (1.0 - 2.0 * height)
}

/// Where the point `x` across a cycle, from 0 to 1, at `level`, from -1 to
/// 1, stands on the plot, for the wave at `place` in the table.
pub fn point(place: f32, x: f32, level: f32) -> [f32; 2] {
    let stack = &DARK.faces.stack;
    let across = (1.0 - place.clamp(0.0, 1.0)) * (1.0 - stack.left - stack.wave);
    [
        stack.left + across + x * stack.wave,
        middle(place) + level * stack.height,
    ]
}

/// Where the handle stands for the wave at `place` in the table: on the
/// rail, level with the wave's middle. It rises with the place, as
/// every handle does for more.
pub fn handle(place: f32) -> HandlePlace {
    HandlePlace {
        x: 0.0,
        y: middle(place),
        shown: true,
        lifted: None,
    }
}

/// The words under the waves, each with the point its text stands at: which
/// wave plays, at the row's left, and the table's name, at its
/// right. Under the waves, no wave crosses a word. Empty when the face has no
/// row of words.
pub(crate) fn words_at(layout: &FaceLayout) -> Option<[Point; 2]> {
    let row = layout.readouts?;
    let y = row.center_y();
    Some([Point::new(row.x, y), Point::new(row.x + row.width, y)])
}

/// The height of `wave` over the place `x`, or `None` where it does not reach.
fn cover(wave: &[[f32; 2]], x: f32) -> Option<f32> {
    let next = wave.partition_point(|at| at[0] < x);
    match (next.checked_sub(1).map(|i| wave[i]), wave.get(next)) {
        (_, Some(&[at, y])) if at == x => Some(y),
        (Some([x0, y0]), Some(&[x1, y1])) => Some(y0 + (y1 - y0) * (x - x0) / (x1 - x0)),
        _ => None,
    }
}

/// The parts of `wave` that no wave of `nearer` hides: a nearer one hides all
/// that lies under it, so the stack has depth. Cut here, on the CPU, when the
/// picture is built (module-faces.md, A table's waves).
fn seen(wave: &[[f32; 2]], nearer: &[&[[f32; 2]]]) -> Vec<Vec<[f32; 2]>> {
    let clear = |[x, y]: [f32; 2]| y - nearer.iter().filter_map(|near| cover(near, x)).fold(-1.0, f32::max);
    let mut runs: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut open = false;
    for pair in wave.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (from, to) = (clear(a), clear(b));
        if from <= 0.0 && to <= 0.0 {
            open = false;
            continue;
        }
        let cut = || {
            let t = from / (from - to);
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        };
        let start = if from > 0.0 { a } else { cut() };
        let end = if to > 0.0 { b } else { cut() };
        match runs.last_mut() {
            Some(run) if open && from > 0.0 => run.push(end),
            _ => runs.push(vec![start, end]),
        }
        open = to > 0.0;
    }
    runs
}

/// The waves that do not play, each without what a nearer one or the wave
/// `playing` hides, and at the Full step the rail that the handle moves on.
pub(super) fn build(
    layout: &FaceLayout,
    picture: &StackPicture,
    playing: &[[f32; 2]],
    full: bool,
    style: &Style,
    pictures: &mut Picture<'_>,
) {
    let stack = &style.faces.stack;
    if full {
        let plot = layout.plot;
        let x = layout.handle_centre(handle(0.0)).x;
        pictures.shapes.push(Shape::new(
            Rect::new(
                Point::new(x - stack.rail * 0.5, plot.y),
                Size::new(stack.rail, plot.height),
            ),
            stack.rail * 0.5,
            style.surfaces.slot,
            Color::TRANSPARENT,
            0.0,
        ));
    }
    let min_px = style.canvas.trace.min_px;
    let last = picture.waves.len().saturating_sub(1).max(1) as f32;
    // A wave further left stands further back, so the one that plays hides
    // only those behind it.
    let start = |wave: &[[f32; 2]]| wave.first().map_or(f32::MIN, |at| at[0]);
    for (index, wave) in picture.waves.iter().enumerate().rev() {
        let mut nearer: Vec<&[[f32; 2]]> = picture.waves[..index].iter().map(Vec::as_slice).collect();
        if start(playing) >= start(wave) {
            nearer.push(playing);
        }
        let place = index as f32 / last;
        let (colour, [near, far]) = (style.stack_wave(place), stack.widths);
        let width = near + (far - near) * place;
        for run in seen(wave, &nearer).iter().flat_map(|run| super::inside_runs(run)) {
            let points: Vec<Point> = run.iter().map(|&[x, y]| layout.at(x, y)).collect();
            pictures.lines.extend(
                points
                    .windows(2)
                    .map(|pair| Segment::with_width(pair[0], pair[1], colour, layout.area, width, min_px)),
            );
        }
    }
}

#[cfg(test)]
mod tests;
