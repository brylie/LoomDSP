use super::*;
use crate::{EngineConfig, Registry, create_engine};
use std::sync::Arc;

/// The buffers follow each other with nothing left out or played twice, and the
/// last is cut short.
#[test]
fn blocks_cover_every_frame_once() {
    for (frames, size) in [(0, 64), (1, 64), (64, 64), (1_000, 1), (1_000, 77), (1_024, 512)] {
        let mut next = 0;
        for (start, n) in blocks(frames, size) {
            assert_eq!(start, next, "{frames} frames by {size}");
            assert!((1..=size).contains(&n), "{frames} frames by {size}");
            next = start + n;
        }
        assert_eq!(next, frames, "{frames} frames by {size}");
    }
    assert_eq!(blocks(10, 4).collect::<Vec<_>>(), [(0, 4), (4, 4), (8, 2)]);
}

/// A size of 0 plays a frame at a time instead of never ending.
#[test]
fn a_size_of_zero_counts_as_one() {
    assert_eq!(blocks(2, 0).collect::<Vec<_>>(), [(0, 1), (1, 1)]);
}

/// Events that do not fit the MIDI queue are counted, and those of another
/// buffer are not sent.
#[test]
fn events_the_queue_refuses_are_counted() {
    let config = EngineConfig {
        midi_capacity: 2,
        ..EngineConfig::default()
    };
    let mut parts = create_engine(Arc::new(Registry::default()), config);
    let on = |frame: usize, note: u8| (frame, MidiEvent::note_on(0, 0, note, 100));
    let events = [on(0, 60), on(1, 61), on(2, 62), on(3, 63), on(4, 64)];
    let (mut left, mut right) = ([0.0; 4], [0.0; 4]);
    assert_eq!(play_block(&mut parts, &events, 0, &mut left, &mut right), 2);
    assert_eq!(play_block(&mut parts, &events, 4, &mut left, &mut right), 0);
    assert_eq!(play_block(&mut parts, &events, 8, &mut left, &mut right), 0);
}
