use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.field.drifting-cells`: the probe sweeps across the
/// plane and around its wrap while 12 seed points wander fast, so Cell, Edge,
/// and Cross all move. Only `+`, `-`, `*`, `/`, `sqrt`, and `floor`, which
/// IEEE 754 rounds the same way everywhere, so every platform gives the same
/// bits (living-systems.md, shared rule 1).
#[test]
fn voronoi() {
    Harness::new(&field::VORONOI)
        .seconds(0.25)
        .input(
            input!(field::VORONOI, "x"),
            Signal::from_fn(|frame| -1.0 + 3.0 * frame as f32 / 12_000.0),
        )
        .input(
            input!(field::VORONOI, "y"),
            Signal::from_fn(|frame| 0.5 - frame as f32 / 12_000.0),
        )
        .param(param!(field::VORONOI, "seeds"), 12.0)
        .param(param!(field::VORONOI, "drift"), 10.0)
        .param(param!(field::VORONOI, "seed"), 3.0)
        .tolerance(0.0)
        .check(reference!("voronoi"));
}
