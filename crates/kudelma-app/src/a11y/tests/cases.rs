//! Growing Pattern's rule squares in the app: what a screen reader meets,
//! what a click does to the rule, and learn mode (panel-widgets.md, Rule
//! squares).

use super::{reader, request, widget_id};
use crate::Message;
use crate::a11y::tree::{Piece, piece_id};
use crate::pane::tests::value;
use crate::ui_test::Ui;
use accesskit::{Action, Role, Toggled};
use kudelma_canvas::WidgetViewKind;
use kudelma_modules::gate::AUTOMATON;
use kudelma_ui_core::{Key, Modifiers, Point};

/// The module's ID, and the squares' place on its panel.
const AT: (u32, usize) = (crate::module_view::MODULE, 0);

/// Growing Pattern alone on a patch, drawn, on rule 30.
fn growing() -> Ui {
    let patch = crate::module_view::hollow(&AUTOMATON);
    let app = crate::module_sheet::open(patch, crate::preferences::ReducedMotion::Off).expect("the module opens");
    let mut ui = Ui::with_app(app);
    ui.centre_on(AT.0);
    let _ = ui.redraw();
    assert_eq!(value(&ui, AT.0, "rule"), 30.0);
    ui
}

/// The middle of the square at `place`, in the window.
fn point(ui: &mut Ui, place: usize) -> Point {
    let rect = (ui.app().session.scene.module(AT.0))
        .and_then(|m| m.widget_bounds(AT.1))
        .expect("the squares are drawn");
    let square = kudelma_canvas::case_square(rect, place, crate::canvas::canvas_style());
    ui.canvas().to_window(square.center())
}

/// The squares are a toolbar of toggle buttons. A screen reader's click
/// flips one; its name stays, and its state and description change.
#[test]
fn the_squares_are_a_toolbar_of_toggle_buttons() {
    let mut ui = growing();
    let squares = widget_id(ui.app(), AT.0, AT.1);
    let id = |place| piece_id(&squares, &WidgetViewKind::Cases, Piece::Key(place));
    let tree = ui.a11y_tree();
    let toolbar = tree.node_by_id(&squares);
    assert_eq!(toolbar.role(), Role::Toolbar);
    assert_eq!(toolbar.name(), Some("Rule 30, 8 cases"));
    let names: Vec<_> = toolbar
        .children()
        .iter()
        .map(|child| child.name().map(str::to_owned))
        .collect();
    assert_eq!(names.len(), 8, "one button per case: {names:?}");
    let first = tree.node_by_id(&id(0));
    assert_eq!(first.role(), Role::Button);
    assert_eq!(first.name(), Some("Left live, step live, right live"));
    assert_eq!(first.description(), Some("Gives an empty step"));
    assert_eq!(first.toggled(), Some(Toggled::False));

    let node = first.node_id();
    let _ = reader(&mut ui, request(Action::Click, node, None));
    assert_eq!(value(&ui, AT.0, "rule"), 158.0, "case 7 is worth 128");
    let tree = ui.a11y_tree();
    let first = tree.node_by_id(&id(0));
    assert_eq!(first.name(), Some("Left live, step live, right live"));
    assert_eq!(first.description(), Some("Gives a live step"));
    assert_eq!(first.toggled(), Some(Toggled::True));
}

/// A click flips the square under it at the release, as one undo step.
#[test]
fn a_click_flips_a_case_as_one_undo_step() {
    let mut ui = growing();
    let last = point(&mut ui, 7);
    ui.move_to(last);
    assert_eq!(ui.app().alerts.status(), kudelma_canvas::CASE_HINT);
    ui.press();
    let _ = ui.redraw();
    assert_eq!(value(&ui, AT.0, "rule"), 30.0, "a press alone flips nothing");
    ui.release();
    let _ = ui.redraw();
    assert_eq!(value(&ui, AT.0, "rule"), 31.0);
    ui.send(Message::Undo);
    let _ = ui.redraw();
    assert_eq!(value(&ui, AT.0, "rule"), 30.0);
}

/// In learn mode a click, Space, and Enter on a square arm the rule and
/// flip nothing.
#[test]
fn in_learn_mode_a_square_arms_the_rule() {
    let armed = |ui: &Ui| ui.app().session.learn.armed().map(|armed| armed.param);
    let mut ui = growing();
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    let first = point(&mut ui, 0);
    ui.move_to(first);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    let rule = Some((AT.0, kudelma_core::param!(AUTOMATON, "rule").index()));
    assert_eq!(armed(&ui), rule, "a click arms the rule");
    for key in [Key::Space, Key::Enter] {
        ui.send(Message::Learn(crate::learn::Message::Toggle));
        ui.send(Message::Learn(crate::learn::Message::Toggle));
        assert_eq!(armed(&ui), None, "learn starts again with nothing armed");
        let _ = ui.tap(key, Modifiers::NONE);
        let _ = ui.redraw();
        assert_eq!(armed(&ui), rule, "{key:?} arms it");
    }
    assert_eq!(value(&ui, AT.0, "rule"), 30.0, "nothing flips");
}
