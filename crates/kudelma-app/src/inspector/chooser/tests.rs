//! The assignment chooser through real input (visual-system.md, The
//! inspector, the assignment chooser; criteria 973 and 974).

use super::*;
use crate::Message as AppMessage;
use crate::inspector::{Inspector, ids};
use crate::ui_test::Ui;
use kudelma_canvas::CanvasEvent;
use kudelma_core::param;
use kudelma_modules::transport;
use kudelma_ui_core::{Key, Modifiers};

/// The subtractive patch with the Multimode Filter (module 4) selected, its rows laid
/// out.
fn svf() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![4])));
    ui.lay_out_panels();
    ui
}

/// The Multimode Filter's button and chooser as the inspector shows them now.
fn add(ui: &Ui) -> AddModulation {
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("the Multimode Filter's inspector");
    };
    rows.add.expect("the Multimode Filter takes assignments")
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

/// The place in the Multimode Filter's parameter list of the row labelled `label`.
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
        .expect("the Multimode Filter")
        .descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds("cutoff"))
        .expect("a Cutoff knob");
    ui.send(AppMessage::Canvas(CanvasEvent::SetControl {
        module: 4,
        widget,
        part: kudelma_canvas::ControlPart::Main,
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
    let from = kudelma_canvas::PortRef {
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
    let node = tree.node_by_id(&first);
    assert!(node.is_disabled(), "said as unavailable");
    assert_eq!(node.description(), Some("Already modulates Cutoff"), "and why");
    let highlighted = tree.node_by_id(&source_option_id(4, open.sources[open.highlight].source));
    assert!(
        highlighted.is_disabled() && highlighted.is_selected(),
        "a greyed option can be the highlighted one"
    );
}

/// Escape closes the chooser with no change, from anywhere in it, and puts
/// the focus on the button, which reads Add modulation… again; the
/// selection and the canvas are as they were. Cancel does the same.
#[test]
fn escape_and_cancel_close_the_chooser_with_no_change() {
    let mut ui = svf();
    // Tall enough to show the middle of both lists, where `focus` presses.
    ui.resize(crate::ui_test::WINDOW.width, 1300.0);
    ui.lay_out_panels();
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
    // Each list has a visible caption above it, the same words as its
    // accessible label.
    for (list, caption) in [(param_list_id(4), "Parameter"), (source_list_id(4), "Source")] {
        assert_eq!(tree.node_by_id(&list).name(), Some(caption), "{list}");
        let at = ui.runtime().bounds(&list).expect("the list");
        let shown = ui
            .text(caption)
            .unwrap_or_else(|| panic!("the caption {caption} shows"));
        assert!(
            shown.y + shown.height <= at.y && shown.x >= at.x - 1.0,
            "{caption} above its list: {shown:?} over {at:?}"
        );
    }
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
    // A pick makes the assignment on the exposed parameter inside, and the
    // boundary does not refuse it.
    let chosen = rows_add(&ui).params[open.param].clone();
    let source = open.sources[open.highlight].source;
    assert!(open.sources[open.highlight].enabled);
    ui.send(AppMessage::Modulation(crate::modulation::Message::Chooser(
        Message::Pick {
            tile,
            source: open.highlight,
        },
    )));
    assert!(
        crate::modulation::exists(
            ui.app().session.controller.graph(),
            source,
            ModuleId(chosen.module),
            chosen.index
        ),
        "the assignment is made across the boundary"
    );
    let status = ui.app().alerts.status();
    assert!(
        status.contains(" modulates ") && !status.starts_with("Warning") && !status.starts_with("Error"),
        "said as made, not refused: {status}"
    );
}

/// The sub-patch tile's button and chooser.
fn rows_add(ui: &Ui) -> AddModulation {
    let Inspector::SubPatch(rows) = ui.app().inspector_model() else {
        panic!("the sub-patch's inspector");
    };
    rows.add.expect("the surface takes assignments")
}

/// Space on the highlighted source picks it, as Enter does, and a click on
/// a source picks that one (criterion 974).
#[test]
fn space_and_a_click_pick_a_source() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    tap(&mut ui, Key::Tab);
    let open = add(&ui).open.expect("open");
    let chosen = add(&ui).params[open.param].clone();
    let spaced = open.sources[open.highlight].source;
    tap(&mut ui, Key::Space);
    let graph = ui.app().session.controller.graph();
    assert!(
        crate::modulation::exists(graph, spaced, ModuleId(chosen.module), chosen.index),
        "Space picks"
    );
    assert!(add(&ui).open.is_none());

    click(&mut ui, &button_id(4));
    let open = add(&ui).open.expect("open again");
    let chosen = add(&ui).params[open.param].clone();
    // A source that can be picked, other than the highlighted one, and on
    // screen to be clicked.
    let row = open
        .sources
        .iter()
        .enumerate()
        .filter(|(at, row)| row.enabled && *at != open.highlight)
        .map(|(_, row)| row)
        .find(|row| {
            let id = source_option_id(4, row.source);
            ui.runtime()
                .shown_bounds(&id)
                .is_some_and(|shown| Some(shown) == ui.runtime().bounds(&id))
        })
        .expect("a source on screen that can be picked");
    click(&mut ui, &source_option_id(4, row.source));
    let graph = ui.app().session.controller.graph();
    assert!(
        crate::modulation::exists(graph, row.source, ModuleId(chosen.module), chosen.index),
        "a click picks the source clicked"
    );
}

/// Home and End go to the first and the last option of each list (WAI-ARIA
/// APG, Listbox; criterion 974).
#[test]
fn home_and_end_go_to_the_ends_of_each_list() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    let count = add(&ui).params.len();
    tap(&mut ui, Key::End);
    assert_eq!(add(&ui).open.map(|open| open.param), Some(count - 1));
    tap(&mut ui, Key::Home);
    assert_eq!(add(&ui).open.map(|open| open.param), Some(0));
    tap(&mut ui, Key::Tab);
    let sources = add(&ui).open.expect("open").sources.len();
    assert!(sources > 1, "more than one source");
    tap(&mut ui, Key::End);
    assert_eq!(add(&ui).open.map(|open| open.highlight), Some(sources - 1));
    tap(&mut ui, Key::Home);
    assert_eq!(add(&ui).open.map(|open| open.highlight), Some(0));
}

/// Tab moves forward from Cancel to the parameter list (criterion 974).
#[test]
fn tab_moves_from_cancel_to_the_parameter_list() {
    let mut ui = svf();
    click(&mut ui, &button_id(4));
    ui.tap(Key::Tab, Modifiers::SHIFT);
    ui.redraw();
    assert_eq!(ui.runtime().focused(), Some(&button_id(4)), "Cancel");
    tap(&mut ui, Key::Tab);
    assert_eq!(ui.runtime().focused(), Some(&param_list_id(4)));
}

/// A parameter that shapes the graph, such as MIDI Note's voice count, has
/// a row but is not in the chooser's list, since no assignment can reach
/// it (criterion 974).
#[test]
fn a_graph_shaping_parameter_is_not_listed() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![1])));
    ui.redraw();
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("MIDI Note's inspector");
    };
    let voices = rows
        .params
        .iter()
        .find(|row| row.spec.name == "voices")
        .expect("a Voices row");
    assert!(voices.spec.options.shapes_graph);
    let listed = rows.add.map(|add| add.params).unwrap_or_default();
    assert!(
        listed.iter().all(|p| p.index != voices.index),
        "Voices is not offered: {listed:?}"
    );
}

/// A slot whose part is a Ladder filter, with a noise source beside it.
fn slot_patch() -> Ui {
    let app = crate::tests::app_with_text(
        r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 1, kind: "core.osc.noise@1"),
        PatchModule(id: 2, kind: "core.filter.ladder@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.mod.lfo@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)"#,
    );
    let mut ui = Ui::with_app(app);
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![9])));
    ui.redraw();
    ui
}

/// The chooser in a slot's inspector lists its part's parameters, and a
/// pick assigns the part's parameter (criterion 974).
#[test]
fn the_chooser_works_in_a_slots_inspector() {
    let mut ui = slot_patch();
    let Inspector::Slot(rows) = ui.app().inspector_model() else {
        panic!("a slot's inspector");
    };
    let add = rows.add.expect("the part's rows take assignments");
    assert_eq!(add.tile, 9);
    click(&mut ui, &button_id(9));
    tap(&mut ui, Key::Tab);
    let Inspector::Slot(rows) = ui.app().inspector_model() else {
        panic!("a slot's inspector");
    };
    let add = rows.add.expect("still there");
    let open = add.open.expect("open");
    let chosen = add.params[open.param].clone();
    assert_eq!(chosen.module, 2, "the part's parameter");
    let source = open.sources[open.highlight].source;
    tap(&mut ui, Key::Enter);
    assert!(crate::modulation::exists(
        ui.app().session.controller.graph(),
        source,
        ModuleId(2),
        chosen.index
    ));
}

/// A chooser whose tile is left with no row that takes an assignment
/// closes: the slot's part is taken out, and its rows with it (security
/// review, `add_modulation`).
#[test]
fn the_chooser_closes_when_its_tile_has_no_rows_left() {
    let mut ui = slot_patch();
    click(&mut ui, &button_id(9));
    assert!(ui.app().session.gestures.chooser().is_some());
    ui.send(AppMessage::SwapSlot {
        slot: 9,
        to: crate::slots::SwapTarget::Empty,
    });
    ui.redraw();
    assert!(ui.app().shown_add_modulation().is_none(), "no rows left");
    assert!(ui.app().session.gestures.chooser().is_none(), "the chooser closed");
}

/// The highlighted source stays on screen: with 30 outputs the list runs
/// below the inspector's fold, and End scrolls the column to the last
/// source (WAI-ARIA APG, Listbox).
#[test]
fn the_highlighted_option_stays_on_screen() {
    let saws: String = (10..40)
        .map(|id| format!("        PatchModule(id: {id}, kind: \"core.osc.oscillator@1\"),\n"))
        .collect();
    let app = crate::tests::app_with_text(&format!(
        r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 4, kind: "core.filter.multimode@2"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
{saws}    ],
    cables: [
        PatchCable(from: (4, "low_pass"), to: (3, "in")),
    ],
)"#
    ));
    let mut ui = Ui::with_app(app);
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![4])));
    ui.redraw();
    click(&mut ui, &button_id(4));
    tap(&mut ui, Key::Tab);
    let open = add(&ui).open.expect("open");
    assert!(open.sources.len() >= 30, "30 sources: {}", open.sources.len());
    let last = source_option_id(4, open.sources[open.sources.len() - 1].source);
    assert_ne!(
        ui.runtime().shown_bounds(&last),
        ui.runtime().bounds(&last),
        "the last source starts below the fold"
    );
    tap(&mut ui, Key::End);
    assert_eq!(
        ui.runtime().shown_bounds(&last),
        ui.runtime().bounds(&last),
        "End scrolls it into view"
    );
    tap(&mut ui, Key::Home);
    let first = source_option_id(4, open.sources[0].source);
    assert_eq!(
        ui.runtime().shown_bounds(&first),
        ui.runtime().bounds(&first),
        "Home scrolls back"
    );
}

/// An edit on another module marks no row: Resonance's value is typed,
/// then Space runs the Transport, which sets its Run parameter, and the
/// chooser still opens on Resonance (review, round 3, item 1).
#[test]
fn an_edit_on_another_module_marks_nothing() {
    let mut ui = svf();
    let resonance = param_at(&ui, "Resonance");
    assert_ne!(resonance, 0, "a row other than the default");
    let index = add(&ui).params[resonance].index;
    ui.type_a_value(4, index, "0.4");
    let transport = ui.app().session.controller.transport_module().expect("a Transport");
    let run = |ui: &Ui| {
        let node = ui
            .app()
            .session
            .controller
            .graph()
            .node(transport)
            .expect("the Transport");
        node.params[param!(transport::TRANSPORT, "run").index()]
    };
    let before = run(&ui);
    ui.send(AppMessage::Canvas(CanvasEvent::ToggleRun));
    assert_ne!(run(&ui), before, "Space set the Transport's Run");
    ui.redraw();
    click(&mut ui, &button_id(4));
    assert_eq!(add(&ui).open.map(|open| open.param), Some(resonance));
}

/// Envelope 5 in the subtractive patch, selected, with its rows laid out.
fn envelope() -> Ui {
    let mut ui = Ui::open("subtractive.ron");
    // Tall enough that Envelope's whole inspector, button included, shows
    // without scrolling, so a click reaches it.
    ui.resize(crate::ui_test::WINDOW.width, 1200.0);
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![5])));
    ui.lay_out_panels();
    ui
}

/// Envelope's button and chooser as the inspector shows them now.
fn envelope_add(ui: &Ui) -> AddModulation {
    let Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("Envelope's inspector");
    };
    rows.add.expect("Envelope takes assignments")
}

/// The place of `label` in Envelope's chooser list.
fn envelope_param(ui: &Ui, label: &str) -> usize {
    envelope_add(ui)
        .params
        .iter()
        .position(|p| p.label == label)
        .unwrap_or_else(|| panic!("{label} takes assignments"))
}

/// Tab until Envelope's button has the focus.
fn tab_to_envelope_button(ui: &mut Ui) {
    for _ in 0..60 {
        if ui.runtime().focused() == Some(&button_id(5)) {
            return;
        }
        tap(ui, Key::Tab);
    }
    panic!("Tab never reached the button");
}

/// A press on a middle row's slider is an edit, and outlasts the focus
/// that Tab then moves past the rows after it: the chooser opens on
/// Sustain (decision B).
#[test]
fn a_press_outlasts_a_later_focus() {
    let mut ui = envelope();
    let sustain = envelope_param(&ui, "Sustain");
    let count = envelope_add(&ui).params.len();
    assert!(sustain > 0 && sustain + 1 < count, "a middle row");
    let row = envelope_add(&ui).params[sustain].row.clone();
    click(&mut ui, &ids::part(&row, "value"));
    tab_to_envelope_button(&mut ui);
    tap(&mut ui, Key::Enter);
    assert_eq!(envelope_add(&ui).open.map(|open| open.param), Some(sustain));
}

/// The marks start again when the tile is selected again: Sustain's edit
/// is forgotten after another tile is selected, and the chooser opens on
/// the first parameter (decision B).
#[test]
fn the_marks_start_again_on_selection() {
    let mut ui = envelope();
    let sustain = envelope_param(&ui, "Sustain");
    let index = envelope_add(&ui).params[sustain].index;
    ui.type_a_value(5, index, "0.5");
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![4])));
    ui.redraw();
    ui.send(AppMessage::Canvas(CanvasEvent::Select(vec![5])));
    ui.redraw();
    click(&mut ui, &button_id(5));
    assert_eq!(envelope_add(&ui).open.map(|open| open.param), Some(0));
}

/// With no edit, a middle row that a key moved the focus onto is the one:
/// Shift+Tab from the button back into a middle row, then a press on the
/// button, which marks nothing (decision B).
#[test]
fn with_no_edit_a_focused_middle_row_is_chosen() {
    let mut ui = envelope();
    let params = envelope_add(&ui).params;
    let count = params.len();
    click(&mut ui, &button_id(5));
    tap(&mut ui, Key::Escape);
    assert_eq!(ui.runtime().focused(), Some(&button_id(5)));
    // Back until the focus is in a row that is neither the first nor the
    // last.
    let mut middle = None;
    for _ in 0..30 {
        ui.tap(Key::Tab, Modifiers::SHIFT);
        ui.redraw();
        let part = ui.runtime().focused().expect("a focus").clone();
        if let Some(at) = params.iter().position(|p| part.is_under(&p.row))
            && at > 0
            && at + 1 < count
        {
            middle = Some(at);
            break;
        }
    }
    let middle = middle.expect("a middle row took the focus");
    assert!(ui.app().session.gestures.rows().edited.is_none(), "nothing edited");
    click(&mut ui, &button_id(5));
    assert_eq!(envelope_add(&ui).open.map(|open| open.param), Some(middle));
}
