//! The shell's recovery decisions, with no GPU (ui-layer.md, section 2,
//! rule 12).

use super::*;

/// A surface out of date is set up again on the same device, every time,
/// and says nothing.
#[test]
fn an_outdated_surface_is_set_up_again() {
    let mut recovery = Recovery::default();
    for _ in 0..5 {
        assert_eq!(recovery.frame_failed(FrameError::Outdated), Step::Reconfigure);
    }
    assert!(!recovery.lost());
    assert_eq!(recovery.title_note(), None);
}

/// A lost surface is set up again once; lost again before a frame shows,
/// the device is lost. A frame shown in between starts over.
#[test]
fn a_surface_lost_again_right_after_setup_is_a_lost_device() {
    let mut recovery = Recovery::default();
    assert_eq!(recovery.frame_failed(FrameError::Lost), Step::Reconfigure);
    assert_eq!(recovery.frame_failed(FrameError::Lost), Step::Rebuild);

    let mut recovery = Recovery::default();
    assert_eq!(recovery.frame_failed(FrameError::Lost), Step::Reconfigure);
    recovery.frame_shown();
    assert!(recovery.take_news().is_empty(), "nothing was said");
    assert_eq!(recovery.frame_failed(FrameError::Lost), Step::Reconfigure);
}

/// Other failed frames are skipped, and the third in a row is a lost
/// device. A timeout is skipped and never counted, so a hidden window
/// never makes devices again.
#[test]
fn the_third_failed_frame_in_a_row_is_a_lost_device_and_timeouts_never_count() {
    let mut recovery = Recovery::default();
    for _ in 0..50 {
        assert_eq!(recovery.frame_failed(FrameError::Timeout), Step::Skip);
    }
    assert_eq!(recovery.frame_failed(FrameError::OutOfMemory), Step::Skip);
    assert_eq!(recovery.frame_failed(FrameError::Timeout), Step::Skip);
    assert_eq!(recovery.frame_failed(FrameError::Other), Step::Skip);
    assert_eq!(recovery.frame_failed(FrameError::Other), Step::Rebuild);

    let mut recovery = Recovery::default();
    recovery.frame_failed(FrameError::Other);
    recovery.frame_failed(FrameError::Other);
    recovery.frame_shown();
    assert!(recovery.take_news().is_empty());
    assert_eq!(
        recovery.frame_failed(FrameError::Other),
        Step::Skip,
        "a shown frame starts over"
    );
}

/// A lost device tells the app once, and the title carries the note. A new
/// device moves the generation on, and its first frame tells the app
/// graphics are back and takes the note away.
#[test]
fn a_new_device_moves_the_generation_on_and_its_first_frame_clears_the_note() {
    let now = Instant::now();
    let mut recovery = Recovery::default();
    assert_eq!(recovery.before_frame(false, now), Before::Draw, "nothing lost");
    assert_eq!(
        recovery.before_frame(true, now),
        Before::Remake,
        "wgpu said it was lost"
    );
    recovery.device_lost();
    assert_eq!(recovery.take_news(), [Graphics::Restarting], "told once");
    assert_eq!(recovery.title_note(), Some(RESTARTING_NOTE));
    assert!(recovery.remade(true, now));
    assert_eq!(recovery.generation(), 1);
    assert_eq!(recovery.title_note(), Some(RESTARTING_NOTE), "until a frame shows");
    recovery.frame_shown();
    assert_eq!(recovery.take_news(), [Graphics::Restored]);
    assert_eq!(recovery.title_note(), None);
    assert!(!recovery.lost());
    assert_eq!(recovery.before_frame(false, now), Before::Draw);
    recovery.frame_shown();
    assert!(recovery.take_news().is_empty(), "said once");
}

/// A frame that fails into a lost device tells the app, and the next frame
/// makes a new device at once.
#[test]
fn a_failed_frame_that_loses_the_device_remakes_it_next() {
    let now = Instant::now();
    let mut recovery = Recovery::default();
    recovery.frame_failed(FrameError::Lost);
    assert_eq!(recovery.frame_failed(FrameError::Lost), Step::Rebuild);
    assert_eq!(recovery.take_news(), [Graphics::Restarting]);
    assert_eq!(recovery.before_frame(false, now), Before::Remake);
}

/// A device that cannot be made is tried again after 1, 2, 4, 8, and 16
/// seconds, then every 30, and the frames between are skipped. The app
/// hears that it failed once, and the title says so.
#[test]
fn a_device_that_cannot_be_made_is_tried_again_later_and_later() {
    let start = Instant::now();
    let mut recovery = Recovery::default();
    recovery.device_lost();
    let mut now = start;
    let mut waits = Vec::new();
    for attempt in 0..7 {
        assert_eq!(
            recovery.before_frame(false, now),
            Before::Remake,
            "try {attempt} is due"
        );
        assert!(!recovery.remade(false, now));
        let next = recovery.next_try().expect("a next try");
        assert_eq!(
            recovery.before_frame(false, next - Duration::from_millis(1)),
            Before::Skip,
            "not before its time"
        );
        waits.push((next - now).as_secs());
        now = next;
    }
    assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30]);
    assert_eq!(
        recovery.take_news(),
        [Graphics::Restarting, Graphics::Failed],
        "each once"
    );
    assert_eq!(recovery.title_note(), Some(FAILED_NOTE));
    assert_eq!(recovery.generation(), 0, "no device was made");
    assert!(recovery.remade(true, now));
    recovery.frame_shown();
    assert_eq!(recovery.take_news(), [Graphics::Restored]);
    assert_eq!(recovery.next_try(), None);
}

/// The title keeps the app's own text, with the note after it, and is the
/// app's own again once the note goes.
#[test]
fn the_title_adds_the_note_after_the_apps_title() {
    assert_eq!(
        titled("Subtractive * - LoomDSP", Some(RESTARTING_NOTE)),
        "Subtractive * - LoomDSP (graphics restarting)"
    );
    assert_eq!(
        titled("LoomDSP", Some(FAILED_NOTE)),
        "LoomDSP (graphics could not restart)"
    );
    assert_eq!(titled("", Some(RESTARTING_NOTE)), RESTARTING_NOTE);
    assert_eq!(titled("LoomDSP", None), "LoomDSP");
}

/// Every surface error sorts into its kind.
#[test]
fn surface_errors_sort_into_their_kinds() {
    assert_eq!(FrameError::from(&wgpu::SurfaceError::Outdated), FrameError::Outdated);
    assert_eq!(FrameError::from(&wgpu::SurfaceError::Lost), FrameError::Lost);
    assert_eq!(FrameError::from(&wgpu::SurfaceError::Timeout), FrameError::Timeout);
    assert_eq!(
        FrameError::from(&wgpu::SurfaceError::OutOfMemory),
        FrameError::OutOfMemory
    );
    assert_eq!(FrameError::from(&wgpu::SurfaceError::Other), FrameError::Other);
}

/// A new device is kept even when its first frame times out or fails:
/// the next frame draws on it, with no other device made, and the note
/// stays until a frame shows.
#[test]
fn a_new_device_is_kept_through_a_failed_first_frame() {
    let now = Instant::now();
    let mut recovery = Recovery::default();
    recovery.device_lost();
    assert!(recovery.remade(true, now));
    assert_eq!(recovery.frame_failed(FrameError::Timeout), Step::Skip);
    assert_eq!(recovery.before_frame(false, now), Before::Draw, "no second device");
    assert_eq!(recovery.generation(), 1);
    assert_eq!(recovery.title_note(), Some(RESTARTING_NOTE));
    recovery.frame_shown();
    assert_eq!(recovery.take_news(), [Graphics::Restarting, Graphics::Restored]);
}
