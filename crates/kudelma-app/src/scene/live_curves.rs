//! The live curves of the response curves on screen (module-faces.md, The
//! live curve): the response at the values each module plays now, set apart
//! from the still picture.

use super::{LiveScope, LiveSource, live_shape};
use crate::faces::{Held, HeldCurves};
use crate::lights::Light;
use kudelma_canvas::PanelValues;
use kudelma_core::{Controller, FaceDraw, FaceSpec, ModuleId, Node};
use kudelma_patch::Hierarchy;
use std::collections::BTreeMap;
use std::time::Instant;

/// The parameters module `id` plays with now, or `None` while nothing moves
/// them. A value the module publishes, which has its cable and its
/// assignments in it, is used while a cable reaches the input of its name,
/// or, for a cutoff, while Key track follows a note;
/// every other one comes from the assignments, on each live frame.
fn params_now(
    controller: &Controller,
    (id, node, index, face): (ModuleId, &Node, usize, &FaceSpec),
    lights: &BTreeMap<Light, f32>,
    source: &mut LiveSource<'_>,
) -> Option<Vec<f32>> {
    let (graph, d) = (controller.graph(), node.descriptor);
    let moved = graph
        .assignments()
        .filter(|(_, a)| a.enabled && a.target == id)
        .map(|(_, a)| a.param);
    let mut params = live_shape::live_params(controller, (id, node), moved, source);
    for (read, name) in face.reads.iter().enumerate() {
        let Some(param) = d.param_index(name).filter(|_| {
            // The published cutoff has the note in it too (filters.md, Key
            // track).
            crate::faces::is_fed(graph, id, d, name)
                || (*name == "cutoff" && crate::key_track::is_tracking(graph, id, node))
        }) else {
            continue;
        };
        // A module that has not run yet publishes 0, which no frequency is.
        let lowest = d.params[param].min;
        let reading = lights.get(&(id.0, index, read)).copied();
        if let Some(value) = reading.filter(|value| value.is_finite() && (lowest <= 0.0 || *value > 0.0)) {
            params.get_or_insert_with(|| node.params.clone())[param] = value;
        }
    }
    params
}

/// Works out the live curves of each response curve in `scope`, from the
/// solid ones `values` holds, the display values in `lights`, and the live
/// positions of `source`. With `reduced` motion there are none: the band
/// shows the range instead.
pub(crate) fn update_live_curves(
    values: &mut PanelValues,
    (controller, hierarchy): (&Controller, &Hierarchy),
    scope: LiveScope<'_>,
    lights: &BTreeMap<Light, f32>,
    source: &mut LiveSource<'_>,
    (held, now, reduced): (&mut HeldCurves, Instant, bool),
) {
    let graph = controller.graph();
    let sample_rate = controller.config().sample_rate;
    held.begin();
    for (id, node) in graph.nodes().filter(|(id, _)| scope.takes(*id, hierarchy)) {
        let d = node.descriptor;
        for (index, w) in d.panel.widgets.iter().enumerate() {
            let Some(face) = w
                .face_spec()
                .filter(|face| matches!(face.draws, FaceDraw::ResponseCurve { .. }))
            else {
                continue;
            };
            let key = (id.0, index);
            let params = (!reduced)
                .then(|| params_now(controller, (id, node, index, face), lights, source))
                .flatten();
            let solid = values.get(id.0, index).and_then(|value| value.face.as_ref());
            // Several outputs share their frequencies, so a mark at each one
            // stands for them all.
            let several = solid.is_some_and(|solid| solid.curves.len() > 1);
            let marks: Vec<f32> = match &params {
                Some(params) if several => {
                    let width = f32::from(w.kind.size().0) * kudelma_style::tile::GRID;
                    crate::faces::live_marks(d, face, (&node.params, params), sample_rate, width)
                        .into_iter()
                        .filter(|mark| held.keeps(key, Held::Mark(mark.param), mark.moved, now))
                        .map(|mark| mark.place)
                        .collect()
                }
                _ => Vec::new(),
            };
            let curves = match (params, solid) {
                (Some(_), Some(_)) if several => Vec::new(),
                (Some(params), Some(solid)) => {
                    let tables = crate::faces::scale_in_force(controller, face);
                    let context = crate::faces::context(controller, &tables);
                    let patched = crate::faces::cabled(graph, id, d);
                    crate::faces::live_curves(d, face, &solid.curves, &params, context, &patched)
                        .into_iter()
                        .filter(|curve| held.keeps(key, Held::Curve(curve.output), curve.moved, now))
                        .map(|curve| curve.points)
                        .collect()
                }
                _ => {
                    held.forget(key);
                    Vec::new()
                }
            };
            let slot = hierarchy.slot_of_part(id).map(|slot| slot.0);
            for tile in slot.into_iter().chain([id.0]) {
                values.set_live_curves(tile, index, &curves);
                values.set_live_marks(tile, index, &marks);
            }
        }
    }
}
