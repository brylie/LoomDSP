//! Tests for half-unit placement: the panel check measures a row half a unit
//! right exactly, in half units (panels.md, Half a unit).

use crate::descriptor::fixtures::param;
use crate::{ModuleDescriptor, ModuleRole, Panel, ParamSpec, Widget};

/// Four parameters, one for each box of a row.
static PARAMS: [ParamSpec; 4] = [
    param("a", 0.0, 1.0, 0.5, ""),
    param("b", 0.0, 1.0, 0.5, ""),
    param("c", 0.0, 1.0, 0.5, ""),
    param("d", 0.0, 1.0, 0.5, ""),
];

/// A descriptor with `panel` and the four parameters.
fn with(panel: Panel) -> ModuleDescriptor {
    ModuleDescriptor {
        id: "test.half",
        version: 1,
        name: "Half",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[],
        outputs: &[],
        params: &PARAMS,
        role: ModuleRole::UnitDelay,
        panel,
        displays: &[],
        data: &[],
        roles: &[],
    }
}

/// Four 3-unit boxes on a 15-unit panel leave a margin of 3: with the row
/// half a unit right, each side has 1.5 units, and the row fits.
#[test]
fn four_boxes_centre_on_fifteen_units() {
    static ROW: [Widget; 4] = [
        Widget::number(1, 0, "a").wide(3),
        Widget::number(4, 0, "b").wide(3),
        Widget::number(7, 0, "c").wide(3),
        Widget::number(10, 0, "d").wide(3),
    ];
    let panel = Panel::new(15, 3, &ROW).half_right(&[0]);
    assert_eq!(with(panel).check_panel(), Ok(()));
    let starts: Vec<u16> = ROW.iter().map(|w| panel.half_column(w)).collect();
    assert_eq!(starts, [3, 9, 15, 21], "half units from the left");
    let right = 2 * 15 - (starts[3] + 2 * 3);
    assert_eq!(starts[0], right, "the margins match");
}

/// A row half a unit right needs half a unit more room at its end.
#[test]
fn a_half_row_past_the_end_is_outside_the_panel() {
    static ROW: [Widget; 1] = [Widget::number(12, 0, "a").wide(3)];
    let whole = Panel::new(15, 3, &ROW);
    assert_eq!(with(whole).check_panel(), Ok(()));
    let error = with(whole.half_right(&[0])).check_panel().unwrap_err();
    assert!(error.contains("outside the panel"), "{error}");
}

/// A box half a unit right reaches into the next column, so it overlaps a
/// widget that starts there on a whole column, where it would not otherwise.
#[test]
fn a_half_row_overlaps_by_its_half_unit() {
    static WIDGETS: [Widget; 2] = [Widget::number(3, 0, "a").wide(3), Widget::number(0, 1, "b").wide(3)];
    let whole = Panel::new(9, 4, &WIDGETS);
    assert_eq!(with(whole).check_panel(), Ok(()));
    let error = with(whole.half_right(&[1])).check_panel().unwrap_err();
    assert!(error.contains("overlaps"), "{error}");
}
