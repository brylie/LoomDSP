//! Tests for a shape preview's live shape.

use super::*;
use crate::scene::{LiveScope, update_live_values, update_panel_values};
use kudelma_canvas::{PanelValues, WidgetValue};
use kudelma_core::{AssignmentId, EngineConfig, EngineParts, ParamKey, WidgetKind, output, param};
use kudelma_modules::{dynamics, lfo, math, test_modules};
use kudelma_patch::Hierarchy;
use std::collections::{BTreeMap, BTreeSet};

mod note_tests;

/// The heights of a module's curve at `params`: its shape preview's
/// samples, or for the Dynamics, its transfer face's curve (module-faces.md,
/// The level form).
fn curve_at(d: &kudelma_core::ModuleDescriptor, params: &[f32], sample_rate: f32) -> Vec<f32> {
    for w in d.panel.widgets {
        if let WidgetKind::Shape { sample, .. } = w.kind {
            return samples(sample, params, sample_rate);
        }
        if let Some(kudelma_core::FaceDraw::Transfer(draw)) = w.face_spec().map(|face| face.draws) {
            return crate::faces::transfer::curve_points(draw, params)
                .into_iter()
                .map(|[_, y]| y)
                .collect();
        }
    }
    panic!("{}: a shape preview or a transfer face", d.id);
}

/// The widget that shows a module's curve: its shape preview, or its
/// transfer face.
fn curve_widget(d: &kudelma_core::ModuleDescriptor) -> usize {
    d.panel
        .widgets
        .iter()
        .position(|w| {
            matches!(w.kind, WidgetKind::Shape { .. })
                || matches!(
                    w.face_spec().map(|face| face.draws),
                    Some(kudelma_core::FaceDraw::Transfer(_))
                )
        })
        .expect("a shape preview or a transfer face")
}

/// What widget `index` of tile `tile` shows: the solid curve's heights,
/// and the live one's, empty when none is drawn.
fn curves_shown(values: &PanelValues, tile: u32, index: usize) -> (Vec<f32>, Vec<f32>) {
    let value = values.get(tile, index).expect("a value");
    match value.face.as_ref() {
        Some(face) => {
            let heights = |points: &[[f32; 2]]| points.iter().map(|&[_, y]| y).collect::<Vec<f32>>();
            let solid = face
                .curves
                .first()
                .map_or_else(Vec::new, |curve| heights(&curve.points));
            let live = match &face.picture {
                kudelma_canvas::FacePicture::Transfer(picture) => heights(&picture.live),
                _ => panic!("a transfer face"),
            };
            (solid, live)
        }
        None => (value.shape.clone(), value.live_shape.clone()),
    }
}

/// An engine, its panel values, and a module with a shape preview.
struct Preview {
    parts: EngineParts,
    values: PanelValues,
    id: ModuleId,
}

impl Preview {
    /// One module of `kind`, with nothing modulated.
    fn of(kind: &'static kudelma_core::ModuleDescriptor) -> Self {
        Self::with(kind, EngineConfig::default())
    }

    /// [`Preview::of`] on an engine with `config`.
    fn with(kind: &'static kudelma_core::ModuleDescriptor, config: EngineConfig) -> Self {
        let mut registry = kudelma_core::Registry::new();
        kudelma_modules::register_all(&mut registry).unwrap();
        kudelma_modules::test_modules::register(&mut registry).unwrap();
        let mut parts = kudelma_core::create_engine(std::sync::Arc::new(registry), config);
        let id = parts.controller.add_module(kind).unwrap();
        Self {
            parts,
            values: PanelValues::new(),
            id,
        }
    }

    /// Moves `param` by `depth` of its travel, from a Constant at 1.
    fn modulate(&mut self, param: ParamKey, depth: f32) -> AssignmentId {
        let c = &mut self.parts.controller;
        let source = c.add_module(&math::CONSTANT).unwrap();
        c.set(source, param!(math::CONSTANT, "value"), 1.0).unwrap();
        c.assign(source, output!(math::CONSTANT, "out"), self.id, param, depth)
            .unwrap()
    }

    /// Sets the module's `param`.
    fn set(&mut self, param: ParamKey, value: f32) {
        self.parts.controller.set(self.id, param, value).unwrap();
    }

    /// Commits, plays a while, and refreshes every value.
    fn play(&mut self) {
        self.parts.controller.commit().unwrap();
        let (mut left, mut right) = ([0.0; 480], [0.0; 480]);
        for _ in 0..20 {
            self.parts.engine.process(&mut left, &mut right);
        }
        self.refresh();
    }

    /// Refreshes every value, as an edit does.
    fn refresh(&mut self) {
        update_panel_values(
            &mut self.values,
            &self.parts.controller,
            &Hierarchy::flat(),
            &BTreeMap::new(),
        );
    }

    /// Refreshes the live values only, as a frame does, in `scope`.
    fn frame(&mut self, scope: LiveScope<'_>) {
        update_live_values(
            &mut self.values,
            &self.parts.controller,
            &Hierarchy::flat(),
            scope,
            &mut LiveSource::Now,
            None,
        );
    }

    /// The module in the graph.
    fn node(&self) -> &Node {
        self.parts.controller.graph().node(self.id).unwrap()
    }

    /// The index of a parameter.
    fn param(&self, key: ParamKey) -> usize {
        self.parts.controller.param(self.id, key).unwrap()
    }

    /// The index and the sampler of the module's preview.
    fn preview(&self) -> (usize, Sampler) {
        let widgets = self.node().descriptor.panel.widgets;
        widgets
            .iter()
            .enumerate()
            .find_map(|(index, w)| match w.kind {
                WidgetKind::Shape { sample, .. } => Some((index, sample)),
                _ => None,
            })
            .expect("a shape preview")
    }

    /// The dashed cycle a waveform face draws at the modulated values.
    fn wave_live(&self) -> Vec<[f32; 2]> {
        let (index, _) = self.node().descriptor.face().expect("a face");
        let value = self.values.get(self.id.0, index).expect("a face value");
        match value.face.as_ref().map(|face| &face.picture) {
            Some(kudelma_canvas::FacePicture::Wave(picture)) => picture.live.clone(),
            _ => panic!("not a waveform face"),
        }
    }

    /// What the preview shows.
    fn shown(&self) -> &WidgetValue {
        self.values.get(self.id.0, self.preview().0).unwrap()
    }

    /// The solid curve's heights, of a shape preview or a transfer face.
    fn solid(&self) -> Vec<f32> {
        curves_shown(&self.values, self.id.0, curve_widget(self.node().descriptor)).0
    }

    /// The live curve's heights, empty when none is drawn.
    fn live(&self) -> Vec<f32> {
        curves_shown(&self.values, self.id.0, curve_widget(self.node().descriptor)).1
    }

    /// The shape with these parameters at these values and the rest at the
    /// knobs'.
    fn shape_at(&self, set: &[(ParamKey, f32)]) -> Vec<f32> {
        let mut params = self.node().params.clone();
        for &(key, value) in set {
            params[self.param(key)] = value;
        }
        curve_at(
            self.node().descriptor,
            &params,
            self.parts.controller.config().sample_rate,
        )
    }

    /// The value the engine plays a parameter at.
    fn played(&self, key: ParamKey) -> f32 {
        let param = self.param(key);
        let position = self.parts.controller.modulated(self.id, param).expect("a live value");
        self.node().spec(param).unwrap().denormalize(position)
    }
}

/// The live shape is the preview's sampler at the values the engine plays,
/// and the solid one stays at the knobs.
#[test]
fn the_live_shape_is_the_sampler_at_the_played_values() {
    let mut p = Preview::of(&dynamics::DYNAMICS);
    p.modulate(param!(dynamics::DYNAMICS, "threshold"), -0.5);
    p.modulate(param!(dynamics::DYNAMICS, "ratio"), 0.2);
    p.play();
    let played = [
        (
            param!(dynamics::DYNAMICS, "threshold"),
            p.played(param!(dynamics::DYNAMICS, "threshold")),
        ),
        (
            param!(dynamics::DYNAMICS, "ratio"),
            p.played(param!(dynamics::DYNAMICS, "ratio")),
        ),
    ];
    assert_eq!(p.solid(), p.shape_at(&[]));
    assert_eq!(p.live(), p.shape_at(&played));
    assert_ne!(p.live(), p.solid());
}

/// A live position maps back through its own parameter: a logarithmic one
/// to its value, a whole number and a choice to the nearest one. A choice
/// with no control on the tile moves the shape too.
#[test]
fn a_live_position_maps_back_and_rounds() {
    let mut p = Preview::of(&test_modules::SHAPE);
    p.modulate(param!(test_modules::SHAPE, "cutoff"), 0.21);
    p.modulate(param!(test_modules::SHAPE, "steps"), 0.33);
    p.modulate(param!(test_modules::SHAPE, "choice"), 0.4);
    p.play();
    let live = &p.live();
    let cutoff = p.played(param!(test_modules::SHAPE, "cutoff")) / 20_000.0;
    assert!(cutoff > 0.1, "the cutoff moved: {cutoff}");
    assert_eq!(live[0], cutoff);
    assert_eq!(live[40], 0.5, "2 and 3.3 steps more is 5 steps");
    assert_eq!(live[80], 0.5, "0 and 0.8 of a choice more is the second");
    assert_eq!(live[120], 0.5, "not moved");
}

/// A parameter the cycle does not use draws no dashed line: the LFO's Rate
/// does not change its cycle, and its Amount does (module-faces.md,
/// Waveform).
#[test]
fn a_parameter_the_cycle_does_not_use_draws_no_line() {
    let mut p = Preview::of(&lfo::LFO);
    p.modulate(param!(lfo::LFO, "rate"), 0.5);
    p.play();
    assert!(
        p.parts
            .controller
            .modulated(p.id, p.param(param!(lfo::LFO, "rate")))
            .is_some()
    );
    assert!(p.wave_live().is_empty());
    p.modulate(param!(lfo::LFO, "amount"), -0.5);
    p.play();
    assert!(!p.wave_live().is_empty());
}

/// Nothing is drawn before the engine has run, while every assignment is
/// off, or after the last is removed. Each is seen at once by a full
/// refresh.
#[test]
fn no_line_without_a_live_value() {
    let mut p = Preview::of(&dynamics::DYNAMICS);
    let id = p.modulate(param!(dynamics::DYNAMICS, "threshold"), -0.5);
    p.parts.controller.commit().unwrap();
    p.refresh();
    assert!(p.live().is_empty(), "the engine has not run");
    p.play();
    assert!(!p.live().is_empty());
    p.parts.controller.set_assignment_enabled(id, false).unwrap();
    p.refresh();
    assert!(p.live().is_empty(), "off");
    p.parts.controller.set_assignment_enabled(id, true).unwrap();
    p.play();
    assert!(!p.live().is_empty());
    p.parts.controller.remove_assignment(id).unwrap();
    p.play();
    assert!(p.live().is_empty(), "removed");
}

/// A modulated parameter with no cell in the table of live values counts at
/// its knob's value. When none has a cell there is no line.
#[test]
fn a_parameter_with_no_cell_keeps_its_knobs_value() {
    let with_cells = |max_live_values| {
        let mut p = Preview::with(
            &dynamics::DYNAMICS,
            EngineConfig {
                max_live_values,
                ..EngineConfig::default()
            },
        );
        p.modulate(param!(dynamics::DYNAMICS, "ratio"), 0.3);
        p.modulate(param!(dynamics::DYNAMICS, "threshold"), -0.5);
        p.play();
        p
    };
    let p = with_cells(1);
    let have: Vec<ParamKey> = [
        param!(dynamics::DYNAMICS, "ratio"),
        param!(dynamics::DYNAMICS, "threshold"),
    ]
    .into_iter()
    .filter(|&key| p.parts.controller.modulated(p.id, p.param(key)).is_some())
    .collect();
    assert_eq!(have.len(), 1, "one cell");
    assert_eq!(p.live(), p.shape_at(&[(have[0], p.played(have[0]))]));
    let p = with_cells(0);
    assert!(p.live().is_empty());
}

/// A line less than a tenth of a pixel from the solid one everywhere is not
/// drawn, and one a little farther is.
#[test]
fn a_line_too_close_to_see_is_not_drawn() {
    for (depth, drawn) in [(0.001, false), (0.01, true)] {
        let mut p = Preview::of(&test_modules::SHAPE);
        p.modulate(param!(test_modules::SHAPE, "level"), depth);
        p.play();
        assert_eq!(!p.live().is_empty(), drawn, "at depth {depth}");
    }
}

/// A frame moves the line as a live value, only when it changed, and leaves
/// everything else the preview shows. The same value again moves nothing.
#[test]
fn a_frame_moves_only_the_live_shape() {
    let mut p = Preview::of(&test_modules::SHAPE);
    let source = {
        p.modulate(param!(test_modules::SHAPE, "level"), -0.4);
        let c = &p.parts.controller;
        c.graph().assignments().next().unwrap().1.source.module
    };
    p.play();
    let before = p.shown().clone();
    let (generation, steady) = (p.values.generation(), p.values.steady_generation());
    p.frame(LiveScope::All);
    assert_eq!(p.values.generation(), generation, "a still value moves nothing");
    p.parts
        .controller
        .set(source, param!(math::CONSTANT, "value"), 0.5)
        .unwrap();
    let (mut left, mut right) = ([0.0; 480], [0.0; 480]);
    for _ in 0..20 {
        p.parts.engine.process(&mut left, &mut right);
    }
    let live = p.values.live_generation();
    p.frame(LiveScope::All);
    assert_ne!(p.live(), before.live_shape);
    assert_eq!(
        p.live(),
        p.shape_at(&[(
            param!(test_modules::SHAPE, "level"),
            p.played(param!(test_modules::SHAPE, "level"))
        )])
    );
    assert_eq!(p.solid(), before.shape);
    assert_ne!(p.values.live_generation(), live);
    assert_eq!(p.values.steady_generation(), steady);
}

/// A frame does not touch a preview off screen or at the header-and-jacks
/// step, whose tile is in no list of shown controls.
#[test]
fn a_preview_out_of_scope_is_not_sampled() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    /// Counts its calls.
    fn counting(_: &[f32], _: f32, _: f32) -> f32 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        0.0
    }
    static COUNTED: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
        id: "test.counted",
        panel: kudelma_core::Panel::new(
            12,
            8,
            &[kudelma_core::Widget::shape(0, 0, 12, "out", "Shape", counting)],
        ),
        ..test_modules::SHAPE
    };
    let mut registry = kudelma_core::Registry::new();
    kudelma_modules::register_all(&mut registry).unwrap();
    registry.register(&COUNTED).unwrap();
    let mut parts = kudelma_core::create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let id = parts.controller.add_module(&COUNTED).unwrap();
    let mut p = Preview {
        parts,
        values: PanelValues::new(),
        id,
    };
    p.modulate(param!(COUNTED, "level"), -0.4);
    p.play();
    let count = || CALLS.swap(0, Ordering::Relaxed);
    count();
    p.frame(LiveScope::Shown(&BTreeSet::new()));
    assert_eq!(count(), 0);
    p.frame(LiveScope::Shown(&BTreeSet::from([id.0])));
    assert_eq!(count(), SHAPE_SEGMENTS + 1, "once, however many samples");
}

/// A module is sampled once in a frame, however many of its parameters move.
#[test]
fn every_moved_parameter_is_in_the_one_line() {
    let mut p = Preview::of(&dynamics::DYNAMICS);
    for param in [
        param!(dynamics::DYNAMICS, "knee"),
        param!(dynamics::DYNAMICS, "ratio"),
        param!(dynamics::DYNAMICS, "threshold"),
    ] {
        p.modulate(param, 0.1);
    }
    p.play();
    let all: Vec<(ParamKey, f32)> = [
        param!(dynamics::DYNAMICS, "knee"),
        param!(dynamics::DYNAMICS, "ratio"),
        param!(dynamics::DYNAMICS, "threshold"),
    ]
    .into_iter()
    .map(|name| (name, p.played(name)))
    .collect();
    assert_eq!(p.live(), p.shape_at(&all));
    p.frame(LiveScope::All);
    assert_eq!(p.live(), p.shape_at(&all), "a frame draws the same");
}

/// Dynamics draws its live curve in each mode, whichever of its parameters
/// moves.
#[test]
fn dynamics_draws_its_live_curve_in_every_mode() {
    for mode in 0..5_u8 {
        let mut p = Preview::of(&dynamics::DYNAMICS);
        p.set(param!(dynamics::DYNAMICS, "mode"), f32::from(mode));
        p.modulate(param!(dynamics::DYNAMICS, "threshold"), 0.2);
        p.play();
        assert!(!p.live().is_empty(), "mode {mode}");
        assert_eq!(
            p.live(),
            p.shape_at(&[(
                param!(dynamics::DYNAMICS, "threshold"),
                p.played(param!(dynamics::DYNAMICS, "threshold"))
            )]),
            "mode {mode}"
        );
    }
}

/// A modulated Mode draws the shape of the mode the engine plays:
/// Dynamics' other curve.
#[test]
fn a_modulated_mode_draws_the_shape_of_the_played_mode() {
    let mut p = Preview::of(&dynamics::DYNAMICS);
    p.set(param!(dynamics::DYNAMICS, "threshold"), -30.0);
    p.modulate(param!(dynamics::DYNAMICS, "mode"), 0.5);
    p.play();
    let played = p.played(param!(dynamics::DYNAMICS, "mode"));
    assert_eq!(played, played.round());
    assert_ne!(played, p.node().params[p.param(param!(dynamics::DYNAMICS, "mode"))]);
    assert_eq!(p.live(), p.shape_at(&[(param!(dynamics::DYNAMICS, "mode"), played)]));
}

/// A parameter its mode hides still moves with its assignment, and draws no
/// line, because the shape does not use it: Ratio in Dynamics' Limit mode.
#[test]
fn a_hidden_parameter_draws_no_line() {
    let mut p = Preview::of(&dynamics::DYNAMICS);
    p.set(param!(dynamics::DYNAMICS, "mode"), 1.0);
    p.modulate(param!(dynamics::DYNAMICS, "ratio"), -0.5);
    p.play();
    assert!(
        p.parts
            .controller
            .modulated(p.id, p.param(param!(dynamics::DYNAMICS, "ratio")))
            .is_some()
    );
    let hidden = p.shape_at(&[(param!(dynamics::DYNAMICS, "ratio"), 1.0)])
        == p.shape_at(&[(param!(dynamics::DYNAMICS, "ratio"), 20.0)]);
    assert!(hidden, "Limit does not use Ratio");
    assert!(p.live().is_empty());
    p.set(param!(dynamics::DYNAMICS, "mode"), 0.0);
    p.play();
    assert!(!p.live().is_empty(), "the other mode does");
}

/// A sample that is no number is drawn at the bottom, as in the solid line.
#[test]
fn a_sample_that_is_no_number_is_at_the_bottom() {
    let broken: Sampler = |params, x, _| if x < 0.5 { f32::NAN } else { params[0] * 9.0 };
    let drawn = samples(broken, &[1.0], 48_000.0);
    assert_eq!(drawn[0], 0.0);
    assert_eq!(*drawn.last().unwrap(), 1.0, "and one past the top is at the top");
}

/// An app in which a Constant moves an Dynamics' Threshold, with reduced
/// motion on when `reduced` and the clock stopped. Gives the Dynamics and
/// the Constant.
fn app_with_dynamics(reduced: bool) -> (crate::App, ModuleId, ModuleId) {
    use crate::preferences::ReducedMotion;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let c = &mut app.session.controller;
    let envelope = c.add_module(&dynamics::DYNAMICS).unwrap();
    let source = c.add_module(&math::CONSTANT).unwrap();
    c.set(source, param!(math::CONSTANT, "value"), 0.5).unwrap();
    c.assign(
        source,
        output!(math::CONSTANT, "out"),
        envelope,
        param!(dynamics::DYNAMICS, "threshold"),
        -0.5,
    )
    .unwrap();
    app.commit();
    let motion = if reduced { ReducedMotion::On } else { ReducedMotion::Off };
    let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
        motion,
    )));
    (app, envelope, source)
}

/// What a Dynamics' preview shows: the solid shape and the live one.
fn shapes(app: &crate::App, envelope: ModuleId) -> (Vec<f32>, Vec<f32>) {
    let node = app.session.controller.graph().node(envelope).unwrap();
    curves_shown(&app.session.values, envelope.0, curve_widget(node.descriptor))
}

/// A Dynamics shape with these parameters at these positions, from 0 to 1,
/// and the rest at the knobs'.
fn shape_at_positions(app: &crate::App, envelope: ModuleId, set: &[(ParamKey, f32)]) -> Vec<f32> {
    let c = &app.session.controller;
    let node = c.graph().node(envelope).unwrap();
    let mut params = node.params.clone();
    for &(key, position) in set {
        let param = c.param(envelope, key).unwrap();
        params[param] = node.spec(param).unwrap().denormalize(position);
    }
    curve_at(node.descriptor, &params, c.config().sample_rate)
}

/// The position the engine plays a Dynamics' parameter at.
fn position(app: &crate::App, envelope: ModuleId, key: ParamKey) -> f32 {
    let c = &app.session.controller;
    let param = c.param(envelope, key).unwrap();
    c.modulated(envelope, param).expect("a live value")
}

/// Lights that arrive, which refresh every value.
fn lights(app: &mut crate::App) {
    let _ = app.send(crate::Message::Lights(Vec::new().into()));
}

/// With reduced motion on, the live shape moves only at 250 ms boundaries
/// under an LFO at 8 Hz, also when lights arrive between them, and shows the
/// shape there (module-faces.md, Reduced motion). Turned off, it moves with
/// the next frame, and turned on again it holds.
#[test]
fn with_reduced_motion_a_live_shape_steps_every_250_ms() {
    use crate::preferences::ReducedMotion;
    use std::time::Duration;
    let (mut app, envelope, _) = app_with_dynamics(true);
    let c = &mut app.session.controller;
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 8.0).unwrap();
    c.assign(
        lfo,
        output!(lfo::LFO, "out"),
        envelope,
        param!(dynamics::DYNAMICS, "ratio"),
        0.5,
    )
    .unwrap();
    app.commit();
    let mut seen: Vec<(u64, Vec<f32>)> = Vec::new();
    for n in 0..60_u64 {
        app.process(1_584);
        let _ = app.send(crate::Message::LiveFrame);
        lights(&mut app);
        let (_, live) = shapes(&app, envelope);
        if seen.last().is_none_or(|(_, last)| *last != live) {
            let played = [
                param!(dynamics::DYNAMICS, "threshold"),
                param!(dynamics::DYNAMICS, "ratio"),
            ]
            .map(|key| (key, position(&app, envelope, key)));
            assert_eq!(live, shape_at_positions(&app, envelope, &played), "the shape there");
            seen.push((n * 33, live));
        }
        app.clock.advance(Duration::from_millis(33));
    }
    assert!(seen.len() >= 4, "it still moves: {}", seen.len());
    for (ms, _) in &seen[1..] {
        assert!(ms % 250 < 33, "it moves only at a boundary, at {ms} ms");
    }
    let moves = |app: &mut crate::App| -> usize {
        let mut moves = 0;
        let mut last = shapes(app, envelope).1;
        for _ in 0..4 {
            app.process(1_584);
            let _ = app.send(crate::Message::LiveFrame);
            let live = shapes(app, envelope).1;
            moves += usize::from(live != last);
            last = live;
        }
        moves
    };
    let set = |app: &mut crate::App, to| {
        let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(to)));
    };
    set(&mut app, ReducedMotion::Off);
    assert!(moves(&mut app) >= 3, "full motion follows every frame");
    set(&mut app, ReducedMotion::On);
    assert!(moves(&mut app) <= 1, "held again");
}

/// With reduced motion on, what is held is the reading, not the line. The
/// engine plays a new Threshold between two boundaries and the player turns
/// Knee: the line shows the held Threshold and the new Knee, and the new
/// Threshold with the next boundary.
#[test]
fn with_reduced_motion_a_held_line_follows_the_knobs() {
    let (mut app, envelope, source) = app_with_dynamics(true);
    app.process(9_600);
    let _ = app.send(crate::Message::LiveFrame);
    let (solid, live) = shapes(&app, envelope);
    let held = position(&app, envelope, param!(dynamics::DYNAMICS, "threshold"));
    assert_eq!(
        live,
        shape_at_positions(&app, envelope, &[(param!(dynamics::DYNAMICS, "threshold"), held)])
    );

    let c = &mut app.session.controller;
    c.set(source, param!(math::CONSTANT, "value"), 0.9).unwrap();
    app.process(9_600);
    let new = position(&app, envelope, param!(dynamics::DYNAMICS, "threshold"));
    assert_ne!(new, held, "the engine plays another Threshold");
    let c = &mut app.session.controller;
    c.set(envelope, param!(dynamics::DYNAMICS, "knee"), 12.0).unwrap();
    app.refresh_values();
    let (new_solid, new_live) = shapes(&app, envelope);
    assert_ne!(new_solid, solid, "the solid line follows Knee");
    assert_ne!(new_live, live, "the dashed line follows Knee");
    assert_eq!(
        new_live,
        shape_at_positions(&app, envelope, &[(param!(dynamics::DYNAMICS, "threshold"), held)])
    );

    app.clock.advance(std::time::Duration::from_millis(250));
    let _ = app.send(crate::Message::LiveFrame);
    let stepped = shapes(&app, envelope).1;
    assert_eq!(
        stepped,
        shape_at_positions(&app, envelope, &[(param!(dynamics::DYNAMICS, "threshold"), new)])
    );
}

/// Lights that arrive between two frames do not move the steady generation
/// while only the live shape moves, so the screen reader's nodes are not
/// rebuilt for it.
#[test]
fn lights_with_a_moved_live_shape_keep_the_steady_generation() {
    let (mut app, envelope, source) = app_with_dynamics(false);
    app.process(9_600);
    lights(&mut app);
    for value in [0.2, 0.9, 0.4] {
        app.session
            .controller
            .set(source, param!(math::CONSTANT, "value"), value)
            .unwrap();
        // The Constant's own knob is a steady value, so refresh it first.
        app.refresh_values();
        let steady = app.session.values.steady_generation();
        let (_, before) = shapes(&app, envelope);
        app.process(9_600);
        lights(&mut app);
        assert_ne!(shapes(&app, envelope).1, before, "the line moved");
        assert_eq!(app.session.values.steady_generation(), steady);
    }
}

/// A module held in a slot draws its live curve on the slot's tile too,
/// from a full refresh and from a frame.
#[test]
fn a_part_in_a_slot_shows_its_live_shape_on_the_slots_tile() {
    let mut app = crate::ui_test::open_app("effect-chain.ron");
    app.show_level(&kudelma_patch::ModulePath::top(5));
    app.refresh_values();
    let c = &mut app.session.controller;
    let dynamics = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == dynamics::DYNAMICS.id)
        .unwrap()
        .0;
    let slot = app.session.hierarchy.slot_of_part(dynamics).unwrap();
    let index = curve_widget(&dynamics::DYNAMICS);
    let shown = |app: &crate::App| !curves_shown(&app.session.values, slot.0, index).1.is_empty();
    assert!(!shown(&app), "nothing modulated");
    let c = &mut app.session.controller;
    let source = c.add_module(&math::CONSTANT).unwrap();
    c.set(source, param!(math::CONSTANT, "value"), 1.0).unwrap();
    c.assign(
        source,
        output!(math::CONSTANT, "out"),
        dynamics,
        param!(dynamics::DYNAMICS, "threshold"),
        -0.3,
    )
    .unwrap();
    app.commit();
    app.process(9_600);
    app.refresh_values();
    assert!(shown(&app), "from a full refresh");
    app.session
        .controller
        .set(source, param!(math::CONSTANT, "value"), 0.5)
        .unwrap();
    app.process(9_600);
    let _ = app.send(crate::Message::LiveFrame);
    let (_, live) = shapes(&app, dynamics);
    assert!(!live.is_empty());
    assert_eq!(
        curves_shown(&app.session.values, slot.0, index).1,
        live,
        "and from a frame"
    );
}

/// The Envelope's contour face's live shape: its modulated contour, empty
/// when nothing moves it (module-faces.md, The contour form, A modulated
/// parameter).
fn contour_live(preview: &Preview) -> Vec<[f32; 2]> {
    let widgets = preview.node().descriptor.panel.widgets;
    let index = widgets.iter().position(|w| w.face_spec().is_some()).expect("a face");
    let face = preview.values.get(preview.id.0, index).and_then(|v| v.face.as_ref());
    match face.map(|face| &face.picture) {
        Some(kudelma_canvas::FacePicture::Contour(picture)) => picture.live.clone(),
        _ => panic!("a contour face"),
    }
}

/// A modulated sustain draws the contour at the level the engine plays,
/// dashed over the set one, on the set shape's axis; with nothing
/// modulated there is no dashed line (module-faces.md, The contour form,
/// A modulated parameter).
#[test]
fn a_modulated_envelope_draws_its_played_contour() {
    use kudelma_modules::env;
    let mut preview = Preview::of(&env::ENVELOPE);
    preview.play();
    assert!(contour_live(&preview).is_empty(), "nothing modulated");
    let sustain = param!(env::ENVELOPE, "sustain");
    preview.set(sustain, 0.5);
    preview.modulate(sustain, 0.25);
    preview.play();
    let live = contour_live(&preview);
    assert!(!live.is_empty(), "a dashed contour");
    // The plateau stands at the played level, above the set 0.5.
    let played = preview.played(sustain);
    assert!(played > 0.55, "the constant pushes the sustain up: {played}");
    assert!(
        live.iter().any(|p| (p[1] - played).abs() < 1e-3),
        "a point at the played sustain {played}"
    );
    // A frame keeps it while the assignment moves the value.
    preview.frame(LiveScope::All);
    assert_eq!(contour_live(&preview), live);
}

/// In the app, a frame after the engine runs puts the modulated contour on
/// the Envelope's face, as it does a preview's live shape.
#[test]
fn the_app_draws_a_modulated_envelopes_contour() {
    use kudelma_modules::env;
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let envelope = c.add_module(&env::ENVELOPE).unwrap();
    let source = c.add_module(&math::CONSTANT).unwrap();
    c.set(source, param!(math::CONSTANT, "value"), 1.0).unwrap();
    c.assign(
        source,
        output!(math::CONSTANT, "out"),
        envelope,
        param!(env::ENVELOPE, "sustain"),
        0.25,
    )
    .unwrap();
    app.commit();
    app.run_engine(4_800);
    let node = app.session.controller.graph().node(envelope).unwrap();
    let index = node
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    let face = app.session.values.get(envelope.0, index).and_then(|v| v.face.as_ref());
    let Some(kudelma_canvas::FacePicture::Contour(picture)) = face.map(|f| &f.picture) else {
        panic!("a contour face");
    };
    assert!(!picture.live.is_empty(), "a dashed contour after a run");
}

/// With reduced motion on, an Envelope's dashed contour under an LFO at
/// 8 Hz moves only at 250 ms boundaries, also when lights arrive between
/// them, like the shape preview (module-faces.md, The contour form, A
/// modulated parameter).
#[test]
fn with_reduced_motion_a_modulated_contour_steps_every_250_ms() {
    use crate::preferences::ReducedMotion;
    use kudelma_modules::env;
    use std::time::Duration;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let c = &mut app.session.controller;
    let envelope = c.add_module(&env::ENVELOPE).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 8.0).unwrap();
    c.assign(
        lfo,
        output!(lfo::LFO, "out"),
        envelope,
        param!(env::ENVELOPE, "sustain"),
        0.5,
    )
    .unwrap();
    app.commit();
    let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    let live = |app: &crate::App| -> Vec<[f32; 2]> {
        let node = app.session.controller.graph().node(envelope).unwrap();
        let index = node
            .descriptor
            .panel
            .widgets
            .iter()
            .position(|w| w.face_spec().is_some())
            .unwrap();
        let face = app.session.values.get(envelope.0, index).and_then(|v| v.face.as_ref());
        match face.map(|f| &f.picture) {
            Some(kudelma_canvas::FacePicture::Contour(picture)) => picture.live.clone(),
            _ => panic!("a contour face"),
        }
    };
    let mut seen: Vec<u64> = Vec::new();
    let mut last = live(&app);
    for n in 0..60_u64 {
        app.process(1_584);
        let _ = app.send(crate::Message::LiveFrame);
        lights(&mut app);
        let now = live(&app);
        if now != last {
            seen.push(n * 33);
            last = now;
        }
        app.clock.advance(Duration::from_millis(33));
    }
    assert!(seen.len() >= 4, "it still moves: {seen:?}");
    for ms in &seen[1..] {
        assert!(ms % 250 < 33, "it moves only at a boundary, at {ms} ms");
    }
}

/// With reduced motion on, an LFO's dashed cycle, its Amount modulated by
/// another LFO at 7 Hz, moves only at 250 ms boundaries, as a contour's does
/// (module-faces.md, The Waveform face, Reduced motion). Not 8 Hz: every
/// 250 ms would then read the same phase, and the line would hold still.
#[test]
fn with_reduced_motion_a_modulated_waveform_steps_every_250_ms() {
    use crate::preferences::ReducedMotion;
    use std::time::Duration;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let c = &mut app.session.controller;
    let shown = c.add_module(&lfo::LFO).unwrap();
    let source = c.add_module(&lfo::LFO).unwrap();
    c.set(source, param!(lfo::LFO, "rate"), 7.0).unwrap();
    c.assign(source, output!(lfo::LFO, "out"), shown, param!(lfo::LFO, "amount"), 0.5)
        .unwrap();
    app.commit();
    let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
        ReducedMotion::On,
    )));
    let live = |app: &crate::App| -> Vec<[f32; 2]> {
        let (index, _) = lfo::LFO.face().expect("a face");
        let face = app.session.values.get(shown.0, index).and_then(|v| v.face.as_ref());
        match face.map(|f| &f.picture) {
            Some(kudelma_canvas::FacePicture::Wave(picture)) => picture.live.clone(),
            _ => panic!("a waveform face"),
        }
    };
    let mut seen: Vec<u64> = Vec::new();
    let mut last = live(&app);
    for n in 0..60_u64 {
        app.process(1_584);
        let _ = app.send(crate::Message::LiveFrame);
        lights(&mut app);
        let now = live(&app);
        if now != last {
            seen.push(n * 33);
            last = now;
        }
        app.clock.advance(Duration::from_millis(33));
    }
    assert!(seen.len() >= 4, "it still moves: {seen:?}");
    for ms in &seen[1..] {
        assert!(ms % 250 < 33, "it moves only at a boundary, at {ms} ms");
    }
}

/// With Drive held near +36 dB by modulation, a Wave Shaper's cross stays
/// on the solid curve at the knobs' values, where Bias's handle is tied to
/// it, through a frame, a refresh, and the frame after: only the white
/// part follows the live curve, and a handle never follows the modulation
/// (module-faces.md, The signal form).
#[test]
fn the_cross_stays_at_the_knobs_while_drive_is_modulated() {
    use kudelma_modules::distort::shaper::SHAPER;
    let mut p = Preview::of(&SHAPER);
    p.set(param!(SHAPER, "drive"), 0.0);
    p.set(param!(SHAPER, "bias"), 0.3);
    p.modulate(param!(SHAPER, "drive"), 1.0);
    p.play();
    p.frame(LiveScope::All);
    let index = curve_widget(&SHAPER);
    let Some(kudelma_core::FaceDraw::Transfer(draw)) = SHAPER.panel.widgets[index].face_spec().map(|face| face.draws)
    else {
        panic!("a transfer face");
    };
    let set = crate::faces::transfer::cross_at(draw, &p.node().params).expect("the Wave Shaper has a cross");
    let shown = |p: &Preview| match p.values.get(p.id.0, index).and_then(|v| v.face.as_ref()) {
        Some(face) => match &face.picture {
            kudelma_canvas::FacePicture::Transfer(picture) => (picture.live.clone(), picture.cross),
            _ => panic!("a transfer face"),
        },
        None => panic!("a face value"),
    };
    let (live, cross) = shown(&p);
    assert!(!live.is_empty(), "a modulated Drive draws a live curve");
    assert_eq!(cross, Some(set), "the cross stays at the knobs' values");
    // The cross lies on the solid curve, and off the live one.
    let height = |curve: &[[f32; 2]]| {
        let pair = curve
            .windows(2)
            .find(|pair| pair[0][0] <= set[0] && set[0] <= pair[1][0])
            .expect("on the axis");
        let along = (set[0] - pair[0][0]) / (pair[1][0] - pair[0][0]);
        pair[0][1] + (pair[1][1] - pair[0][1]) * along
    };
    let solid = crate::faces::transfer::curve_points(draw, &p.node().params);
    assert!(
        (height(&solid) - set[1]).abs() < 0.02,
        "the cross is on the solid curve"
    );
    assert!(
        (height(&live) - set[1]).abs() > 0.05,
        "the live curve stands apart from the cross"
    );
    p.refresh();
    assert_eq!(shown(&p).1, Some(set), "a refresh keeps the cross where it is");
    p.frame(LiveScope::All);
    assert_eq!(shown(&p), (live, Some(set)), "the frame after it moves nothing");
}
