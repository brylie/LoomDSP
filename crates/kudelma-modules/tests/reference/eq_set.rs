//! Reference renders of the eq set's modules.

use super::*;
use kudelma_core::{input, param};

/// EQ with every section at work, and a slope change partway through from the
/// knob's value.
#[test]
fn eq() {
    Harness::new(&eq::EQ)
        .seconds(0.05)
        .input(
            input!(eq::EQ, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.05).sin() + 0.5 * (frame as f32 * 0.9).sin()),
        )
        .param(param!(eq::EQ, "low_slope"), 2.0)
        .param(param!(eq::EQ, "low_cut"), 100.0)
        .param(param!(eq::EQ, "low_gain"), 6.0)
        .param(param!(eq::EQ, "mid_gain"), -9.0)
        .param(param!(eq::EQ, "mid_q"), 3.0)
        .param(param!(eq::EQ, "high_gain"), 4.0)
        .param(param!(eq::EQ, "high_slope"), 1.0)
        .check(reference!("eq"));
}
