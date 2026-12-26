//! Port descriptions: polarity, range, channels, and what an unconnected input reads.

use super::format::number_text;
use crate::signal::SignalType;

/// Whether an output swings around zero or sits above it.
///
/// Modulation uses this to decide how a source moves a control (ADR-0014).
/// Gate and phase outputs are unipolar. Audio, pitch, and modulation outputs
/// are bipolar unless the module says otherwise. An envelope is unipolar even
/// though its signal type is modulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    /// Nominally 0 to 1, such as an envelope or a gate.
    Unipolar,
    /// Nominally -1 to 1, such as an LFO or an oscillator.
    Bipolar,
}

impl Polarity {
    /// The polarity in words, as help and the modulation chooser write it:
    /// `unipolar` or `bipolar`.
    pub const fn text(self) -> &'static str {
        match self {
            Self::Unipolar => "unipolar",
            Self::Bipolar => "bipolar",
        }
    }

    /// Remaps `sample` from the polarity the output declares to this one.
    ///
    /// The same polarity returns `sample` unchanged. A bipolar source forced
    /// unipolar becomes `(sample + 1) / 2`. A unipolar source forced bipolar
    /// becomes `2 * sample - 1`. The sample is not clamped.
    pub fn remap(self, declared: Self, sample: f32) -> f32 {
        if self == declared {
            return sample;
        }
        match self {
            Self::Unipolar => (sample + 1.0) / 2.0,
            Self::Bipolar => sample * 2.0 - 1.0,
        }
    }
}

/// One input or output port.
///
/// Write it as a struct literal, so every field is named and a missing one
/// is a compile error:
///
/// ```
/// use kudelma_core::{Channels, PortRange, PortDefault, PortSpec, SignalType};
///
/// const RESET: PortSpec = PortSpec {
///     name: "reset",
///     label: "Reset",
///     signal: SignalType::Gate,
///     description: "Starts the count again.",
///     default: PortDefault::Value(0.0),
///     range: PortRange::Signal,
///     channels: Channels::Downmix,
/// };
/// ```
///
/// The name is a stable ID: patch files store it, so never rename a
/// released port. The label and description are text for people. They can
/// be reworded at any time, because patch files never store them.
#[derive(Debug, Clone, Copy)]
pub struct PortSpec {
    /// Stable name used in patch files. Never rename a released port.
    pub name: &'static str,
    /// Short display name, for example "Reset". Not stored in patches.
    pub label: &'static str,
    /// Signal type, for colour and defaults.
    pub signal: SignalType,
    /// What the port does, in one short sentence that fits a tooltip.
    /// Not stored in patches. Longer theory goes in `docs/learn/`.
    pub description: &'static str,
    /// What an input reads while no cable is connected. Ignored on outputs;
    /// write `PortDefault::Value(0.0)` there.
    pub default: PortDefault,
    /// Nominal values sent by an output or expected by an input. This is a
    /// hint, never a limit on the signal carried by a cable.
    pub range: PortRange,
    /// What the port does with stereo (ADR-0020). Every port must name one.
    /// The usual choice: audio inputs are `PerChannel`, other inputs are
    /// `Downmix`, and outputs are `PerChannel`.
    pub channels: Channels,
}

/// A port's nominal signal range. See `docs/design/port-ranges.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PortRange {
    /// Use the signal type's usual range.
    Signal,
    /// Use an explicit finite, increasing span.
    Span(f32, f32),
    /// One span for each choice of parameter `param` on the same module,
    /// a graph-shaping choice whose default is its first (ADR-0095). The
    /// registry checks it. Read it with [`PortSpec::range_at`]; without a
    /// module's values it gives the first choice's span.
    PerChoice {
        /// The choice parameter's name.
        param: &'static str,
        /// The span for each choice, by index from 0.
        spans: &'static [(f32, f32)],
    },
}

/// What a port does with stereo (ADR-0020).
///
/// The compiler works out each cable's width from these. A module never
/// sees a width it did not ask for: a `PerChannel` or `Downmix` port always
/// reads and writes one channel per call. Spec: `docs/design/stereo.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channels {
    /// On an input: stereo arriving here makes the engine run the module as
    /// two copies, one per channel. On an output: as many channels as the
    /// module runs, so mono unless the module is copied.
    PerChannel,
    /// Inputs only. Stereo arriving here does not make the module run per
    /// channel. While the module runs as one, the input reads one channel
    /// made from both sides, by a method its signal type picks.
    Downmix,
    /// The module reads or writes both channels itself. A module with any
    /// `Stereo` port is never copied, and its other inputs must be
    /// `Downmix`.
    Stereo,
    /// Reads all voices itself on an input; writes the structural `voices`
    /// count on an output. A module with any Voices port is never copied;
    /// all of its inputs must be Voices or Downmix. Ordinary outputs follow
    /// the stereo sides of the first Voices input (the signal to process).
    Voices,
    /// Outputs only: always this many voices, 1 to 16, whatever reaches the
    /// module's inputs. A module with one runs as one and is never copied,
    /// has no `voices` parameter, and all of its inputs must be Voices or
    /// Downmix (polyphony.md, rules 3 to 5 and 12).
    FixedVoices(u8),
}

impl Channels {
    /// True for a port whose module reads or writes every voice itself, so
    /// it is never copied per voice: `Voices`, and the outputs of a fixed
    /// width. Every place that treats the two alike calls this.
    pub const fn is_voices(self) -> bool {
        match self {
            Self::Voices | Self::FixedVoices(_) => true,
            Self::PerChannel | Self::Downmix | Self::Stereo => false,
        }
    }

    /// The voices an output of this kind hands out, when the kind decides
    /// it: `declared`, the module's `voices` parameter, for `Voices`, and its
    /// own count for `FixedVoices`. `None` for a kind whose voices come from
    /// its module's inputs.
    pub const fn output_voices(self, declared: usize) -> Option<usize> {
        match self {
            Self::Voices => Some(declared),
            Self::FixedVoices(fixed) => Some(fixed as usize),
            Self::PerChannel | Self::Downmix | Self::Stereo => None,
        }
    }
}

impl PortSpec {
    /// Returns the nominal range without clipping the signal.
    pub const fn nominal_range(&self) -> (f32, f32) {
        match self.range {
            PortRange::Span(min, max) => (min, max),
            // The first choice is the default (the registry checks it).
            PortRange::PerChoice { spans, .. } => {
                if spans.is_empty() {
                    (-1.0, 1.0)
                } else {
                    spans[0]
                }
            }
            PortRange::Signal => match self.signal {
                SignalType::Audio | SignalType::Modulation => (-1.0, 1.0),
                SignalType::Pitch => (-0.5, 0.5),
                SignalType::Phase | SignalType::Gate => (0.0, 1.0),
            },
        }
    }

    /// Derives the modulation polarity from the nominal range.
    pub const fn polarity(&self) -> Polarity {
        if self.nominal_range().0 >= 0.0 {
            Polarity::Unipolar
        } else {
            Polarity::Bipolar
        }
    }

    /// The nominal range at a module's held `values`, the parameters of
    /// `descriptor`, which owns this port: the held choice's span for a
    /// [`PortRange::PerChoice`] (ADR-0095), otherwise
    /// [`nominal_range`](Self::nominal_range). A value missing from
    /// `values` counts as its default.
    pub fn range_at(&self, descriptor: &crate::ModuleDescriptor, values: &[f32]) -> (f32, f32) {
        match self.range {
            PortRange::PerChoice { param, spans } => descriptor
                .param_index(param)
                .and_then(|choice| spans.get(descriptor.held_choice(choice, values)))
                .copied()
                .unwrap_or_else(|| self.nominal_range()),
            _ => self.nominal_range(),
        }
    }

    /// The modulation polarity at a module's held `values`, from
    /// [`range_at`](Self::range_at).
    pub fn polarity_at(&self, descriptor: &crate::ModuleDescriptor, values: &[f32]) -> Polarity {
        if self.range_at(descriptor, values).0 >= 0.0 {
            Polarity::Unipolar
        } else {
            Polarity::Bipolar
        }
    }

    /// Sets what the input reads while no cable is connected.
    pub const fn with_default(mut self, default: PortDefault) -> Self {
        self.default = default;
        self
    }

    /// Sets the nominal range of the port.
    pub const fn with_range(mut self, range: PortRange) -> Self {
        self.range = range;
        self
    }

    /// Sets what the port does with stereo.
    pub const fn with_channels(mut self, channels: Channels) -> Self {
        self.channels = channels;
        self
    }
}

/// What an unconnected input reads (ADR-0015).
///
/// The default is static: it does not change with the module's parameters.
/// The compiler binds inputs when the patch changes, not when a parameter
/// moves, so binding stays off the audio thread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PortDefault {
    /// A fixed number. Must be finite.
    Value(f32),
    /// The transport's bar phase, from 0 up to 1.
    BarPhase,
    /// The transport's beat phase (quarter notes), from 0 up to 1.
    BeatPhase,
    /// The transport's play gate: 1.0 while playing, 0.0 while stopped.
    Playing,
    /// The transport's reset: 1.0 on the first frame after the transport
    /// returns to bar 1 (a reset or a MIDI Start), 0.0 on every other frame.
    TransportReset,
    /// The module's own phase. The input reads 0, and the module runs its
    /// own phase in place of it while no cable is connected, as an
    /// oscillator does from its pitch (`docs/design/oscillators.md`).
    OwnPhase,
}

impl PortDefault {
    /// What an unconnected input reads, in words, for help text.
    pub fn text(self) -> String {
        match self {
            Self::Value(v) => number_text(v),
            Self::BarPhase => "bar phase".to_string(),
            Self::BeatPhase => "beat phase".to_string(),
            Self::Playing => "play gate".to_string(),
            Self::TransportReset => "transport reset".to_string(),
            Self::OwnPhase => "own phase".to_string(),
        }
    }
}

#[cfg(test)]
mod tests;
