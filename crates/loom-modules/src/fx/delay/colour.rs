//! The colour stages: what each mode does to the write on every pass
//! (delay-effect.md, rules 19 and 20).

use super::{DIFFUSE, Delay, Frame, Memory, Side, TAPE};
use loom_dsp::delay::Allpass;
use loom_dsp::filter::{one_pole, svf};

/// Tape's loss low-pass, Hz.
const TAPE_LOSS_HZ: f32 = 6_000.0;
/// The loss's damping with nothing else in the loop: Q 0.5, so 6 dB down
/// at its cutoff.
const TAPE_LOSS_DAMPING: f32 = 2.0;

/// The loss low-pass's damping at `sample_rate`, for a cutoff of `hz`.
/// The saturation's two-sample average is part of the loss: at low levels
/// it passes `cos(π f / f_s)` at f (Parker et al. 2016, section 4), so the
/// filter's Q is raised by its inverse, and the two together are 6 dB down
/// at the cutoff, as a Q of 0.5 alone is (delay-effect.md, rule 20). The
/// low-pass of a Svf passes `1 / damping` at its cutoff.
///
/// The damping is never below `sqrt(2)`, Q 0.707, the most a 12 dB/octave
/// low-pass takes with no peak. Below 24 kHz the full make-up would need
/// more, and at 8 and 11.025 kHz, where the cutoff is held at 0.45 f_s, it
/// would raise the Q to 3.2 and lift the saturation's harmonics near the
/// cutoff by about 7 dB.
fn tape_loss_damping(hz: f32, sample_rate: f32) -> f32 {
    (TAPE_LOSS_DAMPING * (core::f32::consts::PI * hz / sample_rate).cos()).max(core::f32::consts::SQRT_2)
}
/// Tape's high-pass, Hz.
const TAPE_RUMBLE_HZ: f32 = 40.0;

/// The colour stages: what each mode does on the write.
#[derive(Clone, Copy)]
pub(super) struct Colour {
    loss: svf::Coefficients,
    rumble: one_pole::Coefficients,
}

impl Colour {
    /// The colour stages' settings at `sample_rate`. The loss's cutoff is
    /// held at 0.45 f_s.
    pub(super) fn new(sample_rate: f32) -> Self {
        let cutoff = TAPE_LOSS_HZ.min(0.45 * sample_rate);
        Self {
            loss: svf::Coefficients::new(cutoff, tape_loss_damping(cutoff, sample_rate), sample_rate),
            rumble: one_pole::Coefficients::new(TAPE_RUMBLE_HZ, sample_rate),
        }
    }
}

impl Delay {
    /// One side's colour stage for `mode` (rules 19 and 20).
    pub(super) fn colour(
        colour: Colour,
        side: &mut Side,
        memory: &mut Memory,
        mode: u32,
        x: f32,
        frame: &Frame,
    ) -> f32 {
        match mode {
            TAPE => {
                let lost = side.loss.tick(side.shaper.tick(x), colour.loss).low;
                side.rumble.tick(lost, colour.rumble).high
            }
            DIFFUSE => {
                let mut y = x;
                for (diffuser, &length) in memory.diffusers.iter_mut().zip(&side.lengths) {
                    y = diffuser.tick(y, length as f64, frame.diffusion_gain);
                }
                y
            }
            _ => x,
        }
    }

    /// Clears one mode's colour stage on both sides, before it comes in.
    pub(super) fn clear_colour(&mut self, mode: u32) {
        for (side, memory) in self.sides.iter_mut().zip(&mut self.memory) {
            match mode {
                TAPE => {
                    side.shaper.reset();
                    side.loss.reset();
                    side.rumble.reset();
                }
                DIFFUSE => memory.diffusers.iter_mut().for_each(Allpass::reset),
                _ => {}
            }
        }
    }
}
