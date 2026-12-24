//! What a screen reader and the keys meet on a step grid in the keys
//! layout: notes by name, the root in words, and pitch order
//! (panel-widgets.md, Step grid, Layouts, Keys).

use crate::ui_test::Ui;
use accesskit::{Action, Role, Toggled};
use kudelma_ui_core::{Key, UiId};

/// The UI ID of `test.keys`'s grid on module 1.
fn grid() -> UiId {
    crate::a11y::tree::tile_id(1).with("grid").with("scale")
}

/// The UI ID of the cell `note` on that grid.
fn cell(note: usize) -> UiId {
    grid().with("lane").with(0_u64).with(note as u64)
}

/// A window with a `test.keys` module whose root is F sharp, which is off
/// in its set, C major, at 100% zoom.
fn keys() -> Ui {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.keys@1", params: {"root": 6.0})])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// A window with `test.keys` in a patch of 19 equal steps, root 4, whose
/// set is steps 0, 2, 4, 5, 7, 9, and 11.
fn nineteen() -> Ui {
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "test.keys@1", params: {"root": 4.0}),
        PatchModule(id: 2, kind: "core.pitch.scale@1", params: {"tuning": "19 equal"}),
    ])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    ui.resize(1440.0, 900.0);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// The first note in view on the tile.
fn first(ui: &Ui) -> usize {
    ui.app().session.data_widgets.views().first(1, 0)
}

/// Presses and lets go of `key`.
fn tap(ui: &mut Ui, key: Key) {
    let _ = ui.key_down(key, false);
    let _ = ui.key_up(key);
}

/// Each key is a switch named for its note, the grid says which notes are
/// on, and the root says so, though it is off.
#[test]
fn each_key_is_a_switch_named_for_its_note() {
    let mut ui = keys();
    let tree = ui.a11y_tree();
    let said = format!("{:?}", tree.node_by_id(&grid()).description());
    assert!(said.contains("Notes on: C, D, E, F, G, A, B"), "{said}");
    let names = [
        "C",
        "C sharp",
        "D",
        "E flat",
        "E",
        "F",
        "F sharp",
        "G",
        "A flat",
        "A",
        "B flat",
        "B",
    ];
    for (note, name) in names.into_iter().enumerate() {
        let node = tree.node_by_id(&cell(note));
        assert_eq!(node.role(), Role::Switch);
        assert_eq!(node.name(), Some(format!("Scale, {name}").as_str()));
        let on = if [1, 3, 6, 8, 10].contains(&note) {
            Toggled::False
        } else {
            Toggled::True
        };
        assert_eq!(node.toggled(), Some(on), "{name}");
        let words = node.description().unwrap_or_default();
        assert_eq!(words.contains("Root."), note == 6, "{name}: {words}");
    }
}

/// Left and Right go in pitch order, upper keys included, and stop at the
/// ends; Space and a reader's Click flip the key.
#[test]
fn the_arrows_go_in_pitch_order() {
    let mut ui = keys();
    ui.a11y_action(&cell(3), Action::Focus);
    let _ = ui.redraw();
    for note in [4, 5, 6, 7] {
        tap(&mut ui, Key::Right);
        let _ = ui.redraw();
        assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&cell(note)));
    }
    for _ in 0..9 {
        tap(&mut ui, Key::Left);
    }
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().ui_id(), Some(&cell(0)));
    tap(&mut ui, Key::Space);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().node_by_id(&cell(0)).toggled(), Some(Toggled::False));
    ui.a11y_action(&cell(1), Action::Click);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().node_by_id(&cell(1)).toggled(), Some(Toggled::True));
}

/// The canvas sizes a keys grid as kudelma-core does, so the panel's room for
/// it and its picture agree.
#[test]
fn the_canvas_sizes_the_keys_as_the_registry_does() {
    let ui = keys();
    let tile = ui.app().session.scene.module(1).unwrap();
    let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[0].kind else {
        panic!("the keys");
    };
    let d = &kudelma_modules::test_modules::KEYS;
    assert_eq!(view.layout, kudelma_canvas::GridLayout::Keys);
    assert_eq!(view.size(), d.widget_size(&d.panel.widgets[0]));
}

/// The root's mark and its word follow its parameter with no edit of the
/// notes: on the tile as its knob turns, and in an open larger view with
/// its readout.
#[test]
fn the_root_s_mark_follows_its_parameter() {
    let mut ui = keys();
    // The key with the bar, and the key whose node says "Root.".
    let root = |ui: &mut Ui, view: crate::canvas::View, grid: &UiId| {
        let widgets = &ui.app().session.data_widgets;
        let data = widgets.views_in(view).grid(1, 0).expect("the grid's cells");
        let bar = data.notes.as_ref().expect("a set of notes").root;
        let tree = ui.a11y_tree();
        let said: Vec<usize> = (0..12)
            .filter(|&note| {
                let node = tree.node_by_id(&grid.clone().with("lane").with(0_u64).with(note as u64));
                node.description().is_some_and(|words| words.contains("Root."))
            })
            .collect();
        (bar, said)
    };
    let tile = crate::canvas::View::Canvas;
    assert_eq!(root(&mut ui, tile, &grid()), (Some(6), vec![6]));
    let knob = crate::a11y::tree::tile_id(1).with("param").with("root");
    ui.a11y_action(&knob, Action::Decrement);
    let _ = ui.redraw();
    assert_eq!(root(&mut ui, tile, &grid()), (Some(5), vec![5]));

    ui.a11y_action(&grid().with("expand"), Action::Click);
    let _ = ui.redraw();
    let _ = ui.redraw();
    let larger = crate::canvas::View::Larger;
    let inside = crate::larger::body_id().with(1_u64).with("grid").with("scale");
    assert_eq!(root(&mut ui, larger, &inside), (Some(5), vec![5]));
    let readout = |ui: &Ui| {
        let shown = ui.app().session.larger.shown.as_ref().expect("open");
        ui.app().larger_readout(shown)
    };
    assert_eq!(readout(&ui), "Scale, C, on");
    // The dialog covers the knob, so the value comes from elsewhere, as
    // from an undo.
    let param = kudelma_core::param_index!(kudelma_modules::test_modules::KEYS, "root");
    let app = ui.app_mut();
    app.session
        .controller
        .set_param(kudelma_core::ModuleId(1), param, 0.0)
        .expect("a root in range");
    app.refresh_values();
    let _ = ui.redraw();
    assert_eq!(root(&mut ui, larger, &inside), (Some(0), vec![0]));
    assert_eq!(readout(&ui), "Scale, C, on, root");
}

/// In a tuning of 19 steps the tile shows 7 at a time, every number counts
/// from 0 as Root does, and a key scrolls its note into view.
#[test]
fn another_tuning_is_a_row_counted_from_0() {
    let mut ui = nineteen();
    let tree = ui.a11y_tree();
    let said = tree.node_by_id(&grid()).description().unwrap_or_default().to_owned();
    assert!(said.contains("Notes on: steps 0, 2, 4, 5, 7, 9, 11."), "{said}");
    let shown = "Showing steps 0 to 6. The tuning has 19 steps, 0 to 18.";
    assert!(said.contains(shown), "{said}");
    let root = tree.node_by_id(&cell(4));
    assert_eq!(root.name(), Some("Scale, Step 4 of the tuning"));
    assert!(root.description().is_some_and(|words| words.contains("Root.")));
    let bar = grid().with("bar");
    let node = tree.node_by_id(&bar);
    assert_eq!(node.description(), Some("Steps 0 to 6, 19 in all."));
    assert_eq!((node.number(), node.range()), (Some(0.0), Some((0.0, 12.0))));
    ui.a11y_set_value(&bar, 3.0);
    assert_eq!(first(&ui), 3, "step 3 shows first");
    ui.a11y_set_value(&bar, 0.0);
    assert_eq!(first(&ui), 0);

    ui.a11y_action(&cell(6), Action::Focus);
    let _ = ui.redraw();
    tap(&mut ui, Key::Right);
    let _ = ui.redraw();
    assert_eq!(first(&ui), 1, "the keys' note comes into view");
    tap(&mut ui, Key::End);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    assert_eq!(tree.focused().ui_id(), Some(&cell(18)), "the tuning's last step");
    assert_eq!(first(&ui), 12);
}

/// In the smallest window a ring of 31 notes scrolls each note the keys
/// reach into view with its number and its root's bar, not its cell alone.
#[test]
fn a_tall_ring_shows_each_note_with_its_number() {
    let mut ui = nineteen();
    let choice = kudelma_core::param_index!(kudelma_modules::pitch::SCALE, "tuning");
    ui.app_mut().set_param(2, choice, 7.0);
    ui.resize(640.0, 360.0);
    ui.a11y_action(&grid().with("expand"), Action::Click);
    for _ in 0..3 {
        let _ = ui.redraw();
        let _ = ui.wake_after(std::time::Duration::from_millis(1));
    }
    let body = ui.box_of(&crate::larger::body_id());
    for note in 0..31 {
        let scene = &ui.app().session.larger.scene;
        let tile = scene.module(1).expect("the tile");
        let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[0].kind else {
            panic!("the notes");
        };
        assert_eq!((view.layout, view.steps), (kudelma_canvas::GridLayout::Ring, 31));
        let number = view.number_at(tile.widget_bounds(0).expect("shown").position(), note);
        let canvas = ui.view(crate::canvas::View::Larger).expect("open");
        let at = canvas.to_window(number);
        assert!(
            at.y >= body.y + 7.0 && at.y <= body.y + body.height - 7.0,
            "{note}: {at:?} in {body:?}"
        );
        tap(&mut ui, Key::Right);
        let _ = ui.redraw();
        let _ = ui.redraw();
    }
}

/// A playing note never scrolls the row.
#[test]
fn a_playing_note_never_scrolls_the_row() {
    let mut ui = nineteen();
    let app = ui.app_mut();
    app.session.lights.insert((1, 0, 0), 15.0);
    app.refresh_values();
    let _ = ui.redraw();
    let playing = ui.app().session.values.grid_playing(1, 0).expect("a playing note");
    assert_eq!(playing.steps, [Some(14)]);
    assert_eq!(first(&ui), 0);
}

/// The tile keeps its size in every tuning, and its picture fits the room
/// the registry gives it.
#[test]
fn no_tuning_resizes_the_tile() {
    let mut ui = nineteen();
    let choice = kudelma_core::param_index!(kudelma_modules::pitch::SCALE, "tuning");
    let d = &kudelma_modules::test_modules::KEYS;
    let mut sizes = Vec::new();
    for tuning in 0..=9_u8 {
        ui.app_mut().set_param(2, choice, f32::from(tuning));
        let _ = ui.redraw();
        let tile = ui.app().session.scene.module(1).expect("the tile");
        let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[0].kind else {
            panic!("the keys");
        };
        assert_eq!(view.size(), d.widget_size(&d.panel.widgets[0]), "tuning {tuning}");
        let steps = [5, 7, 12, 17, 19, 22, 24, 31, 41, 53][usize::from(tuning)];
        assert_eq!(view.steps, steps);
        let data = ui.app().session.data_widgets.views().grid(1, 0).expect("cells");
        assert_eq!(data.drawn(0), usize::from(steps));
        sizes.push((tile.panel.width, tile.panel.height));
    }
    assert!(sizes.windows(2).all(|two| two[0] == two[1]), "{sizes:?}");
}
