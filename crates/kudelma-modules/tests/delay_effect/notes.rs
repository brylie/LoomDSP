//! Tests of the Delay's time as a note at the tempo (`docs/design/delay-effect.md`,
//! rules 5 and 6).

use super::{RATE, blocked_impulse, both, impulse, plain, side};
use kudelma_core::{TimeSignature, TransportSettings, param};
use kudelma_modules::fx::delay::DELAY;

/// In Notes, the time is the note at the tempo, and a time past 16 s is held:
/// at 120 BPM a dotted eighth is 0.375 s.
#[test]
fn notes_follow_the_tempo() {
    let at = |tempo: f64| TransportSettings {
        tempo,
        time_signature: TimeSignature::FOUR_FOUR,
        running: false,
    };
    let render = both(plain(0.5), impulse(1.0), impulse(1.0))
        .param(param!(DELAY, "time_mode"), 1.0)
        .transport(at(120.0))
        .render();
    let left = side(&render, 0);
    assert!(left[..18_000].iter().all(|&x| x == 0.0));
    assert_eq!(left[18_000], blocked_impulse(1.0, 1)[0]);
}

/// Four bars at 60 BPM, and four dotted bars at 90, come back exactly 16 s
/// later, to the sample and bit for bit, with nothing before them, and the
/// render is the same at block sizes 1, 77, and 512 (rules 5 and 6).
#[test]
fn a_four_bar_echo_comes_back_after_16_seconds() {
    // The index of a note name in the Notes list.
    let note = |name: &str| {
        DELAY.params[param!(DELAY, "note").index()]
            .options
            .choices
            .iter()
            .position(|&n| n == name)
            .expect("a note name") as f32
    };
    for (name, tempo) in [("4 bars", 60.0), ("4 bars dotted", 90.0)] {
        let harness = || {
            both(plain(16.1), impulse(1.0), impulse(1.0))
                .param(param!(DELAY, "time_mode"), 1.0)
                .param(param!(DELAY, "note"), note(name))
                .transport(TransportSettings {
                    tempo,
                    time_signature: TimeSignature::FOUR_FOUR,
                    running: true,
                })
        };
        let render = harness().render();
        let left = side(&render, 0);
        let frames = 16 * RATE as usize;
        assert!(left[..frames].iter().all(|&x| x == 0.0), "{name}: early");
        assert_eq!(left[frames], blocked_impulse(1.0, 1)[0], "{name}");
        harness().check_block_sizes();
    }
}
