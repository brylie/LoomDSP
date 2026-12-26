//! The port row's meter: its place, its bars, and its clip light
//! (module-faces.md, The meter in a port row).

use super::*;
use crate::scene::{HoverText, PanelView, PortShape, PortView, WidgetView, WidgetViewKind};

/// A port of a tile.
fn port() -> PortView {
    PortView {
        label: "In".into(),
        hover: HoverText::default(),
        signal: kudelma_style::SignalRole::Audio,
        shape: PortShape::Circle,
        badge: 0,
        follows_transport: None,
        unused: false,
    }
}

/// A tile with one port, on side `output`, and a meter in its row.
fn tile(output: bool, width: u8) -> ModuleView {
    let ports = |has: bool| if has { vec![port()] } else { Vec::new() };
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: 1,
        title: "Audio".into(),
        hover: HoverText::default(),
        icon: None,
        choice_icon: None,
        position: Point::new(100.0, 60.0),
        inputs: ports(!output),
        outputs: ports(output),
        panel: PanelView {
            width,
            height: if width > 0 { 3 } else { 0 },
            widgets: vec![WidgetView {
                takes_modulation: false,
                level: false,
                joined: None,
                kind: WidgetViewKind::PortMeter { output, port: 0 },
                x: 0,
                y: 0,
                label: String::new(),
                hover: HoverText::default(),
                hidden: false,
                exposed: false,
                inert: false,
                unused: None,
                given_size: Some((0, 0)),
            }],
            ..PanelView::default()
        },
    }
}

/// The meter with `value` in a row at the origin.
fn drawn(value: &WidgetValue) -> Vec<Shape> {
    let rect = Rect::new(Point::ORIGIN, Size::new(width(&DARK), ROW));
    shapes(rect, Some(value), &DARK)
}

/// A shape's place.
fn place(shape: &Shape) -> Rect {
    let [x, y, width, height] = shape.rect();
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// The bars, by their colour, left first.
fn bars(value: &WidgetValue) -> Vec<Rect> {
    let colour = kudelma_ui::paint::packed(DARK.slot_meter());
    drawn(value)
        .iter()
        .filter(|shape| shape.fill() == colour)
        .map(place)
        .collect()
}

/// The meter stands 12 px from the tile's edge, in the half of the row with
/// no port, clear of the port's row, and has one size on both modules.
#[test]
fn the_meter_keeps_clear_of_the_ports_half() {
    let (out, input) = (tile(false, 0), tile(true, 14));
    let on_out = out.widget_bounds(0).unwrap();
    let on_in = input.widget_bounds(0).unwrap();
    assert_eq!(on_out.size(), on_in.size());
    assert_eq!(on_out.x + on_out.width, out.bounds().x + out.width() - 12.0);
    assert_eq!(on_in.x, input.bounds().x + 12.0);
    for (tile, meter, output) in [(&out, on_out, false), (&input, on_in, true)] {
        let row = tile.port_row(output, 0);
        assert!(
            meter.x >= row.x + row.width || meter.x + meter.width <= row.x,
            "{meter:?} meets {row:?}"
        );
        assert_eq!((meter.y, meter.height), (row.y, row.height));
    }
}

/// A meter in a port row leaves its tile's size and its ports as they were.
#[test]
fn the_meter_changes_no_size_and_no_port() {
    for (output, width) in [(false, 0), (true, 14)] {
        let with = tile(output, width);
        let mut without = with.clone();
        without.panel.widgets.clear();
        assert_eq!(with.bounds(), without.bounds());
        assert_eq!(with.port_row(output, 0), without.port_row(output, 0));
        assert!(!with.is_growable());
    }
}

/// Both bars are always there: a mono reading moves them alike, and a
/// stereo one moves each on its own.
#[test]
fn a_mono_reading_moves_both_bars_alike() {
    let mono = WidgetValue {
        position: 0.5,
        peak: 0.6,
        ..WidgetValue::default()
    };
    let alike = bars(&mono);
    assert_eq!(alike.len(), 2);
    assert_eq!(alike[0].width, alike[1].width);
    assert!((alike[0].width - 37.5).abs() < 0.01, "half of 75: {}", alike[0].width);
    let stereo = WidgetValue {
        right: Some((0.25, 0.3)),
        ..mono
    };
    let apart = bars(&stereo);
    assert!(apart[1].width < apart[0].width, "{apart:?}");
    assert!(apart[0].y < apart[1].y, "left over right");
}

/// With no signal there is the empty well and the light, and nothing else.
#[test]
fn no_signal_draws_an_empty_well() {
    assert_eq!(drawn(&WidgetValue::default()).len(), 2);
}

/// The clip light is a filled square once lit, so its shape says it too.
#[test]
fn a_lit_light_is_a_filled_square() {
    let lit = drawn(&WidgetValue {
        clip: true,
        ..WidgetValue::default()
    });
    let warning = kudelma_ui::paint::packed(DARK.roles.warning);
    let square = lit.iter().find(|shape| shape.fill() == warning).expect("a square");
    assert_eq!(place(square).width, DARK.canvas.controls.clip_lit);
    let well = place(&lit[0]);
    assert!(place(square).x >= well.x + well.width + 6.0 - 0.01, "after the well");
}

/// A press at the meter's end finds its light, over a target of 24 px, and a
/// press on the bars finds only the meter.
#[test]
fn the_light_is_an_easy_target() {
    let tile = tile(false, 0);
    let rect = tile.widget_bounds(0).unwrap();
    let end = rect.x + rect.width;
    let at = |x: f32| Point::new(x, rect.center_y());
    assert_eq!(tile.clip_light_at(at(end - 1.0)), Some(0));
    assert_eq!(tile.clip_light_at(at(end - 23.0)), Some(0));
    assert_eq!(tile.clip_light_at(at(rect.x + 10.0)), None);
    assert_eq!(tile.clip_meter_at(at(rect.x + 10.0)), Some(0));
}
