//! The app's side of the faces: what each face reads from the engine and the
//! session, and what changes when it moves (module-faces.md).

use super::*;

/// The value of `face` of module `id` from its settings, its cables, and the
/// scale in force, with no live reading.
fn settled(
    controller: &kudelma_core::Controller,
    (id, node, face): (ModuleId, &Node, &FaceSpec),
    tempo: kudelma_core::Tempo,
) -> FaceValue {
    let d = node.descriptor;
    let tables = scale_in_force(controller, face);
    let patched = cabled(controller.graph(), id, d);
    value(d, face, node, context(controller, &tables), tempo, &patched)
}

/// A note picture's whole line. It is spoken when asked for, so it says what
/// plays at that moment.
fn notes_line(
    controller: &kudelma_core::Controller,
    (id, node): (ModuleId, &Node),
    face: &FaceSpec,
    tempo: kudelma_core::Tempo,
) -> String {
    let playing = notes::Playing::now(controller, id, face, false);
    let around = notes::Around::now(controller, tempo).with(playing);
    let mut line = notes::value(node.descriptor, face, node, &around, None).parts;
    let live = notes::live_params(controller, id, node);
    line.extend(live.and_then(|live| notes::live_words(face, node, &live)));
    line.join(" ")
}

/// What a slice or a stems face adds of its module's state now, from the
/// read-out the module publishes (telemetry.md, Module read-outs).
fn read_out_words(controller: &kudelma_core::Controller, (id, node): (ModuleId, &Node), face: &FaceSpec) -> String {
    if matches!(face.draws, FaceDraw::Slice(_)) {
        return slice::live_words(&slice::state_now(controller, id));
    }
    let rate = controller.config().sample_rate;
    stems::live_words(face, node, &stems::state_now(controller, id), rate)
}

impl crate::App {
    /// What the number lines read now: each probed output's last sample,
    /// from the meter levels, and each Divide's counts since its reset.
    pub(crate) fn face_readings(&self) -> FaceReadings {
        let live = &self.session.engine.live;
        let lasts = self
            .session
            .meter_levels
            .iter()
            .filter_map(|(&probe, level)| Some((live.output_of(probe)?, level.last)))
            .collect();
        let counts = self
            .session
            .controller
            .graph()
            .nodes()
            .filter_map(|(id, _)| Some((id.0, self.divide_counts(id)?)))
            .collect();
        let bar = live
            .other_probe(kudelma_core::ProbeTarget::BarPhase)
            .and_then(|probe| self.session.meter_levels.get(&probe))
            .map(|level| level.last);
        let reads = self
            .session
            .lights
            .iter()
            .filter(|((id, widget, _), _)| self.reads_displays(*id, *widget))
            .map(|(&light, &value)| (light, value))
            .collect();
        FaceReadings {
            lasts,
            counts,
            bar,
            reads,
            held_rings: Default::default(),
            held_notes: Default::default(),
            fired_runners: Default::default(),
            tempo: None,
            ramped_from: None,
            held_axes: self.session.gestures.held_axes().clone(),
            captures: self.session.wave_captures.clone(),
            newest: self.newest_pattern(),
            slices: Default::default(),
            stems: Default::default(),
            reduced: self.motion_reduced(),
            voices: self.session.voice_cells.clone(),
            parts: self.session.part_cells.clone(),
        }
    }

    /// Reads the voices of each face of voice cells that the light thread
    /// woke, and starts or takes off its rings (module-faces.md, The voice
    /// cells).
    pub(crate) fn take_voices(&mut self, woken: &[(u32, crate::lights::readouts::Wake)]) {
        use crate::lights::readouts::Wake;
        if woken.is_empty() {
            return;
        }
        let now = self.clock.now();
        let hold = if self.motion_reduced() {
            crate::motion::STEP
        } else {
            crate::lights::FADE
        };
        let controller = &self.session.controller;
        let shown = &mut self.session.voice_cells;
        shown.retain(|id, _| controller.graph().node(ModuleId(*id)).is_some());
        for &(module, wake) in woken {
            let id = ModuleId(module);
            let face = controller.graph().node(id).and_then(|node| {
                let mut faces = node.descriptor.panel.widgets.iter().filter_map(|w| w.face_spec());
                faces.find(|face| matches!(face.draws, FaceDraw::Voices(_)))
            });
            let Some(face) = face else {
                continue;
            };
            let cells = voice_cells::read_now(controller, id, face);
            match shown.get_mut(&module).filter(|_| wake != Wake::New) {
                Some(shown) => shown.step(cells, now, hold, wake == Wake::Settled),
                None => {
                    shown.insert(module, voice_cells::Shown::first(cells));
                }
            }
        }
    }

    /// Holds the axis of each contour, slice, and split face and note picture of tile
    /// `module`, and the mark of a response curve's handle on `param`, the one
    /// dragged, where they are now for the rest of the drag, so a handle stays
    /// under the pointer (module-faces.md, The contour form, The note picture,
    /// A handle on a distance). The first edit of the drag holds them, before
    /// it moves anything.
    pub(crate) fn hold_face_axes(&mut self, module: ModuleId, param: usize) {
        let Some(node) = self.session.controller.graph().node(module) else {
            return;
        };
        for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
            let seconds = match w.face_spec().map(|face| face.draws) {
                Some(FaceDraw::Contour(draw)) => (draw.contour)(&node.params).seconds(),
                Some(FaceDraw::Split(draw)) => split::axis_end(node, draw),
                Some(FaceDraw::Slice(draw)) => {
                    let state = slice::state_now(&self.session.controller, module);
                    let tempo = crate::scene::tempo_now(&self.session.controller);
                    slice::axis(&draw, &state, &node.params, tempo)
                }
                Some(FaceDraw::Notes(draw)) => {
                    let controller = &self.session.controller;
                    let around = notes::Around::now(controller, crate::scene::tempo_now(controller));
                    notes::seconds(&draw, node, &around)
                }
                Some(FaceDraw::ResponseCurve { stand: Some(_), .. }) => {
                    let face = w.face_spec();
                    let mark = face.and_then(|face| stand::mark(&self.session.controller, face, node, param));
                    let Some(mark) = mark else { continue };
                    mark as f32
                }
                _ => continue,
            };
            self.session.gestures.hold_axis((module.0, widget), seconds);
        }
    }

    /// Holds the axis of the voice fan of `module` where it is now, for the
    /// rest of a drag of its handle (module-faces.md, The voice fan). Its knob
    /// does not hold it.
    pub(crate) fn hold_fan_axis(&mut self, module: ModuleId) {
        let Some(node) = self.session.controller.graph().node(module) else {
            return;
        };
        let voices = fan::count(&self.session.controller, module);
        for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
            if let Some(FaceDraw::Fan(draw)) = w.face_spec().map(|face| face.draws)
                && let Some(side) = fan::side(&draw, node, voices)
            {
                self.session.gestures.hold_axis((module.0, widget), side);
            }
        }
    }

    /// What each note picture shows of its module while motion is reduced. The
    /// light thread moves a picture's one read at most every 250 ms, so the
    /// module is read again only when that read moved (module-faces.md, The
    /// note picture, Reduced motion).
    pub(crate) fn step_notes(&mut self) -> std::collections::BTreeMap<(u32, usize), notes::Playing> {
        let session = &mut self.session;
        let controller = &session.controller;
        let mut held = std::collections::BTreeMap::new();
        for (id, node) in controller.graph().nodes() {
            for (widget, w) in node.descriptor.panel.widgets.iter().enumerate() {
                let Some(face) = w.face_spec().filter(|face| notes::readout_len(face) > 0) else {
                    continue;
                };
                let read = session.lights.get(&(id.0, widget, 0)).copied();
                let kept = session.note_steps.remove(&(id.0, widget)).filter(|kept| kept.0 == read);
                let kept = kept.unwrap_or_else(|| (read, notes::Playing::now(controller, id, face, false)));
                held.insert((id.0, widget), kept);
            }
        }
        // Only the pictures of modules still in the patch are kept.
        session.note_steps = held;
        session
            .note_steps
            .iter()
            .map(|(&face, (_, playing))| (face, playing.clone()))
            .collect()
    }

    /// Holds each handle on the faces of `tile` as it stands now, on its point
    /// or off it, for the rest of the drag (module-faces.md, The look of a
    /// handle). The first edit of the drag holds it, before it moves anything.
    pub(crate) fn hold_handle_sides(&mut self, tile: u32) {
        let Some(module) = self.session.scene.module(tile) else {
            return;
        };
        for (widget, view) in module.panel.widgets.iter().enumerate() {
            let shown = self.session.values.get(tile, widget).and_then(|v| v.face.as_ref());
            let (Some(face), Some(value), Some(bounds)) = (view.face(), shown, module.widget_bounds(widget)) else {
                continue;
            };
            if !value.handles.is_empty() {
                let layout = kudelma_canvas::FaceLayout::new(bounds, face);
                let sides = value.handles.iter().map(|place| layout.handle_side(*place)).collect();
                self.session.values.hold_sides(tile, widget, sides);
            }
        }
    }

    /// The phase rings on screen: each one's module, widget, face, and form.
    fn visible_rings(&self) -> Vec<(ModuleId, usize, &'static FaceSpec, kudelma_core::RingForm)> {
        let graph = self.session.controller.graph();
        self.visible_owners()
            .into_iter()
            .filter_map(|id| Some((ModuleId(id), graph.node(ModuleId(id))?.descriptor)))
            .flat_map(|(id, d)| {
                d.panel.widgets.iter().enumerate().filter_map(move |(widget, w)| {
                    let face = w.face_spec()?;
                    match face.draws {
                        FaceDraw::PhaseRing { form } => Some((id, widget, face, form)),
                        _ => None,
                    }
                })
            })
            .collect()
    }

    /// Notes the starts of the phases of each ring of runners on screen at
    /// `now`, from the lamps in `reads`, and gives them
    /// ([`phase_ring::RunnerFires`]).
    pub(crate) fn note_runner_fires(
        &mut self,
        reads: &std::collections::BTreeMap<crate::lights::Light, f32>,
        reduced: bool,
        now: std::time::Instant,
    ) -> std::collections::BTreeMap<(u32, usize), phase_ring::Fired> {
        let rings = self.visible_rings();
        let runners = rings
            .iter()
            .filter(|(.., form)| matches!(form, kudelma_core::RingForm::Runners { .. }));
        let fires = &mut self.session.runner_fires;
        let mut noted = std::collections::BTreeMap::new();
        for (id, widget, face, form) in runners {
            let key = (id.0, *widget);
            let lamps = phase_ring::lamps(form, face, key, reads);
            noted.insert(key, fires.note(key, lamps, reduced, now));
        }
        fires.retain(&noted);
        noted
    }

    /// Steps the phase rings on screen while motion is reduced, at `now`,
    /// with `boundary` true at a 250 ms boundary, and gives what each
    /// shows (module-faces.md, Reduced motion).
    pub(crate) fn step_rings(
        &mut self,
        readings: &FaceReadings,
        boundary: bool,
        now: std::time::Instant,
    ) -> std::collections::BTreeMap<(u32, usize), phase_ring::RingInputs> {
        let live = &self.session.engine.live;
        let beat = live
            .other_probe(kudelma_core::ProbeTarget::BeatPhase)
            .and_then(|probe| self.session.meter_levels.get(&probe))
            .map(|level| level.last);
        let controller = &self.session.controller;
        let rings = self.visible_rings();
        let tempo = crate::scene::played_tempo(controller);
        let signature = crate::scene::played_signature(controller);
        self.session
            .ring_steps
            .set_beat_length(phase_ring::beat_duration(tempo, signature));
        let beat = self.session.ring_steps.beat(beat, now);
        let mut held = std::collections::BTreeMap::new();
        for (id, widget, _, form) in &rings {
            let inputs = phase_ring::inputs_now(controller, *id, *widget, form, readings);
            let driven = phase_ring::is_driven(controller, *id, form);
            let shown = self
                .session
                .ring_steps
                .step((id.0, *widget), inputs, driven, beat, boundary, now);
            held.insert((id.0, *widget), shown);
        }
        self.session.ring_steps.retain(&held.keys().copied().collect());
        held
    }

    /// True when a phase ring on screen is one the transport drives, so a
    /// probe on the beat phase steps it while motion is reduced.
    pub(crate) fn a_driven_ring_is_shown(&self) -> bool {
        let controller = &self.session.controller;
        self.visible_owners().into_iter().any(|id| {
            controller.graph().node(ModuleId(id)).is_some_and(|node| {
                node.descriptor
                    .panel
                    .widgets
                    .iter()
                    .any(|w| match w.face_spec().map(|f| f.draws) {
                        Some(FaceDraw::PhaseRing { form }) => phase_ring::is_driven(controller, ModuleId(id), &form),
                        _ => false,
                    })
            })
        })
    }

    /// True for a phase ring, a body, a contour, a bar, a transfer face, a
    /// waveform, or a taps face with a running edge or a sweep at `widget` of
    /// module `id`: the faces whose moving parts come from display values.
    fn reads_displays(&self, id: u32, widget: usize) -> bool {
        self.session
            .controller
            .graph()
            .node(ModuleId(id))
            .and_then(|node| node.descriptor.panel.widgets.get(widget))
            .and_then(|w| w.face_spec())
            .is_some_and(|face| match face.draws {
                FaceDraw::PhaseRing { .. }
                | FaceDraw::Body { .. }
                | FaceDraw::Rows(_)
                | FaceDraw::Contour(_)
                | FaceDraw::Bar(_)
                | FaceDraw::Lamps(_)
                | FaceDraw::Fork(_)
                | FaceDraw::Transfer(_)
                | FaceDraw::Slice(_)
                | FaceDraw::Stems(_)
                | FaceDraw::Waveform(_) => true,
                FaceDraw::Taps { edge, sweep, .. } => edge.is_some() || sweep.is_some(),
                FaceDraw::NumberLine { .. }
                | FaceDraw::ResponseCurve { .. }
                | FaceDraw::Measured { .. }
                | FaceDraw::Chain { .. }
                | FaceDraw::Split(_)
                | FaceDraw::Slopes(_)
                | FaceDraw::Sweep(_)
                | FaceDraw::ChordKeys { .. }
                | FaceDraw::TimeTrace(_)
                | FaceDraw::Notes(_)
                | FaceDraw::Voices(_)
                | FaceDraw::Parts(_)
                | FaceDraw::Fan(_)
                | FaceDraw::StateSpace(_)
                | FaceDraw::Splits(_) => false,
            })
    }

    /// A moving face's newest picture: from the faces' own store, or, while
    /// motion is reduced, the snapshot in the traces.
    pub(crate) fn face_trace(&self, module: u32, widget: usize) -> Option<&kudelma_canvas::Trace> {
        self.session
            .face_traces
            .get(module, widget)
            .or_else(|| self.session.traces.get(module, widget))
    }

    /// True for a face that draws a moving picture from a probe: Spectrum's
    /// (module-faces.md, Spectrum's face).
    pub(crate) fn is_moving_face(&self, (module, widget): (u32, usize)) -> bool {
        self.session
            .scene
            .module(module)
            .and_then(|m| m.panel.widgets.get(widget))
            .and_then(|w| w.face())
            .is_some_and(|face| face.draws_a_trace())
    }

    /// The words of a face drawn from a trace, as it stands now: a time
    /// trace's lines' readings, a state space's point, or a spectrum's peak.
    pub(crate) fn measured_words(&self, module: u32, widget: usize, node: &Node) -> Vec<String> {
        let d = node.descriptor;
        if let Some(draw) = d.panel.widgets.get(widget).and_then(|w| w.face_spec()?.time_trace()) {
            let mut words = time_trace::lines_words(d, draw.lines);
            words.extend(self.trace_live_words(module, widget, node));
            return words;
        }
        if state_space_at(d, widget).is_some() {
            // Its handles' settings, then where the point is.
            let face = d.panel.widgets[widget].face_spec();
            let settings = face.map_or_else(Vec::new, |face| settings(d, face, node));
            let mut words = Vec::new();
            if !settings.is_empty() {
                words.push(format!("{}.", settings.join(", ")));
            }
            words.extend(self.trace_live_words(module, widget, node));
            return words;
        }
        let peak = self.face_trace(module, widget).and_then(|trace| trace.peak);
        spectrum_words(
            peak,
            is_on(node, param!(display::SPECTRUM, "tilt")),
            is_on(node, param!(display::SPECTRUM, "peak_hold")),
        )
    }

    /// A time trace's or a state space's live words, from its trace now:
    /// each line's value or peak and each lane's state, or where the point is
    /// (module-faces.md, The time trace, The shape form).
    pub(crate) fn trace_live_words(&self, module: u32, widget: usize, node: &Node) -> Vec<String> {
        let d = node.descriptor;
        if let Some(draw) = state_space_at(d, widget) {
            return state_space::live_words(d, &draw, &node.params, self.face_trace(module, widget));
        }
        let Some(draw) = d.panel.widgets.get(widget).and_then(|w| w.face_spec()?.time_trace()) else {
            return Vec::new();
        };
        let now = self
            .face_trace(module, widget)
            .map(|trace| trace.now.as_slice())
            .unwrap_or_default();
        let adds = time_trace::added_by_cable(d, draw.lines, node, |port| {
            let to = kudelma_core::InputRef {
                module: kudelma_core::ModuleId(module),
                port,
            };
            self.session.controller.graph().source_of(to).is_some()
        });
        time_trace::live_words(d, draw.lines, now, &adds)
    }

    /// A measured face's description: its words from the spectrum now,
    /// then, while motion is reduced, its snapshot's age and why, and the
    /// closing sentence (module-faces.md, Reduced motion, The age label says
    /// why). It changes only when the snapshot does, so at most once a
    /// second while motion is reduced.
    pub(crate) fn measured_text(&self, module: u32, widget: usize, node: &Node) -> String {
        let mut words = self.measured_words(module, widget, node);
        // A state space's point steps, so it is no snapshot with an age.
        if self.motion_reduced() && state_space_at(node.descriptor, widget).is_none() {
            words.push(format!("{}.", kudelma_canvas::Trace::SNAPSHOT_AGE));
            words.push(kudelma_canvas::Trace::REDUCED_MOTION.to_string());
        }
        words.push(PRESS_S.to_string());
        words.join(" ")
    }

    /// Sets every measured face's description on the scene's tiles from its
    /// spectrum now, so a change of the motion setting reaches it with no
    /// new spectrum. A slot's tile shows its part's face.
    pub(crate) fn refresh_measured_texts(&mut self) {
        let graph = self.session.controller.graph();
        let mut texts = Vec::new();
        for module in self.session.scene.modules() {
            for (widget, view) in module.panel.widgets.iter().enumerate() {
                if !view.face().is_some_and(|face| face.measured) {
                    continue;
                }
                let id = self
                    .session
                    .hierarchy
                    .slot(ModuleId(module.id))
                    .and_then(|slot| slot.part)
                    .map_or(ModuleId(module.id), ModuleId);
                if let Some(node) = graph.node(id) {
                    texts.push((module.id, widget, self.measured_text(module.id, widget, node)));
                }
            }
        }
        for (module, widget, text) in texts {
            self.session.values.set_face_text(module, widget, text);
        }
    }

    /// The face's whole line, with every live value as it is now: what S
    /// reads, and what the face's description holds before its closing
    /// sentence (module-faces.md, Reading a face's whole state).
    pub(crate) fn face_line(&self, module: u32, widget: usize) -> Option<String> {
        let controller = &self.session.controller;
        let graph = controller.graph();
        // A slot's tile draws its part's face under the slot's id.
        let id = self
            .session
            .hierarchy
            .slot(ModuleId(module))
            .and_then(|slot| slot.part)
            .map_or(ModuleId(module), ModuleId);
        let node = graph.node(id)?;
        let d = node.descriptor;
        let face = d.panel.widgets.get(widget)?.face_spec()?;
        let tempo = crate::scene::tempo_now(controller);
        let value = settled(controller, (id, node, face), tempo);
        let mut line = value.parts;
        match face.draws {
            FaceDraw::Notes(_) => return Some(notes_line(controller, (id, node), face, tempo)),
            FaceDraw::NumberLine { form } => {
                let readings = self.face_readings();
                let now = number_line::inputs_now(controller, id, &form, &readings);
                match form {
                    kudelma_core::LineForm::Pitch(draw) => {
                        let live = notes::live_params(controller, id, node);
                        let params = live.as_deref().unwrap_or(&node.params);
                        let scale = pitch_line::scale_now(controller);
                        line.extend(pitch_line::shown(&draw, node, params, &scale, &now, None).1.words);
                    }
                    _ => line.extend(number_line::live_words(d, &form, node, &now)),
                }
                if voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::PhaseRing { form } => {
                let readings = self.face_readings();
                let now = phase_ring::inputs_now(controller, id, widget, &form, &readings);
                line.extend(phase_ring::live_words(&form, node, &now));
                if voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::Measured { .. } => {
                line.extend(self.measured_words(module, widget, node));
                return Some(line.join(" "));
            }
            FaceDraw::TimeTrace(_) | FaceDraw::StateSpace(_) => {
                line.extend(self.trace_live_words(module, widget, node));
                if voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::ChordKeys { .. } => {
                return Some(chord_keys::now_value(controller, (id, node, face), None).line);
            }
            FaceDraw::Chain { .. } => {
                let state = chain::state_now(controller, id, face);
                let value = chain::value(
                    name(d, face, &node.params),
                    chain::words(&state, voices(controller, id)),
                );
                return Some(value.line);
            }
            FaceDraw::Fan(draw) => return fan::line_now(controller, id, face, &draw),
            FaceDraw::Voices(_) | FaceDraw::Parts(_) => {
                let words = parts::cell_words(controller, id, d, face);
                return Some(format!("{}. {words}", value.line));
            }
            FaceDraw::Slice(_) | FaceDraw::Stems(_) => {
                line.push(read_out_words(controller, (id, node), face));
                return Some(line.join(" "));
            }
            FaceDraw::Body { .. } => {
                let now = body::now(id, widget, d, face, &self.face_readings());
                line.extend(body::live_words(&body::corner(face, node, now), voices(controller, id)));
                return Some(line.join(" "));
            }
            FaceDraw::Contour(_) => {
                let (_, stages) = contour::live(id, widget, face, node, &self.face_readings(), None);
                line.extend(contour::live_words(&stages));
                return Some(line.join(" "));
            }
            FaceDraw::Waveform(_) => {
                return Some(wave::line(controller, (id, node, widget, face), &self.face_readings()));
            }
            FaceDraw::Rows(draw) => {
                let readings = self.face_readings();
                return Some(rows::whole_line(controller, (id, node, widget, face), &draw, &readings));
            }
            FaceDraw::Bar(_) => {
                let live = bar::live(id, widget, face, node, &self.face_readings());
                line.push(bar::live_words(face, &live, bar::beats(face, node)));
                return Some(line.join(" "));
            }
            FaceDraw::Lamps(draw) => {
                let live = lamps::live(id, widget, face, node, &self.face_readings());
                line.push(lamps::live_words(d, face, &live));
                let every = draw.words == kudelma_core::LampWords::Voices;
                if !every && voices(controller, id) > 1 {
                    line.push(VOICE_ONE.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::Fork(_) => {
                let live = fork::live(id, widget, face, &self.face_readings());
                line.push(fork::now_words(controller, (id, d, face), &live));
                return Some(line.join(" "));
            }
            FaceDraw::Transfer(_) => {
                line.push(transfer::live_words(
                    face,
                    transfer::now(id, widget, face, &self.face_readings()),
                ));
                // The level the dot shows comes from the sidechain while
                // one is patched, which is why it does not follow the input.
                if is_fed(graph, id, d, transfer::SIDECHAIN) {
                    line.push(transfer::SIDECHAIN_WORDS.to_string());
                }
                return Some(line.join(" "));
            }
            FaceDraw::Splits(_) => return Some(line.join(" ")),
            // With a cable its words name no Frequency.
            FaceDraw::Split(_) => {
                return Some(split::value(d, face, node, split::cabled(graph, id, d, face), None).line);
            }
            FaceDraw::Sweep(draw) => {
                return Some(sweep::whole_line(
                    controller,
                    (id, node),
                    face,
                    draw,
                    &self.face_readings(),
                ));
            }
            FaceDraw::Slopes(draw) => {
                return Some(slopes::whole_line(controller, (id, node), face, draw));
            }
            FaceDraw::ResponseCurve { .. } | FaceDraw::Taps { .. } => {}
        }
        line.extend(self.handle_sentences((id, node), widget, face, tempo));
        Some(line.join(" "))
    }

    /// What moves each handle of the response curve `face` of module `id` now,
    /// and over what range, a sentence each.
    fn handle_sentences(
        &self,
        (id, node): (ModuleId, &Node),
        widget: usize,
        face: &FaceSpec,
        tempo: kudelma_core::Tempo,
    ) -> Vec<String> {
        let controller = &self.session.controller;
        let d = node.descriptor;
        let mut words = Vec::new();
        let reading = self.session.lights.get(&(id.0, widget, 0)).copied();
        let rate = controller.config().sample_rate;
        for handle in face.placed_handles() {
            let Some(along) = d.param_index(handle.along) else {
                continue;
            };
            // What shows: with reduced motion, the last second's range.
            let used = self
                .session
                .face_ranges
                .get(&(id.0, widget, along))
                .copied()
                .or_else(|| {
                    let used = if face.reads.is_empty() {
                        modulated_hz(controller, id, node, along)
                    } else {
                        reading
                    };
                    used.map(|hz| [hz, hz])
                });
            let source = taps::band_source(d, face, &node.params, along);
            let sources = BandSources::of(controller.graph(), id, node, source);
            if let Some((anchor, axis, spec)) = band_terms(face, node, along, rate, tempo) {
                words.extend(band_sentence(sources, &spec, anchor, used, axis));
            }
        }
        words
    }

    /// S on a focused face: its whole line, once, as a status a screen
    /// reader speaks (module-faces.md, Reading a face's whole state).
    pub(crate) fn read_face(&mut self, module: u32, widget: usize) {
        if let Some(line) = self.face_line(module, widget) {
            let now = self.clock.now();
            self.alerts.read_out(line, now);
        }
    }
}
