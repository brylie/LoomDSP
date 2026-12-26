//! Acceptance tests of the Dynamics, EQ, and Crossover modules, through the
//! module API and the engine (`docs/design/dynamics-eq-crossover.md`). The
//! algorithms have their own tests against theory in `kudelma-dsp`.

use kudelma_core::{EngineConfig, ModuleDescriptor, ParamKey, ProbeKind, create_engine, input, output, param};
use kudelma_modules::{dynamics, dynamics::DYNAMICS, eq::EQ, filter::CROSSOVER, math, mix};
use kudelma_test::{Harness, Signal};

const RATE: f32 = 48_000.0;

/// A sine of this amplitude at about 382 Hz.
fn sine(amplitude: f32) -> Signal {
    Signal::from_fn(move |frame| amplitude * (frame as f32 * 0.05).sin())
}

/// The highest absolute value in the last `tail` samples.
fn peak(signal: &[f32], tail: usize) -> f32 {
    signal[signal.len() - tail..]
        .iter()
        .fold(0.0, |top, x| top.max(x.abs()))
}

/// A factor as dB.
fn db(factor: f32) -> f32 {
    20.0 * factor.log10()
}

/// Compress settles on the static curve, across thresholds and ratios.
#[test]
fn compression_settles_on_the_curve() {
    for (threshold, ratio, level) in [(-20.0f32, 4.0f32, -6.0f32), (-30.0, 2.0, -12.0), (-12.0, 20.0, 0.0)] {
        let render = Harness::new(&DYNAMICS)
            .seconds(1.0)
            .input(input!(DYNAMICS, "in"), sine(10.0f32.powf(level / 20.0)))
            .param(param!(DYNAMICS, "threshold"), threshold)
            .param(param!(DYNAMICS, "ratio"), ratio)
            .param(param!(DYNAMICS, "knee"), 0.0)
            .param(param!(DYNAMICS, "attack"), 0.000_1)
            .param(param!(DYNAMICS, "release"), 2.0)
            .render();
        let expected = threshold + (level - threshold) / ratio;
        let measured = db(peak(render.output(output!(DYNAMICS, "out")), 4_800));
        assert!(
            (measured - expected).abs() < 0.1,
            "{threshold} {ratio} {level}: {measured} against {expected}"
        );
    }
}

/// With Limit, no sample passes the threshold, at any block size.
#[test]
fn limit_holds_its_ceiling_at_any_block_size() {
    let harness = Harness::new(&DYNAMICS)
        .seconds(0.2)
        .input(input!(DYNAMICS, "in"), sine(8.0))
        .param(param!(DYNAMICS, "mode"), 1.0)
        .param(param!(DYNAMICS, "threshold"), -6.0);
    let ceiling = 10.0f32.powf(-6.0 / 20.0) * (1.0 + 1e-5);
    for block in [1, 77, 512] {
        let render = harness.render_with_block(block);
        let top = peak(
            render.output(output!(DYNAMICS, "out")),
            render.output(output!(DYNAMICS, "out")).len(),
        );
        assert!(top <= ceiling, "block {block}: {top} against {ceiling}");
    }
}

/// A cable on the sidechain sets the gain, and the input's own level does not.
#[test]
fn the_sidechain_sets_the_gain() {
    let render = Harness::new(&DYNAMICS)
        .seconds(0.5)
        .input(input!(DYNAMICS, "in"), sine(0.01))
        .input(
            input!(DYNAMICS, "sidechain"),
            Signal::from_fn(|frame| if frame < 12_000 { 0.0 } else { 1.0 }),
        )
        .param(param!(DYNAMICS, "mode"), 4.0)
        .param(param!(DYNAMICS, "threshold"), -20.0)
        .param(param!(DYNAMICS, "range"), 20.0)
        .param(param!(DYNAMICS, "attack"), 0.001)
        .param(param!(DYNAMICS, "release"), 0.01)
        .render();
    let gain = render.output(output!(DYNAMICS, "factor"));
    assert_eq!(gain[11_000], 1.0, "a quiet key leaves it alone");
    assert!((db(gain[gain.len() - 1]) - -20.0).abs() < 0.01, "a loud key ducks it");
}

/// An unconnected sidechain does not read as silence: the input sets the gain.
#[test]
fn with_no_sidechain_the_input_sets_the_gain() {
    let render = Harness::new(&DYNAMICS)
        .seconds(0.5)
        .input(input!(DYNAMICS, "in"), sine(1.0))
        .param(param!(DYNAMICS, "attack"), 0.001)
        .render();
    assert!(peak(render.output(output!(DYNAMICS, "factor")), 1) < 1.0);
}

/// With `make_up` at Match, a compressed signal comes back to the loudness of the input.
#[test]
fn level_match_restores_the_loudness() {
    let harness = |choice: f32| {
        Harness::new(&DYNAMICS)
            .seconds(4.0)
            .input(input!(DYNAMICS, "in"), sine(0.5))
            .param(param!(DYNAMICS, "threshold"), -30.0)
            .param(param!(DYNAMICS, "ratio"), 8.0)
            .param(param!(DYNAMICS, "make_up"), choice)
            .render()
    };
    let (plain, matched) = (harness(0.0), harness(2.0));
    let tail = 48_000;
    assert!(
        db(peak(plain.output(output!(DYNAMICS, "out")), tail) / 0.5) < -10.0,
        "it compresses"
    );
    let change = db(peak(matched.output(output!(DYNAMICS, "out")), tail) / 0.5);
    assert!(change.abs() < 0.5, "{change} dB from the input");
}

/// At a mix of 0, the output is the input, whatever the gain does.
#[test]
fn mix_of_zero_is_the_input() {
    let render = Harness::new(&DYNAMICS)
        .seconds(0.1)
        .input(input!(DYNAMICS, "in"), sine(0.9))
        .param(param!(DYNAMICS, "threshold"), -40.0)
        .param(param!(DYNAMICS, "mix"), 0.0)
        .render();
    for (frame, y) in render.output(output!(DYNAMICS, "out")).iter().enumerate() {
        assert_eq!(*y, 0.9 * (frame as f32 * 0.05).sin(), "frame {frame}");
    }
}

/// Bad input is 0 for its frame and the module recovers, in every module.
#[test]
fn every_module_recovers_from_bad_input() {
    for port in [
        input!(DYNAMICS, "in"),
        input!(DYNAMICS, "sidechain"),
        input!(EQ, "in"),
        input!(CROSSOVER, "in"),
    ] {
        Harness::new(port.descriptor())
            .seconds(0.1)
            .input(port, sine(0.5))
            .check_non_finite_recovery();
    }
}

/// A sine of 0.1, with a few huge samples at the start, as a feedback patch can
/// send: cables are never clipped (ADR-0007).
fn huge_then_sine(huge: f32) -> Signal {
    Signal::from_fn(move |frame| {
        if frame < 8 {
            if frame % 2 == 0 { huge } else { -huge }
        } else {
            0.1 * (frame as f32 * 0.05).sin()
        }
    })
}

/// Huge finite samples leave no bad state: the output stays finite, and comes
/// back to a normal level. Spec, rule 3 of all three modules.
#[test]
fn every_module_recovers_from_huge_samples() {
    let check = |name: String, render: &kudelma_test::Render, ports: &[kudelma_core::OutputKey], most: f32| {
        for port in ports {
            let out = render.output(*port);
            assert!(out.iter().all(|x| x.is_finite()), "{name} {port}: not finite");
            let top = peak(out, 4_800);
            assert!(top <= most, "{name} {port}: still {top}");
        }
    };
    for huge in [1e20, f32::MAX] {
        for mode in 0..5 {
            for detect in [0.0, 1.0] {
                for makeup in [0.0, 1.0, 2.0] {
                    let render = Harness::new(&DYNAMICS)
                        .seconds(4.0)
                        .input(input!(DYNAMICS, "in"), huge_then_sine(huge))
                        .param(param!(DYNAMICS, "mode"), mode as f32)
                        .param(param!(DYNAMICS, "detect"), detect)
                        .param(param!(DYNAMICS, "make_up"), makeup)
                        .render();
                    let name = format!("{huge} mode {mode} detect {detect} makeup {makeup}");
                    check(
                        name.clone(),
                        &render,
                        &[output!(DYNAMICS, "out"), output!(DYNAMICS, "factor")],
                        1.0,
                    );
                    // Quiet input, below the default threshold: it passes
                    // unless Expand or Gate has closed. Either way the gain is
                    // not stuck at nothing or at a bad value.
                    let gain = *render.output(output!(DYNAMICS, "factor")).last().unwrap();
                    assert!((0.0..=1.0).contains(&gain), "{name}: gain {gain}");
                }
            }
        }
        let eq = Harness::new(&EQ)
            .seconds(4.0)
            .input(input!(EQ, "in"), huge_then_sine(huge))
            .param(param!(EQ, "mid_gain"), 12.0)
            .param(param!(EQ, "low_cut"), 100.0)
            .render();
        check(format!("EQ {huge}"), &eq, &[output!(EQ, "out")], 1.0);
        let crossover = Harness::new(&CROSSOVER)
            .seconds(4.0)
            .input(input!(CROSSOVER, "in"), huge_then_sine(huge))
            .render();
        check(
            format!("Crossover {huge}"),
            &crossover,
            &[
                output!(CROSSOVER, "low"),
                output!(CROSSOVER, "mid"),
                output!(CROSSOVER, "high"),
            ],
            1.0,
        );
    }
}

/// The `hold` knob keeps a gate open for as long as it says, through the module.
#[test]
fn a_gate_stays_open_for_its_hold() {
    let open_for = |hold: f32| {
        let render = Harness::new(&DYNAMICS)
            .seconds(1.0)
            .param(param!(DYNAMICS, "mode"), 3.0)
            .param(param!(DYNAMICS, "threshold"), -20.0)
            .param(param!(DYNAMICS, "hold"), hold)
            .param(param!(DYNAMICS, "attack"), 0.000_1)
            .param(param!(DYNAMICS, "release"), 0.01)
            .input(
                input!(DYNAMICS, "in"),
                // Loud for 100 ms, then 40 dB under the threshold.
                Signal::from_fn(|frame| if frame < 4_800 { 0.5 } else { 0.001 }),
            )
            .render();
        let out = render.output(output!(DYNAMICS, "out"));
        // The first frame after the loud part where the gate has clearly begun to close.
        let closing = out[4_800..].iter().position(|x| *x < 0.000_9).expect("the gate closes");
        closing as f32 / RATE
    };
    for hold in [0.02f32, 0.25] {
        let measured = open_for(hold);
        assert!(
            (measured - hold).abs() < 0.002,
            "hold {hold}: stayed open for {measured}"
        );
    }
}

/// With every gain at 0 and both cuts off, the EQ leaves the input bit for bit.
#[test]
fn a_flat_eq_leaves_the_input_untouched() {
    let render = Harness::new(&EQ)
        .seconds(0.2)
        .input(input!(EQ, "in"), sine(0.7))
        .render();
    for (frame, y) in render.output(output!(EQ, "out")).iter().enumerate() {
        let x = 0.7 * (frame as f32 * 0.05).sin();
        if x != 0.0 {
            assert_eq!(y.to_bits(), x.to_bits(), "frame {frame}");
        }
    }
}

/// The magnitude EQ's face draws its curve from.
fn eq_magnitude() -> kudelma_core::Magnitude {
    let (_, face) = EQ.face().expect("EQ has a face");
    let kudelma_core::FaceDraw::ResponseCurve { magnitude, .. } = face.draws else {
        panic!("EQ's face computes its curve");
    };
    magnitude
}

/// The EQ's face curve agrees with what it measures.
#[test]
fn the_eq_curve_agrees_with_the_sound() {
    let magnitude = eq_magnitude();
    let values = settings(
        &EQ,
        &[
            (param!(EQ, "low_gain"), 6.0),
            (param!(EQ, "mid_gain"), -9.0),
            (param!(EQ, "mid_q"), 2.0),
            (param!(EQ, "low_slope"), 1.0),
            (param!(EQ, "low_cut"), 60.0),
        ],
    );
    for hz in [100.0f32, 300.0, 1_000.0, 3_000.0] {
        let step = std::f32::consts::TAU * hz / RATE;
        let mut harness = Harness::new(&EQ).seconds(1.0).input(
            input!(EQ, "in"),
            Signal::from_fn(move |f| 0.1 * (f as f32 * step).sin()),
        );
        for (key, value) in EQ.param_keys().zip(&values) {
            harness = harness.param(key, *value);
        }
        let render = harness.render();
        let measured = db(peak(render.output(output!(EQ, "out")), 24_000) / 0.1);
        let drawn = magnitude(&values, 0, hz, RATE);
        // A sine's peak between samples reads a little low.
        assert!(
            (measured - drawn).abs() < 0.2,
            "{hz} Hz: heard {measured}, drawn {drawn}"
        );
    }
}

/// Near the top of the range, the curve shows what the filter does at this
/// sample rate. An analogue curve would draw a bell at 16 kHz as 8 dB too high
/// at 20 kHz, at 44.1 kHz.
#[test]
fn the_eq_curve_agrees_with_the_sound_near_the_top_of_the_range() {
    let magnitude = eq_magnitude();
    let values = settings(
        &EQ,
        &[(param!(EQ, "mid_freq"), 16_000.0), (param!(EQ, "mid_gain"), 12.0)],
    );
    for rate in [44_100.0f32, 48_000.0, 96_000.0] {
        for hz in [8_000.0f32, 16_000.0, 20_000.0] {
            let step = std::f64::consts::TAU * f64::from(hz) / f64::from(rate);
            let render = Harness::new(&EQ)
                .sample_rate(rate)
                .seconds(1.0)
                .param(param!(EQ, "mid_freq"), 16_000.0)
                .param(param!(EQ, "mid_gain"), 12.0)
                .input(
                    input!(EQ, "in"),
                    Signal::from_fn(move |f| 0.1 * (f as f64 * step).sin() as f32),
                )
                .render();
            let tail = (rate / 2.0) as usize;
            let out = render.output(output!(EQ, "out"));
            let power: f32 = out[out.len() - tail..].iter().map(|x| x * x).sum::<f32>() / tail as f32;
            // A sine of amplitude 0.1 has a power of 0.005.
            let measured = 10.0 * (power / 0.005).log10();
            let drawn = magnitude(&values, 0, hz, rate);
            assert!(
                (measured - drawn).abs() < 0.2,
                "{rate} Hz, at {hz} Hz: heard {measured}, drawn {drawn}"
            );
        }
    }
}

/// The curve stays finite at a sample rate too low for its 20 kHz axis.
#[test]
fn the_eq_curve_stays_finite_at_a_low_sample_rate() {
    let magnitude = eq_magnitude();
    let values = settings(
        &EQ,
        &[
            (param!(EQ, "low_slope"), 2.0),
            (param!(EQ, "high_slope"), 2.0),
            (param!(EQ, "mid_gain"), 12.0),
            (param!(EQ, "high_gain"), 12.0),
        ],
    );
    for step in 0..=100 {
        let hz = 20.0 * 1_000.0f32.powf(step as f32 / 100.0);
        let db = magnitude(&values, 0, hz, 22_050.0);
        assert!(db.is_finite(), "at {hz} Hz: {db}");
    }
}

/// The Dynamics' transfer face agrees with the sound, in every mode: both
/// use one function. Duck's face draws the gain, not the level that
/// leaves, so its gain is compared.
#[test]
fn the_dynamics_curve_agrees_with_the_sound() {
    let Some((
        _,
        kudelma_core::FaceSpec {
            draws: kudelma_core::FaceDraw::Transfer(draw),
            ..
        },
    )) = DYNAMICS.face()
    else {
        panic!("Dynamics draws a transfer face");
    };
    let form = draw.form.level().expect("the level form");
    for (mode, level) in [(0.0f32, -6.0f32), (1.0, -3.0), (2.0, -30.0), (3.0, -30.0), (4.0, -3.0)] {
        // A slow release holds a compressor at the sine's peak. Expand, Gate,
        // and Duck sit at their range, so they can settle fast.
        let release = if mode < 2.0 { 2.0 } else { 0.01 };
        let values = settings(
            &DYNAMICS,
            &[
                (param!(DYNAMICS, "mode"), mode),
                (param!(DYNAMICS, "threshold"), -12.0),
                (param!(DYNAMICS, "ratio"), 3.0),
                (param!(DYNAMICS, "knee"), 4.0),
                (param!(DYNAMICS, "range"), 18.0),
                (param!(DYNAMICS, "attack"), 0.000_1),
                (param!(DYNAMICS, "release"), release),
            ],
        );
        let mut harness = Harness::new(&DYNAMICS).seconds(2.0).input(
            input!(DYNAMICS, "in"),
            Signal::from_fn(move |frame| 10.0f32.powf(level / 20.0) * (frame as f32 * 0.05).sin()),
        );
        for (key, value) in DYNAMICS.param_keys().zip(&values) {
            harness = harness.param(key, *value);
        }
        let render = harness.render();
        // Duck's curve is the gain it applies; every other mode's is the
        // level that leaves.
        let gain = db(peak(render.output(output!(DYNAMICS, "factor")), 4_800));
        let measured = if (form.gain)(&values) { gain } else { level + gain };
        let drawn = (draw.curve)(&values, level);
        assert!(
            (measured - drawn).abs() < 0.1,
            "mode {mode}: heard {measured}, drawn {drawn}"
        );
    }
}

/// The Crossover's outputs sum to a flat level, with two bands and with three.
#[test]
fn the_crossover_sums_flat() {
    for bands in [0.0, 1.0] {
        for hz in [50.0f32, 200.0, 1_000.0, 2_000.0, 10_000.0] {
            let step = std::f32::consts::TAU * hz / RATE;
            let render = Harness::new(&CROSSOVER)
                .seconds(1.0)
                .input(
                    input!(CROSSOVER, "in"),
                    Signal::from_fn(move |f| 0.5 * (f as f32 * step).sin()),
                )
                .param(param!(CROSSOVER, "bands"), bands)
                .render();
            let (low, mid, high) = (
                render.output(output!(CROSSOVER, "low")),
                render.output(output!(CROSSOVER, "mid")),
                render.output(output!(CROSSOVER, "high")),
            );
            let (mut sum, mut input) = (0.0f64, 0.0f64);
            for i in 24_000..48_000 {
                let y = low[i] + mid[i] + high[i];
                sum += f64::from(y * y);
                let x = 0.5 * (i as f32 * step).sin();
                input += f64::from(x * x);
            }
            let change = 10.0 * (sum / input).log10();
            assert!(change.abs() < 0.01, "{bands} bands at {hz} Hz: {change} dB");
        }
    }
}

/// With two bands, the mid output is silent.
#[test]
fn two_bands_silence_the_mid() {
    let render = Harness::new(&CROSSOVER)
        .seconds(0.1)
        .input(input!(CROSSOVER, "in"), sine(0.5))
        .param(param!(CROSSOVER, "bands"), 0.0)
        .render();
    assert!(render.output(output!(CROSSOVER, "mid")).iter().all(|&x| x == 0.0));
}

/// One gain for both sides: a loud left turns a quiet right down by the same
/// amount, through the real engine. This is why the ports are `Stereo`.
#[test]
fn a_loud_side_turns_both_sides_down() {
    for block in [1, 77, 512] {
        let config = EngineConfig {
            max_block: 512,
            ..EngineConfig::with_sample_rate(RATE)
        };
        let mut parts = create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;
        let left = c.add_module(&math::CONSTANT).unwrap();
        let right = c.add_module(&math::CONSTANT).unwrap();
        let join = c.add_module(&mix::JOIN).unwrap();
        let dynamics = c.add_module(&dynamics::DYNAMICS).unwrap();
        let split = c.add_module(&mix::SPLIT).unwrap();
        c.set(left, param!(math::CONSTANT, "value"), 1.0).unwrap();
        c.set(right, param!(math::CONSTANT, "value"), 0.01).unwrap();
        c.set(dynamics, param!(dynamics::DYNAMICS, "threshold"), -20.0).unwrap();
        c.set(dynamics, param!(dynamics::DYNAMICS, "knee"), 0.0).unwrap();
        c.set(dynamics, param!(dynamics::DYNAMICS, "attack"), 0.000_1).unwrap();
        c.connect_ports(left, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "left"))
            .unwrap();
        c.connect_ports(right, output!(math::CONSTANT, "out"), join, input!(mix::JOIN, "right"))
            .unwrap();
        c.connect_ports(
            join,
            output!(mix::JOIN, "out"),
            dynamics,
            input!(dynamics::DYNAMICS, "in"),
        )
        .unwrap();
        c.connect_ports(
            dynamics,
            output!(dynamics::DYNAMICS, "out"),
            split,
            input!(mix::SPLIT, "in"),
        )
        .unwrap();
        let left_out = c.output(split, output!(mix::SPLIT, "left")).unwrap();
        let right_out = c.output(split, output!(mix::SPLIT, "right")).unwrap();
        let left_probe = c.add_probe(left_out, ProbeKind::Scope).unwrap();
        let right_probe = c.add_probe(right_out, ProbeKind::Scope).unwrap();
        c.commit().unwrap();
        let (mut out_left, mut out_right) = (vec![0.0; block], vec![0.0; block]);
        let (mut last_left, mut last_right) = (0.0, 0.0);
        for _ in 0..RATE as usize / block {
            parts.engine.process(&mut out_left, &mut out_right);
            for chunk in parts.telemetry.scope() {
                let Some(&last) = chunk.samples().last() else {
                    continue;
                };
                if chunk.probe == left_probe {
                    last_left = last;
                } else if chunk.probe == right_probe {
                    last_right = last;
                }
            }
        }
        // 20 dB over at a ratio of 4 is 15 dB down.
        let expected = -15.0;
        assert!(
            (db(last_left) - expected).abs() < 0.1,
            "block {block}: left {}",
            db(last_left)
        );
        let right_gain = db(last_right / 0.01);
        assert!((right_gain - expected).abs() < 0.1, "block {block}: right {right_gain}");
    }
}

/// Every parameter value of `descriptor`, in descriptor order: its default,
/// or the value `changes` gives it.
fn settings(descriptor: &'static ModuleDescriptor, changes: &[(ParamKey, f32)]) -> Vec<f32> {
    descriptor
        .param_keys()
        .map(|key| {
            changes
                .iter()
                .find(|(changed, _)| *changed == key)
                .map_or(key.spec().default, |(_, value)| *value)
        })
        .collect()
}

/// Auto make-up in Compress brings a steady 0 dBFS input back to 0 dBFS,
/// within 0.1 dB, for several curves under the +24 dB cap, at block sizes 1,
/// 77, and 512. At -40 dB and 3:1 the curve takes 26.7 dB off, so the cap
/// leaves it 2.7 dB short. A constant input is the reference, because Peak
/// and RMS detection both read 1.0 as 0 dB.
#[test]
fn auto_makeup_restores_a_full_scale_input() {
    for (threshold, ratio, knee) in [
        (-18.0f32, 4.0f32, 6.0f32),
        (-30.0, 2.0, 0.0),
        (-12.0, 8.0, 12.0),
        (-6.0, 20.0, 0.0),
        (-40.0, 3.0, 6.0),
    ] {
        let reduction = (1.0 - 1.0 / ratio) * -threshold;
        let expected = (reduction.min(24.0) - reduction).min(0.0);
        for detect in [0.0, 1.0] {
            let render = Harness::new(&DYNAMICS)
                .seconds(1.0)
                .input(input!(DYNAMICS, "in"), Signal::constant(1.0))
                .param(param!(DYNAMICS, "threshold"), threshold)
                .param(param!(DYNAMICS, "ratio"), ratio)
                .param(param!(DYNAMICS, "knee"), knee)
                .param(param!(DYNAMICS, "detect"), detect)
                .param(param!(DYNAMICS, "make_up"), 1.0)
                .check_block_sizes();
            let settled = db(*render.output(output!(DYNAMICS, "out")).last().unwrap());
            assert!(
                (settled - expected).abs() < 0.1,
                "{threshold} dB, {ratio}:1, knee {knee}, detect {detect}: {settled} dB against {expected}"
            );
        }
    }
}

/// Auto make-up leaves the `factor` output as it is: it shows only the
/// reduction, as the meter does.
#[test]
fn auto_makeup_leaves_the_factor_alone() {
    let render = |choice: f32| {
        Harness::new(&DYNAMICS)
            .seconds(0.5)
            .input(input!(DYNAMICS, "in"), sine(0.8))
            .param(param!(DYNAMICS, "make_up"), choice)
            .render()
    };
    let (manual, made_up) = (render(0.0), render(1.0));
    assert_eq!(
        manual.output(output!(DYNAMICS, "factor")),
        made_up.output(output!(DYNAMICS, "factor"))
    );
    assert!(
        peak(made_up.output(output!(DYNAMICS, "out")), 4_800) > peak(manual.output(output!(DYNAMICS, "out")), 4_800)
    );
}

/// Outside Compress, Auto make-up does nothing: the output is the same as
/// Manual's, bit for bit.
#[test]
fn auto_makeup_is_compress_only() {
    for mode in 1..5 {
        let render = |choice: f32| {
            Harness::new(&DYNAMICS)
                .seconds(0.5)
                .input(input!(DYNAMICS, "in"), sine(0.8))
                .param(param!(DYNAMICS, "mode"), mode as f32)
                .param(param!(DYNAMICS, "threshold"), -30.0)
                .param(param!(DYNAMICS, "make_up"), choice)
                .render()
        };
        assert_eq!(
            render(0.0).output(output!(DYNAMICS, "out")),
            render(1.0).output(output!(DYNAMICS, "out")),
            "mode {mode}"
        );
    }
}

/// Switching `make_up` from Manual to Auto make-up while a tone plays glides
/// over about 5 ms instead of stepping: no sample-to-sample change in the
/// 20 ms after the switch is larger than the tone's own once it has settled.
/// The switch lands on a crest of the tone, where a step would be largest.
#[test]
fn switching_to_auto_makeup_does_not_step() {
    // The tone is at a crest where 0.05·frame is π/2 past a whole turn.
    let switch = 24_033;
    let render = Harness::new(&DYNAMICS)
        .seconds(1.0)
        .input(input!(DYNAMICS, "in"), sine(0.5))
        .param_at(switch as f64 / f64::from(RATE), param!(DYNAMICS, "make_up"), 1.0)
        .render();
    let out = render.output(output!(DYNAMICS, "out"));
    let largest_step = |from: usize, to: usize| {
        out[from..to]
            .windows(2)
            .fold(0.0f32, |top, pair| top.max((pair[1] - pair[0]).abs()))
    };
    let around = largest_step(switch - 10, switch + 960);
    let settled = largest_step(out.len() - 4_800, out.len());
    assert!(around <= 1.1 * settled, "{around} around the switch, {settled} settled");
}
