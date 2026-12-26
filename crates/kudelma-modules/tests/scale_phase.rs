//! The active scale as a phase (module audit A-12,
//! `docs/research/2026-12-06-module-audit.md`): Scale and Tuning's `scale`
//! output, cabled to a Selector's `select` with Count set to the number of
//! scales, picks input k + 1 while scale k + 1 is active. Both read "which
//! one of N" the same way: 0 picks the first, and each 1 / N further picks
//! the next.

use crate::common;
use kudelma_core::{input, output, param};
use kudelma_modules::{pitch, route};
use kudelma_test::{Harness, Signal};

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
        let scales = Harness::new(&pitch::SCALE)
            .frames(FRAMES)
            .param(param!(pitch::SCALE, "scales"), count as f32)
            .input(input!(pitch::SCALE, "trigger"), next())
            .render();
        let phase = scales.output(output!(pitch::SCALE, "scale")).to_vec();
        let selector = common::selector_members().into_iter().zip(1..=8).fold(
            Harness::new(&route::SELECTOR)
                .frames(FRAMES)
                .param(param!(route::SELECTOR, "mode"), 1.0)
                .param(param!(route::SELECTOR, "count"), count as f32)
                .param(param!(route::SELECTOR, "fade"), 0.0)
                .input(input!(route::SELECTOR, "select"), Signal::samples(phase)),
            |h, (member, n)| h.input(member, Signal::constant(n as f32 / 8.0)),
        );
        let out = selector.render().output(output!(route::SELECTOR, "out")).to_vec();
        for k in 0..count {
            let frame = 100 * (k + 1) + 50;
            assert_eq!(out[frame], (k + 1) as f32 / 8.0, "{count} scales, scale {}", k + 1);
        }
    }
}
