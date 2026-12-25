//! Finished effects: modules that do a whole job, built from the plain
//! algorithms in `kudelma-dsp` (Buffer Repeat, MT-FX-04, the Delay,
//! MT-DELAY-04, the Reverb, MT-FX-01, the Modulated delay, MT-DELAY-05, the
//! Ring Modulator, MT-SHAPE-03, and Tape, MT-FX-18).

mod blend;
pub mod buffer_repeat;
pub mod delay;
pub mod modulated_delay;
pub mod phaser;
pub mod reverb;
pub mod ring;
pub mod subharmonic;
pub mod tape;
pub(crate) mod time_text;

/// The top of an effect's Output: +12 dB as a linear gain (ADR-0076,
/// rule 2).
pub(crate) const OUTPUT_TOP: f32 = 3.981_072;

/// An effect's Output: a level trim saved as a linear gain from 0 to `top`,
/// which reads in decibels and reaches −∞ at the bottom (ADR-0076, rule 2).
/// Most effects take [`OUTPUT_TOP`]; Dynamics reaches +24 dB.
pub(crate) const fn output_level(description: &'static str, top: f32, smooth: f32) -> kudelma_core::ParamSpec {
    kudelma_core::ParamSpec {
        name: "output",
        label: "Output",
        description,
        min: 0.0,
        max: top,
        default: 1.0,
        unit: "",
        options: kudelma_core::ParamOptions::DEFAULT,
    }
    .decibels()
    .smooth(smooth)
}

/// Words for the shared Tone (shapers.md, rule 6): "Dark 40%", "Flat",
/// "Thin 40%". The Delay, the Shaper, and Drive read them.
pub(crate) const TONE_WORDS: kudelma_core::Centred = kudelma_core::Centred {
    below: "Dark",
    centre: "Flat",
    above: "Thin",
    below_typed: "",
    above_typed: "",
};

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &buffer_repeat::BUFFER_REPEAT,
    &delay::DELAY,
    &modulated_delay::MODULATED_DELAY,
    &phaser::PHASER,
    &reverb::REVERB,
    &ring::RING,
    &subharmonic::SUBHARMONIC,
    &tape::TAPE,
];
