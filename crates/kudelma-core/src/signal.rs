//! Signal types and value conventions (ADR-0007).
//!
//! Every cable carries `f32` samples at the engine sample rate. The type of a
//! port is metadata: it sets colour and default ranges, but never blocks a
//! connection. A useful mental model for Eurorack users: 1.0 equals 10 volts.

/// The purpose of a port. Used for colour and defaults, never to block a cable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignalType {
    /// Bipolar audio, nominally -1.0 to 1.0. Not clipped on cables.
    Audio,
    /// Modulation. Bipolar (-1.0 to 1.0) or unipolar (0.0 to 1.0).
    Modulation,
    /// Pitch at 0.1 per octave, 0.0 = middle C (MIDI note 60).
    Pitch,
    /// A ramp from 0.0 to 1.0 that wraps.
    Phase,
    /// On/off. An input goes high when it rises above 0.2 and low when it
    /// falls below 0.1 ([`GateReader`], ADR-0068).
    Gate,
}

impl SignalType {
    /// Short lowercase name, for display and file formats.
    pub fn name(self) -> &'static str {
        match self {
            SignalType::Audio => "audio",
            SignalType::Modulation => "modulation",
            SignalType::Pitch => "pitch",
            SignalType::Phase => "phase",
            SignalType::Gate => "gate",
        }
    }
}

/// A gate input goes high when its value rises above this (ADR-0068): 2 V
/// under the "1.0 = 10 V" model, so a 5 V gate (0.5) is high.
pub const GATE_HIGH: f32 = 0.2;

/// A high gate input goes low when its value falls below this (ADR-0068): 1 V.
/// Between the two thresholds an input keeps its state, so a slow or noisy
/// signal near a threshold switches once, not many times.
pub const GATE_LOW: f32 = 0.1;

/// Holds `value` at the largest finite value of its sign. A module uses it on
/// the result of its own arithmetic on finite inputs, because a product or sum
/// that overflows is the module's own doing, and infinity times a gain of 0 is
/// NaN (module test harness, All inputs at once). This is not clipping: normal
/// values never reach it. NaN passes through.
#[inline]
pub fn hold_finite(value: f32) -> f32 {
    value.clamp(-f32::MAX, f32::MAX)
}

/// Reads a gate input with hysteresis (ADR-0068): high once the value rises
/// above [`GATE_HIGH`], low again once it falls below [`GATE_LOW`]. Between
/// the two it keeps its state. NaN reads low in either state, the safe side.
///
/// Keep one in the module for each input and each copy, and call
/// [`GateReader::read`] once per frame, in order. The state carries over
/// between calls to `process`, so the result does not depend on block size.
/// A new reader is low. `docs/learn/triggers-and-gates.md` explains why a
/// gate needs two thresholds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GateReader {
    high: bool,
}

impl GateReader {
    /// A reader whose state is low.
    pub const fn new() -> Self {
        Self { high: false }
    }

    /// Takes the next frame's value and returns whether the gate is high.
    #[inline]
    pub fn read(&mut self, value: f32) -> bool {
        // Written so NaN fails the rise and passes the fall.
        self.high = if self.high {
            value >= GATE_LOW
        } else {
            value > GATE_HIGH
        };
        self.high
    }

    /// Whether the last frame read was high.
    #[inline]
    pub fn is_high(&self) -> bool {
        self.high
    }

    /// Sets the state low, as in a new reader. Call it from `Module::reset`.
    #[inline]
    pub fn reset(&mut self) {
        self.high = false;
    }
}

/// The value of a trigger output for one frame: 1.0 on the frame the
/// trigger fires, 0.0 on every other frame (ADR-0007).
///
/// Why one sample: a counter must never miss a trigger. A longer pulse would
/// merge two triggers that come close together.
/// `docs/learn/triggers-and-gates.md` explains the rule.
#[inline]
pub fn trigger(fired: bool) -> f32 {
    if fired { 1.0 } else { 0.0 }
}

/// Finds triggers on an input: rising edges, where a high frame follows a
/// low one, read with a [`GateReader`] (ADR-0007, ADR-0068). Any gate works
/// as a trigger this way.
///
/// Keep one in the module and call [`EdgeDetector::rising`] once per frame,
/// in order. The state carries over between calls to `process`, so the
/// result does not depend on block size.
///
/// A new detector counts as low, so an input that is high from the first
/// frame fires on that frame. A module that needs the input's level as well
/// as its edges reads [`EdgeDetector::is_high`], so the two always agree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EdgeDetector {
    gate: GateReader,
}

impl EdgeDetector {
    /// A detector whose previous frame counts as low.
    pub const fn new() -> Self {
        Self {
            gate: GateReader::new(),
        }
    }

    /// Takes the next frame's value. True when it is a rising edge.
    #[inline]
    pub fn rising(&mut self, value: f32) -> bool {
        let was_high = self.gate.is_high();
        self.gate.read(value) && !was_high
    }

    /// Whether the last frame read was high.
    #[inline]
    pub fn is_high(&self) -> bool {
        self.gate.is_high()
    }

    /// Forgets the previous frame, as in a new detector. Call it from
    /// `Module::reset`.
    #[inline]
    pub fn reset(&mut self) {
        self.gate.reset();
    }
}

/// Finds the frames where a phase wraps: where it jumps by more than half a
/// cycle from one frame to the next, in either direction. This is the shared
/// basis for every trigger that marks the end of a cycle, so all of them
/// agree on where a cycle ends.
///
/// Why more than half a cycle: a phase running at any rate below half the
/// sample rate moves less than 0.5 per frame, so only a wrap can jump that
/// far. A phase running forward wraps from near 1 down to near 0; one
/// running backward wraps from near 0 up to near 1. Both are a new cycle.
///
/// The wrap is reported on the first frame of the new cycle. That is also
/// the end of the old cycle, so an "end of cycle" trigger fires there too.
///
/// A new detector has no previous frame. Its first frame counts as a wrap
/// only when the phase is exactly 0, so a phase that starts on a bar line
/// fires, and one joined halfway through a cycle does not.
///
/// `docs/learn/phase-and-cycles.md` explains the rule with examples, and why
/// simpler rules ("the phase equals 0", "the phase went down") fail.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WrapDetector {
    previous: Option<f32>,
}

impl WrapDetector {
    /// A detector with no previous frame.
    pub const fn new() -> Self {
        Self { previous: None }
    }

    /// Takes the next frame's phase. True when the phase has wrapped.
    #[inline]
    pub fn wrapped(&mut self, phase: f32) -> bool {
        let wrapped = match self.previous {
            Some(previous) => (phase - previous).abs() > 0.5,
            None => phase == 0.0,
        };
        self.previous = Some(phase);
        wrapped
    }

    /// Forgets the previous frame, as in a new detector. Call it from
    /// `Module::reset`.
    #[inline]
    pub fn reset(&mut self) {
        self.previous = None;
    }
}

/// Pitch conventions: 0.1 per octave, 0.0 = middle C.
///
/// Why 0.1 per octave: it keeps 20 octaves inside the normalised -1.0 to 1.0
/// range, so pitch can modulate anything and anything can modulate pitch.
/// It is also 1 V/octave under the "1.0 = 10 V" model.
/// `docs/learn/pitch.md` explains the scale and the conversions.
pub mod pitch {
    /// Frequency of pitch 0.0 (middle C, MIDI note 60) in Hz.
    pub const REFERENCE_HZ: f32 = 261.625_58;
    /// MIDI note number of pitch 0.0.
    pub const REFERENCE_NOTE: f32 = 60.0;
    /// Pitch units per octave.
    pub const PER_OCTAVE: f32 = 0.1;
    /// Pitch units per semitone.
    pub const PER_SEMITONE: f32 = PER_OCTAVE / 12.0;

    /// Converts a pitch value to Hz, the same bits on every machine.
    #[inline]
    pub fn to_hz(pitch: f32) -> f32 {
        REFERENCE_HZ * kudelma_dsp::exact::exp2_wide(f64::from(pitch) / f64::from(PER_OCTAVE))
    }

    /// Converts Hz to a pitch value, the same bits on every machine.
    #[inline]
    pub fn from_hz(hz: f32) -> f32 {
        (kudelma_dsp::exact::log2(f64::from(hz) / f64::from(REFERENCE_HZ)) * f64::from(PER_OCTAVE)) as f32
    }

    /// Converts a MIDI note number to a pitch value.
    #[inline]
    pub fn from_midi_note(note: f32) -> f32 {
        (note - REFERENCE_NOTE) * PER_SEMITONE
    }

    /// Converts a pitch value to a (fractional) MIDI note number.
    #[inline]
    pub fn to_midi_note(pitch: f32) -> f32 {
        pitch / PER_SEMITONE + REFERENCE_NOTE
    }

    #[cfg(test)]
    mod tests;
}

#[cfg(test)]
mod tests;
