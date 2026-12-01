//! An icon's coverage: its drawing rasterised with `swash::zeno` into one
//! 8-bit mask (docs/design/ui-layer.md, section 8, rule 11).
//!
//! It is plain code with no GPU, so it builds without the `gpu` feature:
//! the atlas uploads what it makes, and a host's test reads it to check
//! its drawings.

use super::VectorIcon;
use swash::zeno::{Cap, Fill, Format, Join, Mask, Placement, Stroke, Transform};

/// The largest icon, in physical pixels on a side, margin included. An
/// icon is a mark beside text, so a larger one is a mistake: the atlas
/// skips it and [`icon_coverage`] gives nothing, rather than allocating
/// its square.
pub const MAX_ICON_SIDE: u32 = 1024;

/// An icon's coverage, row by row, `side` physical pixels square inside
/// `margin` empty pixels on every side: a canvas `side + 2 * margin`
/// across. Its stroke path has round caps and joins and is `stroke`
/// physical pixels wide at every size; its fill path fills by the
/// even-odd rule; both are scaled from the drawing's `grid` to `side`. A
/// host's test reads it to check an icon's drawing; the atlas uses it with
/// no margin.
///
/// Empty when there is nothing sound to draw: a side of 0, a canvas
/// larger than [`MAX_ICON_SIDE`], or a grid or stroke that is not a
/// positive finite number (a stroke of 0 draws the fill alone).
pub fn icon_coverage(icon: VectorIcon, grid: f32, side: u32, stroke: f32, margin: u32) -> Vec<u8> {
    let Some(across) = margin
        .checked_mul(2)
        .and_then(|both| both.checked_add(side))
        .filter(|&across| side > 0 && across <= MAX_ICON_SIDE)
    else {
        return Vec::new();
    };
    if !(grid.is_finite() && grid > 0.0 && stroke.is_finite() && stroke >= 0.0) {
        return Vec::new();
    }
    let scale = side as f32 / grid;
    let transform = Some(Transform::scale(scale, scale).then_translate(margin as f32, margin as f32));
    let mut data = vec![0u8; (across * across) as usize];
    let mut lay = |cover: Vec<u8>, placement: Placement| {
        // Lay the mask into the canvas at its place, keeping the larger
        // coverage where the stroke and the fill meet.
        for row in 0..placement.height as i32 {
            let y = placement.top + row;
            if !(0..across as i32).contains(&y) {
                continue;
            }
            for col in 0..placement.width as i32 {
                let x = placement.left + col;
                if !(0..across as i32).contains(&x) {
                    continue;
                }
                let at = (y as u32 * across + x as u32) as usize;
                let from = (row as u32 * placement.width + col as u32) as usize;
                data[at] = data[at].max(cover[from]);
            }
        }
    };
    if !icon.fill.is_empty() {
        let (cover, placement) = Mask::new(icon.fill)
            .style(Fill::EvenOdd)
            .format(Format::Alpha)
            .transform(transform)
            .size(across, across)
            .render();
        lay(cover, placement);
    }
    if !icon.stroke.is_empty() && stroke > 0.0 {
        // The stroke is drawn in the path's own units and scaled with it,
        // so its width is given in those units: `stroke` physical pixels
        // at every size.
        let mut style = Stroke::new(stroke / scale);
        style.cap(Cap::Round).join(Join::Round);
        let (cover, placement) = Mask::new(icon.stroke)
            .style(style)
            .format(Format::Alpha)
            .transform(transform)
            .size(across, across)
            .render();
        lay(cover, placement);
    }
    data
}

#[cfg(test)]
mod tests;
