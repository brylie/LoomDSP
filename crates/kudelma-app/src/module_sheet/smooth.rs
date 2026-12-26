//! The sheet's cells of a curve with smooth points (panel-widgets.md, Curve,
//! Smooth points).

use super::{Cell, MODULE, Pose, STILL, Sheet, open};
use crate::module_view;
use crate::preferences::ReducedMotion;
use kudelma_core::{Curve, CurvePoint, DataKind, ModuleId, SlotData, WidgetKind};
use std::sync::Arc;

/// The sample curve: each point's place and height, and whether it is smooth.
/// It has a peak and a slope that are smooth, and a corner between two
/// straight lines, so both marks and both kinds of line show.
const SAMPLE: [(f32, f32, bool); 6] = [
    (0.0, 0.1, false),
    (0.2, 0.9, true),
    (0.45, 0.55, true),
    (0.6, 0.2, false),
    (0.8, 0.6, false),
    (1.0, 0.3, false),
];

impl Sheet {
    /// For the module's first curve, a cell of [`SAMPLE`], and one with a
    /// smooth point selected, so its round selection mark shows.
    pub(super) fn add_smooth(&mut self, frames: usize) -> Result<(), String> {
        let module = self.module;
        let mut widgets = module.panel.widgets.iter().enumerate();
        let Some((widget, slot)) = widgets.find_map(|(index, widget)| {
            let slot = module.data_index(widget.data_slot()?)?;
            let curve = matches!(widget.kind, WidgetKind::Curve { .. });
            (curve && matches!(module.data[slot].kind, DataKind::Curve(_))).then_some((index, slot))
        }) else {
            return Ok(());
        };
        // A pinned end with the keys on it: its selection mark round a dim
        // square (panel-widgets.md, Pinned ends).
        let pinned = matches!(module.data[slot].kind, DataKind::Curve(spec) if spec.pins.is_some());
        if let Some(plain) = pinned
            .then(|| self.cells.iter().find(|cell| cell.label == "100%"))
            .flatten()
        {
            let cell = Cell::new("Curve pinned end focused", plain.patch).posed(Pose {
                selected: true,
                widget: Some(widget),
                curve: Some(kudelma_canvas::CurvePart::Point(0)),
                ..Pose::default()
            });
            self.cells.push(cell);
        }
        let points = SAMPLE.map(|(x, y, smooth)| CurvePoint {
            smooth,
            ..CurvePoint::new(x, y)
        });
        let curve = SlotData::Curve(Arc::new(Curve::of_points(points.to_vec(), Vec::new())));
        let mut app = open(module_view::hollow(module), ReducedMotion::Off)?;
        app.session
            .controller
            .set_data_all(vec![(ModuleId(MODULE), slot, curve)])
            .map_err(|error| error.to_string())?;
        app.refresh_values();
        app.run_engine(frames.min(STILL));
        self.patches.push(app);
        let patch = self.patches.len() - 1;
        self.cells.push(Cell::new("Curve smooth points", patch));
        self.cells
            .push(Cell::new("Curve smooth point focused", patch).posed(Pose {
                selected: true,
                widget: Some(widget),
                curve: Some(kudelma_canvas::CurvePart::Point(1)),
                ..Pose::default()
            }));
        Ok(())
    }
}
