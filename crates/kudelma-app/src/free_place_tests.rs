//! No edit leaves one tile on another (free-places.md), checked through the
//! headless window: the pointer, the keys, and each command that adds tiles.

use crate::ui_test::{Input, Ui};
use crate::{Message, probe_menu};
use kudelma_canvas::{BrowserPlacement, CanvasEvent, GRID, PortRef, is_free};
use kudelma_core::ModuleId;
use kudelma_patch::ModulePath;
use kudelma_ui_core::{Key, Modifiers, Point, PointerEvent, Rect, Vector};

/// A patch of two phase generators and the Transport, at these places in
/// grid steps, in a window of its own.
fn open(first: (f32, f32), second: (f32, f32)) -> (kudelma_test::TempDir, Ui) {
    let dir = kudelma_test::TempDir::new("free-place");
    let path = dir.join("patch.ron");
    let at = |(x, y): (f32, f32)| format!("position: Some(({:?}, {:?}))", x * GRID, y * GRID);
    let text = format!(
        r#"Patch(version: 1, metadata: Metadata(name: "Places"), modules: [
        (id: 1, kind: "core.phase.generator@1", {}),
        (id: 2, kind: "core.phase.generator@1", {}),
        (id: 3, kind: "core.clock.transport@1", {}),
    ])"#,
        at(first),
        at(second),
        at((0.0, 50.0)),
    );
    std::fs::write(&path, text).unwrap();
    let mut ui = Ui::open(path.to_str().unwrap());
    ui.redraw();
    (dir, ui)
}

/// The tile's place on the canvas.
fn bounds(ui: &Ui, id: u32) -> Rect {
    ui.app().session.scene.module(id).expect("a tile").bounds()
}

/// The place in the file and on the canvas, which must agree.
fn place(ui: &Ui, id: u32) -> Point {
    let (x, y) = ui.app().session.positions[&id];
    assert_eq!(bounds(ui, id).position(), Point::new(x, y));
    Point::new(x, y)
}

/// Checks that every tile shown has a grid step to every other.
fn assert_all_free(ui: &Ui) {
    let tiles: Vec<Rect> = ui.app().session.scene.modules().iter().map(|m| m.bounds()).collect();
    for (i, tile) in tiles.iter().enumerate() {
        let others: Vec<Rect> = [&tiles[..i], &tiles[i + 1..]].concat();
        assert!(is_free(&[*tile], &others), "{tile:?} is too near another tile");
    }
}

/// A world point in the window.
fn screen(ui: &mut Ui, world: Point) -> Point {
    let view = ui.canvas();
    let at = view.camera.to_screen(world);
    Point::new(view.bounds.x + at.x, view.bounds.y + at.y)
}

/// The middle of a tile's header, in the window.
fn header(ui: &mut Ui, id: u32) -> Point {
    let tile = bounds(ui, id);
    screen(ui, Point::new(tile.center_x(), tile.y + GRID * 0.5))
}

/// Presses on tile `id`'s header and moves it by `by` in the world, with
/// the button still down.
fn drag_held(ui: &mut Ui, id: u32, by: Vector) {
    let from = header(ui, id);
    let zoom = ui.canvas().camera.zoom;
    ui.move_to(from);
    ui.press();
    for part in [0.5, 1.0] {
        ui.move_to(Point::new(from.x + by.x * zoom * part, from.y + by.y * zoom * part));
    }
    ui.redraw();
}

/// The way from tile 1 to one grid step past the corner of tile 2.
fn onto_second(ui: &Ui) -> Vector {
    place(ui, 2) + Vector::new(GRID, GRID) - place(ui, 1)
}

/// While the button is down the tile follows the pointer, over another tile
/// too; on release it goes to the free place beside it, and the other tile
/// stays. The drag is one undo step, back to the start.
#[test]
fn a_drag_onto_a_tile_lands_beside_it_in_one_step() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    let (start, other) = (place(&ui, 1), place(&ui, 2));
    let by = onto_second(&ui);
    drag_held(&mut ui, 1, by);
    assert_eq!(place(&ui, 1), start + by, "it follows the pointer");
    ui.release();
    assert_all_free(&ui);
    assert_ne!(place(&ui, 1), start);
    assert_eq!(place(&ui, 2), other);
    ui.app_mut().undo();
    assert_eq!(place(&ui, 1), start);
    ui.app_mut().redo();
    assert_all_free(&ui);
}

/// A drag to a free place ends where the pointer left it.
#[test]
fn a_drag_to_a_free_place_stays_there() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    let by = Vector::new(2.0 * GRID, 3.0 * GRID);
    drag_held(&mut ui, 1, by);
    ui.release();
    assert_eq!(place(&ui, 1), Point::ORIGIN + by);
}

/// Escape during a drag puts the tile back, keeps the selection, and
/// leaves no undo step. The release after it does nothing.
#[test]
fn escape_puts_a_drag_back() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    let by = onto_second(&ui);
    drag_held(&mut ui, 1, by);
    // The pointer has the tile, so an arrow does not move it.
    ui.tap(Key::Right, Modifiers::default());
    assert_eq!(place(&ui, 1), Point::ORIGIN + by);
    ui.tap(Key::Escape, Modifiers::default());
    assert_eq!(place(&ui, 1), Point::ORIGIN);
    ui.release();
    assert_eq!(place(&ui, 1), Point::ORIGIN);
    assert!(ui.app().session.selection.contains(&1));
    assert!(ui.app().session.edits.history.undo_step().is_none());
}

/// A drag cut off, as when the window loses the keys, lands too.
#[test]
fn a_drag_cut_off_lands() {
    let cuts: [fn() -> Input; 2] = [Input::unfocused, || Input::pointer(PointerEvent::Lost)];
    for cut in cuts {
        let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
        let by = onto_second(&ui);
        drag_held(&mut ui, 1, by);
        ui.step(&[cut()]);
        assert_all_free(&ui);
    }
}

/// Two selected tiles move as one group and keep their arrangement, by a
/// drag and by keys.
#[test]
fn a_group_keeps_its_arrangement() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 5.0));
    let between = place(&ui, 2) - place(&ui, 1);
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1, 2])));
    let by = Point::new(0.0, 50.0 * GRID) - place(&ui, 1);
    drag_held(&mut ui, 1, by);
    ui.release();
    assert_all_free(&ui);
    assert_eq!(place(&ui, 2) - place(&ui, 1), between);
    ui.app_mut().undo();
    assert_eq!(place(&ui, 1), Point::ORIGIN);
    assert_eq!(place(&ui, 2) - place(&ui, 1), between);
}

/// An arrow step that would overlap goes on past the other tile, on the
/// same row, and undo takes it back in one step.
#[test]
fn an_arrow_goes_past_a_tile() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    let near = bounds(&ui, 2).x - GRID - bounds(&ui, 1).width;
    drag_held(&mut ui, 1, Vector::new(near, 0.0));
    ui.release();
    assert_eq!(place(&ui, 1), Point::new(near, 0.0));
    let heard = |ui: &mut Ui| {
        ui.a11y_tree()
            .node_by_id(&crate::a11y::tree::tile_id(1))
            .bounds()
            .unwrap()
            .x0
    };
    let (before, zoom) = (heard(&mut ui), ui.canvas().camera.zoom);
    ui.tap(Key::Right, Modifiers::default());
    let other = bounds(&ui, 2);
    let past = other.x + other.width + GRID;
    assert_eq!(place(&ui, 1), Point::new(past, 0.0));
    // A screen reader finds the tile where it ended.
    let moved = heard(&mut ui) - before;
    assert!((moved - f64::from((past - near) * zoom)).abs() < 1.0, "{moved}");
    ui.tap(Key::Left, Modifiers::default());
    assert_eq!(place(&ui, 1), Point::new(near, 0.0));
    ui.tap(Key::Left, Modifiers::default());
    assert_eq!(place(&ui, 1), Point::new(near - GRID, 0.0));
}

/// Opening never moves a tile, so an old patch with overlaps opens as it
/// was saved. A press moves nothing; a move puts the tile right.
#[test]
fn an_old_overlap_is_put_right_only_by_a_move() {
    let (_dir, mut ui) = open((0.0, 0.0), (2.0, 2.0));
    let second = Point::new(2.0 * GRID, 2.0 * GRID);
    assert_eq!((place(&ui, 1), place(&ui, 2)), (Point::ORIGIN, second));
    // A click moves nothing. It is on the other tile, so that the press
    // after it is no double-click.
    let at = header(&mut ui, 2);
    ui.move_to(at);
    ui.press();
    ui.release();
    assert_eq!((place(&ui, 1), place(&ui, 2)), (Point::ORIGIN, second));
    drag_held(&mut ui, 1, Vector::new(-GRID, 0.0));
    ui.release();
    assert_all_free(&ui);
    assert_eq!(place(&ui, 2), second);
}

/// Paste, duplicate, and an add at a point go to the free place nearest to
/// the wished one, each in one undo step.
#[test]
fn adds_and_pastes_go_beside_what_is_there() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    let count = ui.app().session.scene.modules().len();
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1])));
    let group = ui.app_mut().selected_group("copy", false).unwrap();
    type Edit = Box<dyn Fn(&mut crate::App)>;
    let edits: [Edit; 3] = [
        Box::new(|app| app.duplicate()),
        Box::new(move |app| app.add_group(&group, (GRID, GRID), "paste", "Pasted")),
        Box::new(|app| app.add_module(&kudelma_modules::phase::PHASE, Point::new(31.0 * GRID, GRID))),
    ];
    for edit in edits {
        edit(ui.app_mut());
        assert_eq!(ui.app().session.scene.modules().len(), count + 1);
        assert_all_free(&ui);
        let id = *ui.app().session.selection.iter().next().unwrap();
        let _ = place(&ui, id);
        ui.app_mut().undo();
        assert_eq!(ui.app().session.scene.modules().len(), count);
    }
}

/// Add scope beside a tile that is in the way goes to a free place.
#[test]
fn add_scope_goes_beside_what_is_there() {
    let (_dir, mut ui) = open((0.0, 0.0), (18.0, 0.0));
    let output = PortRef {
        module: 1,
        output: true,
        index: 0,
    };
    let world = ui.app().session.scene.port_position(output).unwrap();
    for probe in [probe_menu::Probe::Scope, probe_menu::Probe::Meter] {
        ui.app_mut().add_probe(probe, output, world);
        assert_all_free(&ui);
    }
}

/// A built-in, a slot, and a saved group inserted on a tile go beside it.
#[test]
fn inserts_go_beside_what_is_there() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    let on_first = BrowserPlacement::Pointer(Point::new(GRID, GRID));
    let app = ui.app_mut();
    app.session.selection = [1, 2].into();
    let mut group = app.selected_group("save", false).unwrap().to_patch();
    group.group = true;
    app.insert_builtin(&crate::builtin::ALL[0], on_first);
    assert_all_free(&ui);
    let role = kudelma_modules::registry().role("core.role.effect").unwrap();
    ui.app_mut().add_empty_slot(role, on_first);
    assert_all_free(&ui);
    ui.app_mut().insert_group(group, "Pair", &[], on_first);
    assert_all_free(&ui);
    assert_eq!(ui.app().session.scene.modules().len(), 7);
}

/// A member added to a layer goes beside the other members, also when the
/// place at their right is taken.
#[test]
fn a_new_member_goes_beside_the_others() {
    use crate::modes;
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1, 2])));
    ui.app_mut().make_subpatch();
    let tile = *ui.app().session.selection.iter().next().unwrap();
    let mode = kudelma_patch::Mode::Layer;
    ui.send(Message::Mode(modes::Message::SetMode { tile, mode }));
    for _ in 0..3 {
        ui.send(Message::Mode(modes::Message::AddMember(tile)));
    }
    let inside = ui.app().session.hierarchy.path_of(ModuleId(tile));
    ui.send(Message::OpenLevel(inside));
    ui.redraw();
    assert_eq!(ui.app().session.scene.modules().len(), 4);
    assert_all_free(&ui);
}

/// Inside a sub-patch the same rule holds, and Make sub-patch and Dissolve
/// leave every tile free at the level above.
#[test]
fn the_rule_holds_inside_a_sub_patch_and_around_it() {
    let (_dir, mut ui) = open((0.0, 0.0), (30.0, 0.0));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![1, 2])));
    ui.app_mut().make_subpatch();
    assert_all_free(&ui);
    let tile = *ui.app().session.selection.iter().next().unwrap();
    let inside = ui.app().session.hierarchy.path_of(ModuleId(tile));
    ui.send(Message::OpenLevel(inside));
    ui.redraw();
    let ids: Vec<u32> = ui.app().session.scene.modules().iter().map(|m| m.id).collect();
    let (first, second) = (ids[0], ids[1]);
    let by = place(&ui, second) + Vector::new(GRID, GRID) - place(&ui, first);
    drag_held(&mut ui, first, by);
    ui.release();
    assert_all_free(&ui);
    ui.send(Message::OpenLevel(ModulePath::root()));
    ui.send(Message::Canvas(CanvasEvent::Select(vec![tile])));
    ui.app_mut().dissolve_subpatch();
    assert_all_free(&ui);
}

/// A resize stops one grid step before the neighbour, and getting smaller
/// is not held back.
#[test]
fn a_resize_stops_before_the_neighbour() {
    let (_dir, mut ui) = open((0.0, 0.0), (60.0, 0.0));
    ui.app_mut()
        .add_module(&kudelma_modules::display::SCOPE, Point::new(30.0 * GRID, 0.0));
    let scope = *ui.app().session.selection.iter().next().unwrap();
    let least = bounds(&ui, scope);
    ui.send(Message::Canvas(CanvasEvent::Resize {
        module: scope,
        size: (60, (least.height / GRID) as u8),
    }));
    let other = bounds(&ui, 2);
    let tile = bounds(&ui, scope);
    assert_eq!(tile.x + tile.width, other.x - GRID);
    ui.send(Message::Canvas(CanvasEvent::Resize {
        module: scope,
        size: (1, 1),
    }));
    assert_eq!(bounds(&ui, scope), least);
    // Alt and an arrow: up to the neighbour, and no further.
    let steps = ((other.x - GRID - least.x - least.width) / GRID) as usize;
    for _ in 0..steps + 2 {
        ui.tap(Key::Right, Modifiers::ALT);
    }
    let tile = bounds(&ui, scope);
    assert_eq!(tile.x + tile.width, other.x - GRID);
    ui.send(Message::Canvas(CanvasEvent::Resize {
        module: scope,
        size: (1, 1),
    }));
    // The corner, dragged far over the neighbour, stops at the same place.
    let corner = Point::new(least.x + least.width - 3.0, least.y + least.height - 3.0);
    let (from, zoom) = (screen(&mut ui, corner), ui.canvas().camera.zoom);
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(from.x + 40.0 * GRID * zoom, from.y));
    ui.release();
    let tile = bounds(&ui, scope);
    assert_eq!(tile.x + tile.width, other.x - GRID);
    assert_all_free(&ui);
}

/// In one of our own patches, two tiles stand nearer than one grid step.
/// One slides along the other by an arrow and by a drag, and does not jump
/// past it.
#[test]
fn a_near_tile_of_our_own_patch_slides_along_its_neighbour() {
    let mut ui = Ui::open("phase-mod.ron");
    ui.redraw();
    let tiles: Vec<(u32, Rect)> = ui
        .app()
        .session
        .scene
        .modules()
        .iter()
        .map(|m| (m.id, m.bounds()))
        .collect();
    let step = Vector::new(GRID, 0.0);
    // One under the other, nearer than a step, with room at the right.
    let moved = |tile: Rect| Rect::new(tile.position() + step, tile.size());
    let (id, start) = *tiles
        .iter()
        .find(|(id, tile)| {
            let near = |other: Rect| !is_free(&[*tile], &[other]);
            let others = || tiles.iter().filter(|(other, _)| other != id).map(|(_, other)| *other);
            others().any(|other| near(other) && !is_free(&[moved(*tile)], &[other]))
                && others().all(|other| near(other) || is_free(&[moved(*tile)], &[other]))
                && others().all(|other| !moved(*tile).intersects(other))
        })
        .expect("a near pair in the patch");
    ui.centre_on(id);
    let at = header(&mut ui, id);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.tap(Key::Right, Modifiers::default());
    assert_eq!(place(&ui, id), start.position() + step, "the arrow goes one step");
    drag_held(&mut ui, id, Vector::new(-GRID, 0.0));
    ui.release();
    assert_eq!(place(&ui, id), start.position(), "and so does the drag");
}
