//! What the runtime hands the app about the window: the window events
//! ([`window_message`]), help's keys ([`help_key`]), and the lights on
//! screen the telemetry watches. The watcher threads are in `watching.rs`,
//! and the timers and frames are deadlines (`timers.rs`).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use crate::{App, FileAction, Message, lights};
use kudelma_core::{ModuleId, display};
use kudelma_modules::pitch;
use kudelma_ui_core::{Event, Key, KeyEvent};

/// A light to watch before its source is known: its key, the module and
/// the display value it reads, its range, its readout range, and whether it
/// is a response curve's band.
type Wanted = (
    lights::Light,
    (ModuleId, usize),
    Option<kudelma_core::DisplayRange>,
    Option<kudelma_core::DisplayRange>,
    bool,
);

/// The display values a module's own texts read, under [`lights::TEXTS`]:
/// every level value, and every gate as its last published value
/// ([`kudelma_core::DisplaySource::now`]), compared as a readout is, exactly,
/// at most every 100 ms. None for a module with no text of its own. A
/// trigger reads 0 in them, because reading one takes it.
fn text_lights(id: u32, d: &kudelma_core::ModuleDescriptor) -> Vec<Wanted> {
    if !lights::forms_text(d) {
        return Vec::new();
    }
    d.displays
        .iter()
        .enumerate()
        .take(kudelma_core::MAX_DISPLAYS)
        .filter(|(_, spec)| spec.kind.is_latest() || spec.kind == kudelma_core::DisplayKind::Gate)
        .map(|(index, spec)| {
            (
                (id, lights::TEXTS, index),
                (ModuleId(id), index),
                None,
                Some(spec.range),
                false,
            )
        })
        .collect()
}

/// What a turning crossing grid of `module` reads, under the widget `key`
/// that draws it: its rotation, the one a fade leaves, and the mix, each
/// compared as a readout is (panel-widgets.md, Crossing grid, Rotation). The
/// widget is the module's own, or a surface's that shows its grid.
fn turn_reads(
    key: (u32, usize),
    module: ModuleId,
    turns: kudelma_core::Turns,
    d: &kudelma_core::ModuleDescriptor,
) -> Vec<Wanted> {
    turns
        .names()
        .iter()
        .enumerate()
        .filter_map(|(read, name)| {
            let display = d.display_index(name)?;
            let range = d.displays[display].range;
            Some(((key.0, key.1, read), (module, display), None, Some(range), false))
        })
        .collect()
}

/// The turn reads of the turning crossing grids on the surface of the
/// sub-patch tile `tile`, each under the surface's widget and reading the
/// module inside (panel-widgets.md, Crossing grid, Exposed on a surface).
fn surface_turns(graph: &kudelma_core::Graph, hierarchy: &kudelma_patch::Hierarchy, tile: u32) -> Vec<Wanted> {
    let id = ModuleId(tile);
    let map = hierarchy.surface_map(id);
    hierarchy
        .exposed_items(id)
        .filter_map(|(item, _)| {
            let (module, spec) = hierarchy.grid_at(graph, id, item)?;
            let widget = map.widget(item)?;
            Some(((tile, widget), module, spec.turns?, graph.node(module)?.descriptor))
        })
        .flat_map(|(key, module, turns, d)| turn_reads(key, module, turns, d))
        .collect()
}

/// The lights, readouts, and meters on display values on the surface of the
/// sub-patch tile `tile`, each reading the inner module's value
/// (`docs/design/panels.md`, Exposed controls in a sub-patch).
/// A readout there with its own text reads the inner module's display
/// values, as on its own tile.
fn surface_lights(graph: &kudelma_core::Graph, hierarchy: &kudelma_patch::Hierarchy, tile: u32) -> Vec<Wanted> {
    // An exposed toggle a cable decides over, as on the inner tile.
    let driven = crate::surface::surface_widgets(hierarchy, ModuleId(tile)).filter_map(|(widget, item)| {
        let target = crate::surface::item_target(graph, hierarchy, ModuleId(tile), item)?;
        let node = graph.node(target.module)?;
        let inner = crate::surface::driven_widget(node, target.index)?;
        let (display, _) = crate::scene::driven_ports(graph, target.module, inner)?;
        let range = Some(node.descriptor.displays[display].range);
        Some(((tile, widget.0, 0), (target.module, display), range, None, false))
    });
    crate::surface::tile_displays(graph, hierarchy, &[tile])
        .flat_map(|display| {
            let Some((value, _)) = display.value() else {
                return Vec::new();
            };
            let d = display.node.descriptor;
            let (tile, widget) = display.key;
            let own_text = matches!(
                display.widget.kind,
                kudelma_core::WidgetKind::Readout { text: Some(_), .. }
            );
            let texts = if own_text {
                text_lights(display.module.0, d)
            } else {
                Vec::new()
            };
            std::iter::once((
                (tile, widget, 0),
                (display.module, value),
                lights::range(d, &display.widget),
                lights::readout(d, &display.widget),
                false,
            ))
            .chain(texts)
            .collect()
        })
        .chain(driven)
        .collect()
}

/// The lights face `face`, widget `index` of module `id`, reads: each
/// display value it shows, under its own widget and the read's index
/// (module-faces.md, A face as a panel widget). A value changes by any
/// amount, so it is compared as a readout is, exactly, at most every 100 ms.
/// A response curve's read and a taps face's are their bands (The band).
/// A contour face also reads each voice, and a lamp column lit by gates
/// each gate on its own, under read indexes far past its own.
fn face_lights(
    id: u32,
    index: usize,
    face: &'static kudelma_core::FaceSpec,
    d: &'static kudelma_core::ModuleDescriptor,
) -> Vec<Wanted> {
    let module = ModuleId(id);
    let band = match face.draws {
        // A note picture's read steps every 250 ms while motion is reduced,
        // as a band does.
        kudelma_core::FaceDraw::ResponseCurve { .. }
        | kudelma_core::FaceDraw::Taps { .. }
        | kudelma_core::FaceDraw::Notes(_) => true,
        kudelma_core::FaceDraw::Measured { .. }
        | kudelma_core::FaceDraw::NumberLine { .. }
        | kudelma_core::FaceDraw::PhaseRing { .. }
        | kudelma_core::FaceDraw::Chain { .. }
        | kudelma_core::FaceDraw::ChordKeys { .. }
        | kudelma_core::FaceDraw::Body { .. }
        | kudelma_core::FaceDraw::Rows(_)
        | kudelma_core::FaceDraw::Contour(_)
        | kudelma_core::FaceDraw::Bar(_)
        | kudelma_core::FaceDraw::Lamps(_)
        | kudelma_core::FaceDraw::Fork(_)
        | kudelma_core::FaceDraw::Voices(_)
        | kudelma_core::FaceDraw::Parts(_)
        | kudelma_core::FaceDraw::Fan(_)
        | kudelma_core::FaceDraw::Transfer(_)
        | kudelma_core::FaceDraw::Waveform(_)
        | kudelma_core::FaceDraw::Split(_)
        | kudelma_core::FaceDraw::Slopes(_)
        | kudelma_core::FaceDraw::Sweep(_)
        | kudelma_core::FaceDraw::TimeTrace(_)
        | kudelma_core::FaceDraw::Slice(_)
        | kudelma_core::FaceDraw::Stems(_)
        | kudelma_core::FaceDraw::StateSpace(_)
        | kudelma_core::FaceDraw::Splits(_) => false,
    };
    // A gate mask is read one gate at a time, never whole: a whole read
    // would take every gate's latch (telemetry.md, Gate values, rule 5).
    let gates = crate::faces::lamps::gate_reads(face, d);
    face.reads
        .iter()
        .enumerate()
        .filter_map(|(read, name)| {
            let display = d.display_index(name)?;
            if gates.is_some_and(|(mask, _)| mask == display) {
                return None;
            }
            // A trigger fades and holds as a trigger light does.
            let spec = &d.displays[display];
            let swings = swings(face.draws, name);
            // A taps face's band is its time; its edge
            // is no band. A response curve's bands are its handles' along
            // the axis, so Comb Filter's feedback is none.
            let on_axis = !matches!(face.draws, kudelma_core::FaceDraw::ResponseCurve { .. })
                || face.placed_handles().any(|handle| handle.along == *name);
            let band = band && !swings && on_axis;
            let readout = (!spec.kind.latches() && !swings).then_some(spec.range);
            let range = in_own_range(face.draws).then_some(spec.range);
            Some(((id, index, read), (module, display), range, readout, band))
        })
        // From `VOICE_READS` on, each voice's place and the count
        // (telemetry.md, Voice values).
        .chain(
            crate::faces::contour::voice_reads(face, d)
                .into_iter()
                .flat_map(|display| {
                    let range = Some(d.displays[display].range);
                    (0..=kudelma_core::MAX_VOICE_VALUES).map(move |voice| {
                        let read = crate::faces::contour::VOICE_READS + voice;
                        ((id, index, read), (module, display), range, None, false)
                    })
                }),
        )
        // From `GATE_READS` on, each gate of a lamp column's mask, a gate
        // light of its own.
        .chain(gates.into_iter().flat_map(|(display, cells)| {
            (0..cells).map(move |gate| {
                let read = crate::faces::lamps::GATE_READS + gate;
                ((id, index, read), (module, display), None, None, false)
            })
        }))
        .collect()
}

/// Whether the light `light`, reading `module`, steps as a playing step does
/// rather than fading. A light on a surface is under the surface's widget,
/// not one of the inner module's: of those, a grid's turn steps. On a
/// module's own panel, a contour's place and its voices step (module-faces.md,
/// One voice), and so do a lamp column's lit port, a fork's last choice, a rows
/// face's step, a step grid's playing step, a ring, a toggle an input decides, and a
/// crossing grid's turn
/// (panel-widgets.md, Crossing grid).
fn steps(
    graph: &kudelma_core::Graph,
    hierarchy: &kudelma_patch::Hierarchy,
    light: lights::Light,
    module: ModuleId,
) -> bool {
    let surface = ModuleId(light.0);
    if module != surface && light.1 != lights::TEXTS {
        let map = hierarchy.surface_map(surface);
        return map
            .item(light.1)
            .is_some_and(|item| hierarchy.grid_at(graph, surface, item).is_some());
    }
    let Some(w) = graph
        .node(module)
        .and_then(|node| node.descriptor.panel.widgets.get(light.1))
    else {
        return false;
    };
    let contour = w.face_spec().is_some_and(|face| {
        matches!(
            face.draws,
            kudelma_core::FaceDraw::Contour(_)
                | kudelma_core::FaceDraw::Bar(_)
                | kudelma_core::FaceDraw::Lamps(_)
                | kudelma_core::FaceDraw::Fork(_)
                | kudelma_core::FaceDraw::Rows(_)
        )
    });
    contour
        || w.driven.is_some()
        || matches!(
            w.kind,
            kudelma_core::WidgetKind::Grid { .. }
                | kudelma_core::WidgetKind::Ring { .. }
                | kudelma_core::WidgetKind::Crossings { .. }
        )
}

impl App {
    /// The lights on screen and where their values live, with the reader of
    /// this engine's table, or `None` when there are none.
    pub(crate) fn watched_lights(&self) -> Option<lights::OnScreen> {
        let graph = self.session.controller.graph();
        let hierarchy = &self.session.hierarchy;
        let reduced = self.motion_reduced();
        let mut lights: Vec<lights::Entry> = self
            .visible_owners()
            .into_iter()
            .flat_map(|id| {
                let Some(node) = graph.node(ModuleId(id)) else {
                    let mut wanted = surface_lights(graph, hierarchy, id);
                    wanted.extend(surface_turns(graph, hierarchy, id));
                    return wanted;
                };
                let module = ModuleId(id);
                let d = node.descriptor;
                let widgets = d.panel.widgets.iter().enumerate();
                let lights = widgets.flat_map(move |(index, w)| {
                    if let Some(face) = w.face_spec() {
                        return face_lights(id, index, face, d);
                    }
                    if let Some(turns) = w.crossing_spec().and_then(|spec| spec.turns) {
                        return turn_reads((id, index), module, turns, d);
                    }
                    // A step grid reads each lane's playing step, under
                    // its own widget and the lane's index, compared by
                    // whole steps (panel-widgets.md, Step grid, Playing
                    // step).
                    if let kudelma_core::WidgetKind::Grid { spec } = w.kind {
                        // One that draws one lane at a time reads which.
                        // The same entry as `scale_light`'s.
                        if let Some(choice) = spec.one_of {
                            return (d.display_index(choice.display))
                                .map(|display| {
                                    let range = Some(d.displays[display].range);
                                    ((id, index, 0), (module, display), range, None, false)
                                })
                                .into_iter()
                                .collect::<Vec<_>>();
                        }
                        return spec
                            .lanes
                            .iter()
                            .enumerate()
                            .filter_map(|(lane, spec_lane)| {
                                let display = d.display_index(spec_lane.playing?)?;
                                let range = Some(d.displays[display].range);
                                Some(((id, index, lane), (module, display), range, None, false))
                            })
                            .collect::<Vec<_>>();
                    }
                    // A curve reads its live position, a display value
                    // from 0 to 1, under its own widget, as a light at its
                    // brightness is read: 256 steps, and while motion is
                    // reduced at most once a quarter second
                    // (panel-widgets.md, Curve, Live position).
                    if let kudelma_core::WidgetKind::Curve { spec } = w.kind {
                        return spec
                            .position
                            .and_then(|name| d.display_index(name))
                            .map(|display| ((id, index, 0), (module, display), None, None, false))
                            .into_iter()
                            .collect::<Vec<_>>();
                    }
                    // A toggle a cable decides over shows the state now, on
                    // or off (panel-widgets.md, A toggle a cable drives).
                    if w.driven.is_some() {
                        return crate::scene::driven_ports(graph, module, w)
                            .map(|(display, _)| {
                                let range = Some(d.displays[display].range);
                                ((id, index, 0), (module, display), range, None, false)
                            })
                            .into_iter()
                            .collect::<Vec<_>>();
                    }
                    // A data widget's name is its slot's, which may also
                    // be a display's: it reads none.
                    let display = w.reads_display().then(|| d.display_index(w.bind())).flatten();
                    display
                        .map(|display| {
                            (
                                (id, index, 0),
                                (module, display),
                                lights::range(d, w),
                                lights::readout(d, w),
                                false,
                            )
                        })
                        .into_iter()
                        .collect()
                });
                lights.chain(text_lights(id, d)).collect()
            })
            // A spoken line is for the accessibility tree and the outline,
            // not the screen, so a module with one has its text values
            // watched wherever its tile is (canvas-accessibility.md, rule 19).
            .chain(
                graph
                    .nodes()
                    .filter(|(_, node)| node.descriptor.panel.spoken.is_some())
                    .flat_map(|(id, node)| text_lights(id.0, node.descriptor)),
            )
            .chain(self.scale_light())
            .filter_map(|(light, (module, display), range, readout, face)| {
                let source = self.session.controller.display_source(module, display)?;
                // A lamp column's gate lights read one gate each, and a
                // contour face's voice lights one voice each.
                let gate = light.2.checked_sub(crate::faces::lamps::GATE_READS);
                let source = match light.2.checked_sub(crate::faces::contour::VOICE_READS) {
                    _ if light.1 == lights::TEXTS => source.now(),
                    Some(_) if let Some(gate) = gate => source.gate(u8::try_from(gate).ok()?),
                    Some(voice) => source.voice(voice)?,
                    _ => source,
                };
                let playing = steps(graph, hierarchy, light, module);
                Some(lights::Entry {
                    light,
                    source,
                    range,
                    readout,
                    face,
                    playing,
                    reduced,
                })
            })
            .collect();
        // A module's text values are wanted once, however many of its
        // readouts show on screen.
        let mut seen = std::collections::BTreeSet::new();
        lights.retain(|entry| seen.insert(entry.light));
        // The faces that draw a read-out, which no display value moves.
        let readouts: Vec<_> = self
            .visible_owners()
            .into_iter()
            .filter_map(|module| {
                let store = self.session.controller.readout_store(ModuleId(module))?;
                Some(lights::readouts::Entry { module, store, reduced })
            })
            .collect();
        (!lights.is_empty() || !readouts.is_empty()).then(|| lights::OnScreen {
            reader: self.session.controller.display_reader(),
            lights,
            readouts,
        })
    }

    /// The patch's Scale module's `active` display, watched wherever its
    /// tile is while any Chord has chord lists, any note picture counts steps
    /// along it, or a response curve follows it: the Root list offers the
    /// active scale's steps, and the Filter Bank's face draws its bands on
    /// them, so a scale switched by a cable reaches them all even with the
    /// Scale module off screen and nothing else moving (p2-modules.md, The
    /// chord picker; module-faces.md, The curve's points). On screen, it is
    /// the same light
    /// as its grid's own, so it is watched once.
    fn scale_light(&self) -> Option<Wanted> {
        let graph = self.session.controller.graph();
        // A note picture that moves notes along the scale draws the active
        // one too (module-faces.md, The note picture).
        let counts = |face: &kudelma_core::FaceSpec| matches!(face.draws, kudelma_core::FaceDraw::Notes(draw) if draw.own_scale.is_some());
        let follows = |w: &kudelma_core::Widget| {
            w.picks_chord().is_some()
                || w.face_spec()
                    .is_some_and(|face| counts(face) || crate::faces::follows_scale(face))
        };
        if !graph
            .nodes()
            .any(|(_, node)| node.descriptor.panel.widgets.iter().any(follows))
        {
            return None;
        }
        let id = graph.scale_module()?;
        let d = graph.node(id)?.descriptor;
        let active = display!(pitch::SCALE, "active");
        let display = active.is_of(d).then(|| active.index())?;
        let index = d.panel.widgets.iter().position(|w| match w.kind {
            kudelma_core::WidgetKind::Grid { spec } => {
                (spec.one_of).is_some_and(|choice| choice.display == active.name())
            }
            _ => false,
        })?;
        let range = Some(d.displays[display].range);
        Some(((id.0, index, 0), (id, display), range, None, false))
    }

    /// The trigger and gate lights on the watched list now: the latched ones.
    fn watched_triggers(&self) -> std::collections::BTreeSet<lights::Light> {
        self.watched_lights()
            .into_iter()
            .flat_map(|on| on.lights)
            .filter(|entry| entry.source.kind().latches())
            .map(|entry| entry.light)
            .collect()
    }

    /// Whether a light shows a latched display value, a trigger or a gate,
    /// by the descriptor of the module it reads. A light that no longer
    /// exists is not one.
    fn is_trigger_light(&self, (id, widget, _): lights::Light) -> bool {
        let graph = self.session.controller.graph();
        crate::surface::tile_display(graph, &self.session.hierarchy, id, widget)
            .and_then(|display| display.value())
            .is_some_and(|(_, spec)| spec.kind.latches())
    }

    /// Takes the light readings the watcher thread sent. A reading for a
    /// trigger light off the watched list is ignored: it was sent before the
    /// light left the screen, and would light it again after
    /// [`App::set_visible_displays`] set it dark. A level light takes every
    /// reading, as its last value is the best guess until the next one
    /// (`docs/design/panels.md`, Redraw).
    pub(crate) fn take_lights(&mut self, readings: lights::Sent) {
        // A face's range is kept by the handle parameter its read moves
        // (module-faces.md, The band).
        for ((module, widget, _), range) in &readings.ranges {
            let graph = self.session.controller.graph();
            let Some(node) = graph.node(ModuleId(*module)) else {
                continue;
            };
            let d = node.descriptor;
            let Some(face) = d.panel.widgets.get(*widget).and_then(|w| w.face_spec()) else {
                continue;
            };
            for along in face.placed_handles().filter_map(|handle| d.param_index(handle.along)) {
                self.session.face_ranges.insert((*module, *widget, along), *range);
            }
        }
        self.take_voices(&readings.readouts);
        self.take_parts(&readings.readouts);
        let mut watched = None;
        for (light, value) in readings.values {
            if self.is_trigger_light(light) && !watched.get_or_insert_with(|| self.watched_triggers()).contains(&light)
            {
                continue;
            }
            self.session.lights.insert(light, value);
        }
    }

    /// Moves the live dots of the controls on screen, as the canvas last
    /// reported them, or of every control before it reported
    /// ([`scene::LiveScope`](crate::scene::LiveScope)), and the bands of
    /// the faces an assignment moves. With reduced motion on they move only
    /// at 250 ms boundaries, each showing its value there, and a face's
    /// band is the range of the last second's values (module-faces.md,
    /// Reduced motion). A face's ring takes every frame's value, so it
    /// misses no more than full motion would.
    pub(crate) fn update_live_values(&mut self, now: std::time::Instant) {
        let reduced = self.motion_reduced();
        let session = &mut self.session;
        let shown = session.seen.controls();
        let scope = crate::scene::LiveScope::of(shown.as_deref());
        if reduced {
            let faces: Vec<_> = crate::scene::modulated_faces(&session.controller, &session.hierarchy, scope).collect();
            for (id, index, moved) in faces {
                for along in moved {
                    let ring = session.band_rings.entry((id.0, index, along)).or_default();
                    let node = session.controller.graph().node(id);
                    if let Some(hz) =
                        node.and_then(|node| crate::faces::modulated_hz(&session.controller, id, node, along))
                    {
                        ring.push(hz, now);
                    }
                    if let Some(range) = ring.range() {
                        session.face_ranges.insert((id.0, index, along), range);
                    }
                }
            }
        }
        // The dots step at 250 ms boundaries; the bands at the ring's.
        let mut source = session
            .held_positions
            .source(&session.controller, reduced, self.generation, now);
        crate::scene::update_live_values(
            &mut session.values,
            &session.controller,
            &session.hierarchy,
            scope,
            &mut source,
            session.grid.newest_any(),
        );
        crate::scene::update_sounding(
            &mut session.values,
            &session.controller,
            &session.hierarchy,
            scope,
            session.data_widgets.views(),
            &mut source,
        );
        crate::scene::update_live_curves(
            &mut session.values,
            (&session.controller, &session.hierarchy),
            scope,
            &session.lights,
            &mut source,
            (&mut session.held_curves, now, reduced),
        );
        // The faces' tempo steps here too: a ramp in Seconds mode moves
        // the Delay's beat ticks while no light changes (module-faces.md,
        // The taps face, Drawing).
        let every = if reduced {
            crate::motion::STEP
        } else {
            crate::faces::FaceTempo::EVERY
        };
        let before = session.face_tempo.now();
        let tempos = (
            crate::scene::edited_tempo(&session.controller),
            crate::scene::tempo_now(&session.controller),
        );
        let tempo = session.face_tempo.step(tempos, now, every);
        if before.is_some_and(|before| before != tempo) {
            let lights = &session.lights;
            let reading = |module: u32, widget: usize| lights.get(&(module, widget, 0)).copied();
            crate::scene::update_tempo_faces(
                &mut session.values,
                &session.controller,
                &session.hierarchy,
                (&reading, tempo, session.face_tempo.ramped_from()),
                reduced.then_some(&session.face_ranges),
            );
        }
        crate::scene::update_face_bands(
            &mut session.values,
            &session.controller,
            &session.hierarchy,
            scope,
            (reduced.then_some(&session.face_ranges), session.face_tempo.now()),
        );
        self.update_slices(now);
        self.update_stems(now);
    }

    /// Works out every response curve's live curve after a refresh, which may
    /// have brought a new solid curve or a module's reading (module-faces.md,
    /// The live curve).
    pub(crate) fn refresh_live_curves(&mut self) {
        let (reduced, now) = (self.motion_reduced(), self.clock.now());
        let session = &mut self.session;
        let mut source = session
            .held_positions
            .source(&session.controller, reduced, self.generation, now);
        crate::scene::update_live_curves(
            &mut session.values,
            (&session.controller, &session.hierarchy),
            crate::scene::LiveScope::All,
            &session.lights,
            &mut source,
            (&mut session.held_curves, now, reduced),
        );
    }

    /// Moves every control's live dot, on screen or not, for a script that
    /// samples one by name.
    pub(crate) fn update_every_live_dot(&mut self, now: std::time::Instant) {
        let reduced = self.motion_reduced();
        let session = &mut self.session;
        let mut source = session
            .held_positions
            .source(&session.controller, reduced, self.generation, now);
        crate::scene::update_live_values(
            &mut session.values,
            &session.controller,
            &session.hierarchy,
            crate::scene::LiveScope::All,
            &mut source,
            session.grid.newest_any(),
        );
    }

    /// Says which tiles' displays are on screen in `view`, as it reports. A
    /// slot's tile shows its part's displays, which are kept under the part
    /// ([`App::visible_owners`]).
    pub(crate) fn set_visible_displays(&mut self, view: crate::canvas::View, ids: Vec<u32>) {
        self.session.seen.of_mut(view).displays = ids;
        self.darken_new_triggers();
    }

    /// Sets dark each trigger light that left the screen or is new to it,
    /// so it does not draw lit for a frame when it comes back, before its
    /// first reading. A level light keeps its last value, the best guess
    /// until then (`docs/design/panels.md`, Redraw). An edit can do the same
    /// as a pan does: a swap puts another part's lights on a slot's tile.
    pub(crate) fn darken_new_triggers(&mut self) {
        let after = self.watched_triggers();
        let before = std::mem::replace(&mut self.session.shown_triggers, after);
        for light in before.symmetric_difference(&self.session.shown_triggers) {
            self.session.lights.insert(*light, 0.0);
        }
    }
}

/// An Escape nothing took closes help. The keys that open help are heard
/// first, whoever has the keys (`App::always_key`).
pub(crate) fn help_key(event: &Event, _used: bool) -> Option<Message> {
    match event {
        Event::Key(KeyEvent::Pressed { key: Key::Escape, .. }) => Some(Message::CloseHelp),
        _ => None,
    }
}

/// Whether a press opens help: F1, or Cmd+/ on macOS and Ctrl+/ elsewhere,
/// with or without Shift, so Cmd+? is the same key (ui-layer.md, section 6,
/// rule 13). F1 needs fn on most laptops. The slash is found by the key or
/// by what the press types, since it moves between layouts: a German
/// layout types `/` with Shift and 7 and `?` with Shift and ß, a French one
/// `?` with Shift and the comma key, and on macOS the typed text keeps
/// Shift's effect while Cmd is held.
pub(crate) fn opens_help(key: Key, modifiers: kudelma_ui_core::Modifiers, text: Option<&str>) -> bool {
    key == Key::F1
        || (modifiers.shortcut() && !modifiers.alt && (key == Key::Character('/') || matches!(text, Some("/" | "?"))))
}

/// The app's message for a window event the runtime hands it, if it wants
/// one: the close request becomes the app's close, so the window stays open
/// until the app has asked about unsaved work (files.md); a dropped file
/// becomes a message, one per file, which the app collects for a moment;
/// a new scale redraws.
impl crate::App {
    /// The window's graphics stopped, could not restart, or are back: a
    /// kept warning, which a screen reader announces, says so until a new
    /// device draws its first frame (ui-layer.md, section 2, rule 12).
    pub(crate) fn graphics(&mut self, graphics: kudelma_ui::Graphics) {
        use crate::alerts::{Cause, GRAPHICS_FAILED, GRAPHICS_RESTARTING};
        match graphics {
            kudelma_ui::Graphics::Restarting => self.alerts.warn_kept(Cause::Graphics, GRAPHICS_RESTARTING),
            kudelma_ui::Graphics::Failed => self.alerts.warn_kept(Cause::Graphics, GRAPHICS_FAILED),
            kudelma_ui::Graphics::Restored => {
                self.alerts.clear(Cause::Graphics);
            }
        }
    }
}

/// The app's message for a window event, if it has one.
pub(crate) fn window_message(event: &kudelma_ui::WindowEvent) -> Option<Message> {
    match event {
        kudelma_ui::WindowEvent::CloseRequested => Some(Message::File(FileAction::Close)),
        kudelma_ui::WindowEvent::FileDropped(path) => Some(Message::FileDropped(path.clone())),
        kudelma_ui::WindowEvent::ScaleChanged(_) => Some(Message::WindowRescaled),
        kudelma_ui::WindowEvent::Graphics(graphics) => Some(Message::Graphics(*graphics)),
        // The update reads the new setting from its context; the message
        // only runs one, so the canvas and Preferences follow it.
        kudelma_ui::WindowEvent::Motion(_) => Some(Message::SystemMotion),
        kudelma_ui::WindowEvent::Contrast(_) => Some(Message::SystemContrast),
        _ => None,
    }
}

/// True for a face's read that moves all the time, so it is read as a
/// light's brightness is, by steps, which reduced motion holds for 250 ms:
/// a body's swing, its wires, and the hand; a contour's voice; the bar's
/// place, as the transport moves through it; a rows face's step; a taps
/// face's running edge and the copies of its sweep;
/// a transfer face's level and reduction, which its dot follows, or its
/// reach; a waveform's phase; and whether a slice face or a stems face
/// moves.
fn swings(draws: kudelma_core::FaceDraw, name: &str) -> bool {
    match draws {
        kudelma_core::FaceDraw::Body {
            swing, rattle, moves, ..
        } => swing == name || rattle == Some(name) || moves == Some(name),
        kudelma_core::FaceDraw::Contour(draw) => draw.place == name,
        kudelma_core::FaceDraw::Bar(draw) => draw.place() == Some(name),
        kudelma_core::FaceDraw::Rows(draw) => draw.step == name,
        kudelma_core::FaceDraw::Taps { edge, sweep, .. } => {
            edge == Some(name) || sweep.is_some_and(|sweep| sweep.copies.contains(&name))
        }
        kudelma_core::FaceDraw::Transfer(draw) => draw.form.reads().contains(&name),
        kudelma_core::FaceDraw::Waveform(draw) => draw.phase == Some(name),
        kudelma_core::FaceDraw::Slice(draw) => draw.moving == name,
        kudelma_core::FaceDraw::Stems(draw) => draw.moving == name,
        _ => false,
    }
}

/// True for a face whose reads are compared in their own range, by steps:
/// a contour's place and a bar's place run past 1 (a bar's by steps of its
/// unit range, 1/256 of a bar), and a transfer face's levels are in dB.
fn in_own_range(draws: kudelma_core::FaceDraw) -> bool {
    matches!(
        draws,
        kudelma_core::FaceDraw::Contour(_)
            | kudelma_core::FaceDraw::Bar(_)
            | kudelma_core::FaceDraw::Rows(_)
            | kudelma_core::FaceDraw::Transfer(_)
    )
}

#[cfg(test)]
mod tests;
