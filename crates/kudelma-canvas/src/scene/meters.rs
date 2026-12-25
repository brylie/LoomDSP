//! Finding a meter and its clip light under the pointer
//! (module-faces.md, The meter in a port row).

use super::{ModuleView, TARGET, WidgetViewKind};
use kudelma_ui_core::Point;

impl ModuleView {
    /// The meter with a clip light under a world point, by widget index.
    pub fn clip_meter_at(&self, point: Point) -> Option<usize> {
        self.display_at(point).filter(|&i| {
            matches!(
                self.panel.widgets[i].kind,
                WidgetViewKind::Meter { clips: true, .. } | WidgetViewKind::PortMeter { .. }
            )
        })
    }

    /// The meter whose clip light is under a world point, by widget index. The
    /// light takes the top grid row, or in a port row the meter's end, so it
    /// is an easy target.
    pub fn clip_light_at(&self, point: Point) -> Option<usize> {
        self.clip_meter_at(point).filter(|&i| {
            self.widget_bounds(i).is_some_and(|rect| {
                if matches!(self.panel.widgets[i].kind, WidgetViewKind::PortMeter { .. }) {
                    point.x >= rect.x + rect.width - TARGET
                } else {
                    point.y < rect.y + crate::controls::CLIP_ROW
                }
            })
        })
    }
}
