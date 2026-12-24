use super::*;

/// Things go left to right and wrap at 12 units, each row as tall as its
/// tallest thing.
#[test]
fn rows_wrap_at_the_flow_width() {
    let places = flow_places(&[(3, 3), (6, 2), (3, 6), (5, 2)]);
    assert_eq!(places, [(0, 0), (3, 0), (9, 0), (0, 6)]);
}

/// What would be too tall for a tile wraps at a wider width, and what fits at
/// no width ends where a tile does.
#[test]
fn a_tall_flow_is_made_wider() {
    let knobs = flow_places(&[(3, 3); 341]);
    assert_eq!(knobs.len(), 341);
    assert_eq!(knobs[7], (21, 0), "eight in a row");
    let many = flow_places(&[(3, 3); 10_000]);
    assert_eq!(many.len(), 84 * 85);
    assert_eq!(many.last(), Some(&(249, 252)));
}

/// Nothing has no place.
#[test]
fn nothing_flows_nowhere() {
    assert_eq!(flow_places(&[]), []);
}
