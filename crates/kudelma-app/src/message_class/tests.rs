//! The classification of messages (#1097).

use crate::Message;
use crate::timers::Timer;
use std::time::Instant;

/// Every timer's message is a check on a clock that changes no patch, so an
/// idle app's timers never keep autosave awake. `DropsDone` is the one
/// exception: the player dropped the files it opens.
#[test]
fn every_timer_message_keeps_the_patch_and_is_background() {
    let now = Instant::now();
    for timer in Timer::ALL {
        let class = timer.message(now).class();
        let dropped = timer == Timer::DropsDone;
        assert_eq!(class.keeps_patch, !dropped, "{timer:?} keeps the patch");
        assert_eq!(class.background, !dropped, "{timer:?} is background");
    }
}

/// The two messages the old list left out keep the patch: the poll for a
/// lost device and a pickup mark's check (#1097).
#[test]
fn audio_poll_and_midi_ghosts_keep_the_patch() {
    assert!(Message::AudioPoll.keeps_patch());
    assert!(Message::MidiGhosts.keeps_patch());
}

/// The frame meter's causes are the same as before the classification moved.
#[test]
fn frame_causes_are_kept() {
    use kudelma_canvas::stats::FrameCause;
    let now = Instant::now();
    assert_eq!(Message::Tick.class().frame, FrameCause::Tick);
    assert_eq!(Message::LiveFrame.class().frame, FrameCause::Live);
    assert_eq!(Message::Frame(now).class().frame, FrameCause::Forced);
    assert_eq!(Message::AudioPoll.class().frame, FrameCause::Audio);
    assert_eq!(Message::BenchDone.class().frame, FrameCause::Lifecycle);
    assert_eq!(Message::ControlReply.class().frame, FrameCause::Control);
    assert_eq!(Message::WindowRescaled.class().frame, FrameCause::Input);
    assert_eq!(Message::File(crate::FileAction::Close).class().frame, FrameCause::Input);
    assert_eq!(Message::File(crate::FileAction::New).class().frame, FrameCause::Other);
    assert_eq!(Message::Undo.class().frame, FrameCause::Other);
}

/// A focus move may change the patch: focus leaving a field commits its
/// draft (#900). `focus_leaving_a_field_lets_autosave_copy_its_draft`
/// shows the effect.
#[test]
fn a_focus_move_may_change_the_patch() {
    assert!(!Message::FocusMoved(None).keeps_patch());
    assert!(!Message::FocusMoved(None).is_background());
}
