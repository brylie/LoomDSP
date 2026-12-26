use super::*;
use crate::testing::{RATE, alias_share};

/// Plays `system` at `hz` for `frames` frames from its start.
fn play(system: System, hz: f64, chaos: f64, frames: usize) -> Vec<[f32; 2]> {
    let mut source = ChaoticSource::new(0, RATE);
    let dt = hz / f64::from(RATE);
    let mut t = 0.0f64;
    (0..frames)
        .map(|_| {
            t = (t + dt).fract();
            source.tick(system, t, dt, chaos)
        })
        .collect()
}

/// The root mean square of the outputs' `which` (0 is `out`, 1 is `y`).
fn rms_of(frames: &[[f32; 2]], which: usize) -> f64 {
    (frames.iter().map(|f| f64::from(f[which]).powi(2)).sum::<f64>() / frames.len() as f64).sqrt()
}

const ALL: [System; 4] = [System::Logistic, System::Henon, System::Lorenz, System::Stochastic];

/// No Chaos setting of any system is silent: each range starts where the
/// motion lasts, past the still points (oscillators.md, Chaotic source).
#[test]
fn no_setting_is_silent() {
    for system in ALL {
        for i in 0..=10 {
            let chaos = f64::from(i) / 10.0;
            let frames = play(system, 220.0, chaos, 96_000);
            let level = rms_of(&frames[72_000..], 0);
            assert!(level > 0.05, "{system:?} at Chaos {chaos}: {level}");
        }
    }
}

/// The logistic map at its default Chaos is in its cycle of 2, a two-level
/// wave at the phase's pitch: the first harmonic is the loudest, with no
/// even harmonics to speak of and the third near a third of it, as a
/// square's.
#[test]
fn the_default_plays_the_note() {
    let frames = play(System::Logistic, 375.0, 0.2, 48_000 + 8_192);
    let out: Vec<f32> = frames[48_000..].iter().map(|f| f[0]).collect();
    // 375 Hz is 64 bins of an 8,192-point FFT at 48 kHz.
    let bins = crate::testing::harmonics(&out);
    let level = |n: usize| bins[64 * n].re.hypot(bins[64 * n].im);
    assert!(
        (2..8).all(|n| level(1) > 2.5 * level(n)),
        "{:?}",
        (1..8).map(level).collect::<Vec<_>>()
    );
}

/// Filtering each map step lowers the aliasing of a periodic map by at
/// least 15 dB, at a low, a middle, and a high note.
#[test]
fn filtering_the_steps_lowers_the_aliasing() {
    for hz in [440u32, 1_760, 3_520] {
        let dt = f64::from(hz) / f64::from(RATE);
        let mut source = ChaoticSource::new(0, RATE);
        for i in 0..48_000 {
            source.tick(System::Logistic, (f64::from(i) * dt).fract(), dt, 0.2);
        }
        // The held state is the same staircase, with every step on a frame.
        let mut twin = source;
        let mut held = 0.0;
        let plain = alias_share(hz, |t| {
            twin.tick(System::Logistic, f64::from(t), dt, 0.2);
            held = twin.point().map_or(held, |p| p[0]);
            held
        });
        let filtered = alias_share(hz, |t| source.tick(System::Logistic, f64::from(t), dt, 0.2)[0]);
        let gain = 10.0 * (plain / filtered).log10();
        assert!(gain >= 15.0, "{hz} Hz: {gain:.1} dB less");
    }
}

/// A map plays [`DELAY`] samples late: its first step comes that much after
/// the state's.
#[test]
fn a_map_is_late_by_the_filter() {
    let mut source = ChaoticSource::new(0, RATE);
    let dt = 100.0 / f64::from(RATE);
    let frames: Vec<(bool, f32)> = (0..2_000)
        .map(|i| {
            let out = source.tick(System::Logistic, (f64::from(i) * dt).fract(), dt, 0.2)[0];
            (source.point().is_some(), out)
        })
        .collect();
    // The step at frame 1,200 falls on the frame itself.
    let at = 1_200;
    assert!(frames[at].0);
    let largest = (at - 5..at + 8)
        .max_by(|&a, &b| {
            let step = |i: usize| (frames[i].1 - frames[i - 1].1).abs();
            step(a).total_cmp(&step(b))
        })
        .unwrap();
    assert!((at + DELAY..=at + DELAY + 1).contains(&largest), "{largest}");
}

/// [`LORENZ_ORBIT`] is the mean number of steps between maxima of `z` at
/// ρ = 28, to within one step.
#[test]
fn the_lorenz_orbit_is_measured() {
    let flow = Lorenz::with_rho(28.0);
    let mut stepper = Stepper::new(LORENZ_START);
    let (mut last_z, mut rising, mut first, mut last, mut count) = (0.0, false, None, 0u64, 0u64);
    for i in 0..1_000_000u64 {
        let [_, _, z] = stepper.advance(&flow, LORENZ_STEP, 1.0);
        if z < last_z && rising && i > 10_000 {
            first.get_or_insert(i);
            last = i;
            count += 1;
        }
        rising = z > last_z;
        last_z = z;
    }
    let mean = (last - first.unwrap()) as f64 / (count - 1) as f64;
    assert!((mean - LORENZ_ORBIT).abs() < 1.0, "{mean}");
}

/// The fixed spans hold: Hénon's point over every Chaos, from its start,
/// stays within ±1 once scaled, and so does Lorenz's.
#[test]
fn the_spans_hold() {
    for i in 0..=20 {
        let chaos = f64::from(i) / 20.0;
        let mut henon = Henon::new(0.0, 0.0);
        let mut lorenz = Stepper::new(LORENZ_START);
        let flow = Lorenz::with_rho(lorenz_rho(chaos));
        for _ in 0..50_000 {
            let (x, y) = henon.step(henon_a(chaos), HENON_B);
            assert!(ChaoticSource::henon_span(x, y).iter().all(|v| v.abs() <= 1.0));
            let [x, y, _] = lorenz.advance(&flow, LORENZ_STEP, 1.0);
            assert!((x / 20.0).abs() <= 1.0 && (y / 30.0).abs() <= 1.0);
        }
    }
}

/// With a sync every tenth of a second, each system at each Chaos stays
/// within its pinned peak after the DC blocker.
#[test]
fn the_peak_is_pinned() {
    let mut most = 0.0f32;
    for system in ALL {
        for i in 0..=10 {
            let chaos = f64::from(i) / 10.0;
            let mut source = ChaoticSource::new(0, RATE);
            let dt = 330.0 / f64::from(RATE);
            let mut t = 0.0f64;
            for frame in 0..96_000 {
                if frame % 4_800 == 0 {
                    source.restart(system);
                    t = 0.0;
                }
                let [out, y] = source.tick(system, t, dt, chaos);
                most = most.max(out.abs()).max(y.abs());
                t = (t + dt).fract();
            }
        }
    }
    assert!(most <= PEAK, "{most}");
}

/// The peak `the_peak_is_pinned` allows.
const PEAK: f32 = 1.25;

/// A sync brings back the same wave: two restarts give the same frames.
#[test]
fn a_restart_repeats_the_wave() {
    for system in ALL {
        let mut source = ChaoticSource::new(4, RATE);
        let dt = 200.0 / f64::from(RATE);
        let mut run = || {
            source.restart(system);
            (0..2_000)
                .map(|i| source.tick(system, (f64::from(i) * dt).fract(), dt, 0.9))
                .collect::<Vec<_>>()
        };
        let (a, b) = (run(), run());
        // The DC blocker carries on, so compare the change from frame to
        // frame, which it hardly touches over 2,000 frames. The filter still
        // holds what played before the restart in the first frames, so they
        // differ.
        let step = |v: &[[f32; 2]]| v[8..].windows(2).map(|w| w[1][0] - w[0][0]).collect::<Vec<_>>();
        let (da, db) = (step(&a), step(&b));
        assert!(da.iter().zip(&db).all(|(x, y)| (x - y).abs() < 1e-3), "{system:?}");
    }
}

/// Lorenz takes at most [`LORENZ_MOST`] steps a frame, so a wild pitch
/// costs no more than a note near 8 kHz.
#[test]
fn lorenz_is_capped_per_frame() {
    let frames = play(System::Lorenz, 1.0e9, 1.0, 1_000);
    assert!(frames.iter().all(|f| f[0].is_finite()));
    assert!((LORENZ_MOST / LORENZ_ORBIT * f64::from(RATE) - 8_000.0).abs() < 100.0);
}

/// The points a source makes over `frames` frames at `hz`, with the frame
/// each came in.
fn points(system: System, hz: f64, chaos: f64, frames: usize) -> Vec<(usize, [f32; 2])> {
    let mut source = ChaoticSource::new(1, RATE);
    let dt = hz / f64::from(RATE);
    (0..frames)
        .filter_map(|i| {
            source.tick(system, (i as f64 * dt).fract(), dt, chaos);
            source.point().map(|p| (i, p))
        })
        .collect()
}

/// A map makes one point per step, two a cycle, and in its cycle of 2 the
/// points are the map's two values exactly: the filters
/// never reach them, so a scope of the state draws two dots.
#[test]
fn a_map_point_is_its_value_before_the_filters() {
    let made = points(System::Logistic, 375.0, 0.2, 12_800);
    // Two steps a cycle over 100 cycles, less the first half, which starts
    // from the value the source was primed with.
    assert_eq!(made.len(), 199);
    let late: Vec<[f32; 2]> = made[100..].iter().map(|&(_, p)| p).collect();
    let mut distinct = late.clone();
    distinct.sort_by(|a, b| a.partial_cmp(b).unwrap());
    distinct.dedup();
    assert_eq!(distinct.len(), 2, "a cycle of 2 is two points: {distinct:?}");
    // The return map: each point's y is the other point's x.
    assert_eq!(distinct[0][1], distinct[1][0]);
    let r = logistic_r(0.2);
    let x = |v: f32| (f64::from(v) + 1.0) / 2.0;
    let next = r * x(distinct[0][0]) * (1.0 - x(distinct[0][0]));
    assert!((next - x(distinct[1][0])).abs() < 1e-6, "on the map");
}

/// A flow and the wave make a point every frame, and the wave's is the
/// polygon without its rounding.
#[test]
fn a_flow_and_the_wave_make_a_point_every_frame() {
    for system in [System::Lorenz, System::Stochastic] {
        assert_eq!(points(system, 220.0, 0.5, 1000).len(), 1000);
    }
    let mut source = ChaoticSource::new(1, RATE);
    let mut wave = crate::systems::stochastic::Stochastic::new(1);
    let dt = 3000.0 / f64::from(RATE);
    for i in 0..400 {
        let t = (i as f64 * dt).fract();
        if i > 0 && t < ((i - 1) as f64 * dt).fract() {
            wave.wrap(0.0);
        }
        source.tick(System::Stochastic, t, dt, 0.0);
        let [x, _] = source.point().unwrap();
        assert_eq!(x, wave.read(t, 0.0) as f32, "frame {i}");
    }
}

/// The settled values of a map are the very steps the sound plays: from the
/// same start, bit for bit, in the cycle of 2, the cycle of 4, and chaos.
#[test]
fn the_settled_values_are_the_steps_the_sound_plays() {
    const WARM_UP: usize = 200;
    for system in [System::Logistic, System::Henon] {
        for chaos in [0.0, 0.2, 0.45, 0.9, 1.0] {
            let mut source = ChaoticSource::new(0, RATE);
            let dt = 1_000.0 / f64::from(RATE);
            let mut t = 0.0f64;
            let mut played = Vec::new();
            while played.len() < WARM_UP + 24 {
                t = (t + dt).fract();
                source.tick(system, t, dt, chaos);
                played.extend(source.point().map(|[out, _]| out));
            }
            let mut settled_on = [0.0; 24];
            assert!(settled(system, chaos, WARM_UP, &mut settled_on));
            assert_eq!(settled_on, played[WARM_UP..], "{system:?} at Chaos {chaos}");
        }
    }
}

/// A flow and the stochastic wave are no maps: nothing is filled.
#[test]
fn only_a_map_settles() {
    for system in [System::Lorenz, System::Stochastic] {
        let mut out = [7.0; 4];
        assert!(!settled(system, 0.5, 10, &mut out));
        assert_eq!(out, [7.0; 4]);
    }
}
