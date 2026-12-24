//! Tests that each seeded module the app places gets a seed of its own
//! (p2-modules.md, rule 1).

use crate::tests::{app, app_with_text};
use kudelma_core::{ModuleId, param_index};
use kudelma_modules::rand;
use kudelma_ui_core::Point;

/// The seed of the Random `id` in `app`'s patch.
fn seed(app: &crate::App, id: ModuleId) -> f32 {
    app.session.controller.graph().node(id).unwrap().params[param_index!(rand::RANDOM, "seed")]
}

/// True when `id` is no longer in `app`'s patch.
fn node_gone(app: &crate::App, id: ModuleId) -> bool {
    app.session.controller.graph().node(id).is_none()
}

/// The one selected module.
fn selected(app: &crate::App) -> ModuleId {
    assert_eq!(app.session.selection.len(), 1);
    ModuleId(*app.session.selection.iter().next().unwrap())
}

/// Two Randoms added from the browser get different seeds, a duplicate and a
/// paste get seeds of their own too, undo takes each copy away in one step
/// and redo brings it back with its new seed, and a save and load keeps every
/// seed.
#[test]
fn copies_of_a_seeded_module_get_their_own_seeds_and_keep_them_on_load() {
    let mut app = app();
    app.add_module(&rand::RANDOM, Point::new(100.0, 100.0));
    let first = selected(&app);
    app.add_module(&rand::RANDOM, Point::new(400.0, 100.0));
    let second = selected(&app);
    assert_eq!(seed(&app, first), 1.0, "the first copy keeps the default seed");
    assert_eq!(seed(&app, second), 2.0, "the second copy takes the lowest free seed");
    app.undo();
    assert!(node_gone(&app, second), "one undo takes the add and its seed away");
    assert_eq!(seed(&app, first), 1.0);
    app.redo();
    assert_eq!(seed(&app, second), 2.0, "redo brings the copy back with its new seed");

    app.duplicate();
    let duplicate = selected(&app);
    assert_eq!(seed(&app, duplicate), 3.0, "a duplicate gets a seed of its own");
    app.undo();
    assert!(node_gone(&app, duplicate), "one undo takes the duplicate away");
    app.redo();
    assert_eq!(
        seed(&app, duplicate),
        3.0,
        "redo brings the duplicate back with its seed"
    );

    let copied = app.copy().unwrap();
    app.paste(Point::new(400.0, 400.0), kudelma_ui::ClipboardText::Text(copied));
    let pasted = selected(&app);
    assert_eq!(seed(&app, pasted), 4.0, "a paste gets a seed of its own");
    app.undo();
    assert!(node_gone(&app, pasted), "one undo takes the paste away");
    app.redo();
    assert_eq!(seed(&app, pasted), 4.0, "redo brings the paste back with its seed");

    let text = app.current_patch().to_ron().unwrap();
    let loaded = app_with_text(&text);
    for id in [first, second, duplicate, pasted] {
        assert_eq!(seed(&loaded, id), seed(&app, id), "a load keeps the seed of {id:?}");
    }
}

/// A pasted Random keeps the seed it was copied with when no other Random in
/// the patch uses it, and a seed the player set by hand is not changed.
#[test]
fn a_seed_no_other_copy_uses_is_kept() {
    let mut app = app();
    app.add_module(&rand::RANDOM, Point::new(100.0, 100.0));
    let first = selected(&app);
    app.session
        .controller
        .set_param(first, param_index!(rand::RANDOM, "seed"), 77.0)
        .unwrap();
    let copied = app.copy().unwrap();
    app.session
        .controller
        .set_param(first, param_index!(rand::RANDOM, "seed"), 5.0)
        .unwrap();
    app.paste(Point::new(400.0, 400.0), kudelma_ui::ClipboardText::Text(copied));
    let pasted = selected(&app);
    assert_eq!(seed(&app, pasted), 77.0, "seed 77 is free, so the paste keeps it");
    assert_eq!(seed(&app, first), 5.0, "the first copy is not changed");
}

/// Another kind of seeded module does not take a Random's seed into account:
/// seeds are compared within one kind, because each kind has its own streams.
#[test]
fn seeds_are_compared_within_one_kind() {
    let mut app = app();
    app.add_module(&rand::RANDOM, Point::new(100.0, 100.0));
    app.add_module(&rand::CHANCE, Point::new(400.0, 100.0));
    let chance = selected(&app);
    let seed = app.session.controller.graph().node(chance).unwrap().params[param_index!(rand::CHANCE, "seed")];
    assert_eq!(seed, 1.0);
}

/// A duplicated slot whose current part is a seeded module gives the copy's
/// part a seed of its own: the part hides behind the slot's tile, and the
/// copy reaches it through the tile.
#[test]
fn a_duplicated_slot_gives_its_part_a_seed_of_its_own() {
    use kudelma_modules::osc;
    let mut app = app();
    app.add_module(&osc::NOISE, Point::new(100.0, 100.0));
    let noise = selected(&app);
    app.make_slot(noise.0, "core.role.source");
    let slot = selected(&app);
    let part = |app: &crate::App, tile: ModuleId| {
        let part = ModuleId(crate::surface::part_tile(&app.session.hierarchy, tile.0));
        app.session.controller.graph().node(part).unwrap().params[param_index!(osc::NOISE, "seed")]
    };
    assert_eq!(part(&app, slot), 1.0);
    app.duplicate();
    let copy = selected(&app);
    assert_ne!(copy, slot);
    assert_eq!(part(&app, copy), 2.0, "the copy's part takes the lowest free seed");
    assert_eq!(part(&app, slot), 1.0, "the source's part keeps its seed");
}
