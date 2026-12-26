//! A readout's box, its track and its strip (panel-widgets.md, Readout).

use super::*;

/// The thin track under a readout's text, which its strip fills.
pub(super) fn readout_track(rect: Rect, style: &Style) -> Rect {
    let under = readout_box(rect, false, style);
    let height = style.canvas.controls.readout_strip;
    Rect::new(
        Point::new(under.x, under.y + under.height - height),
        Size::new(under.width, height),
    )
}

/// What a readout draws besides its text: the well behind its lines, or its
/// strip. Text alone has no box, which would look like a number to drag
/// (panel-widgets.md, Readout).
pub(super) fn readout_shapes(rect: Rect, (strip, lines): (bool, u8), position: f32, style: &Style) -> Vec<Shape> {
    if lines > 0 {
        return vec![crate::face::sunk_well(rect, style)];
    }
    if !strip {
        return Vec::new();
    }
    let (track, slot) = (readout_track(rect, style), style.surfaces.slot);
    let mut shapes = vec![Shape::new(track, track.height / 2.0, slot, slot, 0.0)];
    shapes.extend(readout_strip(rect, position, style));
    shapes
}

/// A readout's strip (panel-widgets.md, Readout, Strip): `place`, 0 to 1,
/// as a bar in the phase colour along the inside of the box's bottom edge,
/// from the left. At 0 it draws nothing, so a cycle with no place to show
/// (its module writes 0) shows no bar.
pub(super) fn readout_strip(rect: Rect, place: f32, style: &Style) -> Option<Shape> {
    let place = if place.is_finite() { place.clamp(0.0, 1.0) } else { 0.0 };
    if place <= 0.0 {
        return None;
    }
    let track = readout_track(rect, style);
    let width = (track.width * place).max(track.height);
    Some(Shape::new(
        Rect::new(track.position(), Size::new(width, track.height)),
        track.height / 2.0,
        style.roles.phase,
        Color::TRANSPARENT,
        0.0,
    ))
}

/// A readout's box: as a number box's, under its caption. A status line
/// takes the row under it (panel-widgets.md, Readout).
pub(crate) fn readout_box(rect: Rect, status: bool, style: &Style) -> Rect {
    if status {
        // The rows between the caption's, if any, and the status line's.
        let caption = if rect.height < 2.5 * GRID { 0.0 } else { GRID };
        let rows = Rect::new(
            Point::new(rect.x, rect.y + caption),
            Size::new(rect.width, rect.height - caption - GRID),
        );
        return control_box(rows, NameSide::Above, style);
    }
    number_box(rect, style)
}
