//! The overlay's marks (visual-system.md, Jacks, Selection and focus, and
//! Marks on controls): their colours, their sizes, and their widths on
//! screen at every zoom.

use super::super::focus::{FocusMode, FocusState, RangePart};
use super::*;
use crate::camera::{Camera, MIN_ZOOM};
use crate::scene::{CableView, ModuleView, PanelView, PortShape, PortView, WidgetView};
use kudelma_style::{DARK, SignalRole};
use kudelma_ui::paint::packed;

/// The zooms the widths are checked at: the farthest out, the zoom a patch
/// opens at, and 100%.
const ZOOMS: [f32; 3] = [MIN_ZOOM, DEFAULT_ZOOM, 1.0];

/// A port of `shape`, carrying `role`.
fn port(shape: PortShape, role: SignalRole) -> PortView {
    PortView {
        label: "p".into(),
        hover: crate::scene::HoverText::default(),
        signal: role,
        shape,
        badge: 0,
        follows_transport: None,
        unused: false,
    }
}

/// A tile at `x` with one input and one output of `shape`, and `widgets`.
fn tile(id: u32, x: f32, shape: PortShape, widgets: Vec<WidgetView>) -> ModuleView {
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: "Tile".into(),
        hover: crate::scene::HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(x, 0.0),
        inputs: vec![port(shape, SignalRole::Audio)],
        outputs: vec![port(shape, SignalRole::Audio)],
        panel: PanelView {
            width: 9,
            height: 3,
            widgets,
            ..PanelView::default()
        },
    }
}

/// A widget of `kind` at the panel's left.
fn widget(kind: WidgetViewKind) -> WidgetView {
    WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x: 0,
        y: 0,
        label: "w".into(),
        hover: crate::scene::HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    }
}

/// A cable from tile `from`'s output to tile `to`'s input.
fn cable(from: u32, to: u32) -> CableView {
    CableView {
        from: (from, 0),
        to: (to, 0),
        signal: SignalRole::Audio,
        width: crate::CableWidth::Mono,
        delayed: false,
    }
}

/// Two tiles with a knob each, joined by one cable.
fn pair() -> Scene {
    let knob = || vec![widget(WidgetViewKind::Knob { steps: 0 })];
    Scene::new(
        vec![
            tile(1, 0.0, PortShape::Circle, knob()),
            tile(2, 300.0, PortShape::Circle, knob()),
        ],
        vec![cable(1, 2)],
    )
}

/// The canvas held at `zoom`.
fn at(zoom: f32) -> CanvasInput {
    CanvasInput {
        camera: Camera {
            origin: Point::ORIGIN,
            zoom,
        },
        ..CanvasInput::default()
    }
}

/// The overlay's shapes whose border is `colour`.
fn ringed(overlay: &Overlay, colour: Color) -> Vec<Shape> {
    let colour = packed(colour);
    overlay
        .shapes
        .iter()
        .copied()
        .filter(|s| s.border() == colour)
        .collect()
}

/// A shape's box as a `Rect`.
fn rect_of(shape: &Shape) -> Rect {
    let [x, y, w, h] = shape.rect();
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// True when `got`, a width in world units at `zoom`, is `token` screen
/// pixels within 0.1 px.
fn on_screen(got: f32, zoom: f32, token: f32) -> bool {
    (got * zoom - token).abs() < 0.1
}

/// A selected tile's edge turns white, its token's width on screen at every
/// zoom, round the tile's own bounds; and no control or jack is white.
#[test]
fn a_selected_tile_has_a_white_edge_at_every_zoom() {
    let scene = pair();
    let selection = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selection);
    for zoom in ZOOMS {
        let overlay = model.overlay(&at(zoom), &LinesCache::default());
        let edges = ringed(&overlay, DARK.roles.selection);
        assert_eq!(edges.len(), 1, "one edge at {zoom}");
        assert!(
            on_screen(edges[0].border_width(), zoom, DARK.canvas.selection.edge),
            "at {zoom}"
        );
        assert_eq!(rect_of(&edges[0]), scene.module(1).unwrap().bounds());
        assert_eq!(edges[0].fill()[3], 0.0, "an edge, not a fill");
    }
    // Close up, the tile's own edge is wider on screen than the token, and
    // the white covers it whole, so no grey band shows inside it.
    let close = model.overlay(&at(crate::camera::MAX_ZOOM), &LinesCache::default());
    let edges = ringed(&close, DARK.roles.selection);
    assert_eq!(edges[0].border_width(), DARK.canvas.tile.edge);
    assert!(
        edges[0].border_width() > DARK.canvas.selection.edge / crate::camera::MAX_ZOOM,
        "wider than the token alone"
    );
    let white = packed(DARK.roles.selection);
    let controls = crate::controls::ControlGeometry::build(&scene, &PanelValues::new(), crate::Steps::default(), &DARK);
    assert!(
        controls.shapes.iter().all(|s| s.fill() != white && s.border() != white),
        "no knob is white"
    );
    let geometry = crate::gpu::Geometry::build(&scene, &DARK);
    assert!(geometry.shapes.iter().all(|s| s.fill() != white), "no jack fills white");
}

/// A tile the keyboard reached shows the focus ring outside its white edge,
/// with the gap between, each its token's width on screen at every zoom; a
/// tile the pointer selected shows the edge and no ring; and while a
/// control on the tile has the focus, the tile draws no ring.
#[test]
fn a_key_focused_tile_has_its_ring_outside_the_edge() {
    let scene = pair();
    let selection = BTreeSet::from([1]);
    let bounds = scene.module(1).unwrap().bounds();
    let focus = &DARK.chrome.focus;
    for zoom in ZOOMS {
        let model = CanvasModel::new(&scene, &selection).focused_tile(Some(1));
        let overlay = model.overlay(&at(zoom), &LinesCache::default());
        let rings = ringed(&overlay, DARK.roles.focus);
        assert_eq!(rings.len(), 1, "at {zoom}");
        let ring = rect_of(&rings[0]);
        assert!(
            on_screen(rings[0].border_width(), zoom, focus.width),
            "its width at {zoom}"
        );
        // The ring's inner edge is the gap outside the white edge's outer
        // edge, the tile's bounds, in screen pixels.
        let inner = ring.x + rings[0].border_width();
        assert!(on_screen(bounds.x - inner, zoom, focus.gap), "its gap at {zoom}");
        assert!(on_screen(
            bounds.y - (ring.y + rings[0].border_width()),
            zoom,
            focus.gap
        ));
    }
    let clicked = CanvasModel::new(&scene, &selection);
    let overlay = clicked.overlay(&at(1.0), &LinesCache::default());
    assert!(
        ringed(&overlay, DARK.roles.focus).is_empty(),
        "a clicked tile has no ring"
    );

    let model = CanvasModel::new(&scene, &selection).focused_tile(Some(1));
    let state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..at(1.0)
    };
    let overlay = model.overlay(&state, &LinesCache::default());
    let rings = ringed(&overlay, DARK.roles.focus);
    assert_eq!(rings.len(), 1, "one ring at a time: the knob's");
    assert!(
        rect_of(&rings[0]).width < bounds.width,
        "the ring is the knob's, not the tile's"
    );
}

/// A control's keyboard focus ring is the focus ring's width on screen at
/// every zoom.
#[test]
fn a_control_focus_ring_keeps_its_width() {
    let scene = pair();
    let selection = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selection);
    for zoom in ZOOMS {
        let state = CanvasInput {
            focus: FocusState::at(1, 0, true, FocusMode::Browse),
            ..at(zoom)
        };
        let overlay = model.overlay(&state, &LinesCache::default());
        let rings = ringed(&overlay, DARK.roles.focus);
        assert_eq!(rings.len(), 1);
        assert!(
            on_screen(rings[0].border_width(), zoom, DARK.chrome.focus.width),
            "at {zoom}"
        );
    }
}

/// A port carrying signal has its activity ring at both ends of its cable:
/// a ring with no fill in light on, its token's width, sized by its jack's
/// shape so its gap is 2 px where smallest; an unconnected input never has
/// one, whatever its normal does.
#[test]
fn a_carrying_port_has_its_ring_and_an_unconnected_input_none() {
    for shape in PortShape::ALL {
        let scene = Scene::new(
            vec![
                tile(1, 0.0, shape, Vec::new()),
                tile(2, 300.0, shape, Vec::new()),
                tile(3, 600.0, shape, Vec::new()),
            ],
            vec![cable(1, 2)],
        );
        let none = BTreeSet::new();
        let model = CanvasModel::new(&scene, &none).activity([(1, 0), (3, 0)]);
        let overlay = model.overlay(&at(1.0), &LinesCache::default());
        let rings = ringed(&overlay, DARK.roles.light_on);
        assert_eq!(
            rings.len(),
            2,
            "{shape:?}: both ends of the cable, and not tile 3's unconnected output"
        );
        for ring in &rings {
            let r = rect_of(ring);
            assert!((r.width - DARK.activity_ring(shape)).abs() < 1e-4, "{shape:?}");
            assert_eq!(ring.border_width(), DARK.canvas.ring.width);
            assert_eq!(ring.fill()[3], 0.0);
        }
        let input = scene
            .port_position(PortRef {
                module: 3,
                output: false,
                index: 0,
            })
            .unwrap();
        assert!(
            rings.iter().all(|ring| rect_of(ring).center() != input),
            "{shape:?}: the unconnected input has no ring"
        );
    }
}

/// A selected cable has the white edge on each side of it, over a strip in
/// the canvas's colour for the focus ring's gap, each its token's width on
/// screen at every zoom, and the cable itself on top.
#[test]
fn a_selected_cable_has_a_white_edge_at_every_zoom() {
    let scene = pair();
    let none = BTreeSet::new();
    let cables = [0];
    let model = CanvasModel::new(&scene, &none).selected_cables(&cables);
    for zoom in ZOOMS {
        let overlay = model.overlay(&at(zoom), &LinesCache::default());
        let colour = |c: &Cable| c.colour();
        let white = overlay
            .cables
            .iter()
            .find(|c| colour(c) == packed(DARK.roles.selection))
            .unwrap();
        let gap = overlay
            .cables
            .iter()
            .find(|c| colour(c) == packed(DARK.surfaces.canvas))
            .unwrap();
        let line = overlay.cables.last().unwrap();
        assert_eq!(colour(line), packed(DARK.roles.audio), "the cable on top");
        let screen = |c: &Cable| c.widths().0 * zoom;
        let cable_on_screen = (line.widths().0 * zoom).max(line.widths().1);
        let edge = DARK.canvas.selection.edge;
        assert!(
            (screen(white) - cable_on_screen - 2.0 * edge).abs() < 0.1,
            "the white edge at {zoom}"
        );
        assert!(
            (screen(gap) - screen(white) - 2.0 * DARK.chrome.focus.gap).abs() < 0.1,
            "the gap at {zoom}"
        );
    }
    let unselected = CanvasModel::new(&scene, &none).overlay(&at(1.0), &LinesCache::default());
    assert!(
        unselected.cables.is_empty(),
        "no gesture selects a cable: none is drawn selected"
    );
}

/// MIDI learn's armed outline and the other controls' learnable rings keep
/// their tokens' widths and colours on screen at every zoom.
#[test]
fn learn_marks_keep_their_width() {
    let scene = pair();
    let none = BTreeSet::new();
    let learn = LearnView {
        armed: [(1, 0)].into(),
        ..LearnView::default()
    };
    let model = CanvasModel::new(&scene, &none).learn(Some(&learn));
    for zoom in ZOOMS {
        let visible = Rect::new(Point::new(-1000.0, -1000.0), Size::new(4000.0, 4000.0));
        let overlay = model.overlay_in(&at(zoom), &LinesCache::default(), visible);
        let armed = ringed(&overlay, DARK.canvas.learn_armed);
        assert_eq!(armed.len(), 1);
        assert!(
            on_screen(armed[0].border_width(), zoom, DARK.canvas.learn_armed_width),
            "at {zoom}"
        );
        assert!(ringed(&overlay, DARK.roles.focus).is_empty(), "no solid blue ring");
        let blue = packed(DARK.roles.focus);
        let dashes: Vec<_> = overlay.shapes.iter().filter(|s| s.fill() == blue).collect();
        // Far out, a side of the ring is shorter than two dashes.
        let least = if zoom >= 1.0 { 8 } else { 4 };
        assert!(
            dashes.len() >= least,
            "tile 2's knob is dashed at {zoom}: {}",
            dashes.len()
        );
        for dash in dashes {
            let thin = dash.rect()[2].min(dash.rect()[3]);
            assert!(on_screen(thin, zoom, DARK.canvas.learn_ready_width) || thin * zoom < 1.5);
        }
    }
}

/// In learn mode the focused control has the one solid blue ring, armed or
/// not, and the armed ring sits inside it (midi-learn.md, Making a mapping;
/// WCAG 2.2, SC 2.4.7).
#[test]
fn learn_mode_keeps_the_focus_ring_outermost() {
    let scene = pair();
    let selection = BTreeSet::from([1]);
    let visible = Rect::new(Point::new(-1000.0, -1000.0), Size::new(4000.0, 4000.0));
    for armed in [false, true] {
        let learn = LearnView {
            armed: armed.then_some((1, 0)).into_iter().collect(),
            ..LearnView::default()
        };
        let model = CanvasModel::new(&scene, &selection).learn(Some(&learn));
        for zoom in ZOOMS {
            let state = CanvasInput {
                focus: FocusState::at(1, 0, true, FocusMode::Browse),
                ..at(zoom)
            };
            let overlay = model.overlay_in(&state, &LinesCache::default(), visible);
            let focus = ringed(&overlay, DARK.roles.focus);
            assert_eq!(focus.len(), 1, "one solid ring at {zoom}");
            let orange = ringed(&overlay, DARK.canvas.learn_armed);
            assert_eq!(orange.len(), usize::from(armed));
            for ring in orange {
                let (outer, inner) = (focus[0].rect(), ring.rect());
                let room = (inner[0] - outer[0]) * zoom;
                assert!((room - DARK.chrome.focus.width).abs() < 0.01, "{room} at {zoom}");
            }
        }
    }
}

/// A focused and armed list has the focus ring in its usual place and an
/// orange bar at each end inside it, each its token's width on screen.
#[test]
fn an_armed_and_focused_list_has_a_bar_at_each_end() {
    let select = widget(WidgetViewKind::Select {
        icons: Vec::new(),
        held: &[],
        name: crate::NameSide::Above,
        options: Vec::new(),
        app: None,
    });
    let scene = Scene::new(vec![tile(1, 0.0, PortShape::Circle, vec![select])], Vec::new());
    let selection = BTreeSet::from([1]);
    let learn = LearnView {
        armed: [(1, 0)].into(),
        ..LearnView::default()
    };
    let model = CanvasModel::new(&scene, &selection).learn(Some(&learn));
    let visible = Rect::new(Point::new(-1000.0, -1000.0), Size::new(4000.0, 4000.0));
    for zoom in ZOOMS {
        let state = CanvasInput {
            focus: FocusState::at(1, 0, true, FocusMode::Browse),
            ..at(zoom)
        };
        let overlay = model.overlay_in(&state, &LinesCache::default(), visible);
        let focus = ringed(&overlay, DARK.roles.focus);
        assert_eq!(focus.len(), 1, "one solid blue ring at {zoom}");
        assert!(ringed(&overlay, DARK.canvas.learn_armed).is_empty(), "no second ring");
        let orange = packed(DARK.canvas.learn_armed);
        let bars: Vec<_> = overlay.shapes.iter().filter(|s| s.fill() == orange).collect();
        assert_eq!(bars.len(), 2);
        for bar in &bars {
            assert!(
                on_screen(bar.rect()[2], zoom, DARK.canvas.learn_armed_width),
                "at {zoom}"
            );
        }
        let left = (bars[0].rect()[0] - focus[0].rect()[0]) * zoom;
        assert!((left - DARK.chrome.focus.width).abs() < 0.01, "{left} at {zoom}");
    }
}

/// A control the focus is on but that draws no focus ring, since a dialog's
/// own part has the keys or its module is not selected, keeps the dashes that
/// say it can learn.
#[test]
fn a_control_without_its_focus_ring_keeps_its_learn_dashes() {
    let scene = Scene::new(
        vec![tile(1, 0.0, PortShape::Circle, vec![widget(WidgetViewKind::TOGGLE)])],
        Vec::new(),
    );
    let learn = LearnView::default();
    let visible = Rect::new(Point::new(-1000.0, -1000.0), Size::new(4000.0, 4000.0));
    let state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..at(1.0)
    };
    for (selected, beside) in [(true, false), (true, true), (false, false)] {
        let selection: BTreeSet<u32> = selected.then_some(1).into_iter().collect();
        let model = CanvasModel::new(&scene, &selection)
            .learn(Some(&learn))
            .focus_policy(CanvasFocusPolicy {
                text_field_keys: beside,
                ..CanvasFocusPolicy::default()
            })
            .in_larger_view();
        let overlay = model.overlay_in(&state, &LinesCache::default(), visible);
        let solid = !ringed(&overlay, DARK.roles.focus).is_empty();
        let blue = packed(DARK.roles.focus);
        let dashed = overlay.shapes.iter().any(|s| s.fill() == blue);
        assert_eq!(solid, selected && !beside, "selected {selected}, keys beside {beside}");
        assert_ne!(solid, dashed, "one mark, selected {selected}, keys beside {beside}");
    }
}

/// The picked part of a range is filled in the focus blue and ringed in
/// the text colour, its ring the token's width on screen at every zoom and
/// never white.
#[test]
fn the_picked_part_is_blue_with_a_ring() {
    let range = widget(WidgetViewKind::Range {
        vertical: false,
        name: crate::scene::NameSide::Above,
        parts: Box::default(),
    });
    let scene = Scene::new(vec![tile(1, 0.0, PortShape::Circle, vec![range])], Vec::new());
    let selection = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &selection);
    for zoom in ZOOMS {
        let state = CanvasInput {
            focus: FocusState::at(1, 0, true, FocusMode::RangePart(RangePart { part: 0, grab: None })),
            ..at(zoom)
        };
        let overlay = model.overlay(&state, &LinesCache::default());
        let blue = packed(DARK.canvas.part_focus);
        assert!(
            overlay.shapes.iter().any(|s| s.fill() == blue),
            "filled in the focus blue"
        );
        let rings = ringed(&overlay, DARK.canvas.part_focus_ring);
        assert_eq!(rings.len(), 1);
        assert!(
            on_screen(rings[0].border_width(), zoom, DARK.canvas.part_focus_ring_width),
            "at {zoom}"
        );
        assert_ne!(
            DARK.canvas.part_focus_ring, DARK.roles.selection,
            "not the selection white"
        );
    }
}

/// The resize grip is two strokes in its colour, its token's width on
/// screen; the marquee is selection white at 8% with a dashed white edge.
#[test]
fn the_grip_and_the_marquee_take_their_marks() {
    // A scope's tile grows, so it has a grip.
    let scope = tile(
        1,
        0.0,
        PortShape::Circle,
        vec![widget(WidgetViewKind::Scope {
            signal: kudelma_style::SignalRole::Audio,
        })],
    );
    let scene = Scene::new(vec![scope], Vec::new());
    assert!(scene.module(1).unwrap().is_growable());
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    for zoom in ZOOMS {
        let overlay = model.overlay(&at(zoom), &LinesCache::default());
        let grip: Vec<_> = overlay
            .shapes
            .iter()
            .filter(|s| s.fill() == packed(DARK.canvas.grip))
            .collect();
        assert_eq!(grip.len(), 2, "two strokes at {zoom}");
        assert!(
            grip.iter()
                .all(|s| on_screen(s.rect()[3], zoom, DARK.canvas.grip_width))
        );
        assert!(grip.iter().all(|s| s.angle() != 0.0), "diagonal");
    }
    let state = CanvasInput {
        interaction: Interaction::Selecting {
            start: Point::ORIGIN,
            current: Point::new(100.0, 60.0),
            base: BTreeSet::new(),
        },
        ..at(1.0)
    };
    let overlay = model.overlay(&state, &LinesCache::default());
    assert!(
        overlay.shapes.iter().any(|s| s.fill() == packed(DARK.canvas.marquee)),
        "the fill"
    );
    let dashes: Vec<_> = overlay
        .shapes
        .iter()
        .filter(|s| s.fill() == packed(DARK.canvas.marquee_edge))
        .collect();
    assert!(dashes.len() > 8, "a dashed edge");
    let [on, _] = DARK.canvas.marquee_dash;
    assert!(
        dashes.iter().all(|d| d.rect()[2].max(d.rect()[3]) <= on + 1e-4),
        "dashes {on} long"
    );
    assert_eq!(DARK.canvas.marquee.a, 0.08);
}

/// Hover and focus mark the port's row on one box (visual-system.md,
/// Jacks, The port row's marks): for every jack shape, input and output,
/// hovered, focused, and both, carrying and not, the focus ring's outer
/// edge is the box from
/// `Style::row_box` and the hover outline the same box, or 3.5 px inside it
/// with focus too, within 0.5 px, each at its token's width on screen.
/// Nothing is white.
#[test]
fn the_row_marks_take_the_one_box() {
    for shape in PortShape::ALL {
        let scene = Scene::new(
            vec![tile(1, 0.0, shape, Vec::new()), tile(2, 300.0, shape, Vec::new())],
            vec![cable(1, 2)],
        );
        let none = BTreeSet::new();
        for output in [false, true] {
            let port = PortRef {
                module: 1,
                output,
                index: 0,
            };
            let module = scene.module(1).unwrap();
            let jack = scene.port_position(port).unwrap();
            for zoom in ZOOMS {
                let px = 1.0 / zoom;
                let expected = DARK.row_box(shape, jack, module.bounds().center_x(), crate::scene::ROW, px);
                let near = |a: Rect, b: Rect| {
                    (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5 && (a.width - b.width).abs() < 0.5
                };
                for (hover, focus, carrying) in [
                    (true, false, false),
                    (false, true, false),
                    (true, true, false),
                    (true, true, true),
                ] {
                    // Far out only the focused tile draws its rows; an
                    // unfocused one rings the jack (the next test).
                    if !focus && detail(zoom) == Detail::HeaderAndJacks {
                        continue;
                    }
                    let mut model = CanvasModel::new(&scene, &none).focused_port(focus.then_some(port));
                    if carrying {
                        model.activity = vec![(1, 0)];
                    }
                    let state = CanvasInput {
                        hover: hover.then_some(Hit::Port(port)),
                        ..at(zoom)
                    };
                    let overlay = model.overlay(&state, &LinesCache::default());
                    assert!(ringed(&overlay, Color::WHITE).is_empty(), "nothing white");
                    let rings = ringed(&overlay, DARK.roles.focus);
                    let outlines = ringed(&overlay, DARK.surfaces.control_edge);
                    let what = format!("{shape:?}, output {output}, zoom {zoom}, hover {hover}, focus {focus}");
                    assert_eq!(rings.len(), usize::from(focus), "{what}");
                    assert_eq!(outlines.len(), usize::from(hover), "{what}");
                    if focus {
                        assert!(near(rect_of(&rings[0]), expected), "{what}: {:?}", rect_of(&rings[0]));
                        // Its token's width on screen, unless the row on
                        // screen is too small: then it fills the box
                        // (Selection and focus, On screen at every zoom).
                        let width = (DARK.chrome.focus.width * px).min(expected.height * 0.5);
                        assert!((rings[0].border_width() - width).abs() < 0.1 * px, "{what}");
                    }
                    if hover {
                        // Inside the ring with focus too, as far as the row
                        // on screen has room: the inset gives way first.
                        let line = DARK.canvas.row_hover.width * px;
                        let inset = if focus {
                            ((DARK.chrome.focus.width + DARK.canvas.row_hover.width) * px)
                                .min((expected.height * 0.5 - line).max(0.0))
                        } else {
                            0.0
                        };
                        assert!(
                            near(rect_of(&outlines[0]), expected.expand(-inset)),
                            "{what}: {:?}",
                            rect_of(&outlines[0])
                        );
                        let room = rect_of(&outlines[0]).height * 0.5;
                        assert!((outlines[0].border_width() - line.min(room)).abs() < 0.1 * px, "{what}");
                    }
                }
            }
        }
    }
}

/// At the header-and-jacks step the row is not drawn, so hover rings the
/// jack, outside where its activity ring sits: a mark only, at its tokens'
/// gap and width on screen. The activity ring is not drawn there, but on
/// the focused tile, which is at Full (visual-system.md, Jacks).
#[test]
fn far_out_hover_rings_the_jack_and_the_activity_ring_drops() {
    let scene = pair();
    let none = BTreeSet::new();
    let port = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    for zoom in [MIN_ZOOM, READABLE_ZOOM.next_down()] {
        let mut model = CanvasModel::new(&scene, &none);
        model.activity = vec![(1, 0)];
        let state = CanvasInput {
            hover: Some(Hit::Port(port)),
            ..at(zoom)
        };
        let overlay = model.overlay(&state, &LinesCache::default());
        let rings = ringed(&overlay, DARK.surfaces.control_edge);
        assert_eq!(rings.len(), 1);
        let width = rings[0].border_width();
        assert!(on_screen(width, zoom, DARK.canvas.hover_ring.width), "at {zoom}");
        // From the activity ring's outer edge to the hover ring's inner edge.
        let gap = rect_of(&rings[0]).width * 0.5 - width - DARK.activity_ring(PortShape::Circle) * 0.5;
        assert!(on_screen(gap, zoom, DARK.canvas.hover_ring.gap), "gap at {zoom}");
        assert!(
            ringed(&overlay, DARK.roles.light_on).is_empty(),
            "no activity ring at {zoom}"
        );
        let focused = CanvasModel::new(&scene, &none).focused_tile(Some(1));
        let mut focused = focused;
        focused.activity = vec![(1, 0)];
        let overlay = focused.overlay(&at(zoom), &LinesCache::default());
        assert_eq!(
            ringed(&overlay, DARK.roles.light_on).len(),
            1,
            "the focused tile's at {zoom}"
        );
    }
}

/// A control that would take a dragged output has a dashed ring in the drop
/// target's orange, 2 px outside the part it takes: each dash its token's
/// width and at most its dash's length on screen, 3 px apart, at every zoom
/// (visual-system.md, Marks on controls).
#[test]
fn the_drop_target_is_a_dashed_orange_ring_outside_the_part() {
    let mut pad = tile(
        2,
        300.0,
        PortShape::Circle,
        vec![widget(WidgetViewKind::XyPad {
            parts: Box::default(),
            corners: None,
        })],
    );
    pad.panel.height = 6;
    let scene = Scene::new(vec![tile(1, 0.0, PortShape::Circle, Vec::new()), pad], Vec::new());
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none);
    let area = xy_area(scene.module(2).unwrap().widget_bounds(0).unwrap(), &DARK);
    // Next to the left edge, so the drop takes that edge's part.
    let near = Point::new(area.x + 1.0, area.center_y());
    let edge = xy_edge_ring(area, xy_nearest_edge(area, near), &DARK);
    let from = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    let [on, off] = DARK.canvas.drop_target_dash;
    let width = DARK.canvas.drop_target_width;
    for zoom in ZOOMS {
        let state = CanvasInput {
            interaction: Interaction::Wiring { from, pulled: false },
            hover: Some(Hit::Widget { module: 2, widget: 0 }),
            cursor: Some(near),
            ..at(zoom)
        };
        let overlay = model.overlay(&state, &LinesCache::default());
        let dashes: Vec<Rect> = overlay
            .shapes
            .iter()
            .filter(|s| s.fill() == packed(DARK.canvas.drop_target))
            .map(rect_of)
            .collect();
        assert!(dashes.len() >= 4, "at {zoom}");
        // A dash along the top or bottom is `width` high, one down a side
        // `width` wide; none is longer than a dash, and a whole one is that
        // long.
        let across = |d: &Rect| {
            if on_screen(d.height, zoom, width) {
                d.width
            } else {
                d.height
            }
        };
        assert!(
            dashes
                .iter()
                .all(|d| on_screen(d.height, zoom, width) || on_screen(d.width, zoom, width)),
            "at {zoom}"
        );
        assert!(dashes.iter().all(|d| across(d) * zoom <= on + 0.1), "at {zoom}");
        assert!(dashes.iter().any(|d| on_screen(across(d), zoom, on)), "at {zoom}");
        // The ring sits its gap outside the part on every side.
        let ring = dashes.iter().skip(1).fold(dashes[0], |all, d| all.union(*d));
        for gap in [
            edge.x - ring.x,
            ring.x + ring.width - (edge.x + edge.width),
            edge.y - ring.y,
            ring.y + ring.height - (edge.y + edge.height),
        ] {
            assert!(on_screen(gap, zoom, DARK.canvas.drop_target_gap), "gap {gap} at {zoom}");
        }
        // Along the top, the dashes are 3 px apart.
        let mut top: Vec<_> = dashes
            .iter()
            .filter(|d| (d.y - ring.y).abs() < 1e-4 && d.width > d.height)
            .collect();
        top.sort_by(|a, b| a.x.total_cmp(&b.x));
        for pair in top.windows(2) {
            assert!(
                on_screen(pair[1].x - (pair[0].x + pair[0].width), zoom, off),
                "at {zoom}"
            );
        }
    }
}

/// The port row's box is layout, from the one definition, as the label it
/// rings is: under a style with other gaps and focus widths, the focus
/// ring's box is still the compile-time box, so the label and its ring
/// cannot drift apart.
#[test]
fn the_row_box_does_not_follow_a_restyle() {
    let scene = pair();
    let none = BTreeSet::new();
    let port = PortRef {
        module: 1,
        output: false,
        index: 0,
    };
    let mut other = DARK;
    other.canvas.ring.gap = 6.0;
    other.chrome.focus.gap = 5.0;
    let model = CanvasModel::new(&scene, &none).style(&other).focused_port(Some(port));
    let overlay = model.overlay(&at(1.0), &LinesCache::default());
    let rings = ringed(&overlay, other.roles.focus);
    let module = scene.module(1).unwrap();
    let jack = scene.port_position(port).unwrap();
    let want = DARK.row_box(
        PortShape::Circle,
        jack,
        module.bounds().center_x(),
        crate::scene::ROW,
        1.0,
    );
    assert_eq!(rect_of(&rings[0]), want);
    let restyled = other.row_box(
        PortShape::Circle,
        jack,
        module.bounds().center_x(),
        crate::scene::ROW,
        1.0,
    );
    assert_ne!(want, restyled, "the restyle would have moved it");
}

/// While an XY pad's corner output has the focus, that corner's tick is
/// drawn bold over the pad, and no other corner's is (panel-widgets.md, XY
/// pad).
#[test]
fn a_corner_output_s_row_makes_its_tick_bold() {
    let mut pad = tile(
        2,
        0.0,
        PortShape::Circle,
        vec![widget(WidgetViewKind::XyPad {
            parts: Box::default(),
            corners: Some([0, 1, 2, 3]),
        })],
    );
    pad.panel.height = 6;
    let scene = Scene::new(vec![pad], Vec::new());
    let none = BTreeSet::new();
    let bold = DARK.canvas.controls.corner_tick_bold;
    let arms = |focused: Option<PortRef>| -> Vec<Rect> {
        let model = CanvasModel::new(&scene, &none).focused_port(focused);
        let overlay = model.overlay(&at(1.0), &LinesCache::default());
        overlay
            .shapes
            .iter()
            .filter(|s| s.fill() == packed(DARK.surfaces.text_dim))
            .map(rect_of)
            .filter(|r| (r.width - bold).abs() < 1e-3 || (r.height - bold).abs() < 1e-3)
            .collect()
    };
    assert!(arms(None).is_empty(), "no row has the focus");
    let top_right = PortRef {
        module: 2,
        output: true,
        index: 1,
    };
    let got = arms(Some(top_right));
    let area = xy_area(scene.module(2).unwrap().widget_bounds(0).unwrap(), &DARK);
    let want = crate::controls::corner_tick(area, 1, bold, &DARK);
    assert_eq!(got, want.to_vec(), "the top right tick, bold");
}
