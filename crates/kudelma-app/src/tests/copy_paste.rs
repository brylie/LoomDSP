//! Copy, cut, paste, and Duplicate: what each puts in the patch, its undo
//! step, and what it says when it cannot.

use super::*;

/// The name of the edit that an undo would take back.
fn step_name(app: &App) -> Option<String> {
    app.session.edits.history.undo_step().map(|s| s.name().to_string())
}

/// Copy and paste carry a saved tile size to the new module ID.
#[test]
fn copy_and_paste_keep_tile_size() {
    let mut app = app();
    let id = app.session.controller.add_module(&display::SCOPE).unwrap();
    app.session.positions.insert(id.0, (0.0, 0.0));
    app.session.sizes.insert(id.0, (24, 16));
    app.session.selection = BTreeSet::from([id.0]);
    app.commit();
    let text = app.copy().unwrap();
    app.paste(Point::new(100.0, 100.0), kudelma_ui::ClipboardText::Text(text));
    let pasted = *app.session.selection.iter().next().unwrap();
    assert_ne!(pasted, id.0);
    assert_eq!(app.session.sizes.get(&pasted), Some(&(24, 16)));
}

#[test]
fn copy_with_nothing_selected_writes_nothing() {
    let mut app = app();
    app.session.selection.clear();
    assert!(app.copy().is_none());
    assert_eq!(app.alerts.status(), "Nothing selected to copy");
    assert!(app.session.edits.history.undo_step().is_none(), "copy is not an edit");
}

#[test]
fn a_paste_lands_at_the_snapped_point_is_selected_and_is_one_undo_step() {
    let mut app = app();
    let (sine, vca) = two_selected(&mut app);
    let text = app.copy().unwrap();
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.alerts.status(), "Copied 2 modules");
    assert!(app.session.edits.history.undo_step().is_none(), "copy is not an edit");

    let before = app.session.controller.graph().nodes().count();
    app.paste(Point::new(605.0, 299.0), kudelma_ui::ClipboardText::Text(text));
    assert_eq!(app.session.controller.graph().nodes().count(), before + 2);
    assert_eq!(app.alerts.status(), "Pasted 2 modules");
    assert_eq!(step_name(&app).as_deref(), Some("paste 2 modules"));
    let new: Vec<u32> = app.session.selection.iter().copied().collect();
    assert_eq!(new.len(), 2, "only the pasted modules are selected");
    assert!(!new.contains(&sine.0) && !new.contains(&vca.0));
    assert_eq!(app.session.positions[&new[0]], (600.0, 300.0));
    assert_eq!(app.session.positions[&new[1]], (840.0, 300.0));

    app.undo();
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    app.redo();
    let back: Vec<u32> = app
        .session
        .controller
        .graph()
        .nodes()
        .map(|(id, _)| id.0)
        .filter(|id| new.contains(id))
        .collect();
    assert_eq!(back, new, "redo brings the paste back with the same ids");
    assert_eq!(app.session.controller.graph().cables().count(), 2);
}

#[test]
fn duplicate_from_the_keyboard_is_one_step_beside_the_original() {
    let mut app = app();
    let (sine, _) = two_selected(&mut app);
    let before = app.session.controller.graph().nodes().count();
    let _ = app.send(command_key('d'));
    assert_eq!(app.session.controller.graph().nodes().count(), before + 2);
    assert_eq!(step_name(&app).as_deref(), Some("duplicate 2 modules"));
    let first = *app.session.selection.iter().next().unwrap();
    assert_ne!(first, sine.0);
    // Two steps right and down is on the original, so the copy goes on to
    // the nearest place free of it, and keeps its arrangement.
    let place = |id: u32| {
        let (x, y) = app.session.positions[&id];
        Point::new(x, y)
    };
    let copies: Vec<u32> = app.session.selection.iter().copied().collect();
    assert_eq!(
        place(copies[1]) - place(copies[0]),
        kudelma_ui_core::Vector::new(240.0, 0.0)
    );
    let (group, others): (Vec<_>, Vec<_>) = app.session.scene.modules().iter().partition(|m| copies.contains(&m.id));
    let bounds = |tiles: Vec<&kudelma_canvas::ModuleView>| tiles.into_iter().map(|m| m.bounds()).collect::<Vec<_>>();
    let wished = Point::new(2.0 * kudelma_canvas::GRID, 2.0 * kudelma_canvas::GRID);
    assert_eq!(
        place(first),
        kudelma_canvas::nearest_free(&bounds(group), &bounds(others), wished, None)
    );
    app.undo();
    assert_eq!(app.session.controller.graph().nodes().count(), before);
}

#[test]
fn cut_copies_and_deletes_as_one_step() {
    let mut app = app();
    let (sine, vca) = two_selected(&mut app);
    let before = app.session.controller.graph().nodes().count();
    let text = app.cut().unwrap();
    assert!(text.contains(osc::OSCILLATOR.id));
    assert_eq!(
        app.session.controller.graph().nodes().count(),
        before,
        "nothing goes before the answer"
    );
    app.answer_write(kudelma_ui::ClipboardWritten::Accepted);
    assert_eq!(app.session.controller.graph().nodes().count(), before - 2);
    assert_eq!(step_name(&app).as_deref(), Some("cut 2 modules"));
    assert_eq!(app.session.edits.history.len(), 1);
    app.undo();
    assert!(app.session.controller.graph().node(sine).is_some() && app.session.controller.graph().node(vca).is_some());
    assert_eq!(app.session.controller.graph().cables().count(), 1);
}

#[test]
fn an_empty_or_unusable_paste_adds_nothing_and_no_step() {
    let mut app = app();
    let before = app.session.controller.graph().nodes().count();
    app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Empty);
    assert_eq!(app.alerts.status(), clipboard::NOTHING_TO_PASTE);
    app.paste(
        Point::ORIGIN,
        kudelma_ui::ClipboardText::Text("not a patch".to_string()),
    );
    assert_eq!(app.alerts.status(), clipboard::NOTHING_TO_PASTE);
    app.paste(
        Point::ORIGIN,
        kudelma_ui::ClipboardText::Text("Patch(version: 1, modules: [(id: 1, kind: \"core.none.such\")])".to_string()),
    );
    // Kept as text (ADR-0080): a module that does not exist, on purpose.
    // ast-grep-ignore: module-id-literal
    assert!(app.alerts.status().contains("invalid") && app.alerts.status().contains("core.none.such"));
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    assert!(app.session.edits.history.undo_step().is_none());
}

/// A clipboard read that could not complete says so in the status line,
/// which a screen reader announces, and is never shown as an empty
/// clipboard (ui-layer.md, section 8, rule 2). Nothing is added and no step
/// is kept.
#[test]
fn a_refused_clipboard_read_says_so() {
    let mut app = app();
    let before = app.session.controller.graph().nodes().count();
    app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Refused);
    assert_eq!(app.alerts.status(), clipboard::COULD_NOT_READ);
    assert_ne!(clipboard::COULD_NOT_READ, clipboard::NOTHING_TO_PASTE);
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    assert!(app.session.edits.history.undo_step().is_none());
}

/// A refusal is said even while a drag is open, since it changes nothing,
/// and even under a question, since a read begun before the question opened
/// can end during it. A read with text still waits out both.
#[test]
fn a_refusal_is_said_during_a_drag_and_under_a_question() {
    let mut app = app();
    app.session.edits.start_gesture();
    app.paste(Point::ORIGIN, kudelma_ui::ClipboardText::Refused);
    assert_eq!(app.alerts.status(), clipboard::COULD_NOT_READ);

    let mut app = self::app();
    app.overlays.question = Some(crate::question::Question::error("Waiting".to_string()));
    let generation = app.generation;
    let refused = Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Refused,
        generation,
    };
    let text = Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Text("osc".into()),
        generation,
    };
    assert!(refused.allowed_during_question(), "a refusal is heard under a question");
    assert!(!text.allowed_during_question(), "text waits out the question");
    let _ = app.send(refused);
    assert_eq!(app.alerts.status(), clipboard::COULD_NOT_READ);
}

#[test]
fn clipboard_keys_go_to_the_browser_while_it_is_open() {
    let mut app = app();
    two_selected(&mut app);
    let before = app.session.controller.graph().nodes().count();
    open_at(&mut app, Point::ORIGIN);
    let _ = app.send(command_key('d'));
    let _ = app.send(command_key('x'));
    assert_eq!(app.session.controller.graph().nodes().count(), before);
}

/// A command's step name never labels a later edit, even when the
/// command made no step.
#[test]
fn a_step_name_does_not_outlive_its_edit() {
    let mut app = app();
    let (_, vca) = two_selected(&mut app);
    app.session.edits.set_history_off(true);
    app.session.step_name = Some("cut 2 modules".to_string());
    app.edit(|_| {});
    assert!(app.session.step_name.is_none());
    app.session.edits.set_history_off(false);
    app.edit(|app| {
        app.session
            .controller
            .set(vca, param!(level::AMP, "gain"), 0.9)
            .unwrap();
        app.commit();
    });
    assert_eq!(step_name(&app).as_deref(), Some("change Amplifier Gain"));
}

/// A clipboard read that finishes after another patch opened is dropped.
#[test]
fn a_paste_for_a_closed_patch_is_dropped() {
    let mut app = app();
    two_selected(&mut app);
    let text = app.copy().unwrap();
    let before = app.session.controller.graph().nodes().count();
    let _ = app.send(Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Text(text.clone()),
        generation: app.generation + 1,
    });
    assert_eq!(app.session.controller.graph().nodes().count(), before);
    let _ = app.send(Message::Pasted {
        world: Point::ORIGIN,
        text: kudelma_ui::ClipboardText::Text(text),
        generation: app.generation,
    });
    assert_eq!(app.session.controller.graph().nodes().count(), before + 2);
}
