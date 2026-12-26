//! Tests for when the light thread wakes the app for a read-out
//! (telemetry.md, Module read-outs).

use super::*;
use std::time::Duration;

/// One module's entry.
fn entry(reduced: bool) -> Entry {
    Entry {
        module: 7,
        store: Arc::new(ReadoutStore::new(2)),
        reduced,
    }
}

/// One pass of the light thread at `now`: takes what is due as sent, and
/// gives why. With nothing due it sends nothing, as the thread does.
fn wake(readouts: &mut Readouts, list: &[Entry], now: Instant) -> Option<Wake> {
    let due = readouts.due(list, now);
    if !due.is_empty() {
        readouts.sent(list, &due, now);
    }
    due.first().map(|due| due.wake)
}

/// A read-out new on screen is said once, a write wakes the app, and then
/// it settles once: a still patch sends nothing more.
#[test]
fn a_write_wakes_and_then_settles_once() {
    let list = [entry(false)];
    let mut readouts = Readouts::default();
    let t = Instant::now();
    assert_eq!(wake(&mut readouts, &list, t), Some(Wake::New));
    assert_eq!(wake(&mut readouts, &list, t + FADE * 3), None, "nothing to settle");
    let t = t + FADE * 4;
    list[0].store.publish(&[1, 2]);
    assert_eq!(wake(&mut readouts, &list, t), Some(Wake::Moved));
    assert_eq!(wake(&mut readouts, &list, t + FADE / 2), None);
    assert_eq!(wake(&mut readouts, &list, t + FADE), Some(Wake::Settled));
    assert_eq!(wake(&mut readouts, &list, t + FADE * 9), None);
}

/// A wake the app had no room for is due again, and the app reading the
/// words in between hides nothing from the thread.
#[test]
fn a_wake_not_sent_is_due_again() {
    let list = [entry(false)];
    let mut readouts = Readouts::default();
    let t = Instant::now();
    wake(&mut readouts, &list, t);
    list[0].store.publish(&[1, 2]);
    assert!(list[0].store.update(), "the app read it");
    assert_eq!(readouts.due(&list, t)[0].wake, Wake::Moved);
    assert_eq!(readouts.due(&list, t)[0].wake, Wake::Moved);
}

/// While motion is reduced it wakes at most every 250 ms, and the last
/// change of a run comes through.
#[test]
fn reduced_motion_steps_and_keeps_the_last_change() {
    let list = [entry(true)];
    let mut readouts = Readouts::default();
    let t = Instant::now();
    wake(&mut readouts, &list, t);
    let mut moved = Vec::new();
    for ms in (0..2000).step_by(33) {
        if ms < 700 {
            list[0].store.publish(&[ms as u32, 0]);
        }
        if let Some(why) = wake(&mut readouts, &list, t + Duration::from_millis(ms)) {
            moved.push((ms, why));
        }
    }
    let gaps: Vec<u64> = moved.windows(2).map(|pair| pair[1].0 - pair[0].0).collect();
    assert!(gaps.iter().all(|&gap| gap >= 250), "{moved:?}");
    let last_move = moved.iter().rev().find(|(_, why)| *why == Wake::Moved).unwrap();
    assert!(last_move.0 >= 693, "the last change is shown: {moved:?}");
    assert_eq!(moved.last().unwrap().1, Wake::Settled);
}

/// A module that leaves the screen and comes back is new, also when it was
/// written while away and nothing was sent in that time. So is one whose
/// store another engine made.
#[test]
fn a_module_that_comes_back_is_new() {
    let mut list = vec![entry(false)];
    let mut readouts = Readouts::default();
    let t = Instant::now();
    wake(&mut readouts, &list, t);
    assert_eq!(wake(&mut readouts, &[], t), None);
    list[0].store.publish(&[1, 2]);
    assert_eq!(wake(&mut readouts, &list, t), Some(Wake::New));
    list[0].store = Arc::new(ReadoutStore::new(2));
    assert_eq!(wake(&mut readouts, &list, t), Some(Wake::New));
}

/// Plays `app` for `frames` reads of the light thread, 33 ms apart, sends
/// the app each wake, and gives how many there were, with the words of
/// `module`'s face after each.
fn play(
    app: &mut crate::App,
    readouts: &mut Readouts,
    (start, frames): (Instant, std::ops::Range<u64>),
    (module, widget): (u32, usize),
) -> Vec<String> {
    let watch = app.watched_lights().expect("a face that reads its read-out");
    let mut words = Vec::new();
    for n in frames {
        app.process(1_584);
        let now = start + Duration::from_millis(n * 33);
        let due = readouts.due(&watch.readouts, now);
        if due.is_empty() {
            continue;
        }
        let _ = app.send(crate::Message::Lights(crate::lights::Sent {
            readouts: due.iter().map(|due| (due.module, due.wake)).collect(),
            ..Default::default()
        }));
        readouts.sent(&watch.readouts, &due, now);
        words.push(
            app.session
                .values
                .face_text(module, widget)
                .unwrap_or_default()
                .to_string(),
        );
    }
    words
}

/// The app with one `descriptor` on screen, or nothing on screen.
fn with_module(descriptor: &'static kudelma_core::ModuleDescriptor, on_screen: bool) -> (crate::App, u32, usize) {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(descriptor).unwrap();
    app.commit();
    let shown = if on_screen { vec![id.0] } else { Vec::new() };
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
        shown,
    )));
    let widget = descriptor.face().expect("a face").0;
    (app, id.0, widget)
}

/// With nothing playing, no built-in module's read-out wakes the app once
/// it has settled, so the window goes back to sleep. A module that raised
/// its version on every block would keep it drawing.
#[test]
fn a_still_patch_wakes_nothing() {
    let mut checked = 0;
    for d in kudelma_modules::registry().iter().filter(|d| d.readout_words() > 0) {
        let (mut app, id, widget) = with_module(d, true);
        let c = &mut app.session.controller;
        let transport = c.transport_module().expect("a Transport");
        c.set(
            transport,
            kudelma_core::param!(kudelma_modules::transport::TRANSPORT, "run"),
            0.0,
        )
        .unwrap();
        app.commit();
        let mut readouts = Readouts::default();
        let start = Instant::now();
        play(&mut app, &mut readouts, (start, 0..10), (id, widget));
        let woken = play(&mut app, &mut readouts, (start, 10..70), (id, widget));
        assert!(woken.is_empty(), "{}: {woken:?}", d.id);
        checked += 1;
    }
    assert!(checked >= 2, "Melody Chain and Voice Merge have a read-out");
}

/// A module off screen, or with its face closed, is not watched at all.
#[test]
fn a_module_off_screen_is_not_watched() {
    let (app, ..) = with_module(&kudelma_modules::gate::MARKOV, false);
    let watched = app.watched_lights().map_or(0, |watch| watch.readouts.len());
    assert_eq!(watched, 0);
}

/// Melody Chain's face follows each step it plays, though nothing else on
/// screen moves.
#[test]
fn melody_chain_follows_its_steps() {
    use kudelma_core::param;
    use kudelma_modules::transport::TRANSPORT;
    let (mut app, id, widget) = with_module(&kudelma_modules::gate::MARKOV, true);
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("a Transport");
    c.set(transport, param!(TRANSPORT, "run"), 1.0).unwrap();
    app.commit();
    let mut readouts = Readouts::default();
    let words = play(&mut app, &mut readouts, (Instant::now(), 0..90), (id, widget));
    let mut shown = words;
    shown.dedup();
    assert!(shown.len() >= 4, "it shows each note it plays: {shown:?}");
}
