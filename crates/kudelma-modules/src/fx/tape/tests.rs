use super::*;
use core::f64::consts::TAU;
use kudelma_core::testing::{BundleLayout, run_assigned, run_bundles};
use kudelma_dsp::filter::eq::BUTTERWORTH_Q;
use kudelma_dsp::filter::svf;
use kudelma_dsp::tape::BUMP_MOST_DB;

const RATE: f32 = 48_000.0;

/// A Tape at `rate` with `changes` set, after `reset`.
fn module_at(rate: f32, changes: &[(usize, f32)]) -> Tape {
    let mut module = Tape::new(&ModuleConfig {
        sample_rate: rate,
        max_block: 512,
    });
    for &(index, value) in changes {
        module.set_param(index, value);
    }
    module.reset();
    module
}

/// A Tape at `RATE` with `changes` set, after `reset`.
fn module(changes: &[(usize, f32)]) -> Tape {
    module_at(RATE, changes)
}

/// `frames` of a sine at `hz` and `level`.
fn sine_wave(hz: f64, level: f64, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|n| (level * (TAU * hz * n as f64 / f64::from(RATE)).sin()) as f32)
        .collect()
}

/// `module` over `input`, on both sides, with `voice` of 16. Every sample must
/// be finite: the largest steps and the dips below pass over a NaN.
fn render_voice(module: &mut Tape, input: &[f32], voice: usize) -> [Vec<f32>; 2] {
    let stereo = BundleLayout::new(vec![kudelma_core::Width { voices: 1, sides: 2 }]);
    let [mut left, mut right] = [vec![0.0; input.len()], vec![0.0; input.len()]];
    let ctx = ProcessContext::new(RATE, input.len(), &[]).with_voice(voice, 16);
    run_bundles(
        module,
        &ctx,
        &stereo,
        &[input, input],
        &[true],
        &stereo,
        &mut [&mut left, &mut right],
    );
    assert!(left.iter().chain(&right).all(|x| x.is_finite()), "a bad sample");
    [left, right]
}

/// `module` over `input`: the left side.
fn render(module: &mut Tape, input: &[f32]) -> Vec<f32> {
    let [left, _] = render_voice(module, input, 1);
    left
}

/// `module` over `input` with parameter `index` modulated to `values`: the
/// left side, every sample finite.
fn render_modulated(module: &mut Tape, input: &[f32], index: usize, values: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0; input.len()];
    run_assigned(module, RATE, &[input], &[true], &mut [&mut out], &[(index, values)]);
    assert!(out.iter().all(|x| x.is_finite()), "a bad sample");
    out
}

/// The strength and the phase in cycles of `hz` in `x`, over a whole number
/// of its cycles.
fn tone(x: &[f32], hz: f64) -> (f64, f64) {
    let (mut s, mut c) = (0.0, 0.0);
    for (n, &x) in x.iter().enumerate() {
        let turn = TAU * hz * n as f64 / f64::from(RATE);
        s += f64::from(x) * turn.sin();
        c += f64::from(x) * turn.cos();
    }
    let scale = 2.0 / x.len() as f64;
    ((s * s + c * c).sqrt() * scale, c.atan2(s) / TAU)
}

fn db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

/// The largest second difference, where a click shows and a slow swell does
/// not.
fn sharpest(x: &[f32]) -> f32 {
    x.windows(3)
        .map(|w| (w[0] - 2.0 * w[1] + w[2]).abs())
        .fold(0.0, f32::max)
}

/// The largest step between two samples.
fn largest_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// At the defaults with Head bump at 0, a -6 dBFS tone at 1 kHz keeps its
/// level within 0.5 dB. No whole sample of delay is added: the filters and
/// the saturation's half sample put it less than 1.2 samples late in phase.
#[test]
fn at_rest_it_keeps_the_level_and_adds_no_delay() {
    let input = sine_wave(1_000.0, 0.5, 48_000);
    let out = render(&mut module(&[(Tape::BUMP, 0.0)]), &input);
    let (level, phase) = tone(&out[24_000..], 1_000.0);
    assert!(db(level / 0.5).abs() < 0.5, "{} dB", db(level / 0.5));
    let late = -phase * f64::from(RATE) / 1_000.0;
    assert!((0.0..1.2).contains(&late), "{late} samples");
    // The first sample in is heard in the first sample out.
    let mut impulse = vec![0.0; 8];
    impulse[0] = 0.5;
    assert!(render(&mut module(&[]), &impulse)[0] != 0.0);
}

/// Beside its own dry sound at half and half, with Wow and Flutter at 0,
/// Tape at 15 ips makes no comb: from 100 Hz to 10 kHz no dip is more than
/// 1 dB below the level on both sides of it.
#[test]
fn a_parallel_patch_has_no_comb() {
    let input = {
        let mut impulse = vec![0.0; 48_000];
        impulse[0] = 0.01;
        impulse
    };
    let out = render(&mut module(&[(Tape::BUMP, 0.0)]), &input);
    let mixed: Vec<f32> = input.iter().zip(&out).map(|(a, b)| 0.5 * (a + b)).collect();
    // 200 even steps in log frequency.
    let levels: Vec<f64> = (0..=200)
        .map(|n| {
            let hz = 100.0 * 100f64.powf(f64::from(n) / 200.0);
            let (s, c) = mixed
                .iter()
                .take(24_000)
                .enumerate()
                .fold((0.0, 0.0), |(s, c), (n, &x)| {
                    let turn = TAU * hz * n as f64 / f64::from(RATE);
                    (s + f64::from(x) * turn.sin(), c + f64::from(x) * turn.cos())
                });
            db(f64::hypot(s, c) / 0.01)
        })
        .collect();
    for at in 1..levels.len() - 1 {
        let most = |side: &[f64]| side.iter().copied().fold(f64::MIN, f64::max);
        let below = most(&levels[..at]).min(most(&levels[at + 1..])) - levels[at];
        assert!(below < 1.0, "a dip of {below} dB at step {at}");
    }
    // The whole mix loses treble smoothly, less than 5 dB at 10 kHz.
    assert!(levels[200] - levels[0] > -5.0, "{} dB", levels[200] - levels[0]);
}

/// With Match on, a -6 dBFS 100 Hz tone keeps its RMS level within 0.5 dB
/// over the whole of Drive.
#[test]
fn match_holds_the_level_over_drive() {
    let input = sine_wave(100.0, 0.5, 48_000);
    let level = |drive: f32, on: f32| {
        let settings = [(Tape::DRIVE, drive), (Tape::BUMP, 0.0), (Tape::MATCH, on)];
        let out = render(&mut module(&settings), &input);
        db(rms(&out[24_000..]) / (0.5 / 2f64.sqrt()))
    };
    for step in 0..=8 {
        let drive = step as f32 / 8.0;
        let level = level(drive, 1.0);
        assert!(level.abs() < 0.5, "{level} dB at drive {drive}");
    }
    assert!(level(1.0, 0.0) > 6.0, "Match off should let Drive get louder");
}

/// Loud treble reaches the curve 6 dB hotter than the lows do, so it bends
/// first, and quiet sound passes the two shelves flat.
#[test]
fn the_emphasis_saturates_the_treble_first() {
    let gain = |hz: f64, level: f64| {
        let settings = [
            (Tape::DRIVE, 0.5),
            (Tape::BUMP, 0.0),
            (Tape::MATCH, 0.0),
            (Tape::SPEED, 4.0),
        ];
        let out = render(&mut module(&settings), &sine_wave(hz, level, 48_000));
        tone(&out[24_000..], hz).0 / level
    };
    let squeezed = |hz: f64| db(gain(hz, 0.001) / gain(hz, 0.5));
    assert!(squeezed(8_000.0) > squeezed(200.0) + 1.0);
    // The two shelves cancel: at 3 kHz only the loss shows.
    let loss = db(gain(3_000.0, 0.001)) - 12.0;
    assert!((-1.0..0.1).contains(&loss), "{loss} dB");
}

/// At each speed Head bump at 1 lifts its frequency by 6 dB over Head bump
/// at 0, and a modulated 5 lifts it no more.
#[test]
fn the_head_bump_lifts_its_frequency_by_6_db() {
    for (index, speed) in SPEEDS.iter().enumerate() {
        let hz = f64::from(speed.bump_hz);
        // Twelve cycles after one second, at every speed.
        let frames = (12.0 * f64::from(RATE) / hz).round() as usize;
        let input = sine_wave(hz, 0.001, 48_000 + frames);
        let level = |amount: f32| {
            let mut tape = module(&[(Tape::SPEED, index as f32), (Tape::BUMP, 0.0)]);
            let out = render_modulated(&mut tape, &input, Tape::BUMP, &vec![amount; input.len()]);
            tone(&out[48_000..], hz).0
        };
        let flat = level(0.0);
        for amount in [1.0, 5.0] {
            let lift = db(level(amount) / flat);
            assert!(
                (lift - f64::from(BUMP_MOST_DB)).abs() < 0.1,
                "{lift} dB at speed {index}, bump {amount}"
            );
        }
    }
}

/// At full Wow and Flutter the offset is the Delay's Tape offset at the same
/// seed, and the read stays between the write and 6.1 ms behind it.
#[test]
fn the_wobble_is_the_delays_and_stays_behind_the_write() {
    let rate = f64::from(RATE);
    let mut delays = Wobble::new(SEEDS[0], STARTS[0], RATE);
    let mut tapes = module(&[(Tape::WOW, 1.0), (Tape::FLUTTER, 1.0)]).running;
    for frame in 0..60 * RATE as usize {
        let (a_wow, a_flutter) = (tapes.wow.tick(1.0), tapes.flutter.tick(1.0));
        let (wow, flutter) = tapes.wobble.tick_parts();
        let (base, read) = reads(a_wow, a_flutter, wow, flutter, RATE);
        let offset = delays.tick() * rate;
        assert!((read - base - offset).abs() < 1e-9, "frame {frame}");
        assert!((0.0..=0.0061 * rate).contains(&read), "{read} at frame {frame}");
    }
}

/// Turned from 0 to full at once, the amounts take 0.6 s in even steps, and
/// the read moves by at most 2.1% of a sample a frame.
#[test]
fn turning_the_wobble_up_bends_the_pitch_by_2_percent_at_most() {
    let mut run = module(&[]).running;
    let mut last = 0.0;
    for frame in 1..=10 * RATE as usize {
        let (a_wow, a_flutter) = (run.wow.tick(1.0), run.flutter.tick(1.0));
        let (wow, flutter) = run.wobble.tick_parts();
        let (_, read) = reads(a_wow, a_flutter, wow, flutter, RATE);
        assert!((read - last).abs() < 0.021, "slope {} at {frame}", read - last);
        last = read;
        let even = (frame as f64 / (0.6 * f64::from(RATE))).min(1.0);
        assert!((a_wow - even).abs() < 1e-9, "{a_wow} at {frame}");
    }
}

/// The two lines hold the longest read, at every usual rate, so the most
/// wobble is never cut short.
#[test]
fn the_lines_hold_the_longest_read() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let tape = module_at(rate, &[]);
        let (_, most) = reads(1.0, 1.0, WOW_MOST, FLUTTER_MOST, rate);
        for line in tape.wet.iter().chain(&tape.dry) {
            assert!(line.max_samples() as f64 >= most, "{most} at {rate} Hz");
        }
    }
}

/// Wow modulated to 5 plays as 1, bit for bit, and so does one that is not a
/// number as the default, 0.
#[test]
fn a_modulated_wow_is_held_to_its_range() {
    let input = sine_wave(440.0, 0.5, 48_000);
    let with = |value: f32| render_modulated(&mut module(&[]), &input, Tape::WOW, &vec![value; input.len()]);
    assert!(with(5.0) == with(1.0));
    assert!(with(-3.0) == with(0.0));
    assert!(with(f32::NAN) == with(0.0));
    assert!(with(1.0) != with(0.0));
}

/// Every parameter modulated past its ends, or with numbers that are none,
/// keeps the output finite, and one that is none plays as the default.
#[test]
fn modulated_values_are_made_safe() {
    let input = sine_wave(440.0, 0.5, 9_600);
    let plain = render(&mut module(&[]), &input);
    for (index, spec) in TAPE.params.iter().enumerate() {
        let with = |value: f32| render_modulated(&mut module(&[]), &input, index, &vec![value; input.len()]);
        assert!(with(f32::NAN) == plain, "{}", spec.name);
        assert!(with(f32::INFINITY) == plain, "{}", spec.name);
        for value in [-1e9, 1e9] {
            assert!(with(value).iter().all(|x| x.is_finite()), "{} at {value}", spec.name);
        }
    }
}

/// A change of speed under a tone makes no step, nor does a second change
/// 50 ms later, halfway through the first one's glide. A step is measured
/// against the tone's own at rest at either speed: the curve and the match
/// make the played tone a little steeper than the input.
#[test]
fn a_change_of_speed_has_no_step() {
    for hz in [60.0, 1_000.0] {
        let input = sine_wave(hz, 0.5, 96_000);
        let resting = |speed: usize| {
            let mut tape = module(&[(Tape::SPEED, speed as f32), (Tape::BUMP, 0.0)]);
            largest_step(&render(&mut tape, &input[..48_000])[24_000..])
        };
        let own: Vec<f32> = (0..SPEEDS.len()).map(resting).collect();
        for from in 0..SPEEDS.len() {
            for to in 0..SPEEDS.len() {
                let mut tape = module(&[(Tape::SPEED, from as f32), (Tape::BUMP, 0.0)]);
                let mut out = render(&mut tape, &input[..48_000]);
                tape.set_param(Tape::SPEED, to as f32);
                out.extend(render(&mut tape, &input[48_000..50_400]));
                tape.set_param(Tape::SPEED, from as f32);
                out.extend(render(&mut tape, &input[50_400..]));
                let (own, step) = (own[from].max(own[to]), largest_step(&out[24_000..]));
                assert!(step <= own + 1e-3, "{step} over {own}, {hz} Hz, {from} to {to}");
            }
        }
    }
}

/// With the bump at its most, its bell glides over a 60 Hz tone and swells it,
/// so the slope rightly grows. A click would show in the second difference,
/// where a slow swell does not.
#[test]
fn the_bump_glides_with_the_speed() {
    let input = sine_wave(60.0, 0.1, 96_000);
    let own = sharpest(&input);
    for from in 0..SPEEDS.len() {
        for to in 0..SPEEDS.len() {
            let mut tape = module(&[(Tape::SPEED, from as f32), (Tape::BUMP, 1.0)]);
            let mut out = render(&mut tape, &input[..48_000]);
            tape.set_param(Tape::SPEED, to as f32);
            out.extend(render(&mut tape, &input[48_000..]));
            let click = sharpest(&out[24_000..]);
            assert!(click < 4.0 * own, "{click} against {own}, {from} to {to}");
        }
    }
}

/// A change of speed in the middle of a dropout makes no click, though it
/// moves the dropout's low-pass too. A click is measured against the same
/// dropout at rest at either speed.
#[test]
fn a_change_of_speed_during_a_dropout_does_not_click() {
    let input = sine_wave(60.0, 0.1, 96_000);
    let start = |speed: usize| {
        let mut tape = module(&[(Tape::SPEED, speed as f32), (Tape::BUMP, 0.0), (Tape::DROPOUTS, 1.0)]);
        // To a deep part of a dropout, the same frame at every speed.
        let mut at = 0;
        while tape.running.worked.lifted < 0.7 {
            render(&mut tape, &input[at..at + 48]);
            at += 48;
        }
        (tape, at)
    };
    let after = |from: usize, to: usize| {
        let (mut tape, at) = start(from);
        let mut out = render(&mut tape, &input[at..at + 48]);
        tape.set_param(Tape::SPEED, to as f32);
        out.extend(render(&mut tape, &input[at + 48..at + 4_848]));
        sharpest(&out)
    };
    let own: Vec<f32> = (0..SPEEDS.len()).map(|speed| after(speed, speed)).collect();
    for from in 0..SPEEDS.len() {
        for to in 0..SPEEDS.len() {
            let (own, click) = (own[from].max(own[to]), after(from, to));
            assert!(click < 1.5 * own, "{click} over {own}, {from} to {to}");
        }
    }
}

/// A glide of the speed takes 100 ms from the values it leaves, and lands
/// exactly on the table's.
#[test]
fn a_speed_lands_after_100_ms() {
    let mut glide = SpeedGlide::new(3, RATE);
    assert!(!glide.tick(3));
    for frame in 0..2_400 {
        assert!(glide.tick(0), "{frame}");
    }
    let halfway = glide.now;
    assert!(halfway.low_pass_hz < 15_000.0 && halfway.low_pass_hz > 3_000.0);
    glide.tick(4);
    assert!((glide.now.low_pass_hz / halfway.low_pass_hz - 1.0).abs() < 1e-3);
    for _ in 1..4_800 {
        assert!(glide.tick(4));
    }
    assert_eq!(glide.now, SPEEDS[4]);
    assert!(!glide.tick(4));
}

/// Once a change of speed has landed, the module plays as one that started at
/// the new speed: the loss, the bump, the hiss, and the dropouts all follow
/// it. Both draw the same noise, as they have run for as long.
#[test]
fn a_new_speed_plays_as_if_it_had_been_there_from_the_start() {
    let settings = [(Tape::BUMP, 1.0), (Tape::HISS, HISS_TOP), (Tape::DROPOUTS, 1.0)];
    let input: Vec<f32> = sine_wave(50.0, 0.1, 96_000)
        .iter()
        .zip(sine_wave(6_000.0, 0.1, 96_000))
        .map(|(low, high)| low + high)
        .collect();
    let mut changed = module(&settings);
    render(&mut changed, &input[..480]);
    changed.set_param(Tape::SPEED, 0.0);
    let out = render(&mut changed, &input);
    let mut fresh = module(&settings);
    fresh.set_param(Tape::SPEED, 0.0);
    fresh.reset();
    render(&mut fresh, &input[..480]);
    let fresh = render(&mut fresh, &input);
    for n in 72_000..96_000 {
        assert!((out[n] - fresh[n]).abs() < 1e-5, "{n}: {} and {}", out[n], fresh[n]);
    }
}

/// The hiss before its loss is at the level the knob says plus the speed's
/// part, at any Drive, with Match on or off, and each side's is its own. At
/// 0 the output of silence is exactly 0.
#[test]
fn the_hiss_has_its_level_and_a_side_each() {
    let silence = vec![0.0; 96_000];
    // At 192 kHz the loss leaves the most of the white noise's band alone,
    // so the source is measured by hand: the same stream at the same gain.
    let white = |speed: usize, knob_db: f32| {
        let gain = db_to_gain(knob_db) * db_to_gain(SPEEDS[speed].hiss_db) * HISS_FULL;
        let mut state = TAPE_STREAMS.word(1, 0, HISS_LANE).max(1);
        (0..96_000).map(|_| gain * next_white(&mut state)).collect::<Vec<f32>>()
    };
    assert!((db(rms(&white(4, -36.0))) + 36.0).abs() < 0.1);
    let hiss = |speed: usize, drive: f32, on: f32| {
        let settings = [
            (Tape::HISS, HISS_TOP),
            (Tape::SPEED, speed as f32),
            (Tape::DRIVE, drive),
            (Tape::MATCH, on),
            (Tape::BUMP, 0.0),
        ];
        render_voice(&mut module(&settings), &silence, 1)
    };
    for speed in [0, 4] {
        let [left, right] = hiss(speed, 0.0, 1.0);
        // The same white noise through the same filters, by hand.
        let loss = SPEEDS[speed].hiss_loss(RATE);
        let de_emphasis = Coefficients::new(DE_EMPHASIS, RATE);
        let bell = Coefficients::new(SPEEDS[speed].bump(0.0), RATE);
        let lift = LiftCoefficients::new(0.0, SPEEDS[speed].low_pass_hz, RATE);
        let (mut a, mut b, mut c, mut d) = (Loss::new(), Section::new(), Section::new(), Lift::new());
        for (n, x) in white(speed, -36.0).into_iter().enumerate() {
            let want = d.tick(c.tick(b.tick(a.tick(x, loss), de_emphasis), bell), lift);
            assert!((left[n] - want).abs() < 1e-7, "{} against {want} at {n}", left[n]);
        }
        let apart: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
        let ratio = rms(&apart) / rms(&left);
        assert!((ratio - 2f64.sqrt()).abs() < 0.05, "the sides share noise: {ratio}");
        // Drive and Match do not move it.
        assert!(hiss(speed, 1.0, 1.0) == [left.clone(), right.clone()]);
        assert!(hiss(speed, 1.0, 0.0) == [left, right]);
    }
    assert!(
        render(&mut module(&[(Tape::DROPOUTS, 1.0)]), &silence)
            .iter()
            .all(|&x| x == 0.0)
    );
}

/// The dropouts dip the played sound: a 1 kHz tone never falls more than
/// about 18 dB and the low-pass's own loss at 15 ips, 0.3 dB, and it does fall. Their rate,
/// length, and depth are checked in `kudelma_dsp::tape`.
#[test]
fn dropouts_dip_the_sound() {
    let input = sine_wave(1_000.0, 0.1, 480_000);
    let plain = render(&mut module(&[]), &input);
    let out = render(&mut module(&[(Tape::DROPOUTS, 1.0)]), &input);
    // One cycle at a time.
    let dips: Vec<f64> = out[48_000..]
        .chunks(48)
        .zip(plain[48_000..].chunks(48))
        .map(|(a, b)| db(rms(a) / rms(b)))
        .collect();
    let deepest = dips.iter().copied().fold(0.0, f64::min);
    assert!((-19.0..-12.0).contains(&deepest), "{deepest} dB");
    // Between dropouts the sound is the plain one.
    let whole = dips.iter().filter(|dip| dip.abs() < 0.01).count();
    assert!(whole > dips.len() / 2, "{whole} of {}", dips.len());
}

/// The same seed gives the same hiss, dropouts, and drift, and another seed
/// gives another of each. The hiss, the dropouts, and the drift each depend
/// on it alone.
#[test]
fn the_seed_picks_the_hiss_the_dropouts_and_the_drift() {
    let input = sine_wave(440.0, 0.25, 96_000);
    for changed in [Tape::HISS, Tape::DROPOUTS, Tape::WOW] {
        let play = |seed: f32| {
            let most = TAPE.params[changed].max;
            render(&mut module(&[(changed, most), (Tape::SEED, seed)]), &input)
        };
        let name = TAPE.params[changed].name;
        assert!(play(1.0) == play(1.0), "{name}");
        assert!(play(1.0) != play(2.0), "{name}");
    }
}

/// A new seed while the hiss, the dropouts, and the wow play makes no step.
#[test]
fn a_new_seed_makes_no_step() {
    let input = sine_wave(440.0, 0.5, 96_000);
    let settings = [(Tape::WOW, 1.0), (Tape::FLUTTER, 1.0), (Tape::DROPOUTS, 1.0)];
    let mut tape = module(&settings);
    let mut out = Vec::new();
    for (n, block) in input.chunks(4_800).enumerate() {
        tape.set_param(Tape::SEED, 1.0 + n as f32);
        out.extend(render(&mut tape, block));
    }
    let step = largest_step(&out[4_800..]);
    assert!(step < 1.1 * largest_step(&input), "{step}");
    // The sines then glide to where a Tape that began at the last seed is.
    let mut fresh = module(&settings);
    fresh.set_param(Tape::SEED, 20.0);
    fresh.reset();
    render(&mut fresh, &input);
    let rest = vec![0.0; 5 * 48_000];
    render(&mut tape, &rest);
    render(&mut fresh, &rest);
    let flutter = |tape: &Tape| {
        let mut wobble = tape.running.wobble;
        wobble.tick_parts().1
    };
    assert!((flutter(&tape) - flutter(&fresh)).abs() < 1e-10);
}

/// A copy for another voice keeps the wow and the lines, and has its own
/// hiss and dropouts.
#[test]
fn a_voice_shares_the_wow_and_has_its_own_hiss() {
    let input = sine_wave(440.0, 0.25, 24_000);
    let playing = |changes: &[(usize, f32)]| {
        let mut tape = module(changes);
        render(&mut tape, &input);
        let mut copy = module(changes);
        assert!(copy.copy_state_from(&tape));
        (tape, copy)
    };
    let (mut tape, mut copy) = playing(&[(Tape::WOW, 1.0)]);
    assert!(render_voice(&mut tape, &input, 1) == render_voice(&mut copy, &input, 2));
    let (mut tape, mut copy) = playing(&[(Tape::HISS, HISS_TOP)]);
    let (one, two) = (render_voice(&mut tape, &input, 1), render_voice(&mut copy, &input, 2));
    assert!(one[0] != two[0] && one[1] != two[1] && two[0] != two[1]);
}

/// Two seeds start their sines apart, and seed 1 starts them where the Delay
/// does, so two Tapes do not wow in step (rule 16).
#[test]
fn seeds_wow_apart() {
    assert_eq!(wobble_start(1), STARTS[0]);
    let parts = |seed: u32| -> (Vec<f64>, Vec<f64>) {
        let mut wobble = module(&[(Tape::SEED, seed as f32)]).running.wobble;
        (0..600 * 480)
            .map(|_| {
                let now = wobble.tick_parts();
                for _ in 1..100 {
                    wobble.tick();
                }
                now
            })
            .unzip()
    };
    let related = |a: &[f64], b: &[f64]| {
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
    };
    let (wow, flutter) = parts(1);
    for seed in [2, 3] {
        let (other_wow, other_flutter) = parts(seed);
        let (wows, flutters) = (related(&wow, &other_wow), related(&flutter, &other_flutter));
        assert!(wows < 0.4, "seeds 1 and {seed} wow together: {wows}");
        assert!(flutters < 0.4, "seeds 1 and {seed} flutter together: {flutters}");
    }
}

/// One mono sound comes out the same on both sides with the wow, the flutter,
/// and the dropouts at full: they share one transport, and only the hiss is a
/// side's own (rule 2).
#[test]
fn both_sides_share_one_transport() {
    let input = sine_wave(1_000.0, 0.5, 240_000);
    let settings = [(Tape::WOW, 1.0), (Tape::FLUTTER, 1.0), (Tape::DROPOUTS, 1.0)];
    let [left, right] = render_voice(&mut module(&settings), &input, 1);
    assert!(left == right);
}

/// The dry sound keeps its treble at small amounts of Wow and Flutter, where
/// its delay is a fraction of a sample (rule 11).
#[test]
fn a_little_flutter_keeps_the_dry_treble() {
    let input = sine_wave(10_000.0, 0.5, 96_000);
    for (index, amount) in [(Tape::FLUTTER, 0.1), (Tape::FLUTTER, 0.2), (Tape::WOW, 0.1)] {
        let out = render(&mut module(&[(Tape::MIX, 0.0), (index, amount)]), &input);
        let level = db(rms(&out[48_000..]) / rms(&input[48_000..]));
        assert!(level.abs() < 0.6, "{level} dB at {amount} of {index}");
    }
}

/// The hiss at 1⅞ and at 30 ips has the same level at 48, 96, and 192 kHz,
/// within 0.5 dB, as rule 13 says.
#[test]
fn the_hiss_is_as_loud_at_every_rate() {
    let level = |speed: f32, rate: f32| {
        let mut tape = module_at(rate, &[(Tape::HISS, HISS_TOP), (Tape::SPEED, speed), (Tape::BUMP, 0.0)]);
        let silence = vec![0.0; rate as usize];
        let stereo = BundleLayout::new(vec![kudelma_core::Width { voices: 1, sides: 2 }]);
        let [mut left, mut right] = [silence.clone(), silence.clone()];
        let ctx = ProcessContext::new(rate, silence.len(), &[]).with_voice(1, 16);
        let outs: &mut [&mut [f32]] = &mut [&mut left, &mut right];
        run_bundles(&mut tape, &ctx, &stereo, &[&silence, &silence], &[true], &stereo, outs);
        db(rms(&left))
    };
    for speed in [0.0, 4.0] {
        let at_48 = level(speed, 48_000.0);
        for rate in [96_000.0, 192_000.0] {
            let change = level(speed, rate) - at_48;
            assert!(change.abs() < 0.5, "{change} dB at speed {speed}, {rate} Hz");
        }
    }
}

/// Hiss modulated from its top straight to 0 rings out through its loss, and
/// the output then comes to rest.
#[test]
fn hiss_cut_by_modulation_rings_out() {
    let silence = vec![0.0; 9_600];
    let gate: Vec<f32> = (0..9_600).map(|n| if n < 4_800 { HISS_TOP } else { 0.0 }).collect();
    let mut tape = module(&[(Tape::SPEED, 0.0)]);
    let out = render_modulated(&mut tape, &silence, Tape::HISS, &gate);
    let step = largest_step(&out[4_790..4_830]);
    assert!(step <= largest_step(&out[..4_790]), "{step}");
    assert!(rms(&out[9_000..]) < 1e-4);
    // The loss still holds its state just after the cut, as it rings out.
    let mut tape = module(&[(Tape::SPEED, 0.0)]);
    render_modulated(&mut tape, &silence[..4_801], Tape::HISS, &gate[..4_801]);
    assert!(tape.running.sides[0].hiss_loss != Loss::new());
}

/// The loudest false tone of a -6 dBFS tone at 5,003 Hz at 15 ips is 40 dB
/// below it at +12 dB of Drive and 29 dB at +24 dB, as rule 6 says.
#[test]
fn hot_treble_aliases_as_the_spec_says() {
    let input = sine_wave(5_003.0, 0.5, 96_000);
    for (drive, most) in [(0.5, -39.0), (1.0, -29.0)] {
        let out = render(&mut module(&[(Tape::DRIVE, drive), (Tape::BUMP, 0.0)]), &input);
        let out = &out[48_000..];
        let own = tone(out, 5_003.0).0;
        let loudest = (5..60)
            .step_by(2)
            .map(|harmonic| (f64::from(harmonic) * 5_003.0).rem_euclid(48_000.0))
            .map(|hz| tone(out, hz.min(48_000.0 - hz)).0)
            .fold(0.0, f64::max);
        let level = db(loudest / own);
        assert!((most - 2.0..most).contains(&level), "{level} dB at Drive {drive}");
    }
}

/// Mix 0 with Wow at 0 is the input times Output, bit for bit.
#[test]
fn mix_zero_is_the_input() {
    let input = sine_wave(440.0, 0.5, 4_800);
    let out = render(&mut module(&[(Tape::MIX, 0.0), (Tape::DRIVE, 1.0)]), &input);
    assert_eq!(out, input);
}

/// A huge held input leaves only the tape's low cut ringing. At 3¾ ips, its
/// slowest, that is 3.18 Hz, so the tail falls as e^(-20 t) and is gone within
/// a second.
#[test]
fn a_huge_peak_dies_away_at_the_slowest_low_cut() {
    let mut input = vec![f32::MAX; 4_800];
    input.resize(4_800 + 48_000, 0.0);
    let out = render(&mut module(&[(Tape::SPEED, 1.0)]), &input);
    let after = |seconds: f32| f64::from(out[4_800 + (seconds * RATE) as usize].abs());
    let rate = (after(0.25) / after(0.35)).ln() / 0.1;
    assert!((rate - 20.0).abs() < 0.4, "the tail falls at {rate} per second");
    assert!(after(0.9) < 1e-6, "{}", after(0.9));
}

/// The dry sound is read at the base delay with no wobble, so at Mix 0 and
/// full Wow it is the input 3 ms late, unbent.
#[test]
fn the_dry_sound_waits_for_the_tape_without_wobbling() {
    let input = sine_wave(440.0, 0.5, 48_000);
    let out = render(&mut module(&[(Tape::MIX, 0.0), (Tape::WOW, 1.0)]), &input);
    for n in 1_000..input.len() {
        assert!((out[n] - input[n - 144]).abs() < 1e-6, "{n}");
    }
}

/// At the top the read's low-pass is nearly flat, so the module's rest loss
/// is the stage's: it is the 20 kHz filter the spec names.
#[test]
fn the_read_rests_at_20_khz() {
    let mut by_hand = svf::Svf::default();
    let coefficients = svf::Coefficients::new(20_000.0, 1.0 / BUTTERWORTH_Q, RATE);
    let mut lift = Lift::new();
    let rest = LiftCoefficients::new(0.0, SPEEDS[3].low_pass_hz, RATE);
    for x in sine_wave(5_000.0, 0.5, 480) {
        assert!((lift.tick(x, rest) - by_hand.tick(x, coefficients).low).abs() < 1e-6);
    }
}

/// The spoken line as the spec writes it.
#[test]
fn the_spoken_line_leaves_out_what_is_off() {
    let line = |changes: &[(usize, f32)]| {
        let mut params: Vec<f32> = TAPE.params.iter().map(|spec| spec.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        spoken_line(&PanelRead {
            displays: &[],
            params: &params,
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            data: &[],
            link: None,
        })
    };
    assert_eq!(line(&[]), "Tape, 15 inches per second. Drive 0 dB, hiss off.");
    assert_eq!(
        line(&[(Tape::DRIVE, 0.25), (Tape::WOW, 0.2), (Tape::FLUTTER, 0.1)]),
        "Tape, 15 inches per second. Drive +6 dB, wow 20%, flutter 10%, hiss off."
    );
    assert_eq!(
        line(&[
            (Tape::SPEED, 2.0),
            (Tape::HISS, 0.001),
            (Tape::DROPOUTS, 0.3),
            (Tape::MATCH, 0.0)
        ]),
        "Tape, 7.5 inches per second. Drive 0 dB, hiss −60.0 dB, dropouts 30%, match off."
    );
}
