//! Tests for the timers as deadlines: each is due a period after it
//! starts, moves on once taken, and runs only while its condition holds.

use super::*;
use crate::Args;
use crate::devices::fake::{self, Fake};
use kudelma_core::{output, param};
use kudelma_host_desktop::Tape;
use kudelma_modules::{fx, lfo, transport};
use kudelma_test::TempDir;
use std::path::PathBuf;
use std::rc::Rc;

/// The frame period of a display whose rate is not known.
const FRAME: Duration = kudelma_ui::WindowState::FRAME;

/// The app with its window open, so timers may run. No watcher thread
/// starts: these tests read the timers, and a thread's message could land
/// in a send at any moment.
fn open_app() -> App {
    let mut app = crate::tests::app();
    app.no_watcher_threads = true;
    let _ = app.send(Message::StartWatching);
    app
}

/// An example patch, playing on a fake device, with the window open, and
/// the folder that holds its preferences file. Bind the folder first, so
/// it drops after the app.
fn playing(name: &str) -> (TempDir, App) {
    let dir = TempDir::new(&format!("timers-{name}"));
    let host = Rc::new(Fake {
        tape: Some(Tape::new()),
        ..Fake::new(&[fake::device("Fake A")], &[])
    });
    let args = Args {
        patch: Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../patch-library/patches")
                .join(name),
        ),
        no_audio: false,
        no_recovery: true,
        devices: crate::devices::Options {
            preferences: Some(dir.join("preferences.ron")),
            ..crate::devices::Options::default()
        },
        ..crate::tests::app_args()
    };
    let mut app = App::boot_with(args, Rc::new(fake::Shared(host)));
    assert!(app.session.engine.stream.is_playing(), "{}", app.alerts.status());
    app.no_watcher_threads = true;
    let _ = app.send(Message::StartWatching);
    (dir, app)
}

/// A timer that starts is due one period later, keeps that time while it
/// stays wanted, and stops once it is not.
#[test]
fn a_timer_is_due_a_period_after_it_starts_and_stops_when_unwanted() {
    let start = Instant::now();
    let mut timers = Timers::default();
    timers.keep(Timer::DropsDone, true, start);
    assert_eq!(
        timers.due(Timer::DropsDone),
        Some(start + Timer::DropsDone.period(FRAME))
    );
    timers.keep(Timer::DropsDone, true, start + Duration::from_millis(40));
    assert_eq!(
        timers.due(Timer::DropsDone),
        Some(start + Timer::DropsDone.period(FRAME)),
        "a running timer keeps its time"
    );
    timers.keep(Timer::DropsDone, false, start);
    assert_eq!(timers.due(Timer::DropsDone), None);
}

/// Once its message is taken, a timer is due again one period after the
/// time it was due, however late the turn ran, as `time::every` ticked; a
/// time already past makes it due at once, so a slow frame is followed by
/// the next straight away, never by a growing delay.
#[test]
fn a_taken_timer_moves_on_by_one_period_at_a_fixed_rate() {
    let start = Instant::now();
    let period = Timer::Frame.period(FRAME);
    let mut timers = Timers::default();
    timers.keep(Timer::Frame, true, start);
    let first = start + period;
    timers.taken(Timer::Frame, first + Duration::from_millis(5));
    timers.keep(Timer::Frame, true, first + Duration::from_millis(5));
    assert_eq!(
        timers.due(Timer::Frame),
        Some(first + period),
        "the turn's 5 ms do not add up"
    );
    let late = first + period * 3;
    timers.taken(Timer::Frame, late);
    assert_eq!(timers.due(Timer::Frame), Some(late), "past already, so due at once");
    timers.taken(Timer::DropsDone, late);
    assert_eq!(timers.due(Timer::DropsDone), None, "one not running stays stopped");
}

/// The live choices' words are held for a whole period after each turn that
/// may set one, a late turn too, so a word is never replaced right after it
/// was set (zoom-to-icons.md, rule 20). Starting over does the same.
#[test]
fn a_late_turn_still_holds_the_live_words() {
    let start = Instant::now();
    let period = Timer::ChoiceWords.period(FRAME);
    let mut timers = Timers::default();
    timers.keep(Timer::ChoiceWords, true, start);
    let late = start + period * 2 - Duration::from_millis(1);
    timers.taken(Timer::ChoiceWords, late);
    timers.keep(Timer::ChoiceWords, true, late);
    assert_eq!(timers.due(Timer::ChoiceWords), Some(late + period), "a whole hold");
    let new = late + Duration::from_millis(100);
    timers.start_over(Timer::ChoiceWords);
    timers.keep(Timer::ChoiceWords, true, new);
    assert_eq!(timers.due(Timer::ChoiceWords), Some(new + period), "a new word's hold");
}

/// The deadline is the earliest timer, and its message is that timer's.
#[test]
fn next_gives_the_earliest_timer() {
    let start = Instant::now();
    let mut timers = Timers::default();
    assert_eq!(timers.next(), None);
    timers.keep(Timer::Tick, true, start);
    timers.keep(Timer::DropsDone, true, start);
    timers.keep(Timer::Autosave, true, start);
    assert_eq!(
        timers.next(),
        Some((start + Duration::from_millis(100), Timer::DropsDone))
    );
    for timer in Timer::ALL {
        assert_eq!(Timer::of(&timer.message(start)), Some(timer), "{timer:?} round trips");
    }
}

/// No timer runs before the window opens, so a test gets no message it
/// did not ask for; once it opens, a drop being collected runs its timer,
/// which is the app's deadline, and stops when the drop is done.
#[test]
fn timers_run_once_the_window_opens_and_follow_the_state() {
    let mut app = crate::tests::app();
    app.drops.push(PathBuf::from("dropped.ron"));
    let _ = app.send(Message::Tick);
    assert_eq!(app.timers, Timers::default(), "nothing before the window opens");
    assert!(app.next_deadline().is_none());

    app.no_watcher_threads = true;
    let _ = app.send(Message::StartWatching);
    let due = app.timers.due(Timer::DropsDone).expect("a drop is being collected");
    let deadline = app.next_deadline().expect("the timer is the deadline");
    assert_eq!(deadline.at, due);
    assert!(matches!(deadline.message, Message::DropsDone));

    let _ = app.send(deadline.message);
    assert!(app.drops.is_empty());
    assert_eq!(app.timers.due(Timer::DropsDone), None, "nothing left to collect");
}

/// While measuring, a frame runs at display rate and the live frame does
/// not; its message carries the time it is due.
#[test]
fn measuring_runs_frames_at_display_rate() {
    let mut app = open_app();
    app.measuring = true;
    let before = Instant::now();
    let _ = app.send(Message::Tick);
    let after = Instant::now();
    let due = app.timers.due(Timer::Frame).expect("a frame while measuring");
    assert_eq!(Timer::Frame.period(FRAME), FRAME);
    assert!(
        before + FRAME <= due && due <= after + FRAME,
        "a frame after the turn that started it"
    );
    assert_eq!(app.timers.due(Timer::LiveFrame), None);
    let deadline = app.next_deadline().expect("the frame is the deadline");
    assert!(matches!(deadline.message, Message::Frame(at) if at == due));
}

/// The live frame runs only while modulation moves: audio plays and an
/// assignment is on. Turning the assignments off stops it.
#[test]
fn the_live_frame_runs_only_while_modulation_moves() {
    let (_dir, mut app) = playing("modulation.ron");
    assert!(
        app.timers.due(Timer::LiveFrame).is_some(),
        "assignments play, so live values move"
    );
    let assignments: Vec<_> = app.session.controller.graph().assignments().map(|(id, _)| id).collect();
    for id in assignments {
        app.session.controller.set_assignment_enabled(id, false).unwrap();
    }
    let _ = app.send(Message::LiveFrame);
    assert_eq!(app.timers.due(Timer::LiveFrame), None, "nothing moves");

    let mut idle = open_app();
    let _ = idle.send(Message::Tick);
    assert_eq!(idle.timers.due(Timer::LiveFrame), None, "no audio, nothing moves");
}

/// The live frame runs only while a live dot it would move is on screen:
/// with the canvas reporting no control shown (panned away, or at far
/// zoom), it stops, and it starts again when the filter's knob is shown
/// (ui-layer.md, section 3, rule 8).
#[test]
fn the_live_frame_runs_only_while_a_live_dot_is_shown() {
    let (_dir, mut app) = playing("modulation.ron");
    assert!(
        app.timers.due(Timer::LiveFrame).is_some(),
        "before any report, every dot"
    );
    let _ = app.send(Message::Canvas(
        kudelma_canvas::CanvasEvent::VisibleControls(Vec::new()),
    ));
    assert_eq!(app.timers.due(Timer::LiveFrame), None, "no dot shown, no live frame");
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleControls(vec![
        1,
        3,
    ])));
    assert_eq!(
        app.timers.due(Timer::LiveFrame),
        None,
        "tiles shown, but none with a modulated knob"
    );
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleControls(vec![4])));
    assert!(app.timers.due(Timer::LiveFrame).is_some(), "the filter's knob is shown");
}

/// A tempo change the faces' 100 ms cap held back keeps the live frame
/// running with no assignment left to want it, and the frame draws it once
/// the cap is past, then stops. An LFO ramps the Transport's tempo until
/// the Delay's face moves; the assignment is turned off inside the cap, so
/// the tempo playing goes back to the patch's as a live change, as the
/// MIDI clock's last change does (module-faces.md, The taps face, Drawing).
#[test]
fn a_tempo_the_faces_cap_held_back_keeps_the_live_frame_until_drawn() {
    use kudelma_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let delay = c.add_module(&fx::delay::DELAY).unwrap();
    let transport = c.transport_module().expect("the Transport");
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 2.0).unwrap();
    let ramp = c
        .assign(
            lfo,
            output!(lfo::LFO, "out"),
            transport,
            param!(transport::TRANSPORT, "tempo"),
            0.3,
        )
        .unwrap();
    app.commit();
    app.no_watcher_threads = true;
    let _ = app.send(Message::StartWatching);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![delay.0])));
    let face = app
        .session
        .scene
        .module(delay.0)
        .and_then(|tile| tile.panel.widgets.iter().position(|w| w.face().is_some()))
        .expect("the Delay's face");
    let beats = |app: &App| {
        let value = app.session.values.get(delay.0, face).and_then(|v| v.face.clone());
        let kudelma_canvas::FacePicture::Taps(picture) = value.expect("the face").picture else {
            panic!("a taps picture")
        };
        picture.beats
    };
    let frame = Duration::from_millis(33);
    // Ramp until the face's tempo moves off the patch's, then stop at once,
    // inside the cap from that move.
    let start = beats(&app);
    for _ in 0..60 {
        app.process(1_584);
        let _ = app.send(Message::LiveFrame);
        if beats(&app) != start {
            break;
        }
        app.clock.advance(frame);
    }
    let ramped = beats(&app);
    assert_ne!(ramped, start, "the ramp moved the face");
    app.session.controller.set_assignment_enabled(ramp, false).unwrap();
    app.process(1_584);
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![delay.0])));
    assert_eq!(beats(&app), ramped, "the cap holds the change back");
    assert!(
        app.timers.due(Timer::LiveFrame).is_some(),
        "the held-back tempo wants a live frame, with no assignment on"
    );
    app.clock.advance(crate::faces::FaceTempo::EVERY);
    let _ = app.send(Message::LiveFrame);
    assert_eq!(beats(&app), start, "drawn at the patch's tempo after the cap");
    assert_eq!(app.timers.due(Timer::LiveFrame), None, "caught up, no live frame");
}

/// On a 120 Hz display, frames follow its period, not the 16 ms default;
/// the other timers keep their own.
#[test]
fn frames_follow_the_displays_period() {
    let start = Instant::now();
    let fast = Duration::from_secs_f64(1.0 / 120.0);
    let mut timers = Timers::default();
    timers.set_frame(fast);
    timers.keep(Timer::LiveFrame, true, start);
    timers.keep(Timer::DropsDone, true, start);
    assert_eq!(timers.due(Timer::LiveFrame), Some(start + fast));
    timers.taken(Timer::LiveFrame, start + fast);
    assert_eq!(timers.due(Timer::LiveFrame), Some(start + fast * 2));
    assert_eq!(
        timers.due(Timer::DropsDone),
        Some(start + Timer::DropsDone.period(fast))
    );
    assert_eq!(Timer::DropsDone.period(fast), Timer::DropsDone.period(FRAME));
}

/// A slot swap with no stream wants no tick: the engine is idle, so its
/// fade cannot end, and an idle app stays idle (#90). Its fade still
/// finishes on a tick once the engine has run, and the leaving part goes.
#[test]
fn a_swap_fade_with_no_stream_does_not_tick() {
    let mut app = crate::tests::app_with_text(
        r#"Patch(
    version: 1,
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1"),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
        PatchModule(id: 9, kind: "core.struct.slot@1", slot: Some(Slot(role: "core.role.filter@1", part: Some(2)))),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (9, "in")),
        PatchCable(from: (9, "out"), to: (3, "in")),
    ],
)"#,
    );
    app.no_watcher_threads = true;
    let _ = app.send(Message::StartWatching);
    assert!(!app.session.engine.stream.is_playing());
    let modules = app.session.controller.graph().nodes().count();
    let _ = app.send(Message::SwapSlot {
        slot: 9,
        to: crate::slots::SwapTarget::Empty,
    });
    assert!(app.session.hierarchy.is_fading());
    assert_eq!(app.timers.due(Timer::Tick), None, "no stream, no tick");
    app.process(600);
    let _ = app.send(Timer::Tick.message(Instant::now()));
    assert!(!app.session.hierarchy.is_fading(), "the fade finished on the tick");
    assert!(
        app.session.controller.graph().nodes().count() < modules,
        "the part is gone"
    );
    assert_eq!(app.timers.due(Timer::Tick), None);
}

/// While audio plays, a slot swap ticks until its fade is done, so the
/// leaving part goes without a recording running (sub-patches.md, How a
/// swap crossfades).
#[test]
fn a_swap_fade_ticks_while_audio_plays() {
    let (_dir, mut app) = playing("effect-chain.ron");
    assert_eq!(app.timers.due(Timer::Tick), None, "an idle patch does not tick");
    let slot = app
        .session
        .hierarchy
        .id_at(&kudelma_patch::ModulePath::top(5), 11)
        .expect("Effect 2")
        .0;
    let _ = app.send(Message::SwapSlot {
        slot,
        to: crate::slots::SwapTarget::Empty,
    });
    assert!(app.session.hierarchy.is_fading());
    assert!(app.timers.due(Timer::Tick).is_some(), "the fade wants the tick");
}

/// `Timer::ALL` lists every timer, once: a timer left out would never be
/// kept. The match below has no wildcard, so a new timer does not build
/// until it has a place here.
#[test]
fn all_lists_every_timer() {
    let place = |timer: Timer| match timer {
        Timer::Frame => 0,
        Timer::LiveFrame => 1,
        Timer::Tick => 2,
        Timer::Autosave => 3,
        Timer::MidiPoll => 4,
        Timer::AudioPoll => 5,
        Timer::MidiGhosts => 6,
        Timer::DropsDone => 7,
        Timer::ChoiceWords => 8,
    };
    let mut places: Vec<usize> = Timer::ALL.into_iter().map(place).collect();
    places.sort_unstable();
    assert_eq!(places, (0..Timer::ALL.len()).collect::<Vec<_>>());
}
