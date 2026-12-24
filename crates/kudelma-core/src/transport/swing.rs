//! Swing: where a cycle stands in its pair, and the swung phase from that
//! place (`docs/design/clock.md`, Clock details, Swing; explainer
//! `docs/learn/phase-and-cycles.md`, Swing).
//!
//! The cycle grid counts from position 0, as the rate phase does. Only the
//! numbering of the pairs restarts at each bar line: the cycles that start
//! inside a bar are numbered from the first one, cycles 0 and 1 form a pair,
//! then 2 and 3, and a cycle whose partner would start in the next bar is
//! straight. All of it is a function of the position alone, so it is the same
//! at any block size and needs no state.

use kudelma_dsp::phase::warp::skew_at_corner;

use super::TransportInfo;

/// How near a whole number a count of bars must be to count as one. Cycle
/// lengths and bar lengths are ratios of small whole numbers, so a cycle that
/// starts on a bar line gives a whole number of bars up to a rounding error
/// far below this, and one that does not is at least 1/32768 of a bar from it
/// (16 times a dotted 1/32 in a bar of 32/1).
const BAR_TOLERANCE: f64 = 1e-6;

/// Where a cycle stands in its pair at one frame: from
/// [`TransportInfo::swing_at`]. The phase for a swing share comes from
/// [`SwingPlace::phase`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingPlace {
    /// The number of the pair's first cycle, from position 0.
    pair: i64,
    /// How far through the pair, in cycles: 0 up to 2 in a pair, 0 up to 1
    /// in a straight cycle.
    cycles: f64,
    /// True when the cycle has a partner, so the swing moves it.
    paired: bool,
    /// True under a transport limit, where a phase that rounds up to 1 is
    /// held just below it.
    limited: bool,
}

impl SwingPlace {
    /// The number of the first cycle of this pair, counted from position 0:
    /// the same on every frame of the pair, and new on the first frame of the
    /// next one. A module that holds its swing for a pair reads it again
    /// when this changes. A straight cycle is a pair of its own.
    pub fn pair(&self) -> i64 {
        self.pair
    }

    /// The phase of the cycle at this place, for a swing `share` above 0
    /// and below 1: the share of the pair that its first cycle takes. A share
    /// of 0.5 is even, and two thirds is 2:1.
    ///
    /// Across the pair a place `u` runs from 0 to 1. The first cycle's phase
    /// is `u / share` and the second's `(u - share) / (1 - share)`: the
    /// Warp module's skew with its corner at the share. The sums are in `f64`
    /// and the result is rounded to `f32` once. A straight cycle's phase is
    /// the rate phase, [`TransportInfo::phase_at`], bit for bit.
    ///
    /// A phase that rounds up to 1 is the start of the next cycle, 0, except
    /// under a transport limit, where it is held just below 1, as the rate
    /// phase is.
    pub fn phase(&self, share: f64) -> f32 {
        let place = if self.paired {
            let u = 0.5 * self.cycles;
            let half = 2.0 * skew_at_corner(u, share);
            if u < share { half } else { half - 1.0 }
        } else {
            self.cycles
        };
        let phase = place as f32;
        if phase < 1.0 {
            phase
        } else if self.limited {
            1.0_f32.next_down()
        } else {
            0.0
        }
    }
}

impl TransportInfo {
    /// Where a cycle of `beats` quarter notes stands in its swing pair at
    /// frame `frame` of this call. Pairs are counted from each bar line, and
    /// a cycle with no partner in its bar is straight
    /// (`docs/design/clock.md`, Swing). It reads the position as
    /// [`TransportInfo::phase_at`] does, held below the next cycle under a
    /// limit.
    pub fn swing_at(&self, frame: usize, beats: f64) -> SwingPlace {
        let position = self.position_at(frame) / beats;
        let position = self
            .limit
            .map_or(position, |next| position.min((next / beats).next_down()));
        // The exact `f64` remainder: a phase that rounds up to 1 in `f32`
        // becomes the next cycle's 0 in `SwingPlace::phase`, as in `cycle`.
        let index = position.floor();
        let within = position - index;
        let index = index as i64;
        // The length of a cycle in bars, and the bar each cycle starts in.
        let ratio = beats / self.quarters_per_bar;
        let bar_of = |k: i64| (k as f64 * ratio + BAR_TOLERANCE).floor();
        let bar = bar_of(index);
        // The first cycle that starts in this bar.
        let first = ((bar - BAR_TOLERANCE) / ratio).ceil() as i64;
        let limited = self.limit.is_some();
        if (index - first).rem_euclid(2) == 1 {
            SwingPlace {
                pair: index - 1,
                cycles: 1.0 + within,
                paired: true,
                limited,
            }
        } else {
            SwingPlace {
                pair: index,
                cycles: within,
                paired: bar_of(index + 1) == bar,
                limited,
            }
        }
    }
}

#[cfg(test)]
mod tests;
