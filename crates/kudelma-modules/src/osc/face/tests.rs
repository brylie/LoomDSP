//! Tests for the oscillators' Waveform faces.

use super::{
    PULSE_FACE, SAW_FACE, SINE_FACE, TRIANGLE_FACE, pulse_cycle, pulse_handle, saw_cycle, sine_cycle, triangle_cycle,
};
use kudelma_core::FaceDraw;

/// Each face draws the wave its module plays: the sine peaks at a quarter,
/// the triangle too, and the saw rises from -1 to 1.
#[test]
fn the_faces_draw_their_waves() {
    assert!((sine_cycle(&[], 0.25) - 1.0).abs() < 1e-6);
    assert!((triangle_cycle(&[], 0.25) - 1.0).abs() < 1e-6);
    assert!((triangle_cycle(&[], 0.75) + 1.0).abs() < 1e-6);
    assert!((saw_cycle(&[], 0.0) + 1.0).abs() < 1e-6);
    assert!((saw_cycle(&[], 1.0) - 1.0).abs() < 1e-6);
}

/// The pulse is high up to its width and low after, and the Width handle
/// stands on its falling edge.
#[test]
fn the_pulse_follows_its_width() {
    let params = [0.0, 0.0, 0.25];
    assert_eq!(pulse_cycle(&params, 0.2), 1.0);
    assert_eq!(pulse_cycle(&params, 0.3), -1.0);
    assert_eq!(pulse_handle(&params, 0), [0.25, 0.0]);
    // A width past the engine's limit draws where the engine plays it.
    assert_eq!(pulse_handle(&[0.0, 0.0, 1.0], 0), [0.99, 0.0]);
}

/// Every oscillator face names its voices' notes, and none follows a
/// moving phase: the wave stands still.
#[test]
fn the_faces_show_notes_and_stand_still() {
    for face in [&SINE_FACE, &SAW_FACE, &TRIANGLE_FACE, &PULSE_FACE] {
        let FaceDraw::Waveform(draw) = face.draws else {
            panic!("not a waveform face");
        };
        assert_eq!(draw.notes, Some("note"));
        assert_eq!(draw.phase, None);
        assert!(draw.capture.is_none());
    }
}
