//! The polysynth example in the app, and the Voice modules a screen reader
//! meets on it (polyphony.md, The shipped example).
//!
//! Hover text is not in the accessibility tree yet (ui-layer.md, section 7,
//! rule 19), so the width check reads the hover text from the scene.

use crate::a11y::tree::{list_id, tile_id};
use crate::inspector::ids::{Kind, row};
use crate::ui_test::{A11yNode, A11yTree, Ui};
use accesskit::{Action, Role};
use kudelma_core::{ModuleId, ModuleNames, ParamKey, param};
use kudelma_modules::{env, midi, voice};
use kudelma_patch::FRONT_PANEL;
use kudelma_ui_core::{Key, Modifiers};

/// Voice Spread's module ID in `polysynth.ron`.
const SPREAD: u32 = 2;

/// The Saw's module ID in `polysynth.ron`, inside the voice chain.
const SAW: u32 = 4;

/// Voice Merge's module ID in `polysynth.ron`.
const MERGE: u32 = 10;

/// The hover text of `module`'s first output.
fn output_hover(ui: &Ui, module: u32) -> String {
    let scene = &ui.app().session.scene;
    scene.module(module).expect("the tile is drawn").outputs[0]
        .hover
        .description
        .clone()
}

/// The value as text the tile shows for `param` on `module`.
fn shown_text(ui: &Ui, module: u32, key: ParamKey) -> String {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == module).expect("the tile");
    let node = ui.app().session.controller.graph().node(ModuleId(module)).unwrap();
    assert!(key.is_of(node.descriptor), "{key} is not on {}", node.descriptor.id);
    let label = key.spec().label;
    tile.widgets
        .iter()
        .find(|w| w.label == label)
        .expect("the control is on the tile")
        .text
        .clone()
}

/// The names of the choices a select list offers on `module`'s tile, read
/// with its list open. The list is closed again.
fn options(ui: &mut Ui, module: u32, label: &str) -> Vec<String> {
    let tree = ui.a11y_tree();
    let control = tile_control(&tree, module, label);
    assert_eq!(control.role(), Role::ComboBox);
    let id = control.ui_id().expect("the list has a UI ID").clone();
    ui.a11y_action(&id, Action::Expand);
    let tree = ui.a11y_tree();
    let names = tree
        .node_by_id(&list_id(&id))
        .children()
        .iter()
        .filter(|child| child.role() == Role::ListBoxOption)
        .filter_map(|child| child.name().map(str::to_string))
        .collect();
    ui.a11y_action(&id, Action::Collapse);
    assert!(!ui.a11y_tree().has_part_under(&list_id(&id)), "the list closed");
    names
}

/// The chosen option a select list says it shows.
fn chosen(control: A11yNode<'_>) -> String {
    assert_eq!(control.role(), Role::ComboBox);
    control.value().expect("a select says its choice").to_string()
}

/// The control for `param` on `module`'s tile.
fn tile_control<'a>(tree: &'a A11yTree, module: u32, label: &str) -> A11yNode<'a> {
    tree.node_by_id(&tile_id(module)).node(label)
}

/// `polysynth.ron` opens in the app. An output in its voice chain says
/// `8 voices` in its hover text, and Voice Merge's output, one voice, does
/// not.
#[test]
fn the_polysynth_shows_its_voice_count() {
    let ui = Ui::open("polysynth.ron");
    let saw = output_hover(&ui, SAW);
    assert!(saw.ends_with(" 8 voices."), "{saw}");
    let merged = output_hover(&ui, MERGE);
    assert!(!merged.contains("voices"), "{merged}");
}

/// A screen reader finds Voice Spread's `amount` on the tile as a slider
/// over the patch's selected range, -0.01 to 0.01, not the descriptor's -10
/// to 10. Its description is the tile's text, "0.0003", and an Increment
/// moves it. The inspector's slider says "0.0003" too. Voice Spread's `mode` is a
/// select list of Even, Series, and Random, and Voice Merge's `mode` one of
/// its five choices.
#[test]
fn a_screen_reader_finds_the_voice_controls_on_the_polysynth() {
    let mut ui = Ui::open("polysynth.ron");
    let tree = ui.a11y_tree();
    let amount = tile_control(&tree, SPREAD, "Amount");
    assert_eq!(amount.role(), Role::Slider);
    assert_eq!(amount.range(), Some((-0.01, 0.01)));
    assert_eq!(amount.number(), Some(0.0003));
    assert_eq!(amount.numeric_step(), Some(0.0002));
    assert_eq!(shown_text(&ui, SPREAD, param!(voice::SPREAD, "amount")), "+0.0003");
    let limit = "The front panel limits it to 0.0000 to 0.0030";
    assert_eq!(amount.description(), Some(format!("+0.0003. {limit}").as_str()));
    assert!(amount.offers(Action::Increment));
    assert_eq!(options(&mut ui, SPREAD, "Mode"), ["Even", "Series", "Random"]);
    assert_eq!(
        options(&mut ui, MERGE, "Mode"),
        ["Sum", "Average", "Last", "Lowest", "Highest"]
    );

    ui.a11y_action(&tile_id(SPREAD), Action::Click);
    let tree = ui.a11y_tree();
    let inspector = tree.node_by_id(&row(SPREAD, Kind::Param, "amount")).node("Amount");
    assert_eq!(inspector.role(), Role::Slider);
    assert_eq!(inspector.description(), Some("+0.0003"));
    assert_eq!(inspector.number(), Some(0.0003));
    assert_eq!(inspector.numeric_step(), Some(0.00002));
    assert_eq!(inspector.range(), Some((-0.01, 0.01)));

    ui.a11y_action(&tile_id(SPREAD).with("param").with("amount"), Action::Increment);
    let node = ui.app().session.controller.graph().node(ModuleId(SPREAD)).unwrap();
    let value = node.params[param!(voice::SPREAD, "amount").index()];
    assert!(value > 0.0003, "an Increment raises the amount: {value}");
    let shown = shown_text(&ui, SPREAD, param!(voice::SPREAD, "amount"));
    assert_ne!(shown, "0.0003", "the tile shows the new value");
    let tree = ui.a11y_tree();
    assert_eq!(
        tile_control(&tree, SPREAD, "Amount").description(),
        Some(format!("{shown}. {limit}").as_str())
    );
}

/// Voice Spread's Seed row in the inspector is named "Seed" while Mode is
/// Random, the one mode that reads it, as `polysynth.ron` saves it. Once a
/// screen reader picks Even on the tile, the row says it is not used: its
/// name becomes "Seed, Not used in Even" (ADR-0030, panels.md).
#[test]
fn spreads_seed_row_is_in_use_only_in_random() {
    let mut ui = Ui::open("polysynth.ron");
    ui.a11y_action(&tile_id(SPREAD), Action::Click);
    let seed = row(SPREAD, Kind::Param, "seed");
    assert_eq!(ui.a11y_tree().node_by_id(&seed).name(), Some("Seed"));

    let mode = tile_id(SPREAD).with("param").with("mode");
    ui.a11y_action(&mode, Action::Expand);
    let tree = ui.a11y_tree();
    let even = tree.node_by_id(&list_id(&mode)).node("Even");
    let even = even.ui_id().expect("the option has a UI ID").clone();
    ui.a11y_action(&even, Action::Click);
    let node = ui.app().session.controller.graph().node(ModuleId(SPREAD)).unwrap();
    assert_eq!(node.params[param!(voice::SPREAD, "mode").index()], 0.0);
    assert_eq!(ui.a11y_tree().node_by_id(&seed).name(), Some("Seed, Not used in Even"));
}

/// A Voice Split tile's `first` is a slider from 1 to 16 whose description
/// is "1", a whole number with no decimals.
#[test]
fn a_screen_reader_finds_voice_splits_first_voice() {
    let mut ui = Ui::open("polysynth.ron");
    let split = ui
        .app_mut()
        .session
        .controller
        .add_module(&voice::SPLIT)
        .expect("a built-in module");
    ui.app_mut().commit();
    ui.redraw();
    let tree = ui.a11y_tree();
    let first = tile_control(&tree, split.0, "First");
    assert_eq!(first.role(), Role::SpinButton);
    assert_eq!(first.range(), Some((1.0, 16.0)));
    assert_eq!(first.description(), Some("1"));
}

/// Adds a Voice assigner to `polysynth.ron` and returns its module ID.
fn add_assigner(ui: &mut Ui) -> u32 {
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&voice::ASSIGN)
        .expect("a built-in module");
    ui.app_mut().commit();
    ui.redraw();
    id.0
}

/// Sets the assigner's stored `voices` and `mode` directly, as a loaded patch
/// would, without the count edit's mode switch.
fn store(ui: &mut Ui, module: u32, voices: f32, mode: f32) {
    let controller = &mut ui.app_mut().session.controller;
    controller
        .set(ModuleId(module), param!(voice::ASSIGN, "voices"), voices)
        .unwrap();
    controller
        .set(ModuleId(module), param!(voice::ASSIGN, "mode"), mode)
        .unwrap();
    ui.app_mut().commit();
    ui.redraw();
}

/// The names of every node under `node`, at any depth.
fn names_under(node: A11yNode<'_>) -> Vec<String> {
    let mut names = Vec::new();
    for child in node.children() {
        names.extend(child.name().map(str::to_string));
        names.extend(names_under(child));
    }
    names
}

/// Whether `module`'s tile, in the tree and on the canvas, shows a Unison
/// control. Tab moves only over the shown widgets of the scene, so a
/// control hidden there is one Tab skips.
fn unison_on_tile(ui: &mut Ui, module: u32) -> bool {
    let tree = ui.a11y_tree();
    let in_tree = names_under(tree.node_by_id(&tile_id(module)))
        .iter()
        .any(|n| n == "Unison");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == module).expect("the tile");
    let in_scene = tile.widgets.iter().any(|w| w.label == "Unison" && !w.hidden);
    assert_eq!(in_tree, in_scene, "the tree and the canvas agree");
    in_tree
}

/// A screen reader finds Voice assigner's controls by name. At its default
/// of one voice, Mode is a select list of Legato and Retrigger, Voices a
/// slider from 1 to 16, and the Gate light is on the tile. Unison is hidden,
/// so the tile has no Unison control, while the inspector row is still read,
/// named "Unison, Not used in Legato" (panels.md, rule 5). After Voices is set
/// to 8, Mode offers Oldest and Quietest, and Unison is a slider from 1 to 4.
#[test]
fn a_screen_reader_finds_voice_assigners_controls() {
    let mut ui = Ui::open("polysynth.ron");
    let assign = add_assigner(&mut ui);
    let tree = ui.a11y_tree();
    assert_eq!(options(&mut ui, assign, "Mode"), ["Legato", "Retrigger"]);
    assert_eq!(chosen(tile_control(&tree, assign, "Mode")), "Legato");
    let voices = tile_control(&tree, assign, "Voices");
    assert_eq!(voices.role(), Role::SpinButton);
    assert_eq!(voices.range(), Some((1.0, 16.0)));
    assert_eq!(
        tree.node_by_id(&tile_id(assign).with("display").with("light").with("gate"))
            .name(),
        Some("Gate")
    );
    assert!(!unison_on_tile(&mut ui, assign));

    ui.a11y_action(&tile_id(assign), Action::Click);
    let unison = row(assign, Kind::Param, "unison");
    assert_eq!(
        ui.a11y_tree().node_by_id(&unison).name(),
        Some("Unison, Not used in Legato")
    );

    ui.a11y_set_value(&tile_id(assign).with("param").with("voices"), 8.0);
    let tree = ui.a11y_tree();
    assert_eq!(options(&mut ui, assign, "Mode"), ["Oldest", "Quietest"]);
    assert_eq!(chosen(tile_control(&tree, assign, "Mode")), "Oldest");
    let control = tile_control(&tree, assign, "Unison");
    assert_eq!(control.role(), Role::SpinButton);
    assert_eq!(control.range(), Some((1.0, 4.0)));
    assert_eq!(ui.a11y_tree().node_by_id(&unison).name(), Some("Unison"));
}

/// Unison hides by the mode the assigner plays, which the Mode control
/// shows, not by the stored value: at 8 voices a stored Legato plays Oldest,
/// so Unison shows; at 1 voice a stored Oldest plays Legato, so it hides,
/// and its inspector row names Legato.
#[test]
fn voice_assigners_unison_follows_the_mode_that_plays() {
    let mut ui = Ui::open("polysynth.ron");
    let assign = add_assigner(&mut ui);
    store(&mut ui, assign, 8.0, 2.0);
    assert!(unison_on_tile(&mut ui, assign));
    // A stored Legato plays Oldest, and Mode says so.
    let tree = ui.a11y_tree();
    assert_eq!(chosen(tile_control(&tree, assign, "Mode")), "Oldest");
    store(&mut ui, assign, 8.0, 0.0);
    assert!(unison_on_tile(&mut ui, assign));
    store(&mut ui, assign, 1.0, 0.0);
    assert!(!unison_on_tile(&mut ui, assign));
    ui.a11y_action(&tile_id(assign), Action::Click);
    assert_eq!(
        ui.a11y_tree().node_by_id(&row(assign, Kind::Param, "unison")).name(),
        Some("Unison, Not used in Legato")
    );
}

/// The Saw of the first layer in `polysynth-large.ron`, inside the voice chain.
const LARGE_SAW: u32 = 6;

/// Voice Merge's module ID in `polysynth-large.ron`.
const LARGE_MERGE: u32 = 69;

/// `polysynth-large.ron` opens in the app with all 97 modules. An
/// output in its voice chain says `8 voices` in its hover text, and Voice
/// Merge's output, one voice, does not (polyphony.md, The large reference
/// patch).
#[test]
fn the_large_reference_patch_opens_and_shows_its_voice_count() {
    let ui = Ui::open("polysynth-large.ron");
    let graph = ui.app().session.controller.graph();
    assert_eq!(graph.nodes().count(), 97);
    let saw = output_hover(&ui, LARGE_SAW);
    assert!(saw.ends_with(" 8 voices."), "{saw}");
    let merged = output_hover(&ui, LARGE_MERGE);
    assert!(!merged.contains("voices"), "{merged}");
}

/// MIDI Note's Mode says the choice it plays, through the same
/// tile code as Voice assigner: Oldest at the polysynth's 8 voices, and
/// Legato on a new MIDI Note at its default of one voice.
#[test]
fn midi_notes_mode_says_the_choice_it_plays() {
    let mut ui = Ui::open("polysynth.ron");
    let tree = ui.a11y_tree();
    assert_eq!(chosen(tile_control(&tree, 1, "Mode")), "Oldest");
    let note = ui
        .app_mut()
        .session
        .controller
        .add_module(&midi::NOTE_IN)
        .expect("a built-in module");
    ui.app_mut().commit();
    ui.redraw();
    let tree = ui.a11y_tree();
    assert_eq!(chosen(tile_control(&tree, note.0, "Mode")), "Legato");
}

/// The front panel's knobs, in order: the name, the module and parameter it
/// turns, and what it reads as the patch opens.
const KNOBS: [(&str, u32, &str, &str); 6] = [
    ("Detune", SPREAD, "amount", "10%"),
    ("Cutoff", 7, "cutoff", "1.2 kHz"),
    ("Resonance", 7, "resonance", "0.11"),
    ("LFO rate", 5, "rate", "0.25 Hz"),
    ("LFO depth", 6, "factor", "50%"),
    ("Release", 8, "release", "1.2 s"),
];

/// The value of `param` of module `id`.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads a parameter by name on whichever module a test gives it (ADR-0080)"
)]
fn value(ui: &Ui, id: u32, param: &str) -> f32 {
    let node = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(id))
        .expect("the module");
    node.params[node.parameter_index(param).expect("the parameter")]
}

/// `polysynth.ron` in a window, with the Panel pane open.
fn panel() -> Ui {
    let mut ui = Ui::open("polysynth.ron");
    let _ = ui.redraw();
    ui.send(crate::Message::TogglePane);
    let _ = ui.redraw();
    ui
}

/// The polysynth opens with nothing to put right, and its front panel shows
/// the 6 knobs in one row, each with its value, in the order Tab visits them
/// (#795).
#[test]
fn the_polysynth_has_a_front_panel_of_six_knobs() {
    let mut ui = panel();
    assert!(ui.app().alerts.kept().is_empty(), "no repair");
    assert_eq!(ui.app().ui_snapshot().status, "Panel, 6 items");
    // The header names the patch as the toolbar does.
    assert_eq!(ui.app().pane_title(), format!("Panel: {}", ui.app().patch_name()));
    assert_eq!(ui.app().patch_name(), "polysynth.ron");
    let shown = ui.app().ui_snapshot().pane.expect("the pane");
    let knobs: Vec<_> = shown
        .tile
        .widgets
        .iter()
        .map(|w| (w.label.as_str(), w.text.as_str()))
        .collect();
    assert_eq!(knobs, KNOBS.map(|(name, _, _, text)| (name, text)));
    let rows: Vec<f32> = KNOBS.iter().map(|(name, ..)| ui.pane_control(name).y).collect();
    assert!(rows.iter().all(|y| *y == rows[0]), "one row: {rows:?}");
    let mut visited = Vec::new();
    crate::pane::tests::into_panel(&mut ui);
    for _ in KNOBS {
        let _ = ui.redraw();
        visited.push(ui.a11y_tree().focused().name().unwrap_or_default().to_string());
        let _ = ui.tap(Key::Tab, Modifiers::NONE);
    }
    assert_eq!(visited, KNOBS.map(|(name, ..)| name));
}

/// Expose on a designed front panel puts a knob of its own on it, clear of
/// the others, as one undo step, and the file keeps it.
#[test]
fn expose_puts_a_seventh_knob_on_the_designed_panel() {
    let folder = kudelma_test::TempDir::new("seventh-knob");
    let path = folder.0.join("seven.ron");
    let mut ui = panel();
    let design = |ui: &Ui| {
        let hierarchy = &ui.app().session.hierarchy;
        hierarchy.panel_of(FRONT_PANEL).cloned().expect("a designed panel")
    };
    let before = design(&ui);
    let attack = param!(env::ENVELOPE, "attack").index();
    ui.app_mut().expose(8, attack);
    let _ = ui.redraw();
    assert_eq!(ui.app().ui_snapshot().status, "Attack added to the panel");
    let after = design(&ui);
    let (attack, six): (Vec<_>, Vec<_>) = after.widgets.iter().cloned().partition(|w| w.bind == "Attack");
    assert_eq!(attack.len(), 1);
    assert_eq!(six, before.widgets, "the six stay where they are");
    let tile = ui.app().session.pane.scene.modules()[0].clone();
    let shown = tile.panel.widgets.iter().position(|widget| widget.label == "Attack");
    let shown = shown.expect("Attack is on the panel");
    let place = tile.widget_bounds(shown).expect("a place");
    for index in (0..7).filter(|index| *index != shown) {
        let other = tile.widget_bounds(index).expect("a place");
        assert!(place.intersection(other).is_none(), "{place:?} {other:?}");
    }
    assert_eq!(value(&ui, 8, "attack"), 0.25);
    ui.send(crate::Message::Undo);
    assert_eq!(design(&ui), before);
    ui.send(crate::Message::Redo);
    assert_eq!(design(&ui), after);
    assert!(ui.app_mut().write_to(path.clone()));
    assert!(ui.app_mut().replace(crate::Source::File(&path)));
    assert!(ui.app().alerts.kept().is_empty(), "nothing to put right");
    assert_eq!(design(&ui), after);
}

/// Each knob on the front panel turns its module's parameter, by a drag and
/// by a screen reader's step.
#[test]
fn each_front_panel_knob_turns_its_parameter() {
    let mut ui = panel();
    for (name, module, param, _) in KNOBS {
        let before = value(&ui, module, param);
        let at = ui.pane_control(name);
        ui.drag(at, kudelma_ui_core::Point::new(at.x, at.y - 10.0), 4);
        let turned = value(&ui, module, param);
        assert!(turned > before, "{name}: a drag up raises it");
        let snapshot = ui.app().ui_snapshot();
        let widget = KNOBS.iter().position(|knob| knob.0 == name).expect("listed");
        let id = ui
            .app()
            .a11y_widget_ids(&snapshot)
            .get(FRONT_PANEL.0, widget)
            .expect("a UI ID")
            .clone();
        ui.a11y_action(&id, Action::Decrement);
        assert!(value(&ui, module, param) < turned, "{name}: a step down lowers it");
    }
}

/// The pane is as wide as its panel, the room round it, and its scrollbar's
/// gutter, up to half the window, and leaves the canvas 400 pixels: each rule in turn, and exactly.
#[test]
fn the_pane_is_as_wide_as_its_panel_with_room_for_the_canvas() {
    let mut ui = panel();
    let style = crate::canvas::canvas_style();
    let room = kudelma_canvas::panel_room(&ui.app().session.pane.scene, style, false, 1.0);
    let panel = room.expect("a panel").width;
    let width = |ui: &mut Ui, zoom: f32, window: f32| {
        ui.resize(window, 760.0);
        let _ = ui.redraw();
        ui.zoom_canvas(zoom);
        let drawn = ui.pane().expect("the pane").camera.zoom;
        assert!((drawn - zoom).abs() < 1e-3, "{drawn}");
        (ui.pane().expect("the pane").bounds.width, ui.canvas().bounds.width)
    };
    let (pane, canvas) = width(&mut ui, 1.0, 1600.0);
    let gutter = crate::style::scroll_gutter();
    assert!((pane - gutter - panel).abs() <= 1.0, "as wide as its panel: {pane}");
    assert!(canvas > crate::style::CANVAS_MIN);
    let (pane, _) = width(&mut ui, 2.0, 1600.0);
    assert_eq!(pane, 800.0, "half the window");
    let (pane, canvas) = width(&mut ui, 2.0, 1300.0);
    assert_eq!(canvas, crate::style::CANVAS_MIN, "the canvas keeps its room");
    assert!(pane < 650.0, "so the pane has less than half: {pane}");
    let (pane, canvas) = width(&mut ui, 2.0, crate::style::WINDOW_MIN.width);
    assert_eq!(canvas, crate::style::CANVAS_MIN, "also in the least window");
    assert!(pane >= crate::style::PANE_MIN);
}

/// At 200% zoom no two labels or frame titles on the panel overlap, as they
/// are drawn.
#[test]
fn the_front_panels_labels_do_not_overlap_at_200_percent() {
    let mut ui = panel();
    ui.resize(2200.0, 900.0);
    let _ = ui.redraw();
    ui.zoom_canvas(2.0);
    assert!((ui.pane().expect("the pane").camera.zoom - 2.0).abs() < 1e-3);
    let texts = ui.pane_text();
    assert_eq!(texts.len(), KNOBS.len() + 2, "{texts:?}");
    for (i, (a, at)) in texts.iter().enumerate() {
        for (b, other) in &texts[i + 1..] {
            assert!(at.intersection(*other).is_none(), "{a} {at:?} and {b} {other:?}");
        }
    }
}

/// The labels on the front panel are drawn whole, frame titles too, and a
/// screen reader meets the frames as groups around their knobs.
#[test]
fn the_front_panels_labels_read_well() {
    let mut ui = panel();
    let texts = ui.pane_text();
    for label in KNOBS.map(|(name, ..)| name).into_iter().chain(["Filter", "Sweep"]) {
        assert!(
            texts.iter().any(|(text, _)| text == label),
            "`{label}` is whole: {texts:?}"
        );
    }
    let tree = ui.a11y_tree();
    let panel = tree.node_by_id(&crate::pane::controls_id());
    for (frame, knobs) in [
        ("Filter", ["Cutoff", "Resonance"]),
        ("Sweep", ["LFO rate", "LFO depth"]),
    ] {
        let group = panel.node(frame);
        assert_eq!(group.role(), Role::Group);
        let inside: Vec<_> = group
            .children()
            .iter()
            .filter_map(|node| node.name().map(str::to_string))
            .collect();
        assert_eq!(inside, knobs, "{frame}");
    }
    let detune = panel.node("Detune");
    assert_eq!((detune.role(), detune.description()), (Role::Slider, Some("10%")));
}

/// The front panel's text in the file is what the app saves: opening and
/// saving changes nothing in it.
#[test]
fn the_front_panel_is_saved_as_it_was_read() {
    let ui = Ui::open("polysynth.ron");
    let file = std::fs::read_to_string(crate::ui_test::example_path("polysynth.ron")).expect("the example");
    let read = kudelma_patch::Patch::from_ron(&file).expect("the example reads");
    let saved = ui.app().current_patch();
    assert_eq!(saved.exposed, read.exposed);
    assert_eq!(saved.panel, read.panel);
}
