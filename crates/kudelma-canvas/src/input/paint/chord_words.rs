//! The words in the cells of a chord grid.

use super::*;

impl CanvasModel<'_> {
    /// Paints each chord cell's text in view in tile colour, dark on the
    /// filled cell: the chord's root, and under it the sign of its shape in
    /// the badge size, or a major chord's root alone in the middle, and
    /// never a root whose shape does not show (panel-widgets.md, Step grid,
    /// Cells). At Full only: at the Reduced step the hover text and a screen
    /// reader still give it.
    pub(super) fn paint_chord_text(
        &self,
        module: &crate::scene::ModuleView,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        // The mark keeps its width on screen, so the room follows the zoom.
        let px = 1.0 / zoom;
        let room = crate::data_view::chord_text_room(self.style, px);
        let (above, under) = crate::data_view::chord_line_offsets(self.style);
        let badge_px = (self.style.canvas.text.badge * zoom * 2.0).round() / 2.0;
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            if !matches!(widget.kind, WidgetViewKind::Grid(_)) {
                continue;
            }
            let Some((view, place, data)) = self.grid_parts(module.id, index) else {
                continue;
            };
            for (lane, marks) in data.chord_marks.iter().enumerate() {
                if view.lanes.get(lane).map(|lane| lane.form) != Some(crate::LaneForm::Chords) {
                    continue;
                }
                for step in view.in_view(place, data, lane) {
                    let Some((root, shape)) = marks.get(step).and_then(|mark| mark.lines(self.style, px)) else {
                        continue;
                    };
                    let centre = view.cell_rect(place, lane, step).center();
                    let mut line = |text: &str, size: f32, by: f32| {
                        painter.text(&one_line(
                            text,
                            size,
                            room * zoom,
                            Align::Center,
                            to_screen(Point::new(centre.x, centre.y + by)),
                            self.style.surfaces.tile,
                            clip,
                        ));
                    };
                    if shape.is_empty() {
                        line(root, label_px, 0.0);
                    } else {
                        line(root, label_px, -above);
                        line(shape, badge_px, under);
                    }
                }
            }
        }
    }
}
