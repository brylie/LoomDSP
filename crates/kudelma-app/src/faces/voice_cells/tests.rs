//! Tests for the voice cells' rings, words, and marks (module-faces.md, The
//! voice cells), and for Voice Merge's cells from the engine to the app.

use super::*;
use crate::lights::FADE;

/// Voices with these counts of starts, the held ones as `held` says.
fn voices(starts: &[u32], held: &[bool]) -> VoiceCells {
    let mut cells = VoiceCells {
        count: starts.len(),
        ..VoiceCells::default()
    };
    for (cell, (&starts, &held)) in cells.cells.iter_mut().zip(starts.iter().zip(held)) {
        *cell = VoiceCell {
            held,
            starts,
            pitch: None,
        };
    }
    cells
}

/// Which of the first three voices have a ring.
fn rings(shown: &Shown) -> [bool; 3] {
    [0, 1, 2].map(|voice| shown.rings(voice))
}

/// The first reading rings for nothing. A new start rings for the hold,
/// also one that has ended by the time it is read, and a release does not.
#[test]
fn only_a_new_start_rings() {
    let t = Instant::now();
    let mut shown = Shown::first(voices(&[4, 1, 0], &[true, true, false]));
    assert_eq!(rings(&shown), [false; 3], "the first reading");
    shown.step(voices(&[4, 1, 0], &[true, false, false]), t, FADE, false);
    assert_eq!(rings(&shown), [false; 3], "a release");
    let short = voices(&[4, 1, 1], &[true, false, false]);
    shown.step(short, t, FADE, false);
    assert_eq!(rings(&shown), [false, false, true], "a short note");
    shown.step(short, t + FADE / 2, FADE, false);
    assert_eq!(rings(&shown), [false, false, true]);
    shown.step(short, t + FADE, FADE, false);
    assert_eq!(rings(&shown), [false; 3]);
}

/// A settled wake takes a ring off even when this clock has not run the
/// hold, since no later wake comes. A start read with it still rings.
#[test]
fn settling_takes_a_ring_off() {
    let t = Instant::now();
    let mut shown = Shown::first(voices(&[0, 0], &[false, false]));
    shown.step(voices(&[1, 0], &[true, false]), t, FADE, false);
    shown.step(voices(&[1, 1], &[true, true]), t + FADE / 2, FADE, true);
    assert_eq!(rings(&shown), [false, true, false]);
}

/// A wider or narrower cable, a panic, and a swap that keeps the counts
/// ring for nothing.
#[test]
fn a_width_change_or_a_reset_does_not_ring() {
    let t = Instant::now();
    let mut shown = Shown::first(voices(&[3, 2], &[true, true]));
    for next in [
        voices(&[3, 2, 0], &[true, true, false]),
        voices(&[3], &[true]),
        voices(&[3, 0], &[true, false]),
        voices(&[0, 0], &[false, false]),
    ] {
        shown.step(next, t, FADE, false);
        assert_eq!(rings(&shown), [false; 3], "{next:?}");
    }
}

/// The words name what goes to the output in every mode, and count the held
/// voices.
#[test]
fn the_words_say_what_out_carries() {
    let mut cells = voices(&[1, 1, 1, 1, 0, 0], &[true, true, false, true, false, false]);
    for (followed, short, long) in [
        (
            Followed::Sum,
            "Out: sum of 6",
            "Out is the sum of 6 voices. 3 of 6 held.",
        ),
        (
            Followed::Average,
            "Out: average of 6",
            "Out is the average of 6 voices. 3 of 6 held.",
        ),
        (Followed::One(3), "Out: voice 4", "Out follows voice 4. 3 of 6 held."),
    ] {
        cells.followed = followed;
        assert_eq!(live(&Shown::first(cells)).words, short);
        assert_eq!(live_words(&cells), long);
    }
    assert_eq!(live_words(&VoiceCells::default()), "No voices yet.");
    for followed in [Followed::Sum, Followed::Average, Followed::One(0)] {
        let mut one = voices(&[1], &[true]);
        one.followed = followed;
        assert_eq!(live(&Shown::first(one)).words, "Out: voice 1", "{followed:?}");
        assert_eq!(live_words(&one), "Out follows voice 1. 1 of 1 held.");
    }
}

/// In Sum every voice is carried, held or not; with one chosen, only it is.
#[test]
fn the_bar_marks_the_voices_out_carries() {
    let mut cells = voices(&[1, 1, 0], &[true, false, false]);
    let carried = |cells: VoiceCells| live(&Shown::first(cells)).voices.map(|mark| mark.carried);
    cells.followed = Followed::Sum;
    assert_eq!(carried(cells)[..4], [true, true, true, false]);
    cells.followed = Followed::One(1);
    assert_eq!(carried(cells)[..4], [false, true, false, false]);
    let states = live(&Shown::first(cells)).voices.map(|mark| mark.state);
    assert_eq!(
        states[..3],
        [VoiceState::Held, VoiceState::Released, VoiceState::Unused]
    );
}

/// Plays a Voice Merge for 3 s, as the window does: a frame every 33 ms,
/// with the light thread's wakes and no other message that would refresh
/// the face. The Transport's beat trigger, one sample long, is its gate, so
/// each note is over long before it is read. Gives the time in ms of each
/// frame where the picture changed, whether voice 1 has a ring then, and
/// the words.
fn play(reduced: crate::preferences::ReducedMotion) -> Vec<(u64, bool, String)> {
    use kudelma_core::{input, output, param};
    use kudelma_modules::{transport::TRANSPORT, voice::MERGE};
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("a Transport");
    let id = c.add_module(&MERGE).unwrap();
    c.connect_ports(transport, output!(TRANSPORT, "on_beat"), id, input!(MERGE, "gate"))
        .unwrap();
    c.set(id, param!(MERGE, "mode"), 2.0).unwrap();
    c.set(transport, param!(TRANSPORT, "run"), 1.0).unwrap();
    app.commit();
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
        vec![id.0],
    )));
    let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
        reduced,
    )));
    let watch = app.watched_lights().expect("the face reads its read-out");
    assert!(watch.lights.is_empty(), "nothing else wakes this face");
    let mut wakes = crate::lights::readouts::Readouts::default();
    let start = Instant::now();
    let mut seen = Vec::new();
    let mut last = None;
    for n in 0..90_u64 {
        app.process(1_584);
        let now = start + Duration::from_millis(n * 33);
        let due = wakes.due(&watch.readouts, now);
        if !due.is_empty() {
            let _ = app.send(crate::Message::Lights(crate::lights::Sent {
                readouts: due.iter().map(|due| (due.module, due.wake)).collect(),
                ..Default::default()
            }));
            wakes.sent(&watch.readouts, &due, now);
        }
        let live = app.session.values.voices_live(id.0, 0).cloned();
        if live != last {
            let words = app.session.values.face_text(id.0, 0).unwrap_or_default().to_string();
            seen.extend(live.as_ref().map(|live| (n * 33, live.voices[0].new, words)));
            last = live;
        }
        app.clock.advance(Duration::from_millis(33));
    }
    seen
}

/// A note one sample long shows from the engine to the app: a ring comes
/// with each beat and goes by itself, though nothing else on screen moves.
#[test]
fn a_one_sample_note_rings_and_the_ring_goes() {
    let seen = play(crate::preferences::ReducedMotion::Off);
    let on: Vec<u64> = seen.iter().filter(|(_, ring, _)| *ring).map(|(ms, ..)| *ms).collect();
    assert!((4..=7).contains(&on.len()), "one for each beat: {seen:?}");
    for pair in seen.windows(2).filter(|pair| pair[0].1) {
        let shown = pair[1].0 - pair[0].0;
        assert!(!pair[1].1 && (99..=165).contains(&shown), "{shown} ms: {seen:?}");
    }
    let (_, _, words) = seen.last().unwrap();
    assert!(words.starts_with("Out follows voice 1. 0 of 1 held."), "{words}");
}

/// With reduced motion a ring holds 250 ms, and the face changes at most
/// that often.
#[test]
fn with_reduced_motion_the_cells_step_every_250_ms() {
    let seen = play(crate::preferences::ReducedMotion::On);
    assert!(seen.iter().any(|(_, ring, _)| *ring), "it still rings: {seen:?}");
    for pair in seen.windows(2).skip(1) {
        assert!(pair[1].0 - pair[0].0 >= 231, "{seen:?}");
    }
}

/// The line S reads names the module, its mode, and what Out carries, and
/// never says "voice 1" for a face that shows every voice.
#[test]
fn the_spoken_line_names_the_mode() {
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let id = c.add_module(&kudelma_modules::voice::MERGE).unwrap();
    c.set(id, kudelma_core::param!(kudelma_modules::voice::MERGE, "mode"), 4.0)
        .unwrap();
    app.commit();
    app.process(1_024);
    let line = app.face_line(id.0, 0).expect("a spoken line");
    assert_eq!(
        line,
        "Voice Merge voice cells, Highest mode. Out follows voice 1. 1 of 1 held."
    );
}

/// A schedule swap keeps each voice's count of starts, so an edit while a
/// note is held shows no new note.
#[test]
fn a_swap_does_not_ring() {
    use crate::lights::readouts::Wake;
    let mut app = crate::tests::app();
    let id = app
        .session
        .controller
        .add_module(&kudelma_modules::voice::MERGE)
        .unwrap();
    app.commit();
    app.process(1_024);
    app.take_voices(&[(id.0, Wake::New)]);
    let before = app.session.voice_cells[&id.0];
    assert!(
        before.cells.cells[0].held && before.cells.cells[0].starts > 0,
        "it plays"
    );
    app.session
        .controller
        .add_module(&kudelma_modules::voice::SPREAD)
        .unwrap();
    app.commit();
    app.process(1_024);
    app.take_voices(&[(id.0, Wake::Moved)]);
    let after = &app.session.voice_cells[&id.0];
    assert_eq!(after.cells.cells[0].starts, before.cells.cells[0].starts);
    assert!(!after.rings(0));
}
