//! The patch's audio files against their limit, in patch info and under a module's
//! audio slots (module-data.md, Limits; patch-metadata.md, Patch info).

use super::*;
use crate::inspector::Inspector;
use kudelma_host_desktop::audio_file::amount_text;
use kudelma_modules::{osc, test_modules};

/// The amount line of patch info.
fn patch_line(app: &App) -> Option<String> {
    app.patch_rows().audio
}

/// The amount line under the audio slots of `module`, which it selects.
fn module_line(app: &mut App, module: ModuleId) -> Option<String> {
    app.session.selection = [module.0].into();
    match app.inspector_model() {
        Inspector::Module(rows) => rows.patch_audio,
        _ => panic!("a module inspector"),
    }
}

/// The amount as a fresh count of the patch says it.
fn counted(app: &App) -> String {
    format!("{} of 10 MB", amount_text(app.audio_count().amounts.files))
}

/// Patch info has no line for a patch with no audio. Once a file is loaded, it
/// says the amount in steps of 0.1 MB and the limit, as the count does.
#[test]
fn the_audio_line_shows_the_amount_and_the_limit() {
    let dir = TempDir::new("amount-patch");
    let (mut app, module) = app_with_module();
    assert_eq!(patch_line(&app), None);
    load(&mut app, module, 0, &kick(&dir));
    assert!(app.audio_count().amounts.files > 0);
    assert_eq!(patch_line(&app), Some(format!("Audio: {}", counted(&app))));
    assert_eq!(patch_line(&app).as_deref(), Some("Audio: 0.1 MB of 10 MB"));
}

/// Under a module's audio slots the line names the patch, and shows at 0 MB too.
/// It moves in the turn a load lands, and while another load still works. A
/// module with no audio slot has no line.
#[test]
fn a_module_with_an_audio_slot_shows_the_patch_amount() {
    let dir = TempDir::new("amount-module");
    let (mut app, module) = app_with_module();
    assert_eq!(
        module_line(&mut app, module).as_deref(),
        Some("Patch audio: 0 MB of 10 MB")
    );
    let other = app.session.controller.add_module(&test_modules::DATA).unwrap();
    app.commit();
    load(&mut app, other, 0, &kick(&dir));
    let loaded = format!("Patch audio: {}", counted(&app));
    assert_eq!(module_line(&mut app, module), Some(loaded));

    // A load runs on `module` while `other` goes: the line is 0 MB again.
    let jobs = start_load(&mut app, module, 1, &kick(&dir));
    app.edit(|app| {
        app.session.controller.remove_module(other).unwrap();
        app.commit();
    });
    let _ = app.send(AppMessage::Tick);
    assert!(app.session.audio.job.is_some(), "the load still works");
    assert_eq!(
        module_line(&mut app, module).as_deref(),
        Some("Patch audio: 0 MB of 10 MB")
    );
    run(&mut app, jobs);
    assert_eq!(
        module_line(&mut app, module),
        Some(format!("Patch audio: {}", counted(&app)))
    );

    let sine = app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
    app.commit();
    assert_eq!(module_line(&mut app, sine), None);
}

/// A screen reader hears each line as a label, with what it means.
#[test]
fn a_screen_reader_hears_the_amount() {
    let dir = TempDir::new("amount-heard");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let mut ui = Ui::with_app(app);
    ui.redraw();
    let what = "The patch's audio, as its limit counts it, and the most a patch can hold.";
    let heard = |ui: &mut Ui, id: kudelma_ui_core::UiId| {
        let tree = ui.a11y_tree();
        let node = tree.node_by_id(&id);
        (
            node.value().unwrap_or_default().to_string(),
            node.description().map(str::to_string),
        )
    };
    let id = crate::inspector::ids::patch().with("audio_amount");
    assert_eq!(
        heard(&mut ui, id),
        ("Audio: 0.1 MB of 10 MB".to_string(), Some(what.to_string()))
    );
    ui.app_mut().session.selection = [module.0].into();
    ui.redraw();
    let id = crate::inspector::ids::panel(module.0).with("audio_amount");
    assert_eq!(
        heard(&mut ui, id),
        ("Patch audio: 0.1 MB of 10 MB".to_string(), Some(what.to_string()))
    );
}

/// The line follows what is known of a file, not only edits: when a file's size
/// becomes known with no change to the patch, as a save or an encoding learns it,
/// the line says it after the next message.
#[test]
fn the_line_follows_what_is_known_of_a_file() {
    let dir = TempDir::new("amount-known");
    let (mut app, module) = app_with_module();
    load(&mut app, module, 0, &kick(&dir));
    let before = patch_line(&app);
    let audio = buffer(&app, module, 0).unwrap();
    let bytes = kudelma_host_desktop::audio_folder::Encoded::from(vec![0; 2_500_000]);
    app.session.audio.store.encoded().put(audio.source(), Arc::new(bytes));
    let _ = app.send(AppMessage::Tick);
    assert_ne!(patch_line(&app), before);
    assert_eq!(patch_line(&app).as_deref(), Some("Audio: 2.5 MB of 10 MB"));
    assert_eq!(patch_line(&app), Some(format!("Audio: {}", counted(&app))));
}
