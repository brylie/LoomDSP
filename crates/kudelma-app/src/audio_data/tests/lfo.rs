//! The LFO's Wavetable shape in the app: its Table row and Position show on
//! that shape only, its table counts on every shape, and its slot takes no
//! file (`docs/design/wavetables.md`, What shows when, and the Refusals on
//! the LFO; `docs/design/module-data.md`, Built-in tables only).

use super::*;
use kudelma_core::{data_index, param_index};
use kudelma_modules::lfo::LFO;

/// An app with one LFO at `shape`, selected, and no history.
fn app_with_lfo(shape: f32) -> (App, ModuleId) {
    let (mut app, _) = app_with_module();
    let module = app.session.controller.add_module(&LFO).unwrap();
    let index = param_index!(LFO, "shape");
    app.session.controller.set_param(module, index, shape).unwrap();
    app.commit();
    let _ = app.send(AppMessage::Tick);
    app.session.edits.history.clear();
    app.session.selection = [module.0].into();
    (app, module)
}

/// Whether the inspector shows the LFO's Table row.
fn table_shown(app: &App, module: ModuleId) -> bool {
    let panel = crate::inspector::ids::panel(module.0);
    let id = crate::inspector::ids::table_list(&panel, "table");
    let parts = crate::inspector::access::items(&app.inspector_model());
    crate::panel_actions::find(&parts, &id).is_some()
}

/// Shapes 0 to 4 hide the Table row and its lists, and the Wavetable shape
/// shows them, Basic chosen (ADR-0030).
#[test]
fn the_table_row_shows_on_the_wavetable_shape_only() {
    for shape in 0..=4 {
        let (app, module) = app_with_lfo(shape as f32);
        assert!(!table_shown(&app, module), "shape {shape}");
    }
    let (app, module) = app_with_lfo(5.0);
    assert!(table_shown(&app, module));
    let slot = data_index!(LFO, "table");
    let data = app
        .session
        .controller
        .graph()
        .node(module)
        .unwrap()
        .data(slot)
        .cloned()
        .unwrap();
    assert_eq!(app.table_words(module, slot, &data).as_deref(), Some("Basic, 4 frames"));
}

/// An LFO on shape 0 still counts its table, Basic, so adding one is refused
/// past the memory limit, in the words of a module that adds a table.
#[test]
fn a_hidden_table_still_counts() {
    let (mut app, _) = app_with_module();
    hold_at_most(&mut app, 100 << 10);
    let modules = app.session.controller.graph().nodes().count();
    app.add_module(&LFO, kudelma_ui_core::Point::new(0.0, 0.0));
    assert_eq!(
        app.alerts.status(),
        "Cannot add LFO: its built-in wavetable needs about 10 MB, and the patch's audio would need more than 1 GB of memory"
    );
    assert_eq!(app.session.controller.graph().nodes().count(), modules, "nothing added");
}

/// When an undo takes the shape away from Wavetable while the Table list
/// has the focus, the focus moves to the Shape list (wavetables.md,
/// Accessibility).
#[test]
fn the_focus_moves_to_the_shape_list() {
    use accesskit::Action;
    let (app, module) = app_with_lfo(4.0);
    let mut ui = Ui::with_app(app);
    ui.redraw();
    let row = crate::inspector::ids::row(module.0, crate::inspector::ids::Kind::Param, "shape");
    let shape = crate::inspector::ids::part(&row, "value");
    let table = crate::inspector::ids::table_list(&crate::inspector::ids::panel(module.0), "table");
    let focused = |ui: &mut Ui| ui.a11y_tree().focused().ui_id().cloned();

    ui.a11y_action(&shape, Action::Focus);
    ui.a11y_action(&shape, Action::Increment);
    ui.redraw();
    ui.a11y_action(&table, Action::Focus);
    assert_eq!(focused(&mut ui), Some(table));
    ui.send(crate::Message::Undo);
    ui.redraw();
    assert_eq!(focused(&mut ui), Some(shape));
}

/// Load audio file on a slot of built-in tables only says why, and opens no
/// file dialog (module-data.md, Built-in tables only).
#[test]
fn load_audio_file_says_the_slot_takes_built_in_tables_only() {
    let slots = [
        (&LFO, data_index!(LFO, "table")),
        (
            &kudelma_modules::osc::WAVETABLE,
            data_index!(kudelma_modules::osc::WAVETABLE, "table"),
        ),
    ];
    for (descriptor, index) in slots {
        let (mut app, _) = app_with_module();
        let module = app.session.controller.add_module(descriptor).unwrap();
        app.commit();
        let _ = app.send(AppMessage::AudioData(Message::Choose {
            module: module.0,
            index,
        }));
        assert_eq!(
            app.alerts.status(),
            format!(
                "{} \"Table\" plays built-in tables only, until audio files can state their rights. Choose one in its Table list.",
                descriptor.name
            )
        );
        assert!(app.waiting.is_none(), "no file dialog");
    }
}
