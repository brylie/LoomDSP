//! A keys grid that shows one of its module's scales: the active one on the
//! tile, and the one its list picks in the larger view (panel-widgets.md,
//! Step grid, Layouts, Keys, and In the larger view).

use crate::canvas::View;
use crate::ui_test::Ui;
use accesskit::Action;
use kudelma_core::{ModuleId, Pattern, SlotData, Step, data_index, param_index};
use kudelma_modules::pitch::SCALE;
use kudelma_ui_core::{Key, Modifiers, Point, UiId};
use std::sync::Arc;

/// The scales' slot.
const SCALES: usize = data_index!(SCALE, "scales");

/// The grid's index in the Scale module's panel.
fn widget() -> usize {
    (SCALE.panel.widgets.iter())
        .position(|w| matches!(w.kind, kudelma_core::WidgetKind::Grid { .. }))
        .expect("a grid")
}

/// The UI ID of the grid on the tile.
fn grid() -> UiId {
    crate::a11y::tree::tile_id(1).with("grid").with("scales")
}

/// The UI ID of the grid in the larger view.
fn inside() -> UiId {
    crate::larger::body_id().with(1_u64).with("grid").with("scales")
}

/// The UI ID of the note `note` on `grid`.
fn note(grid: &UiId, note: usize) -> UiId {
    grid.clone().with("lane").with(0_u64).with(note as u64)
}

/// A pattern of two scales: C major, and C alone. A module with more in use
/// has them missing from its file.
fn two_stored() -> Pattern {
    let on = |notes: &[usize]| -> Vec<(usize, Step)> {
        (notes.iter())
            .map(|&note| {
                (
                    note,
                    Step {
                        on: true,
                        ..Step::DEFAULT
                    },
                )
            })
            .collect()
    };
    Pattern::empty()
        .with_steps(0, &on(&[0, 2, 4, 5, 7, 9, 11]))
        .and_then(|pattern| pattern.with_steps(1, &on(&[0])))
        .expect("two scales")
}

/// A window with a Scale module of `scales` scales, two of them stored,
/// with roots C, G, and E flat, in a tuning of 12.
fn scales(scales: u8) -> Ui {
    let text = format!(
        r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.pitch.scale@1",
            params: {{"scales": {scales}.0, "root2": 7.0, "root3": 3.0}})])"#
    );
    let mut ui = Ui::with_app(crate::tests::app_with_text(&text));
    let data = SlotData::Pattern(Arc::new(two_stored()));
    let app = ui.app_mut();
    (app.session.controller)
        .set_data(ModuleId(1), SCALES, data)
        .expect("a pattern");
    app.refresh_values();
    ui.resize(1440.0, 900.0);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// Makes `scale`, from 0, the active one, as the module's display says it.
fn activate(ui: &mut Ui, scale: u8) {
    let light = (1, widget(), 0);
    let app = ui.app_mut();
    app.session.lights.insert(light, f32::from(scale) + 1.0);
    app.refresh_values();
    let _ = ui.redraw();
}

/// Lets the dialog take its focus and lay itself out.
fn settle(ui: &mut Ui) {
    for _ in 0..3 {
        let _ = ui.redraw();
        let _ = ui.wake_after(std::time::Duration::from_millis(1));
    }
}

/// Opens the larger view.
fn open(ui: &mut Ui) {
    ui.a11y_action(&grid().with("expand"), Action::Click);
    settle(ui);
}

/// Picks `scale`, from 0, in the list.
fn pick(ui: &mut Ui, scale: usize) {
    let message = ui.app().larger_chose(&crate::larger::list_id(), scale);
    ui.send(message.expect("a list"));
    settle(ui);
}

/// The notes of scale `scale`, from 0, in the patch.
fn stored(ui: &Ui, scale: usize) -> Vec<usize> {
    let graph = ui.app().session.controller.graph();
    match graph.node(ModuleId(1)).expect("the module").data(SCALES) {
        Some(SlotData::Pattern(pattern)) => (0..12).filter(|&note| pattern.step(scale, note).on).collect(),
        other => panic!("{other:?}"),
    }
}

/// The notes on in the grid as `view` draws it, its root, and its caption.
fn shown(ui: &Ui, view: View) -> (Vec<usize>, Option<usize>, String) {
    let views = ui.app().session.data_widgets.views_in(view);
    let data = views.grid(1, widget()).expect("cells");
    (
        (0..12).filter(|&note| data.lanes[0][note].on).collect(),
        data.notes.as_ref().expect("notes").root,
        data.notes_caption("Scale").expect("a caption"),
    )
}

/// The middle of the note `note` on the tile, in the window.
fn at(ui: &mut Ui, note: usize) -> Point {
    let tile = ui.app().session.scene.module(1).expect("the tile");
    let origin = tile.widget_bounds(widget()).expect("shown").position();
    let kudelma_canvas::WidgetViewKind::Grid(view) = &tile.panel.widgets[widget()].kind else {
        panic!("a grid")
    };
    let cell = view.cell_rect(kudelma_canvas::GridPlace::new(origin, 0), 0, note);
    ui.canvas().to_window(cell.center())
}

/// What the status line says.
fn status(ui: &Ui) -> String {
    ui.app().alerts.status().to_owned()
}

/// The tile shows the active scale: its notes, its root, and its name, and
/// says when it holds no notes.
#[test]
fn the_tile_follows_the_active_scale() {
    let mut ui = scales(3);
    let major = vec![0, 2, 4, 5, 7, 9, 11];
    assert_eq!(shown(&ui, View::Canvas), (major.clone(), Some(0), "Scale 1".into()));
    activate(&mut ui, 1);
    assert_eq!(shown(&ui, View::Canvas), (vec![0], Some(7), "Scale 2".into()));
    let painted = ui.view_text(View::Canvas, &[]).expect("the canvas");
    assert!(
        painted.iter().any(|text| text.as_text() == Some("Scale 2")),
        "the caption is drawn"
    );
    activate(&mut ui, 2);
    assert_eq!(shown(&ui, View::Canvas), (vec![], Some(3), "Scale 3: no notes".into()));
    let tree = ui.a11y_tree();
    assert_eq!(tree.node_by_id(&grid()).name(), Some("Scale 3"));
    assert_eq!(tree.node_by_id(&note(&grid(), 3)).name(), Some("Scale 3, E flat"));
    drop(tree);

    let one = scales(1);
    assert_eq!(shown(&one, View::Canvas), (major, Some(0), "Scale".into()));
}

/// A drag keeps the scale it began on: every note it passes lands there,
/// and the tile draws that scale until the release, though another became
/// active on the way.
#[test]
fn a_drag_stays_on_the_scale_it_began_on() {
    let mut ui = scales(3);
    let (from, to) = (at(&mut ui, 1), at(&mut ui, 3));
    let _ = ui.move_to(from);
    let _ = ui.press();
    let _ = ui.redraw();
    activate(&mut ui, 1);
    assert_eq!(shown(&ui, View::Canvas).2, "Scale 1", "the drag's scale is drawn");
    let _ = ui.move_to(to);
    let _ = ui.redraw();
    let _ = ui.release();
    let _ = ui.redraw();
    assert_eq!(stored(&ui, 0), [0, 1, 2, 3, 4, 5, 7, 9, 11]);
    assert_eq!(stored(&ui, 1), [0], "the scale that became active is as it was");
    assert_eq!(
        shown(&ui, View::Canvas).2,
        "Scale 2",
        "the release shows the active one"
    );
}

/// The second press of a double-click stays on the first one's scale, so a
/// trigger between the two never makes them change two scales.
#[test]
fn a_double_click_changes_one_scale() {
    let mut ui = scales(3);
    let target = at(&mut ui, 2);
    let _ = ui.move_to(target);
    let _ = ui.press();
    let _ = ui.release();
    activate(&mut ui, 1);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
    assert_eq!(stored(&ui, 1), [0]);
}

/// A scale that the file leaves out reads as no notes, and an edit of it is
/// kept, with the scales before it as they were.
#[test]
fn a_scale_missing_from_the_file_can_be_edited() {
    let mut ui = scales(4);
    open(&mut ui);
    pick(&mut ui, 2);
    assert_eq!(shown(&ui, View::Larger), (vec![], Some(3), "Scale 3: no notes".into()));
    ui.a11y_action(&note(&inside(), 5), Action::Click);
    settle(&mut ui);
    assert_eq!(stored(&ui, 2), [5]);
    assert_eq!(stored(&ui, 0), [0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(stored(&ui, 1), [0]);
    assert_eq!(
        shown(&ui, View::Canvas).0,
        stored(&ui, 0),
        "the tile shows the active scale"
    );
}

/// The larger view opens on the active scale and stays on the one picked
/// while the engine moves on: only the text beside the list changes. A pick
/// is no edit.
#[test]
fn the_larger_view_stays_on_the_picked_scale() {
    let mut ui = scales(3);
    activate(&mut ui, 1);
    let undo = ui.app().session.edits.history.undo_step().is_some();
    open(&mut ui);
    let title = ui.app().session.larger.shown.as_ref().map(|shown| shown.title.clone());
    assert_eq!(title.as_deref(), Some("Scale and Tuning: Scale notes"));
    assert_eq!(shown(&ui, View::Larger).2, "Scale 2", "it opens on the active one");
    activate(&mut ui, 0);
    assert_eq!(shown(&ui, View::Larger), (vec![0], Some(7), "Scale 2".into()));
    pick(&mut ui, 2);
    activate(&mut ui, 1);
    assert_eq!(shown(&ui, View::Larger).1, Some(3));
    let tree = ui.a11y_tree();
    let list = tree.node_by_id(&crate::larger::list_id());
    assert_eq!(list.name(), Some("Scale"));
    assert_eq!(list.value(), Some("Scale 3, root E flat"));
    assert_eq!(list.description(), Some("Scale 2 is active."));
    assert_eq!(tree.node_by_id(&inside()).name(), Some("Scale 3"));
    drop(tree);
    let texts = ui.painted_texts(kudelma_ui::Layer::Overlays);
    assert!(texts.iter().any(|(text, _)| text == "Active: Scale 2"), "{texts:?}");
    assert!(texts.iter().any(|(text, _)| text == "Scale 3, root Eb"), "{texts:?}");
    assert_eq!(
        ui.app().session.edits.history.undo_step().is_some(),
        undo,
        "no undo step"
    );
}

/// The keys start on the grid. Shift+Tab goes to the list and Tab comes
/// back, a pick leaves the keys on the list and the current note as it was,
/// and Escape closes an open list before the view.
#[test]
fn the_keys_go_between_the_grid_and_its_list() {
    let mut ui = scales(3);
    open(&mut ui);
    let focused = |ui: &mut Ui| ui.a11y_tree().focused().ui_id().cloned();
    let _ = ui.tap(Key::Right, Modifiers::default());
    settle(&mut ui);
    assert_eq!(focused(&mut ui), Some(note(&inside(), 1)));
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let _ = ui.tap(Key::Tab, shift);
    settle(&mut ui);
    let list = crate::larger::list_id();
    assert_eq!(ui.app().part_focus(), Some(&list));
    // Open the list, go down one, and choose it.
    for key in [Key::Enter, Key::Down, Key::Enter] {
        let _ = ui.tap(key, Modifiers::default());
        settle(&mut ui);
    }
    assert_eq!(shown(&ui, View::Larger).2, "Scale 2");
    assert_eq!(ui.app().part_focus(), Some(&list), "the keys stay on the list");
    let _ = ui.tap(Key::Enter, Modifiers::default());
    settle(&mut ui);
    let _ = ui.tap(Key::Escape, Modifiers::default());
    settle(&mut ui);
    assert!(ui.app().session.larger.shown.is_some(), "Escape closes the list first");
    let _ = ui.tap(Key::Tab, Modifiers::default());
    settle(&mut ui);
    assert_eq!(
        focused(&mut ui),
        Some(note(&inside(), 1)),
        "the same note in every scale"
    );
    let _ = ui.tap(Key::Tab, Modifiers::default());
    settle(&mut ui);
    assert_eq!(ui.app().part_focus(), Some(&crate::larger::close_id()));
    let _ = ui.tap(Key::Tab, Modifiers::default());
    settle(&mut ui);
    assert_eq!(ui.app().part_focus(), Some(&list));
    let _ = ui.tap(Key::Escape, Modifiers::default());
    settle(&mut ui);
    assert!(ui.app().session.larger.shown.is_none());
}

/// The larger view's canvas hears that the list or Close has the keys, and
/// so draws no ring on its grid then (`a_larger_view_draws_no_ring_while_the_keys_are_beside_it`
/// in `kudelma-canvas`), and that they are back.
#[test]
fn the_grid_hears_which_part_of_the_view_has_the_keys() {
    let mut ui = scales(3);
    open(&mut ui);
    let beside = |ui: &Ui| ui.app().larger_focus_policy().text_field_keys;
    assert!(!beside(&ui), "the grid has the keys");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    for stop in [crate::larger::list_id(), crate::larger::close_id()] {
        let _ = ui.tap(Key::Tab, shift);
        settle(&mut ui);
        assert_eq!(ui.app().part_focus(), Some(&stop));
        assert!(beside(&ui), "{stop:?} has the keys");
    }
    let _ = ui.tap(Key::Tab, shift);
    settle(&mut ui);
    assert!(!beside(&ui), "the keys are back on the grid");
}

/// The line under the grid says the current note, and after it that the
/// scale is empty, as the last note goes off and until one comes on.
#[test]
fn the_larger_views_readout_says_an_empty_scale() {
    let mut ui = scales(3);
    open(&mut ui);
    let readout = |ui: &Ui| {
        let shown = ui.app().session.larger.shown.as_ref().expect("the view");
        ui.app().larger_readout(shown)
    };
    pick(&mut ui, 1);
    assert_eq!(readout(&ui), "Scale 2, C, on");
    ui.a11y_action(&note(&inside(), 0), Action::Click);
    settle(&mut ui);
    assert_eq!(readout(&ui), "Scale 2, C, off. No notes in the scale.");
    ui.a11y_action(&note(&inside(), 0), Action::Click);
    settle(&mut ui);
    assert_eq!(readout(&ui), "Scale 2, C, on");
}

/// With one scale in use there is no list. When the scales in use drop
/// under the one shown, the view shows the last in use, and the list goes
/// with the second scale, its keys to the grid.
#[test]
fn the_list_follows_the_scales_in_use() {
    let mut ui = scales(3);
    open(&mut ui);
    pick(&mut ui, 2);
    ui.focus(&crate::larger::list_id());
    settle(&mut ui);
    let count = param_index!(SCALE, "scales");
    ui.app_mut().set_param(1, count, 2.0);
    ui.app_mut().refresh_values();
    settle(&mut ui);
    assert_eq!(shown(&ui, View::Larger).2, "Scale 2");
    ui.app_mut().set_param(1, count, 1.0);
    ui.app_mut().refresh_values();
    settle(&mut ui);
    assert_eq!(shown(&ui, View::Larger).2, "Scale");
    assert!(ui.app().larger_stops().len() == 1, "Close alone");
    assert_eq!(ui.app().a11y.focus_in(View::Larger), Some((1, widget())));
}

/// The list stands over the grid's left edge, 1 unit above it, the two in
/// the middle of the view, and a grid taller than the view scrolls under
/// the list.
#[test]
fn the_list_stands_over_its_grid() {
    let mut ui = scales(3);
    open(&mut ui);
    let list = ui.box_of(&crate::larger::list_id());
    let body = ui.box_of(&crate::larger::body_id());
    let grid = {
        let tile = ui.app().session.larger.scene.module(1).expect("the tile");
        let rect = tile.widget_bounds(widget()).expect("shown");
        ui.view(View::Larger).expect("open").rect_to_window(rect)
    };
    assert!((list.x - grid.x).abs() <= 1.0, "{list:?} {grid:?}");
    let margin = crate::style::LARGER_GRID_MARGIN;
    assert!((body.y + margin - grid.y).abs() <= 1.0, "{body:?} {grid:?}");
    assert!(list.y + list.height <= body.y - 14.0, "{list:?} {body:?}");
    assert!((list.width - crate::style::LARGER_LIST_WIDTH).abs() < 0.5);

    let tuning = param_index!(SCALE, "tuning");
    ui.app_mut().set_param(1, tuning, 7.0);
    ui.resize(640.0, 360.0);
    settle(&mut ui);
    let before = ui.box_of(&crate::larger::list_id());
    let _ = ui.tap(Key::End, Modifiers::default());
    settle(&mut ui);
    assert_eq!(ui.box_of(&crate::larger::list_id()), before, "the list stays");
    let window = kudelma_ui_core::Rect::new(Point::ORIGIN, kudelma_ui_core::Size::new(640.0, 360.0));
    assert!(before.y >= 0.0 && before.y + before.height <= window.height);
    let body = ui.box_of(&crate::larger::body_id());
    assert!(body.height >= 60.0, "the grid keeps some room: {body:?}");
}

/// The last note going off says once what the module does then, and an undo
/// of a change to a scale that is not shown says which one it was.
#[test]
fn the_status_line_says_what_the_panel_cannot() {
    let mut ui = scales(3);
    activate(&mut ui, 1);
    ui.a11y_action(&note(&grid(), 0), Action::Click);
    let _ = ui.redraw();
    assert_eq!(stored(&ui, 1), Vec::<usize>::new());
    assert_eq!(
        status(&ui),
        "No notes in the scale. Pitch quantisers that follow it pass pitch through unchanged."
    );
    assert_eq!(shown(&ui, View::Canvas).2, "Scale 2: no notes");
    activate(&mut ui, 0);
    ui.app_mut().undo();
    let _ = ui.redraw();
    assert_eq!(stored(&ui, 1), [0]);
    assert_eq!(status(&ui), "Undid a change to Scale 2.");
    ui.app_mut().redo();
    assert_eq!(status(&ui), "Redid a change to Scale 2.");
}

/// An edit made on one scale is undone there while the list shows another:
/// the view stays on the scale picked, whose cells do not move, and a
/// screen reader hears which scale changed. No pick changes the patch or
/// the active scale.
#[test]
fn an_undo_lands_on_the_scale_the_edit_was_made_on() {
    let mut ui = scales(3);
    open(&mut ui);
    let active = |ui: &Ui| ui.app().session.data_widgets.tile_lanes(1, widget());
    let params = |ui: &Ui| {
        let graph = ui.app().session.controller.graph();
        graph.node(ModuleId(1)).expect("the module").params.clone()
    };
    let before = (active(&ui), params(&ui));
    pick(&mut ui, 1);
    ui.a11y_action(&note(&inside(), 4), Action::Click);
    settle(&mut ui);
    assert_eq!(stored(&ui, 1), [0, 4]);
    pick(&mut ui, 2);
    assert_eq!((active(&ui), params(&ui)), before, "a pick changes the view alone");
    let shown_before = shown(&ui, View::Larger);
    ui.app_mut().undo();
    settle(&mut ui);
    assert_eq!(stored(&ui, 1), [0]);
    assert_eq!(stored(&ui, 0), [0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(shown(&ui, View::Larger), shown_before, "the view stays on its scale");
    assert_eq!(status(&ui), "Undid a change to Scale 2.");
    assert!(ui.app().alerts.spoken().is_some(), "the line is spoken");
    let tree = ui.a11y_tree();
    let list = tree.node_by_id(&crate::larger::list_id());
    assert_eq!(list.value(), Some("Scale 3, root E flat"));
}

/// Pitch Quantiser shows its grid only while its scale is Own: following
/// the patch, the grid's rows go and the tile keeps its width. The grid
/// marks the note held, and has no list, since the module has one scale.
#[test]
fn the_quantiser_shows_its_own_scale() {
    let quantiser = |scale: &str| {
        let text = format!(
            r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "core.pitch.quantise@1", params: {{"scale": {scale:?}}})])"#
        );
        let mut ui = Ui::with_app(crate::tests::app_with_text(&text));
        ui.resize(1440.0, 900.0);
        ui.centre_on(1);
        ui.zoom_canvas(1.0);
        let _ = ui.redraw();
        ui
    };
    let grid = crate::a11y::tree::tile_id(1).with("grid").with("scale");
    let size = |ui: &Ui| {
        let panel = &ui.app().session.scene.module(1).expect("the tile").panel;
        (panel.width, panel.height)
    };
    let mut patch = quantiser("Patch");
    let mut own = quantiser("Own");
    assert_eq!((size(&patch), size(&own)), ((14, 7), (14, 15)));
    assert!(
        !patch.a11y_tree().has_part_under(&grid),
        "no grid while it follows the patch"
    );
    ui_plays(&mut own, 4.0);
    let playing = own
        .app()
        .session
        .values
        .grid_playing(1, quantiser_grid())
        .expect("a playing note");
    assert_eq!(playing.steps, [Some(3)]);
    own.a11y_action(&grid.clone().with("expand"), Action::Click);
    settle(&mut own);
    assert_eq!(own.app().larger_stops(), [crate::larger::close_id()], "no list");
    own.a11y_action(
        &note(&crate::larger::body_id().with(1_u64).with("grid").with("scale"), 1),
        Action::Click,
    );
    settle(&mut own);
    let graph = own.app().session.controller.graph();
    let slot = data_index!(kudelma_modules::pitch::QUANTISE, "scale");
    let Some(SlotData::Pattern(pattern)) = graph.node(ModuleId(1)).expect("the module").data(slot) else {
        panic!("a pattern")
    };
    assert!(!pattern.step(0, 1).on && pattern.step(0, 0).on);
}

/// The place of the quantiser's own scale grid among its panel's widgets.
fn quantiser_grid() -> usize {
    let widgets = kudelma_modules::pitch::QUANTISE.panel.widgets;
    let grid = widgets.iter().position(|w| w.data_slot() == Some("scale"));
    grid.expect("the grid of its own scale")
}

/// Says the quantiser holds the note its display counts as `note`.
fn ui_plays(ui: &mut Ui, note: f32) {
    let app = ui.app_mut();
    app.session.lights.insert((1, quantiser_grid(), 0), note);
    app.refresh_values();
    let _ = ui.redraw();
}
