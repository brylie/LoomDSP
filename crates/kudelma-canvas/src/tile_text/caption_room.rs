//! Where a caption sits: the room it may reach into beside its widget,
//! and its place in that room (panels.md, Captions; designer, 2026-12-21).

use super::{EVEN_SHIFT, GAP, PanelBox, TEXT_GAP, TEXT_GAP_FLOOR, overlaps_line};
use kudelma_ui_core::Rect;

/// How far a caption may reach on each side, and whether a neighbour's
/// caption that fits sets each limit.
#[derive(Clone, Copy)]
pub(super) struct Room {
    /// The left limit, in world units.
    left: f32,
    /// The right limit, in world units.
    right: f32,
    /// True when a caption that fits sets the left limit.
    left_caption: bool,
    /// True when a caption that fits sets the right limit.
    right_caption: bool,
}

/// The room for the caption of widget `owner` on `line`, centred at
/// `centre` with `own` half its width there: past what other widgets
/// draw, into the width a neighbour's text leaves unused, up to
/// `TEXT_GAP` short of that text, of the port labels, and of the tile's
/// `edges`. A caption that fits its span (`fits_span`) keeps its place,
/// however near the text beside it, since the panel's grid sets that gap.
pub(super) fn room(
    panel: &[PanelBox],
    port_boxes: &[Rect],
    (owner, line): (usize, Rect),
    (centre, own): (f32, f32),
    fits_span: bool,
    (left, right): (f32, f32),
) -> Room {
    let mut room = Room {
        left,
        right,
        left_caption: false,
        right_caption: false,
    };
    for o in panel
        .iter()
        .filter(|o| o.owner != owner && overlaps_line(o.bounds, line))
        .filter(|o| !(fits_span && o.text))
    {
        let (b, text) = (o.bounds, o.text);
        // A caption that fits keeps its place, so a longer one grows to
        // `TEXT_GAP` short of it. Two that grow share the gap between them.
        let split = |edge: f32, near: f32| if o.grows { (edge + near) * 0.5 } else { edge };
        let (near_left, near_right) = if text {
            (centre - own, centre + own)
        } else {
            (centre, centre)
        };
        let clear = if text { TEXT_GAP } else { GAP };
        if b.x + b.width <= near_left + 0.01 {
            let limit = split(b.x + b.width + clear, near_left);
            if limit > room.left {
                (room.left, room.left_caption) = (limit, text && !o.grows);
            }
        } else if b.x >= near_right - 0.01 {
            let limit = split(b.x - clear, near_right);
            if limit < room.right {
                (room.right, room.right_caption) = (limit, text && !o.grows);
            }
        } else {
            (room.left, room.right) = (room.left.max(centre - own), room.right.min(centre + own));
        }
    }
    for b in port_boxes.iter().filter(|b| overlaps_line(**b, line)) {
        if b.center_x() < centre {
            if b.x + b.width + TEXT_GAP > room.left {
                (room.left, room.left_caption) = (b.x + b.width + TEXT_GAP, false);
            }
        } else if b.x - TEXT_GAP < room.right {
            (room.right, room.right_caption) = (b.x - TEXT_GAP, false);
        }
    }
    room
}

/// Where a caption `natural` wide sits in `room`, over its `span`, as its
/// centre and the width it is cut to. Centred when it fits. Otherwise moved
/// the least it needs toward the free side, as long as it stays over its
/// widget. Between captions it may instead even its two gaps, moving up to
/// `EVEN_SHIFT` off centre, with no gap under `TEXT_GAP_FLOOR`. Otherwise
/// cut.
pub(super) fn place(natural: f32, span: Rect, centre: f32, room: &Room) -> (f32, f32) {
    let Room {
        left,
        right,
        left_caption,
        right_caption,
    } = *room;
    let half = (centre - left).min(right - centre);
    if natural * 0.5 <= half + 0.01 {
        return (centre, span.width.max(2.0 * half).max(natural));
    }
    let moved = if centre - left < right - centre {
        left + natural * 0.5
    } else {
        right - natural * 0.5
    };
    let ease = TEXT_GAP - TEXT_GAP_FLOOR;
    let (low, high) = (
        left - if left_caption { ease } else { 0.0 },
        right + if right_caption { ease } else { 0.0 },
    );
    let even = centre + ((low + high) * 0.5 - centre).clamp(-EVEN_SHIFT, EVEN_SHIFT);
    if natural <= right - left && (span.x..=span.x + span.width).contains(&moved) {
        (moved, natural)
    } else if (left_caption || right_caption)
        && even - natural * 0.5 >= low - 0.01
        && even + natural * 0.5 <= high + 0.01
    {
        (even, natural)
    } else {
        (centre, span.width.max(2.0 * half))
    }
}
