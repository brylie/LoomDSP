//! Data from the audio thread for live views: meters, scopes, and pairs of
//! signals (FR-VIS-04).
//!
//! The UI asks to watch an output port with [`Controller::add_probe`]. The
//! next [`Controller::commit`] compiles the probe into the schedule. After
//! each internal block, the engine reads the probed buffers and pushes
//! fixed-size messages into three bounded queues: one for meter readings, one
//! for scope samples, and one for paired samples. The control thread reads them
//! through [`Telemetry`].
//!
//! Telemetry may be lost, edits may not (NFR-RT-07). When a queue is full the
//! engine drops the new message and counts it in
//! [`EngineStats`](crate::EngineStats). It never waits.
//!
//! [`Controller::add_probe`]: crate::Controller::add_probe
//! [`Controller::commit`]: crate::Controller::commit

use crate::graph::{InputRef, ModuleId, OutputRef};
use rtrb::{Consumer, Producer};
use std::fmt;

/// Number of samples in one [`ScopeChunk`].
pub const SCOPE_CHUNK: usize = 64;

/// Number of frames in one [`PairChunk`]. The same byte size as a scope chunk.
pub const PAIR_CHUNK: usize = 32;

/// Identifies a probe. Returned by [`Controller::add_probe`].
///
/// [`Controller::add_probe`]: crate::Controller::add_probe
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProbeId(pub u32);

impl fmt::Display for ProbeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "probe {}", self.0)
    }
}

/// What a probe watches: an output port, what an Audio Out module plays, or
/// one of the transport's two phases, which no output carries but every
/// unpatched phase input reads
/// (telemetry.md, How it works, step 3; module-faces.md, A probe on the
/// transport's phases). While a probe names a transport phase, the compiler
/// keeps that phase's buffer, so the engine fills it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProbeTarget {
    /// An output port.
    Output(OutputRef),
    /// The transport's bar phase: 0 to 1 once per bar.
    BarPhase,
    /// The transport's beat phase: 0 to 1 once per beat, the note value of the time signature's bottom number.
    BeatPhase,
    /// What an audio output module plays: on each side, the sum of every voice
    /// in its cable, before the output safety stage. A meter only
    /// (telemetry.md, How it works, step 3).
    Played(ModuleId),
}

impl ProbeTarget {
    /// The output it watches, if it watches one.
    pub fn output(self) -> Option<OutputRef> {
        match self {
            Self::Output(output) => Some(output),
            Self::BarPhase | Self::BeatPhase | Self::Played(_) => None,
        }
    }

    /// The module it watches, if it watches one. Removing the module removes
    /// the probe.
    pub fn module(self) -> Option<ModuleId> {
        match self {
            Self::Output(output) => Some(output.module),
            Self::Played(module) => Some(module),
            Self::BarPhase | Self::BeatPhase => None,
        }
    }
}

impl From<OutputRef> for ProbeTarget {
    /// Watches an output port.
    fn from(output: OutputRef) -> Self {
        Self::Output(output)
    }
}

/// What a probe sends back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeKind {
    /// Peak and RMS once per block. Cheap: one small message per block.
    Meter,
    /// Every sample, in chunks of [`SCOPE_CHUNK`]. About 750 messages per
    /// second at 48 kHz, so only probe what is on screen.
    Scope,
    /// Both of the above.
    MeterAndScope,
}

impl ProbeKind {
    /// True if this probe sends meter readings.
    pub fn meter(self) -> bool {
        matches!(self, Self::Meter | Self::MeterAndScope)
    }

    /// True if this probe sends scope samples.
    pub fn scope(self) -> bool {
        matches!(self, Self::Scope | Self::MeterAndScope)
    }
}

/// Peak and RMS of one probed port over one block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterReading {
    /// The probe.
    pub probe: ProbeId,
    /// Engine frame of the block's first sample, counted from engine start.
    pub frame: u64,
    /// Frames in the block.
    pub frames: u32,
    /// Largest absolute sample value.
    pub peak: f32,
    /// Root mean square of the samples.
    pub rms: f32,
    /// Peak and RMS of the right channel, when the port is stereo.
    pub right: Option<(f32, f32)>,
    /// The block's last sample, signed, as it is in the buffer: voice 1, or
    /// the left side of a stereo port. A face places a dot or a hand at it
    /// with no scope probe (module-faces.md, The probe's reading).
    pub last: f32,
}

/// Consecutive samples from one probed port.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeChunk {
    /// The probe.
    pub probe: ProbeId,
    /// Engine frame of `samples[0]`, counted from engine start. A gap between
    /// chunks of the same probe means chunks were dropped.
    pub frame: u64,
    /// Number of valid samples. Blocks are split into chunks of
    /// [`SCOPE_CHUNK`], so the last chunk of a block can be shorter.
    pub len: u32,
    /// The samples. Only the first `len` are valid.
    pub samples: [f32; SCOPE_CHUNK],
}

impl ScopeChunk {
    /// The valid samples.
    pub fn samples(&self) -> &[f32] {
        &self.samples[..self.len as usize]
    }
}

/// What a [`PairChunk`] holds, and how to find a gap between two chunks
/// (`docs/design/telemetry.md`, Paired probes and State probes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairKind {
    /// One pair per engine frame from two outputs, starting at the chunk's
    /// `frame`. A gap in frames means chunks were dropped.
    Ports,
    /// Points of a module's own state, as many as it made. `first` counts
    /// the probe's points from when it started, so a gap in it means points
    /// or chunks were dropped.
    State {
        /// The number of the chunk's first point.
        first: u64,
    },
}

/// Consecutive pairs of a paired probe or a state probe: `x` and `y`
/// interleaved, so both values of a pair always come from the same block, the
/// same chunk, and the same push (`docs/design/telemetry.md`, Paired probes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PairChunk {
    /// The probe.
    pub probe: ProbeId,
    /// Engine frame of the first pair, counted from engine start. For a state
    /// probe, the first frame of the block that made the points.
    pub frame: u64,
    /// Pairs from two outputs, or points of a module's state.
    pub kind: PairKind,
    /// Number of valid frames.
    pub len: u32,
    /// `x` then `y` for each frame. Only the first `len` frames are valid.
    pub values: [f32; PAIR_CHUNK * 2],
}

impl PairChunk {
    /// The valid frames, each as `[x, y]`.
    pub fn pairs(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.values[..self.len as usize * 2].as_chunks::<2>().0.iter().copied()
    }
}

/// What a paired probe reads: two outputs, or a module's own state, never
/// both (`docs/design/telemetry.md`, Paired probes and State probes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PairProbe {
    /// Two outputs, one pair per frame.
    Ports {
        /// The output drawn across.
        x: OutputRef,
        /// The output drawn up.
        y: OutputRef,
        /// The input that feeds `y`. With no cable in it and a stereo `x`,
        /// the pair reads the two sides of `x`.
        y_input: Option<InputRef>,
    },
    /// The points of a module's state ([`Module::state_points`](crate::Module::state_points)),
    /// from its first voice.
    State(crate::ModuleId),
}

impl PairProbe {
    /// The modules the probe reads, which stay scheduled while it lives.
    pub fn modules(self) -> impl Iterator<Item = crate::ModuleId> {
        let (a, b) = match self {
            Self::Ports { x, y, .. } => (x.module, Some(y.module)),
            Self::State(module) => (module, None),
        };
        std::iter::once(a).chain(b)
    }
}

/// Reads telemetry on the control thread. Returned by
/// [`create_engine`](crate::create_engine).
///
/// Drain it regularly, for example once per UI frame. If it is not drained,
/// the queues fill up and new telemetry is dropped. Audio is not affected.
pub struct Telemetry {
    meters: Consumer<MeterReading>,
    scope: Consumer<ScopeChunk>,
    pairs: Consumer<PairChunk>,
}

impl Telemetry {
    pub(crate) fn new(meters: Consumer<MeterReading>, scope: Consumer<ScopeChunk>, pairs: Consumer<PairChunk>) -> Self {
        Self { meters, scope, pairs }
    }

    /// The oldest waiting meter reading.
    pub fn pop_meter(&mut self) -> Option<MeterReading> {
        self.meters.pop().ok()
    }

    /// The oldest waiting scope chunk.
    pub fn pop_scope(&mut self) -> Option<ScopeChunk> {
        self.scope.pop().ok()
    }

    /// Takes every waiting pair chunk, oldest first.
    pub fn pairs(&mut self) -> impl Iterator<Item = PairChunk> + '_ {
        std::iter::from_fn(|| self.pairs.pop().ok())
    }

    /// Takes every waiting meter reading, oldest first.
    pub fn meters(&mut self) -> impl Iterator<Item = MeterReading> + '_ {
        std::iter::from_fn(|| self.pop_meter())
    }

    /// Takes every waiting scope chunk, oldest first.
    pub fn scope(&mut self) -> impl Iterator<Item = ScopeChunk> + '_ {
        std::iter::from_fn(|| self.pop_scope())
    }
}

/// The audio-thread end of the telemetry queues.
pub(crate) struct TelemetrySender {
    pub meters: Producer<MeterReading>,
    pub scope: Producer<ScopeChunk>,
    pub pairs: Producer<PairChunk>,
}

/// Peak and RMS of a block. Runs on the audio thread.
pub(crate) fn measure(samples: &[f32]) -> (f32, f32) {
    let mut level = Level::default();
    for &x in samples {
        level.add(x);
    }
    level.peak_and_rms()
}

/// The peak and RMS of samples that come one at a time, so a level can be
/// measured with no buffer to hold them.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Level {
    peak: f32,
    sum: f32,
    count: usize,
}

impl Level {
    /// Takes one sample. One that is not a number leaves the peak as it was
    /// and makes the RMS not a number, which lights the clip light
    /// (panels.md, Meter widget).
    #[inline]
    pub(crate) fn add(&mut self, x: f32) {
        self.peak = self.peak.max(x.abs());
        self.sum += x * x;
        self.count += 1;
    }

    /// The peak and the RMS so far, both 0 with no samples.
    #[inline]
    pub(crate) fn peak_and_rms(self) -> (f32, f32) {
        let rms = if self.count == 0 {
            0.0
        } else {
            (self.sum / self.count as f32).sqrt()
        };
        (self.peak, rms)
    }
}

#[cfg(test)]
mod tests;
