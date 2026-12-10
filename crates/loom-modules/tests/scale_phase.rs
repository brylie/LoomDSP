//! The active scale as a phase (module audit A-12,
//! `docs/research/2026-12-06-module-audit.md`): Scale and Tuning's `scale`
//! output, cabled to a Selector's `select` with Count set to the number of
//! scales, picks input k + 1 while scale k + 1 is active. Both read "which
//! one of N" the same way: 0 picks the first, and each 1 / N further picks
//! the next.

use loom_test::{Harness, Signal};

/// Frames rendered.
const FRAMES: usize = 1_000;

/// Next rises every 100 frames from frame 100. The first stays on scale 1,
/// so scale k + 1 (k from 0) is active from frame 100 (k + 1).
fn next() -> Signal {
    Signal::from_fn(|frame| f32::from(u8::from(frame > 0 && frame % 100 == 0)))
}

/// For 2 to 8 scales, the Selector follows the active scale: halfway
/// through each scale's turn it plays the input of the same number.
#[test]
fn the_active_scale_picks_the_same_selector_input() {
    for count in 2..=8_usize {
        let scales = Harness::new(&loom_modules::pitch::SCALE)
            .frames(FRAMES)
            .param("scales", count as f32)
            .input("clock", next())
            .render();
        let phase = scales.output("scale").to_vec();
        let selector = (1..=8).fold(
            Harness::new(&loom_modules::route::SELECTOR)
                .frames(FRAMES)
                .param("mode", 1.0)
                .param("count", count as f32)
                .param("fade", 0.0)
                .input("select", Signal::samples(phase)),
            |h, n| h.input(&format!("in{n}"), Signal::constant(n as f32 / 8.0)),
        );
        let out = selector.render().output("out").to_vec();
        for k in 0..count {
            let frame = 100 * (k + 1) + 50;
            assert_eq!(out[frame], (k + 1) as f32 / 8.0, "{count} scales, scale {}", k + 1);
        }
    }
}
