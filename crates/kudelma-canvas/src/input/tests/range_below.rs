//! Tests that a range named below is hit where it is drawn.

use super::*;

/// A range named below draws its track level with the dials, and the pointer finds
/// each handle where it is drawn there (panel-widgets.md, Range).
#[test]
fn a_range_named_below_is_hit_where_it_is_drawn() {
    let kind = WidgetViewKind::Range {
        vertical: false,
        name: crate::scene::NameSide::Below,
        parts: Box::default(),
    };
    let mut range = module(1, 0.0);
    range.panel = PanelView {
        width: 6,
        height: 3,
        widgets: vec![widget(kind.clone(), 0)],
        ..PanelView::default()
    };
    let scene = Scene::new(vec![range], Vec::new());
    let mut values = PanelValues::new();
    let second = Some(crate::controls::PartValue {
        position: 0.9,
        ..Default::default()
    });
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.1,
            second,
            ..WidgetValue::default()
        },
    );
    let none = BTreeSet::new();
    let canvas = CanvasModel::new(&scene, &none).values(&values);
    let at = |point: Point| CanvasInput {
        hover: Some(scene.hit(point, 8.0)),
        cursor: Some(point),
        ..CanvasInput::default()
    };
    let rect = crate::controls::range_cell(
        &kind,
        scene.module(1).unwrap().widget_bounds(0).unwrap(),
        &kudelma_style::DARK,
    );
    let [low, high] = [0.1, 0.9].map(|t| crate::controls::range_point(rect, false, t, &kudelma_style::DARK));
    assert_eq!(canvas.hover_target(&at(low)), Some(HoverTarget::Control(1, 0)));
    assert_eq!(canvas.hover_target(&at(high)), Some(HoverTarget::Second(1, 0)));
}
