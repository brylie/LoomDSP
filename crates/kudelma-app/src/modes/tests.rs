//! The mode gestures in the app (sub-patches.md, The editor for modes;
//! ADR-0040).

use super::*;
use crate::inspector::Inspector;
use crate::{Loaded, Message as AppMessage, Source};
use kudelma_core::{EngineConfig, param, param_index};
use kudelma_modules::{filter, math, osc, test_modules};
use kudelma_patch::flatten::COPY_STEP;
use kudelma_patch::{ModulePath, modes};

/// A note into a Voice sub-patch (a phase into a sine into a filter, the
/// filter's cutoff exposed), out to the audio output.
const VOICE: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Modes"),
    subpatches: {
        "voice": SubPatch(
            metadata: Metadata(name: "Voice"),
            modules: [
                PatchModule(id: 1, kind: "core.struct.input@1", label: Some("pitch"), position: Some((0.0, 0.0))),
                PatchModule(id: 2, kind: "core.phase.generator@1", position: Some((200.0, 0.0))),
                PatchModule(id: 3, kind: "core.osc.oscillator@1", position: Some((400.0, 0.0))),
                PatchModule(id: 4, kind: "core.struct.output@1", label: Some("out"), position: Some((800.0, 0.0))),
                PatchModule(id: 5, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 1000.0}, position: Some((600.0, 0.0))),
                PatchModule(id: 6, kind: "core.math.multiply@1", position: Some((600.0, 200.0))),
            ],
            cables: [
                PatchCable(from: (1, "out"), to: (2, "pitch")),
                PatchCable(from: (2, "phase"), to: (3, "phase")),
                PatchCable(from: (3, "out"), to: (5, "in")),
                PatchCable(from: (5, "low_pass"), to: (4, "in")),
            ],
            exposed: [Exposed(name: "Cutoff", module: 5, param: "cutoff")],
        ),
    },
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1", position: Some((0.0, 0.0))),
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice"), position: Some((200.0, 0.0))),
        PatchModule(id: 3, kind: "core.io.audio-out@1", position: Some((400.0, 0.0))),
        PatchModule(id: 4, kind: "core.clock.transport@1", position: Some((0.0, 200.0))),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)"#;

/// The app with `text` open, no audio.
fn app_with(text: &str) -> App {
    let patch = kudelma_patch::Patch::from_ron(text).unwrap();
    let loaded = Loaded::read(
        EngineConfig::default(),
        false,
        Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &crate::tests::app_args(),
        crate::settings::Rig::empty(),
        false,
    )
}

/// Sends a mode gesture.
fn mode(app: &mut App, message: Message) {
    let _ = app.send(AppMessage::Mode(message));
}

/// The flat id at `path`, if any.
fn at(app: &App, path: &[u32]) -> Option<ModuleId> {
    app.session.hierarchy.ids().get(&ModulePath(path.to_vec()))
}

/// The inspector rows of the Voice tile.
fn voice_rows(app: &mut App) -> crate::inspector::SubPatchRows {
    app.session.selection = [2].into();
    match app.ui_snapshot().inspector {
        Inspector::SubPatch(rows) => rows,
        other => panic!("not a sub-patch inspector: {other:?}"),
    }
}

/// How many flat modules of `id` (such as `core.filter.multimode`) the graph holds.
fn count(app: &App, id: &str) -> usize {
    app.session
        .controller
        .graph()
        .nodes()
        .filter(|(_, n)| n.descriptor.id == id)
        .count()
}

/// Mode and Copies from the inspector: Stack, then 4 copies, each one undo
/// step; a turn of the inner cutoff reaches every copy at once; undo takes
/// the copies away and keeps copy 0.
#[test]
fn stack_from_the_inspector_with_copies_that_follow_a_turn() {
    let mut app = app_with(VOICE);
    assert_eq!(voice_rows(&mut app).mode, Mode::Single);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Stack,
        },
    );
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("make stack"));
    assert_eq!(count(&app, filter::SVF.id), 1, "one copy changes nothing");
    mode(&mut app, Message::SetCopies { tile: 2, copies: 4 });
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("set Copies"));
    assert_eq!(count(&app, filter::SVF.id), 4);
    let rows = voice_rows(&mut app);
    assert_eq!((rows.mode, rows.copies), (Mode::Stack, 4));
    assert_eq!(rows.spread.len(), 1);
    // The breadcrumb names the count.
    app.show_level(&ModulePath::top(2));
    assert_eq!(app.ui_snapshot().level.last().map(String::as_str), Some("Voice ×4"));
    let svf = at(&app, &[2, 5]).unwrap();
    let copy = at(&app, &[2, COPY_STEP + 3, 5]).unwrap();
    let cutoff = param!(filter::SVF, "cutoff").index();
    app.set_param(svf.0, cutoff, 3000.0);
    assert_eq!(
        app.session.controller.graph().node(copy).unwrap().params[cutoff],
        3000.0
    );
    // The copies are not tiles.
    assert!(!app.ui_snapshot().tiles.iter().any(|t| t.id == copy.0));
    app.show_level(&ModulePath::root());
    app.undo();
    app.undo();
    assert_eq!(count(&app, filter::SVF.id), 1);
    assert_eq!(at(&app, &[2, 5]), Some(svf), "copy 0 keeps its id");
}

/// A cable made inside a stack reaches every copy, and its undo is one
/// step that takes it from every copy.
#[test]
fn an_edit_inside_reaches_every_copy_as_one_step() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Stack,
        },
    );
    mode(&mut app, Message::SetCopies { tile: 2, copies: 3 });
    app.show_level(&ModulePath::top(2));
    let (sine, mul) = (at(&app, &[2, 3]).unwrap(), at(&app, &[2, 6]).unwrap());
    let cables_into_muls = |app: &App| {
        app.session
            .controller
            .graph()
            .cables()
            .filter(|(_, to)| app.session.controller.graph().node(to.module).unwrap().descriptor.id == math::MUL.id)
            .count()
    };
    let _ = app.send(AppMessage::Canvas(kudelma_canvas::CanvasEvent::Connect {
        from: kudelma_canvas::PortRef {
            module: sine.0,
            index: 0,
            output: true,
        },
        to: kudelma_canvas::PortRef {
            module: mul.0,
            index: 0,
            output: false,
        },
    }));
    assert_eq!(cables_into_muls(&app), 3);
    app.undo();
    assert_eq!(cables_into_muls(&app), 0);
}

/// Select from the inspector: the Member control is first on the surface
/// and in the inspector, `Member: 1 (Voice)`; Add member adds "Voice 2";
/// single with two members is refused; the last member cannot go; inside,
/// any other module is refused.
#[test]
fn select_members_and_the_member_control() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Select,
        },
    );
    let rows = voice_rows(&mut app);
    assert_eq!(rows.mode, Mode::Select);
    assert_eq!(rows.members.len(), 1);
    assert!(rows.params[0].member, "the Member control comes first");
    assert_eq!(rows.params[0].label, "Member: 1 (Voice)");
    mode(&mut app, Message::AddMember(2));
    assert_eq!(app.ui_snapshot().undo.as_deref(), Some("add member"));
    let rows = voice_rows(&mut app);
    let names: Vec<&str> = rows.members.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, vec!["Voice", "Voice 2"]);
    assert_eq!(count(&app, filter::SVF.id), 2);
    // Member 2 from the surface control.
    let member = app.session.hierarchy.member_module(&ModulePath::top(2)).unwrap();
    let target = app
        .control_target(2, crate::surface::WidgetIndex(0), kudelma_canvas::ControlPart::Main)
        .unwrap();
    assert_eq!(target.module, member);
    assert_eq!((target.spec.min, target.spec.max), (1.0, 2.0));
    app.set_param(member.0, target.index, 2.0);
    assert_eq!(voice_rows(&mut app).params[0].label, "Member: 2 (Voice 2)");
    // Refusals.
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Single,
        },
    );
    assert_eq!(app.alerts.status(), modes::several_members("Voice", Mode::Single));
    mode(&mut app, Message::RemoveMember(rows.members[1].id));
    assert_eq!(voice_rows(&mut app).members.len(), 1);
    mode(&mut app, Message::RemoveMember(rows.members[0].id));
    assert_eq!(app.alerts.status(), modes::last_member(Mode::Select));
    app.show_level(&ModulePath::top(2));
    let refused = app.refuses_kind(osc::OSCILLATOR.id);
    assert_eq!(refused, Some(modes::only_members(Mode::Select)));
}

/// A stack's dissolve and Save to library are refused with their texts,
/// and Make slot works inside a stack of more than one copy.
#[test]
fn a_stack_refuses_dissolve_library_and_slots() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Stack,
        },
    );
    mode(&mut app, Message::SetCopies { tile: 2, copies: 2 });
    app.session.selection = [2].into();
    app.dissolve_subpatch();
    assert_eq!(app.alerts.status(), modes::dissolve_single_only("Voice"));
    assert!(!app.save_to_library(ModuleId(2)));
    assert_eq!(app.alerts.status(), modes::no_library(Mode::Stack));
    // A slot inside a stack is allowed now: a swap fades in every copy
    // (ADR-0044).
    let svf = at(&app, &[2, 5]).unwrap();
    app.make_slot(svf.0, "core.role.filter");
    assert_eq!(app.alerts.status(), "Filter slot made.");
}

/// Stereo spread and a spread slider: the toggle is one step; one slider
/// drag is one step and reaches the file as a share of the knob.
#[test]
fn spread_and_stereo_spread_from_the_inspector() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Stack,
        },
    );
    mode(&mut app, Message::SetCopies { tile: 2, copies: 3 });
    mode(&mut app, Message::SetStereoSpread { tile: 2, on: true });
    assert!(voice_rows(&mut app).stereo_spread);
    for amount in [0.1, 0.2, 0.3] {
        mode(
            &mut app,
            Message::SetSpread {
                tile: 2,
                name: "Cutoff".to_string(),
                amount,
            },
        );
    }
    let _ = app.send(AppMessage::SliderReleased);
    assert_eq!(voice_rows(&mut app).spread[0].amount, 0.3);
    app.undo();
    assert_eq!(voice_rows(&mut app).spread[0].amount, 0.0, "one drag, one step");
    app.undo();
    assert!(!voice_rows(&mut app).stereo_spread);
}

/// The ids of the sub-patch tiles at the top level.
fn top_instances(app: &App) -> Vec<u32> {
    app.session
        .hierarchy
        .structural_tiles(&ModulePath::root())
        .into_iter()
        .filter(|(_, tile)| matches!(tile, kudelma_patch::Tile::Instance(_)))
        .map(|(id, _)| id.0)
        .collect()
}

/// A stack tile copies whole, its Copies and spread with it, and a select
/// tile keeps its members and its Member value (sub-patches.md, How modes
/// meet the rest: Clipboard).
#[test]
fn a_tile_with_a_mode_copies_whole() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Stack,
        },
    );
    mode(&mut app, Message::SetCopies { tile: 2, copies: 3 });
    app.session.selection = [2].into();
    let text = app.copy().expect("the tile copies");
    app.paste(
        kudelma_ui_core::Point::new(600.0, 400.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    let copy = *top_instances(&app).iter().find(|id| **id != 2).expect("a pasted tile");
    let modes = app.session.hierarchy.modes_of(ModuleId(copy)).unwrap();
    assert_eq!((modes.mode, modes.copy_count()), (Mode::Stack, 3));
    assert_eq!(count(&app, filter::SVF.id), 6);

    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Select,
        },
    );
    mode(&mut app, Message::AddMember(2));
    let member = app.session.hierarchy.member_module(&ModulePath::top(2)).unwrap();
    app.set_param(member.0, 0, 2.0);
    app.session.selection = [2].into();
    let text = app.copy().expect("the tile copies");
    app.paste(
        kudelma_ui_core::Point::new(600.0, 400.0),
        kudelma_ui::ClipboardText::Text(text),
    );
    let copy = *top_instances(&app).iter().find(|id| **id != 2).expect("a pasted tile");
    assert_eq!(app.session.hierarchy.members_of(ModuleId(copy)).len(), 2);
    let path = app.session.hierarchy.path_of(ModuleId(copy));
    assert_eq!(
        app.session
            .hierarchy
            .member_value(app.session.controller.graph(), &path),
        Some(2.0)
    );
}

/// Inside a layer, a paste of a module and a cable between members are
/// refused with the layer text; a paste of a sub-patch tile adds a member.
#[test]
fn a_layer_level_refuses_pastes_of_modules_and_cables() {
    let mut app = app_with(VOICE);
    app.session.selection = [1].into();
    let note = app.copy().expect("the note module copies");
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Layer,
        },
    );
    mode(&mut app, Message::AddMember(2));
    let members = app.session.hierarchy.members_of(ModuleId(2));
    app.show_level(&ModulePath::top(2));
    app.session.selection = [members[0].0].into();
    let member_text = app.copy().expect("a member tile copies");
    app.paste(
        kudelma_ui_core::Point::new(0.0, 0.0),
        kudelma_ui::ClipboardText::Text(note),
    );
    assert_eq!(app.alerts.status(), modes::only_members(Mode::Layer));
    let _ = app.send(AppMessage::Canvas(kudelma_canvas::CanvasEvent::Connect {
        from: kudelma_canvas::PortRef {
            module: members[0].0,
            index: 0,
            output: true,
        },
        to: kudelma_canvas::PortRef {
            module: members[1].0,
            index: 0,
            output: false,
        },
    }));
    assert_eq!(app.alerts.status(), modes::only_members(Mode::Layer));
    app.paste(
        kudelma_ui_core::Point::new(0.0, 400.0),
        kudelma_ui::ClipboardText::Text(member_text),
    );
    assert_eq!(app.session.hierarchy.members_of(ModuleId(2)).len(), 3);
}

/// The mode rows draw and their controls work through the view: Add member
/// from a click, then Stereo spread on a stack from a click.
#[test]
fn the_mode_rows_draw_and_answer_clicks() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Select,
        },
    );
    app.session.selection = [2].into();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.click_text("Add member");
    assert_eq!(ui.app().session.hierarchy.members_of(ModuleId(2)).len(), 2);
    assert!(ui.text("Members").is_some() && ui.text("Remove").is_some());
    ui.send(AppMessage::Mode(Message::RemoveMember(
        ui.app().session.hierarchy.members_of(ModuleId(2))[1].0,
    )));
    ui.send(AppMessage::Mode(Message::SetMode {
        tile: 2,
        mode: Mode::Stack,
    }));
    ui.send(AppMessage::Mode(Message::SetCopies { tile: 2, copies: 2 }));
    ui.redraw();
    assert!(ui.text("Copies").is_some() && ui.text("Spread").is_some());
    ui.click_text("Stereo spread");
    assert!(ui.app().session.hierarchy.modes_of(ModuleId(2)).unwrap().stereo_spread);
}

/// Stereo spread is a switch in a form (visual-system.md, Switches): its
/// label at the row's left and its track at the right are one control, so
/// a press on the track toggles it, as a press on the label does
/// (`the_mode_rows_draw_and_answer_clicks`), and a screen reader meets one
/// switch named by the label.
#[test]
fn stereo_spread_toggles_from_its_track_too() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Stack,
        },
    );
    mode(&mut app, Message::SetCopies { tile: 2, copies: 2 });
    app.session.selection = [2].into();
    let mut ui = crate::ui_test::Ui::with_app(app);
    ui.redraw();
    let switch = crate::inspector::ids::part(&crate::inspector::ids::panel(2), "stereo_spread");
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&switch);
    assert_eq!(node.role(), accesskit::Role::Switch);
    assert_eq!(node.name(), Some("Stereo spread"));
    let row = ui.runtime().bounds(&switch).expect("the switch's row");
    let track = kudelma_ui_core::Point::new(row.x + row.width - crate::style::SWITCH, row.y + row.height / 2.0);
    ui.move_to(track);
    ui.press();
    ui.release();
    assert!(ui.app().session.hierarchy.modes_of(ModuleId(2)).unwrap().stereo_spread);
}

/// Member follows the member that plays: moving it up keeps it playing,
/// and removing an earlier member keeps it too (sub-patches.md, The editor
/// for modes).
#[test]
fn member_follows_its_member_when_members_move() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Select,
        },
    );
    mode(&mut app, Message::AddMember(2));
    mode(&mut app, Message::AddMember(2));
    let member = app.session.hierarchy.member_module(&ModulePath::top(2)).unwrap();
    app.set_param(member.0, 0, 2.0);
    assert_eq!(voice_rows(&mut app).params[0].label, "Member: 2 (Voice 2)");
    let second = voice_rows(&mut app).members[1].id;
    mode(
        &mut app,
        Message::MoveMember {
            member: second,
            up: true,
        },
    );
    assert_eq!(voice_rows(&mut app).params[0].label, "Member: 1 (Voice 2)");
    // Undo puts both the order and Member back, as one step.
    app.undo();
    assert_eq!(voice_rows(&mut app).params[0].label, "Member: 2 (Voice 2)");
    let first = voice_rows(&mut app).members[0].id;
    mode(&mut app, Message::RemoveMember(first));
    assert_eq!(voice_rows(&mut app).params[0].label, "Member: 1 (Voice 2)");
}

/// Deleting the last member with the Delete key, or every member at once,
/// says the named refusal and keeps them.
#[test]
fn deleting_the_last_member_by_key_is_refused_with_its_text() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Layer,
        },
    );
    mode(&mut app, Message::AddMember(2));
    let members = app.session.hierarchy.members_of(ModuleId(2));
    app.show_level(&ModulePath::top(2));
    assert!(!app.delete_tiles(&[members[0].0, members[1].0]));
    assert_eq!(app.alerts.status(), modes::last_member(Mode::Layer));
    assert!(app.delete_tiles(&[members[0].0]));
    assert!(!app.delete_tiles(&[members[1].0]));
    assert_eq!(app.alerts.status(), modes::last_member(Mode::Layer));
    assert_eq!(app.session.hierarchy.members_of(ModuleId(2)), vec![members[1]]);
}

/// A member cannot be dissolved inside its layer: its modules would sit at
/// a level that holds only members.
#[test]
fn a_member_cannot_be_dissolved_inside_its_layer() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Layer,
        },
    );
    let member = app.session.hierarchy.members_of(ModuleId(2))[0];
    app.show_level(&ModulePath::top(2));
    app.session.selection = [member.0].into();
    app.dissolve_subpatch();
    assert_eq!(app.alerts.status(), modes::only_members(Mode::Layer));
    assert_eq!(app.session.hierarchy.members_of(ModuleId(2)), vec![member]);
}

/// A Member change is an undo step like any parameter's: the Member module
/// is in the undo snapshot, though the file writes its value on the
/// instance.
#[test]
fn undo_puts_member_back() {
    let mut app = app_with(VOICE);
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Select,
        },
    );
    mode(&mut app, Message::AddMember(2));
    let member = app.session.hierarchy.member_module(&ModulePath::top(2)).unwrap();
    app.turn_param(member.0, 0, 2.0);
    let _ = app.send(AppMessage::SliderReleased);
    assert_eq!(voice_rows(&mut app).params[0].label, "Member: 2 (Voice 2)");
    app.undo();
    assert_eq!(voice_rows(&mut app).params[0].label, "Member: 1 (Voice)");
}

/// A stack of two copies whose inside is a select of two constant members.
const STACKED_SELECT: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Stacked select"),
    subpatches: {
        "stack": SubPatch(
            metadata: Metadata(name: "Stack"),
            mode: Stack,
            copies: 2,
            modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("select"), params: {"member": 2.0}),
                PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
        ),
        "select": SubPatch(
            metadata: Metadata(name: "Select"),
            mode: Select,
            members: [1, 2],
            modules: [
                PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("saw")),
                PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("square")),
            ],
        ),
        "saw": SubPatch(
            metadata: Metadata(name: "Saw"),
            modules: [
                PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 0.25}),
                PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
        ),
        "square": SubPatch(
            metadata: Metadata(name: "Square"),
            modules: [
                PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": -0.25}),
                PatchModule(id: 2, kind: "core.struct.output@1", label: Some("out")),
            ],
            cables: [PatchCable(from: (1, "out"), to: (2, "in"))],
        ),
    },
    modules: [
        PatchModule(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("stack")),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 4, kind: "core.clock.transport@1"),
    ],
    cables: [PatchCable(from: (2, "out"), to: (3, "in"))],
)"#;

/// A select inside a stack: when its playing member moves, Member follows
/// it in every copy, not only copy 0, so the copies play the same member.
#[test]
fn member_follows_its_member_in_every_copy_of_a_stack() {
    use kudelma_patch::flatten::{ADDED_STEP, MEMBER_STEP};
    let mut app = app_with(STACKED_SELECT);
    let member = |app: &App, path: &[u32]| {
        let id = at(app, path).expect("a Member module");
        app.session.controller.graph().node(id).unwrap().params[0]
    };
    let copy0 = [2, 1, ADDED_STEP + MEMBER_STEP];
    let copy1 = [2, COPY_STEP + 1, 1, ADDED_STEP + MEMBER_STEP];
    assert_eq!((member(&app, &copy0), member(&app, &copy1)), (2.0, 2.0));
    let square = app.session.hierarchy.members_of(at(&app, &[2, 1]).unwrap())[1];
    mode(
        &mut app,
        Message::MoveMember {
            member: square.0,
            up: true,
        },
    );
    assert_eq!((member(&app, &copy0), member(&app, &copy1)), (1.0, 1.0));
}

/// A stack's structural edit either widens every copy once or changes none.
#[test]
fn structural_stack_edits_are_atomic_and_compile_once() {
    use std::sync::atomic::Ordering;
    let patch = kudelma_patch::Patch::from_ron(
        r#"Patch(version: 1,
        subpatches: {"voice": SubPatch(
            modules: [(id: 1, kind: "test.voices@1"),
                      (id: 2, kind: "core.math.add@1"),
                      (id: 3, kind: "core.struct.output@1", label: Some("out"))],
            cables: [(from: (1, "out"), to: (2, "a")),
                     (from: (2, "out"), to: (3, "in"))])},
        modules: [(id: 2, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
                  (id: 3, kind: "core.io.audio-out@1")],
        cables: [(from: (2, "out"), to: (3, "in"))])"#,
    )
    .unwrap();
    let loaded = Loaded::read(
        EngineConfig {
            max_modules: 32,
            ..EngineConfig::default()
        },
        false,
        Source::Recovered(Box::new(patch)),
        &kudelma_patch::NoLibrary,
    )
    .unwrap();
    let mut app = App::assemble(
        Err("test".into()),
        48_000.0,
        loaded,
        1,
        &crate::tests::app_args(),
        crate::settings::Rig::empty(),
        false,
    );
    mode(
        &mut app,
        Message::SetMode {
            tile: 2,
            mode: Mode::Stack,
        },
    );
    mode(&mut app, Message::SetCopies { tile: 2, copies: 2 });
    app.process(512);
    let source = at(&app, &[2, 1]).unwrap();
    let copy = at(&app, &[2, COPY_STEP + 1, 1]).unwrap();
    let index = param!(test_modules::VOICES, "voices").index();
    let revision = app.session.controller.revision();
    let swaps = app.session.controller.stats().schedule_swaps.load(Ordering::Relaxed);
    app.set_param(source.0, index, 16.0);
    app.process(512);
    for module in [source, copy] {
        assert_eq!(app.session.controller.graph().node(module).unwrap().params[index], 1.0);
    }
    assert_eq!(app.session.controller.revision(), revision);
    assert_eq!(
        app.session.controller.stats().schedule_swaps.load(Ordering::Relaxed),
        swaps
    );
    assert!(app.alerts.status().contains("32"), "{}", app.alerts.status());
    app.set_param(source.0, index, 4.0);
    app.process(512);
    for module in [source, copy] {
        assert_eq!(app.session.controller.graph().node(module).unwrap().params[index], 4.0);
    }
    assert_eq!(app.session.controller.revision(), revision + 1);
    assert_eq!(
        app.session.controller.stats().schedule_swaps.load(Ordering::Relaxed),
        swaps + 1
    );
}

/// A non-MIDI descriptor with differently named count and multiple dependent choices.
static COUNT_FILTERS: kudelma_core::ModuleDescriptor = kudelma_core::ModuleDescriptor {
    id: "test.count-filters",
    version: 1,
    name: "Count Filters",
    category: "Test",
    family: kudelma_core::Family::Interface,
    description: "Tests generic paired count edits.",
    inputs: &[],
    outputs: &[],
    params: &[
        kudelma_core::ParamSpec {
            name: "layers",
            label: "Layers",
            description: "Number of layers.",
            min: 1.0,
            max: 4.0,
            default: 1.0,
            unit: "",
            options: kudelma_core::ParamOptions::DEFAULT,
        }
        .integer(),
        kudelma_core::ParamSpec {
            name: "priority",
            label: "Priority",
            description: "A count-dependent priority.",
            min: 5.0,
            max: 8.0,
            default: 7.0,
            unit: "",
            options: kudelma_core::ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["P0", "P1", "M0", "M1"])
        .choices_by_count("layers", 2),
        kudelma_core::ParamSpec {
            name: "articulation",
            label: "Articulation",
            description: "A second count-dependent choice.",
            min: 10.0,
            max: 12.0,
            default: 11.0,
            unit: "",
            options: kudelma_core::ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["P0", "M0", "M1"])
        .choices_by_count("layers", 1),
    ],
    role: kudelma_core::ModuleRole::Dsp(|_| Box::new(CountFilterModule)),
    panel: kudelma_core::Panel::EMPTY,
    displays: &[],
    data: &[],
    roles: &[],
};

/// A parameter-only fixture; paired edits are read back from the controller graph.
struct CountFilterModule;
impl kudelma_core::Module for CountFilterModule {
    fn process(&mut self, _: &kudelma_core::ProcessContext<'_>, _: &mut kudelma_core::PortIo<'_>) {}
}

/// Every count-dependent choice follows its descriptor, without module or parameter names.
#[test]
fn count_crossings_update_all_descriptor_dependent_choices() {
    let mut registry = kudelma_core::Registry::new();
    registry.register(&COUNT_FILTERS).unwrap();
    let mut parts = kudelma_core::create_engine(std::sync::Arc::new(registry), EngineConfig::default());
    let module = parts.controller.add_module(&COUNT_FILTERS).unwrap();
    parts.controller.commit().unwrap();
    parts.engine.apply_pending();
    let mut app = app_with("Patch(version: 1, modules: [])");
    app.session.controller = parts.controller;
    const COUNT: usize = param_index!(COUNT_FILTERS, "layers");
    const PRIORITY: usize = param_index!(COUNT_FILTERS, "priority");
    const ARTICULATION: usize = param_index!(COUNT_FILTERS, "articulation");
    let values = |app: &App| app.session.controller.graph().node(module).unwrap().params.clone();
    app.fan_out_param(module.0, COUNT, 4.0).unwrap();
    assert_eq!(values(&app), [4.0, 5.0, 10.0]);
    app.fan_out_param(module.0, PRIORITY, 6.0).unwrap();
    app.fan_out_param(module.0, ARTICULATION, 10.0).unwrap();
    app.fan_out_param(module.0, COUNT, 3.0).unwrap();
    assert_eq!(
        values(&app),
        [3.0, 6.0, 10.0],
        "edits within one count group preserve choices"
    );
    app.fan_out_param(module.0, COUNT, 1.0).unwrap();
    assert_eq!(values(&app), [1.0, 7.0, 11.0]);
}

/// A refused member edit keeps the document, selection, layout, and undo history together.
#[test]
fn refusing_a_member_edit_leaves_the_whole_document_in_place() {
    let mut app = app_with(STACKED_SELECT);
    let select = at(&app, &[2, 1]).unwrap();
    let member = app.session.hierarchy.members_of(select)[0];
    app.show_level(&ModulePath(vec![2, 1]));
    app.session.selection = [member.0].into();
    app.process(1024);
    for _ in 1..app.session.controller.config().command_capacity {
        app.session.controller.set_tempo(120.0).unwrap();
    }
    let patch = app.current_patch();
    let positions = app.session.positions.clone();
    let cameras = app.session.cameras.clone();
    let selection = app.session.selection.clone();
    let undo = app.ui_snapshot().undo;
    mode(&mut app, Message::RemoveMember(member.0));
    assert!(app.alerts.status().contains("Cannot delete"), "{}", app.alerts.status());
    assert_eq!(app.current_patch(), patch);
    assert_eq!(app.session.positions, positions);
    assert_eq!(app.session.cameras, cameras);
    assert_eq!(app.session.selection, selection);
    assert_eq!(app.ui_snapshot().undo, undo);
}

/// A new member copies the last one's data, so it is refused when the patch has
/// no room for that (module-data.md, In the patch file).
#[test]
fn a_member_past_the_data_limit_is_refused() {
    let data = crate::tests::unknown_data();
    let text = VOICE.replace(
        "\"core.math.multiply@1\",",
        &format!("\"core.math.multiply@1\", {data},"),
    );
    let mut app = app_with(&text);
    let tile = 2;
    mode(
        &mut app,
        Message::SetMode {
            tile,
            mode: Mode::Select,
        },
    );
    let before = app.current_patch();
    let undo = app.ui_snapshot().undo;
    mode(&mut app, Message::AddMember(tile));
    let why = "the patch would hold more than 4 MB of data that this version does not know";
    assert_eq!(app.alerts.status(), format!("Cannot add member: {why}"));
    assert_eq!(app.current_patch(), before);
    assert_eq!(app.ui_snapshot().undo, undo);
}
