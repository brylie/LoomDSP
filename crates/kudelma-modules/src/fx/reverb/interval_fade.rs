//! Shimmer's fade between its three intervals (reverb.md, rule 18).

/// How many intervals Shimmer has.
const COUNT: usize = 3;

/// Shimmer's interval weights and their fade. All three shifters run all
/// the time, so on a change the weights fade from where they are to the new
/// interval over the fade's length, with a raised cosine. They sum to 1 at
/// every frame, and nothing drops at once, even when a third interval comes
/// during a fade (rule 18). The Delay's [`Blend`](crate::fx::blend::Blend)
/// drops the smaller share instead; in the Reverb the path loops for
/// seconds, so a step there would be heard many times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct IntervalFade {
    /// The interval now, which a running fade moves to.
    now: u32,
    /// The weights when the running fade began, and the frames into it.
    fading: Option<([f32; COUNT], u32)>,
}

impl IntervalFade {
    /// At `now`, with no fade running.
    pub(super) const fn new(now: u32) -> Self {
        Self { now, fading: None }
    }

    /// The interval now.
    pub(super) fn now(&self) -> u32 {
        self.now
    }

    /// Moves to `to` over `length` frames, from the weights at this frame.
    /// A change to the interval now does nothing, so a fade under way runs
    /// on.
    pub(super) fn change(&mut self, to: u32, length: u32) {
        if to == self.now {
            return;
        }
        let start = self.weights(length).unwrap_or_else(|| Self::only(self.now));
        self.fading = Some((start, 0));
        self.now = to;
    }

    /// Each interval's weight at this frame while a fade runs; `None` when
    /// only the interval now plays.
    pub(super) fn weights(&self, length: u32) -> Option<[f32; COUNT]> {
        self.fading.map(|(start, n)| {
            let share = (0.5 - 0.5 * (core::f64::consts::PI * f64::from(n) / f64::from(length)).cos()) as f32;
            let end = Self::only(self.now);
            core::array::from_fn(|i| start[i] + share * (end[i] - start[i]))
        })
    }

    /// One frame on. The fade ends after frame `length`, where the interval
    /// now has all the weight.
    pub(super) fn advance(&mut self, length: u32) {
        self.fading = match self.fading {
            Some((start, n)) if n < length => Some((start, n + 1)),
            _ => None,
        };
    }

    /// The weights with all of it on `interval`.
    fn only(interval: u32) -> [f32; COUNT] {
        core::array::from_fn(|i| if i == interval as usize { 1.0 } else { 0.0 })
    }
}

#[cfg(test)]
mod tests;
