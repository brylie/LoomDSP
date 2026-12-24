use super::*;
use crate::phase::Phasor;
use crate::testing::{alias_share, harmonics};
use std::f64::consts::TAU;

/// The master's frequency in the alias tests: a whole number of hertz, so the
/// synced wave repeats exactly once a second at the test's rate, and not a
/// divisor of the rate, so its wraps fall between samples.
const MASTER: u32 = 1_100;

/// The slave runs this many times faster than the master, so each restart
/// cuts its wave part way through a cycle.
const RATIO: f64 = 2.7;

/// Every shape, the pulse at a width that is not a half.
const SHAPES: [Shape; 4] = [Shape::Sine, Shape::Saw, Shape::Triangle, Shape::Pulse { width: 0.3 }];

/// The test rate, as in `crate::testing`.
const RATE: f64 = 48_000.0;

/// A slave synced to `MASTER`, as `alias_share` hears it.
fn synced(shape: Shape) -> impl FnMut(f32) -> f32 {
    let step = f64::from(MASTER) * RATIO / RATE;
    let (mut slave, mut previous) = (Synced::new(), None::<f32>);
    move |master| {
        let edge = previous
            .filter(|&p| (master - p).abs() > 0.5)
            .map(|p| edge_fraction(p, master));
        previous = Some(master);
        slave.tick(&shape, step, edge)
    }
}

/// The same slave with no band limit: the phase jumps to where the edge
/// leaves it and the wave is read there.
fn naive(shape: Shape) -> impl FnMut(f32) -> f32 {
    let step = f64::from(MASTER) * RATIO / RATE;
    let (mut phase, mut previous, mut started) = (0.0f64, 0.0f32, false);
    move |master| {
        if !started {
            started = true;
        } else if (master - previous).abs() > 0.5 {
            phase = f64::from(edge_fraction(previous, master)) * step;
        } else {
            phase = wrap(phase + step);
        }
        previous = master;
        shape.value(phase) as f32
    }
}

/// The share of alias power left: filtered over naive.
fn alias_left(shape: Shape) -> f64 {
    alias_share(MASTER, synced(shape)) / alias_share(MASTER, naive(shape))
}

/// Every synced shape keeps under 1.5% of a naive synced shape's alias power
/// (#547).
#[test]
fn a_synced_shape_has_far_less_aliasing_than_a_naive_one() {
    for shape in SHAPES {
        let left = alias_left(shape);
        assert!(left < 0.015, "{shape:?} left {left}");
    }
}

/// A synced saw and a synced sine have the harmonics of the wave they cut:
/// the Fourier series of one master cycle, to 0.1 dB up to 4 kHz and to 2.5 dB
/// up to 14 kHz, where the filter's slope starts.
#[test]
fn a_synced_wave_has_the_harmonics_of_its_cycle() {
    for shape in [Shape::Saw, Shape::Sine] {
        // 187.5 Hz: 256 samples a cycle, 32 cycles in 8,192 samples.
        let (cycles, frames) = (32, 8_192);
        let master = cycles as f64 / frames as f64;
        let mut slave = Synced::new();
        let played: Vec<f32> = (0..2 * frames)
            .map(|i| {
                let edge = (i > 0 && i % (frames / cycles) == 0).then_some(0.0);
                slave.tick(&shape, master * RATIO, edge)
            })
            .collect();
        let got = harmonics(&played[frames..]);
        let level = |h: usize| {
            let n = 1 << 14;
            let (mut a, mut b) = (0.0, 0.0);
            for i in 0..n {
                let t = (i as f64 + 0.5) / f64::from(n);
                let y = shape.value(wrap(t * RATIO));
                a += y * (TAU * h as f64 * t).sin();
                b += y * (TAU * h as f64 * t).cos();
            }
            a.hypot(b) / f64::from(n)
        };
        for h in 1..74 {
            let want = level(h);
            if want < 1e-3 {
                continue;
            }
            let bin = got[h * cycles];
            let off = 20.0 * (bin.re.hypot(bin.im) / want).log10();
            let most = if h < 21 { 0.1 } else { 2.5 };
            assert!(off.abs() < most, "{shape:?} harmonic {h}: {off} dB");
        }
    }
}

/// With no restart, a sine and the straight part of a saw come out as they
/// are, [`DELAY`] samples late, forward and backward.
#[test]
fn with_no_edge_each_smooth_wave_is_itself_later() {
    let step = 100.0 / RATE;
    for direction in [1.0, -1.0] {
        let (mut sine, mut saw) = (Synced::new(), Synced::new());
        for i in 0..2_000 {
            let (a, b) = (
                sine.tick(&Shape::Sine, step * direction, None),
                saw.tick(&Shape::Saw, step * direction, None),
            );
            let t = wrap((i as f64 - DELAY as f64) * step * direction);
            if i < 10 {
                continue;
            }
            assert!((f64::from(a) - Shape::Sine.value(t)).abs() < 1e-3, "sine at {i}");
            if (0.01..0.99).contains(&t) {
                assert!((f64::from(b) - Shape::Saw.value(t)).abs() < 1e-3, "saw at {i}");
            }
        }
    }
}

/// An edge half way through a sample restarts the phase half a step ago.
#[test]
fn the_phase_after_an_edge_is_the_distance_since_it() {
    let mut synced = Synced::new();
    synced.tick(&Shape::Saw, 0.01, None);
    synced.tick(&Shape::Saw, 0.01, None);
    synced.tick(&Shape::Saw, 0.01, Some(0.5));
    assert!((synced.phase() - 0.005).abs() < 1e-12, "{}", synced.phase());
}

/// A rising master wrapped `now / step` ago, and a falling one
/// `(1 - now) / step` ago.
#[test]
fn the_edge_is_found_in_either_direction() {
    // Rising: 0.98 to 0.03 by a step of 0.05. It passed 1 after 0.4 of the
    // sample, so 0.03 / 0.05 = 0.6 of a sample ago.
    assert!((edge_fraction(0.98, 0.03) - 0.6).abs() < 1e-5);
    // Falling: 0.02 to 0.97 by a step of 0.05: it passed 0 after 0.4 of the
    // sample, so 0.6 of a sample ago.
    assert!((edge_fraction(0.02, 0.97) - 0.6).abs() < 1e-5);
    // Exactly on the wrap: no time since.
    assert_eq!(edge_fraction(0.95, 0.0), 0.0);
}

/// A falling master gives the same synced wave as a rising one that wraps
/// at the same times.
#[test]
fn a_falling_master_syncs_as_a_rising_one() {
    let step = 0.023;
    let (mut up, mut down) = (Synced::new(), Synced::new());
    let (mut rise, mut fall) = (Phasor::new(), Phasor::new());
    let master = 0.007;
    fall.set(0.9999);
    let (mut previous_up, mut previous_down) = (rise.tick(master), fall.tick(-master));
    up.tick(&Shape::Saw, step, None);
    down.tick(&Shape::Saw, step, None);
    // The falling master starts just below 1, so it wraps at nearly the same
    // times as the rising one once it reaches 0.
    let mut matched = 0;
    for _ in 0..20_000 {
        let (now_up, now_down) = (rise.tick(master), fall.tick(-master));
        let edge_up = ((now_up - previous_up).abs() > 0.5).then(|| edge_fraction(previous_up, now_up));
        let edge_down = ((now_down - previous_down).abs() > 0.5).then(|| edge_fraction(previous_down, now_down));
        (previous_up, previous_down) = (now_up, now_down);
        if let (Some(a), Some(b)) = (edge_up, edge_down) {
            assert!((a - b).abs() < 0.02, "edges {a} and {b}");
            matched += 1;
        }
        up.tick(&Shape::Saw, step, edge_up);
        down.tick(&Shape::Saw, step, edge_down);
    }
    assert!(matched > 100, "{matched} edges matched");
}

/// A slave running backward restarts towards the end of its cycle.
#[test]
fn a_backward_slave_restarts_from_the_end() {
    let mut synced = Synced::new();
    synced.tick(&Shape::Saw, -0.01, None);
    synced.tick(&Shape::Saw, -0.01, None);
    synced.tick(&Shape::Saw, -0.01, Some(0.5));
    assert!((synced.phase() - 0.995).abs() < 1e-12, "{}", synced.phase());
    for _ in 0..DELAY + 2 {
        synced.tick(&Shape::Saw, -0.01, None);
    }
    let out = synced.tick(&Shape::Saw, -0.01, None);
    assert!(out > 0.8, "{out}");
}

/// A master in step with the slave, both from 0, restarts the slave where it
/// would have wrapped anyway, so the wave is the unsynced one.
#[test]
fn a_master_in_step_changes_nothing() {
    let step = Phasor::step_for(500.0, RATE as f32);
    let (mut master, mut free, mut synced) = (Phasor::new(), Synced::new(), Synced::new());
    let mut previous = master.tick(step);
    free.tick(&Shape::Saw, step, None);
    synced.tick(&Shape::Saw, step, None);
    for i in 0..10_000 {
        let now = master.tick(step);
        let edge = ((now - previous).abs() > 0.5).then(|| edge_fraction(previous, now));
        previous = now;
        let (a, b) = (free.tick(&Shape::Saw, step, None), synced.tick(&Shape::Saw, step, edge));
        // The two find the wrap by their own sums, so it may fall on the next
        // point of the grid: 1/64 of the jump of 2.
        assert!((a - b).abs() < 0.04, "at {i}: {a} against {b}");
    }
}

/// A caller that resumes from a phase gets the wave as if it had played all
/// along.
#[test]
fn resuming_goes_on_as_if_it_had_played() {
    let step = 0.013;
    for shape in [Shape::Sine, Shape::Triangle] {
        let mut always = Synced::new();
        for _ in 0..100 {
            always.tick(&shape, step, None);
        }
        let mut resumed = Synced::new();
        resumed.resume(&shape, always.phase(), step);
        for i in 0..20 {
            let (a, b) = (always.tick(&shape, step, None), resumed.tick(&shape, step, None));
            assert!((a - b).abs() < 1e-6, "{shape:?} at {i}: {a} against {b}");
        }
    }
}

/// [`Wave::jumps`] finds every jump of the saw and the pulse, in both
/// directions, and none of the sine's or the triangle's.
#[test]
fn the_shapes_know_their_jumps() {
    let pulse = Shape::Pulse { width: 0.3 };
    assert!(Shape::Saw.jumps(0.98, 1.01) && Shape::Saw.jumps(0.01, -0.02));
    assert!(!Shape::Saw.jumps(0.28, 0.31));
    assert!(pulse.jumps(0.98, 1.01) && pulse.jumps(0.28, 0.31) && pulse.jumps(0.31, 0.28));
    assert!(!pulse.jumps(0.31, 0.9) && !pulse.jumps(0.01, 0.29));
    assert!(!Shape::Sine.jumps(0.9, 1.1) && !Shape::Triangle.jumps(0.9, 1.1));
}

/// A reset returns to the state of `new`.
#[test]
fn reset_is_new() {
    let mut synced = Synced::new();
    synced.tick(&Shape::Triangle, 0.1, None);
    synced.tick(&Shape::Triangle, 0.1, Some(0.3));
    synced.reset();
    assert_eq!(synced, Synced::new());
}

/// A smooth wave with no jumps or corners of its own, as a wavetable frame
/// might be: a fundamental and a third harmonic.
#[derive(Clone, Copy)]
struct Smooth;

impl Wave for Smooth {
    fn value(&self, t: f64) -> f64 {
        0.7 * (TAU * t).sin() + 0.3 * (3.0 * TAU * t).sin()
    }
}

/// The alias share left for any wave, slave at `ratio` times the master,
/// read `offset` along its cycle: filtered over naive.
fn alias_left_of<W: Wave + Copy>(wave: W, ratio: f64, offset: f64) -> f64 {
    let step = f64::from(MASTER) * ratio / RATE;
    let filtered = {
        let (mut slave, mut own) = (Synced::new(), 0.0f64);
        let mut previous = None::<f32>;
        move |master: f32| {
            let edge = previous
                .filter(|&p| (master - p).abs() > 0.5)
                .map(|p| edge_fraction(p, master));
            own = match (previous, edge) {
                (None, _) => 0.0,
                (_, Some(late)) => wrap(f64::from(late) * step),
                _ => wrap(own + step),
            };
            previous = Some(master);
            slave.tick_at(&wave, own + offset, step, edge)
        }
    };
    let naive = {
        let (mut own, mut previous, mut started) = (0.0f64, 0.0f32, false);
        move |master: f32| {
            if !started {
                started = true;
            } else if (master - previous).abs() > 0.5 {
                own = f64::from(edge_fraction(previous, master)) * step;
            } else {
                own = wrap(own + step);
            }
            previous = master;
            wave.value(wrap(own + offset)) as f32
        }
    };
    alias_share(MASTER, filtered) / alias_share(MASTER, naive)
}

/// Any wave can be synced from its value alone: the path a wavetable takes
/// (oscillators.md, rule 26).
#[test]
fn any_wave_is_cleaned_from_its_value_alone() {
    let left = alias_left_of(Smooth, RATIO, 0.0);
    assert!(left < 0.04, "left {left}");
}

/// A wave read a fixed distance along its cycle, as phase modulation reads
/// it, restarts where the modulation puts it, and every shape stays as clean
/// as with none.
#[test]
fn a_shifted_read_is_as_clean() {
    for shape in SHAPES {
        let left = alias_left_of(shape, RATIO, 0.37);
        assert!(left < 0.04, "{shape:?} left {left}");
    }
}

/// A triangle cut at half its cycle is at 0 on its way down, and restarts at
/// 0 on its way up: no jump, only a change of slope. It is cleaned too.
#[test]
fn a_corner_with_no_jump_is_cleaned() {
    let left = alias_left_of(Shape::Triangle, 2.5, 0.0);
    assert!(left < 0.08, "left {left}");
}

/// A restart in the same sample as a narrow pulse's falling edge stays
/// bounded: the filter's ripple adds no more than a third.
#[test]
fn a_restart_beside_the_width_edge_stays_bounded() {
    let pulse = Shape::Pulse { width: 0.02 };
    let step = 0.3;
    for late in [0.05f32, 0.3, 0.5, 0.7, 0.95] {
        for start in 0..40 {
            let mut synced = Synced::new();
            // Walk the phase so the width edge lands in the restart's sample.
            let mut now = f64::from(start) * 0.001;
            synced.tick_at(&pulse, now, step, None);
            for i in 0..12 {
                now = wrap(now + step);
                let edge = (i == 5).then_some(late);
                if edge.is_some() {
                    now = wrap(f64::from(late) * step);
                }
                let out = synced.tick_at(&pulse, now, step, edge);
                assert!(out.abs() <= 1.34, "late {late} start {start}: {out}");
            }
        }
    }
}

/// A wave made from all the points in every sample, whether it jumps or not.
#[derive(Clone, Copy)]
struct Fine<W>(W);

impl<W: Wave> Wave for Fine<W> {
    fn value(&self, t: f64) -> f64 {
        self.0.value(t)
    }

    fn jumps(&self, _: f64, _: f64) -> bool {
        true
    }
}

/// No jump is missed. Between its jumps a saw or a pulse is straight, so one
/// point in a cell is the mean of sixteen, and all the points in every sample
/// give the same wave. A missed jump would differ by up to the share of a
/// cell. The phase is pushed forward and backward by up to a cycle a
/// sample, lands on phase 0 and on the pulse's fall, and restarts anywhere in
/// a sample, often in the same one as an edge.
#[test]
fn no_jump_is_missed_whatever_the_phase_does() {
    let widths = [0.01f32, 0.013, 0.3, 0.5, 0.99];
    let shapes = widths
        .map(|width| Shape::Pulse { width })
        .into_iter()
        .chain([Shape::Saw]);
    for shape in shapes {
        let mut seed = 1u32;
        let mut random = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(seed >> 8) / f64::from(1u32 << 24)
        };
        let (mut mixed, mut fine) = (Synced::new(), Synced::new());
        let (mut phase, mut jumps, mut both) = (0.0f64, 0, 0);
        for i in 0..200_000 {
            // Slow, audio rate, and deep modulation, each forward and back.
            let most = [0.002, 0.06, 1.0][i / 64 % 3];
            let mut step = most * (2.0 * random() - 1.0);
            let restart = (random() < 0.1).then(|| random() as f32);
            let now = match (restart, i % 16) {
                (Some(late), _) => random() + step * f64::from(late),
                // Ends on an edge exactly.
                (None, 0) => {
                    step = -phase;
                    0.0
                }
                (None, 1) => {
                    step = f64::from(widths[0]) - phase;
                    f64::from(widths[0])
                }
                _ => phase + step,
            };
            let jumped = shape.jumps(phase, phase + step);
            jumps += usize::from(jumped);
            both += usize::from(jumped && restart.is_some());
            phase = wrap(now);
            let a = mixed.tick_at(&shape, now, step, restart);
            let b = fine.tick_at(&Fine(shape), now, step, restart);
            assert!((a - b).abs() < 2e-6, "{shape:?} at {i}: {a} against {b}");
        }
        assert!(jumps > 10_000 && both > 1_000, "{jumps} jumps, {both} with a restart");
    }
}

/// Going between one point in a cell and sixteen makes no tone of its own. On
/// a curved wave the two differ a little, and the change comes once each
/// master cycle, so what it adds off the harmonics would show as more
/// aliasing than with all the points everywhere.
#[test]
fn changing_the_number_of_points_adds_no_tone() {
    let shapes = [Shape::Sine, Shape::Triangle];
    for ratio in [1.3, RATIO, 7.7] {
        for shape in shapes {
            let (mixed, fine) = (alias_left_of(shape, ratio, 0.0), alias_left_of(Fine(shape), ratio, 0.0));
            assert!(mixed < 1.1 * fine, "{shape:?} at {ratio}: {mixed} against {fine}");
        }
        let (mixed, fine) = (
            alias_left_of(Smooth, ratio, 0.0),
            alias_left_of(Fine(Smooth), ratio, 0.0),
        );
        assert!(mixed < 1.1 * fine, "smooth at {ratio}: {mixed} against {fine}");
    }
}

/// Each sample's piece of the wave runs from the last sample's phase to this
/// one's, so a `step` that is off by less than half a turn changes no bit. It
/// only counts the whole turns between them.
#[test]
fn the_pieces_join_whatever_the_step_says() {
    for shape in SHAPES {
        let (mut exact, mut off) = (Synced::new(), Synced::new());
        let mut now = 0.0f64;
        for i in 0..2_000 {
            // A step that moves as a pitch under audio-rate modulation does.
            let step = 0.2 + 0.15 * (f64::from(i) * 0.37).sin();
            let said = if i == 0 {
                step
            } else {
                step + 0.4 * (f64::from(i) * 1.3).sin()
            };
            now = wrap(now + step);
            let a = exact.tick_at(&shape, now, step, None);
            let b = off.tick_at(&shape, now, said, None);
            assert_eq!(a.to_bits(), b.to_bits(), "{shape:?} at {i}");
        }
    }
}
