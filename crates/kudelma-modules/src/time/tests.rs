use super::*;
use kudelma_core::param;
use kudelma_core::testing::run;
use std::f32::consts::TAU;

/// Builds a `core.fx.simple-delay` instance settled at `time` seconds.
fn make_delay(sample_rate: f32, time: f32) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = DELAY.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate,
        max_block: 512,
    });
    m.set_param(0, time);
    m.reset();
    m
}

/// Builds a `core.fx.diffuser` instance settled at `time` seconds and `gain`.
fn make_allpass(sample_rate: f32, time: f32, gain: f32) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = ALLPASS.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate,
        max_block: 512,
    });
    m.set_param(0, time);
    m.set_param(1, gain);
    m.reset();
    m
}

/// Checks that an integer delay shifts an impulse by the exact number of samples.
#[test]
fn integer_delay_shifts_an_impulse_by_exact_samples() {
    let mut buf = delay::DelayLine::new(0.1, 1_000.0);
    for i in 0..32 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = buf.tick(x, 10.0);
        let expected = if i == 10 { 1.0 } else { 0.0 };
        assert_eq!(y, expected, "delay frame {i}");
    }

    // Through Module::process: use dyadic floats so (base_time + time_in) * sample_rate
    // is an exact integer (2.0 - 1.984375 = 1/64 s; at 640 Hz that is 10.0 samples).
    let mut delay = make_delay(640.0, 2.0);
    let mut input = [0.0f32; 32];
    input[0] = 1.0;
    let time_in = [-1.984_375f32; 32];
    let mut out = [0.0f32; 32];
    run(
        delay.as_mut(),
        640.0,
        &[&input, &time_in],
        &[true, true],
        &mut [&mut out],
        &[],
    );
    for (i, &sample) in out.iter().enumerate() {
        let expected = if i == 10 { 1.0 } else { 0.0 };
        assert_eq!(sample, expected, "module frame {i}");
    }
}

/// Checks that 4-point Catmull-Rom reproduces a ramp and sweeps smoothly at 192 kHz.
#[test]
fn fractional_catmull_rom_matches_the_cubic_formula_and_sweeps_smoothly_at_long_delays() {
    // On a linear ramp x[n] = n, Catmull-Rom reproduces the line exactly
    // once all four stencil points (k - 1 ..= k + 2) lie on the ramp.
    let mut buf = delay::DelayLine::new(0.1, 1_000.0);
    for n in 0..30 {
        let y = buf.tick(n as f32, 5.375);
        if n >= 8 {
            let expected = n as f32 - 5.375;
            assert!((y - expected).abs() < 1e-5, "frame {n}: got {y}, expected {expected}");
        }
    }

    // At 192 kHz near 2.0 s (384,000 samples), f32 has a step of 1/32
    // sample. Check that a fine f64 sweep of 0.001 samples per frame
    // changes the output on every frame rather than quantising into
    // 32-frame plateaus.
    let sample_rate = 192_000.0;
    let mut long_buf = delay::DelayLine::new(2.0, sample_rate);
    let base_delay = 380_000usize;
    for n in 0..base_delay + 10 {
        let _ = long_buf.tick((n as f32 * 0.1).sin(), base_delay as f64);
    }
    let mut prev = long_buf.tick(0.5, base_delay as f64);
    let mut changed = 0;
    for step in 1..=16 {
        let d = base_delay as f64 + step as f64 * 0.001;
        let next = long_buf.tick(0.5, d);
        if next != prev {
            changed += 1;
        }
        prev = next;
    }
    assert_eq!(changed, 16, "f64 delay position must advance every frame at 192 kHz");
}

/// Checks delay bounds clamping and NaN/infinity sanitisation on `time` and `in`.
#[test]
fn clamps_limits_and_sanitizes_nan_and_infinity_on_time_input() {
    // Delay line clamps to [1, max_samples]. At 1,000 Hz, 1 sample is a
    // 1-frame shift; NaN and negative times must clamp to 1 sample.
    let mut delay = make_delay(1_000.0, 0.0001);
    let input = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
    let time_in = [
        -10.0,
        f32::NAN,
        f32::NEG_INFINITY,
        0.0,
        f32::INFINITY,
        -1.0,
        f32::NAN,
        0.0,
    ];
    let mut out = [0.0; 8];
    run(
        delay.as_mut(),
        1_000.0,
        &[&input, &time_in],
        &[true, true],
        &mut [&mut out],
        &[],
    );
    assert!(out.iter().all(|x| x.is_finite()), "{out:?}");
    // Frame 0 writes 1.0; frame 1 (time = NaN -> 1 sample) reads frame 0's 1.0.
    assert_eq!(out[1], 1.0);
    assert_eq!(out[2], 2.0);
    assert_eq!(out[3], 3.0);

    // All-pass clamps to [2, max_samples]. With gain = 0 and negative/NaN
    // time inputs, the impulse comes out at frame 2, not frame 1.
    let mut allpass = make_allpass(1_000.0, 0.0001, 0.0);
    let impulse = [1.0, 0.0, 0.0, 0.0, 0.0];
    let extreme_time = [-5.0, f32::NAN, f32::NEG_INFINITY, -1.0, f32::INFINITY];
    let mut ap_out = [0.0; 5];
    run(
        allpass.as_mut(),
        1_000.0,
        &[&impulse, &extreme_time],
        &[true, true],
        &mut [&mut ap_out],
        &[],
    );
    assert!(ap_out.iter().all(|x| x.is_finite()), "{ap_out:?}");
    assert_eq!(ap_out[0], 0.0);
    assert_eq!(ap_out[1], 0.0);
    assert_eq!(ap_out[2], 1.0);

    // A single non-finite audio sample into Allpass must not poison the
    // feedback buffer; output remains finite and subsequent impulses still pass.
    let mut allpass = make_allpass(1_000.0, 0.005, 0.6);
    let mut bad_then_good = [0.0f32; 16];
    bad_then_good[0] = f32::NAN;
    bad_then_good[1] = f32::INFINITY;
    bad_then_good[4] = 1.0;
    let zero_time = [0.0f32; 16];
    let mut rec_out = [0.0f32; 16];
    run(
        allpass.as_mut(),
        1_000.0,
        &[&bad_then_good, &zero_time],
        &[true, false],
        &mut [&mut rec_out],
        &[],
    );
    assert!(rec_out.iter().all(|x| x.is_finite()), "{rec_out:?}");
    assert!(
        (rec_out[9] - 0.64).abs() < 1e-4,
        "impulse after NaN recovers: {}",
        rec_out[9]
    );
}

/// Checks that `core.fx.diffuser` with `gain = 0` equals `core.fx.simple-delay` for the same delay in samples.
#[test]
fn allpass_with_zero_gain_equals_delay_line_for_same_delay_in_samples() {
    // 1. Step level: identical `delay_samples >= 2.0`, including fractional
    // sweeps, -0.0, and quiet 1e-25 inputs below the 1e-20 feedback flush.
    let mut delay_buf = delay::DelayLine::new(0.2, 48_000.0);
    let mut ap_buf = delay::Allpass::new(0.2, 48_000.0);
    for i in 0..500 {
        let x = match i {
            0 => -0.0,
            1..=20 => 1e-25 * (i as f32),
            _ => (i as f32 * 0.13).sin(),
        };
        let d = 2.0 + 50.0 * (1.0 + (i as f64 * 0.03).sin());
        let y_delay = delay_buf.tick(x, d);
        let y_ap = ap_buf.tick(x, d, 0.0);
        assert_eq!(y_ap, y_delay, "frame {i} at d = {d}");
    }

    // 2. Module level: with both knobs at their minimum (0.0001 s, where
    // normalize == 0.0 and denormalize(0.0) == 0.0001 on both descriptors)
    // and the delay driven by the `time` input port.
    let mut delay = make_delay(48_000.0, 0.0001);
    let mut allpass = make_allpass(48_000.0, 0.0001, 0.0);
    let input: Vec<f32> = (0..256)
        .map(|i| if i < 16 { 1e-25 } else { (i as f32 * 0.07).cos() })
        .collect();
    let time_in: Vec<f32> = (0..256).map(|i| 0.005 + 0.001 * (i as f32 * 0.05).sin()).collect();
    let mut out_delay = vec![0.0; 256];
    let mut out_ap = vec![0.0; 256];
    run(
        delay.as_mut(),
        48_000.0,
        &[&input, &time_in],
        &[true, true],
        &mut [&mut out_delay],
        &[],
    );
    run(
        allpass.as_mut(),
        48_000.0,
        &[&input, &time_in],
        &[true, true],
        &mut [&mut out_ap],
        &[],
    );
    assert_eq!(out_ap, out_delay);
}

/// Checks the Schroeder all-pass impulse response and flat steady-state magnitude across frequencies.
#[test]
fn allpass_has_expected_impulse_response_and_flat_steady_state_magnitude() {
    // Impulse at D = 5 samples (0.005 s at 1,000 Hz) and g = 0.6:
    // y[0] = -g = -0.6
    // y[5] = 1 - g^2 = 0.64
    // y[10] = (1 - g^2) * g = 0.384
    // y[15] = (1 - g^2) * g^2 = 0.2304
    let g = 0.6f32;
    let mut ap = make_allpass(1_000.0, 0.0001, g);
    let mut impulse = [0.0f32; 20];
    impulse[0] = 1.0;
    let time_in = [0.0049f32; 20];
    let mut out = [0.0f32; 20];
    run(
        ap.as_mut(),
        1_000.0,
        &[&impulse, &time_in],
        &[true, true],
        &mut [&mut out],
        &[],
    );
    assert!((out[0] - (-g)).abs() < 1e-6, "y[0] = {}", out[0]);
    assert!((out[5] - (1.0 - g * g)).abs() < 1e-6, "y[5] = {}", out[5]);
    assert!((out[10] - (1.0 - g * g) * g).abs() < 1e-6, "y[10] = {}", out[10]);
    assert!((out[15] - (1.0 - g * g) * g * g).abs() < 1e-6, "y[15] = {}", out[15]);

    // Steady-state flat magnitude response: with an integer sample delay
    // (D = 12 samples at 48 kHz: 0.0001 s knob + 0.00015 s input = 0.00025 s)
    // and g = 0.6, let each sine tone settle for 400 echo periods (4,800
    // frames) and measure RMS over the next 4,800 frames (an exact whole
    // number of cycles for every test frequency). Relative RMS error must
    // be within 1e-4.
    let sample_rate = 48_000.0;
    let frames = 9_600;
    let settle = 4_800;
    let time_in = vec![0.00015f32; frames];
    for freq in [110.0f32, 440.0, 1_760.0, 7_040.0] {
        let mut ap = make_allpass(sample_rate, 0.0001, 0.6);
        let input: Vec<f32> = (0..frames)
            .map(|n| (TAU * freq * n as f32 / sample_rate).sin())
            .collect();
        let mut out = vec![0.0f32; frames];
        run(
            ap.as_mut(),
            sample_rate,
            &[&input, &time_in],
            &[true, true],
            &mut [&mut out],
            &[],
        );
        let rms = |s: &[f32]| (s.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>() / s.len() as f64).sqrt();
        let in_rms = rms(&input[settle..]);
        let out_rms = rms(&out[settle..]);
        let rel_err = ((out_rms - in_rms) / in_rms).abs();
        assert!(
            rel_err < 1e-4,
            "{freq} Hz: in_rms = {in_rms}, out_rms = {out_rms}, rel_err = {rel_err}"
        );
    }
}

/// Checks that `reset` zeroes buffered echoes and settles parameter smoothers on both modules.
#[test]
fn reset_clears_buffered_echoes_and_settles_smoothers() {
    let mut delay = make_delay(1_000.0, 0.01);
    let loud = [1.0f32; 32];
    let zero = [0.0f32; 32];
    let mut out = [0.0f32; 32];
    run(
        delay.as_mut(),
        1_000.0,
        &[&loud, &zero],
        &[true, false],
        &mut [&mut out],
        &[],
    );
    assert!(out.iter().any(|&x| x != 0.0));
    delay.set_param(0, 0.05);
    assert!(delay.param_glide(0).is_some());
    delay.reset();
    assert!(delay.param_glide(0).is_none());
    run(
        delay.as_mut(),
        1_000.0,
        &[&zero, &zero],
        &[true, false],
        &mut [&mut out],
        &[],
    );
    assert!(out.iter().all(|&x| x == 0.0), "{out:?}");

    let mut allpass = make_allpass(1_000.0, 0.01, 0.7);
    run(
        allpass.as_mut(),
        1_000.0,
        &[&loud, &zero],
        &[true, false],
        &mut [&mut out],
        &[],
    );
    allpass.set_param(0, 0.02);
    allpass.set_param(1, -0.5);
    allpass.reset();
    assert!(allpass.param_glide(0).is_none());
    assert!(allpass.param_glide(1).is_none());
    run(
        allpass.as_mut(),
        1_000.0,
        &[&zero, &zero],
        &[true, false],
        &mut [&mut out],
        &[],
    );
    assert!(out.iter().all(|&x| x == 0.0), "{out:?}");
}

/// Checks that `core.fx.simple-delay` and `core.fx.diffuser` stay finite and bounded under
/// audio-rate `time` modulation (both via the `time` input port and via parameter
/// modulation) at extreme feedback gains (`±0.95`), and that the all-pass tail decays
/// after the input stops.
#[test]
fn delay_and_allpass_stay_bounded_under_audio_rate_time_modulation() {
    let sample_rate = 48_000.0;
    let active_frames = 24_000;
    let tail_frames = 24_000;
    let total_frames = active_frames + tail_frames;

    // Multi-tone + deterministic pseudo-noise excitation bounded to [-1.0, 1.0],
    // followed by silence so we can verify tail decay under ongoing audio-rate modulation.
    let mut seed = 0x1234_5678u32;
    let mut next_noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    let input: Vec<f32> = (0..total_frames)
        .map(|n| {
            if n < active_frames {
                let t = n as f32 / sample_rate;
                let tones = 0.5 * (TAU * 220.0 * t).sin() + 0.3 * (TAU * 1_760.0 * t).cos();
                (tones + 0.2 * next_noise()).clamp(-1.0, 1.0)
            } else {
                0.0
            }
        })
        .collect();

    // Audio-rate `time` input combining 137 Hz, 1,100 Hz, and 6,000 Hz modulation
    // plus fast deterministic jitter around a 5 ms base delay.
    let time_in: Vec<f32> = (0..total_frames)
        .map(|n| {
            let t = n as f32 / sample_rate;
            0.002 * (TAU * 137.0 * t).sin()
                + 0.0008 * (TAU * 1_100.0 * t).cos()
                + 0.0002 * (TAU * 6_000.0 * t).sin()
                + 0.0001 * next_noise()
        })
        .collect();

    // 1. Delay line: Catmull-Rom L1 weight sum is 1 + t*(1 - t) <= 1.25, so for
    // any input in [-1.0, 1.0] and any delay trajectory, |y[n]| <= 1.25.
    let mut delay = make_delay(sample_rate, 0.005);
    let mut delay_out = vec![0.0f32; total_frames];
    run(
        delay.as_mut(),
        sample_rate,
        &[&input, &time_in],
        &[true, true],
        &mut [&mut delay_out],
        &[],
    );
    assert!(delay_out.iter().all(|x| x.is_finite()));
    let delay_peak = delay_out.iter().fold(0.0f32, |acc, &x| acc.max(x.abs()));
    assert!(
        delay_peak <= 1.25 + 1e-5,
        "delay output exceeded Catmull-Rom L1 bound: {delay_peak}"
    );

    // 2. All-pass at extreme positive and negative gains (±0.95) under audio-rate
    // time modulation: outputs stay finite and bounded, and the tail decays once
    // the input stops.
    for gain in [0.95f32, -0.95f32] {
        let mut ap = make_allpass(sample_rate, 0.005, gain);
        let mut ap_out = vec![0.0f32; total_frames];
        run(
            ap.as_mut(),
            sample_rate,
            &[&input, &time_in],
            &[true, true],
            &mut [&mut ap_out],
            &[],
        );
        assert!(
            ap_out.iter().all(|x| x.is_finite()),
            "non-finite sample for gain {gain}"
        );
        let peak = ap_out.iter().fold(0.0f32, |acc, &x| acc.max(x.abs()));
        assert!(peak < 10.0, "allpass peak grew excessively for gain {gain}: {peak}");
        let active_rms = (ap_out[..active_frames]
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum::<f64>()
            / active_frames as f64)
            .sqrt();
        let late_tail_rms = (ap_out[total_frames - 4_800..]
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum::<f64>()
            / 4_800.0)
            .sqrt();
        assert!(
            late_tail_rms < active_rms * 0.05,
            "allpass tail did not decay for gain {gain}: active_rms = {active_rms}, late_tail_rms = {late_tail_rms}"
        );
    }

    // 3. Audio-rate sinusoidal and square-wave `time` modulation across frequencies
    // (including deep sweeps that hit the 2-sample minimum clamp) at gain = ±0.95.
    for mod_freq in [50.0f32, 440.0, 2_400.0, 9_600.0] {
        let sweep_time: Vec<f32> = (0..total_frames)
            .map(|n| {
                let phase = TAU * mod_freq * n as f32 / sample_rate;
                // Sweeps below -0.005 s to exercise the 2-sample minimum clamp at audio rate.
                0.006 * phase.sin() + 0.001 * if phase.cos() >= 0.0 { 1.0 } else { -1.0 }
            })
            .collect();
        for gain in [0.95f32, -0.95f32] {
            let mut ap = make_allpass(sample_rate, 0.005, gain);
            let mut ap_out = vec![0.0f32; total_frames];
            run(
                ap.as_mut(),
                sample_rate,
                &[&input, &sweep_time],
                &[true, true],
                &mut [&mut ap_out],
                &[],
            );
            assert!(ap_out.iter().all(|x| x.is_finite()));
            let peak = ap_out.iter().fold(0.0f32, |acc, &x| acc.max(x.abs()));
            assert!(
                peak < 15.0,
                "allpass peak unbounded at mod_freq = {mod_freq} Hz, gain = {gain}: {peak}"
            );
            let tail_peak = ap_out[total_frames - 2_400..]
                .iter()
                .fold(0.0f32, |acc, &x| acc.max(x.abs()));
            assert!(
                tail_peak < 0.05,
                "allpass tail did not decay at mod_freq = {mod_freq} Hz, gain = {gain}: {tail_peak}"
            );
        }
    }

    // 4. Fractional delays t in {0.1, 0.25, 0.5, 0.75, 0.9} at maximum gain (0.95):
    // because |F_t(e^{jw})| <= 1 for all frequencies, the steady-state output RMS
    // never exceeds the input RMS.
    let frames = 9_600;
    let settle = 4_800;
    for frac in [0.1f32, 0.25, 0.5, 0.75, 0.9] {
        // Base knob = 0.0001 s (4.8 samples at 48 kHz); choose time_in so total
        // delay is 12 + frac samples.
        let target_samples = 12.0 + frac;
        let time_in_val = (target_samples / sample_rate) - 0.0001;
        let time_in = vec![time_in_val; frames];
        for freq in [220.0f32, 1_760.0, 7_040.0, 14_080.0] {
            let mut ap = make_allpass(sample_rate, 0.0001, 0.95);
            let tone: Vec<f32> = (0..frames)
                .map(|n| (TAU * freq * n as f32 / sample_rate).sin())
                .collect();
            let mut out = vec![0.0f32; frames];
            run(
                ap.as_mut(),
                sample_rate,
                &[&tone, &time_in],
                &[true, true],
                &mut [&mut out],
                &[],
            );
            let rms = |s: &[f32]| (s.iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>() / s.len() as f64).sqrt();
            let in_rms = rms(&tone[settle..]);
            let out_rms = rms(&out[settle..]);
            assert!(
                out_rms <= in_rms * (1.0 + 1e-4),
                "fractional delay t = {frac} at {freq} Hz amplified steady-state tone: in_rms = {in_rms}, out_rms = {out_rms}"
            );
        }
    }
}

/// The time a module reads at after `time_in`, run in blocks of `block`:
/// its `time_now`.
fn time_now_after(module: &mut dyn Module, time_in: &[f32], block: usize) -> f32 {
    let silence = vec![0.0; time_in.len()];
    let mut out = vec![0.0; block];
    for (input, time) in silence.chunks(block).zip(time_in.chunks(block)) {
        let frames = input.len();
        run(
            module,
            48_000.0,
            &[input, time],
            &[true, true],
            &mut [&mut out[..frames]],
            &[],
        );
    }
    let mut values = [0.0; 1];
    module.displays(&mut values);
    values[0]
}

/// The Simple Delay's and the Diffuser's `time_now` is the knob plus the
/// Time input, clamped as the line reads, and the same at block sizes 1,
/// 77, and 512 (module-faces.md, The taps face; delay.md).
#[test]
fn time_now_is_the_time_read_at_any_block_size() {
    // A sweep of the Time input that ends 50 ms above the knob.
    let sweep: Vec<f32> = (0..1_200).map(|i| i as f32 / 1_199.0 * 0.05).collect();
    let past_the_end = vec![10.0; 600];
    let below_the_floor = vec![-10.0; 600];
    // The longest each line reads, as the line itself says.
    let line_most = delay::DelayLine::new(2.0, 48_000.0).tick_samples(f64::INFINITY);
    let allpass_most = delay::Allpass::new(0.2, 48_000.0).tick_samples(f64::INFINITY);
    for (name, make, knob, most, floor) in [
        (
            "Simple Delay",
            (|time| make_delay(48_000.0, time)) as fn(f32) -> Box<dyn Module>,
            0.2,
            (line_most / 48_000.0) as f32,
            1.0,
        ),
        (
            "Diffuser",
            |time| make_allpass(48_000.0, time, 0.5),
            0.01,
            (allpass_most / 48_000.0) as f32,
            2.0,
        ),
    ] {
        // A knob away from its default shows before any frame: `reset`,
        // which follows a new module's first values, sets `time_now`.
        let fresh = make(knob * 0.5);
        let mut values = [0.0; 1];
        fresh.displays(&mut values);
        assert_eq!(values[0], knob * 0.5, "{name}: the knob before any frame");
        for (time_in, want) in [
            (&sweep, knob + 0.05),
            (&past_the_end, most),
            (&below_the_floor, floor / 48_000.0),
        ] {
            let times: Vec<f32> = [1, 77, 512]
                .into_iter()
                .map(|block| time_now_after(make(knob).as_mut(), time_in, block))
                .collect();
            assert_eq!(times, [times[0]; 3], "{name}: the same at every block size");
            assert!((times[0] - want).abs() < 1e-6, "{name}: {} for {want}", times[0]);
        }
    }
}

/// The Simple Delay's and the Diffuser's `time_now` have words in the one
/// format for seconds, so a sub-patch surface that exposes it shows a
/// readout, as delay.md says, not a light.
#[test]
fn a_lines_time_now_reads_in_the_one_format() {
    for d in [&DELAY, &ALLPASS] {
        let spec = &d.displays[0];
        assert_eq!(spec.name, "time_now");
        let text = spec.text.expect("its words");
        let params: Vec<f32> = d.params.iter().map(|p| p.default).collect();
        let read = kudelma_core::PanelRead {
            data: &[],
            displays: &[0.2],
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        };
        assert_eq!(text(&read), "200 ms", "{}", d.id);
    }
}

/// The sample rate of the Quality tests.
const QUALITY_RATE: f32 = 48_000.0;

/// Seeded white noise, `frames` long.
fn white_noise(frames: usize) -> Vec<f32> {
    let mut seed = 0x9e37_79b9_u32;
    (0..frames)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
        })
        .collect()
}

/// Plays `input` through `module` in blocks of `block` frames, with `time`
/// on the Time input, setting Quality to each `(frame, choice)` of
/// `changes` at the start of that frame.
fn play_quality(
    module: &mut dyn Module,
    quality: usize,
    input: &[f32],
    time: f32,
    changes: &[(usize, f32)],
    block: usize,
) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    let time_in = vec![time; input.len()];
    let mut start = 0;
    while start < input.len() {
        for &(frame, choice) in changes {
            if frame == start {
                module.set_param(quality, choice);
            }
        }
        // Stop each block at the next change, so it lands on its frame.
        let next = changes.iter().map(|&(f, _)| f).filter(|&f| f > start).min();
        let end = (start + block).min(input.len()).min(next.unwrap_or(usize::MAX));
        run(
            module,
            QUALITY_RATE,
            &[&input[start..end], &time_in[start..end]],
            &[true, true],
            &mut [&mut out[start..end]],
            &[],
        );
        start = end;
    }
    out
}

/// The largest step between neighbouring samples of `out` over `frames`.
fn largest_step(out: &[f32], frames: std::ops::Range<usize>) -> f32 {
    frames.map(|i| (out[i] - out[i - 1]).abs()).fold(0.0, f32::max)
}

/// The frame the Quality tests change Quality on, and the fade's length in
/// frames: 5 ms.
const SWITCH: usize = 1_000;
/// 5 ms at [`QUALITY_RATE`].
const FADE: usize = 240;

/// The largest step a linear crossfade from `from` to `to` over [`FADE`]
/// frames can take over `frames`: the largest step either read takes
/// there, plus the most the mix can add in one frame, the largest gap
/// between the two reads divided by the fade's length. It holds by
/// construction for the Simple Delay, whose output is the mix of the two
/// reads. In the Diffuser the blended read feeds the loop, so there it is
/// an observed bound.
fn crossfade_step_bound(from: &[f32], to: &[f32], frames: std::ops::Range<usize>) -> f32 {
    let gap = frames.clone().map(|i| (to[i] - from[i]).abs()).fold(0.0, f32::max);
    largest_step(from, frames.clone()).max(largest_step(to, frames)) + gap / FADE as f32
}

/// Switching Quality crossfades the two reads over 5 ms with linear gains,
/// on white noise at a fractional delay: the first frame is still the
/// Standard read, each frame of the fade is the straight line between the
/// two reads, and after it the line plays High. The output is the same at
/// block sizes 1, 77, and 512, and no step across the switch is larger than
/// the largest step either read takes there.
#[test]
fn a_quality_change_crossfades_the_delay_lines_reads() {
    let input = white_noise(2_000);
    // The knob at its shortest, 0.1 ms; the Time input adds the rest, so
    // the line reads 10.37 samples back.
    let time = 10.37 / QUALITY_RATE - 0.000_1;
    let quality = Delay::QUALITY;
    let render = |changes: &[(usize, f32)], block| {
        let mut m = make_delay(QUALITY_RATE, 0.000_1);
        play_quality(m.as_mut(), quality, &input, time, changes, block)
    };
    let standard = render(&[], 512);
    let high = render(&[(0, 1.0)], 512);
    let switched = render(&[(SWITCH, 1.0)], 512);
    for block in [1, 77] {
        assert_eq!(render(&[(SWITCH, 1.0)], block), switched, "block {block}");
    }
    assert_eq!(switched[..=SWITCH], standard[..=SWITCH]);
    for n in SWITCH..SWITCH + FADE {
        let mix = (n - SWITCH) as f32 / FADE as f32;
        let want = standard[n] + mix * (high[n] - standard[n]);
        assert!((switched[n] - want).abs() < 1e-5, "frame {n}");
    }
    assert_eq!(switched[SWITCH + FADE..], high[SWITCH + FADE..]);
    assert_ne!(standard[SWITCH + FADE..], high[SWITCH + FADE..], "High reads otherwise");
    let region = SWITCH - 10..SWITCH + FADE + 10;
    let bound = crossfade_step_bound(&standard, &high, region.clone());
    assert!(largest_step(&switched, region) <= bound);
}

/// A change back during a fade turns it round where it is, so the output
/// never jumps: halfway to High, a change back to Standard fades back over
/// the same distance, and then the line plays Standard again.
#[test]
fn a_quality_change_back_turns_the_fade_round() {
    let input = white_noise(2_000);
    let time = 10.37 / QUALITY_RATE - 0.000_1;
    let back = SWITCH + 100;
    let mut m = make_delay(QUALITY_RATE, 0.000_1);
    let turned = play_quality(
        m.as_mut(),
        Delay::QUALITY,
        &input,
        time,
        &[(SWITCH, 1.0), (back, 0.0)],
        64,
    );
    let mut m = make_delay(QUALITY_RATE, 0.000_1);
    let standard = play_quality(m.as_mut(), Delay::QUALITY, &input, time, &[], 64);
    let mut m = make_delay(QUALITY_RATE, 0.000_1);
    let high = play_quality(m.as_mut(), Delay::QUALITY, &input, time, &[(0, 1.0)], 64);
    // The mix climbs to 100/240, then falls back by the same steps.
    for n in back..back + 100 {
        let mix = (100 - (n - back)) as f32 / FADE as f32;
        let want = standard[n] + mix * (high[n] - standard[n]);
        assert!((turned[n] - want).abs() < 1e-5, "frame {n}");
    }
    assert_eq!(turned[back + 100..], standard[back + 100..]);
}

/// At the shortest delay both levels read alike, as High falls back to
/// Catmull-Rom there, so a Quality change changes nothing: Quality never
/// changes the time, only the colour.
#[test]
fn at_the_shortest_delay_quality_changes_nothing() {
    let input = white_noise(1_500);
    // Far below the shortest time: the line clamps it.
    let time = -1.0;
    let mut m = make_delay(QUALITY_RATE, 0.000_1);
    let standard = play_quality(m.as_mut(), Delay::QUALITY, &input, time, &[], 64);
    let mut m = make_delay(QUALITY_RATE, 0.000_1);
    let switched = play_quality(m.as_mut(), Delay::QUALITY, &input, time, &[(SWITCH, 1.0)], 64);
    assert_eq!(switched, standard);
    let mut m = make_allpass(QUALITY_RATE, 0.000_1, 0.5);
    let standard = play_quality(m.as_mut(), Allpass::QUALITY, &input, time, &[], 64);
    let mut m = make_allpass(QUALITY_RATE, 0.000_1, 0.5);
    let switched = play_quality(m.as_mut(), Allpass::QUALITY, &input, time, &[(SWITCH, 1.0)], 64);
    assert_eq!(switched, standard);
}

/// The All-pass crossfades too: the first frame after a change is the
/// Standard read, no step across the switch is more than 5% larger than
/// the crossfade bound of the two levels there (an observed bound, as the
/// blended read feeds the loop), and it never gains: its output stays
/// within the size a level-1 noise can reach through an all-pass of gain
/// 0.5, as at either level alone. The output is the same at block sizes 1,
/// 77, and 512.
#[test]
fn a_quality_change_crossfades_the_allpass() {
    let input = white_noise(2_000);
    let time = 10.37 / QUALITY_RATE - 0.000_1;
    let render = |changes: &[(usize, f32)], block| {
        let mut m = make_allpass(QUALITY_RATE, 0.000_1, 0.5);
        play_quality(m.as_mut(), Allpass::QUALITY, &input, time, changes, block)
    };
    let standard = render(&[], 512);
    let high = render(&[(0, 1.0)], 512);
    let switched = render(&[(SWITCH, 1.0)], 512);
    for block in [1, 77] {
        assert_eq!(render(&[(SWITCH, 1.0)], block), switched, "block {block}");
    }
    assert_eq!(switched[..=SWITCH], standard[..=SWITCH]);
    assert_ne!(switched[SWITCH + FADE..], standard[SWITCH + FADE..]);
    let region = SWITCH - 10..SWITCH + FADE + 10;
    // Observed, not by construction: the blended read feeds the loop, so
    // the output is not the mix of the two levels' outputs. The margin is
    // the peak check's.
    let bound = crossfade_step_bound(&standard, &high, region.clone()) * 1.05;
    assert!(largest_step(&switched, region) <= bound);
    let peak = |out: &[f32]| out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    assert!(peak(&switched) <= peak(&standard).max(peak(&high)) * 1.05);
}

/// Quality is a select list in the same place on both panels, right under
/// the face and above the knobs, with the same choices, Standard by
/// default, and it takes no modulation (dsp-algorithms.md, Quality).
#[test]
fn quality_is_the_same_setting_on_both_lines() {
    for key in [param!(DELAY, "quality"), param!(ALLPASS, "quality")] {
        let (descriptor, index) = (key.descriptor(), key.index());
        let spec = &descriptor.params[index];
        assert_eq!(spec.options.choices, ["Standard", "High"]);
        assert_eq!(spec.default, 0.0);
        assert!(!spec.takes_modulation(), "{}", descriptor.id);
        let widget = descriptor.panel.widgets.iter().find(|w| w.binds("quality")).unwrap();
        assert_eq!(widget.kind, kudelma_core::WidgetKind::Select);
        assert_eq!(widget.x, 2, "{}", descriptor.id);
        let face = descriptor
            .panel
            .widgets
            .iter()
            .find(|w| matches!(w.kind, kudelma_core::WidgetKind::Face { .. }))
            .unwrap();
        assert_eq!(widget.y, face.y + descriptor.widget_size(face).1, "{}", descriptor.id);
    }
}

/// Setting the same Quality again during a fade changes nothing: the fade
/// runs on to its end as if the second change never came.
#[test]
fn a_repeated_quality_value_changes_nothing() {
    let input = white_noise(2_000);
    let time = 10.37 / QUALITY_RATE - 0.000_1;
    let render = |changes: &[(usize, f32)]| {
        let mut m = make_delay(QUALITY_RATE, 0.000_1);
        play_quality(m.as_mut(), Delay::QUALITY, &input, time, changes, 64)
    };
    let once = render(&[(SWITCH, 1.0)]);
    assert_eq!(render(&[(SWITCH, 1.0), (SWITCH + 100, 1.0)]), once);
}

/// The time of the reset and copy tests, about 2 ms: a fractional delay,
/// so the two reads differ.
const SETTLED_TIME: f32 = 0.002_13;

/// After a reset a line plays its Quality at once, with no fade: set to
/// High and reset, each line plays white noise exactly as the line of
/// `kudelma-dsp` reading High from its first frame.
#[test]
fn a_reset_line_plays_its_quality_with_no_fade() {
    let input = white_noise(1_000);
    let raw = f64::from(SETTLED_TIME) * f64::from(QUALITY_RATE);

    let mut m = make_delay(QUALITY_RATE, SETTLED_TIME);
    m.set_param(Delay::QUALITY, 1.0);
    m.reset();
    let out = play_quality(m.as_mut(), Delay::QUALITY, &input, 0.0, &[], 64);
    let mut line = delay::DelayLine::new(DELAY.params[Delay::TIME].max, QUALITY_RATE);
    let want: Vec<f32> = input
        .iter()
        .map(|&x| line.tick_with(x, raw, Interpolation::Lagrange6))
        .collect();
    assert_eq!(out, want, "the Simple Delay");

    let mut m = make_allpass(QUALITY_RATE, SETTLED_TIME, 0.5);
    m.set_param(Allpass::QUALITY, 1.0);
    m.reset();
    let out = play_quality(m.as_mut(), Allpass::QUALITY, &input, 0.0, &[], 64);
    let mut line = delay::Allpass::new(ALLPASS.params[Allpass::TIME].max, QUALITY_RATE);
    let want: Vec<f32> = input
        .iter()
        .map(|&x| line.tick_with(x, raw, 0.5, Interpolation::Lagrange6))
        .collect();
    assert_eq!(out, want, "the Diffuser");
}

/// Makes a line settled at [`SETTLED_TIME`].
type MakeLine = fn() -> Box<dyn Module>;

/// A copy taken in the middle of a Quality fade plays on exactly as the
/// original does, fade included (ADR-0022), on both lines.
#[test]
fn a_copy_taken_mid_fade_plays_as_the_original() {
    let input = white_noise(1_000);
    let middle = SWITCH / 2 + 100;
    let lines: [(MakeLine, usize); 2] = [
        (|| make_delay(QUALITY_RATE, SETTLED_TIME), Delay::QUALITY),
        (|| make_allpass(QUALITY_RATE, SETTLED_TIME, 0.5), Allpass::QUALITY),
    ];
    for (make, quality) in lines {
        let mut original = make();
        play_quality(
            original.as_mut(),
            quality,
            &input[..middle],
            0.0,
            &[(SWITCH / 2, 1.0)],
            64,
        );
        let mut copy = make();
        assert!(copy.copy_state_from(original.as_ref()));
        let rest = &input[middle..];
        assert_eq!(
            play_quality(copy.as_mut(), quality, rest, 0.0, &[], 64),
            play_quality(original.as_mut(), quality, rest, 0.0, &[], 64),
        );
    }
}
