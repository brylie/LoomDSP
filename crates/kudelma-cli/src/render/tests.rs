use super::*;
use kudelma_core::{Registry, create_engine};
use std::sync::Arc;

/// A note on and a note off for each of `notes` keys, all at frame `at`.
fn notes_at(at: usize, notes: u8) -> Vec<(usize, MidiEvent)> {
    (0..notes)
        .flat_map(|note| {
            [
                (at, MidiEvent::note_on(0, 0, note, 100)),
                (at, MidiEvent::note_off(0, 0, note)),
            ]
        })
        .collect()
}

/// A buffer may be exactly full. One more event is refused, with advice that
/// helps: each frame fits the queue, so a smaller buffer does.
#[test]
fn a_smaller_block_is_the_advice_when_it_helps() {
    let mut events = notes_at(0, 2);
    assert_eq!(check_queue(&events, 100, 64, 4), Ok(()));
    events.push((63, MidiEvent::note_on(0, 0, 60, 100)));
    let error = check_queue(&events, 100, 64, 4).unwrap_err();
    assert_eq!(
        error,
        "5 MIDI events fall in one buffer of 64 frames, but the MIDI queue holds 4, so notes would be lost. \
         Use a smaller --block."
    );
    assert_eq!(check_queue(&events, 100, 63, 4), Ok(()));
}

/// Events on one frame fall in one buffer of any size, so the advice is
/// fewer notes, not a smaller block.
#[test]
fn fewer_notes_is_the_advice_when_no_block_helps() {
    let events = notes_at(10, 3);
    for block in [0, 1, 64] {
        let error = check_queue(&events, 100, block, 4).unwrap_err();
        assert!(error.contains("Use fewer notes at once"), "{error}");
        assert!(error.contains("does not help"), "{error}");
    }
}

/// Events after the end of the render are never sent, so they do not count.
#[test]
fn events_after_the_end_do_not_count() {
    let mut events = notes_at(0, 2);
    events.extend(notes_at(50, 2));
    assert_eq!(check_queue(&events, 50, 64, 4), Ok(()));
    assert!(check_queue(&events, 51, 64, 4).is_err());
}

/// A note off on a full queue is refused too. The queue itself accepts it and
/// plays it late, in the next buffer, so the count of refused events is 0.
#[test]
fn a_note_off_on_a_full_queue_is_refused() {
    let config = EngineConfig {
        midi_capacity: 4,
        ..EngineConfig::default()
    };
    let mut events = notes_at(0, 1);
    events.push((1, MidiEvent::note_on(0, 0, 60, 100)));
    events.push((2, MidiEvent::note_on(0, 0, 61, 100)));
    events.push((3, MidiEvent::note_off(0, 0, 60)));

    let mut parts = create_engine(Arc::new(Registry::default()), config);
    let (mut left, mut right) = ([0.0; 64], [0.0; 64]);
    assert_eq!(offline::play_block(&mut parts, &events, 0, &mut left, &mut right), 0);
    let late = &parts.controller.stats().deferred_midi_releases;
    assert_eq!(late.load(std::sync::atomic::Ordering::Relaxed), 1);

    let error = check_queue(&events, 64, 64, config.midi_capacity).unwrap_err();
    assert!(error.starts_with("5 MIDI events"), "{error}");
}
