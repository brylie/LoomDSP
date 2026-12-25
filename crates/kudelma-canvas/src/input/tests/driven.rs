//! Tests of a toggle that a cable decides over (panel-widgets.md, A toggle a
//! cable drives).

use super::*;

/// A tile whose only moving part is a toggle a cable decides over is
/// reported while it is on screen, so the app watches the state it shows
/// (panel-widgets.md, A toggle a cable drives).
#[test]
fn a_tile_with_a_driven_toggle_is_reported() {
    let selected = BTreeSet::new();
    let reported = |scene: Scene| {
        let canvas = CanvasModel::new(&scene, &selected);
        drive(&canvas, &mut CanvasInput::default(), &Event::Redraw, Point::ORIGIN)
            .into_iter()
            .find_map(|event| match event {
                CanvasEvent::VisibleDisplays(tiles) => Some(tiles),
                _ => None,
            })
    };
    let scene = || Scene::new(vec![module(1, 0.0)], Vec::new());
    assert_eq!(reported(scene()), Some(Vec::new()));
    assert_eq!(reported(scene().with_driven_tiles([1])), Some(vec![1]));
}

/// A toggle a cable decides over takes no press, from the pointer or a key,
/// and stays a focus stop (panel-widgets.md, A toggle a cable drives).
#[test]
fn a_driven_toggle_takes_no_press() {
    let mut tile = module(1, 0.0);
    tile.panel = panel();
    let at = tile.widget_bounds(2).unwrap().center();
    let scene = Scene::new(vec![tile], Vec::new());
    let selected = BTreeSet::from([1]);
    let events = |driven: Option<String>| {
        let mut values = PanelValues::new();
        values.set(
            1,
            2,
            WidgetValue {
                driven,
                ..WidgetValue::default()
            },
        );
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let mut state = CanvasInput::default();
        let mut events = drive(&canvas, &mut state, &click(PointerButton::Left), at);
        events.extend(drive(
            &canvas,
            &mut state,
            &Event::Pointer(PointerEvent::Released(PointerButton::Left)),
            at,
        ));
        state.focus.set(1, 2, true);
        for key in [Key::Space, Key::Enter] {
            events.extend(drive(&canvas, &mut state, &key_event(key, true), at));
        }
        assert_eq!(state.focus.control(), Some((1, 2)), "it keeps the focus");
        events
            .iter()
            .filter(|event| matches!(event, CanvasEvent::SetControl { .. } | CanvasEvent::ToggleRun))
            .count()
    };
    assert_eq!(events(None), 3, "a click and two keys");
    assert_eq!(events(Some("Set by the cable in Mute gate".into())), 0);
}
