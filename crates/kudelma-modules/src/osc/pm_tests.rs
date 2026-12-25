//! The oscillators' `phase_mod` input (`docs/design/oscillators.md`, rules 10 to
//! 17): phase modulation in cycles, added after the own phase or a phase
//! cable is chosen.

use super::*;
use crate::phase::PHASE;
use crate::{level, phase};
use kudelma_core::input;
use kudelma_core::param;
use kudelma_core::testing::run;
use kudelma_dsp::oscillator as shape;

const RATE: f32 = 48_000.0;
const FRAMES: usize = 4_800;

/// The four oscillators, which all take `phase_mod`.
const OSCILLATORS: [&ModuleDescriptor; 4] = [&SINE, &SAW, &PULSE, &TRIANGLE];

/// A new instance of `descriptor` at `RATE`, reset as the controller does.
fn create(
    descriptor: &ModuleDescriptor,
    params: &[(kudelma_core::ParamKey, f32)],
    max_block: usize,
) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = descriptor.role else {
        unreachable!("DSP modules")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: RATE,
        max_block,
    });
    for &(key, value) in params {
        assert!(key.is_of(descriptor), "{key} is not a parameter of {}", descriptor.id);
        module.set_param(key.index(), value);
    }
    module.reset();
    module
}

/// Renders an oscillator in one call. `phase` and `phase_mod` are on cables when
/// given; otherwise they read their defaults: the own phase and 0.
fn render(descriptor: &ModuleDescriptor, pitch: &[f32], phase: Option<&[f32]>, pm: Option<&[f32]>) -> Vec<f32> {
    let frames = pitch.len();
    let mut module = create(descriptor, &[], frames);
    let zeros = vec![0.0; frames];
    let mut out = vec![0.0; frames];
    run(
        module.as_mut(),
        RATE,
        &[pitch, phase.unwrap_or(&zeros), pm.unwrap_or(&zeros), &zeros],
        &[true, phase.is_some(), pm.is_some()],
        &mut [&mut out],
        &[],
    );
    out
}

/// What a Phase Generator makes from `pitch`: the own phase, bit for bit
/// (oscillators.md, rule 1).
fn phase_of(pitch: &[f32]) -> Vec<f32> {
    process(&PHASE, &[], &[(input!(PHASE, "pitch"), pitch)], pitch.len())
}

/// The raw `kudelma_dsp` shape of `descriptor` read at `phases`, as the
/// module reads it with nothing added: no `shift`, no `phase_mod`.
fn raw_shape(descriptor: &ModuleDescriptor, phases: &[f32]) -> Vec<f32> {
    let is = |oscillator: &ModuleDescriptor| core::ptr::eq(descriptor, oscillator);
    if is(&SINE) {
        phases.iter().map(|&p| shape::sine(p)).collect()
    } else if is(&SAW) {
        let mut saw = shape::Saw::new();
        phases.iter().map(|&p| saw.tick(saw_table(), p)).collect()
    } else if is(&PULSE) {
        let mut pulse = shape::Pulse::new();
        pulse.reset(0.5);
        phases.iter().map(|&p| pulse.tick(saw_table(), p, 0.5)).collect()
    } else if is(&TRIANGLE) {
        let mut triangle = shape::Triangle::new();
        phases.iter().map(|&p| triangle.tick(p)).collect()
    } else {
        unreachable!("not an oscillator: {}", descriptor.id)
    }
}

/// A pitch that glides from a fifth below middle C to two octaves above.
fn gliding_pitch() -> Vec<f32> {
    (0..FRAMES)
        .map(|i| -7.0 / 120.0 + 0.25 * i as f32 / FRAMES as f32)
        .collect()
}

/// Asserts two renders are the same, bit for bit.
fn assert_bits(name: &str, got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{name}: lengths");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g.to_bits(), w.to_bits(), "{name}: frame {i}: {g} against {w}");
    }
}

/// Rule 16: with `phase_mod` unplugged, each oscillator plays the raw shape at the
/// phase it would read without the input, bit for bit, on its own phase
/// and on a phase cable. A cable outside 0 to 1, and one that runs
/// backward, are read the same way too.
#[test]
fn unplugged_pm_changes_no_bit() {
    let pitch = gliding_pitch();
    let own = phase_of(&pitch);
    let cable: Vec<f32> = (0..FRAMES).map(|i| 2.5 - i as f32 * 0.0137).collect();
    for descriptor in OSCILLATORS {
        assert_bits(
            &format!("{} on its own phase", descriptor.id),
            &render(descriptor, &pitch, None, None),
            &raw_shape(descriptor, &own),
        );
        assert_bits(
            &format!("{} on a phase cable", descriptor.id),
            &render(descriptor, &pitch, Some(&cable), None),
            &raw_shape(descriptor, &cable),
        );
    }
}

/// The first output of `descriptor` over `frames` frames, with the named
/// inputs on cables and every other input at its default, as the engine
/// fills it: a `Value` reads its value, and anything else reads zeros.
fn process(
    descriptor: &ModuleDescriptor,
    params: &[(kudelma_core::ParamKey, f32)],
    cables: &[(kudelma_core::InputKey, &[f32])],
    frames: usize,
) -> Vec<f32> {
    let mut module = create(descriptor, params, frames);
    let defaults: Vec<Vec<f32>> = descriptor
        .inputs
        .iter()
        .map(|port| match port.default {
            PortDefault::Value(v) => vec![v; frames],
            _ => vec![0.0; frames],
        })
        .collect();
    let mut inputs: Vec<&[f32]> = defaults.iter().map(Vec::as_slice).collect();
    let mut connected = vec![false; descriptor.inputs.len()];
    for &(key, signal) in cables {
        assert!(key.is_of(descriptor), "{key} is not an input of {}", descriptor.id);
        let index = key.index();
        assert_eq!(signal.len(), frames, "{key}: length");
        inputs[index] = signal;
        connected[index] = true;
    }
    // The first output is the one these tests read. A phase module has a
    // trigger after it.
    let mut outs = vec![vec![0.0; frames]; descriptor.outputs.len()];
    let mut refs: Vec<&mut [f32]> = outs.iter_mut().map(Vec::as_mut_slice).collect();
    run(module.as_mut(), RATE, &inputs, &connected, &mut refs, &[]);
    outs.swap_remove(0)
}

/// The pitch of `hz`, at 0.1 per octave from middle C.
fn pitch_of(hz: f32) -> f32 {
    (hz / 261.625_57).log2() / 10.0
}

/// Phase Ratio at `multiply` on `phase`.
fn scaled(phase: &[f32], multiply: f32) -> Vec<f32> {
    process(
        &phase::SCALE,
        &[(param!(phase::SCALE, "multiply"), multiply)],
        &[(input!(phase::SCALE, "phase"), phase)],
        phase.len(),
    )
}

/// Phase Mirror on `phase` at a Turn of 0%, where it runs backward.
fn reversed(phase: &[f32]) -> Vec<f32> {
    process(
        &phase::MIRROR,
        &[(param!(phase::MIRROR, "turn"), 0.0)],
        &[(input!(phase::MIRROR, "phase"), phase)],
        phase.len(),
    )
}

/// Scale's input at its `factor` knob, with its offset at 0.
fn level_scaled(signal: &[f32], factor: f32) -> Vec<f32> {
    process(
        &level::SCALE,
        &[(param!(level::SCALE, "depth"), factor)],
        &[(input!(level::SCALE, "in"), signal)],
        signal.len(),
    )
}

/// The sign of `phase_mod`, with fixed numbers: on its own phase a Sine reads
/// phase 0 at frame 0, so `phase_mod` 0.25 reads the top of the wave and -0.25
/// the bottom (rule 11).
#[test]
fn a_quarter_cycle_of_pm_reads_the_top_and_the_bottom() {
    let pitch = vec![0.0; 8];
    let up = render(&SINE, &pitch, None, Some(&[0.25; 8]));
    let down = render(&SINE, &pitch, None, Some(&[-0.25; 8]));
    assert!(up[0] > 0.9999, "phase_mod 0.25 at frame 0: {}", up[0]);
    assert!(down[0] < -0.9999, "phase_mod -0.25 at frame 0: {}", down[0]);
}

/// Each oscillator on its own phase with a moving `phase_mod` equals Phase, then
/// Phase Shift with `phase_mod` at its `offset` input, then the same shape on a
/// cable, bit for bit: `phase_mod` is Phase Shift's sum, and the edges are
/// smoothed from the same step (rules 12 and 14).
#[test]
fn pm_is_a_phase_shift_in_front_bit_for_bit() {
    let pitch = gliding_pitch();
    let pm: Vec<f32> = (0..FRAMES)
        .map(|i| {
            let t = i as f32 / RATE;
            0.4 * (std::f32::consts::TAU * 330.0 * t).sin() + 0.3 * t - 0.1
        })
        .collect();
    let shifted = process(
        &phase::SHIFT,
        &[],
        &[
            (input!(phase::SHIFT, "phase"), &phase_of(&pitch)),
            (input!(phase::SHIFT, "offset"), &pm),
        ],
        FRAMES,
    );
    for descriptor in OSCILLATORS {
        assert_bits(
            descriptor.id,
            &render(descriptor, &pitch, None, Some(&pm)),
            &render(descriptor, &pitch, Some(&shifted), None),
        );
    }
}

/// The band limit follows the speed the wave is really read at, forward
/// and backward. At 220 Hz, Saw, Pulse, and Triangle on their own phase
/// with `phase_mod` from Phase Ratio ×2 read at three times the pitch, and match
/// the shape on Phase Ratio ×3. With `phase_mod` from Phase Ratio ×4 reversed
/// they read at minus three times, and match the shape on Phase Ratio ×3
/// reversed (rule 14).
#[test]
fn edges_are_smoothed_at_the_net_speed() {
    let pitch = vec![pitch_of(220.0); FRAMES];
    let phase = phase_of(&pitch);
    let forward_pm = scaled(&phase, 2.0);
    let forward = scaled(&phase, 3.0);
    let backward_pm = reversed(&scaled(&phase, 4.0));
    let backward = reversed(&scaled(&phase, 3.0));
    for descriptor in [&SAW, &PULSE, &TRIANGLE] {
        for (name, pm, cable) in [
            ("forward", &forward_pm, &forward),
            ("backward", &backward_pm, &backward),
        ] {
            let got = render(descriptor, &pitch, None, Some(pm));
            let want = render(descriptor, &pitch, Some(cable), None);
            let (worst, at) = got
                .iter()
                .zip(&want)
                .enumerate()
                .map(|(i, (g, w))| ((g - w).abs(), i))
                .fold((0.0f32, 0), |a, b| if b.0 > a.0 { b } else { a });
            assert!(worst < 1e-4, "{} {name}: {worst} at frame {at}", descriptor.id);
        }
    }
}

/// The Bessel function of the first kind, J_k(x), from its power series.
fn bessel_j(k: u32, x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = half.powi(k as i32) / (1..=k).map(f64::from).product::<f64>();
    let mut sum = term;
    for m in 1..40 {
        term *= -(half * half) / (f64::from(m) * f64::from(m + k));
        sum += term;
    }
    sum
}

/// The level of the line at `bin` of a window that holds whole periods:
/// 2|X|/N.
fn line(signal: &[f32], bin: usize) -> f64 {
    let n = signal.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, &y) in signal.iter().enumerate() {
        let angle = std::f64::consts::TAU * bin as f64 * i as f64 / n;
        re += f64::from(y) * angle.cos();
        im -= f64::from(y) * angle.sin();
    }
    2.0 * (re * re + im * im).sqrt() / n
}

/// A Sine keeps its pitch under phase modulation: its lines sit at the
/// carrier plus and minus whole multiples of the modulator, at the Bessel
/// levels of the index. The carrier (1,200 Hz) and the modulator (300 Hz)
/// run on exact phase cables computed from integers, with a `phase_mod` peak of
/// 0.1, an index of 0.2π (rule 13).
#[test]
fn a_sine_under_pm_has_bessel_sidebands() {
    const PERIOD: usize = 160;
    let frames = PERIOD * 10;
    let exact = |k: usize| -> Vec<f32> { (0..frames).map(|n| ((n * k) % PERIOD) as f32 / PERIOD as f32).collect() };
    let pitch = vec![0.0; frames];
    let modulator = render(&SINE, &pitch, Some(&exact(1)), None);
    let pm = level_scaled(&modulator, 0.1);
    let carrier = render(&SINE, &pitch, Some(&exact(4)), Some(&pm));
    // 1,200 Hz is bin 40 of 1,600 frames, and 300 Hz is bin 10.
    let index = std::f64::consts::TAU * 0.1;
    for (k, bins) in [(0, vec![40]), (1, vec![30, 50]), (2, vec![20, 60])] {
        let want = bessel_j(k, index).abs();
        for bin in bins {
            let got = line(&carrier, bin);
            assert!(
                (got - want).abs() < 0.01 * want,
                "J{k} at bin {bin}: {got} against {want}"
            );
        }
    }
    assert!((bessel_j(0, index) - 0.904).abs() < 1e-3);
    assert!((bessel_j(1, index) - 0.299).abs() < 1e-3);
    assert!((bessel_j(2, index) - 0.048).abs() < 1e-3);
}

/// The modulator of the periodicity test: a `phase_mod` peak of 0.3 at four times
/// the carrier, from the carrier's Phase through Phase Ratio ×4, a Sine,
/// and Scale.
fn modulator_at_four_times(pitch: &[f32]) -> Vec<f32> {
    let four = scaled(&phase_of(pitch), 4.0);
    level_scaled(&render(&SINE, pitch, Some(&four), None), 0.3)
}

/// The pitch holds under deep PM: at 48 kHz, a Sine at 300 Hz with a `phase_mod`
/// peak of 0.3 at 1,200 Hz repeats every 160 samples. The same modulator
/// into `pitch` does not (rule 13).
#[test]
fn pm_keeps_the_period() {
    const PERIOD: usize = 160;
    let pitch = vec![pitch_of(300.0); FRAMES];
    let modulator = modulator_at_four_times(&pitch);
    let modulated = render(&SINE, &pitch, None, Some(&modulator));
    for n in PERIOD..FRAMES {
        let step = (modulated[n] - modulated[n - PERIOD]).abs();
        assert!(step < 1e-4, "frame {n}: {step} from the period before");
    }
    let wobbled: Vec<f32> = pitch.iter().zip(&modulator).map(|(p, m)| p + m).collect();
    let fm = render(&SINE, &wobbled, None, None);
    assert!(
        (PERIOD..FRAMES).any(|n| (fm[n] - fm[n - PERIOD]).abs() > 0.1),
        "into pitch, the period breaks"
    );
}

/// Upward zero crossings between frames `from` and `to`.
fn upward_crossings(signal: &[f32], from: usize, to: usize) -> usize {
    (from..to).filter(|&n| signal[n - 1] < 0.0 && signal[n] >= 0.0).count()
}

/// A DC `phase_mod` turns the wave and leaves its pitch: a Sine at 300 Hz with
/// `phase_mod` 0.3 crosses zero upward as often, over whole cycles counted from
/// off frame 0, as with no `phase_mod` (rule 11).
#[test]
fn a_dc_pm_keeps_the_count_of_cycles() {
    const PERIOD: usize = 160;
    let pitch = vec![pitch_of(300.0); FRAMES];
    let (from, to) = (PERIOD / 2, PERIOD / 2 + PERIOD * 25);
    let plain = render(&SINE, &pitch, None, None);
    let turned = render(&SINE, &pitch, None, Some(&vec![0.3; FRAMES]));
    assert_eq!(upward_crossings(&plain, from, to), 25);
    assert_eq!(upward_crossings(&turned, from, to), 25);
}

/// A Sine on a phase cable that is not finite reads phase 0, whatever its
/// `phase_mod`, so it plays 0. A `phase_mod` of NaN, then infinity, then 1e30 adds
/// nothing the wave cannot hold: the output stays finite, and the wave
/// plays on afterwards as if nothing came (rule 15).
#[test]
fn values_that_are_not_finite() {
    let pitch = vec![0.0; FRAMES];
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let out = render(&SINE, &pitch, Some(&vec![bad; FRAMES]), Some(&vec![0.25; FRAMES]));
        assert!(out.iter().all(|&v| v == 0.0), "a phase cable of {bad}");
    }
    let pm: Vec<f32> = (0..FRAMES)
        .map(|i| match i {
            1_000..1_100 => f32::NAN,
            1_100..1_200 => f32::INFINITY,
            1_200..1_300 => 1.0e30,
            _ => 0.0,
        })
        .collect();
    let pitch = gliding_pitch();
    for descriptor in OSCILLATORS {
        let out = render(descriptor, &pitch, None, Some(&pm));
        assert!(out.iter().all(|v| v.is_finite()), "{}: finite", descriptor.id);
        let plain = render(descriptor, &pitch, None, None);
        assert_bits(
            &format!("{} after the bad values", descriptor.id),
            &out[1_304..],
            &plain[1_304..],
        );
    }
}

/// A call whose `phase_mod` is 0 everywhere skips the sum, and plays the same, bit
/// for bit, as the sum would. A call of zeros and -0.0 is compared with one
/// whose single nonzero `phase_mod` at the end makes it take the sum: every frame
/// before that one matches. A second call has its nonzero `phase_mod` at frame 0
/// instead, and every frame from 2 on matches it, the last included (frame
/// 1 reads its edge step from frame 0's moved phase). This holds on the
/// own phase and on a cable that holds values outside the cycle, -0.0,
/// 1e30, and values that are not finite.
#[test]
fn skipping_a_zero_pm_changes_no_bit() {
    let pitch = gliding_pitch();
    let mut cable: Vec<f32> = (0..FRAMES).map(|i| 2.5 - i as f32 * 0.0137).collect();
    for (i, bad) in [
        -0.0,
        1.0e30,
        -1.0e30,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -1.0e-9,
        1.0,
    ]
    .into_iter()
    .enumerate()
    {
        cable[100 + i * 7] = bad;
    }
    let zeros: Vec<f32> = (0..FRAMES).map(|i| if i % 3 == 0 { -0.0 } else { 0.0 }).collect();
    let mut at_the_end = zeros.clone();
    at_the_end[FRAMES - 1] = 0.125;
    let mut at_the_start = zeros.clone();
    at_the_start[0] = 0.125;
    for descriptor in OSCILLATORS {
        for phase in [None, Some(cable.as_slice())] {
            let name = format!(
                "{} on {}",
                descriptor.id,
                if phase.is_some() { "a cable" } else { "its own phase" }
            );
            let skipped = render(descriptor, &pitch, phase, Some(&zeros));
            let summed = render(descriptor, &pitch, phase, Some(&at_the_end));
            assert_bits(&name, &skipped[..FRAMES - 1], &summed[..FRAMES - 1]);
            let summed = render(descriptor, &pitch, phase, Some(&at_the_start));
            assert_bits(&name, &skipped[2..], &summed[2..]);
        }
    }
}

/// The skip at every block size: `phase_mod` moves for the first 300 frames, then
/// alternates 0 and -0.0. At block size 1 every later frame skips the sum;
/// at 512 the first block takes it. The renders at 1, 77, and 512 must be
/// the same, bit for bit, on the own phase and on a phase cable that runs
/// outside the cycle.
#[test]
fn the_skip_is_the_same_at_every_block_size() {
    use kudelma_test::{Harness, Signal};
    let pm = || {
        Signal::from_fn(|frame| match frame {
            0..300 => 0.3 * (frame as f32 * 0.05).sin(),
            _ if frame % 2 == 0 => 0.0,
            _ => -0.0,
        })
    };
    /// The pitch, phase, and phase modulation inputs of oscillator `$d`.
    macro_rules! osc {
        ($d:path) => {
            (
                &$d,
                kudelma_core::input!($d, "pitch"),
                kudelma_core::input!($d, "phase"),
                kudelma_core::input!($d, "phase_mod"),
            )
        };
    }
    for (descriptor, pitch, phase, phase_mod) in [osc!(SINE), osc!(SAW), osc!(PULSE), osc!(TRIANGLE)] {
        Harness::new(descriptor)
            .frames(2_000)
            .input(pitch, Signal::constant(0.05))
            .input(phase_mod, pm())
            .check_block_sizes();
        Harness::new(descriptor)
            .frames(2_000)
            .input(phase, Signal::from_fn(|frame| 2.5 - frame as f32 * 0.0137))
            .input(phase_mod, pm())
            .check_block_sizes();
    }
}
