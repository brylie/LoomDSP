use super::*;

/// A clip of notes, each a pitch, a start, and a length.
fn clip(notes: &[(f32, f32, f32)]) -> Notes {
    let note = |&(pitch, start, length): &(f32, f32, f32)| Note {
        pitch,
        start,
        length,
        velocity: 1.0,
        chance: 1.0,
    };
    Notes::new(notes.iter().map(note).collect()).0
}

/// An event in short: `+` and a note's number for a start, `-` for an end.
fn short(event: NoteEvent) -> String {
    match event {
        NoteEvent::Start { index, .. } => format!("+{index}"),
        NoteEvent::End { index, .. } => format!("-{index}"),
    }
}

/// Goes to `position`, and gives back the events there.
fn go(player: &mut NotePlayer, clip: &Notes, length: f64, position: f64) -> String {
    let mut events = Vec::new();
    player.with(clip, length).go_to(position, |event| {
        events.push(short(event));
        true
    });
    events.join(" ")
}

/// Plays `clip` with frames a quarter of a beat apart, up to `beats`, and lists
/// the frames that have events: `1.5: -0 +1`.
fn played(clip: &Notes, length: f64, beats: f64) -> Vec<String> {
    let mut player = NotePlayer::new();
    let positions = (0..).map(|frame| f64::from(frame) * 0.25);
    let mut frames = Vec::new();
    for position in positions.take_while(|&position| position <= beats) {
        let events = go(&mut player, clip, length, position);
        if !events.is_empty() {
            frames.push(format!("{position}: {events}"));
        }
    }
    frames
}

/// Notes start and end in each loop. A note that starts between two frames starts
/// on the first frame after it.
#[test]
fn notes_play_in_each_loop() {
    let clip = clip(&[(0.0, 0.0, 1.0), (0.1, 1.6, 0.25)]);
    assert_eq!(
        played(&clip, 2.0, 4.0),
        [
            "0: +0", "1: -0", "1.75: +1", "2: -1 +0", "3: -0", "3.75: +1", "4: -1 +0"
        ]
    );
}

/// Ends of earlier notes come first, then starts, then ends of notes that started
/// on this frame, each in the order the notes are stored.
#[test]
fn the_order_on_one_frame() {
    let clip = clip(&[
        (0.3, 1.0, 0.0),
        (0.2, 0.0, 1.0),
        (0.1, 1.0, 0.0),
        (0.0, 0.0, 1.0),
        (0.4, 1.0, 2.0),
    ]);
    assert_eq!(
        played(&clip, 4.0, 3.5),
        ["0: +1 +3", "1: -1 -3 +0 +2 +4 -0 -2", "3: -4"]
    );
}

/// A note past the end of the loop is held: no end and no start at the loop
/// point. The end comes in the next loop.
#[test]
fn a_note_is_held_across_the_loop_point() {
    let clip = clip(&[(0.0, 1.5, 1.0)]);
    assert_eq!(played(&clip, 2.0, 4.75), ["1.5: +0", "2.5: -0", "3.5: +0", "4.5: -0"]);
}

/// A note that is exactly one loop long ends on the frame where it starts again,
/// also one that is longer, and one that does not start with the loop.
#[test]
fn a_note_as_long_as_the_loop_is_struck_again() {
    for length in [2.0, 2.5, 1.0e30, f32::MAX] {
        for start in [0.0, 0.5] {
            let clip = clip(&[(0.0, start, length)]);
            let at = |beats: f32| beats + start;
            assert_eq!(
                played(&clip, 2.0, 5.0),
                [
                    format!("{}: +0", at(0.0)),
                    format!("{}: -0 +0", at(2.0)),
                    format!("{}: -0 +0", at(4.0)),
                ]
            );
        }
    }
    // With numbers that are not exact, over many loops, at 48 kHz.
    let clip = clip(&[(0.0, 0.1, 10.0)]);
    let mut player = NotePlayer::new();
    let mut events = Vec::new();
    for frame in 0..400_000 {
        let events_here = go(&mut player, &clip, 0.7, f64::from(frame) * 2.6 / 48_000.0);
        if !events_here.is_empty() {
            events.push(events_here);
        }
    }
    assert_eq!(events.len(), 31);
    assert_eq!(events[0], "+0");
    assert!(events[1..].iter().all(|event| event == "-0 +0"), "{events:?}");
}

/// A note with no length starts and ends on one frame.
#[test]
fn a_note_with_no_length_is_one_frame() {
    assert_eq!(
        played(&clip(&[(0.0, 0.5, 0.0)]), 2.0, 3.0),
        ["0.5: +0 -0", "2.5: +0 -0"]
    );
}

/// An end does nothing when a later note of the same pitch started since.
#[test]
fn an_end_is_ignored_after_a_later_start_of_its_pitch() {
    let same = clip(&[(0.0, 0.0, 4.0), (0.0, 2.0, 4.0)]);
    assert_eq!(played(&same, 8.0, 7.0), ["0: +0", "2: +1", "6: -1"]);
    let other = clip(&[(0.0, 0.0, 4.0), (0.1, 2.0, 4.0)]);
    assert_eq!(played(&other, 8.0, 7.0), ["0: +0", "2: +1", "4: -0", "6: -1"]);
    // Also when the later one ends first.
    let inside = clip(&[(0.0, 0.0, 4.0), (0.0, 1.0, 1.0)]);
    assert_eq!(played(&inside, 8.0, 7.0), ["0: +0", "1: +1", "2: -1"]);
    // On one frame, the last one in the stored order is the one that sounds.
    let together = clip(&[(0.0, 0.0, 1.0), (0.0, 0.0, 0.0)]);
    assert_eq!(played(&together, 8.0, 7.0), ["0: +0 +1 -1"]);
}

/// A note at or past the end of the loop is not played, and one before it is.
#[test]
fn notes_past_the_loop_are_not_played() {
    let clip = clip(&[(0.0, 2.0, 1.0), (0.1, 1.75, 0.25), (0.2, 100.0, 1.0)]);
    assert_eq!(played(&clip, 2.0, 3.0), ["1.75: +1", "2: -1"]);
    for length in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(played(&clip, length, 3.0).is_empty(), "{length}");
    }
}

/// A note that the player decides not to play has no end, and leaves another of
/// its pitch as it is.
#[test]
fn a_note_that_does_not_play_changes_nothing() {
    let clip = clip(&[(0.0, 0.0, 2.0), (0.0, 1.0, 0.5)]);
    let mut player = NotePlayer::new();
    let mut events = Vec::new();
    for frame in 0..10 {
        player.with(&clip, 8.0).go_to(f64::from(frame) * 0.25, |event| {
            events.push(short(event));
            !matches!(event, NoteEvent::Start { index: 1, .. })
        });
    }
    assert_eq!(events, ["+0", "+1", "-0"]);
}

/// A start in the middle of the clip strikes only what starts right there.
/// Frames that do not go on, or go back, do nothing.
#[test]
fn a_clip_can_start_in_the_middle() {
    let clip = clip(&[(0.0, 0.0, 4.0), (0.1, 1.0, 1.0), (0.2, 1.1, 1.0)]);
    let mut player = NotePlayer::new();
    assert_eq!(go(&mut player, &clip, 4.0, 1.0), "+1");
    for position in [1.0, 0.5, f64::NAN] {
        assert_eq!(go(&mut player, &clip, 4.0, position), "", "{position}");
    }
    assert_eq!(go(&mut player, &clip, 4.0, 1.25), "+2");
    player.reset();
    assert_eq!(go(&mut player, &clip, 4.0, 5.0), "+1");
    // A jump ahead plays what it went past, once.
    assert_eq!(go(&mut player, &clip, 4.0, 100.0), "-1 +0 +1 +2 -1 -2");
}

/// A note that sounds ends at its time when the clip is swapped for another or
/// the loop gets another length, so none is left on. This is also when more notes
/// sound than one clip has.
#[test]
fn a_swapped_clip_leaves_no_note_on() {
    let first = clip(&[(0.0, 0.0, 2.0)]);
    let second = clip(&[(0.1, 0.5, 1.0)]);
    let mut player = NotePlayer::new();
    assert_eq!(go(&mut player, &first, 4.0, 0.0), "+0");
    assert_eq!(go(&mut player, &second, 4.0, 0.5), "+0");
    assert_eq!(go(&mut player, &second, 1.0, 1.5), "-0 +0");
    assert_eq!(go(&mut player, &Notes::empty(), 1.0, 2.0), "-0");
    assert_eq!(go(&mut player, &Notes::empty(), 0.0, 9.0), "-0");

    let many = |pitch: f32| -> Vec<(f32, f32, f32)> {
        let notes = 0..Notes::MAX_NOTES;
        notes.map(|index| (pitch + index as f32 * 0.01, 0.0, 3.0)).collect()
    };
    let (low, high) = (clip(&many(-20.0)), clip(&many(20.0)));
    let mut player = NotePlayer::new();
    let mut sounding = 0_i64;
    let mut count = |event: NoteEvent| {
        sounding += if matches!(event, NoteEvent::Start { .. }) {
            1
        } else {
            -1
        };
        true
    };
    player.with(&low, 4.0).go_to(0.0, &mut count);
    player.with(&high, 1.0).go_to(1.0, &mut count);
    player.with(&high, 4.0).go_to(3.5, &mut count);
    player.with(&Notes::empty(), 4.0).go_to(9.0, &mut count);
    assert_eq!(sounding, 0);
}

/// The events are the same when the player is borrowed for each frame, for each
/// block, or once, and for a copy of it.
#[test]
fn blocks_change_nothing() {
    let notes: Vec<(f32, f32, f32)> = (0..40_u16)
        .map(|index| {
            let number = f32::from(index);
            (f32::from(index % 5) * 0.1, number * 0.37 % 3.0, number * 0.61 % 4.0)
        })
        .collect();
    let clip = clip(&notes);
    let play = |block: usize| {
        let mut events = Vec::new();
        let mut player = NotePlayer::new();
        let frames: Vec<f64> = (0..4_000).map(|frame| f64::from(frame) * 0.0071).collect();
        for block in frames.chunks(block) {
            player = player.clone();
            let mut playing = player.with(&clip, 2.9);
            for &frame in block {
                playing.go_to(frame, |event| {
                    events.push((frame, short(event)));
                    true
                });
            }
        }
        events
    };
    let events = play(4_000);
    assert!(events.len() > 400);
    for block in [1, 77, 512] {
        assert_eq!(play(block), events, "{block}");
    }
}
