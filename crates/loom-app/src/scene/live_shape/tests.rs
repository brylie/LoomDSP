//! Tests for a shape preview's live shape.

use super::*;
use crate::scene::{LiveScope, update_live_values, update_panel_values};
use loom_canvas::{PanelValues, WidgetValue};
use loom_core::{AssignmentId, EngineConfig, EngineParts, WidgetKind};
use loom_patch::Hierarchy;
use std::collections::{BTreeMap, BTreeSet};

/// An engine, its panel values, and a module with a shape preview.
struct Preview {
    parts: EngineParts,
    values: PanelValues,
    id: ModuleId,
}

impl Preview {
    /// One module of `kind`, with nothing modulated.
    fn of(kind: &str) -> Self {
        Self::with(kind, EngineConfig::default())
    }

    /// [`Preview::of`] on an engine with `config`.
    fn with(kind: &str, config: EngineConfig) -> Self {
        let mut registry = loom_core::Registry::new();
        loom_modules::register_all(&mut registry).unwrap();
        loom_modules::test_modules::register(&mut registry).unwrap();
        let mut parts = loom_core::create_engine(std::sync::Arc::new(registry), config);
        let id = parts.controller.add_module(kind).unwrap();
        Self {
            parts,
            values: PanelValues::new(),
            id,
        }
    }

    /// Moves `param` by `depth` of its travel, from a Constant at 1.
    fn modulate(&mut self, param: &str, depth: f32) -> AssignmentId {
        let c = &mut self.parts.controller;
        let source = c.add_module("loom.math.constant").unwrap();
        c.set_param_named(source, "value", 1.0).unwrap();
        c.add_assignment_named(source, "out", self.id, param, depth).unwrap()
    }

    /// Sets the module's `param`.
    fn set(&mut self, param: &str, value: f32) {
        self.parts.controller.set_param_named(self.id, param, value).unwrap();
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
        );
    }

    /// The module in the graph.
    fn node(&self) -> &Node {
        self.parts.controller.graph().node(self.id).unwrap()
    }

    /// The index of a parameter.
    fn param(&self, name: &str) -> usize {
        self.node().descriptor.param_index(name).unwrap()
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

    /// What the preview shows.
    fn shown(&self) -> &WidgetValue {
        self.values.get(self.id.0, self.preview().0).unwrap()
    }

    /// The shape with these parameters at these values and the rest at the
    /// knobs'.
    fn shape_at(&self, set: &[(&str, f32)]) -> Vec<f32> {
        let mut params = self.node().params.clone();
        for &(name, value) in set {
            params[self.param(name)] = value;
        }
        samples(self.preview().1, &params, self.parts.controller.config().sample_rate)
    }

    /// The value the engine plays a parameter at.
    fn played(&self, name: &str) -> f32 {
        let param = self.param(name);
        let position = self.parts.controller.modulated(self.id, param).expect("a live value");
        self.node().spec(param).unwrap().denormalize(position)
    }
}

/// The live shape is the preview's sampler at the values the engine plays,
/// and the solid one stays at the knobs.
#[test]
fn the_live_shape_is_the_sampler_at_the_played_values() {
    let mut p = Preview::of("loom.env.envelope");
    p.modulate("sustain", -0.5);
    p.modulate("decay", 0.2);
    p.play();
    let played = [("sustain", p.played("sustain")), ("decay", p.played("decay"))];
    assert_eq!(p.shown().shape, p.shape_at(&[]));
    assert_eq!(p.shown().live_shape, p.shape_at(&played));
    assert_ne!(p.shown().live_shape, p.shown().shape);
}

/// A live position maps back through its own parameter: a logarithmic one
/// to its value, a whole number and a choice to the nearest one. A choice
/// with no control on the tile moves the shape too.
#[test]
fn a_live_position_maps_back_and_rounds() {
    let mut p = Preview::of("test.shape");
    p.modulate("cutoff", 0.21);
    p.modulate("steps", 0.33);
    p.modulate("choice", 0.4);
    p.play();
    let live = &p.shown().live_shape;
    let cutoff = p.played("cutoff") / 20_000.0;
    assert!(cutoff > 0.1, "the cutoff moved: {cutoff}");
    assert_eq!(live[0], cutoff);
    assert_eq!(live[40], 0.5, "2 and 3.3 steps more is 5 steps");
    assert_eq!(live[80], 0.5, "0 and 0.8 of a choice more is the second");
    assert_eq!(live[120], 0.5, "not moved");
}

/// A parameter the shape does not use draws no dashed line: LFO's Rate does
/// not change its cycle, and its Shape does.
#[test]
fn a_parameter_the_shape_does_not_use_draws_no_line() {
    let mut p = Preview::of("loom.mod.lfo");
    p.modulate("rate", 0.5);
    p.play();
    assert!(p.parts.controller.modulated(p.id, p.param("rate")).is_some());
    assert!(p.shown().live_shape.is_empty());
    p.modulate("shape", 0.5);
    p.play();
    assert!(!p.shown().live_shape.is_empty());
}

/// Nothing is drawn before the engine has run, while every assignment is
/// off, or after the last is removed. Each is seen at once by a full
/// refresh.
#[test]
fn no_line_without_a_live_value() {
    let mut p = Preview::of("loom.env.envelope");
    let id = p.modulate("sustain", -0.5);
    p.parts.controller.commit().unwrap();
    p.refresh();
    assert!(p.shown().live_shape.is_empty(), "the engine has not run");
    p.play();
    assert!(!p.shown().live_shape.is_empty());
    p.parts.controller.set_assignment_enabled(id, false).unwrap();
    p.refresh();
    assert!(p.shown().live_shape.is_empty(), "off");
    p.parts.controller.set_assignment_enabled(id, true).unwrap();
    p.play();
    assert!(!p.shown().live_shape.is_empty());
    p.parts.controller.remove_assignment(id).unwrap();
    p.play();
    assert!(p.shown().live_shape.is_empty(), "removed");
}

/// A modulated parameter with no cell in the table of live values counts at
/// its knob's value. When none has a cell there is no line.
#[test]
fn a_parameter_with_no_cell_keeps_its_knobs_value() {
    let with_cells = |max_live_values| {
        let mut p = Preview::with(
            "loom.env.envelope",
            EngineConfig {
                max_live_values,
                ..EngineConfig::default()
            },
        );
        p.modulate("decay", 0.3);
        p.modulate("sustain", -0.5);
        p.play();
        p
    };
    let p = with_cells(1);
    let have: Vec<&str> = ["decay", "sustain"]
        .into_iter()
        .filter(|name| p.parts.controller.modulated(p.id, p.param(name)).is_some())
        .collect();
    assert_eq!(have.len(), 1, "one cell");
    assert_eq!(p.shown().live_shape, p.shape_at(&[(have[0], p.played(have[0]))]));
    let p = with_cells(0);
    assert!(p.shown().live_shape.is_empty());
}

/// A line less than a tenth of a pixel from the solid one everywhere is not
/// drawn, and one a little farther is.
#[test]
fn a_line_too_close_to_see_is_not_drawn() {
    for (depth, drawn) in [(0.001, false), (0.01, true)] {
        let mut p = Preview::of("test.shape");
        p.modulate("level", depth);
        p.play();
        assert_eq!(!p.shown().live_shape.is_empty(), drawn, "at depth {depth}");
    }
}

/// A frame moves the line as a live value, only when it changed, and leaves
/// everything else the preview shows. The same value again moves nothing.
#[test]
fn a_frame_moves_only_the_live_shape() {
    let mut p = Preview::of("test.shape");
    let source = {
        p.modulate("level", -0.4);
        let c = &p.parts.controller;
        c.graph().assignments().next().unwrap().1.source.module
    };
    p.play();
    let before = p.shown().clone();
    let (generation, steady) = (p.values.generation(), p.values.steady_generation());
    p.frame(LiveScope::All);
    assert_eq!(p.values.generation(), generation, "a still value moves nothing");
    p.parts.controller.set_param_named(source, "value", 0.5).unwrap();
    let (mut left, mut right) = ([0.0; 480], [0.0; 480]);
    for _ in 0..20 {
        p.parts.engine.process(&mut left, &mut right);
    }
    let live = p.values.live_generation();
    p.frame(LiveScope::All);
    assert_ne!(p.shown().live_shape, before.live_shape);
    assert_eq!(p.shown().live_shape, p.shape_at(&[("level", p.played("level"))]));
    assert_eq!(p.shown().shape, before.shape);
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
    static COUNTED: loom_core::ModuleDescriptor = loom_core::ModuleDescriptor {
        id: "test.counted",
        panel: loom_core::Panel::new(12, 8, &[loom_core::Widget::shape(0, 0, 12, "out", "Shape", counting)]),
        ..loom_modules::test_modules::SHAPE
    };
    let mut registry = loom_core::Registry::new();
    loom_modules::register_all(&mut registry).unwrap();
    registry.register(&COUNTED).unwrap();
    let mut parts = loom_core::create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let id = parts.controller.add_module("test.counted").unwrap();
    let mut p = Preview {
        parts,
        values: PanelValues::new(),
        id,
    };
    p.modulate("level", -0.4);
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
    let mut p = Preview::of("loom.env.envelope");
    for param in ["attack", "decay", "sustain", "release", "curve"] {
        p.modulate(param, 0.1);
    }
    p.play();
    let all: Vec<(&str, f32)> = ["attack", "decay", "sustain", "release", "curve"]
        .into_iter()
        .map(|name| (name, p.played(name)))
        .collect();
    assert_eq!(p.shown().live_shape, p.shape_at(&all));
    p.frame(LiveScope::All);
    assert_eq!(p.shown().live_shape, p.shape_at(&all), "a frame draws the same");
}

/// Dynamics draws its live curve in each mode, whichever of its parameters
/// moves.
#[test]
fn dynamics_draws_its_live_curve_in_every_mode() {
    for mode in 0..5_u8 {
        let mut p = Preview::of("loom.dyn.dynamics");
        p.set("mode", f32::from(mode));
        p.modulate("threshold", 0.2);
        p.play();
        assert!(!p.shown().live_shape.is_empty(), "mode {mode}");
        assert_eq!(
            p.shown().live_shape,
            p.shape_at(&[("threshold", p.played("threshold"))]),
            "mode {mode}"
        );
    }
}

/// A modulated Mode draws the shape of the mode the engine plays: Envelope's
/// AD, and Dynamics' other curve.
#[test]
fn a_modulated_mode_draws_the_shape_of_the_played_mode() {
    let mut p = Preview::of("loom.env.envelope");
    let base = p.node().params[p.param("mode")];
    // Depth is a share of the whole range, ADSR to AR, so a half reaches
    // the next mode.
    p.modulate("mode", if base > 0.5 { -0.5 } else { 0.5 });
    p.play();
    let played = p.played("mode");
    assert_ne!(played, base, "the other mode");
    assert_eq!(p.shown().live_shape, p.shape_at(&[("mode", 1.0 - base)]));

    let mut p = Preview::of("loom.dyn.dynamics");
    p.set("threshold", -30.0);
    p.modulate("mode", 0.5);
    p.play();
    let played = p.played("mode");
    assert_eq!(played, played.round());
    assert_ne!(played, p.node().params[p.param("mode")]);
    assert_eq!(p.shown().live_shape, p.shape_at(&[("mode", played)]));
}

/// A parameter its mode hides still moves with its assignment, and draws no
/// line, because the shape does not use it: Sustain in Envelope's AD mode.
#[test]
fn a_hidden_parameter_draws_no_line() {
    let mut p = Preview::of("loom.env.envelope");
    let mode = 1.0;
    p.set("mode", mode);
    p.modulate("sustain", -0.5);
    p.play();
    assert!(p.parts.controller.modulated(p.id, p.param("sustain")).is_some());
    let hidden = p.shape_at(&[("sustain", 0.0)]) == p.shape_at(&[("sustain", 1.0)]);
    assert!(hidden, "this mode does not use Sustain");
    assert!(p.shown().live_shape.is_empty());
    p.set("mode", 1.0 - mode);
    p.play();
    assert!(!p.shown().live_shape.is_empty(), "the other mode does");
}

/// A sample that is no number is drawn at the bottom, as in the solid line.
#[test]
fn a_sample_that_is_no_number_is_at_the_bottom() {
    let broken: Sampler = |params, x, _| if x < 0.5 { f32::NAN } else { params[0] * 9.0 };
    let drawn = samples(broken, &[1.0], 48_000.0);
    assert_eq!(drawn[0], 0.0);
    assert_eq!(*drawn.last().unwrap(), 1.0, "and one past the top is at the top");
}

/// An app in which a Constant moves an Envelope's Sustain, with reduced
/// motion on when `reduced` and the clock stopped. Gives the Envelope and
/// the Constant.
fn app_with_envelope(reduced: bool) -> (crate::App, ModuleId, ModuleId) {
    use crate::preferences::ReducedMotion;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let c = &mut app.session.controller;
    let envelope = c.add_module("loom.env.envelope").unwrap();
    let source = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(source, "value", 0.5).unwrap();
    c.add_assignment_named(source, "out", envelope, "sustain", -0.5)
        .unwrap();
    app.commit();
    let motion = if reduced { ReducedMotion::On } else { ReducedMotion::Off };
    let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
        motion,
    )));
    (app, envelope, source)
}

/// What an Envelope's preview shows: the solid shape and the live one.
fn shapes(app: &crate::App, envelope: ModuleId) -> (Vec<f32>, Vec<f32>) {
    let node = app.session.controller.graph().node(envelope).unwrap();
    let widgets = node.descriptor.panel.widgets;
    let index = widgets
        .iter()
        .position(|w| matches!(w.kind, WidgetKind::Shape { .. }))
        .unwrap();
    let value = app.session.values.get(envelope.0, index).unwrap();
    (value.shape.clone(), value.live_shape.clone())
}

/// An Envelope's shape with these parameters at these positions, from 0 to 1,
/// and the rest at the knobs'.
fn shape_at_positions(app: &crate::App, envelope: ModuleId, set: &[(&str, f32)]) -> Vec<f32> {
    let c = &app.session.controller;
    let node = c.graph().node(envelope).unwrap();
    let mut params = node.params.clone();
    for &(name, position) in set {
        let param = node.descriptor.param_index(name).unwrap();
        params[param] = node.spec(param).unwrap().denormalize(position);
    }
    let sampler = node
        .descriptor
        .panel
        .widgets
        .iter()
        .find_map(|w| match w.kind {
            WidgetKind::Shape { sample, .. } => Some(sample),
            _ => None,
        })
        .unwrap();
    samples(sampler, &params, c.config().sample_rate)
}

/// The position the engine plays an Envelope's parameter at.
fn position(app: &crate::App, envelope: ModuleId, name: &str) -> f32 {
    let c = &app.session.controller;
    let param = c.graph().node(envelope).unwrap().descriptor.param_index(name).unwrap();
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
    let (mut app, envelope, _) = app_with_envelope(true);
    let c = &mut app.session.controller;
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "rate", 8.0).unwrap();
    c.add_assignment_named(lfo, "out", envelope, "decay", 0.5).unwrap();
    app.commit();
    let mut seen: Vec<(u64, Vec<f32>)> = Vec::new();
    for n in 0..60_u64 {
        app.process(1_584);
        let _ = app.send(crate::Message::LiveFrame);
        lights(&mut app);
        let (_, live) = shapes(&app, envelope);
        if seen.last().is_none_or(|(_, last)| *last != live) {
            let played = ["sustain", "decay"].map(|name| (name, position(&app, envelope, name)));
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
/// engine plays a new Sustain between two boundaries and the player turns
/// Attack: the line shows the held Sustain and the new Attack, and the new
/// Sustain with the next boundary.
#[test]
fn with_reduced_motion_a_held_line_follows_the_knobs() {
    let (mut app, envelope, source) = app_with_envelope(true);
    app.process(9_600);
    let _ = app.send(crate::Message::LiveFrame);
    let (solid, live) = shapes(&app, envelope);
    let held = position(&app, envelope, "sustain");
    assert_eq!(live, shape_at_positions(&app, envelope, &[("sustain", held)]));

    let c = &mut app.session.controller;
    c.set_param_named(source, "value", 0.9).unwrap();
    app.process(9_600);
    let new = position(&app, envelope, "sustain");
    assert_ne!(new, held, "the engine plays another Sustain");
    let c = &mut app.session.controller;
    c.set_param_named(envelope, "attack", 1.5).unwrap();
    app.refresh_values();
    let (new_solid, new_live) = shapes(&app, envelope);
    assert_ne!(new_solid, solid, "the solid line follows Attack");
    assert_ne!(new_live, live, "the dashed line follows Attack");
    assert_eq!(new_live, shape_at_positions(&app, envelope, &[("sustain", held)]));

    app.clock.advance(std::time::Duration::from_millis(250));
    let _ = app.send(crate::Message::LiveFrame);
    let stepped = shapes(&app, envelope).1;
    assert_eq!(stepped, shape_at_positions(&app, envelope, &[("sustain", new)]));
}

/// Lights that arrive between two frames do not move the steady generation
/// while only the live shape moves, so the screen reader's nodes are not
/// rebuilt for it.
#[test]
fn lights_with_a_moved_live_shape_keep_the_steady_generation() {
    let (mut app, envelope, source) = app_with_envelope(false);
    app.process(9_600);
    lights(&mut app);
    for value in [0.2, 0.9, 0.4] {
        app.session.controller.set_param_named(source, "value", value).unwrap();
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

/// The snapshot says when a preview draws its live shape, and a module held
/// in a slot draws it on the slot's tile too.
#[test]
fn a_part_in_a_slot_shows_its_live_shape_on_the_slots_tile() {
    let mut app = crate::ui_test::open_app("effect-chain.ron");
    app.show_level(&loom_patch::ModulePath::top(5));
    let shown = |app: &crate::App| -> Vec<bool> {
        app.ui_snapshot()
            .tiles
            .iter()
            .find(|tile| tile.title == "Effect 2")
            .expect("the Dynamics' slot")
            .widgets
            .iter()
            .filter(|w| w.kind == "shape")
            .map(|w| w.live_shape)
            .collect()
    };
    app.refresh_values();
    assert_eq!(shown(&app), [false]);
    let c = &mut app.session.controller;
    let dynamics = c
        .graph()
        .nodes()
        .find(|(_, node)| node.descriptor.id == "loom.dyn.dynamics")
        .unwrap()
        .0;
    let source = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(source, "value", 1.0).unwrap();
    c.add_assignment_named(source, "out", dynamics, "threshold", -0.3)
        .unwrap();
    app.commit();
    app.process(9_600);
    app.refresh_values();
    assert_eq!(shown(&app), [true], "from a full refresh");
    let slot = app.session.hierarchy.slot_of_part(dynamics).unwrap();
    app.session.controller.set_param_named(source, "value", 0.5).unwrap();
    app.process(9_600);
    let _ = app.send(crate::Message::LiveFrame);
    let (_, live) = shapes(&app, dynamics);
    let index = app.session.controller.graph().node(dynamics).unwrap();
    let index = index
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| matches!(w.kind, WidgetKind::Shape { .. }))
        .unwrap();
    assert!(!live.is_empty());
    assert_eq!(
        app.session.values.get(slot.0, index).unwrap().live_shape,
        live,
        "and from a frame"
    );
}
