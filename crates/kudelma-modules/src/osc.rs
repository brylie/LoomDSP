//! Oscillators and noise (FR-LIB-02).
//!
//! An oscillator plays at its pitch, like a VCO: it runs its own phase from
//! the pitch input and its tune and octave knobs. A cable into its phase
//! input replaces that phase, so any phase can drive any shape: one Phase
//! module for several shapes in lock, or a bent phase for a new wave. Its
//! `phase_mod` input moves where the wave is read, after that choice: phase
//! modulation, which keeps the pitch for a smooth modulator such as a sine
//! (`docs/design/oscillators.md`, explainer
//! [Phase modulation and FM](../../../docs/learn/phase-modulation.md)).

use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, FillsRole, Slope, SlopesDraw, roles};
use kudelma_dsp::noise;
use kudelma_dsp::noise::Colour;
use kudelma_dsp::saw_table::SawTable;
use std::sync::OnceLock;

// The Wavetable oscillator. Its table slot holds built-in tables only, until
// each audio file can state its rights (module-data.md, Built-in tables only).
mod wavetable;
pub use wavetable::WAVETABLE;

// The still Waveform face of the Oscillator.
mod face;

/// The saw the Saw and Pulse shapes read. The first call builds it, which
/// allocates and can wait for another thread, so only a module's constructor
/// calls this, on the control thread. The module keeps the reference, and the
/// audio thread only reads through it.
fn saw_table() -> &'static SawTable {
    static TABLE: OnceLock<SawTable> = OnceLock::new();
    TABLE.get_or_init(SawTable::new)
}

/// `core.osc.noise`: white noise from a seeded generator.
pub static NOISE: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.noise",
    version: 1,
    name: "Noise",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "White, pink, or brown noise. The same Seed value repeats the same noise sequence.",
    inputs: &[],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "Noise with about the same RMS level in every colour. Pink and brown put more of it in the bass, so they sound quieter than white. White stays within -1 to 1; pink and brown often pass 1 and can reach about 3.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[ParamSpec {
        name: "seed",
        label: "Seed",
        description: "Picks the noise pattern. The same seed gives the same noise.",
        min: 1.0,
        max: 65_535.0,
        default: 1.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer(),
    ParamSpec {
        name: "colour",
        label: "Colour",
        description: "White is even across the spectrum. Pink falls 3 dB per octave, and brown falls 6 dB per octave.",
        min: 0.0,
        max: 2.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
.integer()
    .choices(&["White", "Pink", "Brown"])],
    role: ModuleRole::Dsp(|config: &ModuleConfig| Box::new(Noise::new(config.sample_rate))),
    // The slopes face across the tile, the list that picks its line under
    // it (module-faces.md, The slopes face).
    panel: Panel::new(11, 9, &[
            Widget::face(0, 0, 11, 6, &NOISE_FACE),
            Widget::select(2, 6, "colour").wide(7),
        ]),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// Noise's face: how each colour's level falls from low frequencies to
/// high, with the chosen one bright.
static NOISE_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Slopes,
    handles: &[],
    reads: &[],
    mode: None,
    draws: FaceDraw::Slopes(SlopesDraw {
        choice: "colour",
        slopes: &[
            Slope {
                db_per_octave: 0.0,
                words: "even",
            },
            Slope {
                db_per_octave: -3.0,
                words: "softer highs",
            },
            Slope {
                db_per_octave: -6.0,
                words: "deep",
            },
        ],
    }),
};

/// Noise's streams: one lane, the seed word of its generator.
pub(crate) const NOISE_STREAMS: crate::rand::Streams = crate::rand::Streams::of(&NOISE, 1);

/// State for `core.osc.noise`. The generator and its sources are in
/// [`noise`]. The module adds the channel's seed and the knobs.
struct Noise {
    generator: noise::Noise,
    /// Channel whose seed is used for the current random streams.
    channel: usize,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the streams were last started from: the modulated seed while
    /// an assignment is active, otherwise the base.
    active: u32,
    colour: u8,
}

impl Noise {
    const SEED: usize = param_index!(NOISE, "seed");
    const COLOUR: usize = param_index!(NOISE, "colour");

    fn new(sample_rate: f32) -> Self {
        Self {
            generator: noise::Noise::new(sample_rate),
            channel: 0,
            seed: 1,
            active: 1,
            colour: 0,
        }
    }

    /// The generator's seed word for `seed` on this copy's channel, so
    /// stereo sides and voices differ (rand.rs, [`crate::rand::Streams`]).
    fn channel_seed(&self, seed: u32) -> u32 {
        NOISE_STREAMS.word(seed, self.channel, 0)
    }

    /// Starts every stream again from `seed`.
    fn restart(&mut self, seed: u32) {
        self.generator.restart(self.channel_seed(seed));
    }

    /// Starts the random streams again from `seed`, and keeps the brown memory.
    fn restart_keeping_brown(&mut self, seed: u32) {
        self.generator.restart_keeping_brown(self.channel_seed(seed));
    }
}

/// The stream index of the copy that runs for `ctx`: two per voice, left
/// then right. A module with a seeded stream restarts it when this changes
/// (stereo spec, rule 15).
#[inline]
pub(crate) fn stream_channel(ctx: &ProcessContext<'_>) -> usize {
    (ctx.voice() - 1) * 2 + ctx.channel()
}

/// `seed` with a stream index from [`stream_channel`] mixed in, so the
/// sides of a stereo pair and the voices of a bundle draw different
/// numbers. The Bit Reducer uses it for its fixed seeds; Noise takes its
/// word from [`NOISE_STREAMS`].
///
/// The voice goes in with XOR above bit 16, so any seed gives a distinct
/// word for every voice, and for a seed below 2^17, such as Noise's, it is
/// the same as an OR. A right side then XORs a constant whose low bits are
/// set, so it never meets a left side.
#[inline]
pub(crate) fn channel_seed(seed: u32, channel: usize) -> u32 {
    let word = seed ^ ((channel / 2) as u32) << 17;
    if channel.is_multiple_of(2) {
        word
    } else {
        word ^ 0x85EB_CA6B
    }
}

/// The colour for a panel value.
#[inline]
fn colour_of(value: u8) -> Colour {
    match value {
        0 => Colour::White,
        1 => Colour::Pink,
        _ => Colour::Brown,
    }
}

impl Module for Noise {
    /// Takes the settings and the brown filter memory of another instance,
    /// then starts the random streams again from the seed, as `reset` does
    /// (stereo spec, rule 27). A copied generator would play the other
    /// side's numbers. The first call on the right mixes in its channel.
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.seed = other.seed;
        self.channel = other.channel;
        self.active = other.active;
        self.colour = other.colour;
        self.generator.copy_brown_from(&other.generator);
        self.restart_keeping_brown(self.active);
        true
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        if self.channel != stream_channel(ctx) {
            self.channel = stream_channel(ctx);
            self.restart_keeping_brown(self.active);
        }
        let (seed, colour_mod) = (io.param(Self::SEED), io.param(Self::COLOUR));
        let ([], [out]) = io.split::<0, 1>();
        for (i, out) in out.iter_mut().enumerate() {
            // The colour counts for this frame only; the base stays in the
            // field, so removing an assignment returns to it.
            let colour = colour_mod.map_or(i, self.colour, |v| v.round().max(0.0) as u8);
            // Restart the pattern when the seed in use changes, including
            // back to the base when an assignment is removed.
            let next = seed.map_or(i, self.seed, |v| v.round().max(1.0) as u32);
            if next != self.active {
                self.active = next;
                self.restart(next);
            }
            *out = self.generator.tick(colour_of(colour));
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::SEED => {
                self.seed = value.round().max(1.0) as u32;
                self.active = self.seed;
                self.restart(self.seed);
            }
            Self::COLOUR => self.colour = value as u8,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.restart(self.active);
    }
}

pub(crate) mod additive;
mod basic;
pub(crate) mod modal;
pub(crate) mod sweep;
pub use additive::ADDITIVE;
pub use basic::OSCILLATOR;
pub use modal::MODAL;
pub use sweep::SWEEP;

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &OSCILLATOR,
    &NOISE,
    &WAVETABLE,
    &SWEEP,
    &MODAL,
    &ADDITIVE,
];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod own_phase_tests;

#[cfg(test)]
mod noise_colour_tests;

#[cfg(test)]
mod pm_tests;
