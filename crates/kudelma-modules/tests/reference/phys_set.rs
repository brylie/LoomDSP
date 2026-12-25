//! Reference renders of the phys set's modules.

use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.phys.bounce`: one drop, six bounces that come
/// faster, then rest. Exact arithmetic only, so every platform gives the same
/// bits (living-systems.md, shared rule 1).
#[test]
fn bounce() {
    Harness::new(&phys::BOUNCE)
        .seconds(0.12)
        .input(
            input!(phys::BOUNCE, "drop"),
            Signal::from_fn(|frame| trigger(frame == 0)),
        )
        .param(param!(phys::BOUNCE, "fall"), 0.02)
        .param(param!(phys::BOUNCE, "keep"), 0.5)
        .tolerance(0.0)
        .check(reference!("bounce"));
}

/// Reference render for `core.phys.wandering-particle`: a fast particle that meets the
/// walls, with seed 3.
#[test]
fn brownian() {
    Harness::new(&phys::BROWNIAN)
        .seconds(0.25)
        .param(param!(phys::BROWNIAN, "speed"), 10.0)
        .param(param!(phys::BROWNIAN, "glide"), 0.05)
        .param(param!(phys::BROWNIAN, "seed"), 3.0)
        .check(reference!("brownian"));
}

/// Reference render for `core.phys.pendulum`: a fast release from near the
/// top that tumbles. Exact arithmetic only, sine and cosine included, so
/// every platform gives the same bits (living-systems.md, shared rule 1).
#[test]
fn pendulum() {
    Harness::new(&phys::PENDULUM)
        .seconds(0.25)
        .input(
            input!(phys::PENDULUM, "release"),
            Signal::from_fn(|frame| trigger(frame == 0)),
        )
        .param(param!(phys::PENDULUM, "rate"), 10.0)
        .param(param!(phys::PENDULUM, "lift"), 0.9)
        .param(param!(phys::PENDULUM, "friction"), 0.05)
        .tolerance(0.0)
        .check(reference!("pendulum"));
}
