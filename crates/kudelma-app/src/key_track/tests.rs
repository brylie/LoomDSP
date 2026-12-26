use super::NO_NOTE;
use crate::ui_test::Ui;
use crate::{App, Loaded, Source};
use kudelma_core::{EngineConfig, InputRef, ModuleDescriptor, ModuleId, OutputRef};
use kudelma_modules::filter::key_track::tracks;
use kudelma_modules::{filter, io, level, lfo, midi, mix, osc, pitch, structure, voice};
use kudelma_patch::{Patch, SUBPATCH_KIND};

/// The filter in every patch here.
const FILTER: u32 = 9;

/// A module of a test patch: its id, its descriptor, and its parameters.
type Tile<'a> = (u32, &'static ModuleDescriptor, &'a str);

/// A cable of a test patch, from an output to an input.
type Cable<'a> = ((u32, &'a str), (u32, &'a str));

/// The modules and cables of one level, as a file writes them.
fn patch_level(tiles: &[Tile<'_>], cables: &[Cable<'_>]) -> String {
    let tiles: String = tiles
        .iter()
        .map(|(id, module, rest)| {
            let kind = module.kind();
            let x = f64::from(*id) * 320.0;
            format!("PatchModule(id: {id}, kind: \"{kind}\", position: Some(({x:.1}, 0.0)){rest}),\n")
        })
        .collect();
    let cables: String = cables
        .iter()
        .map(|(from, to)| {
            format!(
                "PatchCable(from: ({}, {:?}), to: ({}, {:?})),\n",
                from.0, from.1, to.0, to.1
            )
        })
        .collect();
    format!("modules: [{tiles}], cables: [{cables}],")
}

/// The app with a patch open, with `voice` as the inside of its sub-patch.
fn open(voice: Option<String>, top: &str) -> Ui {
    let voice = voice.map_or(String::new(), |inside| {
        format!("subpatches: {{ \"voice\": SubPatch(metadata: Metadata(name: \"Voice\"), {inside}) }},")
    });
    let text = format!("Patch(version: 1, metadata: Metadata(name: \"Key track\"), {voice} {top})");
    let patch = Patch::from_ron(&text).unwrap();
    let source = Source::Recovered(Box::new(patch));
    let loaded = Loaded::read(EngineConfig::default(), false, source, &kudelma_patch::NoLibrary).unwrap();
    Ui::with_app(App::assemble(
        Err("test".to_string()),
        48_000.0,
        loaded,
        1,
        &crate::tests::app_args(),
        crate::settings::Rig::empty(),
        false,
    ))
}

const NOTE: Tile<'_> = (1, &midi::NOTE_IN, "");
const SAW: Tile<'_> = (2, &osc::OSCILLATOR, SAW_SHAPE);
/// The Oscillator's shape in the tests' patches.
const SAW_SHAPE: &str = ", params: {\"shape\": \"Saw\"}";
const SVF: Tile<'_> = (FILTER, &filter::SVF, "");

/// A note into a saw into the filter.
fn plain() -> Ui {
    let cables = [((1, "pitch"), (2, "pitch")), ((2, "out"), (FILTER, "in"))];
    open(None, &patch_level(&[NOTE, SAW, SVF], &cables))
}

/// True while the switch of `filter` is on.
fn on(ui: &Ui, filter: ModuleId) -> bool {
    let node = ui.app().session.controller.graph().node(filter).unwrap();
    node.params[tracks(node.descriptor).unwrap().switch] >= 0.5
}

/// What feeds the input `name` of `filter`: the module and the output's
/// name.
fn feeds(ui: &Ui, filter: ModuleId, name: &str) -> Option<(u32, &'static str)> {
    let graph = ui.app().session.controller.graph();
    let port = graph
        .node(filter)?
        .descriptor
        .inputs
        .iter()
        .position(|p| p.name == name)?;
    let OutputRef { module, port } = graph.source_of(InputRef { module: filter, port })?;
    Some((module.0, graph.node(module)?.descriptor.outputs[port].name))
}

/// Presses the filter's switch with the mouse.
fn press(ui: &mut Ui) {
    ui.centre_on(FILTER);
    let at = ui.control(FILTER, "key_track");
    ui.move_to(at);
    ui.press();
    ui.release();
}

/// What the status bar says.
fn status(ui: &Ui) -> String {
    ui.app().alerts.status().to_string()
}

/// The switch stays off, with no cable, and says why.
fn finds_none(mut ui: Ui, why: &str) {
    let cables = ui.app().session.controller.graph().cables().count();
    press(&mut ui);
    let filter = ModuleId(FILTER);
    assert!(!on(&ui, filter), "{why}: the switch stays off");
    assert_eq!(ui.app().session.controller.graph().cables().count(), cables, "{why}");
    assert_eq!(status(&ui), NO_NOTE, "{why}");
}

/// A press finds the saw's note, patches it, turns on, and says so, all in
/// one undo step.
#[test]
fn a_press_patches_the_note_in_one_step() {
    let (mut ui, filter) = (plain(), ModuleId(FILTER));
    press(&mut ui);
    assert!(on(&ui, filter));
    assert_eq!(feeds(&ui, filter, "pitch"), Some((1, "pitch")));
    assert_eq!(status(&ui), "Key track follows MIDI Note: Pitch.");
    ui.app_mut().undo();
    assert!(!on(&ui, filter), "one step back: off");
    assert_eq!(feeds(&ui, filter, "pitch"), None, "and no cable");
    assert_eq!(feeds(&ui, filter, "in"), Some((2, "out")), "the sound is still there");
    ui.app_mut().redo();
    assert!(on(&ui, filter));
    assert_eq!(feeds(&ui, filter, "pitch"), Some((1, "pitch")));
}

/// Off keeps the cable, and on again uses it with no search.
#[test]
fn off_keeps_the_cable() {
    let (mut ui, filter) = (plain(), ModuleId(FILTER));
    press(&mut ui);
    press(&mut ui);
    assert!(!on(&ui, filter));
    assert_eq!(feeds(&ui, filter, "pitch"), Some((1, "pitch")));
    press(&mut ui);
    assert!(on(&ui, filter));
}

/// The note is the one the sound plays, after a Pitch Math between, and
/// through an amplifier on the way.
#[test]
fn a_pitch_math_between_is_the_note() {
    let tiles = [NOTE, SAW, (3, &pitch::MATH, ""), (4, &level::AMP, ""), SVF];
    let cables = [
        ((1, "pitch"), (3, "pitch")),
        ((3, "pitch"), (2, "pitch")),
        ((2, "out"), (4, "in")),
        ((4, "out"), (FILTER, "in")),
    ];
    let mut ui = open(None, &patch_level(&tiles, &cables));
    press(&mut ui);
    assert_eq!(feeds(&ui, ModuleId(FILTER), "pitch"), Some((3, "pitch")));
}

/// Two sounds with one note have that note. Two that differ have none.
#[test]
fn two_note_sources_are_no_note() {
    let patch = |second: Cable<'_>| {
        let tiles = [
            NOTE,
            SAW,
            (3, &osc::OSCILLATOR, SAW_SHAPE),
            (4, &mix::CROSSFADE, ""),
            (5, &midi::NOTE_IN, ""),
            SVF,
        ];
        let cables = [
            ((1, "pitch"), (2, "pitch")),
            second,
            ((2, "out"), (4, "a")),
            ((3, "out"), (4, "b")),
            ((4, "out"), (FILTER, "in")),
        ];
        open(None, &patch_level(&tiles, &cables))
    };
    let mut one = patch(((1, "pitch"), (3, "pitch")));
    press(&mut one);
    assert_eq!(feeds(&one, ModuleId(FILTER), "pitch"), Some((1, "pitch")));
    finds_none(patch(((5, "pitch"), (3, "pitch"))), "two notes");
}

/// An audio input has no note, nor has a filter with nothing in.
#[test]
fn an_audio_input_has_no_note() {
    let input = (2, &io::AUDIO_IN, "");
    finds_none(
        open(None, &patch_level(&[NOTE, input, SVF], &[((2, "out"), (FILTER, "in"))])),
        "an audio input",
    );
    finds_none(open(None, &patch_level(&[NOTE, SVF], &[])), "nothing in");
}

/// A loop of sound ends the search.
#[test]
fn a_loop_ends() {
    let cables = [((FILTER, "low_pass"), (4, "in")), ((4, "out"), (FILTER, "in"))];
    let amp = (4, &level::AMP, "");
    finds_none(open(None, &patch_level(&[amp, SVF], &cables)), "a loop");
}

/// A pitch in Cutoff moves to Pitch, so nothing tracks twice, and one undo
/// moves it back. A signal that is no pitch stays in Cutoff.
#[test]
fn a_pitch_in_cutoff_moves() {
    let filter = ModuleId(FILTER);
    let sound = [((1, "pitch"), (2, "pitch")), ((2, "out"), (FILTER, "in"))];
    let with = |tile: Tile<'_>, cable: Cable<'_>| {
        open(
            None,
            &patch_level(&[NOTE, SAW, tile, SVF], &[sound[0], sound[1], cable]),
        )
    };
    let mut ui = with((5, &midi::NOTE_IN, ""), ((5, "pitch"), (FILTER, "cutoff")));
    press(&mut ui);
    assert!(on(&ui, filter));
    assert_eq!(feeds(&ui, filter, "pitch"), Some((5, "pitch")));
    assert_eq!(feeds(&ui, filter, "cutoff"), None);
    ui.app_mut().undo();
    assert!(!on(&ui, filter));
    assert_eq!(feeds(&ui, filter, "cutoff"), Some((5, "pitch")));
    assert_eq!(feeds(&ui, filter, "pitch"), None);

    let mut ui = with((5, &lfo::LFO, ""), ((5, "out"), (FILTER, "cutoff")));
    press(&mut ui);
    assert_eq!(feeds(&ui, filter, "pitch"), Some((1, "pitch")), "the note of the sound");
    assert_eq!(feeds(&ui, filter, "cutoff"), Some((5, "out")), "the LFO stays");
}

/// A cable the player patches into Pitch turns the switch on, in the same
/// undo step. One into Cutoff does not.
#[test]
fn patching_pitch_by_hand_turns_it_on() {
    let (mut ui, filter) = (plain(), ModuleId(FILTER));
    let connect = |ui: &mut Ui, to: usize| {
        let port = |module, index, output| kudelma_canvas::PortRef { module, index, output };
        ui.deliver(crate::Message::Canvas(kudelma_canvas::CanvasEvent::Connect {
            from: port(1, 0, true),
            to: port(FILTER, to, false),
        }));
    };
    let at = tracks(&filter::SVF).unwrap();
    connect(&mut ui, at.cutoff);
    assert!(!on(&ui, filter), "Cutoff is no note");
    connect(&mut ui, at.pitch);
    assert!(on(&ui, filter));
    ui.app_mut().undo();
    assert!(!on(&ui, filter));
    assert_eq!(feeds(&ui, filter, "pitch"), None);
}

/// A chord's cable carries every voice, so the filter runs one copy for each.
/// A sound that is one voice of it already has no note: the filter would
/// play it once for each voice.
#[test]
fn a_chord_keeps_its_voices() {
    let four = ", params: { \"voices\": 4.0 }";
    let note = (1, &midi::NOTE_IN, four);
    let cables = [((1, "pitch"), (2, "pitch")), ((2, "out"), (FILTER, "in"))];
    let mut ui = open(None, &patch_level(&[note, SAW, SVF], &cables));
    press(&mut ui);
    let filter = ModuleId(FILTER);
    assert_eq!(feeds(&ui, filter, "pitch"), Some((1, "pitch")));
    let report = ui.app().session.controller.last_report();
    assert_eq!(
        report
            .width(OutputRef {
                module: filter,
                port: 0
            })
            .voices,
        4
    );

    let split = (3, &voice::SPLIT, "");
    let cables = [
        ((1, "pitch"), (2, "pitch")),
        ((2, "out"), (3, "in")),
        ((3, "out1"), (FILTER, "in")),
    ];
    finds_none(
        open(None, &patch_level(&[note, SAW, split, SVF], &cables)),
        "one voice of four",
    );
}

/// The Voice sub-patch at the top level, with a note into its port `port`.
fn around(port: &str) -> String {
    let voice = format!(r#"PatchModule(id: 2, kind: "{SUBPATCH_KIND}", subpatch: Some("voice")),"#);
    patch_level(&[NOTE], &[((1, "pitch"), (2, port))]).replace("], cables", &format!("{voice}], cables"))
}

/// The filter inside the Voice sub-patch.
fn inner(ui: &Ui) -> ModuleId {
    let graph = ui.app().session.controller.graph();
    let found = graph.nodes().find(|(_, node)| tracks(node.descriptor).is_some());
    found.expect("the filter").0
}

/// Turns the inner filter on by its parameter, as its tile does.
fn turn_on(ui: &mut Ui) -> ModuleId {
    let filter = inner(ui);
    let switch = tracks(&filter::SVF).unwrap().switch;
    ui.app_mut().edit(|app| app.set_param(filter.0, switch, 1.0));
    filter
}

/// In a sub-patch the note comes in through the sub-patch's own Pitch, both
/// when the sound is made inside and when it comes in from outside. With no
/// Pitch of its own there is none.
#[test]
fn a_sub_patch_takes_the_note_through_its_pitch() {
    let pitch = (1, &structure::INPUT, ", label: Some(\"Pitch\")");
    let sound = (4, &structure::INPUT, ", label: Some(\"In\")");
    let out = (3, &structure::OUTPUT, ", label: Some(\"Out\")");
    let end = ((FILTER, "low_pass"), (3, "in"));
    let made_inside = patch_level(
        &[pitch, SAW, SVF, out],
        &[((1, "out"), (2, "pitch")), ((2, "out"), (FILTER, "in")), end],
    );
    let from_outside = patch_level(&[pitch, sound, SVF, out], &[((4, "out"), (FILTER, "in")), end]);
    for (what, inside) in [("made inside", made_inside), ("from outside", from_outside)] {
        let mut ui = open(Some(inside), &around("Pitch"));
        let filter = turn_on(&mut ui);
        assert!(on(&ui, filter), "{what}");
        assert_eq!(feeds(&ui, filter, "pitch"), Some((1, "pitch")), "{what}");
        assert_eq!(status(&ui), "Key track follows the Pitch input.", "{what}");
        ui.app_mut().undo();
        assert!(!on(&ui, filter), "{what}");
        assert_eq!(feeds(&ui, filter, "pitch"), None, "{what}");
    }
    let without = patch_level(&[sound, SVF, out], &[((4, "out"), (FILTER, "in")), end]);
    let mut ui = open(Some(without), &around("In"));
    let filter = turn_on(&mut ui);
    assert!(!on(&ui, filter));
    assert_eq!(status(&ui), NO_NOTE);
}

/// Two notes inside a sub-patch are no note there either.
#[test]
fn two_notes_in_a_sub_patch_are_no_note() {
    let tiles = [
        (1, &structure::INPUT, ", label: Some(\"Pitch\")"),
        SAW,
        (4, &osc::OSCILLATOR, SAW_SHAPE),
        (5, &midi::NOTE_IN, ""),
        (6, &mix::CROSSFADE, ""),
        SVF,
    ];
    let cables = [
        ((1, "out"), (2, "pitch")),
        ((5, "pitch"), (4, "pitch")),
        ((2, "out"), (6, "a")),
        ((4, "out"), (6, "b")),
        ((6, "out"), (FILTER, "in")),
    ];
    let mut ui = open(Some(patch_level(&tiles, &cables)), &around("Pitch"));
    let filter = turn_on(&mut ui);
    assert!(!on(&ui, filter));
    assert_eq!(status(&ui), NO_NOTE);
}

/// A screen reader hears what the switch follows, while it is on.
#[test]
fn the_switch_says_what_it_follows() {
    let mut ui = plain();
    let follows = |ui: &Ui| -> Vec<String> {
        let snapshot = ui.app().ui_snapshot();
        let tiles = snapshot.tiles.iter().flat_map(|tile| &tile.widgets);
        tiles.filter_map(|widget| widget.follows.clone()).collect()
    };
    assert!(follows(&ui).is_empty());
    press(&mut ui);
    assert_eq!(follows(&ui), ["follows MIDI Note: Pitch"]);
}
