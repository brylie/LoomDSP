//! Takes what the telemetry thread sends: scope traces, level histories,
//! XY traces, spectra, and peaks (telemetry.md). `telemetry.rs` takes one
//! whole update in turn.

use crate::{App, clip, scene, surface};
use kudelma_core::ProbeId;
use std::collections::BTreeSet;

impl App {
    /// Gives each new trace from the telemetry thread to the widgets that show
    /// its probe. `shown` is each widget with its probe, if it has one.
    /// A moving face's picture goes to the faces' own store, which the
    /// canvas takes from on the frame budget's tick, unless motion is
    /// reduced, when it is a snapshot drawn as it comes.
    fn give_traces(
        &mut self,
        traces: Vec<(ProbeId, kudelma_canvas::Trace)>,
        shown: &[((u32, usize), Option<ProbeId>)],
    ) {
        let budgeted = !self.motion_reduced();
        for (probe, trace) in traces {
            for &((module, widget), showing) in shown {
                if showing != Some(probe) {
                    continue;
                }
                let drawn = surface::drawn_tile(&self.session.hierarchy, module);
                let moving = budgeted && self.is_moving_face((drawn, widget));
                let store = if moving {
                    &mut self.session.face_traces
                } else {
                    &mut self.session.traces
                };
                // A slot's tile draws its part's panel under its own ID.
                for tile in BTreeSet::from([module, drawn]) {
                    store.set(tile, widget, trace.clone());
                }
            }
        }
        // A measured face's words follow its spectrum, as a live value.
        let graph = self.session.controller.graph();
        let mut texts = Vec::new();
        for &((module, widget), _) in shown {
            if let Some(node) = graph.node(kudelma_core::ModuleId(module))
                && node
                    .descriptor
                    .panel
                    .widgets
                    .get(widget)
                    .is_some_and(|w| w.face_spec().is_some_and(|face| face.measured_output().is_some()))
            {
                texts.push((module, widget, self.measured_text(module, widget, node)));
            }
        }
        for (module, widget, text) in texts {
            self.session.values.set_face_text(module, widget, text);
        }
    }

    /// Takes new scope traces from the telemetry thread.
    pub(crate) fn take_traces(&mut self, traces: Vec<(ProbeId, kudelma_canvas::Trace)>) {
        if traces.is_empty() {
            return;
        }
        let shown: Vec<_> = scene::scope_outputs(
            &self.session.controller,
            &self.session.hierarchy,
            &self.visible_owners(),
        )
        .iter()
        .map(|scope| (scope.widget, self.session.engine.live.scope_probe(scope.output)))
        .collect();
        self.give_traces(traces, &shown);
    }

    /// Each meter on screen with the probe it reads and its own reset
    /// count. Two meters on one output share the probe and keep their own
    /// counts, so a reset of one clears only its news
    /// (`docs/design/panels.md`, Meter widget, Two meters on one output).
    pub(crate) fn peak_resets(&self) -> std::collections::HashMap<clip::MeterWidget, (ProbeId, u64)> {
        scene::meter_targets(
            &self.session.controller,
            &self.session.hierarchy,
            &self.visible_owners(),
        )
        .into_iter()
        .filter_map(|(meter, target)| {
            let probe = self.session.engine.live.meter_probe(target)?;
            Some((meter, (probe, self.session.clip_holds.resets(meter))))
        })
        .collect()
    }

    /// Takes raw peaks from the telemetry thread into the clip lights and peak
    /// holds of the meters they are for. News from before its own meter's
    /// latest reset is dropped, so a reset is not undone by a message that
    /// was already on its way. So is news from a probe the meter no longer
    /// has, and news for a meter no longer on screen. Another meter's news
    /// still counts, even on the same output.
    pub(crate) fn take_peaks(&mut self, peaks: Vec<(clip::MeterWidget, clip::PeakNews)>) {
        if peaks.is_empty() {
            return;
        }
        let resets = self.peak_resets();
        let mut changed = false;
        for (meter, news) in peaks {
            if resets
                .get(&meter)
                .is_some_and(|&(probe, count)| news.probe == Some(probe) && count == news.after)
            {
                changed |= self.session.clip_holds.take(meter, news);
            }
        }
        if changed {
            self.refresh_values();
        }
    }

    /// Clears a meter's clip light, or also its peak hold, and tells the
    /// telemetry thread to report peaks again from here.
    pub(crate) fn reset_clip(&mut self, meter: (u32, usize), hold_too: bool) {
        if hold_too {
            self.session.clip_holds.reset(meter);
        } else {
            self.session.clip_holds.clear_light(meter);
        }
        self.publish_watch();
        self.refresh_values();
    }

    /// Takes new level histories from the telemetry thread.
    pub(crate) fn take_histories(&mut self, histories: Vec<(ProbeId, kudelma_canvas::Trace)>) {
        if histories.is_empty() {
            return;
        }
        let shown: Vec<_> = scene::history_outputs(&self.session.controller, &self.visible_owners())
            .iter()
            .map(|history| (history.widget, self.session.engine.live.probe(history.output)))
            .collect();
        self.give_traces(histories, &shown);
    }

    /// Takes new XY traces from the telemetry thread.
    pub(crate) fn take_xy(&mut self, mut traces: Vec<(ProbeId, kudelma_canvas::Trace)>) {
        if traces.is_empty() {
            return;
        }
        let outputs = scene::xy_outputs(&self.session.controller, &self.visible_owners());
        let shown: Vec<_> = outputs
            .iter()
            .map(|scope| (scope.widget, self.session.engine.live.xy_probe(scope.source)))
            .collect();
        // A live picture is its module's state, which becomes what the face
        // draws here, where the module's settings are.
        let graph = self.session.controller.graph();
        for (scope, (_, showing)) in outputs.iter().zip(&shown).filter(|(scope, _)| scope.points > 0) {
            let (module, widget) = scope.widget;
            let Some(node) = graph.node(kudelma_core::ModuleId(module)) else {
                continue;
            };
            if let Some(draw) = crate::faces::state_space_at(node.descriptor, widget)
                && let Some((_, trace)) = traces.iter_mut().find(|(probe, _)| Some(*probe) == *showing)
            {
                crate::faces::state_space::place_live(&draw, &node.params, trace);
            }
        }
        // The faces whose own path moved, for their words.
        let paths: Vec<(u32, usize)> = outputs
            .iter()
            .zip(&shown)
            .filter(|(scope, (_, showing))| {
                scope.path.is_some() && traces.iter().any(|(probe, _)| Some(*probe) == *showing)
            })
            .map(|(scope, _)| scope.widget)
            .collect();
        self.give_traces(traces, &shown);
        // They carry where the point is, so a screen reader gets them at
        // most every 250 ms (module-faces.md, The shape form).
        if !paths.is_empty() && self.session.path_words.open(self.clock.now(), crate::motion::STEP) {
            self.say_traces(&paths);
        }
    }

    /// Takes new spectra from the telemetry thread. A scope on the same probe
    /// keeps its trace.
    pub(crate) fn take_spectra(&mut self, spectra: Vec<(ProbeId, kudelma_canvas::Trace)>) {
        if spectra.is_empty() {
            return;
        }
        let shown: Vec<_> = scene::spectrum_outputs(&self.session.controller, &self.visible_owners())
            .iter()
            .map(|spectrum| (spectrum.widget, self.session.engine.live.scope_probe(spectrum.output)))
            .collect();
        self.give_traces(spectra, &shown);
    }
}
