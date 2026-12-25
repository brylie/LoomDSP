//! The colour stages: what each mode does to the write on every pass
//! (delay-effect.md, rules 19 to 22).

use super::{ANALOG, DIFFUSE, Delay, Frame, Memory, REVERSE, SHIMMER, Side, TAPE};
use kudelma_dsp::delay::Allpass;
use kudelma_dsp::echo;
use kudelma_dsp::filter::{butterworth_dampings, one_pole, svf};
use kudelma_dsp::tape::LossCoefficients;

/// Tape's loss low-pass, Hz.
const TAPE_LOSS_HZ: f32 = 6_000.0;
/// Tape's high-pass, Hz.
const TAPE_RUMBLE_HZ: f32 = 40.0;

/// The number of storage cells in Analog's clocked chain (rule 21).
const CELLS: f64 = 4096.0;
/// Analog's loop cutoff is held at or above this, in Hz.
const CHAIN_LOWEST_HZ: f32 = 1_500.0;
/// And at or below this, or 0.45 f_s if that is lower.
const CHAIN_HIGHEST_HZ: f32 = 16_000.0;
/// The high-pass in Analog's and Reverse's loops, in Hz. Analog's takes out
/// the DC its even term makes; Reverse plays DC and the lowest lows at a
/// gain of 1, so a loop at full feedback would hold them (rule 22).
const LOOP_RUMBLE_HZ: f32 = 20.0;
/// Analog's loop cutoff for the time `seconds`: a third of the clock
/// `f_clock = N / (2T)`, held between 1.5 kHz and the lower of 16 kHz and
/// 0.45 f_s (rule 21).
pub(super) fn chain_cutoff(seconds: f64, sample_rate: f32) -> f32 {
    let clock = CELLS / (2.0 * seconds);
    ((clock / 3.0) as f32).clamp(CHAIN_LOWEST_HZ, CHAIN_HIGHEST_HZ.min(0.45 * sample_rate))
}

/// The colour stages: what each mode does on the write.
#[derive(Clone, Copy)]
pub(super) struct Colour {
    /// Tape's loss (rule 20).
    tape: LossCoefficients,
    /// Analog's two low-pass sections at the cutoff now.
    chain: [svf::Coefficients; 2],
    /// The 20 Hz high-pass of Analog's, Reverse's, and Shimmer's loops.
    loop_rumble: one_pole::Coefficients,
}

impl Colour {
    /// The colour stages' settings at `sample_rate`.
    pub(super) fn new(sample_rate: f32) -> Self {
        Self {
            tape: LossCoefficients::new(TAPE_LOSS_HZ, TAPE_RUMBLE_HZ, sample_rate),
            chain: Self::chain(CHAIN_LOWEST_HZ, sample_rate),
            loop_rumble: one_pole::Coefficients::new(LOOP_RUMBLE_HZ, sample_rate),
        }
    }

    /// Analog's two low-pass sections at `hz`: together a 4th-order
    /// Butterworth, Q 1.3066 then Q 0.5412 (rule 21).
    fn chain(hz: f32, sample_rate: f32) -> [svf::Coefficients; 2] {
        butterworth_dampings::<2>().map(|damping| svf::Coefficients::new(hz, damping, sample_rate))
    }
}

impl Delay {
    /// One side's colour stage for `mode` (rules 19 to 21).
    pub(super) fn colour(
        colour: Colour,
        side: &mut Side,
        memory: &mut Memory,
        mode: u32,
        x: f32,
        frame: &Frame,
    ) -> f32 {
        match mode {
            TAPE => side.tape.tick(x, colour.tape),
            ANALOG => {
                let low = side.chain_filters[0].tick(x, colour.chain[0]).low;
                let low = side.chain_filters[1].tick(low, colour.chain[1]).low;
                side.chain_rumble.tick(echo::roughness(low), colour.loop_rumble).high
            }
            REVERSE => side.reverse_rumble.tick(x, colour.loop_rumble).high,
            SHIMMER => side.shimmer_rumble.tick(x, colour.loop_rumble).high,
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
                TAPE => side.tape.reset(),
                DIFFUSE => memory.diffusers.iter_mut().for_each(Allpass::reset),
                ANALOG => {
                    side.chain_filters.iter_mut().for_each(svf::Svf::reset);
                    side.chain_rumble.reset();
                }
                REVERSE => side.reverse_rumble.reset(),
                SHIMMER => side.shimmer_rumble.reset(),
                _ => {}
            }
        }
    }

    /// Moves Analog's loop cutoff with the clock: the gliding time of the
    /// last tap, or `total` on the frame the heads settle. The filters'
    /// settings change only when the cutoff moves by more than 0.1%, so a
    /// head at rest computes nothing (rule 21).
    pub(super) fn follow_the_clock(&mut self, total: f64) {
        let heads = &self.sides[0].heads;
        let samples = if self.settle {
            total
        } else {
            heads.delay() + heads.moving_to().shift()
        };
        let hz = chain_cutoff(samples / self.rate, self.sample_rate);
        if self.chain_hz.is_nan() || (hz - self.chain_hz).abs() > 0.001 * self.chain_hz {
            self.chain_hz = hz;
            self.colour.chain = Colour::chain(hz, self.sample_rate);
        }
    }
}

#[cfg(test)]
mod tests;
