//! Tests for the shared panel layout: a meter's fill by what it shows, a
//! symbol's well inside its cell, a range named below its track, and a row
//! half a unit right.

use super::*;
use crate::controls::meter::{level_of_db, meter_colour};

/// A meter's bar is light on below -12 dB, its middle zone's own colour
/// up to -3 dB, and the warning red above. The middle zone is a level, not
/// an edit, so it reads `canvas.meter_mid`, which a restyle can set apart
/// from the editable value's orange (visual-system.md, Status messages).
#[test]
fn meter_colours_follow_the_decibel_zones() {
    let style = kudelma_style::DARK;
    assert_eq!(meter_colour(level_of_db(-30.0), &style), style.roles.light_on);
    assert_eq!(meter_colour(level_of_db(-6.0), &style), style.canvas.meter_mid);
    assert_eq!(meter_colour(level_of_db(-1.0), &style), style.roles.warning);
    let mut apart = style.clone();
    apart.canvas.meter_mid = style.roles.light_on;
    assert_eq!(meter_colour(level_of_db(-6.0), &apart), style.roles.light_on);
    assert_eq!(apart.roles.value, style.roles.value, "the value's orange stays");
}

/// The fills of every shape a meter at 0.9 draws.
fn meter_fills(zero: f32, clips: bool) -> Vec<[f32; 4]> {
    let style = kudelma_style::DARK;
    let scene = scene_with(vec![(
        WidgetViewKind::Meter {
            zero,
            clips,
            strip: false,
        },
        3,
    )]);
    let mut values = PanelValues::new();
    values.set(
        1,
        0,
        WidgetValue {
            position: 0.9,
            ..WidgetValue::default()
        },
    );
    let geometry = ControlGeometry::build(&scene, &values, crate::Steps::default(), &style);
    geometry.shapes.iter().map(Shape::fill).collect()
}

/// A meter on a display value is not a level, such as a dynamics module's
/// gain reduction, so its bar takes the one neutral fill with no zones, from
/// zero or from the bottom: a deep reduction is normal work, and red means
/// a fault (panel-widgets.md, Meter on a display value).
#[test]
fn a_meter_on_a_display_value_takes_the_neutral_fill() {
    let style = kudelma_style::DARK;
    for zero in [0.0, 0.5] {
        let fills = meter_fills(zero, false);
        assert!(fills.contains(&packed(style.meter_neutral())), "{zero}");
        assert!(!fills.contains(&packed(style.roles.warning)), "no red at {zero}");
    }
}

/// A meter on an output shows a level, so near full scale it is red.
#[test]
fn a_meter_on_an_output_keeps_its_zones() {
    let fills = meter_fills(0.0, true);
    assert!(fills.contains(&packed(meter_colour(0.9, &kudelma_style::DARK))));
}

/// The neutral fill reads as a mark on the meter's slot, at 3:1 or more
/// (WCAG 2.2, SC 1.4.11).
#[test]
fn the_neutral_fill_reads_on_the_slot() {
    let style = kudelma_style::DARK;
    let ratio = kudelma_style::measure::contrast_ratio(style.meter_neutral(), style.surfaces.slot);
    assert!(ratio >= 3.0, "{ratio}");
}

/// A symbol with its value.
fn symbol() -> WidgetViewKind {
    WidgetViewKind::Number {
        steps: 0,
        key_step: 0.0,
        symbol: Some(crate::scene::SymbolLines { rest: &[], lit: &[] }),
        name: NameSide::Above,
    }
}

/// A row of symbols shares one well, which stands inside its cells at the
/// top as at the sides, so it never touches a face above it (panel-widgets.md,
/// Number, A symbol).
#[test]
fn a_symbols_well_stands_inside_its_cell_at_the_top() {
    let scene = scene_with(vec![(symbol(), 0), (symbol(), 3)]);
    let module = scene.module(1).expect("the tile");
    let (first, second) = (module.widget_bounds(0).unwrap(), module.widget_bounds(1).unwrap());
    let well = symbol_well(module, 0).expect("the well");
    let side = kudelma_style::DARK.canvas.controls.box_inset[0];
    assert_eq!(well.y, first.y + side, "inset at the top");
    assert_eq!(well.x, first.x + side, "inset at the side");
    assert_eq!(
        well.x + well.width,
        second.x + second.width - side,
        "one well for the row"
    );
    assert_eq!(well.y + well.height, first.y + first.height, "to the foot of the cell");
}

/// A horizontal range.
fn range(name: NameSide) -> WidgetViewKind {
    WidgetViewKind::Range {
        vertical: false,
        name,
        parts: Box::default(),
    }
}

/// A horizontal range named below, in a row of dials, draws its track level
/// with a knob's centre on the same row, so its name has the bottom row,
/// level with the dials' names (panel-widgets.md, Range).
#[test]
fn a_range_named_below_lines_its_track_up_with_the_dials() {
    let style = &kudelma_style::DARK;
    let cell = Rect::new(Point::new(40.0, 20.0), Size::new(6.0 * GRID, 3.0 * GRID));
    let below = range_track(range_cell(&range(NameSide::Below), cell, style), false, style);
    let knob = knob_centre(Rect::new(cell.position(), Size::new(3.0 * GRID, 3.0 * GRID)), style);
    assert!(
        (below.center_y() - knob.y).abs() < 0.01,
        "{} against {}",
        below.center_y(),
        knob.y
    );
    assert!(
        below.y >= cell.y && below.y + below.height <= cell.y + 2.0 * GRID,
        "clear of the name's row"
    );
    let vertical = WidgetViewKind::Range {
        vertical: true,
        name: NameSide::Below,
        parts: Box::default(),
    };
    assert_eq!(
        range_cell(&vertical, cell, style),
        cell,
        "a vertical range keeps its cell"
    );
}

/// Four 3-unit boxes on a 15-unit panel stand half a unit right on a row the
/// panel moves, so the row centres, and a row it does not move stays on the
/// grid (panels.md, Half a unit).
#[test]
fn a_half_row_stands_half_a_unit_right() {
    let boxes: Vec<_> = [1, 4, 7, 10]
        .map(|x| {
            (
                WidgetViewKind::Number {
                    steps: 0,
                    key_step: 0.0,
                    symbol: None,
                    name: NameSide::Above,
                },
                x,
            )
        })
        .into();
    let mut module = scene_with(boxes).module(1).unwrap().clone();
    module.panel.width = 15;
    let plain = Scene::new(vec![module.clone()], Vec::new());
    module.panel.half_right = vec![0];
    let half = Scene::new(vec![module], Vec::new());
    let (plain, half) = (plain.module(1).unwrap(), half.module(1).unwrap());
    for index in 0..4 {
        let (a, b) = (plain.widget_bounds(index).unwrap(), half.widget_bounds(index).unwrap());
        assert_eq!(b.x - a.x, GRID * 0.5, "box {index}");
        assert_eq!(b.y, a.y);
    }
}

/// In a port row, a modulated number's bar and the line at its value now
/// stand clear below its text, and inside the row (panels.md, Beside an
/// input).
#[test]
fn a_reach_bar_in_a_port_row_is_clear_of_the_text() {
    let style = &kudelma_style::DARK;
    let kind = WidgetViewKind::Number {
        key_step: 0.0,
        steps: 0,
        symbol: None,
        name: NameSide::InPortRow(1),
    };
    let row = Rect::new(Point::ORIGIN, Size::new(240.0, crate::ROW));
    let mark = ModulationMark::Range { low: 0.2, high: 0.8 };
    let shapes = reach_marks(&kind, row, mark, Some(0.5), style);
    assert_eq!(shapes.len(), 2, "the bar and the line");
    // No unit in a row has a descender, so the text ends at its baseline:
    // half a capital's height, 0.73 em, below the middle.
    let baseline = row.center_y() + 0.73 * 0.5 * crate::tile_text::LABEL_SIZE;
    for shape in shapes {
        let [_, top, _, height] = shape.rect();
        assert!(top > baseline, "from {top}, with the text down to {baseline}");
        assert!(top + height <= row.height, "down to {}", top + height);
    }
}
