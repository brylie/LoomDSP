//! The meter in the empty half of a port's row: a well with two bars, left
//! over right, and the clip light after it (module-faces.md, The meter in a
//! port row).

use super::meter::clip_light;
use super::{WidgetValue, slot};
use crate::scene::{ModuleView, ROW};
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The meter's width: the well, the gap, and the clip light.
fn width(style: &Style) -> f32 {
    let meter = &style.faces.port_meter;
    meter.well[0] + meter.light_gap + style.canvas.controls.clip_lit
}

/// The well in the meter's bounds, at its left end and in the row's middle.
fn well(rect: Rect, style: &Style) -> Rect {
    let [width, height] = style.faces.port_meter.well;
    Rect::new(
        Point::new(rect.x, rect.center_y() - height * 0.5),
        Size::new(width, height),
    )
}

/// The place of bar `index` when full, 0 for left and 1 for right.
fn bar(well: Rect, index: usize, style: &Style) -> Rect {
    let meter = &style.faces.port_meter;
    let down = meter.inset + (meter.bar + meter.gap) * index as f32;
    Rect::new(
        Point::new(well.x + meter.inset, well.y + down),
        Size::new(well.width - 2.0 * meter.inset, meter.bar),
    )
}

/// The meter with its live `value`. Both bars are always there, and a mono
/// reading moves them alike, so the place stays the same whatever is
/// patched.
pub(super) fn shapes(rect: Rect, value: Option<&WidgetValue>, style: &Style) -> Vec<Shape> {
    let well = well(rect, style);
    let light = Point::new(
        rect.x + rect.width - style.canvas.controls.clip_lit * 0.5,
        rect.center_y(),
    );
    let mut shapes = vec![
        slot(well, style.faces.port_meter.radius, style),
        clip_light(light, value.is_some_and(|value| value.clip), style),
    ];
    let Some(value) = value else {
        return shapes;
    };
    let left = (value.position, value.peak);
    for (index, (rms, peak)) in [left, value.right.unwrap_or(left)].into_iter().enumerate() {
        let full = bar(well, index, style);
        let rms = rms.clamp(0.0, 1.0);
        if rms > 0.0 {
            shapes.push(Shape::new(
                Rect::new(full.position(), Size::new(full.width * rms, full.height)),
                style.faces.port_meter.bar_radius,
                style.slot_meter(),
                Color::TRANSPARENT,
                0.0,
            ));
        }
        // The peak never shows below the RMS bar, and its line stays inside
        // the bar's place at both ends.
        let peak = peak.clamp(rms, 1.0);
        if peak > 0.0 {
            let line = style.canvas.controls.peak_line;
            let x = full.x + (full.width * peak - line * 0.5).clamp(0.0, full.width - line);
            shapes.push(Shape::new(
                Rect::new(Point::new(x, full.y), Size::new(line, full.height)),
                0.0,
                style.surfaces.text,
                Color::TRANSPARENT,
                0.0,
            ));
        }
    }
    shapes
}

impl ModuleView {
    /// The place of the meter in the row of port `port` on side `output`: in
    /// the half of the row that has no port, `faces.port_meter.edge` from
    /// the tile's edge, as high as the row.
    pub(crate) fn port_meter_bounds(&self, output: bool, port: usize) -> Rect {
        let row = self.port_row(output, port);
        let tile = self.bounds();
        let (width, edge) = (width(&DARK), DARK.faces.port_meter.edge);
        let x = if output {
            tile.x + edge
        } else {
            tile.x + tile.width - edge - width
        };
        Rect::new(Point::new(x, row.y), Size::new(width, ROW))
    }
}

#[cfg(test)]
mod tests;
