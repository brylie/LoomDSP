//! The larger view of a curve, through the headless `Ui`: how it opens and
//! closes, where the keys go, and that its widget is the tile's own
//! (panel-widgets.md, Larger view and The editor host; ADR-0079).

use super::{body_id, close_id};
use crate::Message;
use crate::canvas::View;
use crate::input_owner::InputOwner;
use crate::ui_test::Ui;
use accesskit::{Action, Role};
use kudelma_canvas::{CanvasEvent, WidgetViewKind};
use kudelma_core::{ModuleId, Pattern, SlotData, data_index};
use kudelma_modules::test_modules;
use kudelma_ui_core::{Key, Modifiers, Point, UiId};
use std::sync::Arc;

mod grid;

/// The "shape" curve of `test.sequence`: widget 6 of module 1, so a test
/// that passes is not one that only works for widget 0.
const SHAPE: (u32, usize) = (1, 6);

/// `test.sequence` alone, with `pattern` in its grid, centred at 100%, as
/// the reader's grid tests open it.
fn sequence(pattern: Pattern) -> Ui {
    let text = r#"Patch(version: 1, modules: [PatchModule(id: 1, kind: "test.sequence@1")])"#;
    let mut app = crate::tests::app_with_text(text);
    let slot = data_index!(test_modules::SEQUENCE, "pattern");
    app.session
        .controller
        .set_data_all(vec![(ModuleId(1), slot, SlotData::Pattern(Arc::new(pattern)))])
        .unwrap();
    let session = &mut app.session;
    session
        .data_widgets
        .refresh(&session.controller, &session.hierarchy, None, &session.lights);
    let mut ui = Ui::with_app(app);
    ui.centre_on(1);
    ui.zoom_canvas(1.0);
    let _ = ui.redraw();
    ui
}

/// The curve's group in the reader's tree, on the canvas.
fn shape() -> UiId {
    crate::a11y::tree::tile_id(1).with("curve").with("shape")
}

/// `test.sequence` with the keys on its "shape" curve, outside it.
fn on_the_shape() -> Ui {
    let mut ui = sequence(Pattern::empty());
    ui.a11y_action(&shape(), Action::Focus);
    let _ = ui.redraw();
    assert_eq!(ui.app().a11y.focus_in(View::Canvas), Some(SHAPE));
    ui
}

/// `on_the_shape`, then Ctrl+Enter (Cmd+Return on a Mac).
fn opened() -> Ui {
    let mut ui = on_the_shape();
    let _ = ui.tap(Key::Enter, Modifiers::platform_shortcut());
    let _ = ui.redraw();
    let _ = ui.wake_after(std::time::Duration::from_millis(1));
    ui
}

/// Presses and lets go of `key` with no modifier.
fn tap(ui: &mut Ui, key: Key) {
    let _ = ui.tap(key, Modifiers::NONE);
    let _ = ui.redraw();
}

/// True while the larger view is open.
fn is_open(ui: &Ui) -> bool {
    ui.app().session.larger.shown.is_some()
}

/// Ctrl+Enter on a focused curve opens its larger view: a modal dialog
/// named "Curve: " and the module's label, which has the input, with the
/// keys on the same widget, by its own index, inside it.
#[test]
fn ctrl_enter_on_a_curve_opens_its_larger_view() {
    let mut ui = opened();
    let shown = ui.app().session.larger.shown.clone().expect("the larger view is open");
    assert_eq!((shown.module, shown.widget), SHAPE);
    assert_eq!(shown.from, View::Canvas);
    // The module's name, then the curve's caption.
    let tile = ui.app().session.scene.module(SHAPE.0).expect("the tile");
    let caption = &tile.panel.widgets[SHAPE.1].label;
    assert_eq!(shown.title, format!("{}: {caption}", tile.title));
    assert_eq!(ui.app().input_owner(), InputOwner::Larger);
    assert_eq!(ui.app().a11y.focus_in(View::Larger), Some(SHAPE));
    assert!(ui.app().view_has_focus(View::Larger));
    let tree = ui.a11y_tree();
    let dialog = tree.node_by_id(&super::larger_id());
    assert_eq!(dialog.role(), Role::Dialog);
    assert_eq!(dialog.name(), Some(shown.title.as_str()));
    assert_eq!(tree.node_by_id(&close_id()).role(), Role::Button);
}

/// Its scene is the tile with only the curve shown, the curve larger than
/// on the tile, and every other widget kept, hidden, at its index.
#[test]
fn the_larger_view_shows_only_its_widget_at_its_index() {
    let ui = opened();
    let app = ui.app();
    let tile = app.session.larger.scene.module(1).expect("the tile");
    let canvas = app.session.scene.module(1).expect("the canvas's tile");
    assert_eq!(tile.panel.widgets.len(), canvas.panel.widgets.len());
    for (index, widget) in tile.panel.widgets.iter().enumerate() {
        assert_eq!(widget.hidden, index != SHAPE.1, "widget {index}");
    }
    let shown = &tile.panel.widgets[SHAPE.1];
    assert!(matches!(shown.kind, WidgetViewKind::Curve(_)));
    let (width, height) = shown.size();
    let (small_width, small_height) = canvas.panel.widgets[SHAPE.1].size();
    assert!(width > small_width && height > small_height, "{width} by {height}");
}

/// Escape closes it and gives the keys back to the curve on the tile.
#[test]
fn escape_closes_it_and_returns_the_keys() {
    let mut ui = opened();
    tap(&mut ui, Key::Escape);
    assert!(!is_open(&ui));
    assert_eq!(ui.app().input_owner(), InputOwner::Canvas);
    assert_eq!(ui.app().a11y.focus_in(View::Canvas), Some(SHAPE));
    assert!(ui.app().view_has_focus(View::Canvas));
}

/// While a point is grabbed, Escape lets go of it and the view stays open;
/// once nothing inside the curve is selected, Escape closes it.
#[test]
fn escape_lets_go_of_a_grab_first() {
    let mut ui = opened();
    tap(&mut ui, Key::Enter);
    tap(&mut ui, Key::Space);
    tap(&mut ui, Key::Escape);
    assert!(is_open(&ui), "the grab lets go first");
    tap(&mut ui, Key::Escape);
    tap(&mut ui, Key::Escape);
    assert!(!is_open(&ui));
}

/// Tab moves from the curve to Close, and Tab and Shift+Tab from Close go
/// back to the curve: the dialog's two stops wrap.
#[test]
fn tab_wraps_inside_the_dialog() {
    let mut ui = opened();
    tap(&mut ui, Key::Tab);
    assert_eq!(ui.app().focus.as_ref(), Some(&close_id()));
    tap(&mut ui, Key::Tab);
    assert!(ui.app().view_has_focus(View::Larger));
    assert_eq!(ui.app().a11y.focus_in(View::Larger), Some(SHAPE));
    let _ = ui.tap(Key::Tab, Modifiers::SHIFT);
    let _ = ui.redraw();
    assert_eq!(ui.app().focus.as_ref(), Some(&close_id()));
    let _ = ui.tap(Key::Tab, Modifiers::SHIFT);
    let _ = ui.redraw();
    assert_eq!(ui.app().a11y.focus_in(View::Larger), Some(SHAPE));
    assert!(is_open(&ui));
}

/// Close closes it, from the reader's Click as from the pointer.
#[test]
fn close_closes_it() {
    let mut ui = opened();
    ui.a11y_action(&close_id(), Action::Click);
    let _ = ui.redraw();
    assert!(!is_open(&ui));
    assert_eq!(ui.app().a11y.focus_in(View::Canvas), Some(SHAPE));
}

/// A press outside the dialog closes it, and is taken: the canvas beneath
/// selects nothing.
#[test]
fn a_press_outside_closes_it_and_selects_nothing() {
    let mut ui = opened();
    let before = ui.app().session.selection.clone();
    let _ = ui.move_to(Point::new(4.0, 4.0));
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
    assert!(!is_open(&ui));
    assert_eq!(ui.app().session.selection, before);
}

/// A drag that starts on the curve and ends outside the dialog does not
/// close it.
#[test]
fn a_drag_from_inside_to_outside_does_not_close_it() {
    let mut ui = opened();
    let body = ui.places().larger.expect("the larger view's body").bounds;
    let _ = ui.drag(body.center(), Point::new(4.0, 4.0), 6);
    let _ = ui.redraw();
    assert!(is_open(&ui));
}

/// An edit in the larger view is the tile's: a point grabbed and moved up
/// there changes the module's "shape" data, which the tile then shows.
#[test]
fn an_edit_in_the_larger_view_changes_the_tile() {
    let mut ui = opened();
    let slot = data_index!(test_modules::SEQUENCE, "shape");
    let data = |ui: &Ui| {
        format!(
            "{:?}",
            ui.app()
                .session
                .controller
                .graph()
                .node(ModuleId(1))
                .and_then(|node| node.data(slot))
        )
    };
    let before = data(&ui);
    tap(&mut ui, Key::Enter);
    tap(&mut ui, Key::Space);
    tap(&mut ui, Key::Up);
    tap(&mut ui, Key::Enter);
    assert_ne!(data(&ui), before, "the edit reached the module");
    assert!(is_open(&ui));
}

/// Alt+Enter on a point inside the larger view opens the point's menu over
/// it, which then has the input.
#[test]
fn the_point_menu_opens_over_the_larger_view() {
    let mut ui = opened();
    tap(&mut ui, Key::Enter);
    let _ = ui.tap(Key::Enter, Modifiers::ALT);
    let _ = ui.redraw();
    assert_eq!(ui.app().input_owner(), InputOwner::TileMenu);
    assert!(is_open(&ui));
}

/// Deleting the module closes the view, and the keys go nowhere they
/// cannot.
#[test]
fn deleting_the_module_closes_it() {
    let mut ui = opened();
    ui.send(Message::Canvas(CanvasEvent::Delete(vec![1])));
    let _ = ui.redraw();
    assert!(!is_open(&ui));
    assert_eq!(ui.app().input_owner(), InputOwner::Canvas);
}

/// A larger view opens nothing itself: Ctrl+Enter inside it does not open
/// another, nor the tile's sub-patch.
#[test]
fn ctrl_enter_inside_opens_nothing() {
    let mut ui = opened();
    let shown = ui.app().session.larger.shown.clone();
    let _ = ui.tap(Key::Enter, Modifiers::platform_shortcut());
    let _ = ui.redraw();
    assert_eq!(ui.app().session.larger.shown, shown);
    assert!(ui.app().view_has_focus(View::Larger));
}

/// The Curve module's larger view keeps the bar's snap: over a Transport
/// in 3/4, its curve snaps across to 12 steps, as on the tile.
#[test]
fn the_larger_view_keeps_the_bars_snap() {
    let text = r#"Patch(version: 1, modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1", params: {"beats": 3.0}),
        PatchModule(id: 2, kind: "core.mod.curve@1"),
    ])"#;
    let mut ui = Ui::with_app(crate::tests::app_with_text(text));
    let _ = ui.redraw();
    ui.app_mut().open_larger(View::Canvas, 2, 0);
    let _ = ui.redraw();
    let tile = ui.app().session.larger.scene.module(2).expect("the tile");
    let WidgetViewKind::Curve(curve) = &tile.panel.widgets[0].kind else {
        panic!("the curve");
    };
    assert_eq!(curve.snap, [12, 16]);
    assert!(ui.app().view_has_focus(View::Larger) || ui.app().focus.as_ref() == Some(&body_id()));
}

/// A screen reader meets the curve in the dialog as on the tile: Enter
/// selects its first point, and the reader's focus is that point's slider,
/// inside the dialog's body.
#[test]
fn a_reader_meets_the_curve_inside_the_dialog() {
    let mut ui = opened();
    tap(&mut ui, Key::Enter);
    let tree = ui.a11y_tree();
    let focused = tree.focused();
    let id = focused.ui_id().expect("a focused node").clone();
    assert!(id.is_under(&body_id()) && id != body_id(), "{id:?}");
    assert_eq!(focused.role(), Role::Slider);
}

/// The menu's item that opens the larger view, on tile 1's menu.
fn open_larger_item() -> UiId {
    crate::menus::tile_id(1).with("open_larger")
}

/// True if the open menu has the item that opens the larger view.
fn menu_offers_larger(ui: &Ui) -> bool {
    ui.app()
        .menu_model()
        .is_some_and(|menu| menu.items.iter().any(|item| item.label == crate::menus::OPEN_LARGER))
}

/// With no function keys: Alt+Enter on the focused curve opens its menu,
/// whose "Open larger view" opens the view with the keys in it.
#[test]
fn the_curve_s_menu_opens_the_larger_view() {
    let mut ui = on_the_shape();
    let _ = ui.tap(Key::Enter, Modifiers::ALT);
    let _ = ui.redraw();
    assert_eq!(ui.app().input_owner(), InputOwner::TileMenu);
    assert!(menu_offers_larger(&ui));
    ui.a11y_action(&open_larger_item(), Action::Click);
    let _ = ui.redraw();
    let _ = ui.wake_after(std::time::Duration::from_millis(1));
    assert!(is_open(&ui));
    assert_eq!(ui.app().input_owner(), InputOwner::Larger);
    assert_eq!(ui.app().a11y.focus_in(View::Larger), Some(SHAPE));
}

/// Inside the larger view, a point's menu does not offer the view again.
#[test]
fn the_menu_inside_offers_no_larger_view() {
    let mut ui = opened();
    tap(&mut ui, Key::Enter);
    let _ = ui.tap(Key::Enter, Modifiers::ALT);
    let _ = ui.redraw();
    assert!(ui.app().menu_model().is_some());
    assert!(!menu_offers_larger(&ui));
}

/// A step grid opens a larger view too, named as a curve's is.
#[test]
fn a_step_grid_opens_as_a_pattern() {
    let mut ui = sequence(Pattern::empty());
    let grid = ui
        .app()
        .session
        .scene
        .module(1)
        .and_then(|tile| {
            tile.panel
                .widgets
                .iter()
                .position(|view| matches!(view.kind, WidgetViewKind::Grid(_)))
        })
        .expect("test.sequence has a step grid");
    ui.send(Message::OpenLarger { tile: 1, widget: grid });
    let _ = ui.redraw();
    let shown = ui.app().session.larger.shown.as_ref().expect("the view is open");
    let tile = ui.app().session.scene.module(1).expect("the tile");
    assert!(
        tile.panel.widgets[grid].label.is_empty(),
        "its lanes have names, so it has no caption"
    );
    assert_eq!(shown.title, format!("{}: Steps", tile.title), "its slot's label");
    assert_eq!(ui.app().input_owner(), InputOwner::Larger);
}

/// A click on the curve's expand mark opens the larger view, whose own
/// curve draws no mark.
#[test]
fn a_click_on_the_expand_mark_opens_it() {
    let mut ui = sequence(Pattern::empty());
    // Room for the whole tall tile, so its curve's mark is in the window.
    ui.resize(1600.0, 1400.0);
    ui.centre_on(1);
    let (module, widget) = SHAPE;
    let mark = {
        let app = ui.app();
        let tile = app.session.scene.module(module).expect("the tile is on the canvas");
        let rect = tile.widget_bounds(widget).expect("the curve has bounds");
        kudelma_canvas::CurveLayout::new(rect, &kudelma_style::DARK)
            .expand()
            .expect("a tile's curve has a mark")
            .center()
    };
    let at = ui.canvas().to_window(mark);
    let _ = ui.move_to(at);
    let _ = ui.press();
    let _ = ui.release();
    let _ = ui.redraw();
    let _ = ui.wake_after(std::time::Duration::from_millis(1));
    assert!(is_open(&ui));
    assert_eq!(ui.app().input_owner(), InputOwner::Larger);
    let inside = ui
        .app()
        .session
        .larger
        .scene
        .module(module)
        .expect("the larger view's tile");
    match &inside.panel.widgets[widget].kind {
        WidgetViewKind::Curve(curve) => assert!(!curve.expands),
        _ => panic!("the larger view shows the curve"),
    }
}

/// A screen reader meets the expand mark as a "Larger view" button inside
/// the curve's group, with the curve's name as the module has several, and its Click opens the view. The curve's
/// description says the keys that open it.
#[test]
fn a_reader_opens_the_larger_view_by_its_button() {
    let mut ui = sequence(Pattern::empty());
    let button = shape().with("expand");
    let tree = ui.a11y_tree();
    let node = tree.node_by_id(&button);
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.name(), Some("Larger view, Shape"));
    let group = tree.node_by_id(&shape());
    assert!(
        group
            .description()
            .is_some_and(|text| text.ends_with("opens a larger view."))
    );
    ui.a11y_action(&button, Action::Click);
    let _ = ui.redraw();
    let _ = ui.wake_after(std::time::Duration::from_millis(1));
    assert!(is_open(&ui));
}

/// The title is the module's name and the widget's caption, or the name
/// once when they match or there is no caption.
#[test]
fn the_title_names_the_module_and_the_caption_once() {
    assert_eq!(super::larger_title("LFO", "Shape"), "LFO: Shape");
    assert_eq!(super::larger_title("Curve", "Curve"), "Curve");
    assert_eq!(super::larger_title("Curve", "curve"), "Curve");
    assert_eq!(super::larger_title("Curve", ""), "Curve");
}

/// The readout under the curve says the selected point as a screen reader
/// says it, then a selected segment's bend, and nothing with no part
/// selected.
#[test]
fn the_readout_says_the_selected_part() {
    let mut ui = opened();
    let readout = |ui: &Ui| {
        let shown = ui.app().session.larger.shown.as_ref().expect("open");
        ui.app().larger_readout(shown)
    };
    assert_eq!(readout(&ui), "");
    tap(&mut ui, Key::Enter);
    let said = readout(&ui);
    assert!(said.starts_with("Point 1 of "), "{said}");
    let tree = ui.a11y_tree();
    let focused = tree.focused();
    let value = focused.value().map(str::to_owned).unwrap_or_default();
    assert!(said.contains(&value) || value.is_empty(), "{said} / {value}");
    tap(&mut ui, Key::Right);
    let said = readout(&ui);
    assert!(said.starts_with("Segment 1 of ") && said.contains("bend"), "{said}");
}

/// In the larger view the curve draws its quarter grid and has room for
/// its values: it sits right of them, under the row of its word up, and
/// has no caption.
#[test]
fn the_larger_curve_has_its_quarters_and_room_for_its_values() {
    let ui = opened();
    let tile = ui.app().session.larger.scene.module(SHAPE.0).expect("the tile");
    let view = &tile.panel.widgets[SHAPE.1];
    match &view.kind {
        WidgetViewKind::Curve(curve) => assert!(curve.quarters && !curve.expands),
        _ => panic!("the curve"),
    }
    assert_eq!((view.x, view.y), (1 + kudelma_canvas::AXIS_UNITS, 3));
    assert!(view.label.is_empty());
}
