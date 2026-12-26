use super::*;
use kudelma_modules::filter;

/// With several modules selected, or none, nothing in the inspector acts.
#[test]
fn several_and_none() {
    assert!(items(&Inspector::Several(3)).is_empty());
    assert!(items(&Inspector::Empty).is_empty());
}

/// With nothing selected the panel is the patch's own: its name, the
/// authors field (read only), the tag field, the licence, and the help.
#[test]
fn the_patch_inspector() {
    let app = crate::tests::app();
    let model = app.inspector_model();
    let panel = items(&model);
    assert_eq!(panel.len(), 1);
    let all = panel[0].walk();
    let authors = all
        .iter()
        .find(|item| item.id == ids::part(&ids::patch(), "authors"))
        .unwrap();
    assert!(authors.set_text.is_none(), "read only until phase 3");
    assert!(authors.focus.is_some());
    let tags = all
        .iter()
        .find(|item| item.id == ids::part(&ids::patch(), "tags"))
        .unwrap();
    assert!(matches!(tags.set_text, Some(SetText::Tag)));
    for name in ["choose_licence", "shortcuts"] {
        let button = all
            .iter()
            .find(|item| item.id == ids::part(&ids::patch(), name))
            .unwrap();
        assert!(button.click.is_some());
    }
}

/// A sub-patch tile's port tile only shows text: its panel holds nothing
/// that acts.
#[test]
fn a_port_tile() {
    let rows = super::super::PortRows {
        id: 12,
        direction: "Sub-patch Input".into(),
        name: "pitch".into(),
    };
    let panel = items(&Inspector::Port(rows));
    assert_eq!(panel[0].id, ids::panel(12));
    assert!(panel[0].children.is_empty());
}

/// A filter's inspector, selected in a fresh app: the harness and the
/// model the view draws.
fn filter_inspector() -> (crate::ui_test::Ui, super::super::ModuleRows) {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&filter::SVF).unwrap();
    app.commit();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![id.0])));
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's inspector");
    };
    (ui, rows)
}

/// The item of the row at `at` in `rows`, once `change` has been made to
/// its model.
fn row_item(mut rows: super::super::ModuleRows, at: usize, change: impl FnOnce(&mut ParamRow)) -> Item {
    change(&mut rows.params[at]);
    let ui = rows.params[at].ui.clone();
    let panel = items(&Inspector::Module(rows));
    crate::panel_actions::find(&panel, &ui).expect("the row").clone()
}

/// What must be heard goes in a name or a value, not a description
/// (ui-layer.md, section 7, rule 26): a typed value that is not one is a
/// text part of its own after the field, in the runtime's tree. A
/// parameter not used in a mode says so in its row's name
/// (`polysynth_tests.rs`).
#[test]
fn a_fields_error_is_heard() {
    let (mut ui, rows) = filter_inspector();
    let field = ids::part(&rows.params[0].ui, "value");
    // Enter opens the value box for typing, all of it selected.
    ui.focus(&field);
    ui.tap(kudelma_ui_core::Key::Enter, kudelma_ui_core::Modifiers::NONE);
    let _ = ui.redraw();
    let _ = ui.typewrite("abc");
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module's inspector");
    };
    let error = rows.params[0]
        .field
        .as_ref()
        .and_then(|field| field.error.clone())
        .expect("abc is no value");
    let tree = ui.a11y_tree();
    let said = tree.node_by_id(&ids::part(&rows.params[0].ui, "field_error"));
    // The word first, so the warning reads without colour.
    assert_eq!(said.name(), Some(format!("Warning: {error}").as_str()));
    assert_eq!(said.live(), Some(accesskit::Live::Polite));
}

/// The Range choice shows "Full" while no listed range holds the value,
/// and a step up from there picks the first range, as a pointer can.
#[test]
fn a_range_steps_up_out_of_full() {
    let (_ui, rows) = filter_inspector();
    let index = rows.params[0].index;
    let row = row_item(rows, 0, |p| {
        p.range = Some(super::super::RangeRow {
            choices: vec!["-0.1 to 0.1".into(), "-1 to 1".into()],
            places: vec![0, 1],
            selected: None,
        });
    });
    let range = row
        .children
        .iter()
        .find(|item| item.id == ids::part(&row.id, "range"))
        .expect("the Range choice");
    assert!(matches!(
        range.step.0,
        Some(crate::Message::Inspector(Message::Range { index: i, range: 0, .. })) if i == index
    ));
    assert!(range.step.1.is_none(), "nothing below Full");
}

/// The Part of a slot, the one picked from `item`'s step, as the arrow
/// keys pick it: up when `up`, down otherwise.
fn part_step(item: &Item, up: bool) -> Option<crate::slots::SwapTarget> {
    let step = if up { &item.step.0 } else { &item.step.1 };
    match step {
        Some(AppMessage::SwapSlot { to, .. }) => Some(to.clone()),
        _ => None,
    }
}

/// The inspector's Part item for the selected slot `slot`.
fn part_item(ui: &crate::ui_test::Ui, slot: u32) -> Item {
    let panel = items(&ui.app().inspector_model());
    crate::panel_actions::find(&panel, &ids::part(&ids::panel(slot), "part"))
        .expect("the Part item")
        .clone()
}

/// The Part list steps with the arrow keys down to `No part` and back up:
/// a step down from the first part removes it as one undo step, the item
/// keeps its UI ID and says `No part`, and a step up from there swaps the
/// first part in (sub-patches.md, Empty slots).
#[test]
fn the_part_list_steps_down_to_no_part_and_back() {
    let app = crate::tests::app_with_text(
        r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.filter.gentle@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)"#,
    );
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Select(vec![9])));
    let filled = part_item(&ui, 9);
    let part = ids::part(&ids::panel(9), "part");
    assert_eq!(ui.a11y_tree().node_by_id(&part).value(), Some("Gentle Filter"));
    let Inspector::Slot(rows) = ui.app().inspector_model() else {
        panic!("a slot's inspector");
    };
    assert_eq!(
        rows.choices[0].to,
        crate::slots::SwapTarget::Empty,
        "the list starts with No part"
    );
    let first_part = rows.choices[1].to.clone();
    assert_eq!(
        first_part,
        crate::slots::SwapTarget::Module(filter::ONEPOLE.kind()),
        "Gentle Filter is the first part"
    );
    assert_eq!(
        part_step(&filled, false),
        Some(crate::slots::SwapTarget::Empty),
        "down from the first part is No part"
    );

    ui.send(crate::Message::SwapSlot {
        slot: 9,
        to: crate::slots::SwapTarget::Empty,
    });
    ui.app_mut().process(600);
    assert!(
        ui.app()
            .session
            .hierarchy
            .part_of_slot(kudelma_core::ModuleId(9))
            .is_none()
    );
    assert_eq!(ui.app().ui_snapshot().undo.as_deref(), Some("remove part from Filter"));
    let empty = part_item(&ui, 9);
    assert_eq!(empty.id, filled.id, "the item keeps its UI ID");
    assert_eq!(ui.a11y_tree().node_by_id(&part).value(), Some("No part"));
    assert_eq!(part_step(&empty, false), None, "nothing below No part");
    assert_eq!(part_step(&empty, true), Some(first_part), "up swaps the first part in");
}
