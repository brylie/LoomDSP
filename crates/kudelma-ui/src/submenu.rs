//! The safe triangle of a submenu (visual-system.md, Submenus, the
//! pointer, rule 3).
//!
//! While the pointer moves from a menu item toward the submenu beside it,
//! it may cross the next item on the way. The runtime does not move the
//! focus there while the pointer stays inside the triangle between where
//! it last was on the item and the submenu's near edge, so the submenu
//! stays and its item stays highlighted.

use kudelma_ui_core::{Point, Rect};

/// True when `point` is inside the triangle from `apex`, the pointer's
/// last place on the item, to the near edge of `submenu`: its left edge
/// when it opened to the right of the apex, its right edge when it opened
/// to the left. A point on the apex's side of nothing, or past the near
/// edge, is outside.
pub(crate) fn in_triangle(apex: Point, point: Point, submenu: Rect) -> bool {
    let right = submenu.x >= apex.x;
    let edge = if right { submenu.x } else { submenu.x + submenu.width };
    let (top, bottom) = (
        Point::new(edge, submenu.y),
        Point::new(edge, submenu.y + submenu.height),
    );
    // The sign of each corner's turn: all three the same, or zero, inside.
    let turn = |a: Point, b: Point, c: Point| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let sides = [
        turn(apex, top, point),
        turn(top, bottom, point),
        turn(bottom, apex, point),
    ];
    let has_negative = sides.iter().any(|side| *side < 0.0);
    let has_positive = sides.iter().any(|side| *side > 0.0);
    !(has_negative && has_positive)
}

#[cfg(test)]
mod tests;
