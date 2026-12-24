//! How much work Edit does: what is once for a panel stays so, however many
//! items the panel has.

use super::*;
use crate::pane::edit::arrange_id;
use kudelma_patch::panel::test_support::work;

/// [`PANEL`] with `count` more labels under it, in Edit.
fn with_labels(count: usize) -> Ui {
    let label = r#"labels: [Label(at: (12, 8), text: "Voice one")"#;
    assert!(PANEL.contains(label));
    let more: String = (0..count)
        .map(|n| format!(r#", Label(at: ({}, {}), text: "Label {n}")"#, n % 10 * 3, 12 + n / 10))
        .collect();
    let panel = PANEL
        .replacen(label, &format!("{label}{more}"), 1)
        .replacen("size: (30, 12)", "size: (30, 20)", 1);
    let mut ui = open(&with_panel(&patch(false), &panel));
    turn_on(&mut ui);
    ui
}

/// One step of a drag, with the frame that shows it, places the panel's
/// widgets as often with 64 more labels as with none, and so does it read
/// the panel.
#[test]
fn a_drag_step_places_the_widgets_once_for_all_items() {
    let step = |count: usize| {
        let mut ui = with_labels(count);
        let from = hold(&mut ui, "Gate, button");
        let by = unit(&mut ui);
        ui.move_to(from);
        ui.press();
        ui.move_to(Point::new(from.x, from.y + by));
        let _ = ui.redraw();
        let before = area(&ui, "Gate, button");
        let ((), work) = work(|| {
            ui.move_to(Point::new(from.x, from.y + 2.0 * by));
            let _ = ui.redraw();
        });
        assert_ne!(area(&ui, "Gate, button"), before, "the step moved it");
        work
    };
    let few = step(0);
    assert_eq!(few.arrangings, 1);
    assert_eq!(step(64), few);
}

/// The model of the Arrange menu reads the panel once for all its rows,
/// and places the widgets as often with 64 more labels as with none.
#[test]
fn an_arrange_menu_reads_the_panel_once() {
    let model = |count: usize| {
        let mut ui = with_labels(count);
        click_on(&mut ui, &arrange_id());
        let (model, work) = work(|| ui.app().menu_model());
        assert!(model.expect("a menu").items.len() > 10);
        assert_eq!(work.arrangings, 1);
        work
    };
    assert_eq!(model(64), model(0));
}
