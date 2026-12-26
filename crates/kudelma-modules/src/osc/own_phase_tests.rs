//! The oscillators' own phase (`docs/design/oscillators.md`, rules 1 to 5).

use super::tests::{SHAPES, shape};
use super::*;
use crate::phase;
use crate::phase::PHASE;
use kudelma_core::param;
use kudelma_core::signal::pitch;
use kudelma_core::testing::run;

const RATE: f32 = 48_000.0;
const FRAMES: usize = 2_000;

/// A new instance of `descriptor`, reset as the controller does.
fn create(descriptor: &ModuleDescriptor, params: &[(kudelma_core::ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = descriptor.role else {
        unreachable!("oscillators are DSP modules")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: FRAMES,
    });
    for &(key, value) in params {
        assert!(key.is_of(descriptor), "{key} is not a parameter of {}", descriptor.id);
        module.set_param(key.index(), value);
    }
    module.reset();
    module
}

/// A pitch that glides from a fifth below middle C to an octave above it.
fn gliding_pitch() -> Vec<f32> {
    (0..FRAMES)
        .map(|i| -7.0 / 120.0 + 0.15 * i as f32 / FRAMES as f32)
        .collect()
}

/// A new Oscillator with the shape called `name` and `params`.
fn oscillator(name: &str, params: &[(kudelma_core::ParamKey, f32)]) -> Box<dyn Module> {
    let mut all = vec![shape(name)];
    all.extend_from_slice(params);
    create(&OSCILLATOR, &all)
}

/// Renders the shape called `name` with the phase input unconnected.
fn own(name: &str, params: &[(kudelma_core::ParamKey, f32)], pitch: &[f32]) -> Vec<f32> {
    let mut module = oscillator(name, params);
    let mut out = vec![0.0; pitch.len()];
    let zeros = vec![0.0; pitch.len()];
    run(
        module.as_mut(),
        RATE,
        &[pitch, &zeros, &zeros, &zeros],
        &[true, false, false],
        &mut [&mut out],
        &[],
    );
    out
}

/// Renders the shape called `name` with `phase` on a cable into its phase
/// input.
fn cabled(name: &str, params: &[(kudelma_core::ParamKey, f32)], pitch: &[f32], phase: &[f32]) -> Vec<f32> {
    let mut module = oscillator(name, params);
    let mut out = vec![0.0; phase.len()];
    let no_pm = vec![0.0; phase.len()];
    run(
        module.as_mut(),
        RATE,
        &[pitch, phase, &no_pm, &no_pm],
        &[true, true, false],
        &mut [&mut out],
        &[],
    );
    out
}

/// What a Phase Generator with these knobs makes from `pitch`.
fn phase_module(tune: f32, octave: f32, pitch: &[f32]) -> Vec<f32> {
    let mut module = create(
        &PHASE,
        &[(param!(PHASE, "tune"), tune), (param!(PHASE, "octave"), octave)],
    );
    let mut out = vec![0.0; pitch.len()];
    let (silent, mut trigger) = (out.clone(), out.clone());
    run(
        module.as_mut(),
        RATE,
        &[pitch, &silent, &silent],
        &[true, false, false],
        &mut [&mut out, &mut trigger],
        &[],
    );
    out
}

/// Rule 1: with no phase cable, an oscillator plays at its pitch and knobs,
/// exactly as a Phase Generator with the same knobs in front of it would. So
/// removing a Phase Generator that only fed one oscillator changes nothing.
#[test]
fn own_phase_matches_a_phase_module_in_front() {
    let pitch = gliding_pitch();
    let phase = phase_module(7.0, -1.0, &pitch);
    for name in SHAPES {
        let tuned = [(param!(OSCILLATOR, "tune"), 7.0), (param!(OSCILLATOR, "octave"), -1.0)];
        let own = own(name, &tuned, &pitch);
        let through_phase = cabled(name, &[], &pitch, &phase);
        assert_eq!(own, through_phase, "{}", name);
        assert!(own.iter().any(|v| v.abs() > 0.5), "{} makes a sound", name);
    }
}

/// Rule 1: an oscillator with nothing connected plays middle C.
#[test]
fn unconnected_oscillator_plays_middle_c() {
    let seconds = 1.0;
    let frames = (RATE * seconds) as usize;
    let out = own("Saw", &[], &vec![0.0; frames]);
    // The saw rises through 0 once per cycle, halfway up its ramp. Its fall
    // is smoothed over two samples, so it is not counted.
    let rises = out.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f32;
    let hz = rises / seconds;
    assert!((hz - pitch::REFERENCE_HZ).abs() <= 1.0, "{hz} Hz");
}

/// Rule 2: a phase cable decides the wave. Pitch, tune, and octave do nothing.
#[test]
fn phase_cable_ignores_pitch_and_knobs() {
    let phase: Vec<f32> = (0..FRAMES).map(|i| (i as f32 * 0.003) % 1.0).collect();
    for name in SHAPES {
        let plain = cabled(name, &[], &vec![0.0; FRAMES], &phase);
        let tuned = cabled(
            name,
            &[(param!(OSCILLATOR, "tune"), 12.0), (param!(OSCILLATOR, "octave"), 3.0)],
            &gliding_pitch(),
            &phase,
        );
        assert_eq!(plain, tuned, "{}", name);
    }
}

/// Rule 3: the own phase holds while a cable is connected, and continues
/// from where it was when the cable is removed.
#[test]
fn own_phase_holds_while_a_cable_is_connected() {
    let pitch = vec![0.0; 300];
    let zeros = vec![0.0; 100];
    let cable = vec![0.25; 100];
    let mut module = oscillator("Saw", &[]);
    let mut first = vec![0.0; 100];
    let mut held = vec![0.0; 100];
    let mut after = vec![0.0; 100];
    run(
        module.as_mut(),
        RATE,
        &[&pitch[..100], &zeros, &zeros, &zeros],
        &[true, false, false],
        &mut [&mut first],
        &[],
    );
    run(
        module.as_mut(),
        RATE,
        &[&pitch[..100], &cable, &zeros, &zeros],
        &[true, true, false],
        &mut [&mut held],
        &[],
    );
    run(
        module.as_mut(),
        RATE,
        &[&pitch[..100], &zeros, &zeros, &zeros],
        &[true, false, false],
        &mut [&mut after],
        &[],
    );

    let mut unbroken = own("Saw", &[], &pitch[..200]);
    let resumed: Vec<f32> = first.iter().chain(&after).copied().collect();
    // The band limit reads the last phase, so the first frame after the
    // cable differs. Every frame after it is the unbroken wave.
    unbroken.drain(100..101);
    assert_eq!(resumed[..100], unbroken[..100]);
    assert_eq!(resumed[101..], unbroken[100..]);
}

/// Rule 4: the octave knob moves in whole octaves.
#[test]
fn octave_rounds_to_whole_octaves() {
    let pitch = vec![0.0; FRAMES];
    assert_eq!(
        own("Sine", &[(param!(OSCILLATOR, "octave"), 1.4)], &pitch),
        own("Sine", &[(param!(OSCILLATOR, "octave"), 1.0)], &pitch)
    );
}

/// Rule 5: a pitch far too high, or not a number, does not stop the
/// oscillator. It plays again when the pitch comes back.
#[test]
fn oscillator_recovers_from_a_wild_pitch() {
    let mut pitch = vec![0.0; FRAMES];
    pitch[100..200].fill(50.0);
    pitch[200..300].fill(f32::NAN);
    for name in SHAPES {
        let out = own(name, &[], &pitch);
        assert!(out.iter().all(|v| v.is_finite()), "{}", name);
        assert!(out[1_000..].iter().any(|v| v.abs() > 0.5), "{} plays again", name);
    }
}

/// Rule 5: a pitch that is not a number runs the own phase at its largest
/// step, as a pitch that overflows does, and does not stop it. Each
/// oscillator, and the Phase Generator that shares the own phase, plays the
/// same, bit for bit, through a NaN pitch as through a pitch of 50, and the
/// same afterwards, once the pitch is normal again.
#[test]
fn a_nan_pitch_runs_like_an_overflowing_one() {
    let mut nan = gliding_pitch();
    let mut high = nan.clone();
    nan[200..300].fill(f32::NAN);
    high[200..300].fill(50.0);
    let phase_module = |pitch: &[f32]| phase_module(0.0, 0.0, pitch);
    let mut renders: Vec<(&str, Vec<f32>, Vec<f32>)> = SHAPES
        .into_iter()
        .map(|d| (d, own(d, &[], &nan), own(d, &[], &high)))
        .collect();
    renders.push((phase::PHASE.id, phase_module(&nan), phase_module(&high)));
    for (id, through_nan, through_high) in renders {
        assert!(
            through_nan[201..300].windows(2).any(|w| w[0] != w[1]),
            "{id}: the phase moves through the NaN pitch"
        );
        assert_eq!(through_nan, through_high, "{id}");
    }
}

/// Rule 6: a reset starts the own phase again from 0, so a render repeats.
#[test]
fn reset_starts_the_own_phase_again() {
    let pitch = gliding_pitch();
    for name in SHAPES {
        let mut module = oscillator(name, &[]);
        let zeros = vec![0.0; FRAMES];
        let mut first = vec![0.0; FRAMES];
        let mut second = vec![0.0; FRAMES];
        run(
            module.as_mut(),
            RATE,
            &[&pitch, &zeros, &zeros, &zeros],
            &[true, false, false],
            &mut [&mut first],
            &[],
        );
        module.reset();
        run(
            module.as_mut(),
            RATE,
            &[&pitch, &zeros, &zeros, &zeros],
            &[true, false, false],
            &mut [&mut second],
            &[],
        );
        assert_eq!(first, second, "{}", name);
    }
}

/// Each oscillator publishes the pitch it plays as its `note` display, with
/// Tune and Octave counted, and no note while a cable drives its phase
/// (oscillators.md; module-faces.md, The Waveform face).
#[test]
fn the_note_display_is_the_pitch_played_and_none_when_cabled() {
    for name in SHAPES {
        let pitch = vec![4.0 / 120.0; 256];
        let mut module = oscillator(name, &[(param!(OSCILLATOR, "octave"), 1.0)]);
        let (mut out, zeros) = (vec![0.0; 256], vec![0.0; 256]);
        run(
            module.as_mut(),
            RATE,
            &[&pitch, &zeros, &zeros, &zeros],
            &[true, false, false],
            &mut [&mut out],
            &[],
        );
        let mut values = [0.0; 1];
        module.displays(&mut values);
        assert!(
            (values[0] - (0.1 + 4.0 / 120.0)).abs() < 1e-4,
            "{}: E5 is {}",
            name,
            values[0]
        );
        assert_eq!(kudelma_core::note_text(values[0]), "E5", "{}", name);
        let phase: Vec<f32> = (0..256).map(|i| (i as f32 / 64.0).fract()).collect();
        run(
            module.as_mut(),
            RATE,
            &[&pitch, &phase, &zeros, &zeros],
            &[true, true, false],
            &mut [&mut out],
            &[],
        );
        module.displays(&mut values);
        assert!(values[0].is_nan(), "{}: a cabled phase plays no note of its own", name);
    }
}
