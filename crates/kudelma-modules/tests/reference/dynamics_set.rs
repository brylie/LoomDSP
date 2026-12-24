//! Reference renders of the dynamics set's modules.

use super::*;
use kudelma_core::{input, param};

/// Every mode of Dynamics, with its own settings.
#[test]
fn dynamics() {
    for (mode, path) in [
        (0.0, reference!("dynamics_compress")),
        (1.0, reference!("dynamics_limit")),
        (2.0, reference!("dynamics_expand")),
        (3.0, reference!("dynamics_gate")),
        (4.0, reference!("dynamics_duck")),
    ] {
        Harness::new(&dynamics::DYNAMICS)
            .seconds(0.1)
            .input(input!(dynamics::DYNAMICS, "in"), Signal::from_fn(falling_tone))
            .param(param!(dynamics::DYNAMICS, "mode"), mode)
            .param(param!(dynamics::DYNAMICS, "threshold"), -12.0)
            .param(param!(dynamics::DYNAMICS, "attack"), 0.001)
            .param(param!(dynamics::DYNAMICS, "release"), 0.01)
            .check(path);
    }
}

/// Dynamics with a sidechain, RMS detection, level match, and a parallel mix.
#[test]
fn dynamics_sidechain_and_match() {
    Harness::new(&dynamics::DYNAMICS)
        .seconds(0.1)
        .input(
            input!(dynamics::DYNAMICS, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.05).sin()),
        )
        .input(input!(dynamics::DYNAMICS, "sidechain"), Signal::gate(0.02, 0.06))
        .param(param!(dynamics::DYNAMICS, "detect"), 1.0)
        .param(param!(dynamics::DYNAMICS, "make_up"), 2.0)
        .param(param!(dynamics::DYNAMICS, "mix"), 0.75)
        .param(param!(dynamics::DYNAMICS, "output"), 1.412538)
        .check(reference!("dynamics_sidechain"));
}
