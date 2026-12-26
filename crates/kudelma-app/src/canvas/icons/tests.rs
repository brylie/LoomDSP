//! Icons view in the app: the map of every library patch, and the change
//! of view as the window shows it and a screen reader hears it
//! (zoom-to-icons.md).

use super::icon_map;
use crate::ui_test::Ui;
use kudelma_canvas::{IconMap, Scene};
use kudelma_core::EngineConfig;
use kudelma_patch::ModulePath;
use kudelma_style::DARK;
use kudelma_ui_core::{Point, Rect};
use std::collections::BTreeMap;

mod choices;

/// The canvas size the fit is measured on (zoom-to-icons.md, What was
/// measured).
const SCREEN: (f32, f32) = (1280.0, 720.0);

/// One library patch's top level as the app opens it: its scene, with the
/// places saved in the file, and its icon map.
struct Opened {
    /// The file's name.
    name: String,
    /// The tiles as the canvas shows them.
    scene: Scene,
    /// Icons view's map of them.
    map: IconMap,
}

/// Every patch in the library, opened as the app opens it.
fn library() -> Vec<Opened> {
    let folder = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths: Vec<_> = ["patch-library/patches", "examples/held"]
        .iter()
        .flat_map(|f| std::fs::read_dir(folder.join(f)).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let patch = kudelma_patch::Patch::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let prepared = patch
                .prepare(kudelma_modules::registry(), EngineConfig::default(), None)
                .unwrap();
            let (mut positions, mut sizes) = (BTreeMap::new(), BTreeMap::new());
            for (id, layout) in prepared.hierarchy.layouts(&prepared.patch) {
                if let Some(at) = layout.position {
                    positions.insert(id.0, at);
                }
                if let Some(size) = layout.size {
                    sizes.insert(id.0, size);
                }
            }
            let controller = &prepared.parts.controller;
            let hierarchy = &prepared.hierarchy;
            crate::layout::auto_layout_levels(controller, hierarchy, &sizes, &mut positions);
            let root = ModulePath::root();
            let scene = crate::scene::build(controller, hierarchy, &root, &positions, &sizes);
            let map = icon_map(controller, hierarchy, &root, &scene, &DARK, 1);
            let again = icon_map(controller, hierarchy, &root, &scene, &DARK, 1);
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert_eq!(map, again, "{name}: the same patch gives the same map (rule 3)");
            Opened { name, scene, map }
        })
        .collect()
}

/// True when `a` and `b` share more than a hair of area.
fn overlap(a: Rect, b: Rect) -> bool {
    a.intersection(b)
        .is_some_and(|both| both.size().width > 0.5 && both.size().height > 0.5)
}

/// For every library patch: rule 1 holds for each pair of modules, no two
/// icons share a place, names have no number, and at most 10 of 100 lines
/// go behind an icon. Prints how many patches fit whole on a 1,280 by
/// 720 px canvas as tiles at the edge and as icons at 100%, the numbers
/// the spec's "What was measured" gives.
#[test]
fn library_patches_fit_in_icons_view() {
    let opened = library();
    assert!(opened.len() > 40, "the library is read");
    let (mut tiles_fit, mut icons_fit) = (0, 0);
    let (mut lines, mut behind) = (0, 0);
    for Opened { name, scene, map } in &opened {
        let squares: Vec<(u32, Rect, Rect)> = map
            .icons
            .iter()
            .map(|icon| {
                let tile = scene.module(icon.module).expect("an icon has a tile").bounds();
                (icon.module, tile, icon.square)
            })
            .collect();
        assert_eq!(squares.len(), scene.modules().len(), "{name}: one icon per tile");
        for (i, &(a, tile_a, icon_a)) in squares.iter().enumerate() {
            for &(b, tile_b, icon_b) in &squares[i + 1..] {
                assert!(!overlap(icon_a, icon_b), "{name}: icons {a} and {b} share a place");
                let order = |tile: (f32, f32), icon: (f32, f32), what: &str| {
                    if tile.0 < tile.1 {
                        assert!(
                            icon.0 <= icon.1,
                            "{name}: {a} is {what} of {b} as a tile, not as an icon"
                        );
                    }
                    if tile.1 < tile.0 {
                        assert!(
                            icon.1 <= icon.0,
                            "{name}: {b} is {what} of {a} as a tile, not as an icon"
                        );
                    }
                };
                order((tile_a.x, tile_b.x), (icon_a.x, icon_b.x), "left");
                order((tile_a.y, tile_b.y), (icon_a.y, icon_b.y), "above");
            }
        }
        for icon in &map.icons {
            let title = &scene.module(icon.module).unwrap().title;
            assert!(
                title.starts_with(&icon.title),
                "{name}: the hover text is the tile's name"
            );
            assert!(
                !icon.title.ends_with(|c: char| c.is_ascii_digit()) || icon.title == *title,
                "{name}: no number in {}",
                icon.title
            );
            let drawn: Vec<&str> = icon.name.iter().map(|(_, line)| line.as_str()).collect();
            assert!(
                !drawn
                    .iter()
                    .any(|line| line.chars().any(|c| c.is_ascii_digit()) && !title.starts_with(*line)),
                "{name}: no number in {drawn:?} (rule 10)"
            );
        }
        // Each name is one line, closer to its own square than to the one
        // above, and no two names in a row overlap (rule 5).
        for icon in &map.icons {
            assert!(icon.name.len() <= 1, "{name}: {:?} is one line", icon.name);
        }
        let named: Vec<(Rect, Rect)> = map
            .icons
            .iter()
            .filter_map(|icon| {
                let (at, line) = icon.name.first()?;
                let width = kudelma_style::text::text_width(line, map.text_size);
                let height = map.text_size * DARK.type_scale.line_height;
                let rect = Rect::new(
                    Point::new(at.x - width / 2.0, at.y - height),
                    kudelma_ui_core::Size::new(width, height),
                );
                Some((rect, icon.square))
            })
            .collect();
        for (i, &(a, own_square)) in named.iter().enumerate() {
            for &(b, _) in &named[i + 1..] {
                assert!(!overlap(a, b), "{name}: two names overlap: {a:?} {b:?}");
            }
            let own = own_square.y - (a.y + a.size().height);
            let across = |square: &Rect| square.x < a.x + a.size().width && a.x < square.x + square.size().width;
            for icon in map
                .icons
                .iter()
                .filter(|icon| icon.square.y < own_square.y && across(&icon.square))
            {
                let gap = a.y - (icon.square.y + icon.square.size().height);
                assert!(
                    gap >= 2.0 * own,
                    "{name}: a name is {gap} px under the square above and {own} px over its own"
                );
            }
        }
        for line in &map.lines {
            lines += 1;
            // One smooth curve, level at both ends, with at most one point
            // between them, and no corner there (rule 7).
            assert!((1..=2).contains(&line.steps.len()), "{name}: {line:?}");
            let level = |a: Point, b: Point| (a.y - b.y).abs() < 0.01;
            match line.steps.as_slice() {
                [kudelma_canvas::IconStep::Line(to)] => assert!(level(line.start, *to), "{name}: {line:?}"),
                [kudelma_canvas::IconStep::Curve([a, _, _])] | [kudelma_canvas::IconStep::Curve([a, _, _]), _]
                    if !level(line.start, *a) =>
                {
                    panic!("{name}: does not leave level: {line:?}")
                }
                _ => {}
            }
            match line.steps.as_slice() {
                [.., kudelma_canvas::IconStep::Curve([_, b, to])] => assert!(level(*b, *to), "{name}: {line:?}"),
                [.., kudelma_canvas::IconStep::Line(_)] if line.steps.len() == 1 => {}
                _ => panic!("{name}: a straight piece in a curve: {line:?}"),
            }
            if let [
                kudelma_canvas::IconStep::Curve([_, b, at]),
                kudelma_canvas::IconStep::Curve([a, _, _]),
            ] = line.steps.as_slice()
            {
                let cross = (at.x - b.x) * (a.y - at.y) - (at.y - b.y) * (a.x - at.x);
                let long = b.distance(*at) * at.distance(*a);
                assert!(
                    cross.abs() <= 0.01 * long.max(1.0),
                    "{name}: a corner at the middle point: {line:?}"
                );
            }
            let points = kudelma_canvas::line_points(line);
            let (start, end) = (points[0], points[points.len() - 1]);
            let hit = |square: Rect| {
                let inner = square.expand(-2.0);
                !square.contains(start)
                    && !square.contains(end)
                    && !square.expand(1.0).contains(start)
                    && !square.expand(1.0).contains(end)
                    && points.iter().any(|&at| inner.contains(at))
            };
            if map.icons.iter().any(|icon| hit(icon.square)) {
                behind += 1;
            }
        }
        let bounds = scene.bounds().unwrap_or_default();
        let edge = kudelma_canvas::icons_edge();
        if bounds.size().width * edge <= SCREEN.0 && bounds.size().height * edge <= SCREEN.1 {
            tiles_fit += 1;
        }
        if map.size.width <= SCREEN.0 && map.size.height <= SCREEN.1 {
            icons_fit += 1;
        }
    }
    println!(
        "{} patches: {tiles_fit} fit as tiles at {:.1}%, {icons_fit} as icons at 100%; {behind} of {lines} lines behind an icon",
        opened.len(),
        kudelma_canvas::icons_edge() * 100.0
    );
    assert!(behind * 10 <= lines, "{behind} of {lines} lines go behind an icon");
    assert!(icons_fit >= tiles_fit, "icons view fits at least the patches tiles do");
}

/// Zooming out past the edge shows icons view, says so once, and leaves
/// the patch as it was; zooming back in shows the tiles and says that.
#[test]
fn zooming_out_shows_icons_and_says_so_once() {
    let mut ui = Ui::open("fm-feedback.ron");
    let _ = ui.redraw();
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    let _ = listener.hears(&mut ui);
    let dirty = ui.app().session.edits.history.is_saved();
    let undo = ui.app().session.edits.history.len();

    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    assert!(ui.app().session.icons.map.is_some(), "with its map");
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.len(), 1, "said once: {heard:?}");
    assert!(heard[0].starts_with("Icons. "), "{heard:?}");

    ui.zoom_canvas(1.0);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(!ui.app().session.icons.shown, "tiles view is back");
    assert!(ui.app().session.icons.map.is_none(), "the map is dropped past the edge");
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.len(), 1, "said once: {heard:?}");
    assert!(heard[0].starts_with("Tiles. "), "{heard:?}");
    assert_eq!(
        ui.app().session.edits.history.is_saved(),
        dirty,
        "no change to the patch (rule 17)"
    );
    assert_eq!(ui.app().session.edits.history.len(), undo, "no undo step (rule 17)");
}

/// At the default zoom the app builds no map, so a patch played as tiles
/// never pays for icons view.
#[test]
fn no_map_at_the_default_zoom() {
    let mut ui = Ui::open("fm-feedback.ron");
    ui.zoom_canvas(1.0);
    assert!(ui.app().session.icons.map.is_none());
}

/// In icons view a screen reader finds each module as its icon, where the
/// icon is drawn, with no ports or controls inside, since none is drawn
/// (zoom-to-icons.md, rules 18 and 20).
#[test]
fn a_screen_reader_finds_the_icons() {
    let mut ui = Ui::open("fm-feedback.ron");
    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    let map = ui.app().session.icons.map.clone().expect("the map");
    let view = ui.canvas();
    let tree = ui.a11y_tree();
    for icon in &map.icons {
        let id = crate::a11y::tree::tile_id(icon.module);
        let node = tree.node_by_id(&id);
        assert_eq!(node.name().map(|name| name.starts_with(&icon.title)), Some(true));
        let at = view.icon_to_window(icon.square).expect("icons view's camera");
        let bounds = node.bounds().expect("the icon's place");
        assert!(
            (bounds.x0 - f64::from(at.x)).abs() < 1.0,
            "{}: {bounds:?} at {at:?}",
            icon.title
        );
        assert!(
            (bounds.y0 - f64::from(at.y)).abs() < 1.0,
            "{}: {bounds:?} at {at:?}",
            icon.title
        );
        assert_eq!(
            tree.parts_under(&id),
            std::slice::from_ref(&id),
            "{}: nothing inside an icon",
            icon.title
        );
    }
}

/// A focused knob gives its focus to its module's icon on the way out,
/// and has it again on the way back in (rule 18).
#[test]
fn a_focused_knob_gives_its_focus_to_the_icon() {
    let mut ui = Ui::open("fm-feedback.ron");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot
        .tiles
        .iter()
        .find(|tile| !tile.widgets.is_empty())
        .expect("a tile with a control");
    let module = tile.id;
    let knob = ui
        .app()
        .a11y_widget_ids(&snapshot)
        .get(module, 0)
        .expect("the control's UI ID")
        .clone();
    ui.app_mut().effect(kudelma_ui::Effects::focus(knob.clone()));
    ui.send(crate::Message::Tick);
    let _ = ui.redraw();
    assert_eq!(ui.canvas_focused_control(), Some((module, 0)));

    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    let icon = crate::a11y::tree::tile_id(module);
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&icon), "the icon has the focus");

    ui.zoom_canvas(1.0);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(!ui.app().session.icons.shown, "tiles view is back");
    assert_eq!(
        ui.canvas_focused_control(),
        Some((module, 0)),
        "the knob has the focus again"
    );
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&knob));
}

/// F on a patch too large to fit as tiles, from the default zoom, where no
/// map was built yet, ends in icons view with the whole patch in sight.
#[test]
fn frame_from_the_default_zoom_shows_a_large_patch_as_icons() {
    let mut ui = Ui::open("broken-beat.ron");
    ui.zoom_canvas(1.0);
    assert!(ui.app().session.icons.map.is_none(), "no map at the default zoom");
    let view = ui.canvas();
    ui.move_to(view.bounds.center());
    ui.tap(kudelma_ui_core::Key::Character('f'), kudelma_ui_core::Modifiers::NONE);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    let map = ui.app().session.icons.map.clone().expect("the map");
    let view = ui.canvas();
    for icon in &map.icons {
        let at = view.icon_to_window(icon.square).expect("icons view's camera");
        assert!(
            view.bounds.contains(Point::new(at.x, at.y))
                && view.bounds.contains(Point::new(at.x + at.width, at.y + at.height)),
            "{} is in sight: {at:?} in {:?}",
            icon.title,
            view.bounds
        );
    }
}

/// A screen reader finds a module by its name in icons view, hears what
/// feeds it, clicks it, and Enter goes back to tiles at the Full step with its first control
/// focused, in the tree, so the player reaches its first knob
/// (zoom-to-icons.md, rule 18 and Acceptance criteria).
#[test]
fn enter_on_an_icon_reaches_its_first_knob() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("fm-feedback.ron");
    let snapshot = ui.app().ui_snapshot();
    let fed = |id: u32| ui.app().session.scene.cables().iter().any(|cable| cable.to.0 == id);
    let tile = snapshot
        .tiles
        .iter()
        .find(|tile| !tile.widgets.is_empty() && fed(tile.id))
        .expect("a fed tile with a control");
    let module = tile.id;
    let first = ui
        .app()
        .session
        .scene
        .module(module)
        .and_then(|tile| tile.panel.widgets.iter().position(|widget| widget.is_focus_stop()))
        .expect("its first control");
    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    let name = ui
        .app()
        .session
        .icons
        .map
        .as_ref()
        .and_then(|map| map.icon(module))
        .map(|icon| icon.title.clone());
    let icon = crate::a11y::tree::tile_id(module);
    let tree = ui.a11y_tree();
    let found = tree.node_by_id(&icon);
    assert_eq!(
        found
            .name()
            .map(|heard| heard.starts_with(name.as_deref().unwrap_or("?"))),
        Some(true),
        "found by its name"
    );
    let heard = format!("{} {}", found.name().unwrap_or(""), found.description().unwrap_or(""));
    assert!(heard.contains("From "), "says what feeds it: {heard}");
    ui.a11y_action(&icon, accesskit::Action::Click);
    let _ = ui.redraw();
    assert_eq!(ui.app().session.selection, [module].into());
    let _ = ui.tap(Key::Enter, Modifiers::NONE);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    let _ = ui.redraw();
    assert!(!ui.app().session.icons.shown, "tiles view is back");
    assert!(
        ui.canvas().camera.zoom >= DARK.detail_zooms().full - 1e-4,
        "{}",
        ui.canvas().camera.zoom
    );
    assert_eq!(ui.canvas_focused_control(), Some((module, first)));
    let knob = ui
        .app()
        .a11y_widget_ids(&ui.app().ui_snapshot())
        .get(module, first)
        .expect("the control's UI ID")
        .clone();
    assert_eq!(
        ui.a11y_tree().focused().ui_id(),
        Some(&knob),
        "the first knob has the focus"
    );
}

/// A value change while zoomed out, or a scene built again with the same
/// tiles and cables, asks for no new map; a move of a tile does (rule 4).
#[test]
fn a_value_change_builds_no_new_map() {
    let mut ui = Ui::open("fm-feedback.ron");
    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    let asked = ui.app().session.icons.request;
    let plans = ui.app().session.icons.plans;
    let generation = ui.app().session.scene.generation();
    let (module, widget) = {
        let scene = &ui.app().session.scene;
        let tile = scene
            .modules()
            .iter()
            .find(|tile| tile.panel.widgets.iter().any(|widget| widget.is_focus_stop()))
            .expect("a tile with a control");
        let widget = tile.panel.widgets.iter().position(|widget| widget.is_focus_stop());
        (tile.id, widget.expect("its control"))
    };
    let _ = ui
        .app_mut()
        .send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::SetControl {
            module,
            widget,
            position: 0.3,
            part: kudelma_canvas::ControlPart::Main,
        }));
    let _ = ui.redraw();
    assert_eq!(ui.app().session.icons.request, asked, "no new map for a value");
    // A scene built again with the same tiles and cables, as after an edit
    // that changes no place: a new generation, but the same structure.
    ui.app_mut().refresh_scene();
    let _ = ui.redraw();
    assert_ne!(
        ui.app().session.scene.generation(),
        generation,
        "the scene was built again"
    );
    assert_eq!(
        ui.app().session.icons.request,
        asked,
        "no new map for the same structure"
    );
    assert_eq!(ui.app().session.icons.plans, plans, "the level was not read again");
    // A tile that moves changes the structure, so a map is asked for.
    ui.app_mut().session.positions.insert(module, (5000.0, 0.0));
    ui.app_mut().commit();
    let _ = ui.redraw();
    assert!(ui.app().session.icons.request > asked, "a move asks for a new map");
}

/// A focused port gives its focus to its module's icon on the way out,
/// with no click, and has it again on the way back in; after an arrow to
/// another icon, it does not (rule 18).
#[test]
fn a_focused_port_gives_its_focus_to_the_icon() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("fm-feedback.ron");
    let module = ui
        .app()
        .session
        .scene
        .modules()
        .iter()
        .find(|tile| !tile.outputs.is_empty())
        .map(|tile| tile.id)
        .expect("a module with an output");
    let port = kudelma_canvas::PortRef {
        module,
        output: true,
        index: 0,
    };
    ui.app_mut().focus_canvas_port(port);
    let _ = ui.redraw();
    let on_port = ui
        .a11y_tree()
        .focused()
        .ui_id()
        .cloned()
        .expect("the port has the focus");
    let icon = crate::a11y::tree::tile_id(module);
    assert_ne!(on_port, icon, "the port, not its tile");

    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(ui.app().session.icons.shown, "icons view shows");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&icon), "the icon has the focus");

    ui.zoom_canvas(1.0);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert!(!ui.app().session.icons.shown, "tiles view is back");
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&on_port), "the port again");

    // Out again, and an arrow to another icon: the port is let go.
    ui.zoom_canvas(kudelma_canvas::icons_edge() * 0.8);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    ui.app_mut().session.selection = [module].into();
    let _ = ui.redraw();
    let _ = ui.tap(Key::Right, Modifiers::NONE);
    let _ = ui.tap(Key::Down, Modifiers::NONE);
    let moved = ui.app().session.selection.clone();
    assert!(moved.iter().any(|&m| m != module), "the arrows moved: {moved:?}");
    ui.zoom_canvas(1.0);
    let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
    assert_ne!(ui.a11y_tree().focused().ui_id(), Some(&on_port), "the port is let go");
    assert_eq!(ui.app().session.outline.focus_port, None);
}
