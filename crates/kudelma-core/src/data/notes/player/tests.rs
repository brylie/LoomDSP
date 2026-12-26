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

/// Jumps to `position`, and gives back the events there.
fn jump(player: &mut NotePlayer, clip: &Notes, length: f64, position: f64) -> String {
    let mut events = Vec::new();
    player.with(clip, length).jump_to(position, 0.0, |event| {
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
            "0: +0",
            "1: -0",
            "1.75: +1",
            "2: -1 +0",
            "3: -0",
            "3.75: +1",
            "4: -1 +0"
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
    for length in [0.0, -1.0, f64::NAN, f64::INFINITY, 1.0e-310, 0.9e-6] {
        assert!(played(&clip, length, 3.0).is_empty(), "{length}");
    }
}

/// A loop too short to play starts no note that would never end, also when the
/// note has no length and starts with the loop.
#[test]
fn a_tiny_loop_plays_nothing() {
    let clip = clip(&[(0.0, 0.0, 0.0), (0.1, 0.0, 1.0)]);
    let mut player = NotePlayer::new();
    for position in [0.0, 1.0, 2.0, 1.0e300] {
        assert_eq!(go(&mut player, &clip, 1.0e-310, position), "", "{position}");
    }
    // The shortest one plays, and its notes end.
    let mut player = NotePlayer::new();
    let shortest = NotePlayer::SHORTEST_LOOP;
    assert_eq!(go(&mut player, &clip, shortest, 0.0), "+0 +1 -0");
    assert_eq!(go(&mut player, &clip, shortest, 1.0e-6), "-1 +0 +1 -0");
    // So far on that no loop has an exact place, nothing is left on.
    go(&mut player, &clip, shortest, 1.0e300);
    assert!(go(&mut player, &Notes::empty(), shortest, 1.1e300).len() <= 2);
    assert_eq!(go(&mut player, &Notes::empty(), shortest, 1.2e300), "");
}

/// A position that is not finite is ignored: the frames after it go on as if it
/// was not there.
#[test]
fn a_position_that_is_not_finite_is_ignored() {
    let clip = clip(&[(0.0, 0.0, 1.0), (0.1, 2.0, 1.0)]);
    for bad in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let mut player = NotePlayer::new();
        assert_eq!(go(&mut player, &clip, 4.0, bad), "");
        assert_eq!(go(&mut player, &clip, 4.0, 0.0), "+0");
        assert_eq!(go(&mut player, &clip, 4.0, bad), "");
        assert_eq!(jump(&mut player, &clip, 4.0, bad), "");
        assert_eq!(go(&mut player, &clip, 4.0, 1.0), "-0");
        assert_eq!(go(&mut player, &clip, 4.0, 2.0), "+1");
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

/// The first frame strikes only what starts right there, and one at the same
/// position as the frame before does nothing.
#[test]
fn a_clip_can_start_in_the_middle() {
    let clip = clip(&[(0.0, 0.0, 4.0), (0.1, 1.0, 1.0), (0.2, 1.1, 1.0)]);
    let mut player = NotePlayer::new();
    assert_eq!(go(&mut player, &clip, 4.0, 1.0), "+1");
    assert_eq!(go(&mut player, &clip, 4.0, 1.0), "");
    assert_eq!(go(&mut player, &clip, 4.0, 1.25), "+2");
    player.reset();
    assert_eq!(go(&mut player, &clip, 4.0, 5.0), "+1");
    // A step ahead plays what it went past, once.
    assert_eq!(go(&mut player, &clip, 4.0, 100.0), "-1 +0 +1 +2 -1 -2");
}

/// The events of a clip played through `positions`, on the frames that have some.
fn along(player: &mut NotePlayer, clip: &Notes, length: f64, positions: impl Iterator<Item = f64>) -> Vec<String> {
    let mut frames = Vec::new();
    for position in positions {
        let events = go(player, clip, length, position);
        if !events.is_empty() {
            frames.push(format!("{position}: {events}"));
        }
    }
    frames
}

/// Backward, a note starts at its end and ends at its start, over the loop point
/// and before the first loop too.
#[test]
fn a_clip_plays_backward() {
    let clip = clip(&[(0.0, 0.0, 1.0), (0.1, 1.5, 1.0), (0.2, 1.0, 0.0)]);
    let mut player = NotePlayer::new();
    jump(&mut player, &clip, 2.0, 3.0);
    let back = (-4..12).rev().map(|frame| f64::from(frame) * 0.25);
    assert_eq!(
        along(&mut player, &clip, 2.0, back),
        [
            "2.75: +0 +2 -2",
            "2.5: +1",
            "2: -0",
            "1.5: -1",
            "1: +0 +2 -2",
            "0.5: +1",
            "0: -0",
            "-0.5: -1",
            "-1: +0 +2 -2"
        ]
    );
}

/// A clip played backward has the events of the clip turned round played forward:
/// each start is an end there.
#[test]
fn backward_is_the_mirror_of_forward() {
    let notes: Vec<(f32, f32, f32)> = (0..24_u16)
        .map(|index| {
            let number = f32::from(index);
            (number * 0.1, (number * 0.75) % 3.0, 0.25 + (number * 0.5) % 2.0)
        })
        .collect();
    let clip = clip(&notes);
    // Offset from the notes' own times, so no edge falls on a frame.
    let places: Vec<f64> = (0..200).map(|frame| 0.1 + f64::from(frame) * 0.25).collect();
    let spans = |places: &mut dyn Iterator<Item = f64>| {
        let mut player = NotePlayer::new();
        let mut open = [None; 24];
        let mut spans = Vec::new();
        let mut last = None;
        for place in places {
            player.with(&clip, 3.0).go_to(place, |event| {
                match event {
                    NoteEvent::Start { index, .. } => open[index] = last,
                    NoteEvent::End { index, .. } => spans.push((index, open[index], Some(place))),
                }
                true
            });
            last = Some(place);
        }
        spans
    };
    let key = |a: Option<f64>, b: Option<f64>| (a.map(f64::to_bits), b.map(f64::to_bits));
    let inner = |spans: Vec<(usize, Option<f64>, Option<f64>)>, turn: bool| {
        // Those near the two ends of the run are cut by it.
        let mut spans: Vec<_> = spans
            .into_iter()
            .map(|(index, a, b)| if turn { (index, b, a) } else { (index, a, b) })
            .filter(|(_, a, b)| a.is_some_and(|a| a > 5.0) && b.is_some_and(|b| b < 45.0))
            .map(|(index, a, b)| (index, key(a, b)))
            .collect();
        spans.sort_unstable();
        spans
    };
    let forward = inner(spans(&mut places.iter().copied()), false);
    assert!(forward.len() > 200, "{}", forward.len());
    assert_eq!(inner(spans(&mut places.iter().rev().copied()), true), forward);
}

/// Where the direction turns inside a note, it sounds on: it is not struck again,
/// and ends at the end that the player comes to.
#[test]
fn a_note_sounds_on_where_the_direction_turns() {
    let clip = clip(&[(0.0, 1.0, 2.0)]);
    let mut player = NotePlayer::new();
    let there_and_back = [0.0, 1.0, 2.0, 1.5, 2.5, 1.5, 0.5, 1.5, 2.5, 3.5];
    assert_eq!(
        along(&mut player, &clip, 8.0, there_and_back.into_iter()),
        ["1: +0", "0.5: -0", "1.5: +0", "3.5: -0"]
    );
}

/// A turn on the very edge of a note goes back into it, from both sides. A note
/// with no length is not struck twice there.
#[test]
fn a_turn_on_an_edge_goes_back_into_the_note() {
    let long = clip(&[(0.0, 1.0, 2.0)]);
    let mut player = NotePlayer::new();
    let turns = [2.0, 3.0, 2.5, 1.0, 1.5, 4.0];
    jump(&mut player, &long, 8.0, 2.0);
    assert_eq!(
        along(&mut player, &long, 8.0, turns.into_iter()),
        ["3: -0", "2.5: +0", "1: -0", "1.5: +0", "4: -0"]
    );
    let short = clip(&[(0.0, 1.0, 0.0)]);
    let mut player = NotePlayer::new();
    let turns = [0.0, 1.0, 0.5, 1.0, 1.5];
    assert_eq!(
        along(&mut player, &short, 8.0, turns.into_iter()),
        ["1: +0 -0", "1: +0 -0"]
    );
}

/// A jump into a note plays what is left of it, also over the loop point. One that
/// started before the place where play began does not sound.
#[test]
fn a_jump_starts_a_note_in_its_middle() {
    let clip = clip(&[(0.0, 0.0, 2.0), (0.1, 3.0, 2.0), (0.2, 1.0, 0.5)]);
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 4.0, 1.25), "+0 +2");
    assert_eq!(go(&mut player, &clip, 4.0, 1.25), "");
    assert_eq!(go(&mut player, &clip, 4.0, 1.5), "-2");
    assert_eq!(go(&mut player, &clip, 4.0, 2.0), "-0");
    // On its edges it is not inside.
    assert_eq!(jump(&mut player, &clip, 4.0, 2.0), "");
    assert_eq!(jump(&mut player, &clip, 4.0, 3.0), "");
    assert_eq!(go(&mut player, &clip, 4.0, 3.0), "+1");
    // From the loop before: only where there was one.
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 4.0, 0.5), "+0");
    assert_eq!(jump(&mut player, &clip, 4.0, 4.5), "+1", "the first note sounds on");
    assert_eq!(go(&mut player, &clip, 4.0, 5.0), "-1 +2");
    // Play that began at beat 4 has no note from before it.
    let mut player = NotePlayer::new();
    let mut from_four = |position: f64| {
        let mut events = Vec::new();
        player.with(&clip, 4.0).jump_to(position, 4.0, |event| {
            events.push(short(event));
            true
        });
        events.join(" ")
    };
    assert_eq!(from_four(4.5), "+0");
    assert_eq!(from_four(8.5), "+1", "the next loop has one before it");
    // Backward from the middle, it ends at its start.
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 4.0, 3.5), "+1");
    assert_eq!(go(&mut player, &clip, 4.0, 3.0), "-1");
}

/// At the first start, a note held over the loop point is silent, as the loop it
/// started in was never played. That holds forward, and backward from there. Once
/// a loop has come before, the same place is inside it.
#[test]
fn a_note_from_a_loop_that_never_played_is_silent() {
    // From beat 7 to beat 1 of the next loop.
    let clip = clip(&[(0.0, 7.0, 2.0)]);
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 8.0, 0.5), "");
    assert_eq!(
        along(&mut player, &clip, 8.0, [0.5, 1.0, 7.0, 9.0].into_iter()),
        ["7: +0", "9: -0"]
    );
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 8.0, 0.5), "");
    assert_eq!(along(&mut player, &clip, 8.0, [0.5, 0.25, 0.0].into_iter()), [""; 0]);
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 8.0, 8.5), "+0");
}

/// A start inside a note of the same loop plays the rest of it: forward to its
/// end, and backward to its start.
#[test]
fn a_start_inside_a_note_plays_the_rest_of_it() {
    let clip = clip(&[(0.0, 2.0, 4.0)]);
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 8.0, 3.0), "+0");
    assert_eq!(
        along(&mut player, &clip, 8.0, [3.0, 4.0, 5.0, 6.0].into_iter()),
        ["6: -0"]
    );
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 8.0, 3.0), "+0");
    assert_eq!(along(&mut player, &clip, 8.0, [3.0, 2.5, 2.0].into_iter()), ["2: -0"]);
}

/// A pitch that is held on both sides of a jump sounds on, also by another note of
/// that pitch, and ends where that note does. Of two notes around the place, the
/// one that started last has the voice.
#[test]
fn a_pitch_held_on_both_sides_sounds_on() {
    let clip = clip(&[(0.0, 0.0, 1.0), (0.1, 0.0, 1.0), (0.0, 2.0, 1.5), (0.0, 2.25, 0.5)]);
    let mut player = NotePlayer::new();
    assert_eq!(go(&mut player, &clip, 4.0, 0.0), "+0 +1");
    assert_eq!(jump(&mut player, &clip, 4.0, 2.5), "-1");
    assert_eq!(go(&mut player, &clip, 4.0, 2.75), "-3");
    // Two of one pitch strike it once.
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 4.0, 2.5), "+2");
    assert_eq!(go(&mut player, &clip, 4.0, 2.75), "-3");
    // A jump to the start of a note strikes it again.
    let mut player = NotePlayer::new();
    assert_eq!(go(&mut player, &clip, 4.0, 0.0), "+0 +1");
    assert_eq!(jump(&mut player, &clip, 4.0, 4.0), "-0 -1");
    assert_eq!(go(&mut player, &clip, 4.0, 4.0), "+0 +1");
}

/// A module that waits before a loop ends notes on time and starts none. The next
/// step then starts those on the way, once. A stop ends all.
#[test]
fn a_loop_can_wait() {
    let clip = clip(&[(0.0, 0.0, 0.5), (0.1, 3.5, 1.0)]);
    let ends = |player: &mut NotePlayer, position: f64| {
        let mut events = Vec::new();
        player.with(&clip, 4.0).end_to(position, |event| {
            events.push(short(event));
            true
        });
        events.join(" ")
    };
    let mut player = NotePlayer::new();
    assert_eq!(go(&mut player, &clip, 4.0, 3.5), "+1");
    assert_eq!(ends(&mut player, 4.0), "");
    assert_eq!(ends(&mut player, 4.5), "-1");
    assert_eq!(go(&mut player, &clip, 4.0, 4.5), "+0 -0");
    // Backward.
    assert_eq!(go(&mut player, &clip, 4.0, 4.25), "+0 +1");
    assert_eq!(ends(&mut player, 3.75), "-0");
    assert_eq!(go(&mut player, &clip, 4.0, 3.75), "");
    let mut events = Vec::new();
    player.with(&clip, 4.0).stop(|event| {
        events.push(short(event));
        true
    });
    assert_eq!(events, ["-1"]);
    assert_eq!(go(&mut player, &clip, 4.0, 3.75), "");
}

/// A jump ends what sounds, and the next frame starts the notes from where it
/// went on, also when that frame is a little later. Notes between the old and the
/// new position are not struck.
#[test]
fn a_jump_starts_at_its_beat() {
    let clip = clip(&[(0.0, 0.0, 1.0), (0.1, 2.0, 2.0), (0.2, 3.0, 0.5)]);
    let mut player = NotePlayer::new();
    assert_eq!(jump(&mut player, &clip, 4.0, 0.0), "", "nothing sounds yet");
    assert_eq!(go(&mut player, &clip, 4.0, 0.000_03), "+0");
    assert_eq!(go(&mut player, &clip, 4.0, 2.0), "-0 +1");
    // Ahead, past the note at 3 and back over the loop point.
    assert_eq!(jump(&mut player, &clip, 4.0, 8.0), "-1");
    assert_eq!(go(&mut player, &clip, 4.0, 8.0), "+0", "right at the beat");
    assert_eq!(go(&mut player, &clip, 4.0, 8.0), "", "and once");
    // Back.
    assert_eq!(jump(&mut player, &clip, 4.0, 2.5), "-0 +1");
    assert_eq!(
        go(&mut player, &clip, 4.0, 2.500_03),
        "",
        "the note at 2 sounds already"
    );
    assert_eq!(go(&mut player, &clip, 4.0, 3.0), "+2");
    // A frame before the jump's beat goes back.
    assert_eq!(jump(&mut player, &clip, 4.0, 6.0), "-1 -2");
    assert_eq!(go(&mut player, &clip, 4.0, 5.9), "");
    assert_eq!(go(&mut player, &clip, 4.0, 6.0), "+1");
    // A copy jumps the same.
    jump(&mut player, &clip, 4.0, 12.0);
    let mut copy = player.clone();
    assert_eq!(go(&mut copy, &clip, 4.0, 12.1), "+0");
    assert_eq!(go(&mut player, &clip, 4.0, 12.1), "+0");
    // A reset forgets what sounds, and where the player jumped.
    player.reset();
    assert_eq!(go(&mut player, &Notes::empty(), 4.0, 99.0), "");
}

/// A note that sounds ends at its time when the clip is swapped for another or
/// the loop gets another length, so none is left on.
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
}

/// When more notes sound than one clip has, the one that would end first makes
/// room, and its end comes before the start of the new one.
#[test]
fn a_full_list_ends_the_note_that_ends_first() {
    const MOST: usize = Notes::MAX_NOTES;
    // The later a note is in the first clip, the earlier it ends.
    let many = |pitch: f32, count: usize, start: f32, length: &dyn Fn(usize) -> f32| {
        let notes = (0..count).map(|index| (pitch + index as f32 * 0.01, start, length(index)));
        clip(&notes.collect::<Vec<_>>())
    };
    let low = many(-20.0, MOST, 0.0, &|index| 6.0 - index as f32 / 1024.0);
    let high = many(20.0, 3, 1.0, &|_| 7.5);
    let mut player = NotePlayer::new();
    go(&mut player, &low, 8.0, 0.0);
    let [first, second, third] = [MOST - 1, MOST - 2, MOST - 3];
    assert_eq!(
        go(&mut player, &high, 8.0, 1.0),
        format!("-{first} +0 -{second} +1 -{third} +2")
    );
    // One with a pitch that sounds needs no room.
    let again = clip(&[(20.0, 1.25, 7.5)]);
    assert_eq!(go(&mut player, &again, 8.0, 1.25), "+0");
    // The rest of the first clip ends in its time, and the new ones stay.
    let ended = go(&mut player, &Notes::empty(), 8.0, 6.0);
    let ended: Vec<_> = ended.split(' ').collect();
    assert_eq!(ended.len(), MOST - 3);
    assert_eq!((ended[0], ended[MOST - 4]), ("-0", &*format!("-{}", MOST - 4)));
    assert_eq!(go(&mut player, &Notes::empty(), 8.0, 8.5), "-1 -2");
    assert_eq!(go(&mut player, &Notes::empty(), 8.0, 8.75), "-0");
}

/// A clip drawn anew is looked through again, also one as long and at the same
/// place in memory, and so is a loop of another length.
#[test]
fn a_change_is_heard_on_the_next_frame() {
    let mut player = NotePlayer::new();
    let mut slot = clip(&[(0.0, 3.0, 1.0)]);
    assert_eq!(go(&mut player, &slot, 4.0, 0.0), "");
    slot = clip(&[(0.0, 0.5, 1.0)]);
    assert_eq!(go(&mut player, &slot, 4.0, 0.5), "+0");
    assert_eq!(go(&mut player, &slot, 1.0, 1.5), "-0 +0");
    // The same clip and loop are not looked through for each block, which can be
    // one frame long.
    assert_eq!(go(&mut player, &slot.clone(), 1.0, 2.0), "");
    assert_eq!(player.with(&slot, 1.0).player.quiet, [1.5, 2.5]);
    assert_eq!(slot, clip(&[(0.0, 0.5, 1.0)]), "what a clip holds is all it is");
}

/// The stretches that the player does not look through hold no event: a player
/// that looks through the clip on every frame has the same ones. The way there
/// turns often, on edges of notes and between them, with steps of all sizes.
#[test]
fn a_quiet_stretch_holds_no_event() {
    let notes: Vec<(f32, f32, f32)> = (0..12_u16)
        .map(|index| {
            let number = f32::from(index);
            (f32::from(index % 7) * 0.1, number * 0.25, f32::from(index % 6) * 0.5)
        })
        .collect();
    let same = clip(&notes);
    let (mut quick, mut slow) = (NotePlayer::new(), NotePlayer::new());
    let mut random = kudelma_dsp::random::Rng::new(1352);
    let mut place = 0.0;
    let mut count = 0;
    for step in 0..20_000 {
        // Steps of an eighth of a beat, so many land on an edge.
        place += f64::from(random.draw() * 9.0 - 4.5).round() * 0.125;
        // A clip made anew has a mark of its own, so nothing is remembered.
        let anew = clip(&notes);
        let events = if step % 50 == 0 {
            let events = jump(&mut quick, &same, 3.0, place);
            assert_eq!(events, jump(&mut slow, &anew, 3.0, place));
            events
        } else {
            let events = go(&mut quick, &same, 3.0, place);
            assert_eq!(events, go(&mut slow, &anew, 3.0, place), "step {step}, at {place}");
            events
        };
        count += usize::from(!events.is_empty());
    }
    assert!(count > 5_000, "{count}");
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
                // There and back, so both directions and the turns are in it.
                let frame = 14.0 - (frame - 14.0).abs();
                playing.go_to(frame, |event| {
                    events.push((frame, short(event)));
                    true
                });
            }
        }
        events
    };
    let events = play(4_000);
    assert!(events.len() > 300, "{}", events.len());
    for block in [1, 77, 512] {
        assert_eq!(play(block), events, "{block}");
    }
}
