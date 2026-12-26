//! Key tracking for the filters with a cutoff: the `pitch` jack, the
//! `key_track` switch, and its amount, which move the cutoff with the note.
//! Spec: `docs/design/filters.md`, Key tracking.

use kudelma_core::{
    Channels, ModuleDescriptor, Param, ParamOptions, ParamSpec, PortDefault, PortRange, PortSpec, SignalType,
};
use kudelma_rt::Smoothed;

/// How long the switch and the amount take to move the cutoff.
const GLIDE_SECONDS: f32 = 0.01;

/// The most the cutoff follows: two octaves for each octave of the note.
const MOST: f32 = 2.0;

/// The jack for the note. Unpatched it is middle C, which moves nothing.
pub(crate) const PITCH_IN: PortSpec = PortSpec {
    name: "pitch",
    label: "Pitch",
    signal: SignalType::Pitch,
    description: "The note the cutoff follows while Key track is on. 0 is middle C.",
    default: PortDefault::Value(0.0),
    range: PortRange::Signal,
    channels: Channels::Downmix,
};

/// The switch.
pub(crate) const KEY_TRACK: ParamSpec = ParamSpec {
    name: "key_track",
    label: "Key track",
    description: "Moves the cutoff with the note on Pitch, so high and low notes keep the same tone.",
    min: 0.0,
    max: 1.0,
    default: 0.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.integer()
.choices(&["Off", "On"]);

/// How far the cutoff follows.
pub(crate) const KEY_TRACK_AMOUNT: ParamSpec = ParamSpec {
    name: "key_track_amount",
    label: "Key track amount",
    description: "How far the cutoff follows the note while Key track is on. At 100% it moves one octave for each octave of the note.",
    min: 0.0,
    max: MOST,
    default: 1.0,
    unit: "",
    options: ParamOptions::DEFAULT,
}
.percent()
.smooth(GLIDE_SECONDS);

/// Where a module with key tracking has its parts, for the app, which finds
/// the note when the switch goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tracks {
    /// The parameter index of the switch.
    pub switch: usize,
    /// The input index of the sound.
    pub sound: usize,
    /// The input index of the cutoff jack.
    pub cutoff: usize,
    /// The input index of the note.
    pub pitch: usize,
}

/// The parts of `d`'s key tracking, or `None` for a module without it.
pub fn tracks(d: &ModuleDescriptor) -> Option<Tracks> {
    let input = |name: &str| d.inputs.iter().position(|port| port.name == name);
    Some(Tracks {
        switch: d.params.iter().position(|param| param.name == KEY_TRACK.name)?,
        sound: input("in")?,
        cutoff: input("cutoff")?,
        pitch: input(PITCH_IN.name)?,
    })
}

/// True for a switch value that is on. NaN is off.
#[inline]
pub fn is_on(value: f32) -> bool {
    value >= 0.5
}

/// One filter's key tracking: the switch and the amount, gliding.
#[derive(Debug, Clone)]
pub(crate) struct KeyTrack {
    /// The switch as its knob has it.
    on: bool,
    /// The switch as a gain from 0 to 1, so a press glides the cutoff.
    gate: Smoothed,
    amount: Smoothed,
}

impl KeyTrack {
    /// Key tracking at the defaults, at rest.
    pub(crate) fn new(sample_rate: f32) -> Self {
        let on = is_on(KEY_TRACK.default);
        Self {
            on,
            gate: Smoothed::new(f32::from(u8::from(on)), sample_rate, GLIDE_SECONDS),
            amount: Smoothed::new(KEY_TRACK_AMOUNT.default, sample_rate, GLIDE_SECONDS),
        }
    }

    /// Sets the switch, from its parameter value.
    pub(crate) fn set_on(&mut self, value: f32) {
        self.on = is_on(value);
    }

    /// Sets the amount.
    pub(crate) fn set_amount(&mut self, value: f32) {
        self.amount.set_target(value);
    }

    /// The amount while it glides.
    pub(crate) fn gliding_amount(&self) -> Option<f32> {
        self.amount.gliding()
    }

    /// What the note `pitch` adds to the cutoff at `frame`, in pitch units.
    /// It is exactly 0 while the switch is off, whatever is on the jack.
    /// Call it once per frame.
    #[inline]
    pub(crate) fn tick(&mut self, frame: usize, on: Param<'_>, amount: Param<'_>, pitch: f32) -> f32 {
        let on = on.map_or(frame, self.on, is_on);
        self.gate.set_target(f32::from(u8::from(on)));
        // Both tick on every frame, so a glide goes on where it is.
        let (gate, knob) = (self.gate.tick(), self.amount.tick());
        let share = gate * amount.at_or(frame, knob).clamp(0.0, MOST);
        if share == 0.0 { 0.0 } else { share * pitch }
    }

    /// Snaps the switch and the amount to their knobs.
    pub(crate) fn reset(&mut self) {
        self.gate.reset(f32::from(u8::from(self.on)));
        self.amount.reset(self.amount.target());
    }
}

#[cfg(test)]
mod tests;
