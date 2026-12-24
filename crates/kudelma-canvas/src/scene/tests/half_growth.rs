//! A meter's growth on a row the panel moves half a unit right.

use super::*;

/// A meter on a row moved half a unit right reaches half a column further,
/// so a toggle below it that starts at its unmoved right edge is in its way:
/// the meter does not grow down over it (panels.md, Half a unit).
#[test]
fn a_half_unit_meter_does_not_grow_over_a_widget_below_its_edge() {
    let widget = |kind, x, y| WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x,
        y,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    };
    let meter = WidgetViewKind::Meter {
        zero: 0.0,
        clips: false,
        strip: false,
    };
    let mut m = module(1, 0.0, 0.0);
    m.panel = PanelView {
        width: 9,
        height: 9,
        widgets: vec![widget(meter, 0, 0), widget(WidgetViewKind::TOGGLE, 3, 6)],
        half_right: vec![0],
        ..PanelView::default()
    };
    let before = m.widget_bounds(0).unwrap();
    let toggle = m.widget_bounds(1).unwrap();
    m.size = Some((40, 40));
    let grown = m.widget_bounds(0).unwrap();
    assert_eq!(grown.height, before.height, "the toggle is below its moved edge");
    assert!(grown.intersection(toggle).is_none());
}
