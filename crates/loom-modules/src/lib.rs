//! Built-in DSP modules for LoomDSP.
//!
//! The Phase 0 set is small on purpose: enough to build a playable synth from
//! primitives and to test feedback loops. Each module follows the same rules
//! as third-party modules (FR-SDK-01).
//!
//! Module IDs are stable. Never rename a released ID, port, or parameter.
//! Add a new version instead.

#![warn(missing_docs)]

use loom_core::{LoomError, ModuleDescriptor, Registry};
use std::sync::Arc;

mod cached;
pub mod clock;
pub mod display;
pub mod distort;
pub mod dynamics;
pub mod env;
pub mod eq;
mod fade;
pub mod filter;
pub mod fx;
pub mod gate;
pub mod io;
pub mod level;
pub mod lfo;
pub mod logic;
pub mod math;
pub mod midi;
pub mod mix;
pub mod note;
pub mod osc;
mod own_phase;
pub mod phase;
pub mod phys;
pub mod pitch;
pub mod rand;
pub mod route;
#[cfg(feature = "test-modules")]
pub mod sample;
mod steps;
pub mod structure;
#[cfg(feature = "test-modules")]
pub mod test_modules;
pub mod time;
pub mod transport;
pub mod ui;
pub mod voice;

/// Every built-in module.
pub static ALL: &[&ModuleDescriptor] = &[
    &phase::PHASE,
    &phase::PHASE_TRIGGER,
    &phase::WRAP,
    &phase::SCALE,
    &phase::RESET,
    &phase::SHIFT,
    &phase::REVERSE,
    &phase::WARP,
    &phase::MIRROR,
    &phase::FROM_CLOCK,
    &phase::SPLIT,
    &phase::SPAN,
    &phase::COUPLED,
    &lfo::LFO,
    &osc::SINE,
    &osc::SAW,
    &osc::PULSE,
    &osc::TRIANGLE,
    &osc::NOISE,
    &filter::SVF,
    &filter::ONEPOLE,
    &filter::LADDER,
    &filter::CROSSOVER,
    &filter::slope::SLOPE,
    &filter::all_pass_stage::ALL_PASS_STAGE,
    &filter::comb::COMB,
    &filter::low_pass_gate::LOW_PASS_GATE,
    &filter::biquad::BIQUAD,
    &filter::hilbert::HILBERT,
    &filter::bank::BANK,
    &eq::EQ,
    &dynamics::DYNAMICS,
    &fx::delay::DELAY,
    &fx::reverb::REVERB,
    &fx::subharmonic::SUBHARMONIC,
    &distort::shaper::SHAPER,
    &distort::reducer::REDUCER,
    &distort::drive::DRIVE,
    &env::ENVELOPE,
    &env::ENVELOPE_FOLLOWER,
    &env::FUNCTION_GENERATOR,
    &note::NOTE_VALUES,
    &math::ADD,
    &math::MUL,
    &math::SUB,
    &math::DIV,
    &math::CONSTANT,
    &math::PITCH_CONSTANT,
    &math::CONVERT,
    &math::FUNCTION,
    &level::AMP,
    &level::CONSTANT,
    &level::CLAMP,
    &level::SCALE,
    &level::REMAP,
    &mix::MIXER,
    &mix::STEREO_MIXER,
    &mix::CROSSFADE,
    &mix::JOIN,
    &mix::SPLIT,
    &route::SELECTOR,
    &io::UNIT_DELAY,
    &io::AUDIO_OUT,
    &io::AUDIO_IN,
    &midi::NOTE_IN,
    &voice::MERGE,
    &voice::SPLIT,
    &voice::SPREAD,
    &voice::ASSIGN,
    &note::CHORD,
    &note::FILTER,
    &note::VARIATION,
    &note::STRUM,
    &note::HOLD,
    &note::ARPEGGIATOR,
    &note::REPEAT,
    &midi::CONTROLLER_IN,
    &display::METER,
    &display::NUMBER,
    &display::SCOPE,
    &display::SPECTRUM,
    &display::XY,
    &clock::CLOCK,
    &clock::QUANTISE,
    &clock::START_RESET,
    &transport::TRANSPORT,
    &pitch::SCALE,
    &pitch::QUANTISE,
    &pitch::MATH,
    &gate::EUCLID,
    &gate::SHAPER,
    &gate::REPEATER,
    &logic::DIVIDE,
    &logic::COMPARE,
    &logic::LOGIC,
    &logic::MEMORY,
    &logic::COUNTER,
    &logic::STEP_SELECT,
    &logic::SHIFT_REGISTER,
    &logic::STATE_MACHINE,
    &rand::SAMPLE_HOLD,
    &rand::CHANCE,
    &rand::RANDOM,
    &rand::FRACTAL_NOISE,
    &phys::BOUNCE,
    &phys::BROWNIAN,
    &level::SLEW,
    &ui::BUTTON,
    &ui::MACRO,
    &time::DELAY,
    &time::ALLPASS,
    &structure::INPUT,
    &structure::OUTPUT,
    &structure::FADE,
    &structure::modes::SUM,
    &structure::modes::SPREAD_SUM,
    &structure::modes::MEMBER,
    &structure::modes::SELECT,
];

// Every built-in port and parameter has a label and a description, or this
// crate does not compile.
const _: () = loom_core::assert_documented(ALL);

/// The modules in [`ALL`] that the editor adds itself and never offers to
/// the player: the swap fade, and the modules the flattener adds for
/// sub-patch modes. Registered as internal, so the browser and
/// the help pages leave them out, while every check that runs over `ALL`
/// still covers them.
pub static INTERNAL: &[&ModuleDescriptor] = &[
    &structure::FADE,
    &structure::modes::SUM,
    &structure::modes::SPREAD_SUM,
    &structure::modes::MEMBER,
    &structure::modes::SELECT,
];

/// Adds every built-in module, the internal modules, and every initial
/// role to a registry.
pub fn register_all(registry: &mut Registry) -> Result<(), LoomError> {
    for role in loom_core::roles::ALL {
        registry.register_role(role)?;
    }
    for descriptor in ALL {
        if INTERNAL.iter().any(|d| std::ptr::eq(*d, *descriptor)) {
            registry.register_internal(descriptor)?;
        } else {
            registry.register(descriptor)?;
        }
    }
    Ok(())
}

/// A registry with every built-in module.
pub fn registry() -> Arc<Registry> {
    let mut registry = Registry::new();
    register_all(&mut registry).expect("built-in modules are valid and unique");
    Arc::new(registry)
}

#[cfg(test)]
mod tests;
