//! Reference renders of the sequencer set's modules.

use super::*;
use kudelma_core::{Lane, Pattern, SlotData, Step, data, input, param};
use kudelma_modules::seq;

/// The pattern of the Multi-lane Sequencer's reference: a gate lane with an
/// accent, a repeat, and a rest; a pitch lane climbing; a value lane with a
/// step at half chance; and a gate lane of offbeats.
fn lanes_pattern() -> SlotData {
    let on = |value: f32| Step {
        on: true,
        value,
        ..Step::DEFAULT
    };
    let gates = vec![
        Step {
            accent: true,
            ..on(1.0)
        },
        Step::DEFAULT,
        Step { repeat: 3, ..on(0.5) },
        on(0.25),
        Step::DEFAULT,
    ];
    let pitches = (0..7).map(|step| on(step as f32 / 14.0)).collect();
    let values = vec![on(0.2), Step { chance: 0.5, ..on(0.8) }, on(0.6)];
    let offbeats = vec![Step::DEFAULT, on(1.0), Step::DEFAULT, Step { repeat: 2, ..on(1.0) }];
    let lanes = [gates, pitches, values, offbeats]
        .into_iter()
        .map(Lane::Steps)
        .collect();
    SlotData::Pattern(std::sync::Arc::new(Pattern::new(lanes, Vec::new()).0))
}

/// Reference render for `core.seq.lanes` in Phase mode: four lanes of 5,
/// 7, 3, and 4 steps at ×1, ×2, ×½, and ×3 on a 20 Hz phase cable, about
/// 13 shared steps, with a reset in the middle, so every rate and
/// attribute lands on the same sample at every block size. Short, as its
/// twelve outputs make each frame large.
#[test]
fn seq_lanes_phase() {
    let harness = Harness::new(&seq::LANES)
        .seconds(0.08)
        .data(data!(seq::LANES, "pattern"), lanes_pattern())
        .param(param!(seq::LANES, "division"), 8.0)
        .param(param!(seq::LANES, "steps1"), 5.0)
        .param(param!(seq::LANES, "steps2"), 7.0)
        .param(param!(seq::LANES, "rate2"), 4.0)
        .param(param!(seq::LANES, "steps3"), 3.0)
        .param(param!(seq::LANES, "rate3"), 2.0)
        .param(param!(seq::LANES, "steps4"), 4.0)
        .param(param!(seq::LANES, "rate4"), 5.0)
        .param(param!(seq::LANES, "seed"), 7.0)
        .input(input!(seq::LANES, "phase"), Signal::phase(20.0))
        .input(
            input!(seq::LANES, "reset"),
            Signal::from_fn(|frame| trigger(frame == 2_500)),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(1_500));
    harness.check(reference!("seq_lanes_phase"));
}

/// Reference render for `core.seq.lanes` in Clock mode: a clock every 300
/// frames that speeds up to every 200, with lanes at ×1, ×3, ×⅓, and ×4, so
/// the steps between clocks follow the last interval.
#[test]
fn seq_lanes_clock() {
    let harness = Harness::new(&seq::LANES)
        .seconds(0.1)
        .data(data!(seq::LANES, "pattern"), lanes_pattern())
        .param(param!(seq::LANES, "read"), 1.0)
        .param(param!(seq::LANES, "steps1"), 5.0)
        .param(param!(seq::LANES, "steps2"), 7.0)
        .param(param!(seq::LANES, "rate2"), 5.0)
        .param(param!(seq::LANES, "steps3"), 3.0)
        .param(param!(seq::LANES, "rate3"), 1.0)
        .param(param!(seq::LANES, "steps4"), 4.0)
        .param(param!(seq::LANES, "rate4"), 6.0)
        .param(param!(seq::LANES, "seed"), 3.0)
        .input(
            input!(seq::LANES, "clock"),
            Signal::from_fn(|frame| {
                let at = if frame < 2_400 {
                    frame % 300
                } else {
                    (frame - 2_400) % 200
                };
                trigger(at == 0)
            }),
        );
    harness.check_reset();
    assert!(harness.check_copy_state(2_000));
    harness.check(reference!("seq_lanes_clock"));
}
