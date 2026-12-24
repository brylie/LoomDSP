//! The identities that carry state across a schedule swap.
//!
//! The compiler gives each unit delay, output buffer, and parameter fill a key.
//! The next schedule finds the state of the same thing by its key, on the audio
//! thread, with one merge of two sorted lists. So a key is one `u64` that
//! compares fast, and two different things must never share one.
//!
//! A channel is the canonical channel index: the voice times 2, plus the side
//! (0 for left or mono, 1 for right). There are at most [`MAX_VOICES`] voices.
//! The fields of a key never overlap, and the constructors check their ranges
//! in debug builds:
//!
//! | Key | 63 | 62 | 61 | 56 to 59 | 48 to 55 | 16 to 47 | 0 to 15 |
//! |---|---|---|---|---|---|---|---|
//! | [`TapKey::module`] | 0 | 0 | side | voice | 0 | module, bits 0 to 31 | |
//! | [`TapKey::cable`] | 1 | 0 | side | voice | 0 | module | input port |
//! | [`TapKey::assignment`] | 1 | 1 | side | voice | 0 | assignment, bits 0 to 31 | |
//! | [`SourceKey::new`] | 0 | 0 | side | voice | 0 | module | output port |
//!
//! Bit 60 is reserved, always 0. [`FillKey`] has its own layout: module in bits
//! 32 to 63, side in bit 31, reserved bits 28 to 30 (always 0), voice in bits 24
//! to 27, reserved bits 16 to 23 (always 0), and parameter in bits 0 to 15.
//!
//! The order of each key is part of its contract, because the merges rely on it:
//! user delays come before inserted cable delays, and those before assignment
//! delays; a fill sorts by module, then side, then voice, then parameter, so the
//! fill a copy falls back to always comes first.
//!
//! A cable fade's key (`cable_fade::input_key`) is not here and stays a plain
//! number. It names an input channel, not a delay, output, or fill, has its own
//! layout, and asserts its own ranges there.

use crate::graph::{AssignmentId, InputRef, ModuleId, OutputRef};

/// The most voices a key can tell apart: four bits of them.
const MAX_VOICES: usize = 16;
const _: () = assert!(kudelma_dsp::voice::MAX_VOICES <= MAX_VOICES);

/// Bits of a tap or source key's side and voice.
const SIDE: u64 = 1 << 61;
const VOICE_SHIFT: u32 = 56;

/// Marks a delay the compiler inserted, so it never meets a user delay's key.
const INSERTED: u64 = 1 << 63;
/// Marks an inserted delay on an assignment, not on a cable.
const ON_ASSIGNMENT: u64 = 1 << 62;

/// The side and voice bits of `channel` in a tap or source key.
fn channel_bits(channel: usize) -> u64 {
    let (voice, side) = (channel / 2, channel % 2);
    debug_assert!(voice < MAX_VOICES, "voice {voice} does not fit a key");
    ((side as u64) * SIDE) | ((voice as u64) << VOICE_SHIFT)
}

/// A module and one of its ports, in bits 0 to 47.
fn port_bits(module: ModuleId, port: usize) -> u64 {
    debug_assert!(port <= 0xFFFF, "port {port} does not fit a key");
    (u64::from(module.0) << 16) | (port as u64 & 0xFFFF)
}

/// The identity of one unit delay: what it delays, and on which channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub(crate) struct TapKey(u64);

impl TapKey {
    /// Channel `channel` of the user's unit delay `module`.
    pub fn module(module: ModuleId, channel: usize) -> Self {
        Self(u64::from(module.0) | channel_bits(channel))
    }

    /// Channel `channel` of the delay inserted on the cable into `input`.
    pub fn cable(input: InputRef, channel: usize) -> Self {
        Self(INSERTED | port_bits(input.module, input.port) | channel_bits(channel))
    }

    /// Channel `channel` of the delay inserted on `assignment`.
    pub fn assignment(assignment: AssignmentId, channel: usize) -> Self {
        Self(INSERTED | ON_ASSIGNMENT | u64::from(assignment.0) | channel_bits(channel))
    }

    /// The user's delay module, or `None` for a delay the compiler inserted.
    pub fn user_module(self) -> Option<ModuleId> {
        (self.0 & INSERTED == 0).then_some(ModuleId((self.0 & 0xFFFF_FFFF) as u32))
    }

    /// The key of the left side of the same voice, if this is a right side.
    pub fn left(self) -> Option<Self> {
        (self.0 & SIDE != 0).then_some(Self(self.0 & !SIDE))
    }

    /// The packed number.
    #[cfg(test)]
    pub fn bits(self) -> u64 {
        self.0
    }
}

/// The identity of one output channel's buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub(crate) struct SourceKey(u64);

impl SourceKey {
    /// A delay with nothing plugged into it. No output has this key: bits 60, 62,
    /// and 63 of an output's key are 0.
    pub const NONE: Self = Self(u64::MAX);

    /// Channel `channel` of `output`.
    pub fn new(output: OutputRef, channel: usize) -> Self {
        Self(port_bits(output.module, output.port) | channel_bits(channel))
    }

    /// The key of the left side of the same voice, if this is a right side.
    pub fn left(self) -> Option<Self> {
        (self != Self::NONE && self.0 & SIDE != 0).then_some(Self(self.0 & !SIDE))
    }

    /// The packed number.
    #[cfg(test)]
    pub fn bits(self) -> u64 {
        self.0
    }
}

/// The side bit of a fill key, and its voice bits.
const FILL_SIDE: u64 = 1 << 31;
const FILL_VOICE_SHIFT: u32 = 24;
const FILL_VOICE: u64 = 0xF << FILL_VOICE_SHIFT;

/// The identity of one parameter fill: the parameter and the copy it fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub(crate) struct FillKey(u64);

impl FillKey {
    /// Sorts after every fill. No fill has this key: its reserved bits are set.
    pub const LAST: Self = Self(u64::MAX);

    /// Parameter `param` of the copy of `module` at `channel`.
    pub fn new(module: ModuleId, param: usize, channel: usize) -> Self {
        let (voice, side) = (channel / 2, channel % 2);
        debug_assert!(param <= 0xFFFF, "parameter {param} does not fit a key");
        debug_assert!(voice < MAX_VOICES, "voice {voice} does not fit a key");
        Self(
            (u64::from(module.0) << 32)
                | ((side as u64) * FILL_SIDE)
                | ((voice as u64) << FILL_VOICE_SHIFT)
                | (param as u64 & 0xFFFF),
        )
    }

    /// The module it fills.
    pub fn module(self) -> ModuleId {
        ModuleId((self.0 >> 32) as u32)
    }

    /// The index of the parameter it fills.
    pub fn param(self) -> usize {
        (self.0 & 0xFFFF) as usize
    }

    /// True for an extra voice or side. Live values show voice 1, left side.
    pub fn is_extra_copy(self) -> bool {
        self.0 & (FILL_SIDE | FILL_VOICE) != 0
    }

    /// The key of the fill a new right side or a new copy takes its ramps from:
    /// its own voice's left side for a right side, voice 0 for another voice.
    /// `None` for voice 0's left side.
    pub fn fallback(self) -> Option<Self> {
        if self.0 & FILL_SIDE != 0 {
            Some(Self(self.0 & !FILL_SIDE))
        } else if self.0 & FILL_VOICE != 0 {
            Some(Self(self.0 & !FILL_VOICE))
        } else {
            None
        }
    }

    /// The key of this parameter in the live value table, which has one cell for
    /// each parameter: voice 1, left side. The table itself holds plain numbers.
    pub fn live(self) -> u64 {
        debug_assert!(!self.is_extra_copy(), "only voice 1, left side, has a live value");
        self.0
    }

    /// The packed number.
    #[cfg(test)]
    pub fn bits(self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests;
