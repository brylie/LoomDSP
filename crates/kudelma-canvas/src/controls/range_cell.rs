//! Where a range draws its parts in its cell, by the side of its name
//! (panel-widgets.md, Range).

use super::{range_handle, range_track};
use crate::scene::{NameSide, WidgetViewKind};
use kudelma_style::Style;
use kudelma_ui_core::{Point, Rect};

/// A range's cell as its parts are drawn: a horizontal range named below, in
/// a row of dials, draws its track level with the dials' centres and its
/// name in the bottom row, level with the dials' names (panel-widgets.md,
/// Range).
pub(crate) fn range_cell(kind: &WidgetViewKind, rect: Rect, style: &Style) -> Rect {
    match kind {
        WidgetViewKind::Range {
            vertical: false,
            name: NameSide::Below,
            ..
        } => {
            // The track's middle is `range_across` under the cell's top
            // row, and a knob's centre `drop` under it.
            let up = style.canvas.controls.range_across - style.canvas.knob.drop;
            Rect::new(Point::new(rect.x, rect.y - up), rect.size())
        }
        _ => rect,
    }
}

/// The rectangle of a range's part `part`, as the keyboard picks it inside
/// the range: its low handle (0), the band's track (1), or its high handle
/// (2), at the `low` and `high` positions (panel-widgets.md, rule 4).
pub(crate) fn range_part(kind: &WidgetViewKind, rect: Rect, part: u8, [low, high]: [f32; 2], style: &Style) -> Rect {
    let WidgetViewKind::Range { vertical, .. } = kind else {
        return rect;
    };
    let (rect, vertical) = (range_cell(kind, rect, style), *vertical);
    match part {
        0 => range_handle(rect, vertical, low, style),
        2 => range_handle(rect, vertical, high, style),
        _ => range_track(rect, vertical, style),
    }
}
