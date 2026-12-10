//! Finished effects: modules that do a whole job, built from the plain
//! algorithms in `loom-dsp` (the Delay, MT-DELAY-04, the Reverb,
//! MT-FX-01, and the Ring Modulator, MT-SHAPE-03).

mod blend;
pub mod delay;
pub mod reverb;
pub mod ring;
mod time_text;

/// The top of an effect's Output: +12 dB as a linear gain (ADR-0076,
/// rule 2).
pub(crate) const OUTPUT_TOP: f32 = 3.981_072;

/// An effect's Output: a level trim saved as a linear gain from 0 to `top`,
/// which reads in decibels and reaches −∞ at the bottom (ADR-0076, rule 2).
/// Most effects take [`OUTPUT_TOP`]; Dynamics reaches +24 dB.
pub(crate) const fn output_level(description: &'static str, top: f32, smooth: f32) -> loom_core::ParamSpec {
    loom_core::ParamSpec {
        name: "output",
        label: "Output",
        description,
        min: 0.0,
        max: top,
        default: 1.0,
        unit: "",
        options: loom_core::ParamOptions::DEFAULT,
    }
    .decibels()
    .smooth(smooth)
}

/// Words for the shared Tone (shapers.md, rule 6): "Dark 40%", "Flat",
/// "Thin 40%". The Delay, the Shaper, and Drive read them.
pub(crate) const TONE_WORDS: loom_core::Centred = loom_core::Centred {
    below: "Dark",
    centre: "Flat",
    above: "Thin",
    below_typed: "",
    above_typed: "",
};
