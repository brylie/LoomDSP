//! The assignment chooser through real input (visual-system.md, The
//! inspector, the assignment chooser; criteria 973 and 974).

use super::*;
use crate::Message as AppMessage;
use crate::inspector::{Inspector, ids};
use crate::ui_test::Ui;
use loom_canvas::CanvasEvent;
use loom_ui_core::{Key, Modifiers};

/// The subtractive patch with the SVF (module 4) selected, its rows laid
/// out.
fn svf() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![4])));
    ui.lay_out_panels();
    ui
}

/// The SVF's button and chooser as the inspector shows them now.
fn add(ui: &Ui) -> AddModulation {
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("the SVF's inspector");
    };
    rows.add.expect("the SVF takes assignments")
}

/// A press and a release on `id`, as the pointer does.
fn click(ui: &mut Ui, id: &UiId) {
    let at = ui.runtime().bounds(id).unwrap_or_else(|| panic!("{id} is laid out"));
    ui.move_to(at.center());
    ui.press();
    ui.release();
    ui.redraw();
}

/// A key going down and coming up.
fn tap(ui: &mut Ui, key: Key) {
    ui.tap(key, Modifiers::NONE);
    ui.redraw();
}

/// The inspector has one **Add modulation…** button for the module, at the
/// end of its parameter list, and none under any parameter; it is a Tab
/// stop, a button a screen reader meets as one, collapsed.
#[test]
fn one_add_modulation_button_follows_the_parameters() {
    let mut ui = svf();
    let button = button_id(4);
    let at = ui.runtime().bounds(&button).expect("the button is laid out");
    let rows = ui.runtime().bounds(&ids::panel(4).with("param")).expect("the rows");
    assert!(
        at.y >= rows.y + rows.height,
        "after the parameters: {at:?} below {rows:?}"
    );
    assert!(ui.runtime().focus_stops().contains(&button), "a Tab stop");
    let tree = ui.a11y_tree();
    let parts = tree.parts_under(&ids::panel(4));
    assert_eq!(
        parts.iter().filter(|id| id.to_string().ends_with("/add")).count(),
        1,
        "one button: {parts:?}"
    );
    let node = tree.node_by_id(&button);
    assert_eq!(node.role(), accesskit::Role::Button);
    assert_eq!(node.name(), Some("Add modulation…"));
    assert_eq!(node.expanded(), Some(false));
    let options = add(&ui);
    assert!(options.params.iter().any(|p| p.label == "Cutoff"));
    assert!(options.open.is_none());
}

/// The chooser opens on the row whose field was last pressed, with the
/// focus on its parameter list and the button reading Cancel; Tab moves
/// from Cancel to the parameter list and on to the source list, and
/// Shift+Tab back; Up and Down move the choice, and the source list
/// follows it at once.
#[test]
fn the_chooser_opens_on_the_last_row_and_moves_by_its_keys() {
    let mut ui = svf();
    let resonance = add(&ui)
        .params
        .iter()
        .position(|p| p.label == "Resonance")
        .expect("Resonance takes assignments");
    let row = add(&ui).params[resonance].row.clone();
    ui.focus(&ids::part(&row, "value"));
    ui.redraw();
    click(&mut ui, &button_id(4));
    let open = add(&ui).open.expect("the chooser opens");
    assert_eq!(open.param, resonance, "on the row last pressed");
    assert_eq!(ui.runtime().focused(), Some(&param_list_id(4)));
    let tree = ui.a11y_tree();
    let button = tree.node_by_id(&button_id(4));
    assert_eq!(button.name(), Some("Cancel adding modulation"));
    assert_eq!(button.expanded(), Some(true));

    // Up moves the choice, and the sources follow it.
    tap(&mut ui, Key::Up);
    let moved = add(&ui).open.expect("still open");
    assert_eq!(moved.param, resonance - 1);
    assert!(
        moved.sources[moved.highlight].enabled,
        "the first source that can be picked"
    );
    // Tab to the source list, Shift+Tab back.
    tap(&mut ui, Key::Tab);
    assert_eq!(ui.runtime().focused(), Some(&source_list_id(4)));
    ui.tap(Key::Tab, Modifiers::SHIFT);
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&param_list_id(4)));
    ui.tap(Key::Tab, Modifiers::SHIFT);
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&button_id(4)), "Cancel, before the lists");
}

/// The place in the SVF's parameter list of the row labelled `label`.
fn param_at(ui: &Ui, label: &str) -> usize {
    add(ui)
        .params
        .iter()
        .position(|p| p.label == label)
        .unwrap_or_else(|| panic!("{label} takes assignments"))
}

/// Tab until the **Add modulation…** button has the focus.
fn tab_to_button(ui: &mut Ui) {
    for _ in 0..60 {
        if ui.runtime().focused() == Some(&button_id(4)) {
            return;
        }
        tap(ui, Key::Tab);
    }
    panic!("Tab never reached the button");
}

/// An edited row outlasts the focus moving on: Cutoff's value changed in
/// its field, then Tab passes the rows after it to the button, and Enter
/// opens the chooser on Cutoff. Escape and Enter again keep it, since the
/// button and the lists mark no row.
#[test]
fn the_chooser_opens_on_the_row_last_edited() {
    let mut ui = svf();
    let cutoff = param_at(&ui, "Cutoff");
    let index = add(&ui).params[cutoff].index;
    assert!(
        add(&ui).params.len() > cutoff + 1,
        "a row after Cutoff, which Tab passes"
    );
    ui.type_a_value(4, index, "800");
    tab_to_button(&mut ui);
    tap(&mut ui, Key::Enter);
    assert_eq!(add(&ui).open.map(|open| open.param), Some(cutoff), "the edited row");
    tap(&mut ui, Key::Escape);
    assert!(add(&ui).open.is_none());
    assert_eq!(ui.runtime().focused(), Some(&button_id(4)));
    tap(&mut ui, Key::Enter);
    assert_eq!(
        add(&ui).open.map(|open| open.param),
        Some(cutoff),
        "still the edited row"
    );
}

/// A knob turned on the tile edits its row: the chooser opens on Cutoff,
/// though Resonance's field was the last focused.
#[test]
fn a_knob_turned_on_the_tile_marks_its_row() {
    let mut ui = svf();
    let cutoff = param_at(&ui, "Cutoff");
    let resonance = param_at(&ui, "Resonance");
    let row = add(&ui).params[resonance].row.clone();
    ui.focus(&ids::part(&row, "value"));
    let widget = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(4))
        .expect("the SVF")
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("cutoff"))
        .expect("a Cutoff knob");
    ui.send(AppMessage::Canvas(CanvasEvent::SetControl {
        module: 4,
        widget,
        part: loom_canvas::ControlPart::Main,
        position: 0.3,
    }));
    ui.redraw();
    click(&mut ui, &button_id(4));
    assert_eq!(add(&ui).open.map(|open| open.param), Some(cutoff));
}

/// An output dropped on a row edits it: the chooser opens on that row.
#[test]
fn a_drop_on_a_row_marks_it() {
    let mut ui = svf();
    let resonance = param_at(&ui, "Resonance");
    let option = add(&ui).params[resonance].clone();
    let source = {
        let graph = ui.app().session.controller.graph();
        let level = ui.app().session.hierarchy.level_of(ModuleId(4));
        crate::modulation::sources(graph)
            .into_iter()
            .find(|s| s.module != ModuleId(4) && ui.app().session.hierarchy.level_of(s.module) == level)
            .expect("an output at this level")
    };
    let from = loom_canvas::PortRef {
        module: source.module.0,
        output: true,
        index: source.port,
    };
    let at = ui.runtime().bounds(&option.row).expect("Resonance's row").center();
    ui.send(AppMessage::Canvas(CanvasEvent::AssignDrag {
        from,
        start: at,
        at: Some(at),
        zoom: 1.0,
    }));
    ui.send(AppMessage::Canvas(CanvasEvent::AssignDrop { from, at: Some(at) }));
    ui.redraw();
    assert!(crate::modulation::exists(
        ui.app().session.controller.graph(),
        source,
        ModuleId(option.module),
        option.index
    ));
    click(&mut ui, &button_id(4));
    assert_eq!(add(&ui).open.map(|open| open.param), Some(resonance));
}

/// With no row edited since the tile was selected, the row that last had
/// the keyboard focus is the one: Shift+Tab from the button into a row,
/// then Tab back and Enter. The button's press and Escape mark nothing.
#[test]
fn with_no_edit_the_last_focused_row_is_chosen() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    tap(&mut ui, Key::Escape);
    assert_eq!(ui.runtime().focused(), Some(&button_id(4)));
    ui.tap(Key::Tab, Modifiers::SHIFT);
    ui.redraw();
    let part = ui.runtime().focused().expect("a part of a row").clone();
    let expected = add(&ui)
        .params
        .iter()
        .position(|p| part.is_under(&p.row))
        .unwrap_or_else(|| panic!("{part} is in a row that takes assignments"));
    assert_ne!(expected, 0, "a row other than the first, which is the default");
    assert!(ui.app().session.gestures.rows().edited.is_none(), "nothing edited");
    tab_to_button(&mut ui);
    tap(&mut ui, Key::Enter);
    assert_eq!(add(&ui).open.map(|open| open.param), Some(expected));
}

/// With no row focused or edited, the chooser opens on the first parameter.
#[test]
fn the_chooser_opens_on_the_first_parameter_by_default() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    assert_eq!(add(&ui).open.map(|open| open.param), Some(0));
}

/// Enter on a source makes the assignment, as a drop does, closes the
/// chooser, and puts the focus on the new assignment's depth slider.
#[test]
fn enter_on_a_source_assigns_it_and_focuses_its_depth() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    tap(&mut ui, Key::Tab);
    let before = ui.app().session.controller.graph().assignments().count();
    let open = add(&ui).open.expect("open");
    let source = open.sources[open.highlight].source;
    let chosen = add(&ui).params[open.param].clone();
    tap(&mut ui, Key::Enter);
    let graph = ui.app().session.controller.graph();
    assert_eq!(graph.assignments().count(), before + 1, "one assignment");
    assert!(crate::modulation::exists(
        graph,
        source,
        ModuleId(chosen.module),
        chosen.index
    ));
    assert!(add(&ui).open.is_none(), "the chooser closed");
    let focused = ui.runtime().focused().expect("a focus").to_string();
    assert!(
        focused.starts_with(&chosen.row.to_string()) && focused.ends_with("/depth"),
        "the new card's depth: {focused}"
    );
}

/// A source that already drives the chosen parameter is greyed: a screen
/// reader hears it as unavailable, and Enter on it does nothing. With
/// every output on the parameter, the source list says so, with the
/// parameter's label.
#[test]
fn a_greyed_source_cannot_be_picked_and_a_full_list_says_so() {
    let mut ui = svf();
    let cutoff = add(&ui)
        .params
        .iter()
        .position(|p| p.label == "Cutoff")
        .expect("Cutoff");
    let option = add(&ui).params[cutoff].clone();
    // Every output at this level on Cutoff.
    let sources: Vec<_> = {
        let graph = ui.app().session.controller.graph();
        let level = ui.app().session.hierarchy.level_of(ModuleId(4));
        crate::modulation::sources(graph)
            .into_iter()
            .filter(|s| ui.app().session.hierarchy.level_of(s.module) == level)
            .collect()
    };
    for source in &sources {
        if !crate::modulation::exists(ui.app().session.controller.graph(), *source, ModuleId(4), option.index) {
            ui.app_mut()
                .session
                .controller
                .add_assignment(*source, ModuleId(4), option.index, 0.25)
                .expect("an assignment");
        }
    }
    ui.app_mut().commit();
    ui.app_mut().refresh();
    ui.redraw();
    let tile = 4;
    let chooser = |message| AppMessage::Modulation(crate::modulation::Message::Chooser(message));
    ui.send(chooser(Message::Toggle { tile }));
    ui.send(chooser(Message::Param { tile, param: cutoff }));
    ui.redraw();
    let open = add(&ui).open.expect("open");
    assert!(open.sources.iter().all(|s| !s.enabled));
    assert_eq!(
        open.empty.as_deref(),
        Some("Every output here already modulates Cutoff.")
    );
    let tree = ui.a11y_tree();
    let note = tree.node_by_id(&ids::panel(4).with("modulation").with("empty"));
    assert_eq!(note.value(), Some("Every output here already modulates Cutoff."));
    let count = ui.app().session.controller.graph().assignments().count();
    ui.focus(&source_list_id(4));
    tap(&mut ui, Key::Enter);
    assert_eq!(
        ui.app().session.controller.graph().assignments().count(),
        count,
        "nothing picked"
    );
    let tree = ui.a11y_tree();
    let first = source_option_id(4, open.sources[0].source);
    assert!(tree.node_by_id(&first).is_disabled(), "said as unavailable");
}

/// Escape closes the chooser with no change, from anywhere in it, and puts
/// the focus on the button, which reads Add modulation… again; the
/// selection and the canvas are as they were. Cancel does the same.
#[test]
fn escape_and_cancel_close_the_chooser_with_no_change() {
    let mut ui = svf();
    let count = ui.app().session.controller.graph().assignments().count();
    for from in [param_list_id(4), source_list_id(4)] {
        click(&mut ui, &button_id(4));
        ui.focus(&from);
        tap(&mut ui, Key::Escape);
        assert!(add(&ui).open.is_none(), "Escape from {from} closes it");
        assert_eq!(ui.runtime().focused(), Some(&button_id(4)));
        assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), vec![4]);
        assert!(!ui.app().canvas_has_focus(), "the keys stay in the inspector");
    }
    click(&mut ui, &button_id(4));
    assert!(add(&ui).open.is_some());
    click(&mut ui, &button_id(4));
    assert!(add(&ui).open.is_none(), "Cancel closes it");
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&button_id(4)).name(), Some("Add modulation…"));
    assert_eq!(ui.app().session.controller.graph().assignments().count(), count);
}

/// The chooser's two lists are listboxes, as the APG's Listbox pattern
/// names them: each a list box with one stop and its chosen option as its
/// active descendant, each option a list box option, the chosen one
/// selected (`ui.a11y_tree()`).
#[test]
fn the_two_lists_are_listboxes_of_options() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    let open = add(&ui).open.expect("open");
    let options = add(&ui);
    let tree = ui.a11y_tree();
    for (list, active) in [
        (param_list_id(4), param_option_id(4, &options.params[open.param].key)),
        (
            source_list_id(4),
            source_option_id(4, open.sources[open.highlight].source),
        ),
    ] {
        let node = tree.node_by_id(&list);
        assert_eq!(node.role(), accesskit::Role::ListBox, "{list}");
        assert_eq!(node.active_descendant(), Some(&active), "{list}");
        let chosen = tree.node_by_id(&active);
        assert_eq!(chosen.role(), accesskit::Role::ListBoxOption);
        assert!(chosen.is_selected(), "{active}");
    }
    let named = tree.node_by_id(&param_option_id(4, &options.params[0].key));
    assert_eq!(named.name(), Some(options.params[0].text().as_str()));
}

/// The chooser closes when its tile is no longer the one the inspector
/// shows.
#[test]
fn the_chooser_closes_when_the_selection_moves() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    assert!(ui.app().session.gestures.chooser().is_some());
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![3])));
    assert!(ui.app().session.gestures.chooser().is_none());
}

/// The button's and the lists' focus rings reach no other part of the
/// inspector: the chooser keeps the room of the column's spacing around
/// it (ui-layer.md, section 6, rule 3).
#[test]
fn the_choosers_rings_reach_no_neighbour() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    let ring = crate::style::focus_ring();
    let reach = ring.offset + ring.width;
    let tree = ui.a11y_tree();
    let others: Vec<_> = tree
        .parts_under(&ids::panel(4))
        .into_iter()
        .filter(|id| !id.is_under(&ids::panel(4).with("modulation")))
        .filter(|id| {
            matches!(
                tree.node_by_id(id).role(),
                accesskit::Role::Button
                    | accesskit::Role::Slider
                    | accesskit::Role::TextInput
                    | accesskit::Role::CheckBox
            )
        })
        .filter_map(|id| ui.runtime().bounds(&id).map(|at| (id, at)))
        .collect();
    for part in [button_id(4), param_list_id(4), source_list_id(4)] {
        let at = ui.runtime().bounds(&part).expect("laid out");
        let ringed = at.expand(reach);
        for (other, there) in &others {
            let overlap = ringed.x + ringed.width - there.x > 0.01
                && there.x + there.width - ringed.x > 0.01
                && ringed.y + ringed.height - there.y > 0.01
                && there.y + there.height - ringed.y > 0.01;
            assert!(!overlap, "{part}'s ring reaches {other}: {ringed:?} over {there:?}");
        }
    }
}

/// On a sub-patch's tile the chooser lists its surface's rows, and its
/// sources come from the tile's level, not from inside it (sub-patches.md,
/// a modulation reaches inside only through an exposed parameter).
#[test]
fn a_sub_patch_chooser_takes_its_sources_from_the_tiles_level() {
    let mut ui = Ui::open("nested-subtractive.ron");
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![2])));
    ui.redraw();
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("the sub-patch's inspector");
    };
    let Some(add) = rows.add else {
        panic!(
            "the surface has a row that takes an assignment: {:?}",
            rows.params.len()
        );
    };
    let tile = add.tile;
    assert_eq!(tile, 2);
    ui.send(AppMessage::Modulation(crate::modulation::Message::Chooser(
        Message::Toggle { tile },
    )));
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("the sub-patch's inspector");
    };
    let open = rows.add.and_then(|add| add.open).expect("open");
    let hierarchy = &ui.app().session.hierarchy;
    let level = hierarchy.level_of(ModuleId(2));
    assert!(!open.sources.is_empty());
    assert!(
        open.sources
            .iter()
            .all(|s| hierarchy.level_of(s.source.module) == level),
        "every source on the tile's level"
    );
}
