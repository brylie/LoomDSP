//! The patch transport: tempo, time signature, play state, and position
//! (ADR-0015). Spec: `docs/design/clock.md`.
//!
//! Position is computed from an anchor, never by adding a step per block:
//! `anchor_position + (sample - anchor_sample) × beats_per_sample`. Adding a
//! step per block would round differently at different block sizes. With an
//! anchor, a given sample gets the same position for any block size, bit for
//! bit, and rounding does not build up over an hour-long set.

use std::fmt;

mod midi_clock;
mod swing;
pub(crate) use midi_clock::MidiClock;
pub use swing::SwingPlace;

/// Slowest tempo, in quarter notes per minute.
pub const MIN_TEMPO: f64 = 20.0;
/// Fastest tempo, in quarter notes per minute.
pub const MAX_TEMPO: f64 = 300.0;
/// Tempo of a new engine, in quarter notes per minute.
pub const DEFAULT_TEMPO: f64 = 120.0;

/// Module ID of the Transport module, the patch's one control surface for
/// the transport (`docs/design/clock.md`, Controls live on the Transport
/// module). The controller keeps a patch to one of it, and the engine asks
/// it for transport changes ([`TransportRequest`]).
pub const TRANSPORT_MODULE: &str = "core.clock.transport";

/// Frames in one step of the grid on which the Transport's `run` and
/// `reset` inputs are read (rule 11). With a cable on either input, the
/// engine splits every block at multiples of this many frames, counted from
/// engine start, and applies what the module found at the next multiple.
pub const TRANSPORT_GRID: usize = 32;

/// Changes the Transport module asks the engine to make before the next
/// block runs. See [`Module::transport_request`](crate::Module::transport_request).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TransportRequest {
    /// A new tempo, in quarter notes per minute. Clamped by the engine.
    pub tempo: Option<f64>,
    /// A new time signature. An invalid one is ignored.
    pub time_signature: Option<TimeSignature>,
    /// Start (true) or stop (false).
    pub running: Option<bool>,
    /// The local Run setting even when a cable overrides it.
    pub local_running: Option<bool>,
    /// Return to bar 1, as a jump.
    pub reset: bool,
}

impl TransportRequest {
    /// True when it asks for nothing.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Clamps a tempo to [`MIN_TEMPO`]..=[`MAX_TEMPO`], as a parameter is
/// clamped. NaN becomes [`DEFAULT_TEMPO`].
pub fn clamp_tempo(bpm: f64) -> f64 {
    if bpm.is_nan() {
        DEFAULT_TEMPO
    } else {
        bpm.clamp(MIN_TEMPO, MAX_TEMPO)
    }
}

/// A time signature, such as 4/4 or 7/8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    /// Beats in a bar, 1 to 32.
    pub numerator: u32,
    /// Note value of a beat: 1, 2, 4, 8, or 16.
    pub denominator: u32,
}

impl TimeSignature {
    /// Common time.
    pub const FOUR_FOUR: Self = Self::new(4, 4);

    /// Creates a time signature. Check it with [`TimeSignature::is_valid`].
    pub const fn new(numerator: u32, denominator: u32) -> Self {
        Self { numerator, denominator }
    }

    /// True when the numerator is 1 to 32 and the denominator is 1, 2, 4,
    /// 8, or 16.
    pub fn is_valid(self) -> bool {
        (1..=32).contains(&self.numerator) && matches!(self.denominator, 1 | 2 | 4 | 8 | 16)
    }

    /// Length of a bar in quarter notes: `numerator × 4 / denominator`.
    pub fn quarters_per_bar(self) -> f64 {
        f64::from(self.numerator) * 4.0 / f64::from(self.denominator)
    }

    /// Length of one beat in quarter notes: `4 / denominator`. The bottom
    /// number is the note value of a beat, so a beat of 6/8 is an eighth
    /// note, half a quarter (clock.md, Transport).
    pub fn beat_length(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    /// True when beat `beat` (from 0) starts a group of the bar's pulses,
    /// as the Transport's bar face spaces its cells (clock.md, Signals
    /// derived from the transport). Over 8 or 16, a top number of 6 or more
    /// that 3 divides is compound, in groups of 3: 6/8, 9/8, 12/16. Another
    /// odd top number of 5 or more is additive, in 2s with one 3 at the end:
    /// 5/8 is 2 + 3, 7/8 is 2 + 2 + 3. Every other signature has single
    /// beats. A meter grouped another way, such as 3 + 2 + 2, would need a
    /// grouping parameter of its own.
    pub fn starts_group(self, beat: u32) -> bool {
        let n = self.numerator;
        if beat == 0 || !matches!(self.denominator, 8 | 16) {
            return true;
        }
        if n >= 6 && n.is_multiple_of(3) {
            beat.is_multiple_of(3)
        } else if n >= 5 && !n.is_multiple_of(2) {
            // The last 3 starts at n - 3; the 2s before it at even beats.
            (beat < n - 3 && beat.is_multiple_of(2)) || beat == n - 3
        } else {
            true
        }
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self::FOUR_FOUR
    }
}

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

/// The transport settings that the control thread sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportSettings {
    /// Quarter notes per minute, in every time signature.
    pub tempo: f64,
    /// Sets the length of a bar.
    pub time_signature: TimeSignature,
    /// True while the transport runs.
    pub running: bool,
}

impl Default for TransportSettings {
    /// Running, at 120 BPM, in 4/4: how a new engine starts.
    fn default() -> Self {
        Self {
            tempo: DEFAULT_TEMPO,
            time_signature: TimeSignature::FOUR_FOUR,
            running: true,
        }
    }
}

/// The transport as one call to [`Module::process`](crate::Module::process)
/// sees it. Read it with [`ProcessContext::transport`](crate::ProcessContext::transport).
///
/// Use [`TransportInfo::position_at`] (or the phase helpers) for the value at
/// a frame inside the call. Adding `i × beats_per_sample` to the position
/// yourself rounds differently at different block sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportInfo {
    playing: bool,
    tempo: f64,
    quarters_per_bar: f64,
    /// Length of a beat in quarter notes, from the bottom number.
    beat_length: f64,
    beats_per_sample: f64,
    anchor_position: f64,
    /// Frames from the anchor to the first frame of this call.
    offset: u64,
    jumped: bool,
    /// The jump was a return to bar 1 by a reset or a MIDI Start.
    reset: bool,
    limit: Option<f64>,
}

impl TransportInfo {
    /// The transport at `position` quarter notes, for testing modules alone. It has
    /// not jumped; see [`TransportInfo::with_jump`].
    ///
    /// Tempo is clamped, as the engine does. A time signature that
    /// [`TimeSignature::is_valid`] refuses has no sensible nearest value, and
    /// a numerator of 0 would make every bar phase NaN. So this is a
    /// programming error in the test, and it panics with a clear message.
    ///
    /// # Panics
    ///
    /// Panics when `settings.time_signature` is not valid.
    pub fn new(sample_rate: f32, settings: TransportSettings, position: f64) -> Self {
        assert!(
            settings.time_signature.is_valid(),
            "invalid time signature {}: the numerator must be 1 to 32 and the denominator 1, 2, 4, 8, or 16",
            settings.time_signature
        );
        let tempo = clamp_tempo(settings.tempo);
        Self {
            playing: settings.running,
            tempo,
            quarters_per_bar: settings.time_signature.quarters_per_bar(),
            beat_length: settings.time_signature.beat_length(),
            beats_per_sample: beats_per_sample(settings.running, tempo, sample_rate),
            anchor_position: position,
            offset: 0,
            jumped: false,
            reset: false,
            limit: None,
        }
    }

    /// Marks the first frame of this call as a jump, for testing modules.
    pub fn with_jump(mut self, jumped: bool) -> Self {
        self.jumped = jumped;
        self
    }

    /// Marks the first frame of this call as a return to bar 1 by a reset,
    /// which is a jump too, for testing modules.
    pub fn with_reset(mut self, reset: bool) -> Self {
        self.reset = reset;
        self.jumped |= reset;
        self
    }

    /// True while the transport runs.
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// Quarter notes per minute.
    pub fn tempo(&self) -> f64 {
        self.tempo
    }

    /// Position, in quarter notes since bar 1, at the first frame of
    /// this call.
    pub fn position(&self) -> f64 {
        self.position_at(0)
    }

    /// Position at frame `frame` of this call, computed exactly from the
    /// transport's anchor. The same frame gets the same value for any block
    /// size.
    pub fn position_at(&self, frame: usize) -> f64 {
        let position = self.anchor_position + (self.offset + frame as u64) as f64 * self.beats_per_sample;
        self.limit.map_or(position, |next| position.min(next.next_down()))
    }

    /// How far the position moves per frame, in quarter notes. 0 while
    /// stopped, so a module that computes from it holds still with no
    /// special case.
    pub fn beats_per_sample(&self) -> f64 {
        self.beats_per_sample
    }

    /// Length of a bar in quarter notes.
    pub fn quarters_per_bar(&self) -> f64 {
        self.quarters_per_bar
    }

    /// Length of a beat in quarter notes: `4 / denominator`, so an eighth
    /// note in 6/8 and a half note in 2/2.
    pub fn beat_length(&self) -> f64 {
        self.beat_length
    }

    /// True when the position jumped (a reset) at the first frame of this
    /// call.
    pub fn jumped(&self) -> bool {
        self.jumped
    }

    /// True when the jump at the first frame of this call was a return to
    /// bar 1 by a reset (the Reset button, the `reset` input, the
    /// controller) or a MIDI Start. A time signature change, a Song Position
    /// Pointer, or a resync after clock loss is a jump but not a reset.
    pub fn was_reset(&self) -> bool {
        self.reset
    }

    /// Beat phase at frame `frame` of this call, from 0 up to 1. A beat is
    /// the note value of the bottom number ([`TimeSignature::beat_length`]),
    /// so 6/8 has six beats to the bar and 2/2 two.
    pub fn beat_phase_at(&self, frame: usize) -> f32 {
        self.phase_at(frame, self.beat_length)
    }

    /// Bar phase at frame `frame` of this call, from 0 up to 1.
    pub fn bar_phase_at(&self, frame: usize) -> f32 {
        self.bar_at(frame).1
    }

    /// The bar at frame `frame` of this call: its number, from 0 for bar 1,
    /// and the bar phase. Both come from one `f64` quotient, so they agree:
    /// where the phase rounds up to 1 in `f32`, the frame is the start of
    /// the next bar, with phase 0. A module that counts bars from the bar
    /// phase seeds its count with it (clock.md, Phase Ratio).
    pub fn bar_at(&self, frame: usize) -> (i64, f32) {
        self.cycle_at(frame, self.quarters_per_bar)
    }

    /// Phase of a cycle `beats` quarter notes long at frame `frame` of this
    /// call, from 0 up to 1. Cycles are counted from position 0, so every rate
    /// stays aligned with bar 1. This is the rate phase of `docs/design/clock.md`.
    ///
    /// It divides the position by `beats` in `f64` and converts last, as the
    /// bar phase does, so a cycle of exactly one bar gives the bar phase bit
    /// for bit.
    pub fn phase_at(&self, frame: usize, beats: f64) -> f32 {
        self.cycle_at(frame, beats).1
    }

    /// A span of `bars` bars at frame `frame` of this call, counted from
    /// position 0: its phase, from 0 up to 1, and the bar inside it, from 0
    /// to `bars - 1`. Both come from one quotient, so the bar is always
    /// `floor(phase × bars)`, and a span that starts reads bar 0 on the
    /// frame its phase does. `bars` is at least 1.
    pub fn span_at(&self, frame: usize, bars: u32) -> (f32, u32) {
        let bars = bars.max(1);
        let phase = self.cycle_at(frame, f64::from(bars) * self.quarters_per_bar).1;
        let bar = ((f64::from(phase) * f64::from(bars)).floor() as u32).min(bars - 1);
        (phase, bar)
    }

    /// The cycle of `beats` quarter notes at frame `frame` of this call: its number
    /// from position 0, and the phase within it, from one quotient. A phase
    /// that rounds up to 1 is the next cycle's start. Under a limit it is
    /// held just below 1 instead, since the next cycle has not come.
    fn cycle_at(&self, frame: usize, beats: f64) -> (i64, f32) {
        let position = self.position_at(frame) / beats;
        let position = self
            .limit
            .map_or(position, |next| position.min((next / beats).next_down()));
        let (index, p) = cycle(position);
        if self.limit.is_some() && index as f64 > position.floor() {
            // Held below the next cycle, which has not come.
            return (index - 1, 1.0_f32.next_down());
        }
        (index, p)
    }

    /// The transport for a call that starts `frames` frames later. Only a
    /// call that starts on the jump frame sees the jump.
    ///
    /// The engine uses this to split a block into calls. A test harness that
    /// splits a render into blocks must use it too: positions then come from
    /// the same anchor, bit for bit, at any block size.
    pub fn later(self, frames: usize) -> Self {
        Self {
            offset: self.offset + frames as u64,
            jumped: self.jumped && frames == 0,
            reset: self.reset && frames == 0,
            ..self
        }
    }
}

impl Default for TransportInfo {
    /// Stopped at position 0, at 120 BPM, in 4/4.
    fn default() -> Self {
        Self::new(
            48_000.0,
            TransportSettings {
                running: false,
                ..TransportSettings::default()
            },
            0.0,
        )
    }
}

fn beats_per_sample(running: bool, tempo: f64, sample_rate: f32) -> f64 {
    if running {
        tempo / 60.0 / f64::from(sample_rate)
    } else {
        0.0
    }
}

/// The whole cycles in `x` and the phase left over, from 0 up to 1. A
/// phase that rounds up to 1 in `f32` is the next cycle's start, so the
/// number and the phase always agree.
pub(crate) fn cycle(x: f64) -> (i64, f32) {
    let index = x.floor();
    let p = (x - index) as f32;
    if p >= 1.0 {
        (index as i64 + 1, 0.0)
    } else {
        (index as i64, p)
    }
}

/// The engine's transport. Lives on the audio thread and changes only at
/// buffer starts, through commands from the controller.
pub(crate) struct Transport {
    settings: TransportSettings,
    sample_rate: f32,
    anchor_sample: u64,
    anchor_position: f64,
    /// The position jumped. The next block starts with a jump.
    jump_pending: bool,
    /// The jump was a reset ([`TransportInfo::was_reset`]).
    reset_pending: bool,
    limit: Option<f64>,
}

impl Transport {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            settings: TransportSettings::default(),
            sample_rate,
            anchor_sample: 0,
            anchor_position: 0.0,
            jump_pending: false,
            reset_pending: false,
            limit: None,
        }
    }

    /// The transport for a block whose first frame is `sample` (frames since
    /// the engine started).
    pub fn info(&self, sample: u64) -> TransportInfo {
        let tempo = self.settings.tempo;
        TransportInfo {
            playing: self.settings.running,
            tempo,
            quarters_per_bar: self.settings.time_signature.quarters_per_bar(),
            beat_length: self.settings.time_signature.beat_length(),
            beats_per_sample: beats_per_sample(self.settings.running, tempo, self.sample_rate),
            anchor_position: self.anchor_position,
            offset: sample - self.anchor_sample,
            jumped: self.jump_pending,
            reset: self.reset_pending,
            limit: self.limit,
        }
    }

    /// Moves the anchor to `sample`, keeping the position there.
    fn re_anchor(&mut self, sample: u64) {
        self.anchor_position = self.info(sample).position();
        self.anchor_sample = sample;
    }

    /// Changes the speed from `sample` on. The position does not jump.
    pub fn set_tempo(&mut self, sample: u64, tempo: f64) {
        self.re_anchor(sample);
        self.settings.tempo = tempo;
    }

    /// Changes the bar length. The position does not move, but the bar
    /// grid does, so a change is a jump (rule 10). The same time signature
    /// again changes nothing.
    pub fn set_time_signature(&mut self, time_signature: TimeSignature) {
        debug_assert!(
            time_signature.is_valid(),
            "the Controller refuses invalid time signatures"
        );
        if time_signature != self.settings.time_signature {
            self.settings.time_signature = time_signature;
            self.jump_pending = true;
        }
    }

    /// Applies what the Transport module asked for, at `sample`: time
    /// signature, tempo, running, then reset.
    pub fn apply(&mut self, sample: u64, request: TransportRequest) {
        if let Some(time_signature) = request.time_signature.filter(|t| t.is_valid()) {
            self.set_time_signature(time_signature);
        }
        if let Some(tempo) = request.tempo {
            let tempo = clamp_tempo(tempo);
            if tempo != self.settings.tempo {
                self.set_tempo(sample, tempo);
            }
        }
        if let Some(running) = request.running {
            self.set_running(sample, running);
        }
        if request.reset {
            self.reset(sample);
        }
    }

    /// Starts or stops at `sample`. Stopping holds the position.
    pub fn set_running(&mut self, sample: u64, running: bool) {
        if running != self.settings.running {
            self.re_anchor(sample);
            self.settings.running = running;
        }
    }

    /// Returns to bar 1 at `sample`, running or stopped, and marks a jump
    /// that is a reset.
    pub fn reset(&mut self, sample: u64) {
        self.locate(sample, 0.0, true);
        self.reset_pending = true;
    }

    /// Moves the anchor to a specified position and clears its interpolation limit.
    fn locate(&mut self, sample: u64, position: f64, jump: bool) {
        self.anchor_position = position;
        self.anchor_sample = sample;
        self.jump_pending |= jump;
        self.limit = None;
    }

    /// Continues from the current position without the next-pulse limit.
    fn release_limit(&mut self, sample: u64) {
        self.locate(sample, self.info(sample).position(), false);
    }

    /// Called after each block: a jump lasts one frame.
    pub fn end_block(&mut self) {
        self.jump_pending = false;
        self.reset_pending = false;
    }
}

#[cfg(test)]
mod tests;
