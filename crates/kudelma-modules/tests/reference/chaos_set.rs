//! Reference renders of the chaos set's modules.

use super::*;
use kudelma_core::param;

/// Reference render for `core.pattern.attractor` on Lorenz: a fast own
/// phase across both lobes. Exact arithmetic only, so every platform gives
/// the same bits (living-systems.md, shared rule 1).
#[test]
fn attractor_lorenz() {
    Harness::new(&chaos::ATTRACTOR)
        .seconds(0.25)
        .param(param!(chaos::ATTRACTOR, "rate"), 20.0)
        .tolerance(0.0)
        .check(reference!("attractor_lorenz"));
}

/// Reference render for `core.pattern.attractor` on Hénon: one step per
/// cycle of a fast own phase.
#[test]
fn attractor_henon() {
    Harness::new(&chaos::ATTRACTOR)
        .seconds(0.25)
        .param(param!(chaos::ATTRACTOR, "system"), 1.0)
        .param(param!(chaos::ATTRACTOR, "rate"), 20.0)
        .tolerance(0.0)
        .check(reference!("attractor_henon"));
}

/// Reference render for `core.pattern.iterated-map` at full Chaos: twenty
/// steps of the logistic map at r = 4.
#[test]
fn iterated_map() {
    Harness::new(&chaos::ITERATED_MAP)
        .seconds(1.0)
        .param(param!(chaos::ITERATED_MAP, "rate"), 20.0)
        .tolerance(0.0)
        .check(reference!("iterated_map"));
}

/// Reference render for `core.osc.chaotic` in each system at middle C, the
/// default pitch, with Chaos at 90%. Every step is exact arithmetic or exact
/// sine and cosine, and the pitch of 0 gives exactly middle C, so every
/// platform gives the same bits (oscillators.md, Chaotic source).
#[test]
fn chaotic_source() {
    for (system, name) in [
        (0.0, reference!("chaotic_source_logistic")),
        (1.0, reference!("chaotic_source_henon")),
        (2.0, reference!("chaotic_source_lorenz")),
        (3.0, reference!("chaotic_source_stochastic")),
    ] {
        Harness::new(&chaos::CHAOTIC_SOURCE)
            .seconds(0.25)
            .param(param!(chaos::CHAOTIC_SOURCE, "system"), system)
            .param(param!(chaos::CHAOTIC_SOURCE, "chaos"), 0.9)
            .tolerance(0.0)
            .check(name);
    }
}
