//! The reduced-motion band's memory (module-faces.md, The band): the lowest
//! and highest reading of each quarter second, four quarters, in a fixed
//! ring. The band it gives changes only when a quarter ends, so at most
//! every 250 ms, and keeping it allocates nothing.

use crate::motion::STEP;
use std::time::Instant;

/// The lowest and highest reading of each of the last four quarter seconds,
/// and of the quarter now running. Plain data, with the time passed in.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct BandRing {
    /// The four quarters that ended last, oldest first. `None` before one
    /// ended.
    quarters: [Option<[f32; 2]>; 4],
    /// The quarter now running, and when it started.
    current: Option<([f32; 2], Instant)>,
    /// The last reading: a quarter with no reading in it held this value.
    last: f32,
    /// The range of the quarters that ended, which is what shows.
    shown: Option<[f32; 2]>,
}

impl BandRing {
    /// Takes a reading at `now`. A reading that is not a finite number is
    /// left out. Quarters that ended since the last reading close first,
    /// and a quarter with no reading holds the last one.
    pub(crate) fn push(&mut self, reading: f32, now: Instant) {
        if !reading.is_finite() {
            return;
        }
        let Some((span, started)) = self.current else {
            self.current = Some(([reading, reading], now));
            self.last = reading;
            self.shown = Some([reading, reading]);
            return;
        };
        let ended = (now.saturating_duration_since(started).as_nanos() / STEP.as_nanos()) as u32;
        // After a gap of more than a second, nothing in the ring is from
        // the last second: it starts again from this reading.
        if ended >= 5 {
            *self = Self::default();
            self.push(reading, now);
            return;
        }
        let (mut span, mut started) = (span, started);
        // At most four quarters matter: more empties the whole ring.
        for n in 0..ended.min(4) {
            self.quarters.rotate_left(1);
            self.quarters[3] = Some(if n == 0 { span } else { [self.last, self.last] });
        }
        if ended > 0 {
            started += STEP * ended;
            span = [self.last, self.last];
            self.shown = self
                .quarters
                .iter()
                .flatten()
                .copied()
                .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]);
        }
        span = [span[0].min(reading), span[1].max(reading)];
        self.current = Some((span, started));
        self.last = reading;
    }

    /// The lowest and highest reading of the last second, as it shows:
    /// it changes only when a quarter ends. `None` before any reading.
    pub(crate) fn range(&self) -> Option<[f32; 2]> {
        self.shown
    }
}

#[cfg(test)]
mod tests;
