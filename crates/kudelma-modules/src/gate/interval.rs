//! The time from one gate to the next, which Repeater's Fit and Gate
//! Shaper's Percent both measure (`docs/design/logic-and-gate-tools.md`,
//! The time between gates).

/// How many times the last measure a gap may be before it reads as a pause
/// and not as the rhythm.
const PAUSE: u64 = 4;

/// Measures the frames from each rising edge of a gate to the next.
///
/// A module cannot know when the next gate comes, so this is the last gap,
/// not the one that runs. After a change of tempo, one gate uses the old
/// one.
#[derive(Clone, Debug, Default)]
pub(crate) struct GateInterval {
    /// The frame of the last rising edge.
    last: Option<u64>,
    /// The last gap that counted, in frames.
    measured: Option<u64>,
    /// True when the last gap was left out as a pause.
    paused: bool,
}

impl GateInterval {
    /// Takes a rising edge on frame `now`, and gives the time between gates,
    /// in frames: `None` until a second gate has come.
    ///
    /// A gap over [`PAUSE`] times the last measure is left out once, so the
    /// first gate after a long rest is not stretched over the rest. When the
    /// next gap is long too, the rhythm has slowed down, and it counts.
    pub(crate) fn rose(&mut self, now: u64) -> Option<u64> {
        if let Some(last) = self.last.replace(now) {
            // Two edges are never on one frame, so the gap is at least 1.
            let gap = now.saturating_sub(last);
            let long = self
                .measured
                .is_some_and(|measured| gap > measured.saturating_mul(PAUSE));
            self.paused = long && !self.paused;
            if !self.paused {
                self.measured = Some(gap);
            }
        }
        self.measured
    }

    /// Back to no measure, for `Module::reset`. A trigger on a module's
    /// `reset` input keeps the measure.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
