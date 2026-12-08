//! Finished effects: modules that do a whole job, built from the plain
//! algorithms in `loom-dsp` (the Delay, MT-DELAY-04, and the Reverb,
//! MT-FX-01).

mod blend;
pub mod delay;
pub mod reverb;
pub mod subharmonic;
mod time_text;

/// Words for the shared Tone (shapers.md, rule 6): "Dark 40%", "Flat",
/// "Thin 40%". The Delay, the Shaper, and Drive read them.
pub(crate) const TONE_WORDS: loom_core::Centred = loom_core::Centred {
    below: "Dark",
    centre: "Flat",
    above: "Thin",
    below_typed: "",
    above_typed: "",
};
