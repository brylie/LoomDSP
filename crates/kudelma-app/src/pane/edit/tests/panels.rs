//! Edit on every kind of panel: a sub-patch's, a derived one that is too
//! tall, a full one, and one that is read anew; and how large its parts are.

use super::*;
use crate::pane::edit::{arrange_id, frame_id, label_id};
use crate::pane::surface_id;
use crate::pane::tests::go_inside;
use kudelma_patch::{FRONT_PANEL, ModulePath};

/// A patch whose front panel has `count` knobs, which its derived panel
/// stacks in rows of four.
fn many(count: u32) -> String {
    let modules: String = (1..=count)
        .map(|id| format!("PatchModule(id: {id}, kind: \"core.filter.multimode@2\"),"))
        .collect();
    let exposed: String = (1..=count)
        .map(|id| format!("Exposed(name: \"k{id}\", module: {id}, param: \"cutoff\"),"))
        .collect();
    format!(
        "Patch(version: 1, metadata: Metadata(name: \"Many\"), \
         modules: [{modules}], exposed: [{exposed}])"
    )
}

/// A full panel, with a widget below row 64.
const FULL: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Full"),
    modules: [
        PatchModule(id: 1, kind: "core.display.scope@1"),
        PatchModule(id: 2, kind: "core.display.scope@1"),
        PatchModule(id: 3, kind: "core.mod.envelope@1"),
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
    ],
    exposed: [
        Exposed(name: "Top", module: 1, output: "out"),
        Exposed(name: "Side", module: 2, output: "out"),
        Exposed(name: "Lit", module: 3, display: "level"),
        Exposed(name: "Low", module: 4, param: "cutoff"),
    ],
    panel: Some(Panel(size: (64, 67), widgets: [
        Widget(kind: Scope, at: (0, 0), bind: "Top", size: Some((64, 58))),
        Widget(kind: Scope, at: (3, 58), bind: "Side", size: Some((61, 6))),
        Widget(kind: Light, at: (0, 59), bind: "Lit"),
        Widget(kind: Knob, at: (0, 64), bind: "Low"),
    ])),
)"#;

/// The panel of the level shown, as the patch saves it.
fn saved(ui: &Ui) -> Option<kudelma_patch::DesignedPanel> {
    let session = &ui.app().session;
    session.hierarchy.panel_at(&session.level).cloned()
}

/// Inside a sub-patch Edit arranges its surface, and the tile in the parent
/// shows it.
#[test]
fn the_panel_of_a_sub_patch_is_arranged() {
    let mut ui = open(&patch(false));
    let tile = |ui: &Ui| {
        let tile = ui.app().session.scene.module(1).expect("the tile").clone();
        tile.panel
            .widgets
            .iter()
            .map(|widget| (widget.x, widget.y))
            .collect::<Vec<_>>()
    };
    let before = tile(&ui);
    go_inside(&mut ui, 1);
    turn_on(&mut ui);
    assert_eq!(said(&ui), ["Attack, number", "Level, light", "Decay, number"]);
    drag(&mut ui, "Decay, number", (0.0, 4.0));
    let (column, row, ..) = area(&ui, "Decay, number");
    let place = format!("Decay, column {}, row {}, 3 of 3", column + 1, row + 1);
    assert_eq!(status(&ui), format!("{place}. Panel is now arranged by hand."));
    ui.send(Message::OpenLevel(ModulePath::default()));
    let _ = ui.redraw();
    assert!(!ui.app().panel_edited());
    assert_ne!(tile(&ui), before, "the tile in the parent shows it");
}

/// The first change of a derived panel of 100 rows puts it right in the same
/// step, says so, and is the same after it is saved and opened.
#[test]
fn a_tall_derived_panel_is_put_right_by_the_first_change() {
    let mut ui = open(&many(136));
    turn_on(&mut ui);
    let size = ui.app().session.pane.edit.size;
    assert!(size.1 > 64, "{size:?}");
    let before = steps(&ui);
    pick(&mut ui, "k1, knob");
    step(&mut ui, Key::Right, Modifiers::SHIFT);
    assert_eq!(steps(&ui), before + 1);
    let heard = status(&ui);
    assert!(
        heard.ends_with("Panel is now arranged by hand. 52 controls moved to fit."),
        "{heard}"
    );
    let put_right = saved(&ui).expect("a designed panel");
    assert!(put_right.widgets.iter().all(|widget| widget.at.1 < 64));
    let text = ui.app().current_patch().to_ron().expect("text");
    let again = open(&text);
    assert_eq!(saved(&again), Some(put_right));
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(saved(&ui), None, "in one step");
    assert_eq!(ui.app().session.pane.edit.size, size);
}

/// On a full panel with a widget below row 64, a widget that is removed frees
/// a place, and the control that moves there is said.
#[test]
fn removing_a_widget_says_what_moved_to_fit() {
    let mut ui = open(FULL);
    turn_on(&mut ui);
    tab_to(&mut ui, "Lit, light");
    tap(&mut ui, Key::Space, Modifiers::NONE);
    tap(&mut ui, Key::Delete, Modifiers::NONE);
    assert_eq!(
        status(&ui),
        "Removed from the panel: 1 control. 1 control moved to fit."
    );
    let (_, row, ..) = area(&ui, "Low, knob");
    assert!(row < 64, "row {row}");
    let panel = saved(&ui).expect("a designed panel");
    assert!(panel.widgets.iter().all(|widget| widget.at.1 < 64), "as it is saved");
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(area(&ui, "Low, knob").1, 64, "in one step");
}

/// On a full panel with a widget below row 64, a drag that frees a place
/// moves it there and says so, and Escape puts it back.
#[test]
fn a_drag_that_frees_a_place_takes_the_widget_below() {
    let mut ui = open(FULL);
    turn_on(&mut ui);
    let before = (steps(&ui), saved(&ui));
    assert_eq!(area(&ui, "Low, knob").1, 64);
    tab_to(&mut ui, "Lit, light");
    let from = hold(&mut ui, "Lit, light");
    let unit = unit(&mut ui);
    for escape in [true, false] {
        ui.move_to(from);
        ui.press();
        ui.move_to(Point::new(from.x, from.y - unit));
        let _ = ui.redraw();
        assert_eq!(area(&ui, "Lit, light").1, 58);
        assert_eq!(area(&ui, "Low, knob"), (0, 61, 3, 3), "in the place that is free now");
        if escape {
            tap(&mut ui, Key::Escape, Modifiers::NONE);
        }
        ui.release();
        let _ = ui.redraw();
        if escape {
            assert_eq!((steps(&ui), saved(&ui)), before, "Escape puts it back");
            ui.wait(std::time::Duration::from_secs(1));
        }
    }
    assert_eq!(steps(&ui), before.0 + 1);
    assert!(status(&ui).ends_with("1 control moved to fit."), "{}", status(&ui));
}

/// A panel that is read anew, as from a linked file, gives its labels and
/// frames new keys. A frame that was selected, or had the focus, is neither
/// now, and Delete removes nothing.
#[test]
fn a_panel_read_anew_drops_the_selection() {
    for focused_too in [false, true] {
        let text = with_panel(&patch(false), PANEL);
        let mut ui = open(&text);
        turn_on(&mut ui);
        if focused_too {
            tab_to(&mut ui, "Filter, frame");
            tap(&mut ui, Key::Space, Modifiers::NONE);
        } else {
            pick(&mut ui, "Filter, frame");
            tab_to(&mut ui, "Gate, button");
        }
        assert_eq!(selected(&ui), ["Filter, frame"]);
        let anew = app_of(&text)
            .session
            .hierarchy
            .panel_at(&ModulePath::default())
            .cloned();
        let app = ui.app_mut();
        // A panel that differs only in its keys is the same to the patch.
        assert!(app.session.hierarchy.set_panel(&ModulePath::default(), None));
        assert!(app.session.hierarchy.set_panel(&ModulePath::default(), anew));
        app.refresh();
        ui.send(Message::Tick);
        let _ = ui.redraw();
        assert!(selected(&ui).is_empty());
        if focused_too {
            assert_eq!(focused(&mut ui), "Controls", "the pane itself");
            let before = steps(&ui);
            tap(&mut ui, Key::Delete, Modifiers::NONE);
            assert_eq!(said(&ui).len(), 6);
            assert_eq!(steps(&ui), before);
        } else {
            assert_eq!(focused(&mut ui), "Gate, button");
        }
    }
}

/// Every button of the header is at least 24 pixels and in the pane, and at
/// 200% zoom, in the smallest window, its rows take at most half of the
/// pane's height and stand above the panel.
#[test]
fn the_header_leaves_half_of_the_pane() {
    let mut ui = arranged();
    let min = crate::style::WINDOW_MIN;
    for (size, zoom) in [
        ((1800.0, 900.0), 1.0),
        ((min.width, min.height), 1.0),
        ((min.width, min.height), 2.0),
    ] {
        ui.resize(size.0, size.1);
        ui.zoom_canvas(zoom);
        let _ = ui.redraw();
        let panel = ui.pane().expect("the pane").bounds;
        let whole = ui.runtime().bounds(&surface_id()).expect("the pane");
        for id in [edit_id(), arrange_id(), label_id(), frame_id()] {
            let button = ui.runtime().bounds(&id).expect("a button");
            assert!(
                button.width >= 24.0 && button.height >= 24.0,
                "{id} at {zoom}: {button:?}"
            );
            assert!(
                button.x >= whole.x && button.x + button.width <= whole.x + whole.width,
                "{id} at {zoom}: {button:?} {whole:?}"
            );
            assert!(button.y + button.height <= panel.y, "{id}: above the panel");
        }
        let rows = panel.y - whole.y;
        assert!(rows <= whole.height / 2.0, "at {zoom}: {rows} of {}", whole.height);
    }
}

/// In the narrowest pane that Edit has, the smallest panel beside its grip,
/// the header's five buttons fit: each is whole, at least 24 pixels, over no other, and above the panel.
#[test]
fn the_header_fits_the_narrowest_pane() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/dev/gallery-edit.ron");
    let text = std::fs::read_to_string(path).expect("the patch");
    let (head, _) = text.split_once("    exposed: [").expect("the items");
    let text = format!(
        "{head}    exposed: [Exposed(name: \"Level\", module: 5, output: \"out\")],
        panel: Some(Panel(size: (4, 6), widgets: [Widget(kind: Meter, at: (0, 0), bind: \"Level\")])),)"
    );
    let mut ui = open(&text);
    turn_on(&mut ui);
    ui.resize(crate::style::WINDOW_MIN.width, 600.0);
    let _ = ui.redraw();
    let whole = ui.box_of(&surface_id());
    assert!(
        whole.width < crate::style::PANE_MIN + 2.0 * kudelma_canvas::GRID,
        "{whole:?}"
    );
    let panel = ui.pane().expect("the pane").bounds;
    let more = crate::pane::menu::more_id();
    let ids = [edit_id(), more, arrange_id(), label_id(), frame_id()];
    let boxes = ids.map(|id| ui.box_of(&id));
    for (at, button) in boxes.iter().enumerate() {
        assert!(button.width >= 24.0 && button.height >= 24.0, "{button:?}");
        assert!(
            button.x >= whole.x && button.x + button.width <= whole.x + whole.width,
            "{button:?} in {whole:?}"
        );
        assert!(button.y >= whole.y && button.y + button.height <= panel.y, "{button:?}");
        assert!(
            boxes[at + 1..].iter().all(|other| !other.intersects(*button)),
            "{boxes:?}"
        );
    }
}

/// Every item and the panel's grip is at least 24 pixels at the pane's
/// smallest zoom.
#[test]
fn items_are_at_least_24_pixels() {
    let mut ui = arranged();
    ui.zoom_canvas(0.2);
    let _ = ui.redraw();
    let zoom = ui.pane().expect("the pane").camera.zoom;
    for item in &ui.app().session.pane.edit.items {
        let side = item.bounds.width.min(item.bounds.height) * zoom;
        // A label one unit high has a target of 24 pixels (kudelma-canvas).
        assert!(side >= 24.0 || item.said().ends_with("label"), "{}", item.said());
    }
    let grip = kudelma_canvas::panel_grip(&ui.app().session.pane.scene, zoom).expect("a grip");
    assert!(grip.width * zoom >= 24.0 && grip.height * zoom >= 24.0);
    assert_eq!(FRONT_PANEL.0, ui.app().session.pane.tile().expect("a panel").id);
}

#[test]
/// The marks know every text of the panel, as it is drawn: each item has its
/// own, and a caption that MIDI learn replaces is as wide as what is shown.
fn the_marks_know_every_text() {
    let panel = PANEL.replace(
        r#"bind: "Resonance")"#,
        r#"bind: "Resonance", caption: Some("Resonance depth"))"#,
    );
    let mut ui = open(&with_panel(&patch(false), &panel));
    turn_on(&mut ui);
    let of = |ui: &Ui, name: &str| {
        let app = ui.app();
        let id = id_of(ui, name);
        let marks = app.session.pane.edit.marks().expect("Edit is on");
        let item = marks.items.iter().find(|item| item.id == id).expect("marked");
        (item.clone(), marks.texts.clone())
    };
    let (depth, texts) = of(&ui, "Resonance depth, knob");
    assert_eq!(depth.texts.len(), 1);
    let caption = depth.texts[0];
    assert!(caption.width > depth.bounds.width, "{caption:?}");
    // Two captions, the frame's title, the label, and the rest.
    assert!(texts.len() >= 4 && texts.contains(&caption), "{texts:?}");
    assert!(of(&ui, "Filter, frame").0.texts.is_empty());
    let edit = &ui.app().session.pane.edit;
    let at = edit.items.iter().find(|item| item.id == depth.id).expect("shown");
    let at = at.widget.expect("a widget");
    let tile = ui.app().session.pane.tile().expect("a panel");
    let learn = kudelma_canvas::LearnView {
        labels: [((tile.id, at), "CC 1".to_string())].into(),
        ..Default::default()
    };
    let texts = crate::pane::edit::texts::Texts::of(tile, Some(&learn));
    let learned = texts.widget(at)[0];
    assert!(learned.width < caption.width, "{learned:?}");
}
