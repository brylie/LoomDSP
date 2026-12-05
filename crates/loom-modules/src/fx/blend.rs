//! The raised-cosine blend from one choice to another, shared by the
//! effects: the Delay's mode blend and Shimmer's interval blend
//! (delay-effect.md, rules 23 and 28).

/// A raised-cosine blend from one choice to another over `length` frames,
/// where a second change goes on from the share it finds, so it never
/// steps (rule 28).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Blend {
    /// The choice now, which a running blend fades in.
    now: u32,
    /// The choice fading out, and the frames into the blend.
    leaving: Option<(u32, u32)>,
}

impl Blend {
    /// At `now`, with no blend running.
    pub(crate) const fn new(now: u32) -> Self {
        Self { now, leaving: None }
    }

    /// The choice now.
    pub(crate) fn now(&self) -> u32 {
        self.now
    }

    /// The choice fading out, while a blend runs.
    pub(crate) fn leaving(&self) -> Option<u32> {
        self.leaving.map(|(choice, _)| choice)
    }

    /// Moves to `to`, over `length` frames. A change during a blend goes on
    /// from the blend's share: back to the choice fading out, the blend
    /// turns round; to a third choice, the one with the smaller share is
    /// dropped and `to` takes its place at the same share. True when `to`
    /// comes in afresh, so a stage of its own is cleared first; false on a
    /// turn back, and when `to` is the choice now.
    pub(crate) fn change(&mut self, to: u32, length: u32) -> bool {
        if to == self.now {
            return false;
        }
        let from = self.now;
        let (leaving, fresh) = match self.leaving {
            Some((before, n)) if before == to => (Some((from, length.saturating_sub(n))), false),
            // The choice fading out still has the larger share, so it stays.
            Some((before, n)) if 2 * n < length => (Some((before, n)), true),
            Some((_, n)) => (Some((from, length.saturating_sub(n))), true),
            None => (Some((from, 0)), true),
        };
        self.leaving = leaving;
        self.now = to;
        fresh
    }

    /// While a blend runs, the choice fading out and the share of the
    /// choice now: `(1 - cos(π n / length)) / 2` at frame n, from 0 to 1.
    pub(crate) fn level(&self, length: u32) -> Option<(u32, f32)> {
        self.leaving.map(|(from, n)| {
            let share = 0.5 - 0.5 * (core::f64::consts::PI * f64::from(n) / f64::from(length)).cos();
            (from, share as f32)
        })
    }

    /// One frame on. The blend ends after frame `length`, where the share
    /// is 1.
    pub(crate) fn advance(&mut self, length: u32) {
        self.leaving = match self.leaving {
            Some((from, n)) if n < length => Some((from, n + 1)),
            _ => None,
        };
    }
}

#[cfg(test)]
mod tests;
