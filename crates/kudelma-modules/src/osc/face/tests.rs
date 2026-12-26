//! Tests for the Oscillator's Waveform face.

use super::{OSCILLATOR_FACE, shape_cycle, width_handle};
use crate::osc::OSCILLATOR;
use kudelma_core::{FaceDraw, param_index};

/// The Oscillator's parameters at their defaults, with Shape at `shape` and
/// Width at `width`.
fn params(shape: f32, width: f32) -> Vec<f32> {
    let mut params: Vec<f32> = OSCILLATOR.params.iter().map(|spec| spec.default).collect();
    params[param_index!(OSCILLATOR, "shape")] = shape;
    params[param_index!(OSCILLATOR, "width")] = width;
    params
}

/// The face draws the wave each shape plays: the sine peaks at a quarter,
/// the triangle too, and the saw rises from -1 to 1. With no parameters it
/// draws the default, the sine.
#[test]
fn the_face_draws_each_shape() {
    let (sine, triangle, saw) = (params(0.0, 0.5), params(1.0, 0.5), params(2.0, 0.5));
    assert!((shape_cycle(&sine, &[], 0.25) - 1.0).abs() < 1e-6);
    assert!((shape_cycle(&sine, &[], 0.125) - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
    assert_eq!(shape_cycle(&[], &[], 0.125), shape_cycle(&sine, &[], 0.125));
    assert!((shape_cycle(&triangle, &[], 0.25) - 1.0).abs() < 1e-6);
    assert!((shape_cycle(&triangle, &[], 0.125) - 0.5).abs() < 1e-6);
    assert!((shape_cycle(&triangle, &[], 0.75) + 1.0).abs() < 1e-6);
    assert!((shape_cycle(&saw, &[], 0.0) + 1.0).abs() < 1e-6);
    assert!((shape_cycle(&saw, &[], 1.0) - 1.0).abs() < 1e-6);
}

/// The pulse is high up to its width and low after, and the Width handle
/// stands on its falling edge.
#[test]
fn the_pulse_follows_its_width() {
    let pulse = params(3.0, 0.25);
    assert_eq!(shape_cycle(&pulse, &[], 0.2), 1.0);
    assert_eq!(shape_cycle(&pulse, &[], 0.3), -1.0);
    assert_eq!(width_handle(&pulse, 0), [0.25, 0.0]);
    // A width past the engine's limit draws where the engine plays it.
    assert_eq!(width_handle(&params(3.0, 1.0), 0), [0.99, 0.0]);
}

/// The face names its voices' notes, and follows no moving phase: the wave
/// stands still.
#[test]
fn the_face_shows_notes_and_stands_still() {
    let FaceDraw::Waveform(draw) = OSCILLATOR_FACE.draws else {
        panic!("not a waveform face");
    };
    assert_eq!(draw.notes, Some("note"));
    assert_eq!(draw.phase, None);
    assert!(draw.capture.is_none());
}
