//! What a two-way box tells the pointer (panel-widgets.md, Two-way box).

use super::*;

/// A two-way box's hover text says what a click does as its value line,
/// "Seconds. Click for Notes.", and the other way round on its second
/// choice (panel-widgets.md, Two-way box).
#[test]
fn a_two_way_box_says_what_a_click_does_in_its_hover_text() {
    let mut view = module(1, 0.0);
    view.panel = PanelView {
        width: 6,
        height: 3,
        widgets: vec![widget(
            WidgetViewKind::TwoWay {
                options: vec!["Seconds".into(), "Notes".into()],
                icons: Vec::new(),
                name: crate::NameSide::Above,
            },
            0,
        )],
        ..PanelView::default()
    };
    let scene = Scene::new(vec![view], Vec::new());
    let none = BTreeSet::new();
    for (position, says) in [(0.0, "Seconds. Click for Notes."), (1.0, "Notes. Click for Seconds.")] {
        let mut values = PanelValues::new();
        values.set(
            1,
            0,
            crate::WidgetValue {
                position,
                ..crate::WidgetValue::default()
            },
        );
        let canvas = CanvasModel::new(&scene, &none).values(&values);
        let (_, _, value, _) = canvas
            .hover_content(&CanvasInput::default(), HoverTarget::Control(1, 0))
            .unwrap();
        assert_eq!(value.as_deref(), Some(says));
    }
}
