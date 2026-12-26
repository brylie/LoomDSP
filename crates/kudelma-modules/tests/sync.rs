//! Hard sync on every module with a `sync` input (oscillators.md,
//! [Hard sync](../../../docs/design/oscillators.md#hard-sync), #547).
//!
//! The list comes from the registry, so a new module with the shared input
//! is checked without anyone adding it here. Each module must: play the same,
//! bit for bit, with no cable as with a cable that never wraps (rule 19,
//! ADR-0043); restart once per master cycle; give the same output at every
//! block size (rule 25); ignore `sync` while a phase cable is in (rule 20);
//! sync to a falling master as to a rising one (rule 24); and keep under 1.5%
//! of a naive synced wave's alias power (rule 21). The live checks patch and
//! pull the cable in a running engine and measure the step it makes.
//!
//! Source for the restart's place: E. Brandt, "Hard Sync Without Aliasing",
//! ICMC 2001, pages 365 to 368.

use kudelma_core::signal::pitch;
use kudelma_core::{
    EngineConfig, EngineParts, InputKey, ModuleDescriptor, ModuleId, OutputKey, OutputSafety, create_engine, input,
    output, param,
};
use kudelma_dsp::additive::{Bank, Partials, Settings};
use kudelma_dsp::hard_sync::{Shape, Wave};
use kudelma_modules::{io, osc, phase};
use kudelma_test::{Harness, Signal};
use std::f64::consts::{PI, TAU};

/// The test rate.
const RATE: f64 = 48_000.0;

/// The master's frequency: a whole number of hertz that does not divide the
/// rate, so its wraps fall between samples and a second holds whole cycles.
const MASTER: f64 = 1_100.0;

/// The slave runs this many times faster than the master, so each restart
/// cuts its wave part way through a cycle.
const RATIO: f64 = 2.7;

/// The width the Pulse plays at in these tests.
const WIDTH: f32 = 0.3;

/// The wave a module with `sync` plays, for the naive reference.
#[derive(Clone, Copy)]
enum Played {
    /// One of the four basic shapes.
    Basic(Shape),
    /// The Additive's default partials with Drift at 0, which depend on the
    /// speed.
    Additive,
}

impl Played {
    /// The wave at a fundamental `step` per sample.
    fn at(self, step: f64) -> PlayedWave {
        match self {
            Self::Basic(shape) => PlayedWave::Basic(shape),
            Self::Additive => {
                let mut bank = Bank::new(RATE, 1);
                bank.advance(step);
                PlayedWave::Additive(Box::new(*bank.partials()))
            }
        }
    }
}

/// [`Played`] at one speed, as a [`Wave`].
enum PlayedWave {
    Basic(Shape),
    Additive(Box<Partials>),
}

impl Wave for PlayedWave {
    fn value(&self, t: f64) -> f64 {
        match self {
            Self::Basic(shape) => shape.value(t),
            Self::Additive(partials) => partials.value(t),
        }
    }
}

/// A module with a `sync` input, set to one of the waves it plays.
#[derive(Clone, Copy)]
struct Synced {
    /// The module.
    descriptor: &'static ModuleDescriptor,
    /// What a failure calls it.
    name: &'static str,
    /// The Oscillator's Shape, and nothing for a module with one wave.
    shape: Option<f32>,
}

/// The Additive, which has no Shape.
const ADDITIVE: Synced = Synced {
    descriptor: &osc::ADDITIVE,
    name: "Additive",
    shape: None,
};

/// Every registered module with a `sync` input, with the wave it plays: the
/// Oscillator once for each of its shapes.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: finds every module with the shared `sync` input by name (ADR-0080)"
)]
fn sync_modules() -> Vec<(Synced, Played)> {
    let shape = |name, number, wave| {
        let module = Synced {
            descriptor: &osc::OSCILLATOR,
            name,
            shape: Some(number),
        };
        (module, Played::Basic(wave))
    };
    let modules = vec![
        shape("Sine", 0.0, Shape::Sine),
        shape("Triangle", 1.0, Shape::Triangle),
        shape("Saw", 2.0, Shape::Saw),
        shape("Pulse", 3.0, Shape::Pulse { width: WIDTH }),
        (ADDITIVE, Played::Additive),
    ];
    // The Chaotic source's sync restarts a chaotic system, not one of
    // these shapes, so there is no naive wave to measure it against. Its
    // own tests check the rules that hold for it: no change from a cable
    // that never wraps, a falling master, block sizes, and a phase cable
    // turning sync off (oscillators.md, Chaotic source).
    for d in kudelma_modules::registry().iter() {
        let takes_sync = d.role.factory().is_some() && d.input_index("sync").is_some();
        let listed = modules.iter().any(|(module, _)| module.descriptor.id == d.id);
        assert!(
            !takes_sync || listed || d.id == kudelma_modules::chaos::CHAOTIC_SOURCE.id,
            "{} has `sync`: add the wave it plays to this test",
            d.id
        );
    }
    modules
}

/// The input `name` of `module`.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: the modules come from the registry, so their keys are looked up by name (ADR-0080)"
)]
fn key(module: Synced, name: &str) -> InputKey {
    module.descriptor.input_key(name)
}

/// The `out` output of `module`.
#[expect(
    clippy::disallowed_methods,
    reason = "edge: the modules come from the registry, so their keys are looked up by name (ADR-0080)"
)]
fn out(module: Synced) -> OutputKey {
    module.descriptor.output_key("out")
}

/// A harness for `module` at `hz` for `seconds`, the Pulse at [`WIDTH`].
#[expect(
    clippy::disallowed_methods,
    reason = "edge: the Pulse's width is looked up by name for a module from the registry (ADR-0080)"
)]
fn harness(module: Synced, hz: f64, seconds: f64) -> Harness {
    let descriptor = module.descriptor;
    let mut harness = Harness::new(descriptor)
        .seconds(seconds)
        .input(key(module, "pitch"), Signal::constant(pitch::from_hz(hz as f32)));
    if let Some(shape) = module.shape {
        harness = harness
            .param(descriptor.param_key("shape"), shape)
            .param(descriptor.param_key("width"), WIDTH);
    }
    harness
}

/// [`harness`] with the Additive's Drift at 0 on purpose, so that its wave
/// repeats and can be measured against a naive one.
fn still(module: Synced, hz: f64, seconds: f64) -> Harness {
    let harness = harness(module, hz, seconds);
    if std::ptr::eq(module.descriptor, &osc::ADDITIVE) {
        return harness.param(param!(osc::ADDITIVE, "drift"), 0.0);
    }
    harness
}

/// The `out` of `harness`.
fn render(module: Synced, harness: &Harness) -> Vec<f32> {
    harness.render().output(out(module)).to_vec()
}

/// With no cable, with a cable at 0, and with a cable at a phase that never
/// wraps, every module plays the same, bit for bit: a `sync` that never wraps
/// changes nothing (rule 19, ADR-0043).
#[test]
fn a_sync_that_never_wraps_changes_no_bit() {
    for (module, _) in sync_modules() {
        let free = render(module, &harness(module, 440.0, 0.1));
        for held in [0.0, 0.3, 0.999] {
            let still = harness(module, 440.0, 0.1).input(key(module, "sync"), Signal::constant(held));
            assert_eq!(render(module, &still), free, "{} with sync at {held}", module.name);
        }
    }
}

/// Synced, the wave repeats at the master's period: 200 Hz is exactly 240
/// samples, whatever the module's own pitch. The Additive has Drift at 0, as
/// its partials keep their offsets through a restart (sound-sources.md, rule 7).
#[test]
fn the_wave_repeats_at_the_masters_period() {
    for (module, _) in sync_modules() {
        let synced = still(module, 200.0 * RATIO, 0.1).input(key(module, "sync"), Signal::phase(200.0));
        let wave = render(module, &synced);
        let worst = (480..wave.len() - 240).fold(0.0f32, |worst, n| worst.max((wave[n] - wave[n + 240]).abs()));
        assert!(worst < 1e-3, "{}: cycles differ by up to {worst}", module.name);
    }
}

/// Synced with phase modulation moving, the output is the same at every
/// block size (rule 25, hard rule 2).
#[test]
fn sync_is_the_same_at_every_block_size() {
    for (module, _) in sync_modules() {
        harness(module, MASTER * RATIO, 0.05)
            .input(key(module, "sync"), Signal::phase(MASTER))
            .input(
                key(module, "phase_mod"),
                Signal::from_fn(|n| 0.1 * (TAU * 30.0 * n as f64 / RATE).sin() as f32),
            )
            .check_block_sizes();
    }
}

/// While a phase cable is in, `sync` does nothing (rule 20).
#[test]
fn a_phase_cable_turns_sync_off() {
    for (module, _) in sync_modules() {
        let cabled = harness(module, 440.0, 0.1).input(key(module, "phase"), Signal::phase(523.0));
        let both = harness(module, 440.0, 0.1)
            .input(key(module, "phase"), Signal::phase(523.0))
            .input(key(module, "sync"), Signal::phase(MASTER));
        assert_eq!(render(module, &both), render(module, &cabled), "{}", module.name);
    }
}

/// A master that falls wraps when it passes 0, at the same moments as one
/// that rises, so the synced wave is the same (rule 24).
///
/// At 201.3 Hz the wraps fall between the samples, and the two agree to
/// 1e-5 on every oscillator. At 200 Hz every wrap is exactly on a sample
/// when the master rises, and just before the next one when it falls, so the
/// filter makes the sample beside the restart with few points in one and
/// many in the other. There the difference grows with how fast the wave
/// moves within a sample: measured on the Additive, 0.000004 with 1 partial,
/// 0.0003 with 16, and 0.0023 with 64.
#[test]
fn a_falling_master_syncs_as_a_rising_one() {
    for (module, shape) in sync_modules() {
        let on_a_sample = if matches!(shape, Played::Additive) { 3e-3 } else { 1e-3 };
        for (master, most) in [(201.3, 1e-4), (200.0, on_a_sample)] {
            let rising = harness(module, 200.0 * RATIO, 0.1).input(key(module, "sync"), Signal::phase(master));
            let falling = harness(module, 200.0 * RATIO, 0.1).input(
                key(module, "sync"),
                Signal::from_fn(move |n| {
                    let p = (master * n as f64 / RATE).fract();
                    if p == 0.0 { 0.0 } else { (1.0 - p) as f32 }
                }),
            );
            let (up, down) = (render(module, &rising), render(module, &falling));
            let worst = (480..up.len()).fold(0.0f32, |worst, n| worst.max((up[n] - down[n]).abs()));
            assert!(
                worst < most,
                "{}, master at {master} Hz: rising and falling differ by up to {worst}",
                module.name
            );
        }
    }
}

/// The share of `wave`'s power that is not at a harmonic of [`MASTER`]: its
/// alias power.
fn alias_share(wave: &[f32]) -> f64 {
    share_off(wave, MASTER)
}

/// The share of `wave`'s power that is not at a harmonic of `base`, a whole
/// number of hertz. One second, so every harmonic falls on a bin.
fn share_off(wave: &[f32], base: f64) -> f64 {
    let n = wave.len() as f64;
    let total: f64 = wave.iter().map(|&y| f64::from(y).powi(2)).sum::<f64>() / n;
    let mean = wave.iter().map(|&y| f64::from(y)).sum::<f64>() / n;
    let mut harmonics = mean * mean;
    let mut k = 1.0;
    while k * base < RATE / 2.0 {
        let w = TAU * k * base / RATE;
        let (mut a, mut b) = (0.0, 0.0);
        for (i, &y) in wave.iter().enumerate() {
            a += f64::from(y) * (w * i as f64).sin();
            b += f64::from(y) * (w * i as f64).cos();
        }
        harmonics += 2.0 * (a * a + b * b) / (n * n);
        k += 1.0;
    }
    (total - harmonics).max(0.0) / total
}

/// The same wave synced to `master` hertz with no band limit: the phase jumps to where each
/// wrap leaves it, and `shape` is read there.
fn naive(shape: &impl Wave, master: f64, step: f64, frames: usize) -> Vec<f32> {
    let master = master / RATE;
    let mut own = 0.0f64;
    (0..frames)
        .map(|n| {
            if n > 0 {
                let now = (master * n as f64).fract();
                own = if now < master {
                    // The master wrapped `now / master` of a sample ago.
                    now / master * step
                } else {
                    (own + step).fract()
                };
            }
            shape.value(own) as f32
        })
        .collect()
}

/// Every module, synced, keeps under 1.5% of the alias power of the same wave
/// synced with no band limit (rule 21), and the Additive under 3%. Before the
/// master's first wrap the module plays its free wave, which is not
/// periodic with the master, so the measure starts 480 samples in, past that
/// wrap, and runs one second.
#[test]
fn every_synced_module_has_far_less_aliasing_than_a_naive_one() {
    const SKIP: usize = 480;
    for (module, shape) in sync_modules() {
        let additive = matches!(shape, Played::Additive);
        // The Additive's 64 partials reach the band only at a low pitch: at
        // the usual master 7 of them play, and at 221 Hz 36 do.
        let masters: &[f64] = if additive { &[MASTER, 221.0] } else { &[MASTER] };
        for &master in masters {
            let hz = f64::from(pitch::to_hz(pitch::from_hz((master * RATIO) as f32)));
            let synced = still(module, master * RATIO, 1.0 + SKIP as f64 / RATE)
                .input(key(module, "sync"), Signal::phase(master));
            let played = render(module, &synced);
            let second = RATE as usize;
            let reference = naive(&shape.at(hz / RATE), master, hz / RATE, SKIP + second);
            let left = share_off(&played[SKIP..SKIP + second], master) / share_off(&reference[SKIP..], master);
            let most = if additive { 0.03 } else { 0.015 };
            assert!(
                left < most,
                "{} at {master} Hz: {:.1}% of the naive alias power left",
                module.name,
                left * 100.0
            );
        }
    }
}

/// The synced wave at a pitch that moves every sample, made at 32 points a
/// sample and filtered down by a long windowed sinc, so nothing above half
/// the rate folds. `steps[n]` is the phase step from sample `n` to the next.
fn fine(shape: &impl Wave, steps: &[f64]) -> Vec<f32> {
    const POINTS: usize = 32;
    const HALF: usize = 32;
    let (master, rate) = (MASTER as usize, RATE as usize);
    let (mut own, mut wave) = (0.0f64, Vec::with_capacity(steps.len() * POINTS));
    for (n, &step) in steps.iter().enumerate() {
        // The master wraps this many samples after sample `n`, in whole
        // numbers so a wrap right on a sample is not missed.
        let at = (rate - master * n % rate) as f64 / master as f64;
        for point in 0..POINTS {
            let t = point as f64 / POINTS as f64;
            let phase = if t < at { own + step * t } else { step * (t - at) };
            wave.push(shape.value(phase.fract()));
        }
        own = if at <= 1.0 {
            step * (1.0 - at)
        } else {
            (own + step).fract()
        };
    }
    let span = (HALF * POINTS) as isize;
    let taps: Vec<f64> = (-span..=span)
        .map(|i| {
            let x = i as f64 / POINTS as f64;
            let sinc = if i == 0 { 1.0 } else { (PI * x).sin() / (PI * x) };
            let window = (PI * x / (2.0 * HALF as f64)).cos().powi(2);
            sinc * window / POINTS as f64
        })
        .collect();
    (0..steps.len() as isize)
        .map(|n| {
            let middle = n * POINTS as isize;
            let sum: f64 = (-span..=span)
                .filter_map(|i| Some(taps[(i + span) as usize] * wave.get(usize::try_from(middle + i).ok()?)?))
                .sum();
            sum as f32
        })
        .collect()
}

/// With the pitch moving at audio rate under sync, each sample's piece of the
/// wave starts where the last one ended, so the moving pitch adds no false
/// tones of its own (rule 21). The master, the modulators, and the wave all
/// repeat 110 times a second, so whatever is not at a multiple of 110 Hz is
/// false. The pitch moves one octave each way. The limit is 5 dB over the same
/// wave made at 32 times the rate, as a pitch that holds for a sample makes
/// some such tones itself.
#[test]
fn a_moving_pitch_adds_no_false_tones_under_sync() {
    const SKIP: usize = 4_800;
    const BASE: f64 = 110.0;
    let frames = SKIP + RATE as usize;
    for modulator in [2_970.0, 6_050.0] {
        let moving = move |n: usize| {
            let wave = (TAU * modulator * n as f64 / RATE).sin() as f32;
            pitch::from_hz((MASTER * RATIO) as f32) + pitch::PER_OCTAVE * wave
        };
        let steps: Vec<f64> = (0..frames + 64)
            .map(|n| f64::from(pitch::to_hz(moving(n))) / RATE)
            .collect();
        for (module, shape) in sync_modules() {
            // The Additive's partials fade as its pitch moves, so no one
            // wave is a reference for it.
            if matches!(shape, Played::Additive) {
                continue;
            }
            let synced = harness(module, MASTER * RATIO, frames as f64 / RATE)
                .input(key(module, "pitch"), Signal::from_fn(moving))
                .input(key(module, "sync"), Signal::phase(MASTER));
            let played = render(module, &synced);
            let reference = fine(&shape.at(steps[0]), &steps);
            let over = share_off(&played[SKIP..], BASE) / share_off(&reference[SKIP..frames], BASE);
            let over = 10.0 * over.log10();
            assert!(
                over < 5.0,
                "{} at {modulator} Hz: {over:.1} dB over the reference",
                module.name
            );
        }
    }
}

/// The peak of the Additive's free wave with `partials` of its default
/// drawing at `balance`, far below the top of the band.
fn additive_peak(partials: usize, balance: f64) -> f32 {
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        partials,
        balance,
        ..Settings::DEFAULT
    });
    bank.advance(0.0);
    let wave = bank.partials();
    (0..10_000).fold(0.0_f64, |m, i| m.max(wave.at(f64::from(i) / 10_000.0).abs())) as f32
}

/// Synced, the Sine, the Triangle, and the Additive pass the peak of their
/// free wave only by the ripple that the filter leaves beside a restart
/// (rule 21).
#[test]
fn a_synced_wave_with_no_jump_passes_its_peak_only_by_the_ripple_of_a_restart() {
    for (module, shape) in sync_modules() {
        // Saw and Pulse ripple beside their own jumps too (rule 7).
        if matches!(shape, Played::Basic(Shape::Saw | Shape::Pulse { .. })) {
            continue;
        }
        let settings: &[(f32, f32)] = if matches!(shape, Played::Additive) {
            &[
                (1.0, 0.0),
                (2.0, 0.0),
                (4.0, -1.0),
                (4.0, 0.0),
                (16.0, -1.0),
                (16.0, 0.0),
                (64.0, 0.0),
            ]
        } else {
            &[(0.0, 0.0)]
        };
        for &(partials, balance) in settings {
            let free = match shape {
                Played::Basic(_) => 1.0,
                Played::Additive => additive_peak(partials as usize, f64::from(balance)),
            };
            for ratio in [1.3, 1.5, 2.25, 2.5, 2.7, 3.75, 7.25, 11.25] {
                for master in [55.0, 220.0, 1_100.0, 4_000.0] {
                    let mut synced =
                        still(module, master * ratio, 0.3).input(key(module, "sync"), Signal::phase(master));
                    if matches!(shape, Played::Additive) {
                        synced = synced
                            .param(param!(osc::ADDITIVE, "partials"), partials)
                            .param(param!(osc::ADDITIVE, "balance"), balance);
                    }
                    let peak = render(module, &synced).iter().fold(0.0f32, |m, y| m.max(y.abs()));
                    assert!(
                        peak < 1.1 * free,
                        "{} {partials} {balance}, {ratio} times {master} Hz: {peak}",
                        module.name
                    );
                }
            }
        }
    }
}

/// The first wrap after the cable comes in restarts only the filtered wave.
/// The usual wave plays on with no restart until it has faded out, so the
/// output leaves it by no more than the fade lets in (rule 21).
#[test]
fn the_first_wrap_puts_no_unfiltered_jump_in_the_output() {
    for (module, _) in sync_modules() {
        let free = render(module, &harness(module, 523.0, 0.02));
        let synced = harness(module, 523.0, 0.02).input(key(module, "sync"), Signal::phase(220.0));
        let played = render(module, &synced);
        let wrap = (RATE / 220.0).ceil() as usize;
        assert_eq!(played[..=wrap], free[..=wrap], "{}", module.name);
        for n in 1..32 {
            let left = (played[wrap + n] - free[wrap + n]).abs();
            let most = 2.4 * n as f32 / 32.0;
            assert!(left <= most, "{}: {left} at {n}, over {most}", module.name);
        }
    }
}

/// A cable that comes back while the synced wave still fades out adds no
/// step larger than the synced wave's own restarts.
#[test]
fn a_cable_back_within_the_fade_does_not_click() {
    let (frames, at) = (9_600, 4_000);
    for gap in [1, 7, 20, 31] {
        let mut parts = engine();
        let (master, sine) = sine_and_master(&mut parts);
        let (from, to) = (output!(phase::PHASE, "phase"), input!(osc::OSCILLATOR, "sync"));
        parts.controller.connect_ports(master, from, sine, to).unwrap();
        parts.controller.commit().unwrap();
        let mut played = render_changing(&mut parts, at + gap, at, 1, |parts| {
            let cable = parts.controller.input(sine, to).unwrap();
            parts.controller.disconnect(cable).unwrap();
        });
        played.extend(render_changing(&mut parts, frames, 0, 1, |parts| {
            parts.controller.connect_ports(master, from, sine, to).unwrap();
        }));
        let synced = largest_step(&played[at + 1_000..]);
        let across = largest_step(&played[at - 2..at + 1_000]);
        assert!(across <= synced * 1.05, "gap {gap}: {across} against {synced}");
    }
}

/// With one partial, the Additive synced is as clean as a Sine: this pins the
/// sync path itself.
#[test]
fn a_one_partial_additive_syncs_as_cleanly_as_sine() {
    const SKIP: usize = 480;
    let module = ADDITIVE;
    let hz = f64::from(pitch::to_hz(pitch::from_hz((MASTER * RATIO) as f32)));
    let synced = still(module, MASTER * RATIO, 1.0 + SKIP as f64 / RATE)
        .param(param!(osc::ADDITIVE, "partials"), 1.0)
        .input(key(module, "sync"), Signal::phase(MASTER));
    let played = render(module, &synced);
    let mut bank = Bank::new(RATE, 1);
    bank.set(Settings {
        partials: 1,
        ..Settings::DEFAULT
    });
    bank.advance(hz / RATE);
    let second = RATE as usize;
    let reference = naive(bank.partials(), MASTER, hz / RATE, SKIP + second);
    let left = alias_share(&played[SKIP..SKIP + second]) / alias_share(&reference[SKIP..]);
    assert!(left < 0.015, "{:.1}% of the naive alias power left", left * 100.0);
}

/// An engine with output safety off, so the output is what the patch plays.
fn engine() -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(RATE as f32)
    };
    create_engine(kudelma_modules::registry(), config)
}

/// The largest change from one sample to the next.
fn largest_step(signal: &[f32]) -> f32 {
    signal.windows(2).fold(0.0, |step, w| step.max((w[1] - w[0]).abs()))
}

/// A Sine 10 semitones above middle C to the audio output, and a master
/// Phase at middle C; returns both.
fn sine_and_master(parts: &mut EngineParts) -> (ModuleId, ModuleId) {
    let c = &mut parts.controller;
    let master = c.add_module(&phase::PHASE).unwrap();
    let sine = c.add_module(&osc::OSCILLATOR).unwrap();
    c.set(sine, param!(osc::OSCILLATOR, "tune"), 10.0).unwrap();
    let audio = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(
        sine,
        output!(osc::OSCILLATOR, "out"),
        audio,
        input!(io::AUDIO_OUT, "in"),
    )
    .unwrap();
    c.commit().unwrap();
    (master, sine)
}

/// Renders `frames` in blocks of `block`, making `change` just before `at`.
fn render_changing(
    parts: &mut EngineParts,
    frames: usize,
    at: usize,
    block: usize,
    change: impl FnOnce(&mut EngineParts),
) -> Vec<f32> {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    let mut run = |parts: &mut EngineParts, from: usize, to: usize| {
        let mut position = from;
        while position < to {
            let n = block.min(to - position);
            parts
                .engine
                .process(&mut left[position..position + n], &mut right[position..position + n]);
            position += n;
        }
    };
    run(parts, 0, at);
    change(parts);
    parts.controller.commit().unwrap();
    run(parts, at, frames);
    left
}

/// Patching `sync` mid-note makes no step larger than the synced wave's own
/// restarts, and pulling it makes none larger than twice the free wave's. A
/// phase input switches on the swap frame, with no cable fade (live patching,
/// rule 9), so the module's own fade between the free and the synced wave is
/// what is heard (oscillators.md, rule 21). The same at every block size.
#[test]
fn patching_and_pulling_sync_mid_note_does_not_click() {
    let (frames, at) = (9_600, 4_000);
    let mut renders = Vec::new();
    for block in [1, 77, 512] {
        let mut parts = engine();
        let (master, sine) = sine_and_master(&mut parts);
        let played = render_changing(&mut parts, frames, at, block, |parts| {
            parts
                .controller
                .connect_ports(
                    master,
                    output!(phase::PHASE, "phase"),
                    sine,
                    input!(osc::OSCILLATOR, "sync"),
                )
                .unwrap();
        });
        let free = largest_step(&played[..at]);
        let synced = largest_step(&played[at + 1_000..]);
        let across = largest_step(&played[at - 1..at + 1_000]);
        assert!(
            across <= synced.max(free) * 1.05,
            "block {block}: {across} against {synced}"
        );
        renders.push(played);
    }
    assert!(renders.windows(2).all(|w| w[0] == w[1]), "the same at every block size");

    let mut parts = engine();
    let (master, sine) = sine_and_master(&mut parts);
    parts
        .controller
        .connect_ports(
            master,
            output!(phase::PHASE, "phase"),
            sine,
            input!(osc::OSCILLATOR, "sync"),
        )
        .unwrap();
    parts.controller.commit().unwrap();
    let cable = parts.controller.input(sine, input!(osc::OSCILLATOR, "sync")).unwrap();
    let played = render_changing(&mut parts, frames, at, 64, |parts| {
        parts.controller.disconnect(cable).unwrap();
    });
    let free = largest_step(&played[at + 100..]);
    let across = largest_step(&played[at - 2..at + 100]);
    assert!(across <= 2.0 * free, "pull: {across} against a free step of {free}");
}

/// Patching and pulling `sync` on a saw changes between the two waves with a
/// short fade that does not depend on the block size, and the level never
/// dips as it does: over any 38 ms the loudness stays within 1 dB of the
/// quieter of the two waves.
#[test]
fn the_fade_in_and_out_of_sync_holds_the_level() {
    let saw_and_master = |parts: &mut EngineParts| {
        let c = &mut parts.controller;
        let master = c.add_module(&phase::PHASE).unwrap();
        let saw = c.add_module(&osc::OSCILLATOR).unwrap();
        c.set(saw, param!(osc::OSCILLATOR, "shape"), 2.0).unwrap(); // Saw
        c.set(saw, param!(osc::OSCILLATOR, "tune"), 10.0).unwrap();
        let audio = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(saw, output!(osc::OSCILLATOR, "out"), audio, input!(io::AUDIO_OUT, "in"))
            .unwrap();
        c.commit().unwrap();
        (master, saw)
    };
    let rms = |x: &[f32]| (x.iter().map(|&y| f64::from(y).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    let mut pulls = Vec::new();
    for block in [1, 77, 512] {
        let mut parts = engine();
        let (master, saw) = saw_and_master(&mut parts);
        let sync = input!(osc::OSCILLATOR, "sync");
        let plug = render_changing(&mut parts, 9_600, 4_800, block, |parts| {
            parts
                .controller
                .connect_ports(master, output!(phase::PHASE, "phase"), saw, sync)
                .unwrap();
        });
        let cable = parts.controller.input(saw, sync).unwrap();
        let pull = render_changing(&mut parts, 9_600, 4_800, block, |parts| {
            parts.controller.disconnect(cable).unwrap();
        });
        for (name, wave) in [("plug", &plug), ("pull", &pull)] {
            // 1,835 samples hold 10 cycles of middle C, and near 18 of the saw.
            let long = 1_835;
            let quieter = rms(&wave[2_000..2_000 + long]).min(rms(&wave[7_000..7_000 + long]));
            for from in (4_000..6_000).step_by(50) {
                let here = rms(&wave[from..from + long]);
                assert!(here > quieter * 0.9, "{name} at {from}: {here} against {quieter}");
            }
        }
        pulls.push((plug, pull));
    }
    assert!(pulls.windows(2).all(|w| w[0] == w[1]), "the same at every block size");
}
