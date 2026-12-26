use super::*;
use crate::WidgetValue;
use crate::input::tests::{module, widget};
use crate::scene::PanelView;

/// A still image with `open` on a focused select list starts with its
/// list open at the current choice, and on another control opens nothing
/// (`kudelma-app --module-sheet`).
#[test]
fn a_still_opens_a_focused_select_list() {
    let mut view = module(1, 0.0);
    view.panel = PanelView {
        width: 12,
        height: 2,
        widgets: vec![
            widget(
                WidgetViewKind::Select {
                    icons: Vec::new(),
                    held: &[],
                    name: crate::NameSide::Above,
                    app: None,
                    options: vec!["ADSR".into(), "AD".into()],
                },
                0,
            ),
            widget(WidgetViewKind::TOGGLE, 6),
        ],
        ..PanelView::default()
    };
    let scene = Scene::new(vec![view], Vec::new());
    let none = BTreeSet::new();
    let still = |widget| Still {
        focus: Some((1, widget)),
        open: true,
        ..Still::default()
    };
    let canvas = CanvasModel::new(&scene, &none);
    let state = canvas.still_state(still(0), Instant::now());
    assert_eq!(state.focus.popup().map(|popup| popup.highlight), Some(0));
    let state = canvas.still_state(still(1), Instant::now());
    assert!(state.focus.popup().is_none(), "a toggle has no list");
    // On a later choice, every row the canvas has room for shows.
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            position: 1.0,
            ..WidgetValue::default()
        },
    );
    let still = Still {
        size: Size::new(400.0, 300.0),
        ..still(0)
    };
    let state = canvas.values(&values).still_state(still, Instant::now());
    let popup = state.focus.popup().expect("the open list");
    assert_eq!((popup.highlight, popup.scroll), (1, 0));
}
