//! Acceptance tests of the Reverb (`core.fx.reverb`), through the module API
//! (`docs/design/reverb.md`, Acceptance criteria). The network's parts have
//! their own tests in `kudelma-dsp` (`reverb`), and the module's running state
//! its unit tests.

use kudelma_core::{ParamKey, input, output, param};
use kudelma_dsp::filter::svf::{Coefficients, Svf};
use kudelma_modules::fx::reverb::REVERB;
use kudelma_modules::{fx, io, level, lfo, osc, phase};
use kudelma_test::{Harness, Render, Signal};

const RATE: f32 = 48_000.0;

/// Room, Hall, Plate, and Cloud, by number, with their names.
const MODES: [(f32, &str); 4] = [(0.0, "Room"), (1.0, "Hall"), (2.0, "Plate"), (3.0, "Cloud")];

/// Every mode, by number, with their names.
const EVERY_MODE: [(f32, &str); 6] = [
    (0.0, "Room"),
    (1.0, "Hall"),
    (2.0, "Plate"),
    (3.0, "Cloud"),
    (4.0, "Spring"),
    (5.0, "Shimmer"),
];

/// Rule 16's largest wet value for full-scale input, by mode number.
const LARGEST_WET: [f32; 6] = [118.1, 120.6, 113.1, 113.1, 59.2, 120.6];

/// A one-sample impulse of `size` at frame 0.
fn impulse(size: f32) -> Signal {
    Signal::from_fn(move |frame| if frame == 0 { size } else { 0.0 })
}

/// White noise from `seed` at level `level` at frame `frame`: a hash of the
/// frame, so any frame can be asked for.
fn noise_at(seed: u32, level: f32, frame: usize) -> f32 {
    let mut x = (frame as u32).wrapping_mul(0x9E37_79B9) ^ seed.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    ((x as f32 / u32::MAX as f32) * 2.0 - 1.0) * level
}

/// White noise from `seed` at level `level`.
fn noise(seed: u32, level: f32) -> Signal {
    Signal::from_fn(move |frame| noise_at(seed, level, frame))
}

/// A Reverb in `mode` with only the wet part heard, no pre-delay, and no
/// modulation, so a decay can be measured.
fn wet(mode: f32, seconds: f64) -> Harness {
    Harness::new(&REVERB)
        .sample_rate(RATE)
        .seconds(seconds)
        .param(param!(REVERB, "mode"), mode)
        .param(param!(REVERB, "pre_delay"), 0.0)
        .param(param!(REVERB, "modulation"), 0.0)
        .param(param!(REVERB, "mix"), 1.0)
}

/// One side of `out`.
fn side(render: &Render, side: usize) -> &[f32] {
    render.voice_output(output!(REVERB, "out"), 0, side)
}

/// The root mean square of `signal`.
fn rms(signal: &[f32]) -> f64 {
    (signal.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / signal.len() as f64).sqrt()
}

/// `signal` through a fourth-order band-pass at `hz`, two state-variable
/// sections of damping `damping` each. Damping 1.0 gives about an octave,
/// and 0.33 about a third of an octave.
fn band(signal: &[f32], hz: f32, damping: f32) -> Vec<f32> {
    band_at(signal, hz, damping, RATE)
}

/// [`band`] for a signal at `rate`.
fn band_at(signal: &[f32], hz: f32, damping: f32, rate: f32) -> Vec<f32> {
    let coefficients = Coefficients::new(hz, damping, rate);
    let mut sections = [Svf::new(), Svf::new()];
    signal
        .iter()
        .map(|&x| sections.iter_mut().fold(x, |x, svf| svf.tick(x, coefficients).band))
        .collect()
}

/// The decay time of `signal` in seconds: Schroeder's backward integral of
/// its energy, with a line fitted by least squares over the stretch from
/// 5 dB below its start to `deepest` dB, scaled to 60 dB.
fn decay_time(signal: &[f32], deepest: f64) -> f64 {
    decay_time_at(signal, deepest, RATE)
}

/// [`decay_time`] for a signal at `rate`.
fn decay_time_at(signal: &[f32], deepest: f64, rate: f32) -> f64 {
    let mut remaining = 0.0f64;
    let mut curve: Vec<f64> = signal
        .iter()
        .rev()
        .map(|&x| {
            remaining += f64::from(x).powi(2);
            remaining
        })
        .collect();
    curve.reverse();
    let total = curve[0];
    let points: Vec<(f64, f64)> = curve
        .iter()
        .enumerate()
        .map(|(n, &energy)| (n as f64 / f64::from(rate), 10.0 * (energy / total).log10()))
        .filter(|&(_, db)| (deepest..=-5.0).contains(&db))
        .collect();
    let count = points.len() as f64;
    let (mean_t, mean_db) = points
        .iter()
        .fold((0.0, 0.0), |(t, db), &(pt, pdb)| (t + pt / count, db + pdb / count));
    let (covariance, variance) = points.iter().fold((0.0, 0.0), |(c, v), &(t, db)| {
        (c + (t - mean_t) * (db - mean_db), v + (t - mean_t).powi(2))
    });
    -60.0 / (covariance / variance)
}

/// The impulse response of `mode` at `decay`, long enough to measure: a
/// tail of 1.5 times the decay, held to 10 s for the longest.
fn impulse_response(mode: f32, decay: f32, changes: &[(ParamKey, f32)]) -> Render {
    let seconds = (1.5 * f64::from(decay)).min(10.0);
    let mut harness = wet(mode, seconds).param(param!(REVERB, "decay"), decay);
    for &(name, value) in changes {
        harness = harness.param(name, value);
    }
    harness
        .stereo_input(input!(REVERB, "in"), [impulse(1.0), impulse(1.0)])
        .render()
}

/// How deep a tail of `decay` can be measured in a render of
/// [`impulse_response`]: to 35 dB down, or half the fall the render holds,
/// so the cut-off end of the integral bends the curve by under 0.3 dB.
fn deepest(decay: f32) -> f64 {
    let seconds = (1.5 * f64::from(decay)).min(10.0);
    (-60.0 * seconds / f64::from(decay) / 2.0).max(-35.0)
}

/// In `mode`, at decays of 0.5, 2.8, and 20 s, with modulation 0, the
/// impulse response's energy in the octave at 250 Hz falls 60 dB in the
/// decay within 10% (rule 11).
fn tail_at_250_hz_falls_in_the_decay((mode, name): (f32, &str)) {
    for decay in [0.5, 2.8, 20.0] {
        let render = impulse_response(mode, decay, &[]);
        for side_index in 0..2 {
            let low = band(side(&render, side_index), 250.0, 1.0);
            let measured = decay_time(&low, deepest(decay));
            assert!(
                (measured / f64::from(decay) - 1.0).abs() < 0.1,
                "{name}, {decay} s, side {side_index}: {measured} s at 250 Hz"
            );
        }
    }
}

/// The 250 Hz tail in each mode, one test each, so they run in parallel.
mod the_tail_at_250_hz_falls_in_the_decay {
    use super::*;

    const _: () = assert!(MODES.len() == 4, "one test per case");

    /// Room.
    #[test]
    fn room() {
        tail_at_250_hz_falls_in_the_decay(MODES[0]);
    }

    /// Hall.
    #[test]
    fn hall() {
        tail_at_250_hz_falls_in_the_decay(MODES[1]);
    }

    /// Plate.
    #[test]
    fn plate() {
        tail_at_250_hz_falls_in_the_decay(MODES[2]);
    }

    /// Cloud.
    #[test]
    fn cloud() {
        tail_at_250_hz_falls_in_the_decay(MODES[3]);
    }
}

/// Cloud at diffusion 100%, whose all-passes in the lines lengthen each
/// pass, falls 60 dB at 250 Hz in the decay within 10% at 0.5, 2.8, and
/// 20 s at size 70%. From 1 s it is within 5%, pinned at 1 s, size 100%,
/// and 44.1 kHz, where the lines are longest against the decay, at
/// diffusion 70% and 100% (rules 10 and 11).
#[test]
fn cloud_at_full_diffusion_falls_in_the_decay() {
    let mut cases: Vec<(f32, f32, f32, f32, f64)> = [0.5, 2.8, 20.0].map(|decay| (decay, 1.0, 0.7, RATE, 0.1)).to_vec();
    cases.push((1.0, 0.7, 1.0, 44_100.0, 0.05));
    cases.push((1.0, 1.0, 1.0, 44_100.0, 0.05));
    for (decay, diffusion, size, rate, within) in cases {
        for (side_index, measured) in cloud_decay(decay, diffusion, size, rate).into_iter().enumerate() {
            assert!(
                (measured / f64::from(decay) - 1.0).abs() < within,
                "{decay} s, diffusion {diffusion}, size {size}, {rate} Hz, side {side_index}: {measured} s at 250 Hz"
            );
        }
    }
}

/// Cloud's short decays at diffusion 100% and size 100%, at 44.1 and
/// 48 kHz. At full Diffusion its input all-passes ring for about 0.4 s by
/// themselves, so a shorter decay rings longer than set (rule 10): at 0.5 s
/// the decay falls 60 dB at 250 Hz in at most 20% more than the decay and no
/// more than 10% less, and at 0.3 s in at most 1.8 times the decay.
#[test]
fn cloud_short_decays_ring_at_most_a_fifth_longer() {
    for rate in [44_100.0, 48_000.0] {
        for (side_index, measured) in cloud_decay(0.5, 1.0, 1.0, rate).into_iter().enumerate() {
            let longer = measured / 0.5 - 1.0;
            assert!(
                (-0.1..0.2).contains(&longer),
                "0.5 s, {rate} Hz, side {side_index}: {measured} s at 250 Hz"
            );
        }
        for (side_index, measured) in cloud_decay(0.3, 1.0, 1.0, rate).into_iter().enumerate() {
            assert!(
                measured <= 1.8 * 0.3,
                "0.3 s, {rate} Hz, side {side_index}: {measured} s at 250 Hz"
            );
        }
    }
}

/// Cloud's decay time on each side at 250 Hz, measured from its impulse
/// response at `decay`, `diffusion`, `size`, and `rate`.
fn cloud_decay(decay: f32, diffusion: f32, size: f32, rate: f32) -> [f64; 2] {
    let seconds = (1.5 * f64::from(decay)).min(10.0);
    let render = wet(3.0, seconds)
        .sample_rate(rate)
        .param(param!(REVERB, "decay"), decay)
        .param(param!(REVERB, "diffusion"), diffusion)
        .param(param!(REVERB, "size"), size)
        .stereo_input(input!(REVERB, "in"), [impulse(1.0), impulse(1.0)])
        .render();
    [0, 1].map(|side_index| {
        let low = band_at(side(&render, side_index), 250.0, 1.0, rate);
        decay_time_at(&low, deepest(decay), rate)
    })
}

/// Hall at decay 2.8 s with the default modulation, 25%, still falls 60 dB
/// at 250 Hz in the decay within 10%: the moving lengths leave the decay
/// alone (rule 12).
#[test]
fn modulation_leaves_the_decay_alone() {
    let render = impulse_response(1.0, 2.8, &[(param!(REVERB, "modulation"), 0.25)]);
    for side_index in 0..2 {
        let low = band(side(&render, side_index), 250.0, 1.0);
        let measured = decay_time(&low, deepest(2.8));
        assert!(
            (measured / 2.8 - 1.0).abs() < 0.1,
            "side {side_index}: {measured} s at 250 Hz"
        );
    }
}

/// The decay of `mode` at `hz` with `changes` set: a sine at `hz` played
/// for 1.5 s and faded out over 50 ms, so only the network's modes near `hz`
/// ring on, then the tail in the third of an octave around `hz`, from 100 ms
/// after the burst, once the early taps have passed. A tail
/// excited by an impulse holds every frequency, and in one band the slower
/// ones beside it outlast the band's own once it has fallen 20 dB.
fn burst_decay(mode: f32, hz: f32, changes: &[(ParamKey, f32)]) -> f64 {
    let (playing, fade) = (1.5, 0.05);
    let end = ((playing + fade) * f64::from(RATE)) as usize;
    let burst = || {
        Signal::from_fn(move |frame| {
            let t = frame as f64 / f64::from(RATE);
            let level = if t < playing {
                1.0
            } else if t < playing + fade {
                0.5 + 0.5 * (core::f64::consts::PI * (t - playing) / fade).cos()
            } else {
                0.0
            };
            (0.5 * level * (core::f64::consts::TAU * f64::from(hz) * t).sin()) as f32
        })
    };
    let mut harness = wet(mode, playing + fade + 2.5).param(param!(REVERB, "decay"), 2.8);
    for &(name, value) in changes {
        harness = harness.param(name, value);
    }
    let render = harness.stereo_input(input!(REVERB, "in"), [burst(), burst()]).render();
    let tail = band(side(&render, 0), hz, 0.33);
    // The early taps play copies of the burst for up to 80 ms after it
    // stops, and then end: their fall is not the tail's.
    let late = end + (0.1 * RATE) as usize;
    decay_time(&tail[late..], -35.0)
}

/// At damping 100%, size 70%, decay 2.8 s, and modulation 0, measured in
/// third-octave bands: the decay at 5 kHz is a tenth of the decay at 250 Hz
/// within 15%, and the decay at 250 Hz is within 10% of 2.8 s (rule 11).
#[test]
fn full_damping_makes_highs_fade_ten_times_faster() {
    let changes = [(param!(REVERB, "damping"), 1.0), (param!(REVERB, "size"), 0.7)];
    for (mode, name) in MODES {
        let low = burst_decay(mode, 250.0, &changes);
        let high = burst_decay(mode, 5_000.0, &changes);
        assert!((low / 2.8 - 1.0).abs() < 0.1, "{name}: {low} s at 250 Hz");
        assert!(
            (high / low / 0.1 - 1.0).abs() < 0.15,
            "{name}: {high} s at 5 kHz against {low} s at 250 Hz"
        );
    }
}

/// How long [`bounded_and_falling`] plays noise. The test checks that the
/// level has settled by then: the RMS of the 4 s before the stop is within
/// 0.5 dB of the RMS of the 4 s before those, so a longer input stores no
/// more. Each window holds two whole cycles of the swept size. Spring is
/// allowed 1 dB: its few strong modes move its level by up to 0.7 dB from
/// one 4 s window to the next, and by as much over a 60 s input, long after
/// it has stopped rising.
const PLAYING: f64 = 20.0;

/// How long [`bounded_and_falling`] renders after the input stops: long
/// enough for the tail to fall well over 32 dB, so a tail that falls at
/// first and then stalls fails.
const FALLING: f64 = 66.0;

/// The time a tail falls 60 dB, from the slope of a straight line fitted to
/// its level in dB, one second at a time, over the whole of `signal`. A tail
/// that held its level would read as no slope at all, so, unlike the slope
/// of an energy decay curve, which dives where the signal ends, this one
/// cannot pass a tail that does not fall.
fn fall_time(signal: &[f32]) -> f64 {
    let second = RATE as usize;
    let points: Vec<(f64, f64)> = (0..signal.len() / second)
        .map(|n| {
            let chunk = &signal[n * second..(n + 1) * second];
            (n as f64, 20.0 * rms(chunk).max(1e-30).log10())
        })
        .collect();
    let count = points.len() as f64;
    let (mean_t, mean_db) = points
        .iter()
        .fold((0.0, 0.0), |(t, db), &(pt, pdb)| (t + pt / count, db + pdb / count));
    let (covariance, variance) = points.iter().fold((0.0, 0.0), |(c, v), &(t, db)| {
        (c + (t - mean_t) * (db - mean_db), v + (t - mean_t).powi(2))
    });
    -60.0 / (covariance / variance)
}

/// Full-scale stereo noise for [`PLAYING`] at decay 60 s, output +24 dB, and
/// mix 1, in `mode`, Shimmer at Shimmer 100%, the worst case for its loop,
/// with Size held or, if `swept`, swept by a 0.5 Hz sine from 0 to 100%
/// through the input and the tail: every output sample is finite and within
/// rule 16's bound for its mode, and the level has settled before the input
/// stops. After the input stops, the tail falls 60 dB within the decay plus
/// 10%, and Shimmer's within twice the decay (rule 18), by the slope of its
/// level over the 65 s from 1 s after the stop, once the soft limit has let
/// go of the lines. In every mode the RMS of the last second is at least
/// 32 dB below the RMS of the second after the stop.
fn bounded_and_falling(mode: f32, swept: bool) {
    let (_, name) = EVERY_MODE[mode as usize];
    let stop = (PLAYING * f64::from(RATE)) as usize;
    let stopping =
        |seed: u32| Signal::from_fn(move |frame| if frame < stop { noise_at(seed, 1.0, frame) } else { 0.0 });
    let mut harness = Harness::new(&REVERB)
        .sample_rate(RATE)
        .seconds(PLAYING + FALLING)
        .param(param!(REVERB, "mode"), mode)
        .param(param!(REVERB, "decay"), 60.0)
        .param(param!(REVERB, "output"), 3.981072)
        .param(param!(REVERB, "mix"), 1.0)
        .param(param!(REVERB, "shimmer"), 1.0)
        .stereo_input(input!(REVERB, "in"), [stopping(1), stopping(2)]);
    if swept {
        for step in 0..((PLAYING + FALLING) * 100.0) as usize {
            let seconds = step as f64 / 100.0;
            let size = 0.5 - 0.5 * (core::f64::consts::TAU * 0.5 * seconds).cos();
            harness = harness.param_at(seconds, param!(REVERB, "size"), size as f32);
        }
    }
    let render = harness.render();
    // At mix 1 the dry part is gone: cos(π/2) is 0 in f32 to 4e-8.
    let bound = 10f32.powf(12.0 / 20.0) * (4e-8 + LARGEST_WET[mode as usize]);
    let second = RATE as usize;
    for side_index in 0..2 {
        let signal = side(&render, side_index);
        let settling = rms(&signal[stop - 8 * second..stop - 4 * second]);
        let settled = rms(&signal[stop - 4 * second..stop]);
        let change = 20.0 * (settled / settling).log10();
        let within = if name == "Spring" { 1.0 } else { 0.5 };
        assert!(
            change.abs() < within,
            "{name}, swept {swept}, side {side_index}: the level moves {change} dB in the last 8 s of the input"
        );
        for (frame, &x) in signal.iter().enumerate() {
            assert!(
                x.is_finite() && x.abs() <= bound,
                "{name}, swept {swept}, side {side_index}, frame {frame}: {x} against {bound}"
            );
        }
        let measured = fall_time(&signal[stop + second..]);
        let most = if name == "Shimmer" { 120.0 } else { 66.0 };
        assert!(
            (0.0..most).contains(&measured),
            "{name}, swept {swept}, side {side_index}: the tail falls 60 dB in {measured} s"
        );
        let after_stop = rms(&signal[stop..stop + second]);
        let last = rms(&signal[signal.len() - second..]);
        let fall = 20.0 * (after_stop / last.max(1e-30)).log10();
        assert!(
            fall >= 32.0,
            "{name}, swept {swept}, side {side_index}: the last second is only {fall} dB below the first after the stop"
        );
    }
}

/// [`bounded_and_falling`] in each mode, with Size held and swept, one test
/// each, so the test runner spreads the twelve renders over its cores.
mod the_output_is_bounded_and_the_tail_falls_at_the_longest_decay {
    use super::bounded_and_falling;

    const _: () = assert!(super::EVERY_MODE.len() == 6, "one test per case");

    /// Room, Size held.
    #[test]
    fn room() {
        bounded_and_falling(0.0, false);
    }

    /// Room, Size swept.
    #[test]
    fn room_swept() {
        bounded_and_falling(0.0, true);
    }

    /// Hall, Size held.
    #[test]
    fn hall() {
        bounded_and_falling(1.0, false);
    }

    /// Hall, Size swept.
    #[test]
    fn hall_swept() {
        bounded_and_falling(1.0, true);
    }

    /// Plate, Size held.
    #[test]
    fn plate() {
        bounded_and_falling(2.0, false);
    }

    /// Plate, Size swept.
    #[test]
    fn plate_swept() {
        bounded_and_falling(2.0, true);
    }

    /// Cloud, Size held.
    #[test]
    fn cloud() {
        bounded_and_falling(3.0, false);
    }

    /// Cloud, Size swept.
    #[test]
    fn cloud_swept() {
        bounded_and_falling(3.0, true);
    }

    /// Spring, Size held.
    #[test]
    fn spring() {
        bounded_and_falling(4.0, false);
    }

    /// Spring, Size swept.
    #[test]
    fn spring_swept() {
        bounded_and_falling(4.0, true);
    }

    /// Shimmer, Size held.
    #[test]
    fn shimmer() {
        bounded_and_falling(5.0, false);
    }

    /// Shimmer, Size swept.
    #[test]
    fn shimmer_swept() {
        bounded_and_falling(5.0, true);
    }
}

/// A mono input at mix 1 gives a stereo output whose two sides correlate
/// below 0.5, in every mode (rule 5). A mono cable reads on both sides, so
/// the same noise on both is a mono input.
#[test]
fn a_mono_input_spreads_across_both_sides() {
    for (mode, name) in EVERY_MODE {
        let render = Harness::new(&REVERB)
            .sample_rate(RATE)
            .seconds(2.0)
            .param(param!(REVERB, "mode"), mode)
            .param(param!(REVERB, "mix"), 1.0)
            .stereo_input(input!(REVERB, "in"), [noise(3, 0.5), noise(3, 0.5)])
            .render();
        let start = RATE as usize / 2;
        let (left, right) = (&side(&render, 0)[start..], &side(&render, 1)[start..]);
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(&x, &y)| f64::from(x) * f64::from(y)).sum::<f64>();
        let correlation = dot(left, right) / (dot(left, left) * dot(right, right)).sqrt();
        assert!(correlation.abs() < 0.5, "{name}: the sides correlate {correlation}");
    }
}

/// The mix is equal power: at mix 0.5 the output's power is the mean of the
/// dry and the wet, within 0.2 dB, because the reverb is uncorrelated with
/// the sound now (rule 2).
fn mix_is_equal_power((mode, name): (f32, &str)) {
    let power = |mix: f32| {
        let render = Harness::new(&REVERB)
            .sample_rate(RATE)
            .seconds(4.0)
            .param(param!(REVERB, "mode"), mode)
            .param(param!(REVERB, "mix"), mix)
            .stereo_input(input!(REVERB, "in"), [noise(4, 0.3), noise(5, 0.3)])
            .render();
        rms(&side(&render, 0)[RATE as usize * 2..]).powi(2)
    };
    let (dry, half, wet) = (power(0.0), power(0.5), power(1.0));
    let db = 10.0 * (half / ((dry + wet) / 2.0)).log10();
    assert!(db.abs() < 0.2, "{name}: {db} dB from the mean of dry and wet");
}

/// The equal-power mix in each mode, one test each, so they run in parallel.
mod the_mix_is_equal_power {
    use super::*;

    const _: () = assert!(EVERY_MODE.len() == 6, "one test per case");

    /// Room.
    #[test]
    fn room() {
        mix_is_equal_power(EVERY_MODE[0]);
    }

    /// Hall.
    #[test]
    fn hall() {
        mix_is_equal_power(EVERY_MODE[1]);
    }

    /// Plate.
    #[test]
    fn plate() {
        mix_is_equal_power(EVERY_MODE[2]);
    }

    /// Cloud.
    #[test]
    fn cloud() {
        mix_is_equal_power(EVERY_MODE[3]);
    }

    /// Spring.
    #[test]
    fn spring() {
        mix_is_equal_power(EVERY_MODE[4]);
    }

    /// Shimmer.
    #[test]
    fn shimmer() {
        mix_is_equal_power(EVERY_MODE[5]);
    }
}

/// Spring at decays of 1, 2.8, and 20 s at sizes 0, 70, and 100%, and at
/// 0.5 s at sizes 0 and 70%, with modulation 0: the impulse response's
/// energy in the octave at 250 Hz falls 60 dB in the decay within 10%,
/// since each loop's gain is set for its round trip plus its cascade's
/// delay at 0 Hz (rule 17). At 0.5 s and full size only six echoes of the
/// low loop fall within the measurement, which then reads about 11% long.
fn spring_falls_in_the_decay_at_250_hz(size: f32) {
    let mut decays = vec![1.0, 2.8, 20.0];
    if size < 1.0 {
        decays.push(0.5);
    }
    for decay in decays {
        let render = impulse_response(4.0, decay, &[(param!(REVERB, "size"), size)]);
        for side_index in 0..2 {
            let low = band(side(&render, side_index), 250.0, 1.0);
            let measured = decay_time(&low, deepest(decay));
            assert!(
                (measured / f64::from(decay) - 1.0).abs() < 0.1,
                "size {size}, {decay} s, side {side_index}: {measured} s at 250 Hz"
            );
        }
    }
}

/// Spring at 250 Hz at each size, one test each, so they run in parallel.
mod spring_falls_in_the_decay_at_250_hz {
    use super::*;

    /// Size 0%, with 0.5 s.
    #[test]
    fn size_0() {
        spring_falls_in_the_decay_at_250_hz(0.0);
    }

    /// Size 70%, with 0.5 s.
    #[test]
    fn size_70() {
        spring_falls_in_the_decay_at_250_hz(0.7);
    }

    /// Size 100%, without 0.5 s.
    #[test]
    fn size_100() {
        spring_falls_in_the_decay_at_250_hz(1.0);
    }
}

/// Spring at 44.1 and 96 kHz, at decays of 1 and 2.8 s and sizes 0 and 100%,
/// with modulation 0: the decay at 250 Hz is within 10% of `decay`, as at
/// 48 kHz, since the stretches, the stage counts, and the round trips are set
/// from the rate (rule 17).
#[test]
fn spring_falls_in_the_decay_at_other_rates() {
    for rate in [44_100.0, 96_000.0] {
        for size in [0.0, 1.0] {
            for decay in [1.0f32, 2.8] {
                let render = wet(4.0, 1.5 * f64::from(decay))
                    .sample_rate(rate)
                    .param(param!(REVERB, "decay"), decay)
                    .param(param!(REVERB, "size"), size)
                    .stereo_input(input!(REVERB, "in"), [impulse(1.0), impulse(1.0)])
                    .render();
                for side_index in 0..2 {
                    let low = band_at(side(&render, side_index), 250.0, 1.0, rate);
                    let measured = decay_time_at(&low, deepest(decay), rate);
                    assert!(
                        (measured / f64::from(decay) - 1.0).abs() < 0.1,
                        "{rate} Hz, size {size}, {decay} s, side {side_index}: {measured} s at 250 Hz"
                    );
                }
            }
        }
    }
}

/// The energy left after each frame of `signal`, in dB below its total:
/// Schroeder's backward integral.
fn energy_left_db(signal: &[f32]) -> Vec<f64> {
    let mut remaining = 0.0f64;
    let mut curve: Vec<f64> = signal
        .iter()
        .rev()
        .map(|&x| {
            remaining += f64::from(x).powi(2);
            remaining
        })
        .collect();
    curve.reverse();
    let total = curve[0];
    curve.iter().map(|&energy| 10.0 * (energy / total).log10()).collect()
}

/// Shimmer at damping 0 and Shimmer 100%: at each interval, at 70% size
/// and decays of 0.3, 1, 3, and 10 s, and at the shortest decay, 0.1 s, at
/// sizes 0, 70, and 100%, the tail after an impulse falls 60 dB within 2.5
/// times the decay or 0.6 s, whichever is longer, below 1 s, and within
/// twice the decay from 1 s up (rule 18). The fall is read where the energy
/// left is 60 dB below the total, on each side. The render runs 1.5 times
/// that bound, and the energy left at 1.4 times it must be 70 dB down, so
/// the end of the render cuts off nothing that would move the reading.
/// Without the path's 150 Hz high-pass, octave up at 3 s never falls 60 dB,
/// so this test also holds the high-pass.
fn shimmer_falls_60_db((interval, name): (f32, &str), cases: &[(f32, f32)]) {
    for &(decay, size) in cases {
        let limit = if decay < 1.0 {
            (2.5 * f64::from(decay)).max(0.6)
        } else {
            2.0 * f64::from(decay)
        };
        let render = wet(5.0, 1.5 * limit)
            .param(param!(REVERB, "decay"), decay)
            .param(param!(REVERB, "size"), size)
            .param(param!(REVERB, "damping"), 0.0)
            .param(param!(REVERB, "shimmer"), 1.0)
            .param(param!(REVERB, "interval"), interval)
            .stereo_input(input!(REVERB, "in"), [impulse(1.0), impulse(1.0)])
            .render();
        for side_index in 0..2 {
            let left = energy_left_db(side(&render, side_index));
            let fall = left
                .iter()
                .position(|&db| db <= -60.0)
                .map(|n| n as f64 / f64::from(RATE));
            let at_end = left[(1.4 * limit * f64::from(RATE)) as usize];
            assert!(
                fall.is_some_and(|fall| fall <= limit) && at_end <= -70.0,
                "{name}, {decay} s, size {size}, side {side_index}: falls 60 dB at {fall:?} s against {limit} s, {at_end} dB left at 1.4 times that"
            );
        }
    }
}

/// Shimmer's intervals, by number, with their names.
const SHIMMER_INTERVALS: [(f32, &str); 3] = [(0.0, "octave up"), (1.0, "fifth up"), (2.0, "octave down")];

/// The decays and sizes of [`shimmer_falls_60_db`] below 10 s.
const SHORT_SHIMMER_DECAYS: [(f32, f32); 6] = [(0.1, 0.0), (0.1, 0.7), (0.1, 1.0), (0.3, 0.7), (1.0, 0.7), (3.0, 0.7)];

/// [`shimmer_falls_60_db`] at each interval, the 10 s decay apart, one test each, so they run in parallel.
mod shimmer_falls_60_db_within_twice_the_decay_or_0_6_s {
    use super::*;

    const _: () = assert!(SHIMMER_INTERVALS.len() == 3, "one test per case");

    /// Octave up, decays up to 3 s.
    #[test]
    fn octave_up() {
        shimmer_falls_60_db(SHIMMER_INTERVALS[0], &SHORT_SHIMMER_DECAYS);
    }

    /// Octave up, decay 10 s, the longest render.
    #[test]
    fn octave_up_at_10_s() {
        shimmer_falls_60_db(SHIMMER_INTERVALS[0], &[(10.0, 0.7)]);
    }

    /// Fifth up, decays up to 3 s.
    #[test]
    fn fifth_up() {
        shimmer_falls_60_db(SHIMMER_INTERVALS[1], &SHORT_SHIMMER_DECAYS);
    }

    /// Fifth up, decay 10 s, the longest render.
    #[test]
    fn fifth_up_at_10_s() {
        shimmer_falls_60_db(SHIMMER_INTERVALS[1], &[(10.0, 0.7)]);
    }

    /// Octave down, decays up to 3 s.
    #[test]
    fn octave_down() {
        shimmer_falls_60_db(SHIMMER_INTERVALS[2], &SHORT_SHIMMER_DECAYS);
    }

    /// Octave down, decay 10 s, the longest render.
    #[test]
    fn octave_down_at_10_s() {
        shimmer_falls_60_db(SHIMMER_INTERVALS[2], &[(10.0, 0.7)]);
    }
}

/// The energy of `signal` within `width` Hz of `hz`: the power of a
/// Hann-windowed DFT, summed over the bins in that range.
fn line_energy(signal: &[f32], hz: f64, width: f64) -> f64 {
    let n = signal.len();
    let spacing = f64::from(RATE) / n as f64;
    let windowed: Vec<f64> = signal
        .iter()
        .enumerate()
        .map(|(i, &x)| f64::from(x) * (0.5 - 0.5 * (core::f64::consts::TAU * i as f64 / n as f64).cos()))
        .collect();
    let first = ((hz - width) / spacing).ceil() as usize;
    let last = ((hz + width) / spacing).floor() as usize;
    (first..=last)
        .map(|bin| {
            let step = core::f64::consts::TAU * bin as f64 / n as f64;
            let (re, im) = windowed.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, &x)| {
                (re + x * (step * i as f64).cos(), im - x * (step * i as f64).sin())
            });
            re * re + im * im
        })
        .sum()
}

/// Shimmer moves the tail by its interval: after a 50 ms burst at 500 Hz,
/// the tail from 0.3 to 1.5 s holds a line at the interval's ratio times
/// 500 Hz, 1000, 750, or 250 Hz, at least 10 dB stronger than the other two
/// intervals' tails hold there (rule 18). Each line is summed over ±40 Hz,
/// since the shifter's heads spread it into side lines 17 to 33 Hz apart.
/// So a fifth up cannot pass for an octave up, as a third-octave band
/// would let it.
#[test]
fn shimmer_moves_the_tail_by_its_interval() {
    let burst = || {
        Signal::from_fn(|frame| {
            if frame < (0.05 * RATE) as usize {
                0.5 * (core::f32::consts::TAU * 500.0 * frame as f32 / RATE).sin()
            } else {
                0.0
            }
        })
    };
    let tail = |interval: f32| {
        wet(5.0, 1.5)
            .param(param!(REVERB, "shimmer"), 1.0)
            .param(param!(REVERB, "interval"), interval)
            .stereo_input(input!(REVERB, "in"), [burst(), burst()])
            .render()
    };
    let lines = [(0.0, 1000.0), (1.0, 750.0), (2.0, 250.0)];
    let tails = lines.map(|(interval, _)| tail(interval));
    let from = (0.3 * RATE) as usize;
    for (own, &(interval, hz)) in lines.iter().enumerate() {
        for side_index in 0..2 {
            let energy = |render: &Render| line_energy(&side(render, side_index)[from..], hz, 40.0);
            let mine = energy(&tails[own]);
            for (other, &(other_interval, _)) in lines.iter().enumerate().filter(|&(other, _)| other != own) {
                let lead = 10.0 * (mine / energy(&tails[other])).log10();
                assert!(
                    lead >= 10.0,
                    "interval {interval}, side {side_index}: its line at {hz} Hz is only {lead} dB above interval {other_interval}'s"
                );
            }
        }
    }
}

/// With Shimmer at 0%, Shimmer sounds exactly as Hall, with the modulation
/// on, at every interval: it has Hall's shape and taps, and its path adds
/// nothing (reverb.md, rule 18, and the help page's note).
#[test]
fn shimmer_at_zero_sounds_as_hall() {
    let play = |mode: f32, interval: f32| {
        wet(mode, 1.0)
            .param(param!(REVERB, "modulation"), 0.25)
            .param(param!(REVERB, "mix"), 0.4)
            .param(param!(REVERB, "shimmer"), 0.0)
            .param(param!(REVERB, "interval"), interval)
            .stereo_input(input!(REVERB, "in"), [impulse(1.0), impulse(1.0)])
            .render()
    };
    let hall = play(1.0, 0.0);
    for interval in [0.0, 1.0, 2.0] {
        let shimmer = play(5.0, interval);
        for side_index in 0..2 {
            assert!(
                side(&shimmer, side_index) == side(&hall, side_index),
                "interval {interval}, side {side_index}: Shimmer at 0% differs from Hall"
            );
        }
    }
}

/// The largest second difference of `signal` from frame `from` to `to`: how
/// sharply the waveform bends, which a jump of the read point shows as a
/// click.
fn largest_bend(signal: &[f32], from: usize, to: usize) -> f32 {
    signal[from..to]
        .windows(3)
        .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs())
        .fold(0.0, f32::max)
}

/// A 220 Hz tone at 0.5.
fn tone() -> Signal {
    Signal::from_fn(|frame| 0.5 * (std::f32::consts::TAU * 220.0 * frame as f32 / RATE).sin())
}

/// The pre-delay goes from 20 ms to 0 and back without a click. The time
/// mapping goes from 0 straight to 1 ms, so the read point would jump 48
/// samples in one; it moves at 0.5 ms per ms instead (reverb.md, Parameters).
/// In Room, Mix 1, on a 220 Hz tone, the largest second difference after
/// each change stays under 0.03, at block sizes 1, 77, and 512.
#[test]
fn the_predelay_reaches_0_without_a_click() {
    let harness = Harness::new(&REVERB)
        .sample_rate(RATE)
        .seconds(3.0)
        .input(input!(REVERB, "in"), tone())
        .param(param!(REVERB, "mode"), 0.0)
        .param(param!(REVERB, "modulation"), 0.0)
        .param(param!(REVERB, "mix"), 1.0)
        .param(param!(REVERB, "pre_delay"), 0.02)
        .param_at(1.0, param!(REVERB, "pre_delay"), 0.0)
        .param_at(2.0, param!(REVERB, "pre_delay"), 0.02);
    let render = harness.check_block_sizes();
    let left = side(&render, 0);
    let second = RATE as usize;
    for (change, at) in [("to 0", second), ("back to 20 ms", 2 * second)] {
        let bend = largest_bend(left, at - 1, at + second / 2);
        assert!(bend < 0.03, "{change}: a second difference of {bend}");
    }
}

/// An assignment that sweeps the pre-delay across its bottom does not
/// click: the engine maps it through the time mapping, so it crosses the
/// step from 1 ms to 0 twice a cycle, and the read point moves at 1 ms per
/// ms there too. A middle C at 0.02 into Room, at block sizes 1, 77, and
/// 512.
#[test]
fn an_assignment_across_the_bottom_of_the_predelay_does_not_click() {
    use kudelma_core::{EngineConfig, OutputSafety, create_engine};
    for block in [1, 77, 512] {
        let config = EngineConfig {
            output_safety: OutputSafety::Off,
            ..EngineConfig::with_sample_rate(RATE)
        };
        let mut parts = create_engine(kudelma_modules::registry(), config);
        let c = &mut parts.controller;
        let phase = c.add_module(&phase::PHASE).unwrap();
        let sine = c.add_module(&osc::OSCILLATOR).unwrap();
        c.connect_ports(
            phase,
            output!(phase::PHASE, "phase"),
            sine,
            input!(osc::OSCILLATOR, "phase"),
        )
        .unwrap();
        // Quiet, so the wet tone stays far below the engine's final clip,
        // whose corners would bend too.
        let level = c.add_module(&level::AMP).unwrap();
        c.set(level, param!(level::AMP, "gain"), 0.02).unwrap();
        c.connect_ports(sine, output!(osc::OSCILLATOR, "out"), level, input!(level::AMP, "in"))
            .unwrap();
        let reverb = c.add_module(&fx::reverb::REVERB).unwrap();
        for (key, value) in [
            (param!(fx::reverb::REVERB, "mode"), 0.0),
            (param!(fx::reverb::REVERB, "modulation"), 0.0),
            (param!(fx::reverb::REVERB, "mix"), 1.0),
            (param!(fx::reverb::REVERB, "pre_delay"), 0.005),
        ] {
            c.set(reverb, key, value).unwrap();
        }
        c.connect_ports(
            level,
            output!(level::AMP, "out"),
            reverb,
            input!(fx::reverb::REVERB, "in"),
        )
        .unwrap();
        let lfo = c.add_module(&lfo::LFO).unwrap();
        c.set(lfo, param!(lfo::LFO, "rate"), 0.5).unwrap();
        // 5 ms sits at about 0.29 of the travel, so a depth of 0.4 reaches
        // below the bottom on each cycle, and up to about 45 ms.
        c.assign(
            lfo,
            output!(lfo::LFO, "out"),
            reverb,
            param!(fx::reverb::REVERB, "pre_delay"),
            0.4,
        )
        .unwrap();
        let out = c.add_module(&io::AUDIO_OUT).unwrap();
        c.connect_ports(
            reverb,
            output!(fx::reverb::REVERB, "out"),
            out,
            input!(io::AUDIO_OUT, "in"),
        )
        .unwrap();
        c.commit().unwrap();
        let frames = 5 * RATE as usize;
        let mut left = vec![0.0; frames];
        let mut right = vec![0.0; frames];
        for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
            parts.engine.process(l, r);
        }
        let bend = largest_bend(&left, RATE as usize / 2, frames);
        // The knob test's 0.03 for a tone at 0.5, scaled to this one at 0.02.
        // Without the slew this reaches about 0.019.
        assert!(bend < 0.03 * 0.02 / 0.5, "block {block}: a second difference of {bend}");
    }
}
