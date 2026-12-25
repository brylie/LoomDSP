//! What the app does when its engine is full: no free module slot, or no
//! room in the command queue.

use super::*;

/// A staged graph drains without Tick or another edit on an idle engine.
#[test]
fn a_full_queue_retries_staged_modules() {
    let mut app = app_with_engine(EngineConfig {
        command_capacity: 4,
        ..EngineConfig::default()
    });
    for _ in 0..9 {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
    }
    assert!(!app.commit());
    assert!(app.session.retry_commit.is_some());
    let _ = app.send(Message::WindowRescaled);
    assert!(app.session.retry_commit.is_none());
    assert!(!app.session.controller.has_uncommitted_changes());
    assert_eq!(app.session.controller.last_report().modules, 9);
}

/// With no free module slot, Duplicate and an Undo that brings a module
/// back change nothing and say why.
#[test]
fn a_full_patch_refuses_duplicate_and_undo() {
    let mut app = app();
    let config = EngineConfig {
        max_modules: 1,
        ..EngineConfig::default()
    };
    let parts = create_engine(registry(true), config);
    app.session.controller = parts.controller;
    app.session.engine.stream.keep_idle(parts.engine);
    app.session.engine.stream.set_running(None);
    let sine = app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
    assert!(app.commit());
    app.session.selection = BTreeSet::from([sine.0]);
    app.duplicate();
    assert!(
        app.alerts.status().starts_with("Cannot duplicate: "),
        "{}",
        app.alerts.status()
    );
    assert_eq!(app.session.controller.graph().nodes().count(), 1);

    app.edit(|app| {
        app.session.controller.remove_module(sine).unwrap();
        app.commit();
    });
    // Something else takes the freed slot.
    app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
    assert!(app.commit());
    let _ = app.send(Message::Undo);
    assert!(
        app.alerts.status().starts_with("Cannot undo "),
        "{}",
        app.alerts.status()
    );
    assert!(app.session.controller.graph().node(sine).is_none());
}

/// When the module table is full, adding a module says so on the status
/// line, and the patch keeps the modules it had.
#[test]
fn a_full_module_table_says_the_module_was_not_added() {
    let mut app = app_with_engine(EngineConfig {
        max_modules: 1,
        ..EngineConfig::default()
    });
    let sine = &osc::OSCILLATOR;
    app.add_module(sine, Point::ORIGIN);
    let count = app.session.controller.graph().nodes().count();

    app.add_module(sine, Point::new(200.0, 0.0));

    let status = app.alerts.status();
    assert!(status.starts_with(&format!("Could not add {}:", sine.name)), "{status}");
    assert_eq!(app.session.controller.graph().nodes().count(), count);
}

/// Panic runs with the command queue full (panic.md, rule 1): the status
/// line says it ran every time, as no queue can refuse it.
#[test]
fn a_panic_runs_with_a_full_command_queue() {
    let mut app = app_with_engine(EngineConfig {
        command_capacity: 1,
        ..EngineConfig::default()
    });
    while app.session.controller.set_running(true).is_ok() {}
    for _ in 0..2 {
        app.panic();
        assert!(
            app.alerts.status().starts_with("Panic: every note"),
            "{}",
            app.alerts.status()
        );
    }
}
