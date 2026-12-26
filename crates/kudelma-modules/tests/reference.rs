//! Reference renders of every built-in DSP module (FR-SDK-02, NFR-OSS-05).
//!
//! Each test checks that block size does not change the output, then
//! compares with `tests/reference/<name>.wav`. After an intended change,
//! update the files with `KUDELMA_UPDATE_REFERENCES=1 cargo test -p kudelma-modules`,
//! listen to them, and commit them.

use crate::common;
use kudelma_core::signal::trigger;
use kudelma_core::{MidiEvent, TransportSettings, input, param};
use kudelma_modules::{
    ALL, acoustic, chaos, clock, display, distort, dynamics, env, eq, field, filter, fx, gate, io, level, lfo, logic,
    math, midi, mix, note, osc, pattern, phase, phys, pitch, rand, route, seq, structure, time, transport, ui, voice,
};
use kudelma_test::{Harness, Signal, reference};

mod acoustic_set;
mod chaos_set;
mod clock_set;
mod display_set;
mod dynamics_set;
mod env_set;
mod eq_set;
mod field_set;
mod filter_set;
mod fx_set;
mod gate_set;
mod io_set;
mod level_set;
mod lfo_set;
mod logic_set;
mod math_set;
mod midi_set;
mod mix_set;
mod note_set;
mod osc_set;
mod pattern_set;
mod phase_set;
mod phys_set;
mod pitch_set;
mod rand_set;
mod seq_set;
mod structure_set;
mod time_set;
mod transport_set;
mod ui_set;
mod voice_set;

/// A 120 Hz square wave at 0.5, the filters' shared test input.
fn square_120(frame: usize) -> f32 {
    if (frame / 200).is_multiple_of(2) { 0.5 } else { -0.5 }
}

/// Reference render for `core.filter.slope`: a square wave through a 24 dB
/// low-pass whose cutoff sweeps up two octaves.
#[test]
fn slope() {
    Harness::new(&filter::slope::SLOPE)
        .seconds(0.1)
        .input(input!(filter::slope::SLOPE, "in"), Signal::from_fn(square_120))
        .input(
            input!(filter::slope::SLOPE, "cutoff"),
            Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.2),
        )
        .param(param!(filter::slope::SLOPE, "cutoff"), 400.0)
        .check(reference!("slope"));
}

/// Reference render for `core.filter.slope` as a 48 dB high-pass.
#[test]
fn slope_high_48() {
    Harness::new(&filter::slope::SLOPE)
        .seconds(0.1)
        .input(input!(filter::slope::SLOPE, "in"), Signal::from_fn(square_120))
        .param(param!(filter::slope::SLOPE, "response"), 1.0)
        .param(param!(filter::slope::SLOPE, "slope"), 5.0)
        .param(param!(filter::slope::SLOPE, "cutoff"), 1_000.0)
        .check(reference!("slope_high_48"));
}

/// Reference render for `core.filter.comb` in Peaks: a short click rings
/// as a plucked string at 220 Hz, darkened by Damping.
#[test]
fn comb() {
    Harness::new(&filter::comb::COMB)
        .seconds(0.2)
        .input(
            input!(filter::comb::COMB, "in"),
            Signal::from_fn(|frame| if frame < 20 { 0.5 } else { 0.0 }),
        )
        .param(param!(filter::comb::COMB, "frequency"), 220.0)
        .param(param!(filter::comb::COMB, "feedback"), 0.98)
        .param(param!(filter::comb::COMB, "damping"), 0.4)
        .check(reference!("comb"));
}

/// Reference render for `core.filter.comb` in Notches, with its frequency
/// sweeping up an octave under a square wave.
#[test]
fn comb_notches() {
    Harness::new(&filter::comb::COMB)
        .seconds(0.1)
        .input(input!(filter::comb::COMB, "in"), Signal::from_fn(square_120))
        .input(
            input!(filter::comb::COMB, "frequency"),
            Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1),
        )
        .param(param!(filter::comb::COMB, "form"), 1.0)
        .param(param!(filter::comb::COMB, "frequency"), 500.0)
        .check(reference!("comb_notches"));
}

/// Reference render for `core.filter.low-pass-gate` in Both: a square wave
/// struck twice, with a 50 ms Decay and some resonance.
#[test]
fn low_pass_gate() {
    Harness::new(&filter::low_pass_gate::LOW_PASS_GATE)
        .seconds(0.2)
        .input(
            input!(filter::low_pass_gate::LOW_PASS_GATE, "in"),
            Signal::from_fn(square_120),
        )
        .input(
            input!(filter::low_pass_gate::LOW_PASS_GATE, "trigger"),
            Signal::from_fn(|frame| trigger(frame % 4_800 < 10)),
        )
        .param(param!(filter::low_pass_gate::LOW_PASS_GATE, "decay"), 0.05)
        .param(param!(filter::low_pass_gate::LOW_PASS_GATE, "resonance"), 0.5)
        .check(reference!("low_pass_gate"));
}

/// Reference render for `core.filter.all-pass-stage` at second order: a
/// square wave whose edges are smeared, with the frequency sweeping up.
#[test]
fn all_pass_stage() {
    Harness::new(&filter::all_pass_stage::ALL_PASS_STAGE)
        .seconds(0.1)
        .input(
            input!(filter::all_pass_stage::ALL_PASS_STAGE, "in"),
            Signal::from_fn(square_120),
        )
        .input(
            input!(filter::all_pass_stage::ALL_PASS_STAGE, "frequency"),
            Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1),
        )
        .param(param!(filter::all_pass_stage::ALL_PASS_STAGE, "order"), 1.0)
        .param(param!(filter::all_pass_stage::ALL_PASS_STAGE, "frequency"), 500.0)
        .param(param!(filter::all_pass_stage::ALL_PASS_STAGE, "resonance"), 0.6)
        .check(reference!("all_pass_stage"));
}

/// Reference render for `core.filter.biquad`: a square wave through the
/// cookbook's 800 Hz low-pass at Q 2, with Back 1 moved by its jack.
#[test]
fn biquad() {
    Harness::new(&filter::biquad::BIQUAD)
        .seconds(0.1)
        .input(input!(filter::biquad::BIQUAD, "in"), Signal::from_fn(square_120))
        .input(
            input!(filter::biquad::BIQUAD, "back1"),
            Signal::from_fn(|frame| 0.002 * (frame as f32 * 0.002).sin()),
        )
        .param(param!(filter::biquad::BIQUAD, "forward0"), 0.002_669)
        .param(param!(filter::biquad::BIQUAD, "forward1"), 0.005_339)
        .param(param!(filter::biquad::BIQUAD, "forward2"), 0.002_669)
        .param(param!(filter::biquad::BIQUAD, "back1"), -1.938_39)
        .param(param!(filter::biquad::BIQUAD, "back2"), 0.949_067)
        .check(reference!("biquad"));
}

/// Reference render for `core.filter.quarter-cycle-pair`: a square wave split into
/// its two outputs and their envelope.
#[test]
fn hilbert() {
    Harness::new(&filter::hilbert::HILBERT)
        .seconds(0.1)
        .input(input!(filter::hilbert::HILBERT, "in"), Signal::from_fn(square_120))
        .check(reference!("hilbert"));
}

/// Reference render for `core.filter.bank` in Spaced: a square wave through
/// the bank, whose bands move up as the frequency input rises.
#[test]
fn filter_bank() {
    Harness::new(&filter::bank::BANK)
        .seconds(0.2)
        .input(input!(filter::bank::BANK, "in"), Signal::from_fn(square_120))
        .input(
            input!(filter::bank::BANK, "frequency"),
            Signal::from_fn(|frame| frame as f32 / 9_600.0 * 0.1),
        )
        .param(param!(filter::bank::BANK, "bands"), 6.0)
        .param(param!(filter::bank::BANK, "resonance"), 0.6)
        .check(reference!("filter_bank"));
}

/// Reference render for `core.filter.formant`: a 120 Hz square through the
/// default "hod" peaks, the centre rising an octave by its input while
/// Spacing and Depth move and the count steps from 3 to 5, so the glides,
/// the sliding peaks, a peak fading in, and the trim all play (filters.md,
/// Formant). The harness checks it at block sizes 1, 77, and 512.
#[test]
fn formant() {
    Harness::new(&filter::formant::FORMANT)
        .seconds(0.2)
        .input(input!(filter::formant::FORMANT, "in"), Signal::from_fn(square_120))
        .input(
            input!(filter::formant::FORMANT, "centre"),
            Signal::from_fn(|frame| frame as f32 / 9_600.0 * 0.1),
        )
        .param_at(0.06, param!(filter::formant::FORMANT, "spacing"), 0.4)
        .param_at(0.1, param!(filter::formant::FORMANT, "depth"), 20.0)
        .param_at(0.12, param!(filter::formant::FORMANT, "peaks"), 5.0)
        .check(reference!("formant"));
}

/// Reference render for `core.fx.subharmonic`: a 120 Hz square wave and an
/// octave below, changing to a third at the middle.
#[test]
fn subharmonic() {
    Harness::new(&fx::subharmonic::SUBHARMONIC)
        .seconds(0.2)
        .input(input!(fx::subharmonic::SUBHARMONIC, "in"), Signal::from_fn(square_120))
        .param_at(0.1, param!(fx::subharmonic::SUBHARMONIC, "division"), 3.0)
        .check(reference!("subharmonic"));
}

/// A harness for `core.route.selector`: eight tones, one per input, and a step
/// every 100 frames.
fn selector_harness() -> Harness {
    let harness = Harness::new(&route::SELECTOR)
        .seconds(0.1)
        .param(param!(route::SELECTOR, "count"), 8.0)
        .input(
            input!(route::SELECTOR, "trigger"),
            Signal::from_fn(|frame| if frame % 100 == 50 { 1.0 } else { 0.0 }),
        );
    common::selector_members()
        .into_iter()
        .zip(1..=8)
        .fold(harness, |harness, (member, n)| {
            harness.input(
                member,
                Signal::from_fn(move |frame| (frame as f32 * n as f32 * 0.03).sin() * 0.5),
            )
        })
}

/// Reference render for `core.route.selector` in Step mode: each step lands on
/// the same sample at every block size (the harness compares them).
#[test]
fn selector_step() {
    selector_harness().check(reference!("selector_step"));
}

/// Reference render for `core.route.selector` in Random mode: the picks are the
/// same at every block size.
#[test]
fn selector_random() {
    selector_harness()
        .param(param!(route::SELECTOR, "mode"), 2.0)
        .check(reference!("selector_random"));
}

/// A harness for `core.route.distributor`: a tone, sent on by a step every 100
/// frames to eight outputs, with a short fade so the switches overlap.
fn distributor_harness() -> Harness {
    Harness::new(&route::DISTRIBUTOR)
        .seconds(0.1)
        .param(param!(route::DISTRIBUTOR, "count"), 8.0)
        .param(param!(route::DISTRIBUTOR, "fade"), 0.001)
        .input(
            input!(route::DISTRIBUTOR, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.05).sin() * 0.5),
        )
        .input(
            input!(route::DISTRIBUTOR, "trigger"),
            Signal::from_fn(|frame| if frame % 100 == 50 { 1.0 } else { 0.0 }),
        )
}

/// Reference render for `core.route.distributor` in Step mode: each step
/// lands on the same sample at every block size.
#[test]
fn distributor_step() {
    distributor_harness().check(reference!("distributor_step"));
}

/// Reference render for `core.route.distributor` in Random mode: the picks
/// are the same at every block size.
#[test]
fn distributor_random() {
    distributor_harness()
        .param(param!(route::DISTRIBUTOR, "mode"), 2.0)
        .check(reference!("distributor_random"));
}

/// Reference render for `core.route.mute`: a tone muted by a gate that opens
/// and closes, with a 2 ms fade out and a 5 ms fade in.
#[test]
fn mute() {
    Harness::new(&route::MUTE)
        .seconds(0.05)
        .param(param!(route::MUTE, "fade_out"), 0.002)
        .param(param!(route::MUTE, "fade_in"), 0.005)
        .input(
            input!(route::MUTE, "in"),
            Signal::from_fn(|frame| (frame as f32 * 0.05).sin() * 0.5),
        )
        .input(
            input!(route::MUTE, "gate"),
            Signal::from_fn(|frame| if (600..1_500).contains(&frame) { 1.0 } else { 0.0 }),
        )
        .check(reference!("mute"));
}

/// Reference render for `core.route.matrix`: four tones, half of one in a
/// second output, turned one output on by a rotate gate every 400 frames,
/// with a 2 ms fade and a reset near the end.
#[test]
fn matrix_rotate() {
    Harness::new(&route::MATRIX)
        .seconds(0.05)
        .param(param!(route::MATRIX, "fade"), 0.002)
        .param(param!(route::MATRIX, "in1_to_out2"), 0.5)
        .param(param!(route::MATRIX, "mute_in3_to_out3"), 1.0)
        .input(
            input!(route::MATRIX, "in1"),
            Signal::from_fn(|frame| (frame as f32 * 0.03).sin() * 0.5),
        )
        .input(
            input!(route::MATRIX, "in2"),
            Signal::from_fn(|frame| (frame as f32 * 0.05).sin() * 0.5),
        )
        .input(
            input!(route::MATRIX, "in3"),
            Signal::from_fn(|frame| (frame as f32 * 0.07).sin() * 0.5),
        )
        .input(
            input!(route::MATRIX, "in4"),
            Signal::from_fn(|frame| (frame as f32 * 0.11).sin() * 0.5),
        )
        .input(
            input!(route::MATRIX, "rotate"),
            Signal::from_fn(|frame| if frame % 400 < 200 { 1.0 } else { 0.0 }),
        )
        .input(
            input!(route::MATRIX, "reset"),
            Signal::from_fn(|frame| if (2_000..2_100).contains(&frame) { 1.0 } else { 0.0 }),
        )
        .check(reference!("matrix_rotate"));
}

/// Reference render for `core.struct.sum`: three members at gain 0.5.
#[test]
fn struct_sum() {
    Harness::new(&structure::modes::SUM)
        .seconds(0.02)
        .input(input!(structure::modes::SUM, "in1"), Signal::phase(100.0))
        .input(input!(structure::modes::SUM, "in2"), Signal::constant(0.5))
        .input(input!(structure::modes::SUM, "in3"), Signal::phase(130.0))
        .param(param!(structure::modes::SUM, "factor"), 0.5)
        .param_at(0.01, param!(structure::modes::SUM, "factor"), 0.25)
        .check(reference!("struct_sum"));
}

/// Reference render for `core.struct.spread-sum`: three copies spread from
/// left to right, then four.
#[test]
fn struct_spread_sum() {
    Harness::new(&structure::modes::SPREAD_SUM)
        .seconds(0.02)
        .input(input!(structure::modes::SPREAD_SUM, "in1"), Signal::phase(100.0))
        .input(input!(structure::modes::SPREAD_SUM, "in2"), Signal::constant(0.5))
        .input(input!(structure::modes::SPREAD_SUM, "in3"), Signal::phase(130.0))
        .input(input!(structure::modes::SPREAD_SUM, "in4"), Signal::constant(-0.25))
        .param(param!(structure::modes::SPREAD_SUM, "copies"), 3.0)
        .param_at(0.01, param!(structure::modes::SPREAD_SUM, "copies"), 4.0)
        .check(reference!("struct_spread_sum"));
}

/// Reference render for `core.struct.member`: member 3, then 1.
#[test]
fn struct_member() {
    Harness::new(&structure::modes::MEMBER)
        .seconds(0.02)
        .param(param!(structure::modes::MEMBER, "member"), 3.0)
        .param_at(0.01, param!(structure::modes::MEMBER, "member"), 1.0)
        .check(reference!("struct_member"));
}

/// Reference render for `core.struct.select`: member 1, a fade to 2 that
/// turns back to 1 half way, a change to 3 during a fade that waits, and a
/// modulated Member between whole values.
#[test]
fn struct_select() {
    let member = Signal::from_fn(|frame| match frame {
        0..200 => 1.0,
        200..440 => 2.0,
        440..500 => 1.0,
        500..520 => 2.0,
        520..1_400 => 3.4,
        _ => 2.6,
    });
    Harness::new(&structure::modes::SELECT)
        .seconds(0.04)
        .input(input!(structure::modes::SELECT, "in1"), Signal::phase(100.0))
        .input(input!(structure::modes::SELECT, "in2"), Signal::constant(0.5))
        .input(input!(structure::modes::SELECT, "in3"), Signal::constant(-0.75))
        .input(input!(structure::modes::SELECT, "member"), member)
        .param(param!(structure::modes::SELECT, "members"), 3.0)
        .check(reference!("struct_select"));
}

/// Every module with a reference render above. Add a test above, and its
/// module here, when you add a module to `ALL`.
static TESTED: &[&kudelma_core::ModuleDescriptor] = &[
    &acoustic::BARS_AND_BELLS,
    &acoustic::CYMBAL,
    &acoustic::DRUM,
    &acoustic::PLUCKED_STRING,
    &acoustic::SHAKER,
    &acoustic::BOWED_STRING,
    &acoustic::STRING_SECTION,
    &phase::PHASE,
    &osc::OSCILLATOR,
    &osc::NOISE,
    &osc::WAVETABLE,
    &osc::SWEEP,
    &osc::MODAL,
    &osc::ADDITIVE,
    &filter::SVF,
    &filter::ONEPOLE,
    &filter::LADDER,
    &phase::WRAP,
    &math::PITCH_CONSTANT,
    &level::CONSTANT,
    &level::CLAMP,
    &level::SCALE,
    &level::REMAP,
    &mix::MIXER,
    &mix::STEREO_MIXER,
    &mix::CROSSFADE,
    &mix::JOIN,
    &mix::SPLIT,
    &dynamics::DYNAMICS,
    &distort::shaper::SHAPER,
    &distort::reducer::REDUCER,
    &distort::drive::DRIVE,
    &fx::buffer_repeat::BUFFER_REPEAT,
    &fx::delay::DELAY,
    &fx::reverb::REVERB,
    &fx::ring::RING,
    &fx::modulated_delay::MODULATED_DELAY,
    &fx::tape::TAPE,
    &fx::phaser::PHASER,
    &eq::EQ,
    &filter::CROSSOVER,
    &filter::slope::SLOPE,
    &filter::comb::COMB,
    &filter::low_pass_gate::LOW_PASS_GATE,
    &filter::all_pass_stage::ALL_PASS_STAGE,
    &filter::biquad::BIQUAD,
    &filter::hilbert::HILBERT,
    &filter::bank::BANK,
    &filter::formant::FORMANT,
    &fx::subharmonic::SUBHARMONIC,
    &io::AUDIO_IN,
    &logic::COMPARE,
    &logic::LOGIC,
    &logic::MEMORY,
    &rand::SAMPLE_HOLD,
    &rand::CHANCE,
    &rand::RANDOM,
    &level::SLEW,
    &phase::SCALE,
    &lfo::LFO,
    &env::ENVELOPE,
    &math::ADD,
    &math::MUL,
    &math::SUB,
    &math::DIV,
    &math::CONSTANT,
    &math::CONVERT,
    &math::FUNCTION,
    &gate::REPEATER,
    &logic::SHIFT_REGISTER,
    &logic::STATE_MACHINE,
    &level::AMP,
    &midi::NOTE_IN,
    &voice::MERGE,
    &voice::SPLIT,
    &voice::SPREAD,
    &voice::ASSIGN,
    &voice::PARTS,
    &note::CHORD_SEQUENCER,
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
    &logic::DIVIDE,
    &logic::COUNTER,
    &logic::STEP_SELECT,
    &ui::BUTTON,
    &ui::MACRO,
    &gate::EUCLID,
    &gate::AUTOMATON,
    &gate::MARKOV,
    &gate::SHAPER,
    &clock::QUANTISE,
    &clock::START_RESET,
    &phase::SPLIT,
    &phase::SPAN,
    &route::SELECTOR,
    &route::DISTRIBUTOR,
    &route::MUTE,
    &route::MATRIX,
    &mix::PAN,
    &mix::WIDTH,
    &mix::MID_SIDE_SPLIT,
    &mix::MID_SIDE_JOIN,
    &env::SLOPE,
    &logic::VALUE_STACK,
    &logic::TO_BITS,
    &logic::FROM_BITS,
    &phase::SHIFT,
    &phase::WARP,
    &phase::MIRROR,
    &phase::FROM_CLOCK,
    &phase::COUPLED,
    &rand::FRACTAL_NOISE,
    &chaos::ATTRACTOR,
    &chaos::ITERATED_MAP,
    &chaos::CHAOTIC_SOURCE,
    &phys::BOUNCE,
    &pattern::ESCAPE_TIME,
    &phys::BROWNIAN,
    &field::VORONOI,
    &phys::PENDULUM,
    &time::DELAY,
    &time::ALLPASS,
    &clock::CLOCK,
    &transport::TRANSPORT,
    &pitch::SCALE,
    &pitch::QUANTISE,
    &pitch::MATH,
    &pitch::CHORD,
    &display::SPECTRUM,
    &display::XY,
    &structure::INPUT,
    &structure::OUTPUT,
    &structure::FADE,
    &structure::modes::SUM,
    &structure::modes::SPREAD_SUM,
    &structure::modes::MEMBER,
    &structure::modes::SELECT,
    &env::ENVELOPE_FOLLOWER,
    &env::FUNCTION_GENERATOR,
    &env::CURVE,
    &env::SEGMENT_ENVELOPE,
    &note::NOTE_VALUES,
    &seq::LANES,
    &ui::XY_PAD,
    &ui::KEYBOARD,
    &midi::KEY_STATE,
    // Joined as cables before the graph compiles, so a link is heard
    // only in a patch: `patch-library/patches/named-links.ron`, checked by
    // `patches::every_example_patch_matches_its_reference`.
    &route::SEND,
    &route::RECEIVE,
];

/// Every DSP module in `ALL` has a reference render above. A module with no
/// outputs, such as Note Monitor, is left out: no outputs means no render,
/// so its tests check its displays instead.
#[test]
fn every_dsp_module_has_a_reference_test() {
    let tested = TESTED.iter().map(|descriptor| descriptor.id).collect::<Vec<_>>();
    for descriptor in ALL {
        // A module with no outputs has nothing to render: Note Monitor
        // only shows what arrives, and `players.rs` checks what it shows.
        if descriptor.role.factory().is_some() && !descriptor.outputs.is_empty() {
            assert!(
                tested.contains(&descriptor.id),
                "{} has no reference test",
                descriptor.id
            );
        }
    }
}

/// A 100 Hz triangle-ish ramp for the gate modules, 0 to 1.
fn ramp() -> Signal {
    Signal::from_fn(|frame| (frame % 480) as f32 / 480.0)
}

/// A slow triangle from 0 to 1 and back, every 960 frames, with a wobble of
/// 0.02 that flips every frame, so it crosses 0.5 many times on each pass.
fn noisy_triangle() -> Signal {
    Signal::from_fn(|frame| {
        let at = (frame % 960) as f32 / 480.0;
        let triangle = if at < 1.0 { at } else { 2.0 - at };
        triangle + if frame % 2 == 0 { 0.02 } else { -0.02 }
    })
}

/// A decaying tone, loud at the start and quiet at the end, so a curve acts on
/// both sides of its threshold.
fn falling_tone(frame: usize) -> f32 {
    (frame as f32 * 0.05).sin() * (-(frame as f32) / 2_000.0).exp()
}

/// Every curve of the Wave Shaper, on a falling tone at +18 dB of drive, with a
/// little bias: Harmonic at its default, 3 (shapers.md, Curves).
#[test]
fn shaper() {
    for (curve, path) in [
        (0.0, reference!("shaper_saturate")),
        (1.0, reference!("shaper_soft_clip")),
        (2.0, reference!("shaper_hard_clip")),
        (3.0, reference!("shaper_fold")),
        (4.0, reference!("shaper_rectify")),
        (5.0, reference!("shaper_half_rectify")),
        (6.0, reference!("shaper_harmonic")),
    ] {
        Harness::new(&distort::shaper::SHAPER)
            .seconds(0.1)
            .input(input!(distort::shaper::SHAPER, "in"), Signal::from_fn(falling_tone))
            .param(param!(distort::shaper::SHAPER, "curve"), curve)
            .param(param!(distort::shaper::SHAPER, "drive"), 0.5)
            .param(param!(distort::shaper::SHAPER, "bias"), 0.1)
            .check(path);
    }
}

/// Every mode of Drive, on a falling tone at the default drive, with Low
/// cut raised so it plays too (shapers.md, Modes).
#[test]
fn drive() {
    for (mode, path) in [
        (0.0, reference!("drive_warm")),
        (1.0, reference!("drive_tape")),
        (2.0, reference!("drive_tube")),
        (3.0, reference!("drive_overdrive")),
        (4.0, reference!("drive_distortion")),
        (5.0, reference!("drive_fuzz")),
    ] {
        Harness::new(&distort::drive::DRIVE)
            .seconds(0.1)
            .input(input!(distort::drive::DRIVE, "in"), Signal::from_fn(falling_tone))
            .param(param!(distort::drive::DRIVE, "mode"), mode)
            .param(param!(distort::drive::DRIVE, "low_cut"), 120.0)
            .check(path);
    }
}

/// The Bit Reducer on a falling tone at 6 bits and 6 kHz, with half
/// jitter, dither, and Smooth on, so the hold, both seeded streams, and the
/// filter all play (shapers.md, Bit Reducer rules).
#[test]
fn bit_reducer() {
    Harness::new(&distort::reducer::REDUCER)
        .seconds(0.1)
        .input(input!(distort::reducer::REDUCER, "in"), Signal::from_fn(falling_tone))
        .param(param!(distort::reducer::REDUCER, "bits"), 6.0)
        .param(param!(distort::reducer::REDUCER, "rate"), 6_000.0)
        .param(param!(distort::reducer::REDUCER, "jitter"), 0.5)
        .param(param!(distort::reducer::REDUCER, "dither"), 1.0)
        .param(param!(distort::reducer::REDUCER, "smooth"), 1.0)
        .check(reference!("bit_reducer"));
}

/// The Ring Modulator on a falling tone with its own sine at 440 Hz, at a
/// mix of 70% ring, so the dry input and the product both play
/// (shapers.md, Ring Modulator rules).
#[test]
fn ring_modulator() {
    Harness::new(&fx::ring::RING)
        .seconds(0.1)
        .input(input!(fx::ring::RING, "in"), Signal::from_fn(falling_tone))
        .param(param!(fx::ring::RING, "mix"), 0.7)
        .param(param!(fx::ring::RING, "frequency"), 440.0)
        .check(reference!("ring_modulator"));
}

/// The Modulated delay in Chorus mode on a falling tone, swept at
/// 4 Hz so the copy moves within the render (modulated-delay.md, rules).
#[test]
fn modulated_delay_chorus() {
    Harness::new(&fx::modulated_delay::MODULATED_DELAY)
        .seconds(0.25)
        .input(
            input!(fx::modulated_delay::MODULATED_DELAY, "in"),
            Signal::from_fn(falling_tone),
        )
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "mode"), 0.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "rate"), 4.0)
        .check(reference!("modulated_delay_chorus"));
}

/// The Modulated delay in Ensemble mode on a falling tone, swept at
/// 4 Hz so the copy moves within the render (modulated-delay.md, rules).
#[test]
fn modulated_delay_ensemble() {
    Harness::new(&fx::modulated_delay::MODULATED_DELAY)
        .seconds(0.25)
        .input(
            input!(fx::modulated_delay::MODULATED_DELAY, "in"),
            Signal::from_fn(falling_tone),
        )
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "mode"), 1.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "rate"), 4.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "copies"), 4.0)
        .check(reference!("modulated_delay_ensemble"));
}

/// The Modulated delay in Flanger mode on a falling tone, swept at
/// 4 Hz so the copy moves within the render (modulated-delay.md, rules).
#[test]
fn modulated_delay_flanger() {
    Harness::new(&fx::modulated_delay::MODULATED_DELAY)
        .seconds(0.25)
        .input(
            input!(fx::modulated_delay::MODULATED_DELAY, "in"),
            Signal::from_fn(falling_tone),
        )
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "mode"), 2.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "rate"), 4.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "delay"), 0.002)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "feedback"), 0.7)
        .check(reference!("modulated_delay_flanger"));
}

/// The Modulated delay in Through-zero mode on a falling tone, swept at
/// 4 Hz so the copy moves within the render (modulated-delay.md, rules).
#[test]
fn modulated_delay_through_zero() {
    Harness::new(&fx::modulated_delay::MODULATED_DELAY)
        .seconds(0.25)
        .input(
            input!(fx::modulated_delay::MODULATED_DELAY, "in"),
            Signal::from_fn(falling_tone),
        )
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "mode"), 3.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "rate"), 4.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "delay"), 0.002)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "depth"), 1.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "feedback"), -0.5)
        .check(reference!("modulated_delay_through_zero"));
}

/// The Modulated delay in Vibrato mode on a falling tone, swept at
/// 4 Hz so the copy moves within the render (modulated-delay.md, rules).
#[test]
fn modulated_delay_vibrato() {
    Harness::new(&fx::modulated_delay::MODULATED_DELAY)
        .seconds(0.25)
        .input(
            input!(fx::modulated_delay::MODULATED_DELAY, "in"),
            Signal::from_fn(falling_tone),
        )
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "mode"), 4.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "rate"), 4.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "depth"), 0.5)
        .check(reference!("modulated_delay_vibrato"));
}

/// The Modulated delay in Doubler mode on a falling tone, swept at
/// 4 Hz so the copy moves within the render (modulated-delay.md, rules).
#[test]
fn modulated_delay_doubler() {
    Harness::new(&fx::modulated_delay::MODULATED_DELAY)
        .seconds(0.25)
        .input(
            input!(fx::modulated_delay::MODULATED_DELAY, "in"),
            Signal::from_fn(falling_tone),
        )
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "mode"), 5.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "rate"), 4.0)
        .param(param!(fx::modulated_delay::MODULATED_DELAY, "seed"), 3.0)
        .check(reference!("modulated_delay_doubler"));
}

/// The Phaser on a falling tone, 6 stages swept at 4 Hz over 3 octaves
/// with 70% feedback, so the notches move through the tone and the loop
/// rings; the stereo offset makes the right side differ (phaser.md, rules).
#[test]
fn phaser() {
    Harness::new(&fx::phaser::PHASER)
        .seconds(0.25)
        .input(input!(fx::phaser::PHASER, "in"), Signal::from_fn(falling_tone))
        .param(param!(fx::phaser::PHASER, "stages"), 2.0)
        .param(param!(fx::phaser::PHASER, "rate"), 4.0)
        .param(param!(fx::phaser::PHASER, "depth"), 3.0)
        .param(param!(fx::phaser::PHASER, "feedback"), 0.7)
        .check(reference!("phaser"));
}

/// Every Delay mode built so far: a stereo burst, echoed at 50 ms with
/// feedback, a dark Tone, and Spread, so the loop's parts all take part.
#[test]
fn delay_effect() {
    for (mode, path) in [
        (0.0, reference!("delay_effect_clean")),
        (1.0, reference!("delay_effect_tape")),
        (2.0, reference!("delay_effect_diffuse")),
        (3.0, reference!("delay_effect_analog")),
        (4.0, reference!("delay_effect_reverse")),
        (5.0, reference!("delay_effect_shimmer")),
    ] {
        let burst = |rate: f32| {
            Signal::from_fn(move |frame| {
                if frame < 2_400 {
                    0.4 * (frame as f32 * rate).sin()
                } else {
                    0.0
                }
            })
        };
        Harness::new(&fx::delay::DELAY)
            .seconds(0.25)
            .stereo_input(input!(fx::delay::DELAY, "in"), [burst(0.05), burst(0.07)])
            .param(param!(fx::delay::DELAY, "mode"), mode)
            .param(param!(fx::delay::DELAY, "time_mode"), 0.0)
            .param(param!(fx::delay::DELAY, "time"), 0.05)
            .param(param!(fx::delay::DELAY, "feedback"), 0.6)
            .param(param!(fx::delay::DELAY, "tone"), -0.3)
            .param(param!(fx::delay::DELAY, "spread"), 0.4)
            .param(param!(fx::delay::DELAY, "mix"), 0.5)
            .check(path);
    }
}

/// A sine sweep through Stutter: a forward or backward repeat from
/// 0.1 s to 0.35 s, then a stop from 0.4 s. `reverse` is 0 or 1.
fn buffer_repeat_render(reverse: f32) -> Harness {
    let sweep =
        |rate: f32| Signal::from_fn(move |frame| 0.4 * (frame as f32 * rate * (1.0 + frame as f32 / 24_000.0)).sin());
    let gate = |from: f32, to: f32| {
        Signal::from_fn(move |frame| {
            let t = frame as f32 / 48_000.0;
            if t >= from && t < to { 1.0 } else { 0.0 }
        })
    };
    Harness::new(&fx::buffer_repeat::BUFFER_REPEAT)
        .seconds(0.6)
        .stereo_input(
            input!(fx::buffer_repeat::BUFFER_REPEAT, "in"),
            [sweep(0.03), sweep(0.04)],
        )
        .input(input!(fx::buffer_repeat::BUFFER_REPEAT, "repeat"), gate(0.1, 0.35))
        .input(input!(fx::buffer_repeat::BUFFER_REPEAT, "stop"), gate(0.4, 1.0))
        .param(param!(fx::buffer_repeat::BUFFER_REPEAT, "length"), 0.04)
        .param(param!(fx::buffer_repeat::BUFFER_REPEAT, "reverse"), reverse)
        .param(param!(fx::buffer_repeat::BUFFER_REPEAT, "stop_time"), 0.15)
}

/// Stutter, forwards: the slice loops, then the sound slows to a halt.
#[test]
fn buffer_repeat_forward() {
    buffer_repeat_render(0.0).check(reference!("buffer_repeat_forward"));
}

/// Stutter, backwards: each repeat after the first plays end to start.
#[test]
fn buffer_repeat_reverse() {
    buffer_repeat_render(1.0).check(reference!("buffer_repeat_reverse"));
}

/// A stereo burst through a Reverb, at a short decay so the render holds its
/// early taps and the start of its tail. `changes` sets parameters partway.
fn reverb_burst(mode: f32, changes: &[(f64, kudelma_core::ParamKey, f32)]) -> Harness {
    let burst = |rate: f32| {
        Signal::from_fn(move |frame| {
            if frame < 2_400 {
                0.4 * (frame as f32 * rate).sin()
            } else {
                0.0
            }
        })
    };
    let mut harness = Harness::new(&fx::reverb::REVERB)
        .seconds(0.3)
        .stereo_input(input!(fx::reverb::REVERB, "in"), [burst(0.05), burst(0.07)])
        .param(param!(fx::reverb::REVERB, "mode"), mode)
        .param(param!(fx::reverb::REVERB, "decay"), 0.6)
        .param(param!(fx::reverb::REVERB, "pre_delay"), 0.01)
        .param(param!(fx::reverb::REVERB, "damping"), 0.5)
        .param(param!(fx::reverb::REVERB, "modulation"), 0.5)
        .param(param!(fx::reverb::REVERB, "mix"), 0.5);
    for &(seconds, name, value) in changes {
        harness = harness.param_at(seconds, name, value);
    }
    harness
}

/// Every Reverb mode: its taps, diffusers, lines, absorption, and
/// modulation all take part, and in Shimmer its path too.
#[test]
fn reverb() {
    for (mode, path) in [
        (0.0, reference!("reverb_room")),
        (1.0, reference!("reverb_hall")),
        (2.0, reference!("reverb_plate")),
        (3.0, reference!("reverb_cloud")),
        (4.0, reference!("reverb_spring")),
        (5.0, reference!("reverb_shimmer")),
    ] {
        reverb_burst(mode, &[]).check(path);
    }
}

/// A Reverb changing mode and size while its tail rings: the lengths glide
/// and the early taps crossfade, at every block size alike.
#[test]
fn reverb_changes() {
    reverb_burst(
        1.0,
        &[
            (0.08, param!(fx::reverb::REVERB, "mode"), 2.0),
            (0.12, param!(fx::reverb::REVERB, "size"), 0.3),
            (0.2, param!(fx::reverb::REVERB, "mode"), 0.0),
        ],
    )
    .check(reference!("reverb_changes"));
}

/// A Reverb in Shimmer changing its interval, then changing to Hall, while
/// its tail rings: the shifted outputs crossfade, then the path fades out and
/// is cleared.
#[test]
fn reverb_shimmer_changes() {
    reverb_burst(
        5.0,
        &[
            (0.08, param!(fx::reverb::REVERB, "interval"), 1.0),
            (0.2, param!(fx::reverb::REVERB, "mode"), 1.0),
        ],
    )
    .check(reference!("reverb_shimmer_changes"));
}

/// A Reverb changing from Hall to Cloud and back while its tail rings:
/// Cloud's all-passes in the lines come in empty and fade in, then fade out.
#[test]
fn reverb_cloud_changes() {
    reverb_burst(
        1.0,
        &[
            (0.08, param!(fx::reverb::REVERB, "mode"), 3.0),
            (0.2, param!(fx::reverb::REVERB, "mode"), 1.0),
        ],
    )
    .check(reference!("reverb_cloud_changes"));
}

/// A Reverb changing from Hall to Spring and back while its tail rings: the
/// spring comes in empty and takes over, then the network comes in empty and
/// takes over again, at every block size alike.
#[test]
fn reverb_spring_changes() {
    reverb_burst(
        1.0,
        &[
            (0.08, param!(fx::reverb::REVERB, "mode"), 4.0),
            (0.2, param!(fx::reverb::REVERB, "mode"), 1.0),
        ],
    )
    .check(reference!("reverb_spring_changes"));
}

/// C major over 12 equal, as the patch's only scale.
fn c_major_tables() -> kudelma_core::ScaleTables {
    let major = kudelma_core::scale::Scale::from_classes(0, &[0, 2, 4, 5, 7, 9, 11]);
    kudelma_core::ScaleTables {
        tuning: kudelma_core::scale::Tuning::EQUAL_12,
        scales: kudelma_core::scale::ScaleSet::new(&[major]).unwrap(),
    }
}
