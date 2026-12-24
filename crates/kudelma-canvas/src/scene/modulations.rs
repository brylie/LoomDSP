//! The scene's modulation lines: their list, whether each is on, and where
//! each ends (modulation.md, Lines).

use super::{HEADER, ModulationView, Scene, WidgetViewKind, next_generation};
use kudelma_ui_core::Point;

impl Scene {
    /// Changes one assignment's line state without rebuilding tiles or cables.
    pub fn set_modulation_enabled(&mut self, id: u32, enabled: bool) {
        if let Some(view) = self.modulations.iter_mut().find(|m| m.id == id)
            && view.enabled != enabled
        {
            view.enabled = enabled;
            self.overlay_generation = next_generation();
        }
    }

    /// All modulation assignments.
    pub fn modulations(&self) -> &[ModulationView] {
        &self.modulations
    }

    /// Where a modulation line ends: on its control, or at the target's
    /// title when the parameter has no control on the panel. A knob's
    /// centre is `style`'s. On a crossing grid it ends at its cell's left
    /// edge, by the modulation bar (panel-widgets.md, Crossing grid).
    pub fn modulation_end(
        &self,
        modulation: &ModulationView,
        values: Option<&crate::PanelValues>,
        style: &kudelma_style::Style,
    ) -> Option<Point> {
        let module = self.module(modulation.to)?;
        let control = modulation.widget.and_then(|w| {
            let rect = module.widget_bounds(w)?;
            Some(match &module.panel.widgets[w].kind {
                WidgetViewKind::Crossings(view) if let Some(cell) = modulation.cell => {
                    let rotation = crate::crossings::rotation(values.and_then(|values| values.get(modulation.to, w)));
                    let at = crate::crossings::cell_rect(rect, view, cell, rotation, style);
                    Point::new(at.x, at.center_y())
                }
                WidgetViewKind::Knob { .. } => crate::controls::knob_centre(rect, style),
                _ => rect.center(),
            })
        });
        Some(control.unwrap_or_else(|| {
            Point::new(
                module.position.x + module.width() * 0.5,
                module.position.y + HEADER * 0.5,
            )
        }))
    }
}
