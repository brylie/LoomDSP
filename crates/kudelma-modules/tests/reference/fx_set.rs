//! Reference renders of the effect set's modules.

use super::*;
use kudelma_core::{input, param};

/// Tape on a falling tone at 7½ ips with every part on, so the curve, the
/// loss, the bump, the hiss, a dropout, and the moving read all play
/// (tape.md, rules).
#[test]
fn tape() {
    Harness::new(&fx::tape::TAPE)
        .seconds(0.5)
        .input(input!(fx::tape::TAPE, "in"), Signal::from_fn(falling_tone))
        .param(param!(fx::tape::TAPE, "speed"), 2.0)
        .param(param!(fx::tape::TAPE, "drive"), 0.5)
        .param(param!(fx::tape::TAPE, "wow"), 1.0)
        .param(param!(fx::tape::TAPE, "flutter"), 1.0)
        .param(param!(fx::tape::TAPE, "bump"), 1.0)
        .param(param!(fx::tape::TAPE, "hiss"), 0.01)
        .param(param!(fx::tape::TAPE, "dropouts"), 1.0)
        .param(param!(fx::tape::TAPE, "seed"), 4.0)
        .check(reference!("tape"));
}
