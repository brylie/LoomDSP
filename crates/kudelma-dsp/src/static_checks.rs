//! Compile-time promises. A host moves an algorithm to its audio thread, so
//! each must be `Send`. A caller computes coefficients once and passes them
//! each sample, so each must be `Copy`. Adding a field that breaks either fails
//! the build here.

use crate::{
    additive, blend, bowed, decimate, delay, dynamics, echo, envelope, euclid, fft, filter, gradient_noise, hard_sync,
    limiter, loudness, modal, noise, oscillator, phase, pitch_shift, plucks, random, resample, reverb, ring,
    sample_read, saw_table, shaken, shaper, skins, slew, solids, string, sweep, systems, tape, voice, wavetable,
};

const fn is_send<T: Send>() {}
const fn is_copy<T: Copy>() {}

const _: () = {
    is_send::<blend::MemberFade>();
    is_send::<bowed::Bowed>();
    is_send::<bowed::section::Section>();
    is_send::<delay::Allpass>();
    is_send::<delay::DelayLine>();
    is_send::<dynamics::Dynamics>();
    is_send::<dynamics::follower::Follower>();
    is_send::<echo::Heads>();
    is_send::<echo::Reverser>();
    is_send::<envelope::Envelope>();
    is_send::<decimate::Decimator>();
    is_send::<euclid::Pattern>();
    is_send::<fft::Dft>();
    is_send::<fft::Fft>();
    is_send::<filter::butterworth::Butterworth>();
    is_send::<filter::comb::Comb>();
    is_send::<filter::crossover::Crossover>();
    is_send::<filter::dc_blocker::DcBlocker>();
    is_send::<filter::eq::Cut>();
    is_send::<filter::eq::Section>();
    is_send::<filter::ladder::Ladder>();
    is_send::<filter::one_pole::OnePole>();
    is_send::<filter::phaser::Phaser>();
    is_send::<filter::svf::Svf>();
    is_send::<limiter::Limiter>();
    is_send::<loudness::LevelMatch>();
    is_send::<noise::Noise>();
    is_send::<hard_sync::Synced>();
    is_send::<oscillator::Pulse>();
    is_send::<oscillator::Saw>();
    is_send::<oscillator::Shaped>();
    is_send::<oscillator::Triangle>();
    is_send::<phase::Phasor>();
    is_send::<pitch_shift::Intervals>();
    is_send::<pitch_shift::PitchShifter>();
    is_send::<random::Drift>();
    is_send::<random::Rng>();
    is_send::<resample::Resampler>();
    is_send::<reverb::Diffuser>();
    is_send::<reverb::spring::Cascade>();
    is_send::<reverb::spring::Loop>();
    is_send::<reverb::spring::Spring>();
    is_send::<reverb::Fdn>();
    is_send::<reverb::PrimeTable>();
    is_send::<sample_read::SampleRead>();
    is_send::<shaper::Waveshaper>();
    is_send::<saw_table::SawTable>();
    is_send::<slew::Slew>();
    is_send::<sweep::Sweep>();
    is_send::<modal::Bank>();
    is_send::<plucks::Plucked>();
    is_send::<string::Wire>();
    is_send::<ring::Mallet>();
    is_send::<ring::Ring<8>>();
    is_send::<shaken::Shaken>();
    is_send::<skins::Skin>();
    is_send::<solids::Solid>();
    is_send::<additive::Bank>();
    is_send::<systems::bounce::Bounce>();
    is_send::<systems::brownian::Brownian>();
    is_send::<systems::flow::Stepper<3>>();
    is_send::<systems::henon::Henon>();
    is_send::<systems::logistic::Logistic>();
    is_send::<systems::lorenz::Lorenz>();
    is_send::<systems::pulse_coupled::PulseCoupled<4>>();
    is_send::<tape::Dropout>();
    is_send::<tape::Lift>();
    is_send::<tape::Stage>();
    is_send::<tape::Wobble>();
    is_send::<voice::Allocator>();
    is_send::<wavetable::builtin::BuiltinBuilder>();
    is_send::<wavetable::levels::LevelBuilder>();
    is_send::<wavetable::reader::Reader>();

    is_copy::<dynamics::Coefficients>();
    is_copy::<dynamics::follower::Coefficients>();
    is_copy::<echo::Reverser>();
    is_copy::<envelope::Settings>();
    is_copy::<euclid::Pattern>();
    is_copy::<fft::Complex>();
    is_copy::<filter::butterworth::Coefficients>();
    is_copy::<filter::comb::Settings>();
    is_copy::<gradient_noise::Fbm>();
    is_copy::<filter::crossover::Coefficients>();
    is_copy::<filter::eq::Coefficients>();
    is_copy::<filter::eq::CutCoefficients>();
    is_copy::<filter::ladder::Coefficients>();
    is_copy::<filter::one_pole::Coefficients>();
    is_copy::<filter::svf::Coefficients>();
    is_copy::<filter::tone::Coefficients>();
    is_copy::<filter::tone::Tone>();
    is_copy::<reverb::Absorber>();
    is_copy::<reverb::Absorption>();
    is_copy::<reverb::EarlyReflections>();
    is_copy::<reverb::Settings>();
    is_copy::<reverb::Taps>();
    is_copy::<random::Rng>();
    is_copy::<shaper::Curve>();
    is_copy::<sweep::Sweep>();
    is_copy::<modal::Bank>();
    is_copy::<plucks::Settings>();
    is_copy::<string::Loop>();
    is_copy::<bowed::Settings>();
    is_copy::<bowed::section::Settings>();
    is_copy::<shaken::Settings>();
    is_copy::<shaken::Shaken>();
    is_copy::<skins::Settings>();
    is_copy::<skins::Skin>();
    is_copy::<solids::Settings>();
    is_copy::<solids::Solid>();
    is_copy::<additive::Bank>();
    is_copy::<additive::Partials>();
    is_copy::<systems::bounce::Bounce>();
    is_copy::<systems::brownian::Brownian>();
    is_copy::<systems::brownian::Settings>();
    is_copy::<systems::flow::Stepper<3>>();
    is_copy::<systems::henon::Henon>();
    is_copy::<systems::logistic::Logistic>();
    is_copy::<systems::lorenz::Lorenz>();
    is_copy::<systems::pulse_coupled::PulseCoupled<4>>();
    is_copy::<shaper::Waveshaper>();
    is_copy::<tape::Dropout>();
    is_copy::<tape::Lift>();
    is_copy::<tape::LiftCoefficients>();
    is_copy::<tape::LossCoefficients>();
    is_copy::<tape::Speed>();
    is_copy::<tape::Stage>();
    is_copy::<tape::Wobble>();
    is_copy::<voice::Note>();
    is_copy::<voice::Voice>();
    is_copy::<wavetable::builtin::Builtin>();
    is_copy::<wavetable::levels::Level>();
    is_copy::<wavetable::reader::Reader>();
};
