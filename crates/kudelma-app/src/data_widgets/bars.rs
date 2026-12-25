//! What a step grid in the bars layout shows (panel-widgets.md, Step grid,
//! The bars layout): its slot holds plain gains, and the canvas draws and
//! edits heights in decibels.

use kudelma_canvas::{GridCell, bar_height};

/// Turns the levels of the one lane in `lanes` from the slot's plain gains
/// into the heights the canvas draws, and gives the gains, which the words
/// read.
pub(super) fn to_heights(lanes: &mut [Vec<GridCell>]) -> Vec<f32> {
    let Some(cells) = lanes.first_mut() else {
        return Vec::new();
    };
    let gains = cells.iter().map(|cell| cell.value).collect();
    for cell in cells {
        cell.value = bar_height(cell.value);
    }
    gains
}
