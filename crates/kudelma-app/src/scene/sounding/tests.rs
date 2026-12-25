//! Tests for the levels a bars grid's marks show.

use super::*;

/// A function that halves every level but the first by `params[0]`.
fn halved(params: &[f32], step: usize, gain: f32) -> f32 {
    if step == 0 { gain } else { gain * params[0] }
}

/// No marks while each bar sounds as drawn, and all of them once one does
/// not, or once one is over full.
#[test]
fn marks_show_only_while_a_level_differs() {
    assert_eq!(levels(halved, &[1.0], &[1.0, 0.5]), None);
    assert_eq!(levels(halved, &[0.5], &[1.0, 0.5]), Some(vec![1.0, 0.25]));
    assert_eq!(levels(halved, &[1.5], &[1.0, 1.0]), Some(vec![1.0, 1.5]));
    assert_eq!(levels(halved, &[0.5], &[1.0]), None, "only the first is in use");
}
