//! The colour stages: what each mode does to the write on every pass
//! (delay-effect.md, rules 19 and 20).

use super::{ANALOG, DIFFUSE, Delay, Frame, Memory, Side, TAPE};
use loom_dsp::delay::Allpass;
use loom_dsp::echo;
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

/// The number of storage cells in Analog's clocked chain (rule 21).
const CELLS: f64 = 4096.0;
/// Analog's loop cutoff is held at or above this, in Hz.
const CHAIN_LOWEST_HZ: f32 = 1_500.0;
/// And at or below this, or 0.45 f_s if that is lower.
const CHAIN_HIGHEST_HZ: f32 = 16_000.0;
/// The two sections of a 4th-order Butterworth low-pass, as SVF dampings,
/// `1 / Q`. The poles of an order-N Butterworth low-pass sit at angles
/// `θ_k = (2k + 1) π / (2N)` on the unit circle (Smith, *Introduction to
/// Digital Filters*, "Butterworth Lowpass Poles and Zeros"). A pole pair
/// `-sin θ ± j cos θ` gives `s² + 2 sin θ s + 1`, so its damping is
/// `2 sin θ`: Q 1.3066 for θ = π/8 and Q 0.5412 for θ = 3π/8.
const CHAIN_DAMPINGS: [f32; 2] = [0.765_366_9, 1.847_759];
/// Analog's high-pass in the loop, which takes out the DC its even term
/// makes, in Hz.
const CHAIN_RUMBLE_HZ: f32 = 20.0;
/// Analog's roughness takes its input through the soft limit's shape with
/// this ceiling, so the polynomial stays where it rises (rule 21).
const ROUGH_CEILING: f32 = 1.5;
/// Each of the second and third harmonics on a full-scale sine, as a share
/// of the fundamental: 4% / √2, so the two give 4% distortion.
const ROUGH_HARMONIC: f32 = 0.028_284_272;
/// The fundamental of `u + a u² + b u³` on a full-scale sine is `1 + 3b/4`.
/// With `b = -4 h f` it is `f = 1 / (1 + 3h)`.
const ROUGH_FUNDAMENTAL: f32 = 1.0 / (1.0 + 3.0 * ROUGH_HARMONIC);
/// The second-order term: its harmonic is `a / 2` of a full-scale sine.
const ROUGH_A: f32 = 2.0 * ROUGH_HARMONIC * ROUGH_FUNDAMENTAL;
/// The third-order term: its harmonic is `-b / 4` of a full-scale sine.
const ROUGH_B: f32 = -4.0 * ROUGH_HARMONIC * ROUGH_FUNDAMENTAL;

/// Analog's loop cutoff for the time `seconds`: a third of the clock
/// `f_clock = N / (2T)`, held between 1.5 kHz and the lower of 16 kHz and
/// 0.45 f_s (rule 21).
pub(super) fn chain_cutoff(seconds: f64, sample_rate: f32) -> f32 {
    let clock = CELLS / (2.0 * seconds);
    ((clock / 3.0) as f32).clamp(CHAIN_LOWEST_HZ, CHAIN_HIGHEST_HZ.min(0.45 * sample_rate))
}

/// Analog's roughness: `p(u) = u + a u² + b u³` with `u = bend(x, 1, 1.5)`.
/// Exact below 1 in size, so a full-scale sine gets its 4%, and its input
/// never leaves the range where p rises, about -1.63 to 1.96 (rule 21).
pub(super) fn roughness(x: f32) -> f32 {
    let u = echo::bend(x, 1.0, ROUGH_CEILING);
    u + ROUGH_A * u * u + ROUGH_B * u * u * u
}

/// The colour stages: what each mode does on the write.
#[derive(Clone, Copy)]
pub(super) struct Colour {
    loss: svf::Coefficients,
    rumble: one_pole::Coefficients,
    /// Analog's two low-pass sections at the cutoff now.
    chain: [svf::Coefficients; 2],
    chain_rumble: one_pole::Coefficients,
}

impl Colour {
    /// The colour stages' settings at `sample_rate`. The loss's cutoff is
    /// held at 0.45 f_s.
    pub(super) fn new(sample_rate: f32) -> Self {
        let cutoff = TAPE_LOSS_HZ.min(0.45 * sample_rate);
        Self {
            loss: svf::Coefficients::new(cutoff, tape_loss_damping(cutoff, sample_rate), sample_rate),
            rumble: one_pole::Coefficients::new(TAPE_RUMBLE_HZ, sample_rate),
            chain: Self::chain(CHAIN_LOWEST_HZ, sample_rate),
            chain_rumble: one_pole::Coefficients::new(CHAIN_RUMBLE_HZ, sample_rate),
        }
    }

    /// Analog's two low-pass sections at `hz`.
    fn chain(hz: f32, sample_rate: f32) -> [svf::Coefficients; 2] {
        CHAIN_DAMPINGS.map(|damping| svf::Coefficients::new(hz, damping, sample_rate))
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
            ANALOG => {
                let low = side.chain_filters[0].tick(x, colour.chain[0]).low;
                let low = side.chain_filters[1].tick(low, colour.chain[1]).low;
                side.chain_rumble.tick(roughness(low), colour.chain_rumble).high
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
                ANALOG => {
                    side.chain_filters.iter_mut().for_each(svf::Svf::reset);
                    side.chain_rumble.reset();
                }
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
