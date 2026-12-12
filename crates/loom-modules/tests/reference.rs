//! Reference renders of every built-in DSP module (FR-SDK-02, NFR-OSS-05).
//!
//! Each test checks that block size does not change the output, then
//! compares with `tests/reference/<name>.wav`. After an intended change,
//! update the files with `LOOM_UPDATE_REFERENCES=1 cargo test -p loom-modules`,
//! listen to them, and commit them.

use loom_core::signal::trigger;
use loom_core::{MidiEvent, TransportSettings};
use loom_modules::{
    ALL, clock, display, distort, dynamics, env, eq, filter, fx, gate, io, level, lfo, logic, math, midi, mix, note,
    osc, phase, phys, pitch, rand, route, structure, time, transport, ui,
};
use loom_test::{Harness, Signal, reference};

#[test]
fn phase() {
    Harness::new(&phase::PHASE)
        .seconds(0.1)
        // Middle C, a fifth up, gliding up an octave.
        .input("pitch", Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1))
        .input("reset", Signal::gate(0.05, 0.06))
        .param("tune", 7.0)
        .check(reference!("phase"));
}

#[test]
fn sine() {
    Harness::new(&osc::SINE)
        .seconds(0.05)
        .input("phase", Signal::phase(440.0))
        .check(reference!("sine"));
}

#[test]
fn saw() {
    Harness::new(&osc::SAW)
        .seconds(0.05)
        .input("phase", Signal::phase(220.0))
        .check(reference!("saw"));
}

/// Reference render for `loom.osc.pulse`.
#[test]
fn pulse() {
    Harness::new(&osc::PULSE)
        .seconds(0.05)
        .input("phase", Signal::phase(220.0))
        .param("width", 0.25)
        .check(reference!("pulse"));
}

/// Reference render for `loom.osc.triangle`.
#[test]
fn triangle() {
    Harness::new(&osc::TRIANGLE)
        .seconds(0.05)
        .input("phase", Signal::phase(220.0))
        .check(reference!("triangle"));
}

/// Reference renders for the four oscillators with no phase cable: each
/// runs its own phase from a gliding pitch and its tune and octave knobs
/// (`docs/design/oscillators.md`, rule 1).
#[test]
fn oscillators_at_pitch() {
    for (descriptor, name) in [
        (&osc::SINE, reference!("sine_at_pitch")),
        (&osc::SAW, reference!("saw_at_pitch")),
        (&osc::PULSE, reference!("pulse_at_pitch")),
        (&osc::TRIANGLE, reference!("triangle_at_pitch")),
    ] {
        Harness::new(descriptor)
            .seconds(0.05)
            // A fifth below middle C, gliding up two octaves.
            .input(
                "pitch",
                Signal::from_fn(|frame| -7.0 / 120.0 + frame as f32 / 2_400.0 * 0.2),
            )
            .param("tune", 5.0)
            .param("octave", -1.0)
            .check(name);
    }
}

/// Reference renders for the four oscillators with phase modulation: an
/// octave below middle C on the own phase, with `phase_mod` a sine of 0.5 cycle
/// at the same pitch. Its peak speed is more than the pitch, so the read
/// runs backward for part of each cycle (`docs/design/oscillators.md`,
/// Phase modulation).
#[test]
fn oscillators_with_pm() {
    let hz = 261.625_57 / 2.0;
    for (descriptor, name) in [
        (&osc::SINE, reference!("sine_with_pm")),
        (&osc::SAW, reference!("saw_with_pm")),
        (&osc::PULSE, reference!("pulse_with_pm")),
        (&osc::TRIANGLE, reference!("triangle_with_pm")),
    ] {
        Harness::new(descriptor)
            .seconds(0.05)
            .input("pitch", Signal::constant(-0.1))
            .input(
                "phase_mod",
                Signal::from_fn(move |frame| 0.5 * (std::f32::consts::TAU * hz * frame as f32 / 48_000.0).sin()),
            )
            .check(name);
    }
}

#[test]
fn noise() {
    Harness::new(&osc::NOISE)
        .seconds(0.05)
        .param("seed", 7.0)
        .check(reference!("noise"));
}

#[test]
fn svf() {
    Harness::new(&filter::SVF)
        .seconds(0.1)
        // A 120 Hz square wave.
        .input(
            "in",
            Signal::from_fn(|frame| if (frame / 200) % 2 == 0 { 0.5 } else { -0.5 }),
        )
        // Sweeps the cutoff up two octaves.
        .input("cutoff", Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.2))
        .param("cutoff", 400.0)
        .param("resonance", 0.6)
        .check(reference!("svf"));
}

/// Reference render for `loom.filter.one-pole`: a square wave through a
/// cutoff that sweeps up an octave.
#[test]
fn onepole() {
    Harness::new(&filter::ONEPOLE)
        .seconds(0.1)
        .input(
            "in",
            Signal::from_fn(|frame| if (frame / 200) % 2 == 0 { 0.5 } else { -0.5 }),
        )
        .input("cutoff", Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1))
        .param("cutoff", 300.0)
        .check(reference!("onepole"));
}

/// Reference render for `loom.filter.ladder` at 24 dB: a square wave with
/// the cutoff sweeping up two octaves, high resonance, and some drive.
#[test]
fn ladder() {
    Harness::new(&filter::LADDER)
        .seconds(0.1)
        .input(
            "in",
            Signal::from_fn(|frame| if (frame / 200) % 2 == 0 { 0.5 } else { -0.5 }),
        )
        .input("cutoff", Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.2))
        .param("cutoff", 400.0)
        .param("resonance", 0.8)
        .param("drive", 0.4)
        .check(reference!("ladder"));
}

/// Reference render for `loom.filter.ladder` at 18 dB and resonance 1: a
/// short burst, then the filter sings on its own at about 1.7 times the
/// cutoff.
#[test]
fn ladder_18() {
    Harness::new(&filter::LADDER)
        .seconds(0.3)
        .input("in", Signal::from_fn(|frame| if frame < 100 { 0.3 } else { 0.0 }))
        .param("cutoff", 300.0)
        .param("resonance", 1.0)
        .param("slope", 1.0)
        .check(reference!("ladder_18"));
}

/// A 120 Hz square wave at 0.5, the filters' shared test input.
fn square_120(frame: usize) -> f32 {
    if (frame / 200).is_multiple_of(2) { 0.5 } else { -0.5 }
}

/// Reference render for `loom.filter.slope`: a square wave through a 24 dB
/// low-pass whose cutoff sweeps up two octaves.
#[test]
fn slope() {
    Harness::new(&filter::slope::SLOPE)
        .seconds(0.1)
        .input("in", Signal::from_fn(square_120))
        .input("cutoff", Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.2))
        .param("cutoff", 400.0)
        .check(reference!("slope"));
}

/// Reference render for `loom.filter.slope` as a 48 dB high-pass.
#[test]
fn slope_high_48() {
    Harness::new(&filter::slope::SLOPE)
        .seconds(0.1)
        .input("in", Signal::from_fn(square_120))
        .param("response", 1.0)
        .param("slope", 5.0)
        .param("cutoff", 1_000.0)
        .check(reference!("slope_high_48"));
}

/// Reference render for `loom.filter.comb` in Peaks: a short click rings
/// as a plucked string at 220 Hz, darkened by Damping.
#[test]
fn comb() {
    Harness::new(&filter::comb::COMB)
        .seconds(0.2)
        .input("in", Signal::from_fn(|frame| if frame < 20 { 0.5 } else { 0.0 }))
        .param("feedback", 0.98)
        .param("damping", 0.4)
        .check(reference!("comb"));
}

/// Reference render for `loom.filter.comb` in Notches, with its frequency
/// sweeping up an octave under a square wave.
#[test]
fn comb_notches() {
    Harness::new(&filter::comb::COMB)
        .seconds(0.1)
        .input("in", Signal::from_fn(square_120))
        .input("frequency", Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1))
        .param("form", 1.0)
        .param("frequency", 500.0)
        .check(reference!("comb_notches"));
}

/// Reference render for `loom.filter.low-pass-gate` in Both: a square wave
/// struck twice, with a 50 ms Decay and some resonance.
#[test]
fn low_pass_gate() {
    Harness::new(&filter::low_pass_gate::LOW_PASS_GATE)
        .seconds(0.2)
        .input("in", Signal::from_fn(square_120))
        .input("trigger", Signal::from_fn(|frame| trigger(frame % 4_800 < 10)))
        .param("decay", 0.05)
        .param("resonance", 0.5)
        .check(reference!("low_pass_gate"));
}

/// Reference render for `loom.filter.all-pass-stage` at second order: a
/// square wave whose edges are smeared, with the frequency sweeping up.
#[test]
fn all_pass_stage() {
    Harness::new(&filter::all_pass_stage::ALL_PASS_STAGE)
        .seconds(0.1)
        .input("in", Signal::from_fn(square_120))
        .input("frequency", Signal::from_fn(|frame| frame as f32 / 4_800.0 * 0.1))
        .param("order", 1.0)
        .param("frequency", 500.0)
        .param("resonance", 0.6)
        .check(reference!("all_pass_stage"));
}

/// Reference render for `loom.filter.biquad`: a square wave through the
/// cookbook's 800 Hz low-pass at Q 2, with Back 1 moved by its jack.
#[test]
fn biquad() {
    Harness::new(&filter::biquad::BIQUAD)
        .seconds(0.1)
        .input("in", Signal::from_fn(square_120))
        .input("back1", Signal::from_fn(|frame| 0.002 * (frame as f32 * 0.002).sin()))
        .param("forward0", 0.002_669)
        .param("forward1", 0.005_339)
        .param("forward2", 0.002_669)
        .param("back1", -1.938_39)
        .param("back2", 0.949_067)
        .check(reference!("biquad"));
}

/// Reference render for `loom.filter.hilbert`: a square wave split into
/// its two outputs and their envelope.
#[test]
fn hilbert() {
    Harness::new(&filter::hilbert::HILBERT)
        .seconds(0.1)
        .input("in", Signal::from_fn(square_120))
        .check(reference!("hilbert"));
}

/// Reference render for `loom.filter.bank` in Spaced: a square wave through
/// the bank, whose bands move up as the frequency input rises.
#[test]
fn filter_bank() {
    Harness::new(&filter::bank::BANK)
        .seconds(0.2)
        .input("in", Signal::from_fn(square_120))
        .input("frequency", Signal::from_fn(|frame| frame as f32 / 9_600.0 * 0.1))
        .param("bands", 6.0)
        .param("resonance", 0.6)
        .check(reference!("filter_bank"));
}

/// Reference render for `loom.fx.subharmonic`: a 120 Hz square wave and an
/// octave below, changing to a third at the middle.
#[test]
fn subharmonic() {
    Harness::new(&fx::subharmonic::SUBHARMONIC)
        .seconds(0.2)
        .input("in", Signal::from_fn(square_120))
        .param_at(0.1, "division", 3.0)
        .check(reference!("subharmonic"));
}

/// Reference render for `loom.mod.envelope` in ADSR mode, with a bent
/// curve.
#[test]
fn envelope() {
    Harness::new(&env::ENVELOPE)
        .seconds(0.2)
        .input("gate", Signal::gate(0.01, 0.12))
        .param("attack", 0.02)
        .param("decay", 0.03)
        .param("sustain", 0.5)
        .param("release", 0.05)
        .param("curve", 0.5)
        .check(reference!("envelope"));
}

/// Reference render for `loom.mod.envelope` in AD mode: three triggers, the
/// second in the middle of the attack and the third in the middle of the
/// decay (envelope.md, Retrigger).
#[test]
fn envelope_ad() {
    // Attack 20 ms, decay 40 ms, at 48 kHz. Triggers at 10 ms, at 20 ms (in
    // the attack, which then runs to 40 ms), and at 60 ms (in the decay from
    // 40 to 80 ms).
    let triggers = [480, 960, 2_880];
    Harness::new(&env::ENVELOPE)
        .seconds(0.15)
        .input(
            "gate",
            Signal::from_fn(move |frame| if triggers.contains(&frame) { 1.0 } else { 0.0 }),
        )
        .param("mode", 1.0)
        .param("attack", 0.02)
        .param("decay", 0.04)
        .param("curve", -0.3)
        .check(reference!("envelope_ad"));
}

/// Reference render for `loom.mod.envelope` with all six stages: a delay of
/// 10 ms, a hold of 15 ms, and a bent curve, with a second note that rises
/// during the first note's release, so the release goes on falling through
/// the delay (envelope.md, Delay).
#[test]
fn envelope_dahdsr() {
    Harness::new(&env::ENVELOPE)
        .seconds(0.25)
        .input(
            "gate",
            Signal::from_fn(|frame| {
                let high = (480..5_280).contains(&frame) || (6_240..9_600).contains(&frame);
                if high { 1.0 } else { 0.0 }
            }),
        )
        .param("delay", 0.01)
        .param("attack", 0.02)
        .param("hold", 0.015)
        .param("decay", 0.03)
        .param("sustain", 0.5)
        .param("release", 0.05)
        .param("curve", 0.4)
        .check(reference!("envelope_dahdsr"));
}

/// Reference render for `loom.mod.envelope` in AR mode: a rise, a held 1,
/// a release, and a retrigger in the middle of the release.
#[test]
fn envelope_ar() {
    Harness::new(&env::ENVELOPE)
        .seconds(0.2)
        .input(
            "gate",
            Signal::from_fn(|frame| {
                let high = (480..3_360).contains(&frame) || (4_320..7_200).contains(&frame);
                if high { 1.0 } else { 0.0 }
            }),
        )
        .param("mode", 2.0)
        .param("attack", 0.02)
        .param("release", 0.04)
        .param("curve", -0.3)
        .check(reference!("envelope_ar"));
}

/// Reference render for `loom.mod.envelope-follower`: a 220 Hz tone that
/// swells and falls, followed in RMS with the band-pass on, and its gate, which opens
/// on the swell and closes on the quiet tail.
#[test]
fn envelope_follower() {
    let tone = || {
        Signal::from_fn(|frame| {
            let t = frame as f32 / 48_000.0;
            let swell = (t * 10.0).min(1.0) * if t < 0.12 { 1.0 } else { 0.1 };
            swell * (std::f32::consts::TAU * 220.0 * t).sin()
        })
    };
    Harness::new(&env::ENVELOPE_FOLLOWER)
        .seconds(0.3)
        .stereo_input("in", [tone(), tone()])
        .param("detect", 1.0)
        .param("attack", 0.005)
        .param("release", 0.04)
        .param("filter", 2.0)
        .param("cutoff", 220.0)
        .param("threshold", -12.0)
        .check(reference!("envelope_follower"));
}

/// Reference render for `loom.mod.envelope-follower` in Peak with the
/// high-pass at 1 kHz: a loud 80 Hz tone all through, and a quiet 4 kHz
/// burst in the middle, which is all the follower reads.
#[test]
fn envelope_follower_peak_high_pass() {
    let mix = || {
        Signal::from_fn(|frame| {
            let t = frame as f32 / 48_000.0;
            let burst = if (0.08..0.16).contains(&t) { 0.3 } else { 0.0 };
            0.8 * (std::f32::consts::TAU * 80.0 * t).sin() + burst * (std::f32::consts::TAU * 4_000.0 * t).sin()
        })
    };
    Harness::new(&env::ENVELOPE_FOLLOWER)
        .seconds(0.25)
        .stereo_input("in", [mix(), mix()])
        .param("attack", 0.001)
        .param("release", 0.03)
        .param("filter", 3.0)
        .param("cutoff", 1_000.0)
        .param("threshold", -20.0)
        .check(reference!("envelope_follower_peak_high_pass"));
}

/// Reference render for `loom.mod.function-generator` in Notes with Hold:
/// a 1/16 rise at 300 BPM, the tempo halved part way up, so the rest of the
/// rise takes twice as long, then the top held, and a second trigger at the
/// top that starts nothing new.
#[test]
fn function_generator_notes_hold() {
    Harness::new(&env::FUNCTION_GENERATOR)
        .seconds(0.25)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .transport_at(
            0.035,
            TransportSettings {
                tempo: 150.0,
                ..TransportSettings::default()
            },
        )
        .input(
            "trigger",
            Signal::from_fn(|frame| {
                if (480..960).contains(&frame) || (7_200..7_680).contains(&frame) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .param("time_mode", 1.0)
        .param("after", 1.0)
        .param("curve", -0.3)
        .check(reference!("function_generator_notes_hold"));
}

/// Reference render for `loom.mod.function-generator`: a trigger, a
/// retrigger in the middle of the fall, then Loop with `in` at 0.2, with a
/// bent curve.
#[test]
fn function_generator() {
    Harness::new(&env::FUNCTION_GENERATOR)
        .seconds(0.25)
        .input(
            "trigger",
            Signal::from_fn(|frame| {
                if (480..960).contains(&frame) || (2_400..2_880).contains(&frame) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .input("in", Signal::constant(0.2))
        .param("rise", 0.01)
        .param("fall", 0.03)
        .param("curve", 0.4)
        .param("loop", 1.0)
        .check(reference!("function_generator"));
}

/// Reference render for `loom.mod.note-values`: one voice climbing a
/// semitone every 10 ms with its gate pulsing, so each name's gate lights
/// in turn and the count follows the gate.
#[test]
fn note_values() {
    Harness::new(&note::NOTE_VALUES)
        .seconds(0.13)
        .input("pitch", Signal::from_fn(|frame| (frame / 480) as f32 / 120.0))
        .input(
            "gate",
            Signal::from_fn(|frame| if frame % 480 < 360 { 1.0 } else { 0.0 }),
        )
        .check(reference!("note_values"));
}

/// Reference render for `loom.mod.envelope` in AD mode with loop: cycles
/// while the gate is high, a retrigger during the delay, one during the
/// hold, and one in the middle of a looped cycle; the cycle running when the
/// gate falls finishes.
#[test]
fn envelope_loop() {
    // At 48 kHz: delay 5 ms (240 frames), attack 10 ms (480), hold 5 ms
    // (240), decay 15 ms (720). The gate rises at 480, falls at 560 and
    // rises again at 600, during the delay, which starts again: the attack
    // runs from 840 to 1_319 and the hold from 1_320 to 1_559. The gate
    // falls at 1_380 and rises at 1_420, during the hold, which waits a
    // delay at 1 before a new attack. It falls at 4_000 and rises at 4_100,
    // in a looped cycle, and falls for good at 7_200.
    let edges = [(480, 560), (600, 1_380), (1_420, 4_000), (4_100, 7_200)];
    Harness::new(&env::ENVELOPE)
        .seconds(0.25)
        .input(
            "gate",
            Signal::from_fn(move |frame| {
                let high = edges.iter().any(|&(on, off)| (on..off).contains(&frame));
                if high { 1.0 } else { 0.0 }
            }),
        )
        .param("mode", 1.0)
        .param("loop", 1.0)
        .param("delay", 0.005)
        .param("attack", 0.01)
        .param("hold", 0.005)
        .param("decay", 0.015)
        .check(reference!("envelope_loop"));
}

/// Reference render for `loom.math.add`: a phase ramp plus a constant.
#[test]
fn add() {
    Harness::new(&math::ADD)
        .seconds(0.02)
        .input("a", Signal::phase(100.0))
        .input("b", Signal::constant(0.25))
        .check(reference!("add"));
}

/// Reference render for `loom.math.multiply`: a phase ramp times a constant.
#[test]
fn mul() {
    Harness::new(&math::MUL)
        .seconds(0.02)
        .input("a", Signal::phase(100.0))
        .input("b", Signal::constant(0.5))
        .check(reference!("mul"));
}

/// Reference render for `loom.math.subtract`: a phase ramp minus a constant.
#[test]
fn sub() {
    Harness::new(&math::SUB)
        .seconds(0.02)
        .input("a", Signal::phase(100.0))
        .input("b", Signal::constant(0.25))
        .check(reference!("sub"));
}

/// Reference render for `loom.math.divide`: B is 0 for the first 100 frames
/// (output 0), then 2 (halves A).
#[test]
fn div() {
    Harness::new(&math::DIV)
        .seconds(0.02)
        .input("a", Signal::phase(100.0))
        .input("b", Signal::from_fn(|frame| if frame < 100 { 0.0 } else { 2.0 }))
        .check(reference!("div"));
}

/// Reference render for `loom.level.amplifier`: exponential response, a falling level.
#[test]
fn amp() {
    Harness::new(&level::AMP)
        .seconds(0.02)
        .input("in", Signal::phase(100.0))
        .input("level", Signal::from_fn(|frame| 1.0 - frame as f32 / 960.0))
        .param("gain", 1.5)
        .param("response", 1.0)
        .check(reference!("amp"));
}

#[test]
fn constant() {
    Harness::new(&math::CONSTANT)
        .seconds(0.01)
        .param("value", 3.0)
        .check(reference!("constant"));
}

/// Reference render for `loom.math.convert`: pitch to Hz on a rising ramp.
#[test]
fn convert() {
    Harness::new(&math::CONVERT)
        .seconds(0.01)
        .input("in", Signal::from_fn(|frame| frame as f32 / 480.0 * 0.2 - 0.1))
        .param("mode", 2.0)
        // Hz values reach hundreds, so one float step differs between maths libraries.
        .tolerance(1e-3)
        .check(reference!("convert"));
}

#[test]
fn note_in() {
    Harness::new(&midi::NOTE_IN)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .midi([
            MidiEvent::note_on(100, 0, 60, 100),
            MidiEvent::note_on(1_000, 0, 67, 64),
            // Pitch bend halfway up.
            MidiEvent::from_bytes(2_000, &[0xE0, 0x00, 0x60]),
            MidiEvent::note_off(3_000, 0, 67),
            MidiEvent::note_off(4_000, 0, 60),
        ])
        .check(reference!("note_in"));
}

/// Voice merge's five modes retain a deterministic reference across gate edges.
#[test]
fn voice_merge() {
    Harness::new(&loom_modules::voice::MERGE)
        .reference_outputs(&["out", "gate"])
        .seconds(0.1)
        .bundle_input(
            "in",
            (0..8)
                .map(|voice| {
                    Signal::from_fn(move |frame| (voice as f32 + 1.0) * 0.05 + (frame as f32 * 0.001).sin() * 0.01)
                })
                .collect(),
        )
        .bundle_input(
            "gate",
            (0..8)
                .map(|voice| Signal::from_fn(move |frame| if (frame / 120 + voice) % 3 == 0 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .param_at(0.02, "mode", 1.0)
        .param_at(0.04, "mode", 2.0)
        .param_at(0.06, "mode", 3.0)
        .param_at(0.08, "mode", 4.0)
        .check(reference!("voice_merge"));
}

/// Voice merge with Hand-off set to Retrigger, on the same voices and
/// mode steps as `voice_merge`: each hand-off between held voices drops
/// `gate` for one sample (#804).
#[test]
fn voice_merge_retrigger() {
    Harness::new(&loom_modules::voice::MERGE)
        .reference_outputs(&["out", "gate"])
        .seconds(0.1)
        .param("hand_off", 1.0)
        .bundle_input(
            "in",
            (0..8)
                .map(|voice| {
                    Signal::from_fn(move |frame| (voice as f32 + 1.0) * 0.05 + (frame as f32 * 0.001).sin() * 0.01)
                })
                .collect(),
        )
        .bundle_input(
            "gate",
            (0..8)
                .map(|voice| Signal::from_fn(move |frame| if (frame / 120 + voice) % 3 == 0 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .param_at(0.02, "mode", 1.0)
        .param_at(0.04, "mode", 2.0)
        .param_at(0.06, "mode", 3.0)
        .param_at(0.08, "mode", 4.0)
        .check(reference!("voice_merge_retrigger"));
}

/// Voice assigner: a mono pitch and gate step through 6 notes into 8 voices,
/// so each note's release overlaps the next on another voice.
#[test]
fn voice_assign() {
    Harness::new(&loom_modules::voice::ASSIGN)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .param("voices", 8.0)
        .param("mode", 0.0)
        .input("pitch", Signal::from_fn(|frame| (frame / 800) as f32 * 0.02))
        .input(
            "gate",
            Signal::from_fn(|frame| if frame % 800 < 500 && frame < 4800 { 1.0 } else { 0.0 }),
        )
        .input("velocity", Signal::from_fn(|frame| 0.5 + (frame / 800) as f32 * 0.05))
        .check(reference!("voice_assign"));
}

/// Reference render for `loom.note.chord`: four chords in Clock mode, one
/// every 1,200 frames, the library item's progression, on 8 voices in
/// Oldest. The gate falls and rises again in the third chord, and the
/// velocity rises at each step.
#[test]
fn note_chord() {
    use loom_core::{Chord, ChordEntry, ChordRoot, ChordShape, Lane, NoteName, Pattern, SlotData};
    let chord = |root: &str, shape: &str, inversion: Option<u8>| {
        Some(ChordEntry::Chord(Chord {
            root: ChordRoot::Name(NoteName::parse(root).unwrap()),
            shape: ChordShape::parse(shape).unwrap(),
            inversion,
            octave_spread: None,
        }))
    };
    let steps = vec![
        chord("C", "major", Some(2)),
        chord("A", "minor", None),
        chord("F", "major", Some(1)),
        chord("G", "7", None),
    ];
    let lane = SlotData::Pattern(std::sync::Arc::new(
        Pattern::new(vec![Lane::Chords(steps)], Vec::new()).0,
    ));
    Harness::new(&loom_modules::note::CHORD)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .data("chords", lane)
        .param("read", 1.0)
        .input("clock", Signal::from_fn(|frame| trigger(frame % 1_200 == 0)))
        .input(
            "gate",
            Signal::from_fn(|frame| if (3_000..3_300).contains(&frame) { 0.0 } else { 1.0 }),
        )
        .input("velocity", Signal::from_fn(|frame| 0.5 + (frame / 1_200) as f32 * 0.1))
        .check(reference!("note_chord"));
}

/// Voice split on an 8-voice bundle of tones, one pitch per voice. `first`
/// steps from 1 to 3 to 8, so the outputs move to later voices, and the ones
/// past voice 8 hold the default.
#[test]
fn voice_split() {
    Harness::new(&loom_modules::voice::SPLIT)
        .seconds(0.06)
        .bundle_input(
            "in",
            (0..8)
                .map(|voice| Signal::from_fn(move |frame| (frame as f32 * 0.01 * (voice as f32 + 1.0)).sin() * 0.25))
                .collect(),
        )
        .param_at(0.02, "first", 3.0)
        .param_at(0.04, "first", 8.0)
        .check(reference!("voice_split"));
}

/// Voice spread as voice 3 of 8, so every mode has an offset that is not 0:
/// Even, then Series, then Random with seed 7, on a slow sine. The amount
/// glides from 0.05 to 0.1 in Series, and the mode switches on the sample.
#[test]
fn voice_spread() {
    Harness::new(&loom_modules::voice::SPREAD)
        .seconds(0.06)
        .voice(3, 8)
        .input("in", Signal::from_fn(|frame| (frame as f32 * 0.002).sin() * 0.2))
        .param("amount", 0.05)
        .param("seed", 7.0)
        .param_at(0.02, "mode", 1.0)
        .param_at(0.03, "amount", 0.1)
        .param_at(0.04, "mode", 2.0)
        .check(reference!("voice_spread"));
}

/// Reference render for `loom.io.midi-controller`: controller 1 moves and
/// is smoothed, and a message for another controller changes nothing.
#[test]
fn controller_in() {
    Harness::new(&midi::CONTROLLER_IN)
        .seconds(0.1)
        .midi([
            MidiEvent::control_change(100, 0, 1, 127),
            MidiEvent::control_change(1_000, 0, 2, 10),
            MidiEvent::control_change(2_000, 0, 1, 40),
            MidiEvent::control_change(3_500, 0, 1, 90),
        ])
        .param("smoothing", 0.01)
        .check(reference!("controller_in"));
}

/// Reference render for `loom.io.midi-controller` following the pitch bend,
/// with no smoothing.
#[test]
fn controller_in_bend() {
    Harness::new(&midi::CONTROLLER_IN)
        .seconds(0.05)
        .midi([
            MidiEvent::pitch_bend(500, 0, 8191),
            MidiEvent::pitch_bend(1_200, 0, -2048),
            MidiEvent::pitch_bend(2_000, 0, 0),
        ])
        .param("source", 1.0)
        .param("smoothing", 0.0)
        .check(reference!("controller_in_bend"));
}

#[test]
fn meter() {
    // A pass-through: the reference is its input, a 220 Hz sine at half level.
    let render = Harness::new(&display::METER)
        .seconds(0.02)
        .input(
            "in",
            Signal::from_fn(|frame| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .check(reference!("meter"));
    let expected: Vec<f32> = (0..render.frames())
        .map(|frame| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin())
        .collect();
    assert_eq!(render.output("out"), expected.as_slice());
}

/// The Number passes its input through, whatever Show as says: the choice
/// only changes the text on its panel. The reference is its input, a 220 Hz
/// sine at half level, shown in dB.
#[test]
fn number() {
    let sine = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let render = Harness::new(&display::NUMBER)
        .seconds(0.02)
        .input("in", Signal::from_fn(sine))
        .param("show", 3.0)
        .check(reference!("number"));
    let expected: Vec<f32> = (0..render.frames()).map(sine).collect();
    assert_eq!(render.output("out"), expected.as_slice());
}

#[test]
fn xy() {
    // Two pass-throughs, whatever the parameters: they only tell the app how
    // to draw. The references are its inputs.
    let x = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let y = |frame: usize| 0.25 * (frame as f32 * 330.0 / 48_000.0 * std::f32::consts::TAU).cos();
    let render = Harness::new(&display::XY)
        .seconds(0.02)
        .param("range", 2.0)
        .param("rotate", 1.0)
        .input("x", Signal::from_fn(x))
        .input("y", Signal::from_fn(y))
        .check(reference!("xy"));
    let expected: Vec<f32> = (0..render.frames()).map(x).collect();
    assert_eq!(render.output("x"), expected.as_slice());
    let expected: Vec<f32> = (0..render.frames()).map(y).collect();
    assert_eq!(render.output("y"), expected.as_slice());
}

#[test]
fn spectrum() {
    // A pass-through, whatever its parameters: they only change the drawing,
    // and the FFT runs in the app. The reference is its input.
    let sine = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let render = Harness::new(&display::SPECTRUM)
        .seconds(0.02)
        .param("tilt", 1.0)
        .param("peak_hold", 1.0)
        .input("in", Signal::from_fn(sine))
        .check(reference!("spectrum"));
    let expected: Vec<f32> = (0..render.frames()).map(sine).collect();
    assert_eq!(render.output("out"), expected.as_slice());
}

#[test]
fn scope() {
    // A pass-through, whatever its parameters: they only tell the app how to
    // draw. The reference is its input, a 220 Hz sine at half level.
    let sine = |frame: usize| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin();
    let render = Harness::new(&display::SCOPE)
        .seconds(0.02)
        .param("window", 0.5)
        .param("auto", 0.0)
        .param("threshold", 0.3)
        .input("in", Signal::from_fn(sine))
        .check(reference!("scope"));
    let expected: Vec<f32> = (0..render.frames()).map(sine).collect();
    assert_eq!(render.output("out"), expected.as_slice());
}

#[test]
fn divide() {
    // A trigger every 10 ms, divided by 3 with offset 0, reset at 55 ms.
    let render = Harness::new(&logic::DIVIDE)
        .seconds(0.1)
        .input(
            "clock",
            Signal::from_fn(|frame| if frame % 480 == 0 { 1.0 } else { 0.0 }),
        )
        .input("reset", Signal::gate(0.055, 0.056))
        .param("division", 3.0)
        .param("offset", 0.0)
        .check(reference!("divide"));
    let fired: Vec<usize> = render
        .output("trigger")
        .iter()
        .enumerate()
        .filter(|&(_, &value)| value == 1.0)
        .map(|(frame, _)| frame / 480 + 1)
        .collect();
    // The first trigger fires, then every third: 1 and 4. The reset falls
    // before trigger 7, which is then the first again, so 7 and 10 fire.
    assert_eq!(fired, [1, 4, 7, 10]);
}

#[test]
fn phase_trigger() {
    // A 40 Hz phase from a bar line, so it fires on frame 0 and then every
    // 1200 frames.
    let render = Harness::new(&phase::PHASE_TRIGGER)
        .seconds(0.1)
        .input("phase", Signal::phase(40.0))
        .check(reference!("phase_trigger"));
    let fired: Vec<usize> = render
        .output("trigger")
        .iter()
        .enumerate()
        .filter(|&(_, &value)| value == 1.0)
        .map(|(frame, _)| frame)
        .collect();
    assert_eq!(fired, [0, 1_200, 2_400, 3_600]);
}

#[test]
fn button() {
    // The gate is the `on` parameter, held for the whole render.
    let render = Harness::new(&ui::BUTTON)
        .seconds(0.02)
        .param("on", 1.0)
        .check(reference!("button"));
    assert!(render.output("gate").iter().all(|&sample| sample == 1.0));
}

/// Reference render for `loom.fx.delay-line`.
#[test]
fn delay() {
    // A 220 Hz sine with a slow ±2 ms modulation around a 15 ms delay.
    Harness::new(&time::DELAY)
        .seconds(0.1)
        .input(
            "in",
            Signal::from_fn(|frame| 0.5 * (frame as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .input(
            "time",
            Signal::from_fn(|frame| 0.002 * (frame as f32 * 5.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .param("time", 0.015)
        .check(reference!("delay"));
}

/// Reference render for `loom.fx.delay-line` at High Quality, to pin the
/// 6-point read across platforms: the same moving time as [`delay`], on a
/// sine with treble, where the two reads differ.
#[test]
fn delay_high() {
    Harness::new(&time::DELAY)
        .seconds(0.1)
        .input(
            "in",
            Signal::from_fn(|frame| {
                let t = frame as f32 / 48_000.0 * std::f32::consts::TAU;
                0.4 * (220.0 * t).sin() + 0.3 * (7_000.0 * t).sin()
            }),
        )
        .input(
            "time",
            Signal::from_fn(|frame| 0.002 * (frame as f32 * 5.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .param("time", 0.015)
        .param("quality", 1.0)
        .check(reference!("delay_high"));
}

/// Reference render for `loom.filter.all-pass`.
#[test]
fn allpass() {
    // A short 330 Hz tone burst diffused through a 7 ms Schroeder all-pass
    // with ±1 ms modulation.
    Harness::new(&time::ALLPASS)
        .seconds(0.1)
        .input(
            "in",
            Signal::from_fn(|frame| {
                if frame < 480 {
                    0.5 * (frame as f32 * 330.0 / 48_000.0 * std::f32::consts::TAU).sin()
                } else {
                    0.0
                }
            }),
        )
        .input(
            "time",
            Signal::from_fn(|frame| 0.001 * (frame as f32 * 7.0 / 48_000.0 * std::f32::consts::TAU).sin()),
        )
        .param("time", 0.007)
        .param("feedback", 0.6)
        .check(reference!("allpass"));
}

/// Reference render for `loom.phase.reset`: a 40 Hz phase restarted twice.
/// The reset lands on the same sample at every block size (the harness
/// compares them), and the output is 0 there.
#[test]
fn phase_reset() {
    const RESETS: [usize; 2] = [500, 1700];
    let render = Harness::new(&phase::RESET)
        .seconds(0.1)
        .input("phase", Signal::phase(40.0))
        .input(
            "reset",
            Signal::from_fn(|frame| if RESETS.contains(&frame) { 1.0 } else { 0.0 }),
        )
        .check(reference!("phase_reset"));
    for frame in RESETS {
        assert_eq!(render.output("phase")[frame], 0.0, "frame {frame}");
    }
}

/// Reference render for `loom.phase.shift`: a phase moved by the knob and by a
/// slow wave on the offset input.
#[test]
fn phase_shift() {
    Harness::new(&phase::SHIFT)
        .seconds(0.1)
        .param("offset", 0.25)
        .input("phase", Signal::phase(40.0))
        .input(
            "offset",
            Signal::from_fn(|frame| 0.1 * (frame as f32 * std::f32::consts::TAU * 15.0 / 48_000.0).sin()),
        )
        .check(reference!("phase_shift"));
}

/// Reference render for `loom.phase.reverse`: a phase run backward.
#[test]
fn phase_reverse() {
    Harness::new(&phase::REVERSE)
        .seconds(0.1)
        .input("phase", Signal::phase(40.0))
        .check(reference!("phase_reverse"));
}

/// Reference render for `loom.phase.warp` with a bend.
#[test]
fn phase_warp() {
    Harness::new(&phase::WARP)
        .seconds(0.1)
        .param("amount", 0.6)
        .input("phase", Signal::phase(40.0))
        .check(reference!("phase_warp"));
}

/// Reference render for `loom.phase.warp` with the S-curve.
#[test]
fn phase_warp_s_curve() {
    Harness::new(&phase::WARP)
        .seconds(0.1)
        .param("shape", 1.0)
        .param("amount", -0.8)
        .input("phase", Signal::phase(40.0))
        .check(reference!("phase_warp_s_curve"));
}

/// Reference render for `loom.phase.warp` with the skew.
#[test]
fn phase_warp_skew() {
    Harness::new(&phase::WARP)
        .seconds(0.1)
        .param("shape", 2.0)
        .param("amount", 0.3)
        .input("phase", Signal::phase(40.0))
        .check(reference!("phase_warp_skew"));
}

/// Reference render for `loom.phase.mirror`: a phase run up and back.
#[test]
fn phase_mirror() {
    Harness::new(&phase::MIRROR)
        .seconds(0.1)
        .input("phase", Signal::phase(40.0))
        .check(reference!("phase_mirror"));
}

/// Reference render for `loom.phase.from-clock`: a clock that starts, slows
/// down, stops, and starts again.
#[test]
fn from_clock() {
    const TICKS: [usize; 9] = [100, 1_100, 2_100, 3_100, 4_600, 6_100, 12_000, 12_700, 13_400];
    Harness::new(&phase::FROM_CLOCK)
        .frames(14_400)
        .input(
            "clock",
            Signal::from_fn(|frame| trigger(TICKS.iter().any(|&t| (t..t + 50).contains(&frame)))),
        )
        .check(reference!("from_clock"));
}

/// Reference render for `loom.clock.counter`: three steps, with a reset on a
/// trigger's frame and one between triggers.
#[test]
fn counter() {
    Harness::new(&logic::COUNTER)
        .frames(2_400)
        .param("steps", 3.0)
        .input(
            "clock",
            Signal::from_fn(|frame| trigger(frame >= 100 && frame % 100 < 10)),
        )
        .input(
            "reset",
            Signal::from_fn(|frame| trigger([1_100, 1_650].contains(&frame))),
        )
        .check(reference!("counter"));
}

/// Reference render for `loom.gate.step-select`: five steps on a phase, with
/// enable low for a while.
#[test]
fn step_select() {
    Harness::new(&logic::STEP_SELECT)
        .seconds(0.05)
        .param("steps", 5.0)
        .input("phase", Signal::phase(60.0))
        .input(
            "enable",
            Signal::from_fn(|frame| trigger(!(900..1_300).contains(&frame))),
        )
        .check(reference!("step_select"));
}

/// Reference render for `loom.gate.shaper`: a gate of 5 ms, 3 ms after each
/// rising edge of a square wave, with a reset part way.
#[test]
fn gate_shaper() {
    Harness::new(&gate::SHAPER)
        .seconds(0.1)
        .param("length", 0.005)
        .param("delay", 0.003)
        .input("gate", Signal::from_fn(|frame| trigger(frame % 600 < 300)))
        .input("reset", Signal::from_fn(|frame| trigger(frame == 2_700)))
        .check(reference!("gate_shaper"));
}

/// Reference render for `loom.control.macro`: the knob's value on the output, with
/// no glide from its first frame.
#[test]
fn macro_value() {
    let render = Harness::new(&ui::MACRO)
        .seconds(0.02)
        .param("value", 0.6)
        .check(reference!("macro"));
    assert!(render.output("out").iter().all(|&value| value == 0.6));
}

/// Reference render for `loom.gate.euclidean`, driven by a phase: each hit lands on
/// the same sample at every block size (the harness compares them).
#[test]
fn euclid_phase() {
    Harness::new(&gate::EUCLID)
        .seconds(0.1)
        .param("steps", 8.0)
        .param("hits", 3.0)
        .input("phase", Signal::phase(20.0))
        .check(reference!("euclid_phase"));
}

/// Reference render for `loom.phase.split`: a 20 Hz phase in 5 parts. Each
/// part's phase lands on the same samples at every block size.
#[test]
fn phase_split() {
    let harness = Harness::new(&phase::SPLIT)
        .seconds(0.1)
        .param("parts", 5.0)
        .input("phase", Signal::phase(20.0));
    harness.check_reset();
    assert!(harness.check_copy_state(1_000));
    harness.check(reference!("phase_split"));
}

/// Reference render for `loom.phase.span`: spans of 1 bar at 300 BPM, a
/// tempo change to 240, a stop and a start, and a change to 3/4, which is a
/// jump. At 16 kHz, so the file stays small.
#[test]
fn span_phase() {
    let running = TransportSettings {
        tempo: 300.0,
        ..TransportSettings::default()
    };
    let steady = Harness::new(&phase::SPAN)
        .sample_rate(16_000.0)
        .seconds(3.0)
        .transport(running)
        .param("bars", 1.0);
    // A reset or a copy cannot replay a schedule of changes, so they are
    // checked on the steady transport.
    steady.check_reset();
    assert!(steady.check_copy_state(5_000));
    steady
        .transport_at(
            0.9,
            TransportSettings {
                tempo: 240.0,
                ..running
            },
        )
        .transport_at(
            1.6,
            TransportSettings {
                running: false,
                tempo: 240.0,
                ..running
            },
        )
        .transport_at(
            1.8,
            TransportSettings {
                tempo: 240.0,
                ..running
            },
        )
        .transport_at(
            2.3,
            TransportSettings {
                tempo: 240.0,
                time_signature: loom_core::TimeSignature::new(3, 4),
                ..running
            },
        )
        .check(reference!("span_phase"));
}

/// Reference render for `loom.clock.quantise`: triggers at odd times held
/// to the beat of the bar phase (4 steps), across a tempo change from 300 to
/// 200 BPM, a stop and a start, and a change to 3/4. At 16 kHz, so the file
/// stays small.
#[test]
fn quantise() {
    let running = TransportSettings {
        tempo: 300.0,
        ..TransportSettings::default()
    };
    let steady = Harness::new(&clock::QUANTISE)
        .sample_rate(16_000.0)
        .seconds(2.0)
        .transport(running)
        .param("steps", 4.0)
        .input(
            "trigger",
            // No pulses from 0.3 to 0.6 s, so the gate falls on the grid.
            Signal::from_fn(|frame| {
                let gap = (4_800..9_600).contains(&frame);
                if !gap && frame % 2_777 < 400 { 1.0 } else { 0.0 }
            }),
        );
    // A reset or a copy cannot replay a schedule of changes, so they are
    // checked on the steady tempo.
    steady.check_reset();
    assert!(steady.check_copy_state(5_000));
    let slower = TransportSettings {
        tempo: 200.0,
        ..running
    };
    steady
        .transport_at(0.6, slower)
        .transport_at(
            0.9,
            TransportSettings {
                running: false,
                ..slower
            },
        )
        .transport_at(1.2, slower)
        .transport_at(
            1.5,
            TransportSettings {
                time_signature: loom_core::TimeSignature::new(3, 4),
                ..slower
            },
        )
        .check(reference!("quantise"));
}

/// Reference render for `loom.clock.start-reset` with no cables: a wait of
/// 0.1 s, then the transport's play gate and reset through its normals, a
/// stop, a start, a reset, and a tempo change. At 16 kHz, so the file stays
/// small.
#[test]
fn start_reset() {
    let running = TransportSettings {
        tempo: 300.0,
        ..TransportSettings::default()
    };
    let cabled = Harness::new(&clock::START_RESET)
        .sample_rate(16_000.0)
        .seconds(1.0)
        .transport(running)
        .param("delay", 0.1)
        .input(
            "run",
            Signal::from_fn(|frame| if (4_000..6_000).contains(&frame) { 0.0 } else { 1.0 }),
        )
        .input(
            "reset",
            Signal::from_fn(|frame| if (9_000..9_100).contains(&frame) { 1.0 } else { 0.0 }),
        );
    // A reset or a copy cannot replay a schedule of changes, so they are
    // checked on cables and a steady tempo.
    cabled.check_reset();
    assert!(cabled.check_copy_state(5_000));
    cabled.check_block_sizes();
    // With no cables, `run` follows the play gate and `reset` the transport
    // reset (ADR-0043): a stop, a start, a reset, and a tempo change.
    let stopped = TransportSettings {
        running: false,
        ..running
    };
    Harness::new(&clock::START_RESET)
        .sample_rate(16_000.0)
        .seconds(1.0)
        .transport(running)
        .param("delay", 0.1)
        .transport_at(0.25, stopped)
        .transport_at(0.375, running)
        .transport_reset_at(0.5)
        .transport_at(
            0.625,
            TransportSettings {
                tempo: 200.0,
                ..running
            },
        )
        .check(reference!("start_reset"));
}

/// A harness for `loom.route.selector`: eight tones, one per input, and a step
/// every 100 frames.
fn selector_harness() -> Harness {
    let harness = Harness::new(&route::SELECTOR).seconds(0.1).param("count", 8.0).input(
        "clock",
        Signal::from_fn(|frame| if frame % 100 == 50 { 1.0 } else { 0.0 }),
    );
    (1..=8).fold(harness, |harness, n| {
        harness.input(
            &format!("in{n}"),
            Signal::from_fn(move |frame| (frame as f32 * n as f32 * 0.03).sin() * 0.5),
        )
    })
}

/// Reference render for `loom.route.selector` in Step mode: each step lands on
/// the same sample at every block size (the harness compares them).
#[test]
fn selector_step() {
    selector_harness().check(reference!("selector_step"));
}

/// Reference render for `loom.route.selector` in Random mode: the picks are the
/// same at every block size.
#[test]
fn selector_random() {
    selector_harness()
        .param("mode", 2.0)
        .check(reference!("selector_random"));
}

/// Reference render for `loom.gate.chance`: one clock into lane 1 drives all
/// four lanes, each with its own chance. Every lane fires on the same frames
/// at every block size, and the same seed gives the same choices.
#[test]
fn chance() {
    Harness::new(&rand::CHANCE)
        .seconds(0.1)
        .input(
            "trigger1",
            Signal::from_fn(|frame| if frame % 120 < 40 { 1.0 } else { 0.0 }),
        )
        .param("chance2", 0.25)
        .param("chance3", 0.75)
        .param("chance4", 1.0)
        .check(reference!("chance"));
}

/// Reference render for `loom.mod.random`: both outputs step on a clock.
#[test]
fn random_step() {
    Harness::new(&rand::RANDOM)
        .seconds(0.1)
        .input(
            "trigger",
            Signal::from_fn(|frame| if frame % 200 == 0 { 1.0 } else { 0.0 }),
        )
        .param("low", -0.5)
        .param("high", 0.5)
        .check(reference!("random_step"));
}

/// Reference render for `loom.mod.random`: a centred walk that glides, and
/// restarts on a reset.
#[test]
fn random_walk() {
    Harness::new(&rand::RANDOM)
        .seconds(0.1)
        .input(
            "trigger",
            Signal::from_fn(|frame| if frame % 100 == 0 { 1.0 } else { 0.0 }),
        )
        .input("reset", Signal::from_fn(|frame| if frame == 2400 { 1.0 } else { 0.0 }))
        .param("mode", 1.0)
        .param("distribution", 1.0)
        .param("walk_size", 0.3)
        .param("glide", 0.001)
        .check(reference!("random_walk"));
}

/// Reference render for `loom.struct.input`: silence at the top level.
#[test]
fn struct_input() {
    Harness::new(&structure::INPUT)
        .seconds(0.01)
        .check(reference!("struct_input"));
}

/// `loom.struct.output` has no outputs, so there is nothing to render;
/// the harness still runs it at every block size.
#[test]
fn struct_output() {
    Harness::new(&structure::OUTPUT).seconds(0.01).check_block_sizes();
}

/// The swap fade: its law is checked in `structure/tests.rs`; here it
/// renders the same at every block size.
#[test]
fn struct_fade() {
    Harness::new(&structure::FADE).seconds(0.02).check_block_sizes();
}

/// Reference render for `loom.struct.sum`: three members at gain 0.5.
#[test]
fn struct_sum() {
    Harness::new(&structure::modes::SUM)
        .seconds(0.02)
        .input("in1", Signal::phase(100.0))
        .input("in2", Signal::constant(0.5))
        .input("in3", Signal::phase(130.0))
        .param("factor", 0.5)
        .param_at(0.01, "factor", 0.25)
        .check(reference!("struct_sum"));
}

/// Reference render for `loom.struct.spread-sum`: three copies spread from
/// left to right, then four.
#[test]
fn struct_spread_sum() {
    Harness::new(&structure::modes::SPREAD_SUM)
        .seconds(0.02)
        .input("in1", Signal::phase(100.0))
        .input("in2", Signal::constant(0.5))
        .input("in3", Signal::phase(130.0))
        .input("in4", Signal::constant(-0.25))
        .param("copies", 3.0)
        .param_at(0.01, "copies", 4.0)
        .check(reference!("struct_spread_sum"));
}

/// Reference render for `loom.struct.member`: member 3, then 1.
#[test]
fn struct_member() {
    Harness::new(&structure::modes::MEMBER)
        .seconds(0.02)
        .param("member", 3.0)
        .param_at(0.01, "member", 1.0)
        .check(reference!("struct_member"));
}

/// Reference render for `loom.struct.select`: member 1, a fade to 2 that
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
        .input("in1", Signal::phase(100.0))
        .input("in2", Signal::constant(0.5))
        .input("in3", Signal::constant(-0.75))
        .input("member", member)
        .param("members", 3.0)
        .check(reference!("struct_select"));
}

/// Note Variation: twelve notes over a slow pitch wave in C major, each
/// with a chance to drop, up to 4 ms late, up to half as loud, and up to 2
/// scale steps away.
#[test]
fn note_variation() {
    Harness::new(&loom_modules::note::VARIATION)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .scale_tables(c_major_tables())
        .param("chance", 0.8)
        .param("delay", 0.004)
        .param("velocity", 0.5)
        .param("scale_steps", 2.0)
        .param("seed", 11.0)
        .input(
            "pitch",
            Signal::from_fn(|frame| 0.05 * (std::f32::consts::TAU * frame as f32 / 4_800.0).sin()),
        )
        .input(
            "gate",
            Signal::from_fn(|frame| if frame % 400 < 250 { 1.0 } else { 0.0 }),
        )
        .input("velocity", Signal::constant(0.9))
        .check(reference!("note_variation"));
}

/// Note repeat: three keys a fifth apart, Bounce with 5 repeats at a ratio
/// of 0.7 from a 15 ms gap, each copy one scale step up in C major.
#[test]
fn note_repeat() {
    Harness::new(&loom_modules::note::REPEAT)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .scale_tables(c_major_tables())
        .param("pattern", 2.0)
        .param("time", 0.015)
        .param("repeats", 5.0)
        .param("ratio", 0.7)
        .param("scale_steps", 1.0)
        .param("gate_length", 0.6)
        .bundle_input(
            "pitch",
            [0, 7, 14]
                .map(|semitones| Signal::constant(semitones as f32 / 120.0))
                .into(),
        )
        .bundle_input(
            "gate",
            (0..3)
                .map(|v| {
                    Signal::from_fn(move |frame| {
                        if (v * 1_500..v * 1_500 + 300).contains(&frame) {
                            1.0
                        } else {
                            0.0
                        }
                    })
                })
                .collect(),
        )
        .check(reference!("note_repeat"));
}

/// Arpeggiator: C, E, and G held, then A added, Up and down over two
/// octaves, one note per clock every 300 frames, Gate length 60 %.
#[test]
fn arpeggiator() {
    Harness::new(&loom_modules::note::ARPEGGIATOR)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .param("read", 1.0)
        .transport(TransportSettings::default())
        .param("pattern", 2.0)
        .param("octaves", 2.0)
        .param("gate_length", 0.6)
        .bundle_input(
            "pitch",
            [0, 4, 7, 9]
                .map(|semitones| Signal::constant(semitones as f32 / 120.0))
                .into(),
        )
        .bundle_input(
            "gate",
            (0..4)
                .map(|v| Signal::from_fn(move |frame| if v < 3 || frame >= 2_400 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .bundle_input(
            "velocity",
            (0..4).map(|v| Signal::constant(0.4 + v as f32 * 0.15)).collect(),
        )
        .input(
            "clock",
            Signal::from_fn(|frame| if frame % 300 < 20 { 1.0 } else { 0.0 }),
        )
        .check(reference!("arpeggiator"));
}

/// Note hold: a climbing line of short keys on two input voices, Scaled by
/// 1.5, with `hold` high over the middle third, into 8 voices.
#[test]
fn note_hold() {
    Harness::new(&loom_modules::note::HOLD)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .param("length_mode", 3.0)
        .param("factor", 1.5)
        .bundle_input(
            "pitch",
            (0..2)
                .map(|v| Signal::from_fn(move |frame| ((frame / 600) * 2 + v) as f32 / 120.0))
                .collect(),
        )
        .bundle_input(
            "gate",
            (0..2)
                .map(|v| Signal::from_fn(move |frame| if (frame + v * 300) % 600 < 250 { 1.0 } else { 0.0 }))
                .collect(),
        )
        .input(
            "hold",
            Signal::from_fn(|frame| if (1_600..3_200).contains(&frame) { 1.0 } else { 0.0 }),
        )
        .check(reference!("note_hold"));
}

/// Strum: a C major triad struck three times on four input voices (the
/// fourth adds the octave), strummed 4 ms apart, Alternate, into 8 voices.
#[test]
fn strum() {
    let strikes = || Signal::from_fn(|frame| if frame % 1_600 < 1_000 { 1.0 } else { 0.0 });
    Harness::new(&loom_modules::note::STRUM)
        .reference_outputs(&["pitch", "gate", "velocity"])
        .seconds(0.1)
        .param("time", 0.004)
        .param("direction", 2.0)
        .bundle_input(
            "pitch",
            [0, 4, 7, 12]
                .map(|semitones| Signal::constant(semitones as f32 / 120.0))
                .into(),
        )
        .bundle_input("gate", (0..4).map(|_| strikes()).collect())
        .bundle_input(
            "velocity",
            (0..4).map(|v| Signal::constant(0.5 + v as f32 * 0.1)).collect(),
        )
        .check(reference!("strum"));
}

/// Note Filter: six notes climbing an octave each half-step of the range,
/// with soft and loud velocities, split by a range around middle C and a
/// velocity range from 50 %.
#[test]
fn note_filter() {
    Harness::new(&loom_modules::note::FILTER)
        .reference_outputs(&["gate", "rest"])
        .seconds(0.1)
        .param("lowest_note", -7.0)
        .param("highest_note", 7.0)
        .param("lowest_velocity", 0.5)
        .input("pitch", Signal::from_fn(|frame| ((frame / 800) as f32 - 2.5) * 0.04))
        .input(
            "gate",
            Signal::from_fn(|frame| if frame % 800 < 500 && frame < 4800 { 1.0 } else { 0.0 }),
        )
        .input(
            "velocity",
            Signal::from_fn(|frame| if (frame / 800) % 3 == 0 { 0.3 } else { 0.9 }),
        )
        .check(reference!("note_filter"));
}

#[test]
fn every_dsp_module_has_a_reference_test() {
    // Add a test above when you add a module to `ALL`.
    let tested = [
        &phase::PHASE,
        &phase::PHASE_TRIGGER,
        &osc::SINE,
        &osc::SAW,
        &osc::PULSE,
        &osc::TRIANGLE,
        &osc::NOISE,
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
        &fx::delay::DELAY,
        &fx::reverb::REVERB,
        &eq::EQ,
        &filter::CROSSOVER,
        &filter::slope::SLOPE,
        &filter::comb::COMB,
        &filter::low_pass_gate::LOW_PASS_GATE,
        &filter::all_pass_stage::ALL_PASS_STAGE,
        &filter::biquad::BIQUAD,
        &filter::hilbert::HILBERT,
        &filter::bank::BANK,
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
        &phase::RESET,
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
        &loom_modules::voice::MERGE,
        &loom_modules::voice::SPLIT,
        &loom_modules::voice::SPREAD,
        &loom_modules::voice::ASSIGN,
        &loom_modules::note::CHORD,
        &loom_modules::note::FILTER,
        &loom_modules::note::VARIATION,
        &loom_modules::note::STRUM,
        &loom_modules::note::HOLD,
        &loom_modules::note::ARPEGGIATOR,
        &loom_modules::note::REPEAT,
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
        &gate::SHAPER,
        &clock::QUANTISE,
        &clock::START_RESET,
        &phase::SPLIT,
        &phase::SPAN,
        &route::SELECTOR,
        &phase::SHIFT,
        &phase::REVERSE,
        &phase::WARP,
        &phase::MIRROR,
        &phase::FROM_CLOCK,
        &phase::COUPLED,
        &rand::FRACTAL_NOISE,
        &phys::BOUNCE,
        &phys::BROWNIAN,
        &time::DELAY,
        &time::ALLPASS,
        &clock::CLOCK,
        &transport::TRANSPORT,
        &pitch::SCALE,
        &pitch::QUANTISE,
        &pitch::MATH,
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
        &note::NOTE_VALUES,
    ]
    .map(|descriptor| descriptor.id);
    for descriptor in ALL {
        if descriptor.role.factory().is_some() {
            assert!(
                tested.contains(&descriptor.id),
                "{} has no reference test",
                descriptor.id
            );
        }
    }
}

/// Reference render for `loom.phase.wrap`: a ramp from -1 to 3 wrapped.
#[test]
fn phase_wrap() {
    Harness::new(&phase::WRAP)
        .seconds(0.02)
        .input("in", Signal::from_fn(|frame| frame as f32 / 240.0 - 1.0))
        .check(reference!("phase_wrap"));
}

/// Reference render for `loom.phase.wrap` in fold mode.
#[test]
fn phase_fold() {
    Harness::new(&phase::WRAP)
        .seconds(0.02)
        .input("in", Signal::from_fn(|frame| frame as f32 / 240.0 - 1.0))
        .param("mode", 1.0)
        .check(reference!("phase_fold"));
}

/// Reference render for `loom.pitch.scale`: four scales on different roots,
/// stepped by `next`, with one reset, and one reset on the same frame as a
/// next, which gives the first scale.
#[test]
fn pitch_scale() {
    Harness::new(&pitch::SCALE)
        .frames(2_400)
        .param("scales", 4.0)
        .param("root2", 7.0)
        .param("root3", 5.0)
        .param("root4", 2.0)
        .input(
            "clock",
            Signal::from_fn(|frame| trigger(frame >= 100 && frame % 200 < 10)),
        )
        .input(
            "reset",
            Signal::from_fn(|frame| trigger([1_050, 2_000].contains(&frame))),
        )
        .check(reference!("pitch_scale"));
}

/// Reference render for `loom.pitch.constant`.
#[test]
fn pitch_constant() {
    Harness::new(&math::PITCH_CONSTANT)
        .seconds(0.01)
        .param("semitones", 7.0)
        .check(reference!("pitch_constant"));
}

/// Reference render for `loom.level.clamp`: a sine limited to +-0.5.
#[test]
fn clamp() {
    Harness::new(&level::CLAMP)
        .seconds(0.02)
        .input(
            "in",
            Signal::from_fn(|frame| (frame as f32 / 480.0 * std::f32::consts::TAU).sin()),
        )
        .param("low", -0.5)
        .param("high", 0.5)
        .check(reference!("clamp"));
}

/// Reference render for `loom.level.factor-offset`: bipolar to unipolar.
#[test]
fn scale() {
    Harness::new(&level::SCALE)
        .seconds(0.02)
        .input(
            "in",
            Signal::from_fn(|frame| (frame as f32 / 480.0 * std::f32::consts::TAU).sin()),
        )
        .param("factor", 0.5)
        .param("offset", 0.5)
        .check(reference!("scale"));
}

/// Reference render for `loom.level.remap`: a sine from minus 1 to 1 onto 2
/// down to minus 2, a crossed output range that inverts it. In high starts
/// at 0.5 and moves to 1 halfway through, so the render also checks its
/// smoothing at every block size.
#[test]
fn remap() {
    Harness::new(&level::REMAP)
        .seconds(0.02)
        .input(
            "in",
            Signal::from_fn(|frame| (frame as f32 / 480.0 * std::f32::consts::TAU).sin()),
        )
        .param("out_low", 2.0)
        .param("out_high", -2.0)
        .param("in_high", 0.5)
        .param_at(0.01, "in_high", 1.0)
        .check(reference!("remap"));
}

/// Reference render for `loom.mix.mixer`: three inputs, one muted.
#[test]
fn mixer() {
    Harness::new(&mix::MIXER)
        .seconds(0.02)
        .input("in1", Signal::phase(100.0))
        .input("in2", Signal::constant(0.25))
        .input("in3", Signal::constant(0.5))
        .param("level1", 0.5)
        .param("level2", 2.0)
        .param("mute3", 1.0)
        .check(reference!("mixer"));
}

/// Reference render for `loom.mix.stereo`: a stereo pair balanced to the
/// right, a mono tone panned half left, and a third input muted.
#[test]
fn stereo_mixer() {
    Harness::new(&mix::STEREO_MIXER)
        .seconds(0.02)
        .stereo_input("in1", [Signal::phase(100.0), Signal::phase(150.0)])
        .input("in2", Signal::from_fn(|frame| (frame as f32 * 0.03).sin()))
        .input("in3", Signal::constant(0.5))
        .param("pan1", 0.5)
        .param("pan2", -0.5)
        .param("level2", 0.5)
        .param("mute3", 1.0)
        .check(reference!("stereo_mixer"));
}

/// Reference render for `loom.mix.crossfade`: equal power at mix 0.25.
#[test]
fn crossfade() {
    Harness::new(&mix::CROSSFADE)
        .seconds(0.02)
        .input("a", Signal::phase(100.0))
        .input("b", Signal::constant(0.5))
        .param("mix", 0.25)
        .check(reference!("crossfade"));
}

/// Reference render for `loom.level.constant`: -6 dB.
#[test]
fn level_constant() {
    Harness::new(&level::CONSTANT)
        .seconds(0.01)
        .param("level", -6.0)
        .check(reference!("level_constant"));
}

/// A 100 Hz triangle-ish ramp for the gate modules, 0 to 1.
fn ramp() -> Signal {
    Signal::from_fn(|frame| (frame % 480) as f32 / 480.0)
}

/// Reference render for `loom.logic.compare`: a ramp against 0.5.
#[test]
fn compare() {
    Harness::new(&logic::COMPARE)
        .seconds(0.02)
        .input("a", ramp())
        .input("b", Signal::constant(0.5))
        .param("hysteresis", 0.1)
        .check(reference!("compare"));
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

/// Reference render for `loom.logic.compare` in Window: a ramp against a
/// window of half-width 0.2 around 0.5, with hysteresis.
#[test]
fn compare_window() {
    Harness::new(&logic::COMPARE)
        .seconds(0.02)
        .input("a", ramp())
        .input("b", Signal::constant(0.5))
        .param("mode", 3.0)
        .param("width", 0.2)
        .param("hysteresis", 0.05)
        .check(reference!("compare_window"));
}

/// Reference render for `loom.logic.compare` in Rises and in Falls: a noisy
/// triangle against 0.5 with a hysteresis wider than the noise gives one
/// pulse per crossing, at 0.5.
#[test]
fn compare_edges() {
    for (mode, name) in [(4.0, reference!("compare_rises")), (5.0, reference!("compare_falls"))] {
        Harness::new(&logic::COMPARE)
            .seconds(0.06)
            .input("a", noisy_triangle())
            .input("b", Signal::constant(0.5))
            .param("mode", mode)
            .param("hysteresis", 0.1)
            .check(name);
    }
}

/// Reference render for `loom.logic.logic`: Xor of two gates, inverted.
#[test]
fn logic_gates() {
    Harness::new(&logic::LOGIC)
        .seconds(0.02)
        .input("in1", Signal::gate(0.0, 0.01))
        .input("in2", Signal::gate(0.005, 0.015))
        .param("mode", 2.0)
        .param("invert", 1.0)
        .check(reference!("logic"));
}

/// Reference render for `loom.logic.memory`: toggle mode.
#[test]
fn memory() {
    Harness::new(&logic::MEMORY)
        .seconds(0.04)
        .input("a", Signal::gate(0.005, 0.007))
        .input("b", Signal::gate(0.03, 0.032))
        .param("mode", 1.0)
        .check(reference!("memory"));
}

/// Reference render for `loom.mod.sample-hold`: a ramp held on a trigger.
#[test]
fn sample_hold() {
    Harness::new(&rand::SAMPLE_HOLD)
        .seconds(0.02)
        .input("in", ramp())
        .input(
            "trigger",
            Signal::from_fn(|frame| if frame % 200 == 0 { 1.0 } else { 0.0 }),
        )
        .check(reference!("sample_hold"));
}

/// Reference render for `loom.level.slew`: a square wave slowed down.
#[test]
fn slew() {
    Harness::new(&level::SLEW)
        .seconds(0.04)
        .input(
            "in",
            Signal::from_fn(|frame| if (frame / 480) % 2 == 0 { 1.0 } else { -1.0 }),
        )
        .param("rise", 0.005)
        .param("fall", 0.01)
        .check(reference!("slew"));
}

/// Reference render for `loom.osc.noise` in pink.
#[test]
fn noise_pink() {
    Harness::new(&osc::NOISE)
        .seconds(0.05)
        .param("seed", 7.0)
        .param("colour", 1.0)
        .check(reference!("noise_pink"));
}

/// Reference render for `loom.osc.noise` in brown.
#[test]
fn noise_brown() {
    Harness::new(&osc::NOISE)
        .seconds(0.05)
        .param("seed", 7.0)
        .param("colour", 2.0)
        .check(reference!("noise_brown"));
}

/// Reference render for `loom.phase.ratio`: three against two on a 100 Hz phase.
#[test]
fn phase_scale() {
    Harness::new(&phase::SCALE)
        .seconds(0.05)
        .input("phase", Signal::phase(100.0))
        .param("multiply", 3.0)
        .param("divide", 2.0)
        .check(reference!("phase_scale"));
}

/// Reference render for `loom.mod.lfo`: a free triangle at 40 Hz.
#[test]
fn lfo_free() {
    Harness::new(&lfo::LFO)
        .seconds(0.05)
        .param("rate", 40.0)
        .param("shape", 1.0)
        .reference_outputs(&["out", "out90", "phase"])
        .check(reference!("lfo_free"));
}

/// Reference render for `loom.mod.lfo`: a free ramp up at 30 Hz with a
/// reset gate that rises twice, and the four outputs at their offsets.
#[test]
fn lfo_reset() {
    Harness::new(&lfo::LFO)
        .seconds(0.1)
        .param("rate", 30.0)
        .param("shape", 2.0)
        // High from 21 ms to 40 ms and from 60 ms to 80 ms: two rises.
        .input(
            "reset",
            Signal::from_fn(|i| {
                if (1_008..1_920).contains(&i) || (2_880..3_840).contains(&i) {
                    1.0
                } else {
                    0.0
                }
            }),
        )
        .check(reference!("lfo_reset"));
}

/// Reference render for `loom.mod.lfo`: a synced square, two waves per cycle.
#[test]
fn lfo_synced() {
    Harness::new(&lfo::LFO)
        .seconds(0.05)
        .input("phase", Signal::phase(50.0))
        .param("sync", 1.0)
        .param("cycles", 2.0)
        .param("shape", 4.0)
        .reference_outputs(&["out", "out90", "phase"])
        .check(reference!("lfo_synced"));
}

/// Reference render for `loom.clock.clock`: dotted 1/16 at 300 BPM from bar
/// 1, with a gate width of 25 percent.
#[test]
fn clock() {
    Harness::new(&clock::CLOCK)
        .seconds(0.25)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .param("note", 19.0)
        .param("width", 0.25)
        // The render was made before gates 2 to 4 existed, and swing 50
        // leaves these three as they were, bit for bit.
        .reference_outputs(&["phase", "trigger", "gate"])
        .check(reference!("clock"));
}

/// Reference render for `loom.clock.clock` with swing: eighths at 300 BPM
/// swung to two thirds, Gate 2 at twice the rate swung to three quarters,
/// and the swings turned at a quarter of a second, so the next pair takes
/// the new value (clock.md, Swing).
#[test]
fn clock_swing() {
    Harness::new(&clock::CLOCK)
        .seconds(0.6)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .param("note", 15.0)
        .param("swing", 0.667)
        .param("ratio2", 16.0)
        .param("swing2", 0.75)
        .param("ratio3", 15.0)
        .param("swing3", 0.8)
        .param_at(0.25, "swing", 0.55)
        .param_at(0.25, "swing2", 0.5)
        .check(reference!("clock_swing"));
}

/// Reference render for `loom.clock.clock` with ratios: quarter notes at
/// 300 BPM, Gate 2 at 3 times, Gate 3 at 1/3, and Gate 4 at 1/2, across a
/// stop, a start where the stop left off, and a change to 3/4, which is a
/// jump. Every gate rises together on bar 1. At 16 kHz, so the file stays
/// small.
#[test]
fn clock_ratios() {
    let running = TransportSettings {
        tempo: 300.0,
        ..TransportSettings::default()
    };
    Harness::new(&clock::CLOCK)
        .sample_rate(16_000.0)
        .seconds(1.6)
        .transport(running)
        .param("ratio2", 17.0)
        .param("ratio3", 13.0)
        .param("ratio4", 14.0)
        .transport_at(
            0.55,
            TransportSettings {
                running: false,
                ..running
            },
        )
        .transport_at(0.7, running)
        .transport_at(
            1.1,
            TransportSettings {
                time_signature: loom_core::TimeSignature::new(3, 4),
                ..running
            },
        )
        .check(reference!("clock_ratios"));
}

/// Reference render for `loom.clock.transport`: its signals at 300 BPM in
/// 3/4 from bar 1. Without the engine nothing reads its requests, so the
/// render shows the outputs alone.
#[test]
fn transport() {
    Harness::new(&transport::TRANSPORT)
        .seconds(0.5)
        .transport(TransportSettings {
            tempo: 300.0,
            time_signature: loom_core::TimeSignature::new(3, 4),
            ..TransportSettings::default()
        })
        .check(reference!("transport"));
}

/// Reference render for the left channel of Join.
#[test]
fn join() {
    Harness::new(&mix::JOIN)
        .seconds(0.02)
        .input("left", Signal::from_fn(|frame| (frame as f32 * 0.01).sin()))
        .input("right", Signal::from_fn(|frame| (frame as f32 * 0.02).sin()))
        .check(reference!("join"));
}

/// Reference render for Split with a mono input.
#[test]
fn split() {
    Harness::new(&mix::SPLIT)
        .seconds(0.02)
        .input("in", Signal::from_fn(|frame| (frame as f32 * 0.01).sin()))
        .check(reference!("split"));
}

/// A decaying tone, loud at the start and quiet at the end, so a curve acts on
/// both sides of its threshold.
fn falling_tone(frame: usize) -> f32 {
    (frame as f32 * 0.05).sin() * (-(frame as f32) / 2_000.0).exp()
}

/// Every curve of the Shaper, on a falling tone at +18 dB of drive, with a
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
            .input("in", Signal::from_fn(falling_tone))
            .param("curve", curve)
            .param("drive", 0.5)
            .param("bias", 0.1)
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
            .input("in", Signal::from_fn(falling_tone))
            .param("mode", mode)
            .param("low_cut", 120.0)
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
        .input("in", Signal::from_fn(falling_tone))
        .param("bits", 6.0)
        .param("rate", 6_000.0)
        .param("jitter", 0.5)
        .param("dither", 1.0)
        .param("smooth", 1.0)
        .check(reference!("bit_reducer"));
}

/// Every mode of Dynamics, with its own settings.
#[test]
fn dynamics() {
    for (mode, path) in [
        (0.0, reference!("dynamics_compress")),
        (1.0, reference!("dynamics_limit")),
        (2.0, reference!("dynamics_expand")),
        (3.0, reference!("dynamics_gate")),
        (4.0, reference!("dynamics_duck")),
    ] {
        Harness::new(&dynamics::DYNAMICS)
            .seconds(0.1)
            .input("in", Signal::from_fn(falling_tone))
            .param("mode", mode)
            .param("threshold", -12.0)
            .param("attack", 0.001)
            .param("release", 0.01)
            .check(path);
    }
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
            .stereo_input("in", [burst(0.05), burst(0.07)])
            .param("mode", mode)
            .param("time", 0.05)
            .param("feedback", 0.6)
            .param("tone", -0.3)
            .param("spread", 0.4)
            .param("mix", 0.5)
            .check(path);
    }
}

/// A stereo burst through a Reverb, at a short decay so the render holds its
/// early taps and the start of its tail. `changes` sets parameters partway.
fn reverb_burst(mode: f32, changes: &[(f64, &str, f32)]) -> Harness {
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
        .stereo_input("in", [burst(0.05), burst(0.07)])
        .param("mode", mode)
        .param("decay", 0.6)
        .param("pre_delay", 0.01)
        .param("damping", 0.5)
        .param("modulation", 0.5)
        .param("mix", 0.5);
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
    reverb_burst(1.0, &[(0.08, "mode", 2.0), (0.12, "size", 0.3), (0.2, "mode", 0.0)])
        .check(reference!("reverb_changes"));
}

/// A Reverb in Shimmer changing its interval, then changing to Hall, while
/// its tail rings: the shifted outputs crossfade, then the path fades out and
/// is cleared.
#[test]
fn reverb_shimmer_changes() {
    reverb_burst(5.0, &[(0.08, "interval", 1.0), (0.2, "mode", 1.0)]).check(reference!("reverb_shimmer_changes"));
}

/// A Reverb changing from Hall to Cloud and back while its tail rings:
/// Cloud's all-passes in the lines come in empty and fade in, then fade out.
#[test]
fn reverb_cloud_changes() {
    reverb_burst(1.0, &[(0.08, "mode", 3.0), (0.2, "mode", 1.0)]).check(reference!("reverb_cloud_changes"));
}

/// A Reverb changing from Hall to Spring and back while its tail rings: the
/// spring comes in empty and takes over, then the network comes in empty and
/// takes over again, at every block size alike.
#[test]
fn reverb_spring_changes() {
    reverb_burst(1.0, &[(0.08, "mode", 4.0), (0.2, "mode", 1.0)]).check(reference!("reverb_spring_changes"));
}

/// Dynamics with a sidechain, RMS detection, level match, and a parallel mix.
#[test]
fn dynamics_sidechain_and_match() {
    Harness::new(&dynamics::DYNAMICS)
        .seconds(0.1)
        .input("in", Signal::from_fn(|frame| (frame as f32 * 0.05).sin()))
        .input("sidechain", Signal::gate(0.02, 0.06))
        .param("detect", 1.0)
        .param("match", 1.0)
        .param("mix", 0.75)
        .param("output", 1.412538)
        .check(reference!("dynamics_sidechain"));
}

/// EQ with every section at work, and a slope change partway through from the
/// knob's value.
#[test]
fn eq() {
    Harness::new(&eq::EQ)
        .seconds(0.05)
        .input(
            "in",
            Signal::from_fn(|frame| (frame as f32 * 0.05).sin() + 0.5 * (frame as f32 * 0.9).sin()),
        )
        .param("low_slope", 2.0)
        .param("low_cut", 100.0)
        .param("low_gain", 6.0)
        .param("mid_gain", -9.0)
        .param("mid_q", 3.0)
        .param("high_gain", 4.0)
        .param("high_slope", 1.0)
        .check(reference!("eq"));
}

/// The three bands of a Crossover.
#[test]
fn crossover() {
    Harness::new(&filter::CROSSOVER)
        .seconds(0.05)
        .input(
            "in",
            Signal::from_fn(|frame| {
                (frame as f32 * 0.02).sin() + (frame as f32 * 0.3).sin() + (frame as f32 * 1.5).sin()
            }),
        )
        .check(reference!("crossover"));
}

/// A disconnected audio input is silent.
#[test]
fn audio_in_silent_without_a_device() {
    Harness::new(&io::AUDIO_IN).seconds(0.02).check(reference!("audio_in"));
}

/// C major over 12 equal, as the patch's only scale.
fn c_major_tables() -> loom_core::ScaleTables {
    let major = loom_core::scale::Scale::from_classes(0, &[0, 2, 4, 5, 7, 9, 11]);
    loom_core::ScaleTables {
        tuning: loom_core::scale::Tuning::EQUAL_12,
        scales: loom_core::scale::ScaleSet::new(&[major]).unwrap(),
    }
}

/// Reference render for `loom.pitch.quantise`: a slow wave over two octaves
/// around middle C snapped to C major, with hysteresis, and its `changed`
/// pulses.
#[test]
fn pitch_quantise() {
    Harness::new(&pitch::QUANTISE)
        .frames(4_800)
        .scale_tables(c_major_tables())
        .input(
            "in",
            Signal::from_fn(|frame| 0.1 * (std::f32::consts::TAU * frame as f32 / 4_800.0).sin()),
        )
        .check(reference!("pitch_quantise"));
}

/// Reference render for `loom.pitch.math`: a slow wave over two octaves
/// moved 2 steps up C major, a fifth up by the ratio 3 over 2, with an
/// octave down and a 50-cent spread, and a stepped pitch added.
#[test]
fn pitch_math() {
    Harness::new(&pitch::MATH)
        .reference_outputs(&["pitch", "low", "high"])
        .frames(4_800)
        .scale_tables(c_major_tables())
        .param("scale_steps", 2.0)
        .param("ratio_top", 3.0)
        .param("ratio_bottom", 2.0)
        .param("octave", -1.0)
        .param("spread", 50.0)
        .input(
            "pitch",
            Signal::from_fn(|frame| 0.1 * (std::f32::consts::TAU * frame as f32 / 4_800.0).sin()),
        )
        .input("add", Signal::from_fn(|frame| (frame / 1_200) as f32 / 120.0))
        .check(reference!("pitch_math"));
}

/// Reference render for `loom.pitch.quantise` in On trigger mode: the same
/// wave, sampled and held every 300 frames.
#[test]
fn pitch_quantise_on_trigger() {
    Harness::new(&pitch::QUANTISE)
        .frames(4_800)
        .scale_tables(c_major_tables())
        .param("mode", 1.0)
        .input(
            "in",
            Signal::from_fn(|frame| 0.1 * (std::f32::consts::TAU * frame as f32 / 4_800.0).sin()),
        )
        .input("trigger", Signal::from_fn(|frame| trigger(frame % 300 < 10)))
        .check(reference!("pitch_quantise_on_trigger"));
}

/// Reference renders for `loom.math.function`: one function of each kind on
/// a ramp from -2 to 2, with B fixed where it is used. Results reach a few
/// units, so one float step may differ between maths libraries.
#[test]
fn function() {
    let ramp = || Signal::from_fn(|frame| frame as f32 / 480.0 * 4.0 - 2.0);
    let cases = [
        ("function_power", 0.0, 3.0),
        ("function_logarithm", 3.0, 1.0),
        ("function_round", 4.0, 0.25),
        ("function_sine", 12.0, 1.0),
    ];
    for (name, function, b) in cases {
        let harness = Harness::new(&math::FUNCTION)
            .seconds(0.01)
            .input("a", ramp())
            .input("b", Signal::constant(b))
            .param("function", function)
            .tolerance(1e-5);
        harness.check_reset();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/reference/{name}.wav"));
        harness.check(path);
    }
}

/// Reference render for `loom.gate.repeater` in While high mode: a gate
/// held for 30 ms every 60 ms, repeated every 7.3 ms, which is not a whole
/// number of frames, with a reset in the third gate.
#[test]
fn repeater_while_high() {
    let harness = Harness::new(&gate::REPEATER)
        .seconds(0.2)
        .param("time", 0.0073)
        .param("width", 0.3)
        .input("gate", Signal::from_fn(|frame| trigger(frame % 2_880 < 1_440)))
        .input("reset", Signal::from_fn(|frame| trigger(frame == 6_500)));
    harness.check_reset();
    assert!(harness.check_copy_state(1_000));
    harness.check(reference!("repeater_while_high"));
}

/// Reference render for `loom.gate.repeater` in Burst mode, in notes: a
/// burst of 5 sixteenths at 300 BPM from a trigger every 0.25 s, so a new
/// trigger cuts each burst short.
#[test]
fn repeater_burst() {
    let harness = Harness::new(&gate::REPEATER)
        .seconds(0.6)
        .sample_rate(16_000.0)
        .transport(TransportSettings {
            tempo: 300.0,
            ..TransportSettings::default()
        })
        .param("mode", 1.0)
        .param("time_mode", 1.0)
        .param("count", 5.0)
        .input("gate", Signal::from_fn(|frame| trigger(frame % 4_000 < 10)));
    harness.check_reset();
    assert!(harness.check_copy_state(3_000));
    harness.check(reference!("repeater_burst"));
}

/// Reference render for `loom.logic.shift-register` in Gates mode: a loop of
/// 5 stages with a 30 % chance of change, clocked every 2 ms.
#[test]
fn shift_register_loop() {
    let harness = Harness::new(&logic::SHIFT_REGISTER)
        .seconds(0.1)
        .param("length", 5.0)
        .param("change", 0.3)
        .param("seed", 9.0)
        .input("clock", Signal::from_fn(|frame| trigger(frame % 96 < 48)));
    harness.check_reset();
    // A seeded module starts its stream again on a copy (stereo.md, rule 27).
    harness.check_copy_state_repeatable(1_000);
    harness.check(reference!("shift_register_loop"));
}

/// Reference render for `loom.logic.shift-register` in Values mode, fed from
/// a slow sine: each stage holds the sine one clock later than the stage
/// before.
#[test]
fn shift_register_values() {
    let harness = Harness::new(&logic::SHIFT_REGISTER)
        .seconds(0.1)
        .param("mode", 1.0)
        .param("source", 1.0)
        .input("in", Signal::from_fn(|frame| (frame as f32 * 0.002).sin()))
        .input("clock", Signal::from_fn(|frame| trigger(frame % 240 < 120)));
    harness.check_reset();
    // A seeded module starts its stream again on a copy (stereo.md, rule 27).
    harness.check_copy_state_repeatable(1_000);
    harness.check(reference!("shift_register_values"));
}

/// Reference render for `loom.logic.state-machine`: event 1 steps through 3
/// states, event 2 jumps from State 1 to State 3, and a reset comes late.
#[test]
fn state_machine() {
    let harness = Harness::new(&logic::STATE_MACHINE)
        .seconds(0.1)
        .param("states", 3.0)
        .param("state1_event2", 3.0)
        .input("event1", Signal::from_fn(|frame| trigger(frame % 480 == 10)))
        .input("event2", Signal::from_fn(|frame| trigger(frame % 1_440 == 250)))
        .input("reset", Signal::from_fn(|frame| trigger(frame == 4_000)));
    harness.check_reset();
    assert!(harness.check_copy_state(1_000));
    harness.check(reference!("state_machine"));
}

/// Reference render for `loom.phys.bounce`: one drop, six bounces that come
/// faster, then rest. Exact arithmetic only, so every platform gives the same
/// bits (living-systems.md, shared rule 1).
#[test]
fn bounce() {
    Harness::new(&phys::BOUNCE)
        .seconds(0.12)
        .input("drop", Signal::from_fn(|frame| trigger(frame == 0)))
        .param("fall", 0.02)
        .param("keep", 0.5)
        .tolerance(0.0)
        .check(reference!("bounce"));
}

/// Reference render for `loom.phys.brownian`: a fast particle that meets the
/// walls, with seed 3.
#[test]
fn brownian() {
    Harness::new(&phys::BROWNIAN)
        .seconds(0.25)
        .param("speed", 10.0)
        .param("glide", 0.05)
        .param("seed", 3.0)
        .check(reference!("brownian"));
}

/// Reference render for `loom.mod.fractal-noise`: five layers at 20 Hz,
/// reset halfway, so the second half repeats the first. Exact arithmetic
/// only, so every platform gives the same bits.
#[test]
fn fractal_noise() {
    Harness::new(&rand::FRACTAL_NOISE)
        .seconds(0.1)
        .input("reset", Signal::from_fn(|frame| trigger(frame == 2_400)))
        .param("rate", 20.0)
        .param("layers", 5.0)
        .tolerance(0.0)
        .check(reference!("fractal_noise"));
}

/// Reference render for `loom.phase.coupled`: four phases near 15 Hz that
/// pull one another into step. Exact arithmetic only, so every platform
/// gives the same bits.
#[test]
fn coupled_phases() {
    Harness::new(&phase::COUPLED)
        .seconds(0.1)
        .param("rate", 15.0)
        .param("spread", 0.3)
        .param("pull", 0.3)
        .tolerance(0.0)
        .check(reference!("coupled_phases"));
}
