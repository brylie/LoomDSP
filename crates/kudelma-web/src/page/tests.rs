//! The page's calls, as the worklet makes them. Each test has a thread of its
//! own, and so a state of its own.

use super::*;

/// Puts `text` where the page would, and returns its length.
fn write(text: &str) -> usize {
    web_text(text.len());
    with(|state| state.text[..text.len()].copy_from_slice(text.as_bytes()));
    text.len()
}

/// The patch the website plays.
const PATCH: &str = include_str!("../../../../patch-library/patches/drifting-bed.ron");

/// A patch opens, its control is found, read, and turned, and a block plays.
#[test]
fn a_patch_opens_and_its_control_turns() {
    assert_eq!(web_open(write(PATCH), 48_000.0), 0);
    let mix = web_control(37, write("mix"));
    assert_ne!(mix, NONE);
    assert!((web_position(mix) - 0.45).abs() < 1e-6);
    web_turn(mix, 1.0);
    assert_eq!(web_position(mix), 1.0);
    let length = web_value(mix);
    assert_eq!(with(|state| text(state, length)), "1");
    assert!(!web_run().is_null());
}

/// With no patch the page hears silence, and a refused patch leaves its reason.
#[test]
fn nothing_open_is_silent_and_a_bad_patch_says_why() {
    assert_eq!(web_run(), SILENCE.as_ptr());
    let length = web_open(write("nonsense"), 48_000.0);
    assert!(length > 0);
    assert_eq!(with(|state| state.text.len()), length);
    assert_eq!(web_control(1, write("gain")), NONE);
    assert_eq!(web_position(0), 0.0);
    assert_eq!(web_value(0), 0);
}

/// The example entry point reports errors just like the library player.
#[test]
fn the_example_host_reports_invalid_patches() {
    assert!(web_open_example(write("invalid"), 48_000.0) > 0);
    assert_eq!(web_open_example(write(PATCH), 48_000.0), 0);
    assert_ne!(web_run(), SILENCE.as_ptr());
}
