//! The row of frequency marks under a face: only on a frequency axis,
//! never under a picture of time (module-faces.md, Spectrum's face).

use super::*;

/// Only a face with a frequency axis has the row of frequency marks under
/// its plot, and the height that row takes: a measured response curve, as
/// Spectrum's. A time trace measures too, but over time, so it has neither,
/// and its plot keeps its whole height (module-faces.md, Spectrum's face).
#[test]
fn only_a_frequency_axis_has_frequency_marks_under_it() {
    let (mut traces, mut spectra) = (0, 0);
    for d in kudelma_modules::registry().iter() {
        let Some((index, face)) = d.face() else { continue };
        let (w, h) = d.widget_size(&d.panel.widgets[index]);
        let values: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let view = view(d, face, w, h, &values);
        let grid = kudelma_style::DARK.canvas.tile.grid;
        let rect = kudelma_ui_core::Rect::new(
            kudelma_ui_core::Point::new(0.0, 0.0),
            kudelma_ui_core::Size::new(f32::from(w) * grid, f32::from(h) * grid),
        );
        let spectrum = matches!(face.draws, kudelma_core::FaceDraw::Measured { .. });
        assert_eq!(view.frequency_axis(), spectrum, "{}", d.id);
        let plain = kudelma_canvas::FaceView {
            measured: false,
            ..view.clone()
        };
        let height = kudelma_canvas::FaceLayout::new(rect, &view).plot.height;
        let without = kudelma_canvas::FaceLayout::new(rect, &plain).plot.height;
        if spectrum {
            spectra += 1;
            assert!(height < without, "{}: a spectrum keeps a row for its marks", d.id);
        } else if matches!(face.draws, kudelma_core::FaceDraw::TimeTrace(_)) {
            traces += 1;
            assert!(
                (height - without).abs() < f32::EPSILON,
                "{}: a picture of time has no frequency row",
                d.id
            );
        }
    }
    assert!(spectra > 0 && traces >= 5, "{spectra} spectra, {traces} time traces");
}
