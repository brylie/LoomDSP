//! Reference renders of the io set's modules.

use super::*;

/// A disconnected audio input is silent.
#[test]
fn audio_in_silent_without_a_device() {
    Harness::new(&io::AUDIO_IN).seconds(0.02).check(reference!("audio_in"));
}
