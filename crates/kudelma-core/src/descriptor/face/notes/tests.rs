//! Tests for what a note picture is worked out from.

use super::*;

/// An input at 48 kHz with the settings `params`, in 12 equal.
fn input(params: &[f32]) -> NotesInput<'_> {
    NotesInput {
        params,
        tempo: Tempo {
            bpm: 120.0,
            quarters_per_bar: 4.0,
        },
        tuning: &Tuning::EQUAL_12,
        patch_scale: Scale::new(0, u64::MAX),
        own_scale: Scale::new(0, 0b101),
        sample_rate: 48_000.0,
        held: None,
        readout: &[],
    }
}

/// The span is the shortest that holds the frames, both ends included, and
/// the longest one past them all.
#[test]
fn the_span_is_the_shortest_that_holds_the_notes() {
    let input = input(&[]);
    for (frames, span) in [
        (0, 4_800),
        (4_800, 4_800),
        (4_801, 12_000),
        (480_000, 480_000),
        (u64::MAX, 480_000),
    ] {
        assert_eq!(input.span(frames), span, "{frames} frames");
    }
}

/// Frames and seconds turn into each other.
#[test]
fn frames_and_seconds_agree() {
    let input = input(&[]);
    assert_eq!(input.frames(0.25), 12_000);
    assert!((input.seconds(12_000) - 0.25).abs() < 1e-6);
}

/// Steps are counted in the module's own scale only when it asks for it.
#[test]
fn the_own_scale_is_used_only_when_asked_for() {
    let input = input(&[]);
    assert_eq!(input.scale(false).notes(12), 12);
    assert_eq!(input.scale(true).notes(12), 2);
}
