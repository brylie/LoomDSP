use super::*;
use kudelma_patch::{FlatIds, SubPatch};

/// The example patch's path for a built-in.
fn example(builtin: &Builtin) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../patch-library/patches")
        .join(format!("{}.ron", builtin.stem))
}

/// Every built-in reads, flattens, carries its credit and a description,
/// and holds no linked definition, so it never follows a link into the
/// player's library folder (sub-patches.md, Built-in abstractions).
#[test]
fn every_builtin_reads_flattens_and_has_no_links() {
    let registry = kudelma_modules::registry();
    for builtin in &ALL {
        let patch = builtin.patch();
        assert_eq!(patch.metadata.name, builtin.name, "{}", builtin.stem);
        assert_eq!(patch.metadata.license.as_deref(), Some("CC0-1.0"));
        assert_eq!(patch.metadata.authors, ["Kudelma contributors"]);
        assert!(!builtin.description().is_empty());
        assert!(!patch.has_links(), "{} has a linked definition", builtin.stem);
        assert!(patch.roles.is_empty(), "a built-in declares no role yet");
        patch
            .flatten(&registry, &mut FlatIds::new())
            .unwrap_or_else(|e| panic!("{} flattens: {e}", builtin.stem));
    }
}

/// Each example patch carries its built-in's definition, so the two cannot
/// drift apart.
#[test]
fn each_example_patch_holds_its_builtins_definition() {
    let registry = kudelma_modules::registry();
    for builtin in &ALL {
        let text = std::fs::read_to_string(example(builtin)).expect("the example patch");
        let example = kudelma_patch::Patch::from_ron(&text).expect("it reads");
        let (definition, _) = SubPatch::from_patch(&builtin.patch(), &registry, None);
        let key = builtin.name.to_lowercase();
        assert_eq!(example.subpatches.get(&key), Some(&definition), "{}", builtin.stem);
    }
}

/// The Synth voice shows its planned surface, in order, with the Filter
/// slot's cutoff and resonance first.
#[test]
fn the_synth_voice_exposes_its_surface_in_order() {
    let patch = ALL[0].patch();
    let names: Vec<&str> = patch.exposed.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "cutoff",
            "res",
            "env mod",
            "attack",
            "decay",
            "sustain",
            "release",
            "fine tune",
            "level"
        ]
    );
    let patch = ALL[1].patch();
    let names: Vec<&str> = patch.exposed.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["effect 1 mix", "effect 2 mix", "effect 3 mix"]);
}

/// The Synth voice's `env mod`, a linear share with a narrower range, reads
/// as a percent of it, on its tile and to a screen reader (panels.md, Values
/// on the front panel). Its `level` is the Amplifier's gain, which reads in
/// decibels whatever its range (#646).
#[test]
fn the_synth_voices_surface_reads_percent_and_decibels() {
    let mut ui = crate::ui_test::Ui::open("synth-voice.ron");
    let _ = ui.redraw();
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == 2).expect("the voice");
    let text = |label: &str| {
        let widget = tile.widgets.iter().find(|widget| widget.label == label);
        widget.expect("on the tile").text.clone()
    };
    assert!(text("env mod").ends_with('%'), "{}", text("env mod"));
    assert!(text("level").ends_with(" dB"), "{}", text("level"));
    assert!(!text("fine tune").ends_with('%'), "{}", text("fine tune"));
    let tree = ui.a11y_tree();
    let voice = tree.node_by_id(&crate::a11y::tree::tile_id(2));
    assert_eq!(voice.node("env mod").description(), Some(text("env mod").as_str()));
}

/// The browser lists the built-ins first, marked `Built in`, with their own
/// description and no menu; Enter on the first inserts the Synth voice as
/// a copy, selected, whose tile menu offers `Swap Filter to Ladder` and
/// offers Dissolve sub-patch for the built-in with slots (sub-patches.md,
/// Built-in abstractions).
#[test]
fn the_browser_inserts_a_builtin_as_a_copy() {
    use crate::{Message, browser};
    let mut ui = crate::ui_test::Ui::open(r#"Patch(version: 1, metadata: Metadata(name: "Empty"))"#);
    ui.send(Message::OpenBrowser);
    ui.redraw();
    let model = ui
        .app()
        .overlays
        .browser()
        .expect("the browser is open")
        .model()
        .clone();
    let first: Vec<(&str, Option<&str>, bool)> = model
        .rows
        .iter()
        .take(2)
        .map(|r| (r.name.as_str(), r.group, r.library))
        .collect();
    // Under the `Built in` heading (module-browser.md, Headings).
    assert_eq!(
        first,
        [
            ("Synth voice", Some("Built in"), false),
            ("Effect chain", Some("Built in"), false)
        ]
    );
    assert_eq!(model.rows[0].mark, "", "the heading says it is built in");
    assert_eq!(model.rows[0].id, browser::list_id().with("builtin").with("synth-voice"));
    assert_eq!(model.rows[0].description, ALL[0].description());
    let about = model.about.expect("the first row is highlighted");
    assert_eq!(about.detail, "Built in, inserted as a copy");
    ui.send(Message::Browser(browser::Message::Submit));
    ui.redraw();
    assert_eq!(ui.app().alerts.status(), "Inserted Synth voice");
    let tile = *ui
        .app()
        .session
        .selection
        .iter()
        .next()
        .expect("the new tile is selected");
    let hierarchy = &ui.app().session.hierarchy;
    assert_eq!(
        hierarchy.library_of(kudelma_core::ModuleId(tile)),
        None,
        "a copy, not linked"
    );
    let items: Vec<String> = ui.app().tile_menu_items(tile).into_iter().map(|(l, _)| l).collect();
    assert!(items.contains(&"Swap Filter to Ladder".to_string()), "{items:?}");
    assert!(items.contains(&"Dissolve sub-patch".to_string()), "{items:?}");
    assert!(!items.iter().any(|l| l.contains("Remove part")), "{items:?}");
    // A search by the mark finds every built-in.
    ui.send(Message::OpenBrowser);
    ui.redraw();
    ui.send(Message::Browser(browser::Message::Query("built in".into())));
    let names: Vec<String> = ui
        .app()
        .overlays
        .browser()
        .unwrap()
        .model()
        .rows
        .iter()
        .map(|r| r.name.clone())
        .collect();
    assert_eq!(
        names,
        [
            "Synth voice",
            "Effect chain",
            "Chord sequencer",
            "Euclidean rings",
            "Vibrato",
            "Scale melody",
            "Changing melody",
            "Fade",
            "String model",
            "Cross-modulated pair",
            "Endless glissando",
            "FM operator",
            "Drum voice",
            "Envelope filter",
            "Tremolo",
            "Harmonic tremolo",
            "Auto-pan"
        ]
    );
}

/// Each example loads with its built-in's panel as written, no tile overlaps
/// another, at the top of each example or inside its built-in, and no caption on the built-in's surface is cut with "…", so
/// a player who opens one meets a tidy patch (sub-patches.md, Built-in
/// abstractions).
#[test]
fn builtins_have_no_overlap_and_no_cut_caption() {
    let no_overlap = |tiles: &[crate::snapshot::Tile], level: &str| {
        for (i, a) in tiles.iter().enumerate() {
            for b in &tiles[i + 1..] {
                let (r, q) = (&a.bounds, &b.bounds);
                let apart =
                    r.x + r.width <= q.x || q.x + q.width <= r.x || r.y + r.height <= q.y || q.y + q.height <= r.y;
                assert!(apart, "{level}: {} overlaps {}", a.title, b.title);
            }
        }
    };
    for builtin in &ALL {
        let mut app = crate::App::new(crate::Args {
            patch: Some(example(builtin)),
            ..crate::tests::app_args()
        });
        // A panel the app had to put right on load marks the patch changed
        // (panels.md, Saved format): a built-in's panel loads as written.
        assert!(
            app.session.edits.history.is_saved(),
            "{}: its panel was put right on load",
            builtin.stem
        );
        let snapshot = app.ui_snapshot();
        no_overlap(&snapshot.tiles, builtin.stem);
        let instance = snapshot
            .tiles
            .iter()
            .find(|t| t.title == builtin.name)
            .expect("the built-in's tile");
        for widget in &instance.widgets {
            assert_eq!(widget.shown, None, "{}: {} is cut", builtin.stem, widget.label);
        }
        let _ = app.send(crate::Message::OpenLevel(kudelma_patch::ModulePath::top(instance.id)));
        let inside = app.ui_snapshot();
        assert!(inside.tiles.len() > 3, "{}: the inside shows", builtin.stem);
        no_overlap(&inside.tiles, &format!("inside {}", builtin.name));
    }
}
