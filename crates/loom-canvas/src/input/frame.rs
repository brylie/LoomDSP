//! Building what the renderer draws for one frame, from the canvas's state
//! and the app's view model.

use super::*;
use crate::controls::{ControlGeometry, PanelValues};
use crate::data_view::{DataGeometry, Pictures};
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
    /// The step grids' cells, and each grid's last picture.
    data: RefCell<Option<Arc<DataGeometry>>>,
    pictures: Pictures,
    lines: LinesCache,
    /// The units the last frame built: the instances and segments it
    /// rebuilt, not those it kept from an earlier frame, for the frame
    /// budget (`budget.rs`).
    built: std::cell::Cell<u32>,
    /// The canvas's text and its layouts. Borrowed only inside each call
    /// that sets text (`loom_ui::paint::ListPainter`).
    text: RefCell<Typesetter>,
}

impl FrameCache {
    /// The units the last frame built, for the frame budget: the shell's
    /// time for that frame, divided by them, is what a unit costs
    /// ([`CanvasInput::frame_measured`]).
    pub fn built(&self) -> u32 {
        self.built.get()
    }
}

impl CanvasInput {
    /// What the renderer draws this frame, for a canvas of `size` logical
    /// pixels: the scene's shapes, the controls and traces the zoom shows,
    /// the overlay, and the camera. Give it to
    /// [`CanvasRenderer::prepare`](crate::CanvasRenderer::prepare).
    pub fn frame(&self, model: &CanvasModel<'_>, size: Size, cache: &FrameCache) -> CanvasFrame {
        let camera = self.camera;
        let mut built = 0_usize;

        let geometry = {
            let mut cache = cache.geometry.borrow_mut();
            let key = BuildKey::new(model.scene.generation(), 0, Steps::default(), model.style_key);
            match cache.as_ref() {
                Some(g) if g.key == key => g.clone(),
                _ => {
                    let geometry = Arc::new(Geometry::build(model.scene, model.styled()));
                    built += geometry.cables.len() + geometry.shapes.len();
                    *cache = Some(geometry.clone());
                    geometry
                }
            }
        };

        // Each tile draws at the zoom's step, but the focused one, which is
        // at Full (visual-system.md, Level of detail).
        let steps = model.steps(self);
        let empty = PanelValues::default();
        let values = model.values.unwrap_or(&empty);
        // With every tile at the header-and-jacks step, none draws a
        // control or a trace.
        let any = steps.zoom != Detail::HeaderAndJacks || steps.full.is_some();
        let controls = any.then(|| {
            let key = BuildKey::new(
                model.scene.controls_generation(),
                values.generation(),
                steps.for_controls(model.scene.has_faces()),
                model.style_key,
            );
            let mut cache = cache.controls.borrow_mut();
            match cache.as_ref() {
                Some(c) if c.key == key => c.clone(),
                _ => {
                    let mut controls = ControlGeometry::build(model.scene, values, steps, model.styled());
                    // Kept under the key it was looked up by, which folds
                    // the steps as the controls draw them.
                    controls.key = key;
                    let controls = Arc::new(controls);
                    built += controls.arcs.len() + controls.shapes.len() + controls.lines.len() + controls.over.len();
                    *cache = Some(controls.clone());
                    controls
                }
            }
        });

        // Scope traces: full at Full, a flat line at Reduced, and not drawn
        // at the header-and-jacks step (panels.md, Drawing the scope trace).
        // A moving face draws the picture the frame budget let it draw, so
        // the key follows the budget's pictures too (`budget.rs`).
        let traces = model.traces.filter(|_| any).map(|traces| {
            let generation = crate::trace::traces_generation(traces, &self.faces);
            let key = BuildKey::new(model.scene.generation(), generation, steps, model.style_key);
            let mut cache = cache.traces.borrow_mut();
            match cache.as_ref() {
                Some(t) if t.key == key => t.clone(),
                _ => {
                    let mut geometry =
                        TraceGeometry::build(model.scene, traces, &self.faces, model.newest, steps, model.styled());
                    geometry.key = key;
                    let geometry = Arc::new(geometry);
                    built += geometry.segments.len() + geometry.fills.len();
                    *cache = Some(geometry.clone());
                    geometry
                }
            }
        });

        // Step grids: built from their data, apart from the controls, so a
        // knob turn rebuilds no grid and a new pattern rebuilds no control.
        let data = model.data.filter(|_| any).map(|views| {
            let steps = steps.for_grids();
            let key = BuildKey::new(model.scene.generation(), views.generation(), steps, model.style_key);
            let mut kept = cache.data.borrow_mut();
            match kept.as_ref() {
                Some(d) if d.key == key => d.clone(),
                _ => {
                    let mut geometry = DataGeometry::build(model.scene, views, steps, model.styled(), &cache.pictures);
                    geometry.key = key;
                    let geometry = Arc::new(geometry);
                    built += geometry.built;
                    *kept = Some(geometry.clone());
                    geometry
                }
            }
        });

        // A title too small to draw leaves a bar in its place, but on the
        // focused tile, which draws at Full.
        let titles = camera.zoom < DARK.detail_zooms().title;
        let bars = geometry.bars(steps.zoom, titles, steps.full);
        let overlay = model.overlay_in(self, &cache.lines, camera.visible(size));
        // The overlay is built every frame.
        built += overlay.cables.len() + overlay.shapes.len();
        cache.built.set(u32::try_from(built).unwrap_or(u32::MAX));

        CanvasFrame {
            geometry,
            controls,
            traces,
            data,
            overlay,
            bars,
            camera,
            // Cables out of focus dim by the style's opacity. It never
            // changes with hover or selection, so moving the pointer only
            // changes the cables it points at, never the whole patch.
            cable_dim: model.style.canvas.cable_dim,
            paint: PaintList::default(),
            // A panel lies on its own card's colour, with no grid.
            background: if model.is_panel() {
                model.style.surfaces.tile
            } else {
                model.style.surfaces.canvas
            },
            grid: if model.is_panel() {
                crate::gpu::GridDots::none()
            } else {
                crate::gpu::GridDots::of(model.style)
            },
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
