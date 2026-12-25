//! How long a hit's gate stays high: a share of its step, measured by the
//! phase or by the time between clocks. Euclidean Rhythm and Growing Pattern share
//! it, so their gates fall alike (`docs/design/p2-modules.md`, Euclidean
//! rhythm, Length; `docs/design/generators.md`, Growing Pattern).

/// When the gate of the hit playing now falls, taken as the hit starts.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fall {
    /// It holds to the end of the step: a length that reads 100%, or a Clock
    /// mode hit with no measurement yet.
    AtStepEnd,
    /// It falls once the phase is this far from `entry`, both in steps.
    Phase {
        /// The phase times the steps, where the hit started.
        entry: f32,
        /// The steps the hit started with.
        steps: f32,
        /// The share of a step.
        length: f32,
    },
    /// It falls once this many frames have passed since the entering clock.
    /// It counts its own frames, so a clock that enters no step, after a
    /// change to Phase mode, does not restart it.
    Clock {
        /// Length times the time between the last two clocks, in frames.
        frames: f64,
        /// Frames since the hit started.
        elapsed: u64,
    },
}

/// The length of a hit's gate, and the clock measurement it needs.
#[derive(Debug, Clone)]
pub(crate) struct HitLength {
    /// How the gate of the hit playing now falls.
    fall: Fall,
    /// Frames since the last rising edge on `clock`, or `None` before the
    /// first one since start.
    since_clock: Option<u64>,
    /// The frames between the last two clocks, or `None` before two clocks
    /// since start. A `reset` input keeps it.
    clock_interval: Option<u64>,
}

impl HitLength {
    /// Before any clock or hit.
    pub(crate) const fn new() -> Self {
        Self {
            fall: Fall::AtStepEnd,
            since_clock: None,
            clock_interval: None,
        }
    }

    /// Forgets the hit and the clock measurement, as a new module.
    pub(crate) fn reset(&mut self) {
        *self = Self::new();
    }

    /// Takes one frame of the clock input: every clock is measured, in every
    /// mode, so a reset on each bar does not lose the measurement.
    pub(crate) fn clock(&mut self, rose: bool) {
        if rose {
            // `since` counts the frames after the last clock, so the time
            // from clock to clock is one more.
            if let Some(since) = self.since_clock {
                self.clock_interval = Some(since.saturating_add(1));
            }
            self.since_clock = Some(0);
        } else if let Some(since) = self.since_clock.as_mut() {
            *since = since.saturating_add(1);
        }
    }

    /// A hit starts on this frame, with `length` of a step (0.01 to 1):
    /// `clocked` when the step came from a clock, and `phase` and `steps`
    /// the phase input and the steps it was entered with.
    pub(crate) fn start(&mut self, clocked: bool, phase: f32, steps: u32, length: f32) {
        // Every value the knob reads as 100% holds the step, so the panel and
        // the help text agree with what plays.
        self.fall = if kudelma_core::percent_points(length) >= 100.0 {
            Fall::AtStepEnd
        } else if clocked {
            self.clock_interval.map_or(Fall::AtStepEnd, |frames| Fall::Clock {
                frames: f64::from(length) * frames as f64,
                elapsed: 0,
            })
        } else {
            // The entry frame has a finite phase: a bad one enters no step.
            let steps = steps as f32;
            Fall::Phase {
                entry: kudelma_dsp::phase::wrap(phase) * steps,
                steps,
                length,
            }
        };
    }

    /// Whether the gate falls on this frame, inside its step. Called once
    /// for each frame after the hit's first while its gate is high.
    pub(crate) fn falls(&mut self, phase: f32) -> bool {
        match &mut self.fall {
            Fall::AtStepEnd => false,
            // A bad phase holds the step, and the gate with it.
            Fall::Phase { entry, steps, length } => {
                phase.is_finite() && (kudelma_dsp::phase::wrap(phase) * *steps - *entry).abs() >= *length
            }
            Fall::Clock { frames, elapsed } => {
                *elapsed = elapsed.saturating_add(1);
                *elapsed as f64 >= *frames
            }
        }
    }
}
