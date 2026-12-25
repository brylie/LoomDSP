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

use crate::own_phase::{
    self, HardSync, OWN_OCTAVE, OWN_TUNE, OwnPhasePorts, PHASE_PORT, PITCH_PORT, PM_PORT, PitchedPhase, SYNC_PORT,
};
use kudelma_core::{
    Channels, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo,
    PortSpec, ProcessContext, SignalType, Widget, param_index,
};
use kudelma_core::{FillsRole, roles};
use kudelma_dsp::hard_sync::Shape;
use kudelma_dsp::noise::Colour;
use kudelma_dsp::saw_table::SawTable;
use kudelma_dsp::{noise, oscillator};
use kudelma_rt::Smoothed;
use std::sync::OnceLock;

// The Wavetable oscillator. Its table slot holds built-in tables only, until
// each audio file can state its rights (module-data.md, Built-in tables only).
mod wavetable;
pub use wavetable::WAVETABLE;

// The still Waveform faces of Sine, Saw, Triangle, and Pulse.
mod face;

/// The saw every Saw and Pulse reads. The first call builds it, which
/// allocates and can wait for another thread, so only a module's constructor
/// calls this, on the control thread. The module keeps the reference, and the
/// audio thread only reads through it.
fn saw_table() -> &'static SawTable {
    static TABLE: OnceLock<SawTable> = OnceLock::new();
    TABLE.get_or_init(SawTable::new)
}

/// `core.osc.sine`: a sine at its pitch, or shaped from a phase cable.
pub static SINE: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.sine",
    version: 1,
    name: "Sine",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A sine wave at the pitch. A Phase Generator on the Phase input drives it with a cable, Phase mod moves where the wave is read, and Sync restarts it each time another phase wraps.",
    inputs: &[PITCH_PORT, PHASE_PORT, PM_PORT, SYNC_PORT],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "Sine wave from -1 to 1. Under hard sync it can pass 1 by about 0.05.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[OWN_TUNE, OWN_OCTAVE],
    role: ModuleRole::Dsp(|config| {
        Box::new(Sine {
            phase: PitchedPhase::new(config.sample_rate),
            sync: HardSync::new(),
        })
    }),
    panel: Panel::new(11, 7, &face::SINE_WIDGETS),
    displays: face::NOTE_DISPLAYS,
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// State for `core.osc.sine`.
#[derive(Clone)]
struct Sine {
    phase: PitchedPhase,
    sync: HardSync,
}

impl Sine {
    const PORTS: OwnPhasePorts = OwnPhasePorts::of(&SINE);
}

impl Module for Sine {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (phase_in, out) = own_phase::split(io, Self::PORTS);
        if phase_in.syncing() || self.sync.fading() {
            return self.sync.run(
                &phase_in,
                &mut self.phase,
                out,
                |_| Shape::Sine,
                |_, p| oscillator::sine(p),
            );
        }
        for (i, out) in out.iter_mut().enumerate() {
            *out = oscillator::sine(phase_in.at(i, &mut self.phase));
        }
        self.sync.rest();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        Self::PORTS.set_param(&mut self.phase, index, value);
    }

    /// Each voice's note, for the face (oscillators.md, Face).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.phase.pitch();
    }

    fn reset(&mut self) {
        self.phase.reset();
        self.sync.reset();
    }
}

/// `core.osc.saw`: a band-limited saw at its pitch, or shaped from a phase cable.
pub static SAW: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.saw",
    version: 1,
    name: "Saw",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A sawtooth wave at the pitch, with every harmonic that fits, so high notes stay clean. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps.",
    inputs: &[PITCH_PORT, PHASE_PORT, PM_PORT, SYNC_PORT],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "Saw wave, about -1 to 1. It ripples beside its jump, up to about 1.2, more under Sync or fast Phase mod.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[OWN_TUNE, OWN_OCTAVE],
    role: ModuleRole::Dsp(|config| {
        Box::new(Saw {
            osc: oscillator::Saw::new(),
            table: saw_table(),
            phase: PitchedPhase::new(config.sample_rate),
            sync: HardSync::new(),
        })
    }),
    panel: Panel::new(11, 7, &face::SAW_WIDGETS),
    displays: face::NOTE_DISPLAYS,
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// State for `core.osc.saw`.
#[derive(Clone)]
struct Saw {
    osc: oscillator::Saw,
    table: &'static SawTable,
    phase: PitchedPhase,
    sync: HardSync,
}

impl Saw {
    const PORTS: OwnPhasePorts = OwnPhasePorts::of(&SAW);
    const SHAPE: Shape = Shape::Saw;
}

impl Module for Saw {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (phase_in, out) = own_phase::split(io, Self::PORTS);
        if phase_in.syncing() || self.sync.fading() {
            let (osc, table) = (&mut self.osc, self.table);
            return self.sync.run(
                &phase_in,
                &mut self.phase,
                out,
                |_| Self::SHAPE,
                |_, p| osc.tick(table, p),
            );
        }
        for (i, out) in out.iter_mut().enumerate() {
            *out = self.osc.tick(self.table, phase_in.at(i, &mut self.phase));
        }
        self.sync.rest();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        Self::PORTS.set_param(&mut self.phase, index, value);
    }

    /// Each voice's note, for the face (oscillators.md, Face).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.phase.pitch();
    }

    fn reset(&mut self) {
        self.osc.reset();
        self.phase.reset();
        self.sync.reset();
    }
}

/// `core.osc.pulse`: a band-limited pulse at its pitch, or shaped from a phase cable.
pub static PULSE: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.pulse",
    version: 1,
    name: "Pulse",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A pulse wave at the pitch, with a set width and every harmonic that fits, so high notes stay clean. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps.",
    inputs: &[PITCH_PORT, PHASE_PORT, PM_PORT, SYNC_PORT],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "Pulse wave, about -1 to 1. It ripples beside its jumps, up to about 1.2, or 1.4 for a narrow pulse, more under Sync or fast Phase mod.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        OWN_TUNE,
        OWN_OCTAVE,
        ParamSpec {
            name: "width",
            label: "Width",
            description: "Share of the cycle spent high, from 0.01 to 0.99. 0.5 is a square wave.",
            min: 0.01,
            max: 0.99,
            default: 0.5,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.005),
    ],
    role: ModuleRole::Dsp(|config| {
        Box::new(Pulse {
            osc: oscillator::Pulse::new(),
            table: saw_table(),
            phase: PitchedPhase::new(config.sample_rate),
            sync: HardSync::new(),
            width: Smoothed::new(
                0.5,
                config.sample_rate,
                PULSE.params[Pulse::WIDTH].options.smooth_seconds,
            ),
        })
    }),
    panel: Panel::new(11, 7, &face::PULSE_WIDGETS).half_right(&[4]),
    displays: face::NOTE_DISPLAYS,
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// State for `core.osc.pulse`.
#[derive(Clone)]
struct Pulse {
    osc: oscillator::Pulse,
    table: &'static SawTable,
    phase: PitchedPhase,
    sync: HardSync,
    width: Smoothed,
}

impl Pulse {
    const PORTS: OwnPhasePorts = OwnPhasePorts::of(&PULSE);
    const WIDTH: usize = param_index!(PULSE, "width");
}

impl Module for Pulse {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let modulated = io.param(Self::WIDTH);
        let (phase_in, out) = own_phase::split(io, Self::PORTS);
        if phase_in.syncing() || self.sync.fading() {
            let (width, osc, table) = (&mut self.width, &mut self.osc, self.table);
            let wave = |i| Shape::Pulse {
                width: modulated.at_or(i, width.tick()).clamp(0.01, 0.99),
            };
            // `wave` above makes only pulses. A test fails on any other
            // shape; a release build plays silence instead of panicking on
            // the audio thread.
            let plain = |shape: &Shape, p| {
                debug_assert!(matches!(shape, Shape::Pulse { .. }), "Pulse reads a pulse");
                match *shape {
                    Shape::Pulse { width } => osc.tick(table, p, width),
                    _ => 0.0,
                }
            };
            return self.sync.run(&phase_in, &mut self.phase, out, wave, plain);
        }
        for (i, out) in out.iter_mut().enumerate() {
            let width = modulated.at_or(i, self.width.tick()).clamp(0.01, 0.99);
            *out = self.osc.tick(self.table, phase_in.at(i, &mut self.phase), width);
        }
        self.sync.rest();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if !Self::PORTS.set_param(&mut self.phase, index, value) && index == Self::WIDTH {
            self.width.set_target(value);
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::WIDTH {
            self.width.gliding()
        } else {
            None
        }
    }

    /// Each voice's note, for the face (oscillators.md, Face).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.phase.pitch();
    }

    fn reset(&mut self) {
        let target = self.width.target();
        self.width.reset(target);
        self.osc.reset(target.clamp(0.01, 0.99));
        self.phase.reset();
        self.sync.reset();
    }
}

/// `core.osc.triangle`: a band-limited triangle at its pitch, or shaped from a phase cable.
pub static TRIANGLE: ModuleDescriptor = ModuleDescriptor {
    id: "core.osc.triangle",
    version: 1,
    name: "Triangle",
    category: "Oscillator",
    family: kudelma_core::Family::Sources,
    description: "A triangle wave at the pitch, with few harmonics and smoothed corners for clean high notes. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps.",
    inputs: &[PITCH_PORT, PHASE_PORT, PM_PORT, SYNC_PORT],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        signal: SignalType::Audio,
        description: "Triangle wave from -1 to 1. Under hard sync it can pass 1 by about 0.05.",
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[OWN_TUNE, OWN_OCTAVE],
    role: ModuleRole::Dsp(|config| {
        Box::new(Triangle {
            osc: oscillator::Triangle::new(),
            phase: PitchedPhase::new(config.sample_rate),
            sync: HardSync::new(),
        })
    }),
    panel: Panel::new(11, 7, &face::TRIANGLE_WIDGETS),
    displays: face::NOTE_DISPLAYS,
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
};

/// State for `core.osc.triangle`.
#[derive(Clone)]
struct Triangle {
    osc: oscillator::Triangle,
    phase: PitchedPhase,
    sync: HardSync,
}

impl Triangle {
    const PORTS: OwnPhasePorts = OwnPhasePorts::of(&TRIANGLE);
    const SHAPE: Shape = Shape::Triangle;
}

impl Module for Triangle {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (phase_in, out) = own_phase::split(io, Self::PORTS);
        if phase_in.syncing() || self.sync.fading() {
            let osc = &mut self.osc;
            return self
                .sync
                .run(&phase_in, &mut self.phase, out, |_| Self::SHAPE, |_, p| osc.tick(p));
        }
        for (i, out) in out.iter_mut().enumerate() {
            *out = self.osc.tick(phase_in.at(i, &mut self.phase));
        }
        self.sync.rest();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        Self::PORTS.set_param(&mut self.phase, index, value);
    }

    /// Each voice's note, for the face (oscillators.md, Face).
    fn displays(&self, values: &mut [f32]) {
        values[0] = self.phase.pitch();
    }

    fn reset(&mut self) {
        self.osc.reset();
        self.phase.reset();
        self.sync.reset();
    }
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
        description: "Noise with the same loudness in every colour. White stays within -1 to 1; pink and brown often pass 1 and can reach about 3.",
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
        description: "White falls flat across the spectrum, pink falls 3 dB per octave, and brown falls 6 dB per octave.",
        min: 0.0,
        max: 2.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
.integer()
    .choices(&["White", "Pink", "Brown"])],
    role: ModuleRole::Dsp(|config: &ModuleConfig| Box::new(Noise::new(config.sample_rate))),
    panel: Panel::new(6, 3, &[
            Widget::select(0, 0, "colour"),
        ]),
    displays: &[],
    data: &[],
    roles: &[FillsRole::of(&roles::SOURCE)],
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
pub(crate) mod modal;
pub(crate) mod sweep;
pub use additive::ADDITIVE;
pub use modal::MODAL;
pub use sweep::SWEEP;

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &SINE,
    &SAW,
    &PULSE,
    &TRIANGLE,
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
