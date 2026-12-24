use super::*;
use kudelma_core::{input, param};

/// Reference render for `core.pattern.escape-time`: the probe sweeps across
/// the Mandelbrot set's edge at 2,000 steps per second, so Count, Escape,
/// and the orbit all move. Only `+`, `-`, and `*` on the orbit, so every
/// platform gives the same bits (living-systems.md, shared rule 1).
#[test]
fn escape_time() {
    Harness::new(&pattern::ESCAPE_TIME)
        .seconds(0.25)
        .input(
            input!(pattern::ESCAPE_TIME, "x"),
            Signal::from_fn(|frame| -1.0 + 2.0 * frame as f32 / 12_000.0),
        )
        .input(input!(pattern::ESCAPE_TIME, "y"), Signal::from_fn(|_| 0.3))
        .param(param!(pattern::ESCAPE_TIME, "rate"), 2_000.0)
        .param(param!(pattern::ESCAPE_TIME, "limit"), 32.0)
        .tolerance(0.0)
        .check(reference!("escape_time"));
}
