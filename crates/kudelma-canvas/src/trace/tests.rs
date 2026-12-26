use super::*;
use crate::scene::{ModuleView, PanelView, WidgetView};

fn scope_scene() -> Scene {
    let module = ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: 7,
        title: "Scope".into(),
        hover: crate::scene::HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::ORIGIN,
        inputs: vec![],
        outputs: vec![],
        panel: PanelView {
            width: 9,
            height: 5,
            widgets: vec![WidgetView {
                kind: WidgetViewKind::Scope {
                    signal: kudelma_style::SignalRole::Audio,
                },
                x: 0,
                y: 0,
                label: String::new(),
                hover: crate::scene::HoverText::default(),
                hidden: false,
                exposed: false,
                inert: false,
                unused: None,
                given_size: None,
                takes_modulation: false,
                level: false,
                joined: None,
            }],
            ..PanelView::default()
        },
    };
    Scene::new(vec![module], vec![])
}

/// Setting the same trace again keeps the generation, so nothing
/// redraws. A new trace, or one taken away, changes it.
#[test]
fn the_generation_changes_only_with_the_traces() {
    let mut traces = ScopeTraces::new();
    let trace = Trace {
        points: vec![[0.0, 0.0], [1.0, 0.5]],
        second: Vec::new(),
        level: 0.5,
        ..Default::default()
    };
    traces.set(7, 0, trace.clone());
    let generation = traces.generation();
    traces.set(7, 0, trace.clone());
    assert_eq!(traces.generation(), generation);
    traces.retain(|_, _| true);
    assert_eq!(traces.generation(), generation);
    traces.retain(|_, _| false);
    assert_ne!(traces.generation(), generation);
    assert!(traces.get(7, 0).is_none());
}

/// An all-NaN trace draws two crossing strokes at both detail levels.
#[test]
fn invalid_windows_draw_a_cross() {
    let scene = scope_scene();
    let mut traces = ScopeTraces::new();
    traces.set(
        7,
        0,
        Trace {
            invalid: true,
            ..Default::default()
        },
    );
    for full in [true, false] {
        let geometry = TraceGeometry::build(
            &scene,
            &traces,
            &crate::budget::MovingFaces::default(),
            None,
            if full { crate::Steps::default() } else { REDUCED },
            &kudelma_style::DARK,
        );
        let [first, second] = geometry.segments.as_slice() else {
            panic!("expected two strokes")
        };
        let (a, b) = first.ends();
        let (c, d) = second.ends();
        assert!(a.x < b.x && a.y < b.y);
        assert_eq!((a.x, a.y, b.x, b.y), (c.x, d.y, d.x, c.y));
    }
}

/// Close up, the points become pieces in the frame, top at 1 and
/// bottom at -1. At the Reduced step, one flat line at the centre.
#[test]
fn traces_fill_the_frame_close_up_and_flatten_further_out() {
    let scene = scope_scene();
    let module = &scene.modules()[0];
    let area = trace_area(module.widget_bounds(0).unwrap());
    let mut traces = ScopeTraces::new();
    traces.set(
        7,
        0,
        Trace {
            points: vec![[0.0, -1.0], [0.5, 1.0], [1.0, 3.0]],
            second: Vec::new(),
            level: 0.25,
            ..Default::default()
        },
    );
    let style = kudelma_style::DARK;
    let close = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        crate::Steps::default(),
        &style,
    );
    assert_eq!(close.segments.len(), 2);
    let (a, b) = close.segments[0].ends();
    assert_eq!(a, Point::new(area.x, area.y + area.height));
    assert_eq!(b, Point::new(area.center_x(), area.y));
    // Clamped to the top.
    assert_eq!(close.segments[1].ends().1, Point::new(area.x + area.width, area.y));
    assert_eq!(
        close.key,
        crate::gpu::BuildKey::new(
            scene.generation(),
            traces.generation(),
            crate::Steps::default(),
            style.fingerprint()
        )
    );

    let middle = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        REDUCED,
        &style,
    );
    assert_eq!(middle.segments.len(), 1);
    let (a, b) = middle.segments[0].ends();
    assert_eq!((a.y, b.y), (area.center_y(), area.center_y()));
    assert_eq!((a.x, b.x), (area.x, area.x + area.width));

    // A silent scope draws no flat line.
    traces.set(7, 0, Trace::default());
    assert!(
        TraceGeometry::build(
            &scene,
            &traces,
            &crate::budget::MovingFaces::default(),
            None,
            REDUCED,
            &style
        )
        .segments
        .is_empty()
    );
}

/// A scene with one tile holding only a level history.
fn history_scene() -> Scene {
    let panel = PanelView {
        width: 9,
        height: 6,
        widgets: vec![WidgetView {
            kind: WidgetViewKind::LevelHistory,
            x: 0,
            y: 0,
            label: String::new(),
            hover: Default::default(),
            hidden: false,
            exposed: false,
            inert: false,
            unused: None,
            given_size: None,
            takes_modulation: false,
            level: false,
            joined: None,
        }],
        ..PanelView::default()
    };
    let mut scene = scope_scene();
    let mut module = scene.modules()[0].clone();
    module.panel = panel;
    scene = Scene::new(vec![module], Vec::new());
    scene
}

/// A level history's RMS is flat columns in their own buffer, with its peak
/// a line drawn only close up (panel-widgets.md, Level history).
#[test]
fn a_level_history_fills_its_columns() {
    let scene = history_scene();
    let mut traces = ScopeTraces::new();
    traces.set(
        7,
        0,
        Trace {
            points: vec![[0.0, -1.0], [0.5, 0.0], [0.99, 1.0]],
            second: vec![[0.0, 0.5], [0.5, 0.5], [0.99, 1.0]],
            level: 0.0,
            ..Default::default()
        },
    );
    let style = kudelma_style::DARK;
    let close = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        crate::Steps::default(),
        &style,
    );
    assert_eq!(close.fills.len(), 2, "a column at the floor draws nothing");
    assert_eq!(close.segments.len(), 2, "the peak line");
    let middle = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        REDUCED,
        &style,
    );
    assert_eq!(middle.fills.len(), 2, "the RMS shape stays");
    assert!(middle.segments.is_empty(), "no peak at the Reduced step");
}

/// A spectrum draws its line at both zooms, and its grid and hold only close up
/// (panel-widgets.md, Spectrum).
#[test]
fn a_spectrum_has_a_grid_only_close_up() {
    let mut scene_module = history_scene().modules()[0].clone();
    scene_module.panel.widgets[0].kind = WidgetViewKind::Spectrum;
    let scene = Scene::new(vec![scene_module], Vec::new());
    let mut traces = ScopeTraces::new();
    traces.set(
        7,
        0,
        Trace {
            points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 0.0]],
            second: vec![[0.0, 0.5], [1.0, 0.5]],
            level: 0.0,
            ..Default::default()
        },
    );
    let style = kudelma_style::DARK;
    let close = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        crate::Steps::default(),
        &style,
    );
    assert_eq!(close.segments.len(), 3 + 1 + 2, "grid, hold, and line");
    let middle = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        REDUCED,
        &style,
    );
    assert_eq!(middle.segments.len(), 2, "the line only");
}

/// An XY scope fades its older points, and at the Reduced step the one point the
/// app sends is drawn as a dot (panel-widgets.md, XY scope).
#[test]
fn an_xy_scope_fades_and_has_a_dot_at_the_reduced_step() {
    let mut scene_module = history_scene().modules()[0].clone();
    scene_module.panel.widgets[0].kind = WidgetViewKind::XyScope {
        signal: kudelma_style::SignalRole::Modulation,
    };
    let scene = Scene::new(vec![scene_module], Vec::new());
    let style = kudelma_style::DARK;
    let mut traces = ScopeTraces::new();
    traces.set(
        7,
        0,
        Trace {
            points: vec![[0.0, 0.0], [0.5, 0.5], [1.0, 0.0], [0.5, -0.5]],
            ..Trace::default()
        },
    );
    let close = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        crate::Steps::default(),
        &style,
    );
    assert_eq!(close.segments.len(), 3);
    assert_ne!(close.segments[0], close.segments[2]);
    let role = kudelma_style::SignalRole::Modulation;
    let newest = kudelma_ui::paint::packed(style.trace_fade(role, 1.0));
    assert_eq!(close.segments[2].colour(), newest, "the path has its signal's colour");
    traces.set(
        7,
        0,
        Trace {
            points: vec![[0.5, 0.5]],
            ..Trace::default()
        },
    );
    let middle = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        REDUCED,
        &style,
    );
    assert_eq!(middle.segments.len(), 1);
    let (from, to) = middle.segments[0].ends();
    assert_eq!(from, to, "a dot");
    let colour = kudelma_ui::paint::packed(style.signal(role));
    assert_eq!(middle.segments[0].colour(), colour, "the point has its signal's colour");
}

/// An XY scope in dot mode draws each point as a dot, the newest
/// brightest, and one dot for a run of the same point (panel-widgets.md, XY
/// scope, Dots).
#[test]
fn an_xy_scope_in_dot_mode_draws_dots() {
    let mut scene_module = history_scene().modules()[0].clone();
    scene_module.panel.widgets[0].kind = WidgetViewKind::XyScope {
        signal: kudelma_style::SignalRole::Modulation,
    };
    let scene = Scene::new(vec![scene_module], Vec::new());
    let style = kudelma_style::DARK;
    let mut traces = ScopeTraces::new();
    traces.set(
        7,
        0,
        Trace {
            points: vec![[0.0, 0.0], [0.0, 0.0], [0.5, 0.5], [1.0, 0.0], [1.0, 0.0]],
            dots: true,
            ..Trace::default()
        },
    );
    let geometry = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        crate::Steps::default(),
        &style,
    );
    assert_eq!(geometry.segments.len(), 3);
    for segment in &geometry.segments {
        let (from, to) = segment.ends();
        assert_eq!(from, to, "a dot");
        assert_eq!(segment.width(), style.canvas.trace.xy_dot);
    }
    assert_ne!(
        geometry.segments[0].colour(),
        geometry.segments[2].colour(),
        "older dots fade"
    );
    // A run's one dot has the age of the run's first point: the fourth of five.
    let fadest = style.canvas.trace.xy_fadest;
    let age = fadest + (1.0 - fadest) * 0.75;
    let newest = style.trace_fade(kudelma_style::SignalRole::Modulation, age);
    assert_eq!(
        geometry.segments[2].colour(),
        kudelma_ui::paint::packed(newest),
        "the dots have their signal's colour"
    );
}

/// A grown XY scope stays square and centred, so a circle stays a circle, and
/// its trace is drawn inside that square (panel-widgets.md, XY scope).
#[test]
fn an_xy_scope_stays_square_when_it_grows() {
    let xy = |rect| {
        trace_draw_area(
            rect,
            &WidgetViewKind::XyScope {
                signal: kudelma_style::SignalRole::Audio,
            },
            false,
        )
    };
    let wide = xy(Rect::new(Point::new(10.0, 20.0), Size::new(400.0, 100.0)));
    assert_eq!(wide.width, wide.height);
    assert_eq!(wide.center(), Point::new(210.0, 70.0));
    assert_eq!(
        wide.height,
        trace_area(Rect::new(Point::new(10.0, 20.0), Size::new(400.0, 100.0))).height
    );
    let tall = xy(Rect::new(Point::ORIGIN, Size::new(100.0, 400.0)));
    assert_eq!(tall.width, tall.height);
    assert_eq!(tall.center(), Point::new(50.0, 200.0));

    let mut module = history_scene().modules()[0].clone();
    module.panel.widgets[0].kind = WidgetViewKind::XyScope {
        signal: kudelma_style::SignalRole::Audio,
    };
    module.size = Some((60, 20));
    let rect = module.widget_bounds(0).unwrap();
    assert!(rect.width > rect.height, "the widget itself is wide");
    let area = xy(rect);
    let scene = Scene::new(vec![module], Vec::new());
    let mut traces = ScopeTraces::new();
    traces.set(
        7,
        0,
        Trace {
            points: vec![[0.0, -1.0], [1.0, 1.0]],
            ..Trace::default()
        },
    );
    let drawn = TraceGeometry::build(
        &scene,
        &traces,
        &crate::budget::MovingFaces::default(),
        None,
        crate::Steps::default(),
        &kudelma_style::DARK,
    );
    let (from, to) = drawn.segments[0].ends();
    assert_eq!(from, Point::new(area.x, area.y + area.height));
    assert_eq!(to, Point::new(area.x + area.width, area.y));
}

/// Every tile at the Reduced step: traces draw their simple form.
const REDUCED: crate::Steps = crate::Steps {
    zoom: crate::Detail::Reduced,
    full: None,
    reduced_motion: false,
};

/// A scope's line takes the colour of the signal it shows, at both steps,
/// and never the light's green (panels.md, Drawing the scope trace).
#[test]
fn a_scope_takes_the_colour_of_the_signal_it_shows() {
    use kudelma_ui::paint::packed;
    let style = kudelma_style::DARK;
    let mut module = scope_scene().modules()[0].clone();
    for role in [kudelma_style::SignalRole::Audio, kudelma_style::SignalRole::Modulation] {
        module.panel.widgets[0].kind = WidgetViewKind::Scope { signal: role };
        let scene = Scene::new(vec![module.clone()], vec![]);
        let mut traces = ScopeTraces::new();
        let trace = Trace {
            points: vec![[0.0, -1.0], [1.0, 1.0]],
            level: 1.0,
            ..Default::default()
        };
        traces.set(7, 0, trace);
        let colours = [style.signal(role), style.signal_level(role, 1.0)];
        for (steps, colour) in [crate::Steps::default(), REDUCED].into_iter().zip(colours) {
            let moving = crate::budget::MovingFaces::default();
            let built = TraceGeometry::build(&scene, &traces, &moving, None, steps, &style);
            assert_eq!(built.segments.len(), 1);
            assert_eq!(built.segments[0].colour(), packed(colour), "{role:?}");
        }
    }
}

/// One display of each kind that shows a still snapshot, in `rect`.
fn snapshot_kinds() -> [WidgetViewKind; 5] {
    let face = crate::face::FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 11,
        height: 6,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: true,
        bars_below: 0,
        name: "Spectrum response curve".into(),
    };
    [
        WidgetViewKind::Scope {
            signal: kudelma_style::SignalRole::Audio,
        },
        WidgetViewKind::LevelHistory,
        WidgetViewKind::Spectrum,
        WidgetViewKind::XyScope {
            signal: kudelma_style::SignalRole::Audio,
        },
        WidgetViewKind::Face(Box::new(face)),
    ]
}

/// A scene with one display of `kind`, grown to `size`, and its rectangle.
fn display_scene(kind: WidgetViewKind, size: (u8, u8)) -> (Scene, Rect) {
    let mut module = history_scene().modules()[0].clone();
    module.panel.widgets[0].kind = kind;
    module.size = Some(size);
    let rect = module.widget_bounds(0).unwrap();
    (Scene::new(vec![module], Vec::new()), rect)
}

/// Every tile at Full, with motion reduced.
const STILL: crate::Steps = crate::Steps {
    zoom: crate::Detail::Full,
    full: None,
    reduced_motion: true,
};

/// With motion reduced, each of the five displays keeps a row under its
/// picture for "1 s ago", at its own size and grown: no point of the trace,
/// its line's width counted, reaches the row, the zero line is in the middle
/// of what is left, and the XY square fits in it (module-faces.md, Reduced
/// motion, The age row).
#[test]
fn an_age_has_a_row_of_its_own_under_the_picture() {
    for size in [(9, 6), (30, 8), (12, 30)] {
        for kind in snapshot_kinds() {
            let name = format!("{kind:?} at {size:?}");
            let (scene, rect) = display_scene(kind.clone(), size);
            let whole = match &kind {
                WidgetViewKind::Face(face) => crate::face::FaceLayout::new(rect, face).plot,
                _ => trace_area(rect),
            };
            let row = whole.y + whole.height - AGE_ROW;
            let mut traces = ScopeTraces::new();
            traces.set(
                7,
                0,
                Trace {
                    points: vec![[0.0, -1.0], [0.5, 1.0], [1.0, -1.0]],
                    second: vec![[0.0, -1.0], [1.0, -1.0]],
                    ..Trace::default()
                },
            );
            let drawn = TraceGeometry::build(
                &scene,
                &traces,
                &crate::budget::MovingFaces::default(),
                None,
                STILL,
                &kudelma_style::DARK,
            );
            let text_top = row + crate::face::CORNER_PAD;
            for segment in &drawn.segments {
                let (from, to) = segment.ends();
                let lowest = from.y.max(to.y) + segment.width() * 0.5;
                assert!(lowest <= text_top, "{name}: {lowest} reaches the age at {text_top}");
            }
            for fill in &drawn.fills {
                let [_, y, _, height] = fill.rect();
                assert!(y + height <= row + 0.01, "{name}: a column reaches the row");
            }
            let area = trace_draw_area(rect, &kind, true);
            assert!(area.y + area.height <= row + 0.01, "{name}: {area:?}");
            assert!(area.height >= 0.5 * whole.height.min(area.width), "{name}: {area:?}");
            if matches!(kind, WidgetViewKind::XyScope { .. }) {
                assert!((area.width - area.height).abs() < 1e-3, "{name}: {area:?}");
            }
            let values = crate::PanelValues::new();
            let controls = crate::controls::ControlGeometry::build(&scene, &values, STILL, &kudelma_style::DARK);
            if matches!(kind, WidgetViewKind::Scope { .. } | WidgetViewKind::XyScope { .. }) {
                let zero = kudelma_style::DARK.canvas.controls.zero_line;
                let middle = area.center_y() - zero / 2.0;
                assert!(
                    controls.shapes.iter().any(|shape| {
                        let [_, y, _, height] = shape.rect();
                        height == zero && (y - middle).abs() < 1e-3
                    }),
                    "{name}: its zero line is in the middle of its wave"
                );
            }
        }
    }
}

/// With full motion, and past the Full step, where no age shows, every
/// display draws in its whole area.
#[test]
fn a_display_with_no_age_keeps_its_whole_area() {
    let reduced_step = crate::Steps {
        reduced_motion: true,
        ..REDUCED
    };
    assert!(!reduced_step.shows_age(7) && !crate::Steps::default().shows_age(7));
    let focused = crate::Steps {
        full: Some(7),
        ..reduced_step
    };
    assert!(focused.shows_age(7), "the focused tile draws at Full");
    let rect = Rect::new(Point::new(10.0, 20.0), Size::new(135.0, 90.0));
    for kind in snapshot_kinds() {
        let whole = trace_draw_area(rect, &kind, false);
        match &kind {
            WidgetViewKind::Face(face) => assert_eq!(whole, crate::face::FaceLayout::new(rect, face).plot),
            WidgetViewKind::XyScope { .. } => assert_eq!(whole.center(), trace_area(rect).center()),
            _ => assert_eq!(whole, trace_area(rect)),
        }
    }
    // A face that measures nothing has no snapshot.
    let [.., WidgetViewKind::Face(mut face)] = snapshot_kinds() else {
        unreachable!("the last is the face");
    };
    face.measured = false;
    let kind = WidgetViewKind::Face(face);
    assert_eq!(trace_draw_area(rect, &kind, true), trace_draw_area(rect, &kind, false));
}

/// A display too small for the row keeps its whole area: its picture never
/// gets less than half of its height (module-faces.md, The age row).
#[test]
fn a_small_display_keeps_its_picture_and_has_no_age_row() {
    // From one grid unit up.
    for height in 15..=120 {
        let rect = Rect::new(Point::ORIGIN, Size::new(135.0, height as f32));
        for kind in snapshot_kinds() {
            let (whole, aged) = (trace_draw_area(rect, &kind, false), trace_draw_area(rect, &kind, true));
            assert!(aged.height >= whole.height * 0.5, "{kind:?} {height} high: {aged:?}");
        }
    }
    let low = Rect::new(Point::ORIGIN, Size::new(135.0, 2.0 * AGE_ROW - 1.0));
    assert!(!has_age_row(low));
    assert!(has_age_row(low.expand(1.0)));
}
