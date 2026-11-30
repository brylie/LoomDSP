//! Building what the renderer draws for one frame, from the canvas's state
//! and the app's view model.

use super::*;
use crate::controls::{ControlGeometry, PanelValues};
use crate::gpu::{BuildKey, CanvasFrame, Geometry};
use crate::trace::TraceGeometry;
use loom_ui::paint::{ListPainter, PaintList, Typesetter};
use std::sync::Arc;

/// The drawing data last built from the scene, the control values, and the
/// scope traces. Each is rebuilt only when what it was built from changes,
/// not every frame (ADR-0010). Whoever hosts the canvas keeps one beside
/// its [`CanvasInput`].
#[derive(Default)]
pub struct FrameCache {
    geometry: RefCell<Option<Arc<Geometry>>>,
    controls: RefCell<Option<Arc<ControlGeometry>>>,
    traces: RefCell<Option<Arc<TraceGeometry>>>,
    lines: LinesCache,
    /// The canvas's text and its layouts. Borrowed only inside each call
    /// that sets text (`loom_ui::paint::ListPainter`).
    text: RefCell<Typesetter>,
}

impl CanvasInput {
    /// What the renderer draws this frame, for a canvas of `size` logical
    /// pixels: the scene's shapes, the controls and traces the zoom shows,
    /// the overlay, and the camera. Give it to
    /// [`CanvasRenderer::prepare`](crate::CanvasRenderer::prepare).
    pub fn frame(&self, model: &CanvasModel<'_>, size: Size, cache: &FrameCache) -> CanvasFrame {
        let camera = self.camera;

        let geometry = {
            let mut cache = cache.geometry.borrow_mut();
            match cache.as_ref() {
                Some(g) if g.key == BuildKey::new(model.scene.generation(), 0, false, model.style_key) => g.clone(),
                _ => {
                    let built = Arc::new(Geometry::build(model.scene, model.styled()));
                    *cache = Some(built.clone());
                    built
                }
            }
        };

        // Controls follow the titles: drawn as shapes once titles show, and
        // not at all when zoomed further out (panels.md, Level of detail).
        let empty = PanelValues::default();
        let values = model.values.unwrap_or(&empty);
        let controls = (detail(camera.zoom) != Detail::Far).then(|| {
            let key = BuildKey::new(model.scene.generation(), values.generation(), false, model.style_key);
            let mut cache = cache.controls.borrow_mut();
            match cache.as_ref() {
                Some(c) if c.key == key => c.clone(),
                _ => {
                    let built = Arc::new(ControlGeometry::build(model.scene, values, model.styled()));
                    *cache = Some(built.clone());
                    built
                }
            }
        });

        // Scope traces: full close up, a flat line at the middle zoom, and
        // not drawn far out (panels.md, Drawing the scope trace).
        let traces = model
            .traces
            .filter(|_| detail(camera.zoom) != Detail::Far)
            .map(|traces| {
                let full = detail(camera.zoom) == Detail::Close;
                let key = BuildKey::new(model.scene.generation(), traces.generation(), full, model.style_key);
                let mut cache = cache.traces.borrow_mut();
                match cache.as_ref() {
                    Some(t) if t.key == key => t.clone(),
                    _ => {
                        let built = Arc::new(TraceGeometry::build(model.scene, traces, full, model.styled()));
                        *cache = Some(built.clone());
                        built
                    }
                }
            });

        // Text too small to draw leaves a bar in its place.
        let bars = match detail(camera.zoom) {
            Detail::Close => geometry.bars(false, false),
            Detail::Middle => geometry.bars(true, false),
            Detail::Far => geometry.bars(true, true),
        };
        // A box's text bar draws over the box, and only at middle zoom.
        let value_bars = geometry.value_bars(detail(camera.zoom) == Detail::Middle);

        CanvasFrame {
            geometry,
            controls,
            traces,
            overlay: model.overlay_in(self, &cache.lines, camera.visible(size)),
            bars,
            value_bars,
            camera,
            // Cables out of focus dim by the style's opacity. It never
            // changes with hover or selection, so moving the pointer only
            // changes the cables it points at, never the whole patch.
            cable_dim: model.style.canvas.cable_dim,
            paint: PaintList::default(),
            background: model.style.surfaces.canvas,
            grid: crate::gpu::GridDots::of(model.style),
        }
    }

    /// The whole frame for a canvas at `bounds` in the host's logical
    /// pixels: [`frame`](Self::frame) with its text and floating boxes
    /// painted in ([`paint_list`](Self::paint_list)), ready for a host's
    /// canvas pass.
    pub fn drawing(&self, model: &CanvasModel<'_>, bounds: Rect, cache: &FrameCache) -> crate::CanvasDrawing {
        let mut frame = self.frame(model, bounds.size(), cache);
        frame.paint = self.paint_list(model, bounds, cache);
        crate::CanvasDrawing { bounds, frame }
    }

    /// Paints the frame's text and floating boxes (see [`CanvasInput::paint`])
    /// with the canvas's own text, for a canvas at `bounds` in the host's
    /// logical pixels. A layout no frame used since the last is dropped.
    pub fn paint_list(&self, model: &CanvasModel<'_>, bounds: Rect, cache: &FrameCache) -> PaintList {
        cache.text.borrow_mut().begin_frame();
        let mut list = PaintList::new(bounds);
        self.paint(model, bounds, &mut ListPainter::new(&cache.text, &mut list));
        list
    }
}

#[cfg(test)]
mod tests;
