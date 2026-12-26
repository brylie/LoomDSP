use super::*;
use kudelma_modules::{display, fx, osc, phase, time};

mod words;

fn modules() -> Vec<&'static ModuleDescriptor> {
    kudelma_modules::registry().iter().collect()
}

fn ids(found: &[&'static ModuleDescriptor]) -> Vec<&'static str> {
    found.iter().map(|d| d.id).collect()
}

#[test]
fn empty_query_lists_every_module_by_family_then_name() {
    let all = modules();
    let found = search(&all, "  ");
    assert_eq!(found.len(), all.len());
    let keys: Vec<_> = found.iter().map(|d| (d.family, d.name)).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
}

/// A family's name finds its modules, and a category still finds
/// its own (ADR-0029).
#[test]
fn family_and_category_names_both_match() {
    let all = modules();
    let modulation = search(&all, "modulation");
    let family = all
        .iter()
        .filter(|d| d.family == kudelma_core::Family::Modulation)
        .count();
    assert!(
        modulation.len() >= family && family >= 3,
        "{} of {family}",
        modulation.len()
    );
    assert!(
        search(&all, "filters and effects")
            .iter()
            .any(|d| d.id == time::DELAY.id)
    );
    assert!(search(&all, "oscillator").iter().any(|d| d.id == osc::OSCILLATOR.id));
}

#[test]
fn a_name_that_starts_with_the_query_comes_first() {
    assert_eq!(search(&modules(), "saw")[0].id, osc::OSCILLATOR.id);
    // "Phase Generator", "Phase Mirror", "Phase Ratio", and the others begin with
    // "phase" as a whole word, and sort after it by name. "Phaser" only
    // starts with it, so it comes after them all.
    let found = ids(&search(&modules(), "phase"));
    assert_eq!(
        found[..7],
        [
            phase::PHASE.id,
            phase::MIRROR.id,
            phase::SCALE.id,
            phase::SHIFT.id,
            phase::SPAN.id,
            phase::SPLIT.id,
            phase::WARP.id
        ]
    );
    let phaser = found.iter().position(|&id| id == fx::phaser::PHASER.id).unwrap();
    let warp = found.iter().position(|&id| id == phase::WARP.id).unwrap();
    assert!(phaser > warp, "{found:?}");
}

/// A query that is a whole word later in a name ranks above a name that
/// only starts with it: "meter" is a whole word of "Level Meter".
#[test]
fn a_whole_word_ranks_above_a_bare_start() {
    assert_eq!(rank("Phase", "phase"), 4);
    assert_eq!(rank("Phase Mirror", "phase"), 4);
    assert_eq!(rank("Level Meter", "meter"), 3);
    assert_eq!(rank("Phaser", "phase"), 2);
    assert_eq!(rank("Phase Mirror", "mirr"), 1);
    assert_eq!(rank("Sine", "phase"), 0);
}

#[test]
fn a_word_in_the_name_ranks_above_a_match_elsewhere() {
    // "mirr" starts a word of "Phase Mirror".
    assert_eq!(search(&modules(), "mirr")[0].id, phase::MIRROR.id);
    // "meter" starts a word of "Level Meter" and is in its ID.
    assert_eq!(search(&modules(), "meter")[0].id, display::METER.id);
}

#[test]
fn every_query_word_must_match() {
    let found = search(&modules(), "osc saw");
    assert_eq!(ids(&found), [osc::OSCILLATOR.id]);
    // "pink" is in Noise's description only; the Chaotic source also says
    // "noise", so the second word must be one only Noise has.
    let found = search(&modules(), "oscillator pink");
    assert_eq!(ids(&found), [osc::NOISE.id]);
}

/// A player looking for ping-pong finds the Delay, whose Ping-pong knob
/// bounces the repeats between the sides.
#[test]
fn ping_pong_finds_the_delay() {
    for query in ["ping", "ping-pong", "Ping-pong"] {
        assert!(
            ids(&search(&modules(), query)).contains(&fx::delay::DELAY.id),
            "{query}"
        );
    }
}

#[test]
fn case_does_not_matter() {
    let found = search(&modules(), "FILTER");
    assert!(!found.is_empty());
    let filters = modules().into_iter().filter(|d| d.category == "Filter").count();
    assert_eq!(found.iter().filter(|d| d.category == "Filter").count(), filters);
}

#[test]
fn no_match_lists_nothing_and_enter_adds_nothing() {
    let mut browser = Browser::open(modules(), Point::ORIGIN, Point::ORIGIN, Rect::default());
    let _ = browser.update(Message::Query("zzzz".into()));
    assert!(browser.results.is_empty());
    assert!(matches!(browser.update(Message::Submit).0, Outcome::Stay));
    assert!(matches!(browser.update(Message::Key(Nav::Down)).0, Outcome::Stay));
}

#[test]
fn enter_adds_the_highlighted_module_at_the_snapped_point() {
    let area = Rect::new(Point::ORIGIN, kudelma_ui_core::Size::new(1000.0, 800.0));
    let mut browser = Browser::open(modules(), Point::new(100.4, 29.0), Point::ORIGIN, area);
    let _ = browser.update(Message::Query("saw".into()));
    match browser.update(Message::Submit).0 {
        Outcome::Add(d, at) => {
            assert_eq!(d.id, osc::OSCILLATOR.id);
            // The nearest grid corner to the pointer.
            let g = kudelma_canvas::GRID;
            assert_eq!(at, Point::new(5.0 * g, 1.0 * g).into());
        }
        other => panic!("expected an add, got {other:?}"),
    }
}

#[test]
fn arrows_move_the_highlight_and_stop_at_the_ends() {
    let mut browser = Browser::open(modules(), Point::ORIGIN, Point::ORIGIN, Rect::default());
    let last = browser.results.len() - 1;
    let _ = browser.update(Message::Key(Nav::Up));
    assert_eq!(browser.highlight(), 0);
    let _ = browser.update(Message::Key(Nav::Down));
    assert_eq!(browser.highlight(), 1);
    // As many pages as it takes, so a new module does not break this test.
    for _ in 0..browser.results.len() {
        let _ = browser.update(Message::Key(Nav::PageDown));
    }
    assert_eq!(browser.highlight(), last);
    let _ = browser.update(Message::Key(Nav::Down));
    assert_eq!(browser.highlight(), last);
    // A page is the list's height; with no heading in it, that is the
    // nearest whole number of rows and the spacing under them.
    let _ = browser.update(Message::Key(Nav::PageUp));
    let rows = (LIST_HEIGHT / (ROW_HEIGHT + crate::style::SPACE_SMALL)).round() as usize;
    let headings = browser.model().headings.iter().filter(|h| h.row > last - rows).count();
    assert_eq!(headings, 0, "the last page holds no heading, so it counts rows only");
    assert_eq!(browser.highlight(), last - rows);
    // A new query highlights the first result again.
    let _ = browser.update(Message::Query("a".into()));
    assert_eq!(browser.highlight(), 0);
}

#[test]
fn escape_and_a_click_outside_close_without_adding() {
    let mut browser = Browser::open(modules(), Point::ORIGIN, Point::ORIGIN, Rect::default());
    assert!(matches!(browser.update(Message::Key(Nav::Escape)).0, Outcome::Close));
    assert!(matches!(browser.update(Message::Close).0, Outcome::Close));
}

#[test]
fn the_panel_stays_inside_the_canvas() {
    let area = Rect::new(Point::new(0.0, 40.0), kudelma_ui_core::Size::new(1000.0, 700.0));
    assert_eq!(inside(Point::new(100.0, 100.0), area), Point::new(100.0, 100.0));
    let corner = inside(Point::new(990.0, 730.0), area);
    assert_eq!(corner, Point::new(1000.0 - WIDTH, 740.0 - HEIGHT));
}

/// `count` library items, named so a search for "zz-lib" finds only them.
fn library_items(count: usize) -> Vec<LibraryItem> {
    (0..count)
        .map(|i| LibraryItem {
            path: std::path::PathBuf::from(format!("zz-lib {i:02}.ron")),
            library: format!("zz-lib {i:02}.ron"),
            name: format!("zz-lib {i:02}"),
            roles: Vec::new(),
            group: false,
        })
        .collect()
}

/// A browser over every module and every role, with `library` read.
fn with_roles(library: Vec<LibraryItem>) -> Browser {
    let roles = kudelma_modules::registry().roles().collect();
    let mut browser = Browser::open(modules(), Point::ORIGIN, Point::ORIGIN, Rect::default()).with_roles(roles);
    let _ = browser.update(Message::Library(library));
    browser
}

/// A library item that declares `roles`.
fn item_with_roles(name: &str, roles: &[&str]) -> LibraryItem {
    LibraryItem {
        path: std::path::PathBuf::from(format!("{name}.ron")),
        library: format!("{name}.ron"),
        name: name.to_string(),
        roles: roles.iter().map(ToString::to_string).collect(),
        group: false,
    }
}

/// The slot rows' role names, in list order.
fn slot_names(browser: &Browser) -> Vec<&'static str> {
    browser.slot_rows().into_iter().map(|(_, role)| role.name).collect()
}

/// One slot row per role a registered module fills, by name, after the
/// modules and before the library items; Voice has no part yet, so no row
/// (sub-patches.md, Empty slots).
#[test]
fn slot_rows_list_the_roles_a_part_fills_after_the_modules() {
    let browser = with_roles(vec![item_with_roles("Pad", &[])]);
    assert_eq!(
        slot_names(&browser),
        ["Effect", "Envelope", "Filter", "Modulator", "Shaper", "Sound source"]
    );
    let modules = browser.results().len();
    let rows: Vec<usize> = browser.slot_rows().into_iter().map(|(row, _)| row).collect();
    assert_eq!(rows, (modules..modules + 6).collect::<Vec<_>>());
    assert_eq!(browser.library_rows()[0].0, modules + 6);
    let filter = &browser.model().rows[modules + 2];
    assert_eq!(filter.name, "Filter slot");
    // Under its heading, the slot row leaves out the mark it says.
    assert_eq!(filter.mark, "");
    assert_eq!(filter.group, Some(SLOTS_HEADING));
    assert!(!filter.library, "a slot row has no menu");
    assert_eq!(filter.id, list_id().with("role").with("core.role.filter"));
}

/// A library item adds the slot rows of the roles it declares, once each,
/// when the registry knows them: an unknown role or a newer version adds
/// nothing and does not panic.
#[test]
fn a_library_item_adds_rows_only_for_roles_the_registry_knows() {
    let browser = with_roles(vec![
        item_with_roles("Voice", &["core.role.voice@1", "core.role.voice@1"]),
        item_with_roles("Fuzz", &["core.role.shaper@1"]),
        item_with_roles("Bad", &["core.role.nonsense@1", "core.role.filter@99", "not a kind"]),
    ]);
    let names = slot_names(&browser);
    assert_eq!(names.iter().filter(|n| **n == "Voice").count(), 1, "{names:?}");
    assert!(names.contains(&"Shaper"));
    assert_eq!(names.len(), 7, "{names:?}");
}

/// The highlight stays on its row, by UI ID, when the library's items
/// arrive and add a slot row above it. The modules here leave out every
/// module that fills the Shaper role, so only the library's item fills it.
#[test]
fn the_highlight_stays_on_its_row_when_the_library_arrives() {
    let roles = kudelma_modules::registry().roles().collect();
    let modules: Vec<_> = modules()
        .into_iter()
        .filter(|d| !d.roles.iter().any(|fills| fills.role.id == "core.role.shaper"))
        .collect();
    let mut browser = Browser::open(modules, Point::ORIGIN, Point::ORIGIN, Rect::default()).with_roles(roles);
    let _ = browser.update(Message::Query("slot".into()));
    let source = browser
        .slot_rows()
        .into_iter()
        .find(|(_, role)| role.id == "core.role.source")
        .unwrap()
        .0;
    for _ in 0..source {
        let _ = browser.update(Message::Key(Nav::Down));
    }
    let before = browser.model().rows[browser.model().highlight.unwrap()].id.clone();
    assert_eq!(before, list_id().with("role").with("core.role.source"));
    let _ = browser.update(Message::Library(vec![item_with_roles("Fuzz", &["core.role.shaper@1"])]));
    let after = browser.model().rows[browser.model().highlight.unwrap()].id.clone();
    assert_eq!(after, before, "the Wave Shaper row came in above it");
    assert_eq!(browser.fresh_model(), *browser.model());
}

/// A slot row is found by its role's name, by `slot`, and by its kind; the
/// area under the list says what it does, and a thru role that it passes
/// its input through; picking it adds an empty slot.
#[test]
fn a_slot_row_is_found_described_and_picked() {
    let mut browser = with_roles(Vec::new());
    let _ = browser.update(Message::Query("filter slot".into()));
    assert_eq!(slot_names(&browser), ["Filter"]);
    let _ = browser.update(Message::Query("core.role.envelope".into()));
    assert_eq!(slot_names(&browser), ["Envelope"]);
    let _ = browser.update(Message::Query("slot".into()));
    assert_eq!(slot_names(&browser).len(), 6);
    let _ = browser.update(Message::Query("filter slot".into()));
    let at = browser.slot_rows()[0].0;
    let _ = browser.update(Message::Hover(at));
    let about = browser.model().about.clone().unwrap();
    assert_eq!(
        about.text,
        "Shapes the spectrum of a signal around a cutoff frequency. Add an empty slot, then swap a part in \
         from its menu or the inspector. While empty, it passes its input through."
    );
    assert_eq!(about.detail, "core.role.filter@1");
    match browser.update(Message::Pick(at)).0 {
        Outcome::AddSlot(role, _) => assert_eq!(role.id, "core.role.filter"),
        other => panic!("expected an empty slot, got {other:?}"),
    }
}

/// A descriptive word can complete a multi-word query. A direct name
/// match still leads another module found through its description.
#[test]
fn descriptions_match_below_names() {
    let all = modules();
    let found = search(&all, "noise");
    assert_eq!(found[0].id, osc::NOISE.id);
    assert!(found[1..].iter().any(|d| d.description.contains("noise")));
    assert!(search(&all, "all-pass REVERB").iter().any(|d| d.name == "Diffuser"));
}

/// Adding the same module twice through the toolbar gives each tile
/// visible space. Redo restores the position chosen by that add.
#[test]
fn toolbar_adds_two_tiles_without_covering_transport_or_each_other() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::with_app(crate::tests::app());
    for _ in 0..2 {
        ui.click_text("Add module");
        ui.redraw();
        ui.typewrite("noise");
        ui.tap(Key::Enter, Modifiers::NONE);
    }
    let visible = {
        let canvas = ui.canvas();
        canvas.camera.visible(canvas.bounds.size())
    };
    let tiles = ui.app().session.scene.modules();
    assert_eq!(tiles.iter().filter(|t| t.title.starts_with("Noise ")).count(), 2);
    for (i, tile) in tiles.iter().enumerate() {
        let rect = tile.bounds();
        assert!(tiles[..i].iter().all(|other| !other.bounds().intersects(rect)));
        if tile.title.starts_with("Noise ") {
            assert!(visible.x <= rect.x && visible.y <= rect.y);
            assert!(visible.x + visible.width >= rect.x + rect.width);
            assert!(visible.y + visible.height >= rect.y + rect.height);
        }
    }
    let id = *ui.app().session.selection.first().unwrap();
    let placed = ui.app().session.positions[&id];
    ui.send(crate::Message::Undo);
    assert!(ui.app().session.scene.module(id).is_none());
    ui.send(crate::Message::Redo);
    assert_eq!(ui.app().session.positions[&id], placed);
}

/// Alt+Enter on a module's row opens nothing, as the menu key does there,
/// and never adds the module as Enter does: it is the menu key, not Enter.
#[test]
fn alt_enter_on_a_module_row_adds_nothing() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let before = ui.app().session.scene.modules().len();
    ui.send(crate::Message::OpenBrowser);
    let _ = ui.redraw();
    ui.send(crate::Message::Browser(Message::Query("svf".into())));
    let _ = ui.redraw();
    let _ = ui.tap(Key::Enter, Modifiers::ALT);
    let browser = ui.app().overlays.browser().expect("still open");
    assert_eq!(browser.model().menu, None, "a module row has no menu");
    assert_eq!(ui.app().session.scene.modules().len(), before, "nothing added");
}

/// Shift+F10, the menu key, and Alt+Enter, typed in the search field, open
/// the highlighted library row's menu through the window's own key path,
/// and the canvas under the browser opens no tile menu for its selected
/// tile.
#[test]
fn the_menu_keys_open_a_library_rows_menu_from_the_field() {
    use kudelma_ui_core::{Key, Modifiers};
    for (key, modifiers) in [
        (Key::F10, Modifiers::SHIFT),
        (Key::ContextMenu, Modifiers::NONE),
        (Key::Enter, Modifiers::ALT),
    ] {
        let mut ui = crate::ui_test::Ui::open("subtractive.ron");
        let _ = ui
            .app_mut()
            .send(crate::Message::Canvas(crate::CanvasEvent::Select(vec![4])));
        ui.send(crate::Message::OpenBrowser);
        let _ = ui.redraw();
        ui.send(crate::Message::Browser(Message::Library(library_items(2))));
        ui.send(crate::Message::Browser(Message::Query("zz-lib".into())));
        let _ = ui.redraw();
        let _ = ui.tap(key, modifiers);
        let browser = ui.app().overlays.browser().expect("still open");
        assert_eq!(browser.model().menu, Some(0), "{key:?}: the first row's menu");
        assert_eq!(browser.model().menu_highlight, Some(0), "{key:?}: on its item");
        assert!(
            ui.app().overlays.tile_menu().is_none(),
            "{key:?}: no tile menu under it"
        );
    }
}

/// A right-click on empty canvas opens the browser there, and the module
/// Enter adds has its top-left at the click, snapped to the grid, as after
/// a double-click (module-browser.md, Opening the browser and Adding).
#[test]
fn a_right_click_on_empty_canvas_opens_the_browser_and_adds_there() {
    use kudelma_canvas::{GRID, Hit};
    use kudelma_ui_core::{Key, Modifiers, Point};
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let view = ui.canvas();
    let world_of = |at: Point| {
        view.camera
            .to_world(Point::new(at.x - view.bounds.x, at.y - view.bounds.y))
    };
    // A point well clear of every tile, port, and cable.
    let empty = (1..20)
        .flat_map(|i| (1..20).map(move |j| (i, j)))
        .map(|(i, j)| {
            Point::new(
                view.bounds.x + view.bounds.width * i as f32 / 20.0,
                view.bounds.y + view.bounds.height * j as f32 / 20.0,
            )
        })
        .find(|&at| matches!(ui.app().session.scene.hit(world_of(at), 2.0 * GRID), Hit::Nothing))
        .expect("an empty place on the canvas");
    let before: Vec<u32> = ui.app().session.positions.keys().copied().collect();
    ui.move_to(empty);
    ui.step(&[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Pressed(
        kudelma_ui_core::PointerButton::Right,
    ))]);
    ui.step(
        &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Released(
            kudelma_ui_core::PointerButton::Right,
        ))],
    );
    let _ = ui.redraw();
    assert!(ui.app().overlays.browser().is_some(), "the browser opened");
    ui.typewrite("svf");
    ui.tap(Key::Enter, Modifiers::NONE);
    assert!(ui.app().overlays.browser().is_none(), "added, and closed");
    let (&added, &(x, y)) = ui
        .app()
        .session
        .positions
        .iter()
        .find(|(id, _)| !before.contains(id))
        .expect("a module was added");
    // The free place nearest to the click, snapped to the grid.
    let world = world_of(empty);
    let wished = Point::new((world.x / GRID).round() * GRID, (world.y / GRID).round() * GRID);
    let tiles = ui.app().session.scene.modules();
    let (tile, others): (Vec<_>, Vec<_>) = tiles.iter().partition(|m| m.id == added);
    let bounds = |tiles: Vec<&kudelma_canvas::ModuleView>| tiles.into_iter().map(|m| m.bounds()).collect::<Vec<_>>();
    let place = kudelma_canvas::nearest_free(&bounds(tile), &bounds(others), wished, None);
    assert_eq!(Point::new(x, y), place, "module {added}, the click at {world:?}");
}

/// Typing one character in the browser's search changes one panel, the
/// browser's: its model holds the query and the list, and no other
/// panel's model reads them (ui-layer.md, section 2).
#[test]
fn typing_in_the_search_changes_only_the_browser() {
    let mut ui = crate::ui_test::Ui::open("subtractive.ron");
    ui.send(crate::Message::OpenBrowser);
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&search_id()));
    let before = ui.runtime().counts().panels_changed;
    let shown = ui
        .app()
        .overlays
        .browser()
        .expect("the browser is open")
        .model()
        .clone();
    ui.typewrite("s");
    let after = ui.runtime().counts().panels_changed;
    let now = ui
        .app()
        .overlays
        .browser()
        .expect("the browser stays open")
        .model()
        .clone();
    assert_ne!(now, shown, "the browser shows the new query");
    assert_eq!(after - before, 1, "only the browser was built again");
}

/// The browser with built-ins, slot rows, and one library item, on an
/// empty search.
fn every_group() -> Browser {
    with_roles(vec![item_with_roles("Pad", &[])]).with_builtins(&crate::builtin::ALL)
}

/// An empty search shows a heading over each group, in order: `Built in`,
/// the families in their order, `Slots`, `Your library`. Each heading
/// stands over the first row of its group, and a module row under its
/// family's heading shows no family word (module-browser.md, Headings).
#[test]
fn an_empty_search_heads_each_group_in_order() {
    let browser = every_group();
    let model = browser.model();
    let texts: Vec<&str> = model.headings.iter().map(|heading| heading.text).collect();
    let families: Vec<&str> = kudelma_core::Family::ALL
        .into_iter()
        .filter(|family| browser.results().iter().any(|d| d.family == *family))
        .map(|family| family.label())
        .collect();
    let mut expected = vec![BUILTIN_MARK];
    expected.extend(families);
    expected.extend([SLOTS_HEADING, LIBRARY_HEADING]);
    assert_eq!(texts, expected);
    for heading in &model.headings {
        assert_eq!(model.rows[heading.row].group, Some(heading.text));
        if let Some(above) = heading.row.checked_sub(1) {
            assert_ne!(model.rows[above].group, Some(heading.text), "{}", heading.text);
        }
    }
    for (row, entry) in model.rows.iter().zip(&browser.results) {
        match entry {
            Entry::Module(d) => {
                assert_eq!(row.mark, "", "{}", row.name);
                assert_eq!(row.group, Some(d.family.label()), "{}", row.name);
            }
            Entry::Library(_) => assert_eq!(row.mark, LIBRARY_MARK),
            Entry::Builtin(_) | Entry::Role(_) => assert_eq!(row.mark, ""),
        }
    }
}

/// A typed query shows no headings, and every row shows its mark again
/// (module-browser.md, Headings).
#[test]
fn a_query_shows_no_headings_and_rows_show_their_marks() {
    let mut browser = every_group();
    let _ = browser.update(Message::Query("a".into()));
    let model = browser.model();
    assert!(model.headings.is_empty());
    assert!(model.rows.iter().all(|row| row.group.is_none() && !row.mark.is_empty()));
    for (row, entry) in model.rows.iter().zip(&browser.results) {
        if let Entry::Module(d) = entry {
            assert_eq!(row.mark, d.family.label(), "{}", row.name);
        }
    }
}

/// Page Down and Page Up move a page of the list's height, counting the
/// headings in it, and land on the row nearest that far; the arrows move
/// one row, across a heading too. The highlight is always a row
/// (module-browser.md, Headings).
#[test]
fn page_keys_count_the_headings_and_land_on_a_row() {
    // Four built-ins, so the first page passes the Built in group's end
    // however many built-ins ship.
    let mut browser = with_roles(vec![item_with_roles("Pad", &[])]).with_builtins(&crate::builtin::ALL[..4]);
    assert_eq!(browser.highlight(), 0, "the first row, not a heading");
    let headings = browser.model().headings.clone();
    let at = browser.highlight();
    let _ = browser.update(Message::Key(Nav::PageDown));
    let landed = browser.highlight();
    let goal = top_of(&headings, at) + LIST_HEIGHT;
    let far = (top_of(&headings, landed) - goal).abs();
    for row in at + 1..browser.results.len() {
        assert!(
            far <= (top_of(&headings, row) - goal).abs(),
            "row {landed} is no nearer than row {row}"
        );
    }
    let passed = headings
        .iter()
        .filter(|heading| (1..=landed).contains(&heading.row))
        .count();
    assert!(passed > 0, "the first page passes a heading");
    assert!(landed < ROWS, "a heading takes room, so fewer rows than a page");
    let _ = browser.update(Message::Key(Nav::PageUp));
    assert_eq!(browser.highlight(), 0);
    // Down from the last row of a group lands on the next group's first.
    let second = headings[1].row;
    for _ in 0..second {
        let _ = browser.update(Message::Key(Nav::Down));
    }
    assert_eq!(browser.highlight(), second);
}

/// A module held back is not in the list, and no word in its name or its
/// description finds it. The app still has it, for the patches that use it
/// (module-browser.md, Modules held back).
#[test]
fn a_module_held_back_is_never_offered() {
    let held: Vec<_> = modules().into_iter().filter(|d| d.is_held_back()).collect();
    assert!(!held.is_empty(), "the browser is given every module");
    let mut browser = with_roles(Vec::new());
    for d in &held {
        for query in ["", d.name, d.description] {
            let _ = browser.update(Message::Query(query.to_string()));
            let rows = &browser.model().rows;
            assert!(rows.iter().all(|row| row.name != d.name), "{} for {query:?}", d.name);
        }
    }
    let _ = browser.update(Message::Query("String Section".to_string()));
    assert_eq!(browser.model().rows[0].name, "String Section");
}
