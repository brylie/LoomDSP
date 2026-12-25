//! The app's side of the time traces: the outputs they need probes on, the
//! wants it tells the telemetry thread, and the traces it takes back
//! (module-faces.md, The time trace).

use super::{Line, LineSource, Source, TimeTraceWant, trace_faces};
use crate::{App, monitor};
use kudelma_core::OutputRef;
use std::collections::{BTreeSet, HashMap};

impl App {
    /// The outputs the time traces on screen read, which need scope probes.
    pub(crate) fn time_trace_outputs(&self) -> BTreeSet<OutputRef> {
        trace_faces(&self.session.controller, &self.visible_owners())
            .iter()
            .flat_map(|face| face.outputs().collect::<Vec<_>>())
            .collect()
    }

    /// What each time trace on screen draws, for the telemetry thread. A
    /// face whose output has no probe yet is left out until it has one.
    pub(crate) fn time_trace_wants(&self) -> HashMap<(u32, usize), TimeTraceWant> {
        let live = &self.session.engine.live;
        trace_faces(&self.session.controller, &self.visible_owners())
            .into_iter()
            .filter_map(|face| {
                let lines = face
                    .lines
                    .iter()
                    .map(|line| {
                        let source = match line.source {
                            Source::Output(output) => LineSource::Probe(live.scope_probe(output)?),
                            Source::Constant(value) => LineSource::Constant(value),
                        };
                        Some(Line {
                            source,
                            look: line.look,
                            output: line.output,
                            offset: line.offset,
                        })
                    })
                    .collect::<Option<Vec<_>>>()?;
                let drawn = self.trace_area_size(face.widget);
                Some((
                    face.widget,
                    TimeTraceWant {
                        lines,
                        range: face.range,
                        marks: face.marks,
                        drawn,
                    },
                ))
            })
            .collect()
    }

    /// Gives each new time trace to its face: to the faces' own store,
    /// which the canvas takes from on the frame budget's tick, or, while
    /// motion is reduced, as a snapshot drawn as it comes.
    pub(crate) fn take_time_traces(&mut self, traces: Vec<((u32, usize), kudelma_canvas::Trace)>) {
        let budgeted = !self.motion_reduced();
        let faces: Vec<(u32, usize)> = traces.iter().map(|&(face, _)| face).collect();
        for ((module, widget), trace) in traces {
            let drawn = crate::surface::drawn_tile(&self.session.hierarchy, module);
            let store = if budgeted {
                &mut self.session.face_traces
            } else {
                &mut self.session.traces
            };
            // A slot's tile draws its part's panel under its own ID.
            for tile in BTreeSet::from([module, drawn]) {
                store.set(tile, widget, trace.clone());
            }
        }
        // Their words carry live values, so a screen reader gets them at
        // most every 250 ms (module-faces.md, The time trace).
        if !faces.is_empty() && self.session.trace_words.open(self.clock.now(), crate::motion::STEP) {
            self.say_traces(&faces);
        }
    }

    /// Sets the descriptions of these faces, time traces or state spaces,
    /// from their traces
    /// now, for the module and the tile it is drawn on.
    pub(crate) fn say_traces(&mut self, faces: &[(u32, usize)]) {
        let graph = self.session.controller.graph();
        let mut texts = Vec::new();
        for &(module, widget) in faces {
            let drawn = crate::surface::drawn_tile(&self.session.hierarchy, module);
            if let Some(node) = graph.node(kudelma_core::ModuleId(module)) {
                for tile in BTreeSet::from([module, drawn]) {
                    texts.push((tile, widget, self.measured_text(tile, widget, node)));
                }
            }
        }
        for (tile, widget, text) in texts {
            self.session.values.set_face_text(tile, widget, text);
        }
    }

    /// The faces' widgets that a time trace is drawn for now.
    pub(crate) fn time_trace_widgets(&self) -> Vec<(u32, usize)> {
        self.time_trace_wants().into_keys().collect()
    }

    /// The size of a display's data area as drawn, in physical pixels: its
    /// trace area, less an age row while it shows one, times the zoom and
    /// the window's scale. `None` before the canvas has a camera for it.
    pub(crate) fn trace_area_size(&self, (module, index): (u32, usize)) -> Option<monitor::DrawnSize> {
        let (tile, zoom) = self.drawn_tile(module)?;
        let bounds = tile.widget_bounds(index)?;
        let aged = kudelma_canvas::Steps::new(zoom, self.full_tile())
            .reduced_motion(self.motion_reduced())
            .shows_age(tile.id);
        let area = kudelma_canvas::trace_draw_area(bounds, &tile.panel.widgets.get(index)?.kind, aged);
        let scale = zoom * self.window_scale;
        Some(monitor::DrawnSize::new(area.width * scale, area.height * scale))
    }
}
