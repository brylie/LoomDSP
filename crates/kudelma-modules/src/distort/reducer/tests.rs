use super::*;
use crate::fx;
use core::f64::consts::TAU;
use kudelma_core::TransportInfo;
use kudelma_core::testing::{run_assigned, run_with_transport_and_channel};

const RATE: f32 = 48_000.0;

/// A Bit Reducer at `RATE` with `params` set, after `reset`.
fn reducer(params: &[(usize, f32)]) -> Reducer {
    let mut module = Reducer::new(&ModuleConfig {
        sample_rate: RATE,
        max_block: 512,
    });
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// Runs `module` over `input` in blocks of `block` frames, as `channel`.
fn process_on(module: &mut Reducer, input: &[f32], block: usize, channel: usize) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    for (input, out) in input.chunks(block).zip(out.chunks_mut(block)) {
        run_with_transport_and_channel(
            module,
            RATE,
            TransportInfo::default(),
            &[input],
            &[true],
            &mut [out],
            &[],
            channel,
        );
    }
    out
}

/// Runs `module` over `input` in blocks of `block` frames, as the left side.
fn process(module: &mut Reducer, input: &[f32], block: usize) -> Vec<f32> {
    process_on(module, input, block, 0)
}

/// `seconds` of a sine at `hz` with amplitude `amplitude`.
fn sine(hz: f64, amplitude: f64, seconds: f64) -> Vec<f32> {
    let frames = (seconds * f64::from(RATE)).round() as usize;
    (0..frames)
        .map(|n| (amplitude * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// A slow rising ramp: every taken sample differs from the one before at
/// 24 bits, so each hold shows as a run of equal outputs.
fn ramp(frames: usize) -> Vec<f32> {
    (0..frames).map(|n| n as f32 * 1e-5 - 0.5).collect()
}

/// The lengths of the runs of equal values in `out`, from the first.
fn runs(out: &[f32]) -> Vec<usize> {
    let mut lengths = vec![1];
    for pair in out.windows(2) {
        if pair[1] == pair[0] {
            *lengths.last_mut().unwrap() += 1;
        } else {
            lengths.push(1);
        }
    }
    lengths
}

/// The spoken line for `values`, each a parameter and its value over the
/// defaults.
fn spoken(values: &[(usize, f32)]) -> String {
    let mut params: Vec<f32> = REDUCER.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in values {
        params[index] = value;
    }
    spoken_line(&PanelRead {
        data: &[],
        displays: &[],
        params: &params,
        tempo: 120.0,
        quarters_per_bar: 4.0,
        inputs_cabled: 0,
        link: None,
    })
}

/// Each spoken line matches its sentence in shapers.md, rule 26, and the
/// rate and bits read as the spec's words at other values.
#[test]
fn the_spoken_line_matches_the_spec() {
    assert_eq!(spoken(&[]), "Bit Reducer. 8 bits at 8 kHz, jitter 0%, mix 100%.");
    assert_eq!(
        spoken(&[(Reducer::DITHER, 1.0), (Reducer::SMOOTH, 1.0)]),
        "Bit Reducer. 8 bits at 8 kHz, jitter 0%, dither, smooth, mix 100%."
    );
    assert_eq!(
        spoken(&[
            (Reducer::BITS, 1.2),
            (Reducer::RATE, 499.6),
            (Reducer::JITTER, 0.25),
            (Reducer::MIX, 0.5),
            (Reducer::SMOOTH, 1.0),
        ]),
        "Bit Reducer. 1 bit at 500 Hz, jitter 25%, smooth, mix 50%."
    );
    assert_eq!(
        spoken(&[(Reducer::BITS, 6.4), (Reducer::RATE, 8_520.0)]),
        "Bit Reducer. 6 bits at 8.5 kHz, jitter 0%, mix 100%."
    );
    assert_eq!(rate_words(999.6), "1 kHz");
    assert_eq!(rate_words(999.4), "999 Hz");
    assert_eq!(rate_words(20.0), "20 Hz");
    assert_eq!(rate_words(96_000.0), "96 kHz");
}

/// Bits read in whole bits, "1 bit" at 1, and typed text reads back; the
/// registry's check passes the descriptor (shapers.md, Bit Reducer).
#[test]
fn bits_read_in_whole_bits() {
    let bits = &REDUCER.params[Reducer::BITS];
    assert_eq!(bits.value_text(8.0), "8 bits");
    assert_eq!(bits.value_text(7.6), "8 bits");
    assert_eq!(bits.value_text(1.0), "1 bit");
    assert_eq!(bits.value_text(1.4), "1 bit");
    assert_eq!(bits.range_text(), "1 bit to 24 bits");
    for (text, value) in [("6 bits", 6.0), ("1 bit", 1.0), ("7.5", 7.5), ("12.3 Bits", 12.3)] {
        assert_eq!(bits.parse_value_text(text), Ok(value), "{text}");
    }
    assert!(REDUCER.params.iter().all(|spec| spec.check_choices().is_ok()));
}

/// The panel is the spec's table: the face, then every control at its place
/// and size.
#[test]
fn the_panel_matches_its_table() {
    let places: Vec<(&str, u8, u8)> = REDUCER
        .panel
        .widgets
        .iter()
        .filter(|w| w.face_spec().is_none())
        .map(|w| (w.bind(), w.x, w.y))
        .collect();
    assert_eq!(
        places,
        [
            ("rate", 0, 5),
            ("jitter", 3, 5),
            ("bits", 6, 5),
            ("mix", 9, 5),
            ("smooth", 0, 8),
            ("dither", 3, 8),
            ("output", 9, 8),
        ]
    );
    assert_eq!((REDUCER.panel.width, REDUCER.panel.height), (12, 11));
    let sizes: Vec<(u8, u8)> = REDUCER.panel.widgets.iter().map(|w| REDUCER.widget_size(w)).collect();
    assert_eq!(sizes, [(12, 5), (3, 3), (3, 3), (3, 3), (3, 3), (3, 3), (3, 3), (3, 3)]);
}

/// With dither off, zeros in give exact zeros out at every setting, the
/// first frame after `reset` included, and with Smooth on or turning.
#[test]
fn silence_stays_silent_with_dither_off() {
    let zeros = vec![0.0; 4_800];
    for bits in [1.0, 3.7, 8.0, 24.0] {
        for rate in [20.0, 3_000.0, 96_000.0] {
            for (jitter, smooth) in [(0.0, 0.0), (100.0, 1.0)] {
                let mut module = reducer(&[
                    (Reducer::BITS, bits),
                    (Reducer::RATE, rate),
                    (Reducer::JITTER, jitter),
                    (Reducer::SMOOTH, smooth),
                    (Reducer::OUTPUT, fx::OUTPUT_TOP),
                ]);
                let mut out = process(&mut module, &zeros, 77);
                module.set_param(Reducer::SMOOTH, 1.0 - smooth);
                out.extend(process(&mut module, &zeros, 77));
                module.reset();
                out.extend(process(&mut module, &zeros[..1], 1));
                assert!(out.iter().all(|&y| y == 0.0), "{bits} bits at {rate} Hz");
            }
        }
    }
}

/// At 8 bits with dither off, every output is a multiple of 2^-7. At 1
/// bit, 0.4 gives 0 and 0.6 gives 1 (rule 19). Values past ±1 are rounded,
/// not clipped.
#[test]
fn bits_round_to_their_step() {
    let input = sine(345.0, 1.3, 0.1);
    let out = process(&mut reducer(&[(Reducer::RATE, 96_000.0)]), &input, 77);
    assert!(out.iter().all(|&y| y * 128.0 == (y * 128.0).round()));
    assert!(out.iter().any(|&y| y > 1.0), "values past 1 are not clipped");
    for (x, y) in [(0.4, 0.0), (0.6, 1.0), (-0.6, -1.0), (1.7, 2.0)] {
        let mut module = reducer(&[(Reducer::BITS, 1.0)]);
        assert_eq!(process(&mut module, &[x], 1), [y], "{x}");
    }
}

/// At a 1 kHz rate with jitter at 0, every hold is 48 frames, the first
/// included. With jitter at 100%, every hold is from 23 to 72 frames, and
/// the mean rate over 10 s is within 2% of 1 kHz (rules 18 and 20).
#[test]
fn holds_follow_the_rate_and_the_jitter() {
    let input = ramp(48_000);
    let module = |jitter: f32| {
        reducer(&[
            (Reducer::BITS, 24.0),
            (Reducer::RATE, 1_000.0),
            (Reducer::JITTER, jitter),
        ])
    };
    let lengths = runs(&process(&mut module(0.0), &input, 77));
    assert!(lengths.iter().all(|&n| n == 48), "{lengths:?}");

    let input = ramp(480_000);
    let lengths = runs(&process(&mut module(100.0), &input, 512));
    let whole = &lengths[..lengths.len() - 1];
    assert!(whole.iter().all(|&n| (23..=72).contains(&n)), "{whole:?}");
    let rate = whole.len() as f64 / (whole.iter().sum::<usize>() as f64 / f64::from(RATE));
    assert!((rate / 1_000.0 - 1.0).abs() < 0.02, "mean rate {rate} Hz");
}

/// A settled rate is its target in Hz exactly, so every hold has the same
/// length, the first included, at rates whose trip through pitch in `f32`
/// would read back a hair low: 6 frames at 8 kHz, 8 at 6 kHz, 3 at 16 kHz,
/// and 5 at 9.6 kHz (rule 18).
#[test]
fn a_settled_rate_holds_every_sample_alike() {
    let input = ramp(48_000);
    for (rate, frames) in [(8_000.0, 6), (6_000.0, 8), (16_000.0, 3), (9_600.0, 5)] {
        let mut module = reducer(&[(Reducer::BITS, 24.0), (Reducer::RATE, rate)]);
        let lengths = runs(&process(&mut module, &input, 77));
        assert!(lengths.iter().all(|&n| n == frames), "{rate} Hz: {lengths:?}");
        // After a glide from elsewhere settles, the holds are exact again.
        let mut module = reducer(&[(Reducer::BITS, 24.0), (Reducer::RATE, 1_234.0)]);
        process(&mut module, &input[..9_600], 77);
        module.set_param(Reducer::RATE, rate);
        // The glide settles to within 1e-9 of the target in about 1 s.
        process(&mut module, &vec![0.0; 96_000], 512);
        let tail = runs(&process(&mut module, &input, 77));
        let settled = &tail[1..tail.len() - 1];
        assert!(
            settled.iter().all(|&n| n == frames),
            "{rate} Hz after a glide: {settled:?}"
        );
    }
}

/// At 24 bits and a rate of 96 kHz at 48 kHz, the output is the input
/// within 2^-23: every frame is taken, and the step is 2^-23.
#[test]
fn full_depth_and_rate_pass_the_input() {
    let input = sine(1_234.0, 0.9, 0.1);
    let out = process(
        &mut reducer(&[(Reducer::BITS, 24.0), (Reducer::RATE, 96_000.0)]),
        &input,
        77,
    );
    for (x, y) in input.iter().zip(&out) {
        assert!((x - y).abs() <= 2.0_f32.powi(-23), "{x} gave {y}");
    }
}

/// With dither on, the output is flat during each hold, and within a step
/// of the plain rounding; silence then gives noise at the step size. A
/// stereo copy's two sides differ with dither on, and with jitter on
/// (rules 21 and 22).
#[test]
fn dither_keeps_holds_flat_and_the_sides_differ() {
    let input = sine(220.0, 0.5, 0.2);
    let dithered = [(Reducer::RATE, 1_000.0), (Reducer::BITS, 6.0), (Reducer::DITHER, 1.0)];
    let out = process(&mut reducer(&dithered), &input, 77);
    assert!(runs(&out).iter().all(|&n| n % 48 == 0), "a hold stays flat");
    let plain = process(&mut reducer(&dithered[..2]), &input, 77);
    let q = step_size(6.0);
    assert!(out.iter().zip(&plain).all(|(a, b)| (a - b).abs() <= q * 1.5));
    assert!(
        out.iter().zip(&plain).any(|(a, b)| a != b),
        "the dither moves some takes"
    );
    let silence = process(&mut reducer(&dithered), &[0.0; 4_800], 77);
    assert!(silence.iter().any(|&y| y != 0.0) && silence.iter().all(|y| y.abs() <= q));

    for settings in [&dithered[..], &[(Reducer::RATE, 1_000.0), (Reducer::JITTER, 1.0)]] {
        let left = process_on(&mut reducer(settings), &input, 77, 0);
        let right = process_on(&mut reducer(settings), &input, 77, 1);
        assert_ne!(left, right, "{settings:?}");
        assert_eq!(right, process_on(&mut reducer(settings), &input, 1, 1));
    }
    // With neither, the sides are the same.
    let plain_settings = [(Reducer::RATE, 1_000.0)];
    assert_eq!(
        process_on(&mut reducer(&plain_settings), &input, 77, 0),
        process_on(&mut reducer(&plain_settings), &input, 77, 1)
    );
}

/// Dither switches at once: from the frame it turns on, each take carries
/// the next draw of a stream that ran while it was off, with no fade
/// (rule 23).
#[test]
fn dither_switches_at_once() {
    let input = vec![0.0; 96];
    let mut module = reducer(&[(Reducer::RATE, 96_000.0), (Reducer::BITS, 4.0)]);
    assert!(process(&mut module, &input[..48], 48).iter().all(|&y| y == 0.0));
    module.set_param(Reducer::DITHER, 1.0);
    let on = process(&mut module, &input[48..], 48);
    let q = step_size(4.0);
    let mut dither = Dither::new(channel_seed(DITHER_SEED, 0));
    for _ in 0..48 {
        dither.draw(q);
    }
    let expected: Vec<f32> = (0..48).map(|_| round_to(dither.draw(q), q)).collect();
    assert_eq!(on, expected);
    assert!(on.iter().any(|&y| y != 0.0));
}

/// Smooth's cutoff follows the nominal rate, `0.45 × rate`, held between
/// 20 Hz and `0.45 × f_s`, and moves only past 0.1% (rule 23).
#[test]
fn smooth_follows_the_nominal_rate() {
    assert_eq!(smooth_cutoff(8_000.0, RATE), 3_600.0);
    assert_eq!(smooth_cutoff(20.0, RATE), 20.0);
    assert_eq!(smooth_cutoff(96_000.0, RATE), 0.45 * RATE);

    // A settled rate is its target exactly.
    let mut module = reducer(&[(Reducer::RATE, 10_000.0)]);
    process(&mut module, &[0.0; 9_600], 77);
    let settled = module.cutoff;
    assert_eq!(settled, 4_500.0);
    // A move of 0.05% leaves the settings; one of 0.2% moves them.
    module.set_param(Reducer::RATE, 10_005.0);
    process(&mut module, &[0.0; 9_600], 77);
    assert_eq!(module.cutoff, settled);
    module.set_param(Reducer::RATE, 10_020.0);
    process(&mut module, &[0.0; 9_600], 77);
    // It moves in steps of at least 0.1%, so it stands within 0.1% of
    // the target.
    assert!(
        module.cutoff > settled && (module.cutoff / 4_509.0 - 1.0).abs() <= 0.001,
        "{}",
        module.cutoff
    );
    // Jitter does not move it: it follows the nominal rate.
    let moved = module.cutoff;
    module.set_param(Reducer::JITTER, 1.0);
    process(&mut module, &[0.0; 9_600], 77);
    assert_eq!(module.cutoff, moved);
}

/// Smooth runs while it is off, so turning it on fades from a live state:
/// the crossfade is 10 ms long, its first frame is mostly the plain hold,
/// and after it the output is the filtered hold.
#[test]
fn smooth_crossfades_from_a_live_filter() {
    let input = sine(300.0, 0.8, 0.2);
    let settings = [(Reducer::RATE, 2_000.0), (Reducer::BITS, 5.0)];
    let mut off = reducer(&settings);
    let mut on = reducer(&[settings[0], settings[1], (Reducer::SMOOTH, 1.0)]);
    let (head, tail) = input.split_at(4_800);
    process(&mut off, head, 77);
    process(&mut on, head, 77);
    let plain = process(&mut off.clone(), tail, 77);
    let filtered = process(&mut on, tail, 77);
    off.set_param(Reducer::SMOOTH, 1.0);
    let turned = process(&mut off, tail, 77);
    assert!((turned[0] - plain[0]).abs() < (turned[0] - filtered[0]).abs() + 1e-6);
    assert_ne!(turned[479], filtered[479], "still fading at 10 ms less a frame");
    assert_eq!(
        turned[480..],
        filtered[480..],
        "the filter ran while off, so after the fade it is the same"
    );
}

/// The whole signal path, written out by hand from the `kudelma-dsp` parts:
/// each control's `Smoothed`, the hold with its jitter stream, the dither,
/// the rounding at the take, Smooth's filter and crossfade, then mix and
/// output. Every control moves in the middle of the run, and the module
/// matches bit for bit at a block of 77.
#[test]
fn the_signal_path_matches_its_steps() {
    let params = REDUCER.params;
    let smoothed = |index: usize, value: f32| Smoothed::new(value, RATE, params[index].options.smooth_seconds);
    let start = [(Reducer::MIX, 0.7), (Reducer::OUTPUT, 1.412538), (Reducer::JITTER, 0.3)];
    let mut module = reducer(&start);
    let mut bits = smoothed(Reducer::BITS, 8.0);
    let mut rate = smoothed(Reducer::RATE, pitch::from_hz(8_000.0));
    let mut rate_hz = 8_000.0;
    let mut jitter = smoothed(Reducer::JITTER, 0.3);
    let mut mix = smoothed(Reducer::MIX, 0.7);
    // Output glides on its knob's decibel curve, as the engine's fill does.
    let mut output = crate::time::MappedKnob::new(&params[Reducer::OUTPUT], RATE);
    output.set_target(1.412538);
    output.settle();
    let (mut dithering, mut smoothing) = (false, false);
    let mut hold = Hold::new(channel_seed(JITTER_SEED, 0));
    let mut dither = Dither::new(channel_seed(DITHER_SEED, 0));
    let mut held = 0.0;
    let mut filter = Svf::new();
    let mut cutoff = smooth_cutoff(8_000.0, RATE);
    let mut coefficients = svf::Coefficients::new(cutoff, core::f32::consts::SQRT_2, RATE);
    let mut fade = MemberFade::new(480, 0);

    let input = sine(431.0, 0.9, 0.3);
    let moves = [
        (Reducer::BITS, 3.5),
        (Reducer::RATE, 2_500.0),
        (Reducer::DITHER, 1.0),
        (Reducer::SMOOTH, 1.0),
        (Reducer::JITTER, 0.9),
        (Reducer::MIX, 0.2),
        (Reducer::OUTPUT, 0.501187),
        (Reducer::SMOOTH, 0.0),
    ];
    let mut expected = Vec::with_capacity(input.len());
    let mut got = Vec::with_capacity(input.len());
    for (n, chunk) in input.chunks(480).enumerate() {
        // Every 10 ms, one control moves to a new place.
        if n > 0 && n <= moves.len() {
            let (index, value) = moves[n - 1];
            module.set_param(index, value);
            match index {
                Reducer::BITS => bits.set_target(value),
                Reducer::RATE => {
                    rate.set_target(pitch::from_hz(value));
                    rate_hz = value;
                }
                Reducer::JITTER => jitter.set_target(value),
                Reducer::DITHER => dithering = value >= 0.5,
                Reducer::SMOOTH => smoothing = value >= 0.5,
                Reducer::MIX => mix.set_target(value),
                _ => output.set_target(value),
            }
        }
        got.extend(process(&mut module, chunk, 77));
        for &dry in chunk {
            let b = bits.tick();
            // It glides in pitch, then is its target in Hz exactly.
            let glide = rate.tick();
            let r = if rate.gliding().is_some() {
                pitch::to_hz(glide)
            } else {
                rate_hz
            };
            let j = jitter.tick();
            if hold.tick(Hold::step(r, RATE), j) {
                let q = step_size(b);
                let noise = dither.draw(q);
                held = round_to(if dithering { dry + noise } else { dry }, q);
            }
            let c = smooth_cutoff(r, RATE);
            if (c - cutoff).abs() > 0.001 * cutoff {
                cutoff = c;
                coefficients = svf::Coefficients::new(c, core::f32::consts::SQRT_2, RATE);
            }
            let filtered = filter.tick(held, coefficients).low;
            let blend = fade.tick_with(usize::from(smoothing), Law::Linear);
            let pick = |m: usize| if m == 0 { held } else { filtered };
            let mut wet = blend.gain_to * pick(blend.to);
            if blend.from != blend.to {
                wet += blend.gain_from * pick(blend.from);
            }
            let x = mix.tick();
            expected.push(output.tick() * ((1.0 - x) * dry + x * wet));
        }
    }
    assert_eq!(got.len(), expected.len());
    for (n, (a, b)) in got.iter().zip(&expected).enumerate() {
        assert_eq!(a, b, "frame {n}");
    }
}

/// An input that is not a number, or is infinite, is 0 for its frame, and
/// a huge one is held at 1e15, at mix 1 and at mix 0.5, with Smooth on so
/// the filter would keep a bad value: the whole run is the same as with
/// that value in its place (rule 3).
#[test]
fn a_bad_input_is_0_for_its_frame() {
    let input = sine(440.0, 0.5, 0.05);
    for mix in [1.0, 0.5] {
        for (bad, stands_for) in [
            (f32::NAN, 0.0),
            (f32::INFINITY, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (1e30, 1e15),
        ] {
            let run = |at: f32| {
                let mut signal = input.clone();
                signal[1_000] = at;
                let settings = [(Reducer::MIX, mix), (Reducer::SMOOTH, 1.0), (Reducer::RATE, 96_000.0)];
                process(&mut reducer(&settings), &signal, 77)
            };
            let (got, want) = (run(bad), run(stands_for));
            assert!(got.iter().all(|y| y.is_finite()), "{bad} at mix {mix}");
            assert_eq!(got, want, "{bad} at mix {mix}");
        }
    }
}

/// `reset` takes the next frame, starts both streams again, and clears the
/// filter and the crossfade: a run after it equals a run from new.
#[test]
fn reset_starts_again() {
    let input = sine(510.0, 0.7, 0.1);
    let settings = [
        (Reducer::JITTER, 0.8),
        (Reducer::DITHER, 1.0),
        (Reducer::SMOOTH, 1.0),
        (Reducer::RATE, 3_000.0),
    ];
    let first = process(&mut reducer(&settings), &input, 77);
    let mut module = reducer(&settings);
    process(&mut module, &input[..1_234], 77);
    module.set_param(Reducer::SMOOTH, 0.0);
    process(&mut module, &input[..100], 77);
    module.set_param(Reducer::SMOOTH, 1.0);
    module.reset();
    assert_eq!(process(&mut module, &input, 77), first);
}

/// A copy takes over the running state, and on the right side its streams
/// start again from the right side's seeds, the same at every block size
/// (rule 22, ADR-0022).
#[test]
fn a_copy_runs_on_with_its_own_streams() {
    let input = sine(510.0, 0.7, 0.1);
    let settings = [(Reducer::JITTER, 0.8), (Reducer::DITHER, 1.0)];
    let copied = |block: usize, channel: usize| {
        let mut left = reducer(&settings);
        process(&mut left, &input[..999], 77);
        let mut copy = reducer(&[]);
        assert!(copy.copy_state_from(&left));
        process_on(&mut copy, &input[999..], block, channel)
    };
    let right = copied(77, 1);
    assert_eq!(right, copied(1, 1));
    assert_eq!(right, copied(512, 1));
    assert_ne!(right, copied(77, 0));
    let mut left = reducer(&settings);
    let whole = process(&mut left, &input, 77);
    assert_eq!(copied(77, 0), whole[999..], "on the same side it runs on unchanged");
}

/// An assigned rate at either end of its range, as the engine sends it,
/// is used as it is: at 20 Hz each hold is 2400 frames, and at 96 kHz,
/// twice the sample rate, every frame is taken, so at 24 bits the output
/// is the input within 2^-23.
#[test]
fn an_assigned_rate_at_its_ends_is_used_as_it_is() {
    let input = ramp(9_600);
    let run = |rate: f32| {
        let mut out = vec![0.0; input.len()];
        let mut module = reducer(&[(Reducer::BITS, 24.0)]);
        let rates = vec![rate; input.len()];
        run_assigned(
            &mut module,
            RATE,
            &[&input],
            &[true],
            &mut [&mut out],
            &[(Reducer::RATE, &rates)],
        );
        out
    };
    assert_eq!(runs(&run(20.0)), [2_400; 4]);
    for (x, y) in input.iter().zip(run(96_000.0)) {
        assert!((x - y).abs() <= 2.0_f32.powi(-23), "{x} gave {y}");
    }
}

/// A defence the engine does not need: it maps every assigned value
/// through the parameter, so none is NaN or infinite. Still, such a value
/// on any of the five continuous controls, for one frame, plays as 0
/// there, then held to the range: the whole run is bit-identical to one
/// with 0 on that frame. The frame is a take, so Bits and Rate act on it,
/// and Smooth is on, so a bad value would stay in the filter (rule 3).
#[test]
fn a_bad_assigned_value_plays_as_0() {
    let frames = 960;
    let input = sine(440.0, 0.8, 0.02);
    let settings = [(Reducer::BITS, 24.0), (Reducer::RATE, 1_000.0), (Reducer::SMOOTH, 1.0)];
    let at = 96; // The third take at 1 kHz.
    for index in [
        Reducer::BITS,
        Reducer::RATE,
        Reducer::JITTER,
        Reducer::MIX,
        Reducer::OUTPUT,
    ] {
        let base = match index {
            Reducer::BITS => 24.0,
            Reducer::RATE => 1_000.0,
            Reducer::JITTER => 50.0,
            _ => REDUCER.params[index].default,
        };
        let run = |value: f32| {
            let mut values = vec![base; frames];
            values[at] = value;
            let mut out = vec![0.0; frames];
            let mut module = reducer(&settings);
            run_assigned(
                &mut module,
                RATE,
                &[&input],
                &[true],
                &mut [&mut out],
                &[(index, &values)],
            );
            out
        };
        let want = run(0.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let got = run(bad);
            let name = REDUCER.params[index].name;
            assert!(got.iter().all(|y| y.is_finite()), "{bad} on {name}");
            assert_eq!(got, want, "{bad} on {name}");
        }
    }
}

/// Every stream index, 16 voices by 2 sides, gives its own seed for the
/// jitter and the dither, and for Noise's lowest and highest seed: the
/// voice goes in with XOR, so a seed's high bits cannot hide it (rule 22).
#[test]
fn every_stream_index_has_its_own_seed() {
    let indices = 0..2 * kudelma_dsp::voice::MAX_VOICES;
    for seed in [JITTER_SEED, DITHER_SEED, 1, 65_535] {
        let seeds: std::collections::BTreeSet<u32> = indices.clone().map(|c| channel_seed(seed, c)).collect();
        assert_eq!(seeds.len(), 2 * kudelma_dsp::voice::MAX_VOICES, "{seed:#x}");
    }
    // For a seed below 2^17, as Noise's are, XOR is the OR it replaced.
    for (seed, channel) in [(1, 7), (65_535, 31), (40_000, 12)] {
        let or = seed | ((channel / 2) as u32) << 17;
        let expected = if channel % 2 == 0 { or } else { or ^ 0x85EB_CA6B };
        assert_eq!(channel_seed(seed, channel), expected);
    }
}

/// Voices 1 to 4 of a bundle, on both sides, each play their own jitter
/// and dither: all 8 outputs differ (rule 22).
#[test]
fn every_voice_and_side_plays_its_own_streams() {
    let input = sine(440.0, 0.5, 0.05);
    let settings = [(Reducer::JITTER, 1.0), (Reducer::DITHER, 1.0), (Reducer::RATE, 3_000.0)];
    let mut outputs = Vec::new();
    for voice in 1..=4 {
        for side in 0..2 {
            let mut module = reducer(&settings);
            let mut out = vec![0.0; input.len()];
            let ctx = ProcessContext::new(RATE, input.len(), &[])
                .with_voice(voice, 4)
                .with_channel(side);
            kudelma_core::testing::run_with_context(&mut module, &ctx, &[&input], &[true], &mut [&mut out]);
            outputs.push(out);
        }
    }
    for (a, first) in outputs.iter().enumerate() {
        for (b, second) in outputs.iter().enumerate().skip(a + 1) {
            assert_ne!(first, second, "streams {a} and {b}");
        }
    }
}
