//! Tests of icons view (zoom-to-icons.md): the change between the views,
//! its anchor, focus, and keys, and what a frame draws.

use super::*;
use crate::scene::{CableView, ModuleView, PanelView, PortShape, PortView, WidgetView};

/// The canvas's size in the tests.
const SIZE: Size = Size::new(1280.0, 720.0);

/// A tile with one input and one output at `x`, `y`.
fn module(id: u32, x: f32, y: f32) -> ModuleView {
    let port = || PortView {
        label: "p".into(),
        hover: crate::scene::HoverText::default(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
        unused: false,
    };
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id,
        title: format!("Module {id}"),
        hover: crate::scene::HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::new(x, y),
        inputs: vec![port()],
        outputs: vec![port()],
        panel: PanelView::default(),
    }
}

/// A knob on a tile, so the keys can be on a control.
fn with_knob(mut tile: ModuleView) -> ModuleView {
    tile.panel = PanelView {
        width: 3,
        height: 3,
        widgets: vec![WidgetView {
            takes_modulation: true,
            level: false,
            joined: None,
            kind: WidgetViewKind::Knob { steps: 0 },
            x: 0,
            y: 0,
            label: String::new(),
            hover: crate::scene::HoverText::default(),
            hidden: false,
            exposed: false,
            inert: false,
            unused: None,
            given_size: None,
        }],
        ..PanelView::default()
    };
    tile
}

/// A cable from the first output of `from` to the first input of `to`.
fn cable(from: u32, to: u32) -> CableView {
    CableView {
        from: (from, 0),
        to: (to, 0),
        signal: kudelma_style::SignalRole::Audio,
        width: crate::CableWidth::Mono,
        delayed: false,
    }
}

/// Three tiles in a chain, far apart: 1 -> 2 -> 3, and 4 under 1.
fn scene() -> Scene {
    Scene::new(
        vec![
            with_knob(module(1, 0.0, 0.0)),
            module(2, 900.0, 0.0),
            module(3, 1800.0, 0.0),
            module(4, 0.0, 700.0),
        ],
        vec![cable(1, 2), cable(2, 3)],
    )
}

/// An icon at column `column`, row `row`, as the app's map places them.
fn icon(module: u32, column: f32, row: f32) -> IconTile {
    let square = Rect::new(
        Point::new(30.0 + column * 92.0, 40.0 + row * 96.0),
        Size::new(52.0, 52.0),
    );
    IconTile {
        module,
        square,
        name: vec![(
            Point::new(square.center_x(), square.y - 6.0),
            format!("Module {module}"),
        )],
        title: format!("Module {module}"),
        choice: None,
        live: None,
        icon: Some((square, ("M1 1L15 15", ""))),
    }
}

/// The map of [`scene`]: three columns, and 4 under 1.
fn map() -> IconMap {
    IconMap {
        key: 7,
        swaps: 0,
        said: 0,
        size: Size::new(320.0, 240.0),
        text_size: 11.0,
        icons: vec![
            icon(1, 0.0, 0.0),
            icon(2, 1.0, 0.0),
            icon(3, 2.0, 0.0),
            icon(4, 0.0, 1.0),
        ],
        lines: vec![IconLine {
            start: Point::new(82.0, 66.0),
            steps: vec![IconStep::Line(Point::new(122.0, 66.0))],
            colour: Color::WHITE,
            width: 1.75,
            dash: None,
        }],
    }
}

/// The canvas at the origin of the window.
fn bounds() -> Rect {
    Rect::new(Point::ORIGIN, SIZE)
}

/// Sends `event` with the pointer at `at`, at `now`.
fn send(
    model: &CanvasModel<'_>,
    state: &mut CanvasInput,
    event: &Event,
    at: Option<Point>,
    now: Instant,
) -> Vec<CanvasEvent> {
    let moment = Moment {
        pointer: at,
        bounds: bounds(),
        now,
    };
    state.handle(model, event, moment).events
}

/// One wheel step in (`y` above 0) or out.
fn wheel(y: f32) -> Event {
    Event::Pointer(PointerEvent::Scrolled(ScrollDelta::Lines { x: 0.0, y }))
}

/// A key press with no modifiers.
fn key(key: Key) -> Event {
    key_with(key, Modifiers::NONE)
}

/// The shortcut key of the platform the tests run on, alone.
fn command() -> Modifiers {
    let logo = Modifiers {
        meta: true,
        ..Modifiers::NONE
    };
    if logo.shortcut() {
        logo
    } else {
        Modifiers {
            control: true,
            ..Modifiers::NONE
        }
    }
}

/// A key press with `modifiers`.
fn key_with(key: Key, modifiers: Modifiers) -> Event {
    Event::Key(KeyEvent::Pressed {
        key,
        modifiers,
        repeat: false,
        text: None,
        code: kudelma_ui_core::Code::Other,
    })
}

/// A state with the tiles' camera at `zoom`, with tile 1's middle in the
/// middle of the view.
fn at_zoom(scene: &Scene, zoom: f32) -> CanvasInput {
    let mut state = CanvasInput::default();
    state.camera.zoom = zoom;
    let middle = scene.module(1).expect("tile 1").bounds().center();
    state.camera.centre(middle, SIZE);
    state
}

/// How many times the view changed, and to which.
fn changes(events: &[CanvasEvent]) -> Vec<bool> {
    events
        .iter()
        .filter_map(|event| match event {
            CanvasEvent::IconsView(icons) => Some(*icons),
            _ => None,
        })
        .collect()
}

/// Zooming out past the edge goes to icons once, zooming between the two
/// edges changes nothing, and zooming in past 110% goes back to tiles once
/// (zoom-to-icons.md, rule 14).
#[test]
fn the_view_changes_once_at_each_edge() {
    let (scene, map, selected) = (scene(), map(), BTreeSet::new());
    let model = CanvasModel::new(&scene, &selected)
        .icons(Some(&map))
        .reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.05);
    let middle = Some(Point::new(640.0, 360.0));
    let now = Instant::now();
    let out = send(&model, &mut state, &wheel(-0.5), middle, now);
    assert_eq!(changes(&out), vec![true]);
    assert!(state.in_icons_view());
    // Between the edges: icons stay.
    let scale = state.icon_scale().expect("icons view");
    let out = send(&model, &mut state, &wheel(0.5), middle, now);
    assert!(changes(&out).is_empty());
    assert!(state.icon_scale().expect("still icons") > scale);
    assert!(state.camera.zoom < tiles_edge());
    // Past 110%: tiles, once.
    let mut all = Vec::new();
    while state.in_icons_view() && all.len() < 40 {
        all.extend(send(&model, &mut state, &wheel(0.5), middle, now));
    }
    assert_eq!(changes(&all), vec![false]);
    assert!(!state.in_icons_view());
    // The tiles take the zoom the wheel asked for: just past the edge.
    assert!(state.camera.zoom > tiles_edge());
    assert!(state.camera.zoom < tiles_edge() * ZOOM_STEP.powf(0.5) * 1.001);
}

/// With no map from the app, the canvas stays in tiles at any zoom.
#[test]
fn no_map_no_icons() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let model = CanvasModel::new(&scene, &selected);
    let mut state = at_zoom(&scene, icons_edge() * 0.5);
    let out = send(
        &model,
        &mut state,
        &wheel(-1.0),
        Some(Point::new(5.0, 5.0)),
        Instant::now(),
    );
    assert!(changes(&out).is_empty());
    assert!(!state.in_icons_view());
}

/// The module under the pointer keeps its middle on screen through the
/// change, both ways (rule 15), when the map is too large to slide.
#[test]
fn the_anchor_stays_in_place() {
    let scene = scene();
    let mut map = map();
    // Too large to fit, so nothing slides.
    map.size = Size::new(4000.0, 4000.0);
    let selected = BTreeSet::new();
    let model = CanvasModel::new(&scene, &selected)
        .icons(Some(&map))
        .reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    let tile = scene.module(1).expect("tile 1").bounds().center();
    let before = state.camera.to_screen(tile);
    send(&model, &mut state, &wheel(-0.2), Some(before), Instant::now());
    let icons = state.icons.as_ref().expect("icons view");
    let middle = map.icon(1).expect("icon 1").square.center();
    let after = icons.camera.to_screen(middle);
    assert!(before.distance(after) < 1.0, "{before:?} then {after:?}");
    // And back, with the pointer on it again.
    for _ in 0..8 {
        if state.in_icons_view() {
            send(&model, &mut state, &wheel(0.5), Some(after), Instant::now());
        }
    }
    assert!(!state.in_icons_view());
    let back = state.camera.to_screen(tile);
    assert!(back.distance(after) < 1.0, "{after:?} then {back:?}");
}

/// With reduced motion the first frame after the change is the final one;
/// without it, the move draws the squares on their way and ends after
/// 280 ms (rules 13 and 16).
#[test]
fn reduced_motion_changes_at_once() {
    let (scene, map, selected) = (scene(), map(), BTreeSet::new());
    let still = CanvasModel::new(&scene, &selected)
        .icons(Some(&map))
        .reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    let now = Instant::now();
    send(&still, &mut state, &wheel(-0.2), Some(Point::new(640.0, 360.0)), now);
    let cache = FrameCache::default();
    let frame = state.frame(&still, SIZE, &cache);
    assert!(!state.icons_moving());
    assert_eq!(frame.geometry.key.generations[0], map.key);
    assert!(frame.overlay.shapes.is_empty());

    let moving = CanvasModel::new(&scene, &selected).icons(Some(&map));
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    send(&moving, &mut state, &wheel(-0.2), Some(Point::new(640.0, 360.0)), now);
    assert!(state.icons_moving());
    assert!(state.next_deadline(&moving).is_some());
    let frame = state.frame(&moving, SIZE, &cache);
    assert_eq!(frame.overlay.shapes.len(), map.icons.len());
    // A redraw after the move's time ends it.
    send(&moving, &mut state, &Event::Redraw, None, now + ICONS_MOVE);
    assert!(!state.icons_moving());
}

/// A focused knob gives the keys to its module's icon on the way out, and
/// has them again on the way in (rule 18).
#[test]
fn the_focused_knob_comes_back() {
    let (scene, map) = (scene(), map());
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    state.focus.set(1, 0, true);
    let out = send(
        &model,
        &mut state,
        &wheel(-0.2),
        Some(Point::new(640.0, 360.0)),
        Instant::now(),
    );
    assert!(state.in_icons_view());
    assert!(out.contains(&CanvasEvent::SelectByKey(1)), "{out:?}");
    assert_eq!(state.focus.control(), None);
    // The app selected the module, and the keys are on it.
    let one = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &one)
        .icons(Some(&map))
        .reduced_motion(true)
        .focused_tile(Some(1));
    for _ in 0..8 {
        if state.in_icons_view() {
            send(
                &model,
                &mut state,
                &key_with(Key::Character('='), command()),
                None,
                Instant::now(),
            );
        }
    }
    assert!(!state.in_icons_view());
    assert_eq!(state.focus.control(), Some((1, 0)));
}

/// The arrow keys walk to the nearest icon on that side and stop at the
/// edge; Enter goes back to tiles at the Full step on the focused
/// module, with its first control focused.
#[test]
fn arrows_walk_between_icons() {
    let map = map();
    // Modules 1 and 2 have a knob each, so Enter's focus says which opened.
    let scene = Scene::new(
        vec![
            with_knob(module(1, 0.0, 0.0)),
            with_knob(module(2, 900.0, 0.0)),
            module(3, 1800.0, 0.0),
            module(4, 0.0, 700.0),
        ],
        vec![cable(1, 2), cable(2, 3)],
    );
    assert_eq!(map.next(1, Side::Right, |_| true), Some(2));
    assert_eq!(map.next(2, Side::Right, |_| true), Some(3));
    assert_eq!(map.next(3, Side::Right, |_| true), None);
    assert_eq!(map.next(1, Side::Down, |_| true), Some(4));
    assert_eq!(map.next(4, Side::Up, |_| true), Some(1));
    assert_eq!(map.next(1, Side::Left, |_| true), None);
    let one = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &one).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    send(
        &model,
        &mut state,
        &wheel(-0.2),
        Some(Point::new(640.0, 360.0)),
        Instant::now(),
    );
    let out = send(&model, &mut state, &key(Key::Right), None, Instant::now());
    assert!(out.contains(&CanvasEvent::SelectByKey(2)), "{out:?}");
    // In icons view the arrows move no tile.
    assert!(!out.iter().any(|e| matches!(e, CanvasEvent::Move { .. })));
    // The app answers the arrow: module 2 is selected.
    let two = BTreeSet::from([2]);
    let model = CanvasModel::new(&scene, &two).icons(Some(&map)).reduced_motion(true);
    let out = send(&model, &mut state, &key(Key::Enter), None, Instant::now());
    assert_eq!(changes(&out), vec![false]);
    // At the Full step, so the module's controls are drawn, with its first
    // control focused.
    assert!(
        state.camera.zoom >= DARK.detail_zooms().full - 1e-4,
        "{}",
        state.camera.zoom
    );
    let tile = scene.module(2).expect("module 2");
    let first = super::super::panel_input::focusable(&tile.panel).first().copied();
    assert!(first.is_some(), "the test's module 2 has a control");
    assert_eq!(state.focus.control(), first.map(|widget| (2, widget)));
}

/// A map built before a delete still holds the deleted module until the
/// new map comes: a click on its icon selects nothing, the arrows pass
/// over it, and Cmd+A leaves it out.
#[test]
fn a_stale_map_never_reaches_a_deleted_module() {
    let map = map();
    // Module 2 was deleted; the map still has its icon.
    let scene = Scene::new(
        vec![
            with_knob(module(1, 0.0, 0.0)),
            module(3, 1800.0, 0.0),
            module(4, 0.0, 700.0),
        ],
        Vec::new(),
    );
    let one = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &one).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    let now = Instant::now();
    send(&model, &mut state, &wheel(-0.2), Some(Point::new(640.0, 360.0)), now);
    assert!(state.in_icons_view());
    let camera = state.icons.as_ref().expect("icons").camera;
    let on = camera.to_screen(map.icon(2).expect("icon 2").square.center());
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    let release = Event::Pointer(PointerEvent::Released(PointerButton::Left));
    send(&model, &mut state, &press, Some(on), now);
    let out = send(&model, &mut state, &release, Some(on), now);
    assert!(
        out.contains(&CanvasEvent::Select(Vec::new())),
        "the selection is emptied: {out:?}"
    );
    assert!(
        !out.iter()
            .any(|e| matches!(e, CanvasEvent::Select(s) if s.contains(&2))),
        "{out:?}"
    );
    let out = send(&model, &mut state, &key(Key::Right), None, now);
    assert!(
        out.contains(&CanvasEvent::SelectByKey(3)),
        "the arrow passes over it: {out:?}"
    );
    let out = send(&model, &mut state, &key_with(Key::Character('a'), command()), None, now);
    assert!(out.contains(&CanvasEvent::Select(vec![1, 3, 4])), "{out:?}");
}

/// A click on an icon selects its module; a drag pans and selects nothing;
/// an icon is never moved.
#[test]
fn a_click_selects_and_a_drag_pans() {
    let (scene, map, none) = (scene(), map(), BTreeSet::new());
    let model = CanvasModel::new(&scene, &none).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    let now = Instant::now();
    send(&model, &mut state, &wheel(-0.2), Some(Point::new(640.0, 360.0)), now);
    let camera = state.icons.as_ref().expect("icons").camera;
    let on = camera.to_screen(map.icon(2).expect("icon 2").square.center());
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    let release = Event::Pointer(PointerEvent::Released(PointerButton::Left));
    send(&model, &mut state, &press, Some(on), now);
    let out = send(&model, &mut state, &release, Some(on), now);
    assert!(out.contains(&CanvasEvent::Select(vec![2])), "{out:?}");
    send(&model, &mut state, &press, Some(on), now);
    let away = Point::new(on.x + 60.0, on.y + 30.0);
    send(
        &model,
        &mut state,
        &Event::Pointer(PointerEvent::Moved),
        Some(away),
        now,
    );
    let out = send(&model, &mut state, &release, Some(away), now);
    assert!(
        !out.iter()
            .any(|e| matches!(e, CanvasEvent::Select(_) | CanvasEvent::Move { .. }))
    );
    // The tiles' camera did not move, so no camera is sent.
    assert!(!out.iter().any(|e| matches!(e, CanvasEvent::Camera(_))), "{out:?}");
    let moved = state.icons.as_ref().expect("icons").camera;
    assert!((moved.to_screen(map.icon(2).expect("icon 2").square.center()).x - away.x).abs() < 1e-3);
}

/// F frames a patch too large for the Reduced step in icons view, at the
/// scale that fits and never over 100%.
#[test]
fn frame_goes_to_icons_when_tiles_do_not_fit() {
    let (map, none) = (map(), BTreeSet::new());
    // Too wide for the Reduced step: 4,000 units across.
    let scene = Scene::new(
        vec![
            module(1, 0.0, 0.0),
            module(2, 2000.0, 0.0),
            module(3, 4000.0, 0.0),
            module(4, 0.0, 700.0),
        ],
        Vec::new(),
    );
    let model = CanvasModel::new(&scene, &none).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, 1.0);
    let out = send(
        &model,
        &mut state,
        &key(Key::Character('f')),
        Some(Point::new(640.0, 360.0)),
        Instant::now(),
    );
    assert_eq!(changes(&out), vec![true]);
    let scale = state.icon_scale().expect("icons view");
    assert!(scale <= 1.0);
    assert!(scale > 0.99, "the small map fits at 100%: {scale}");
}

/// The icons' squares and lines are built once for a map, and a pan or a
/// zoom builds nothing new.
#[test]
fn a_pan_builds_nothing() {
    let (scene, map, none) = (scene(), map(), BTreeSet::new());
    let model = CanvasModel::new(&scene, &none).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    send(
        &model,
        &mut state,
        &wheel(-0.2),
        Some(Point::new(640.0, 360.0)),
        Instant::now(),
    );
    let cache = FrameCache::default();
    let first = state.frame(&model, SIZE, &cache).geometry;
    let pan = Event::Pointer(PointerEvent::Scrolled(ScrollDelta::Pixels { x: 30.0, y: 10.0 }));
    send(&model, &mut state, &pan, Some(Point::new(100.0, 100.0)), Instant::now());
    let second = state.frame(&model, SIZE, &cache).geometry;
    assert!(Arc::ptr_eq(&first, &second));
    // One line in pieces, and the four squares.
    assert!(first.shapes.len() > map.icons.len());
}

/// A dashed line leaves out every other dash's length, and a solid one
/// leaves out nothing.
#[test]
fn dashed_lines_have_gaps() {
    let line = |dash| IconLine {
        start: Point::new(0.0, 0.0),
        steps: vec![IconStep::Curve([
            Point::new(40.0, 0.0),
            Point::new(60.0, 50.0),
            Point::new(100.0, 50.0),
        ])],
        colour: Color::WHITE,
        width: 1.75,
        dash,
    };
    let mut solid = Vec::new();
    let mut dashed = Vec::new();
    line_pieces(&line(None), &mut solid);
    line_pieces(&line(Some(4.0)), &mut dashed);
    assert_eq!(solid.len(), PIECES);
    assert!(dashed.len() < solid.len() && !dashed.is_empty());
}

/// The icons, names, and lines fade in over the end of the move: before
/// the fade only the moving squares are drawn, and in it the map is drawn
/// under a cover in the canvas colour that clears (rule 13).
#[test]
fn the_map_fades_in_at_the_end_of_the_move() {
    let (scene, map, selected) = (scene(), map(), BTreeSet::new());
    let model = CanvasModel::new(&scene, &selected).icons(Some(&map));
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    let now = Instant::now();
    send(&model, &mut state, &wheel(-0.2), Some(Point::new(640.0, 360.0)), now);
    let cache = FrameCache::default();
    let early = state.frame(&model, SIZE, &cache);
    assert_ne!(early.geometry.key.generations[0], map.key, "no map before the fade");

    let fading = now + ICONS_MOVE - ICONS_FADE / 2;
    send(&model, &mut state, &Event::Redraw, None, fading);
    assert!(state.icons_moving());
    let frame = state.frame(&model, SIZE, &cache);
    assert_eq!(
        frame.geometry.key.generations[0], map.key,
        "the map is drawn in the fade"
    );
    let cover = frame.overlay.shapes.first().expect("the cover");
    assert!(
        (cover.fill()[3] - 0.5).abs() < 0.05,
        "half cleared: {}",
        cover.fill()[3]
    );
    assert_eq!(frame.overlay.shapes.len(), map.icons.len() + 1);
}

/// While the cable jump list or a text field has the keys, icons view
/// leaves them alone: Down and Enter neither walk nor open, and the view
/// stays.
#[test]
fn keys_owned_elsewhere_stay_there_in_icons_view() {
    let (scene, map) = (scene(), map());
    let one = BTreeSet::from([1]);
    let model = CanvasModel::new(&scene, &one).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    let now = Instant::now();
    send(&model, &mut state, &wheel(-0.2), Some(Point::new(640.0, 360.0)), now);
    assert!(state.in_icons_view());
    for policy in [
        crate::CanvasFocusPolicy {
            jump_keyboard: true,
            ..crate::CanvasFocusPolicy::default()
        },
        crate::CanvasFocusPolicy {
            text_field_keys: true,
            ..crate::CanvasFocusPolicy::default()
        },
        crate::CanvasFocusPolicy {
            matrix_keyboard: true,
            ..crate::CanvasFocusPolicy::default()
        },
    ] {
        let owned = CanvasModel::new(&scene, &one)
            .icons(Some(&map))
            .reduced_motion(true)
            .focus_policy(policy);
        for pressed in [Key::Down, Key::Enter] {
            let out = send(&owned, &mut state, &key(pressed), None, now);
            assert!(
                !out.iter()
                    .any(|e| matches!(e, CanvasEvent::SelectByKey(_) | CanvasEvent::IconsView(_))),
                "{policy:?} {pressed:?}: {out:?}"
            );
            assert!(state.in_icons_view(), "{policy:?} {pressed:?}");
        }
    }
}

/// A button held with the pointer and a Keys key held from the keyboard
/// are let go when the view goes to icons, so nothing stays held behind
/// a control that is no longer drawn.
#[test]
fn a_held_press_is_let_go_on_the_way_out() {
    let (scene, map, none) = (scene(), map(), BTreeSet::new());
    let model = CanvasModel::new(&scene, &none).icons(Some(&map)).reduced_motion(true);
    let mut state = at_zoom(&scene, icons_edge() * 1.01);
    state.interaction = Interaction::Holding { module: 1, widget: 0 };
    state.key_holds[0] = Some(KeyHold {
        key: Key::Character('z'),
        module: 1,
        widget: 0,
        piano: Some(3),
    });
    let out = send(
        &model,
        &mut state,
        &wheel(-0.2),
        Some(Point::new(640.0, 360.0)),
        Instant::now(),
    );
    assert!(state.in_icons_view());
    assert!(
        out.contains(&CanvasEvent::ButtonReleased { module: 1, widget: 0 }),
        "{out:?}"
    );
    assert!(
        out.contains(&CanvasEvent::KeyUp {
            module: 1,
            widget: 0,
            key: 3
        }),
        "{out:?}"
    );
    assert!(matches!(state.interaction, Interaction::Idle));
    assert!(state.key_holds.iter().all(Option::is_none));
}
