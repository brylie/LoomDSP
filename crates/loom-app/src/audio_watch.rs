//! The audio watcher: reads the audio callback stats off the UI thread, and
//! wakes the UI only when something it shows or acts on changes (#90).
//!
//! A timer that sent the UI a message twice a second, to keep the stats bar
//! fresh, would wake an idle patch for nothing (`docs/design/panels.md`,
//! Redraw). This thread reads the numbers and sends a message only when
//! the stats bar would show something new, or when the audio callbacks stop
//! (`docs/design/device-changes.md`, Audio device loss).

use crate::alerts::{GrowthAlarm, Severity};
use crate::watcher::Outlet;
use loom_core::EngineStats;
use loom_host_desktop::{CallbackStats, StatsSnapshot};
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// How often the thread reads the stats: four times a second, the rate the
/// app checks for a stalled device.
pub const INTERVAL: Duration = Duration::from_millis(250);

/// The load is read every second read, so its number changes at most twice
/// a second, as with the old timer. Dropouts show at once.
const LOAD_EVERY: u32 = 2;

/// What the UI hears from the watcher.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// What the stats bar shows changed: the load, its maximum, the dropout
    /// count, the dropout alarm, or the telemetry drops. `dropouts` is the
    /// count, and `at` the time the watcher read it, so the UI's alarm
    /// ends at the same time as the watcher's.
    Stats {
        /// Callbacks that overran, plus stream errors.
        dropouts: u64,
        /// When the watcher read the count.
        at: Instant,
        /// Peak callback load in this tick, for the warning colour.
        peak: f64,
        /// Highest tick peak in the last ten seconds.
        max: f64,
        /// The bar says the output silenced bad samples. The watcher owns
        /// this timing: it wakes the UI only when the bar changes, so a timer
        /// in the UI would end the warning while bad samples continue.
        silenced: bool,
        /// The bar says the output clipped.
        clipped: bool,
    },
    /// The callbacks did not advance since the last read, or the stream
    /// reported an error. The UI checks for device loss.
    Stalled {
        /// Callbacks so far.
        callbacks: u64,
        /// When the watcher last saw the count grow.
        advanced: Instant,
    },
}

/// What the stats bar shows of the audio stats. Two reads with the same
/// `Shown` draw the same bar.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    /// The load text, as the bar shows it.
    load: String,
    severity: Severity,
    dropouts: u64,
    alarm: bool,
    telemetry_dropped: u64,
    silenced: bool,
    clipped: bool,
}

/// What the watcher reads from the engine's stats.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EngineRead {
    /// Meter and scope readings dropped.
    pub telemetry_dropped: u64,
    /// Output samples silenced so far.
    pub silenced: u64,
    /// Output samples clipped so far.
    pub clipped: u64,
}

impl EngineRead {
    /// Reads the engine's stats.
    fn of(engine: &EngineStats) -> Self {
        Self {
            telemetry_dropped: engine.dropped_meters.load(Ordering::Relaxed)
                + engine.dropped_scope.load(Ordering::Relaxed)
                + engine.dropped_pairs.load(Ordering::Relaxed),
            silenced: engine.output_silenced.load(Ordering::Relaxed),
            clipped: engine.output_clipped.load(Ordering::Relaxed),
        }
    }
}

/// The watcher's state between reads. Plain data with the time passed in,
/// so tests drive it with a fake clock.
pub struct Watcher {
    callbacks: u64,
    advanced: Instant,
    dropouts: GrowthAlarm,
    silenced: GrowthAlarm,
    clipped: GrowthAlarm,
    shown: Option<Shown>,
    /// The last `Stats` event was dropped, so the next read sends again.
    unsent: bool,
    reads: u32,
    peaks: VecDeque<(Instant, f64)>,
    current_peak: f64,
    current_max: f64,
}

impl Watcher {
    /// A watcher that has seen no callbacks yet, started at `now`.
    pub fn new(now: Instant) -> Self {
        Self {
            callbacks: 0,
            advanced: now,
            dropouts: GrowthAlarm::default(),
            silenced: GrowthAlarm::default(),
            clipped: GrowthAlarm::default(),
            shown: None,
            unsent: false,
            reads: 0,
            peaks: VecDeque::new(),
            current_peak: 0.0,
            current_max: 0.0,
        }
    }

    /// A `Stats` event could not reach the UI. The output warnings live only
    /// in these events, so the next read must send again.
    pub fn stats_not_sent(&mut self) {
        self.unsent = true;
    }

    /// Takes one read of the stats and returns what the UI must hear.
    /// `telemetry_dropped` is the engine's count of dropped telemetry.
    #[cfg(test)]
    pub fn read(&mut self, stats: &StatsSnapshot, telemetry_dropped: u64, now: Instant) -> Vec<Event> {
        let engine = EngineRead {
            telemetry_dropped,
            ..EngineRead::default()
        };
        self.read_peak(stats, stats.last_load, engine, now)
    }

    /// Reads a tick peak taken atomically from all audio callbacks.
    pub fn read_peak(&mut self, stats: &StatsSnapshot, peak: f64, engine: EngineRead, now: Instant) -> Vec<Event> {
        let mut events = Vec::new();
        self.silenced.update(engine.silenced, now);
        self.clipped.update(engine.clipped, now);
        if stats.is_dead || stats.callbacks == self.callbacks {
            events.push(Event::Stalled {
                callbacks: stats.callbacks,
                advanced: self.advanced,
            });
        } else {
            self.callbacks = stats.callbacks;
            self.advanced = now;
        }

        let dropouts = stats.overruns + stats.stream_errors;
        self.dropouts.update(dropouts, now);
        self.reads = self.reads.wrapping_add(1);
        if self.reads.is_multiple_of(LOAD_EVERY) {
            self.current_peak = peak;
            self.peaks.push_back((now, peak));
            while self
                .peaks
                .front()
                .is_some_and(|(at, _)| now.duration_since(*at) >= Duration::from_secs(10))
            {
                self.peaks.pop_front();
            }
            self.current_max = self.peaks.iter().map(|(_, value)| *value).fold(0.0, f64::max);
        }
        let load = match &self.shown {
            Some(old) if !self.reads.is_multiple_of(LOAD_EVERY) => old.load.clone(),
            _ => crate::snapshot::load_text(stats.last_load, self.current_max),
        };
        let shown = Shown {
            load,
            severity: crate::alerts::load_severity(self.current_peak),
            dropouts,
            alarm: self.dropouts.severity(now) == Severity::Alarm,
            telemetry_dropped: engine.telemetry_dropped,
            silenced: self.silenced.severity(now) == Severity::Alarm,
            clipped: self.clipped.severity(now) == Severity::Alarm,
        };
        let (silenced, clipped) = (shown.silenced, shown.clipped);
        // The first read only learns what the bar shows: the UI drew it
        // when it started. A warning is the exception. Each stream gets a new
        // engine, so its counts are new, and the UI cannot know of them yet.
        let changed = match &self.shown {
            Some(old) => *old != shown,
            None => silenced || clipped,
        };
        if changed || self.unsent {
            self.unsent = false;
            events.push(Event::Stats {
                dropouts,
                at: now,
                peak: self.current_peak,
                max: self.current_max,
                silenced,
                clipped,
            });
        }
        self.shown = Some(shown);
        events
    }
}

/// The stats to watch: one audio stream's and the engine's. A new stream
/// has new stats, so the watcher restarts with it.
#[derive(Clone)]
pub struct Watch {
    /// The audio stream's callback stats.
    pub stats: Arc<CallbackStats>,
    /// The engine's stats, for dropped telemetry.
    pub engine: Arc<EngineStats>,
    /// The generation of the engine it watches, sent with each event.
    pub generation: u64,
}

impl Watch {
    /// Takes one read from the live stream and engine for the watcher.
    pub(crate) fn poll(&self, watcher: &mut Watcher, now: Instant) -> Vec<Event> {
        let peak = if (watcher.reads + 1).is_multiple_of(LOAD_EVERY) {
            self.stats.take_peak_since_read()
        } else {
            0.0
        };
        watcher.read_peak(&self.stats.snapshot(), peak, EngineRead::of(&self.engine), now)
    }
}

impl Hash for Watch {
    fn hash<H: Hasher>(&self, state: &mut H) {
        "loom-app audio watch".hash(state);
        (Arc::as_ptr(&self.stats) as usize).hash(state);
        (Arc::as_ptr(&self.engine) as usize).hash(state);
        self.generation.hash(state);
    }
}

/// Reads the stats every [`INTERVAL`] and yields the events the UI must
/// hear. The thread stops when its watcher handle drops. The end of the
/// dropout alarm ([`crate::alerts::DROPOUT_ALARM`]) is an event too, so the
/// bar turns back from red without a timer on the UI thread.
pub fn run(watch: &Watch, tx: Outlet<(u64, Event)>) {
    {
        let mut watcher = Watcher::new(Instant::now());
        while !tx.is_closed() {
            for event in watch.poll(&mut watcher, Instant::now()) {
                let stats = matches!(event, Event::Stats { .. });
                match tx.try_send((watch.generation, event)) {
                    Ok(()) => {}
                    // The UI is busy. The output warnings reach it only
                    // through these events, so the next read sends again.
                    Err(e) if e.is_full() => {
                        if stats {
                            watcher.stats_not_sent();
                        }
                    }
                    Err(_) => return,
                }
            }
            std::thread::sleep(INTERVAL);
        }
    }
}

#[cfg(test)]
mod tests;
