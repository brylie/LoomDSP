//! The fx set's entries in the lists of `extreme.rs`.

use super::super::*;
use kudelma_core::{input, param};
use kudelma_modules::{fx, time};

/// The fx set's part of [`super::EXCEPTIONS`].
pub(super) const EXCEPTIONS: &[(kudelma_core::InputKey, &str)] = &[
    (input!(fx::delay::DELAY, "in"), DELAY_HOLDS),
    (input!(fx::reverb::REVERB, "in"), REVERB_HOLDS),
];

/// The Delay's all-input exception for the runs with its note at `note`.
/// The Delay starts in Notes at 120 BPM, so the note sets the echo time. At
/// 1/4 and shorter, 0.5 s or less, the echoes fall inside the check and hold
/// ([`DELAY_HOLDS`]). At 1/4 dotted, 1/2 triplet, and longer, the first echo
/// comes after the check ends, so those runs recover and need no entry. The
/// entry for the default note, 1/8 dotted, also covers every run that moves
/// another parameter, Time mode in Seconds among them.
const fn delay_holds_at(note: f32) -> AllInputException {
    AllInputException {
        module: fx::delay::DELAY.id,
        inputs: Inputs::Any,
        settings: match note as u32 {
            12 => &[(param!(fx::delay::DELAY, "note"), 12.0)],
            14 => &[(param!(fx::delay::DELAY, "note"), 14.0)],
            15 => &[(param!(fx::delay::DELAY, "note"), 15.0)],
            16 => &[(param!(fx::delay::DELAY, "note"), 16.0)],
            17 => &[(param!(fx::delay::DELAY, "note"), 17.0)],
            18 => &[(param!(fx::delay::DELAY, "note"), 18.0)],
            19 => &[(param!(fx::delay::DELAY, "note"), 19.0)],
            20 => &[(param!(fx::delay::DELAY, "note"), 20.0)],
            21 => &[(param!(fx::delay::DELAY, "note"), 21.0)],
            22 => &[(param!(fx::delay::DELAY, "note"), 22.0)],
            23 => &[(param!(fx::delay::DELAY, "note"), 23.0)],
            _ => panic!("a note of 1/4 or shorter"),
        },
        reason: DELAY_HOLDS,
    }
}

/// The fx set's part of [`super::ALL_INPUT_EXCEPTIONS`].
pub(super) const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    delay_holds_at(12.0),
    delay_holds_at(14.0),
    delay_holds_at(15.0),
    delay_holds_at(16.0),
    delay_holds_at(17.0),
    delay_holds_at(18.0),
    delay_holds_at(19.0),
    delay_holds_at(20.0),
    delay_holds_at(21.0),
    delay_holds_at(22.0),
    delay_holds_at(23.0),
    AllInputException {
        module: time::DELAY.id,
        inputs: Inputs::Any,
        settings: &[(param!(time::DELAY, "time_mode"), 1.0)],
        reason: LINE_NOTE_HOLDS,
    },
    AllInputException {
        module: fx::reverb::REVERB.id,
        inputs: Inputs::Busy,
        settings: &[],
        reason: REVERB_HOLDS,
    },
    AllInputException {
        module: fx::reverb::REVERB.id,
        inputs: Inputs::Default,
        settings: &[(param!(fx::reverb::REVERB, "mode"), 4.0)],
        reason: "In Spring, the huge input writes each loop's soft limit, and the loops rightly ring with it for the default 2.8 s decay, past the end of the check. Each side has one output, with no lines whose signs could cancel. At the shortest decay, 0.1 s, the run recovers: `spring_recovers_at_its_shortest_decay`.",
    },
    AllInputException {
        module: fx::reverb::REVERB.id,
        inputs: Inputs::Default,
        settings: &[(param!(fx::reverb::REVERB, "mode"), 3.0)],
        reason: "In Cloud, the long input all-passes ring with the held value, so for about 0.3 s after the hold the lines hold the limit with differing signs, and the late output does not cancel. With those all-passes at gain 0, the run recovers. In Room, Hall, and Plate the lines reach the same value within the settling time, and the late output's signs cancel it.",
    },
    AllInputException {
        module: fx::phaser::PHASER.id,
        inputs: Inputs::Any,
        settings: &[(param!(fx::phaser::PHASER, "stages"), 5.0)],
        reason: "At 12 stages the feedback loop is long: at the 800 Hz centre each stage delays low tones by about 0.4 ms, so one pass round the loop takes about 230 frames, and at the default 50% feedback the guarded 1e15 input falls by half each pass. It needs about 14,600 frames to fall below the check's limit, past the 12,000 the check waits. At 10 stages and fewer the loop is short enough, and those runs recover.",
    },
    AllInputException {
        module: fx::tape::TAPE.id,
        inputs: Inputs::Any,
        settings: &[(param!(fx::tape::TAPE, "speed"), 1.0)],
        reason: "At 3¾ ips the tape's high-pass is at 3.2 Hz, a quarter of the head bump's 13 Hz, so the held peak, which the curve writes near 1, falls as e^(-20 t): about 0.007 is left after the 0.25 s the check waits. The tail is linear, and `a_huge_peak_dies_away_at_the_slowest_low_cut` in the module's tests follows it down. At every other speed the high-pass is at 6 Hz or more, and those runs recover.",
    },
];
