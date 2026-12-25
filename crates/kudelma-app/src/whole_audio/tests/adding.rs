//! Audio from the library that would take a patch past a limit is not added, and the
//! patch stays as it was (module-data.md, Adding past a limit).

use super::*;
use crate::inspector::Inspector;
use kudelma_host_desktop::audio_file::Limit;
use kudelma_modules::osc;

/// Sets the limit of files to what the patch holds now, so no more files fit.
fn no_room_for_files(app: &mut App) {
    let files = app.audio_count().amounts.files;
    app.session.audio.store.limits.files = files;
}

/// A library item whose audio does not fit is not inserted, and the status bar says
/// which limit. With room, it goes in.
#[test]
fn a_library_item_past_a_limit_is_not_added() {
    let dir = library("adding-item");
    let mut app = empty_app(&dir);
    no_room_for_files(&mut app);
    let before = app.current_patch();
    insert(&mut app, &dir);
    assert_eq!(app.alerts.status(), format!("Cannot insert Outer: {}", Limit::Files));
    assert!(app.current_patch() == before);

    app.session.audio.store.limits = Default::default();
    insert(&mut app, &dir);
    assert!(app.alerts.status().starts_with("Inserted"), "{}", app.alerts.status());
}

/// A library part whose audio does not fit is not put in its slot. A part that the
/// slot held before is counted already, so it goes back in when no more files fit.
#[test]
fn a_library_part_past_a_limit_is_not_put_in() {
    let (_dir, mut app) = slot_library("adding-part");
    no_room_for_files(&mut app);
    let before = app.current_patch();
    swap(&mut app, part("Part"));
    let said = app.alerts.status().to_string();
    assert!(said.starts_with("Cannot swap "), "{said}");
    assert!(said.ends_with(&format!(": {}", Limit::Files)), "{said}");
    assert!(app.current_patch() == before);

    // With room, the part goes in. Then a module takes its place, and the slot holds it.
    app.session.audio.store.limits = Default::default();
    swap(&mut app, part("Part"));
    assert_eq!(app.current_patch().subpatches.len(), 2, "{}", app.alerts.status());
    swap(&mut app, SwapTarget::Module(osc::OSCILLATOR.kind()));
    no_room_for_files(&mut app);
    app.session.selection = [9].into();
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    let held = rows
        .choices
        .iter()
        .find(|choice| matches!(choice.to, SwapTarget::Held(_)));
    let held = held.expect("the held part is offered").to.clone();
    let files = app.audio_count().amounts.files;
    assert!(files > 0, "the held part has files");
    swap(&mut app, held);
    let said = app.alerts.status().to_string();
    assert!(!said.starts_with("Cannot"), "{said}");
    let Inspector::Slot(rows) = app.inspector_model() else {
        panic!("a slot inspector");
    };
    let now = rows
        .choices
        .iter()
        .find(|choice| choice.current)
        .map(|choice| &choice.to);
    assert!(matches!(now, Some(SwapTarget::Held(_))), "the part is back: {now:?}");
    assert_eq!(app.audio_count().amounts.files, files, "it took no more room");
}

/// A dissolve never adds a place with audio: each tile has a definition of its own, and
/// a patch file whose two tiles share one does not open. So the modules of a dissolved
/// tile take the places its definition had.
#[test]
fn two_tiles_never_share_a_definition() {
    let dir = library("adding-dissolve");
    let one = sampler_host(false, 1);
    let two = one.replacen(
        "position: Some((0.0, 0.0)))])",
        "position: Some((0.0, 0.0))), PatchModule(id: 3, kind: \"core.struct.subpatch@1\", \
         subpatch: Some(\"sampler\"), position: Some((300.0, 0.0)))])",
        1,
    );
    assert_ne!(one, two);
    let file = dir.join("Two.ron");
    std::fs::write(&file, two).unwrap();
    let library = crate::patch_file::FolderLibrary { root: dir.0.clone() };
    let read = crate::Loaded::read(
        kudelma_core::EngineConfig::default(),
        true,
        crate::Source::File(&file),
        &library,
    );
    let error = read.map(drop).unwrap_err();
    assert!(error.contains("each instance has a definition of its own"), "{error}");
}
