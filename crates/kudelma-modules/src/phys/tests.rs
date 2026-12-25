use super::*;
use kudelma_core::ParamKey;
use kudelma_core::param;
use kudelma_core::testing::{output_high, run};

const RATE: f32 = 48_000.0;

/// A module from `descriptor` with these parameters set and reset.
fn make(descriptor: &ModuleDescriptor, params: &[(ParamKey, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = descriptor.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 64,
    });
    for &(key, value) in params {
        assert!(key.is_of(descriptor), "{key} is not a parameter of {}", descriptor.id);
        m.set_param(key.index(), value);
    }
    m.reset();
    m
}

/// Renders a one-input module's outputs in blocks of `block`.
fn render<const OUTS: usize>(m: &mut dyn Module, input: &[f32], block: usize) -> [Vec<f32>; OUTS] {
    let frames = input.len();
    let mut outs: [Vec<f32>; OUTS] = core::array::from_fn(|_| vec![0.0; frames]);
    for start in (0..frames).step_by(block) {
        let end = (start + block).min(frames);
        let mut slices: Vec<&mut [f32]> = outs.iter_mut().map(|o| &mut o[start..end]).collect();
        run(m, RATE, &[&input[start..end]], &[true], &mut slices, &[]);
    }
    outs
}

/// A one-frame pulse at frame 0, then nothing.
fn pulse(frames: usize) -> Vec<f32> {
    let mut input = vec![0.0; frames];
    input[0] = 1.0;
    input
}

/// Bounce: the first landing comes one Fall after the drop, the second one
/// arc of `2 sqrt(keep)` Falls later, and End fires once at the end.
#[test]
fn bounce_lands_when_the_series_says() {
    let mut m = make(
        &BOUNCE,
        &[(param!(BOUNCE, "fall"), 0.1), (param!(BOUNCE, "keep"), 0.64)],
    );
    let [height, bounce, end] = render::<3>(m.as_mut(), &pulse(48_000), 64);
    let landings: Vec<usize> = (0..bounce.len()).filter(|&i| output_high(bounce[i])).collect();
    assert!(landings[0].abs_diff(4_800) <= 1, "{}", landings[0]);
    assert!((landings[1] - landings[0]).abs_diff(7_680) <= 2, "{}", landings[1]);
    assert_eq!(end.iter().filter(|&&v| output_high(v)).count(), 1);
    assert!(height.iter().all(|h| (0.0..=1.0).contains(h)));
    assert!(height[0] > 0.99);
}

/// Bounce: with no drop it rests at 0 and fires nothing.
#[test]
fn bounce_rests_until_dropped() {
    let mut m = make(&BOUNCE, &[]);
    let [height, bounce, end] = render::<3>(m.as_mut(), &[0.0; 4_800], 64);
    assert!(height.iter().all(|&h| h == 0.0));
    assert!(bounce.iter().chain(&end).all(|&v| v == 0.0));
}

/// Bounce: the light flashes after a landing.
#[test]
fn bounce_light_flashes_on_a_landing() {
    let mut m = make(&BOUNCE, &[(param!(BOUNCE, "fall"), 0.01)]);
    render::<3>(m.as_mut(), &pulse(1_000), 64);
    let mut values = [0.0];
    m.displays(&mut values);
    assert_eq!(values[0], 1.0);
}

/// Wandering Particle: the position stays from -1 to 1 and moves; the same seed gives
/// the same path at every block size, and another seed another path.
#[test]
fn brownian_wanders_inside_the_walls() {
    let frames = 48_000;
    let mut a = make(
        &BROWNIAN,
        &[(param!(BROWNIAN, "speed"), 2.0), (param!(BROWNIAN, "seed"), 3.0)],
    );
    let [position, velocity] = render::<2>(a.as_mut(), &vec![0.0; frames], 64);
    assert!(position.iter().all(|p| (-1.0..=1.0).contains(p)));
    assert!(velocity.iter().all(|v| (-1.0..=1.0).contains(v)));
    assert!(position.iter().any(|&p| p.abs() > 0.1));
    let mut b = make(
        &BROWNIAN,
        &[(param!(BROWNIAN, "speed"), 2.0), (param!(BROWNIAN, "seed"), 3.0)],
    );
    let [again, _] = render::<2>(b.as_mut(), &vec![0.0; frames], 1);
    assert_eq!(position, again);
    let mut c = make(
        &BROWNIAN,
        &[(param!(BROWNIAN, "speed"), 2.0), (param!(BROWNIAN, "seed"), 4.0)],
    );
    let [other, _] = render::<2>(c.as_mut(), &vec![0.0; frames], 64);
    assert_ne!(position, other);
}

/// Wandering Particle: a reset puts the particle back in the middle and replays the
/// same path.
#[test]
fn brownian_reset_replays_the_path() {
    let frames = 2_000;
    let mut reset = vec![0.0; 2 * frames];
    reset[frames] = 1.0;
    let mut m = make(&BROWNIAN, &[(param!(BROWNIAN, "speed"), 1.0)]);
    let [position, _] = render::<2>(m.as_mut(), &reset, 64);
    assert_eq!(position[frames], 0.0);
    assert_eq!(position[..frames], position[frames..]);
}

/// Pendulum: before a release it hangs at rest, both angles 0.5 and the tip
/// at the bottom.
#[test]
fn pendulum_hangs_until_released() {
    let mut m = make(&PENDULUM, &[]);
    let [a1, a2, x, y] = render::<4>(m.as_mut(), &vec![0.0; 4_800], 64);
    assert!(a1.iter().chain(&a2).all(|&v| v == 0.5));
    assert!(x.iter().all(|&v| v == 0.0));
    assert!(y.iter().all(|&v| v == -1.0));
}

/// Pendulum: a release lifts the arms by Lift. At 50% both start level, so
/// the tip starts at the right edge, halfway up, and falls.
#[test]
fn pendulum_starts_at_the_lift() {
    let mut m = make(
        &PENDULUM,
        &[(param!(PENDULUM, "lift"), 0.5), (param!(PENDULUM, "rate"), 1.0)],
    );
    let [a1, _, x, y] = render::<4>(m.as_mut(), &pulse(4_800), 64);
    assert!((a1[0] - 0.75).abs() < 1e-3, "{}", a1[0]);
    assert!((x[0] - 1.0).abs() < 1e-3 && y[0].abs() < 1e-3, "{}, {}", x[0], y[0]);
    assert!(y[4_799] < y[0] - 0.1, "it falls: {}", y[4_799]);
}

/// Pendulum: at the slow swing's rate, a small release comes back near
/// where it started after one swing. Both arms start at the same angle, so
/// a little of the fast swing (2.4 times faster) rides on the slow one, and
/// the return is within 10%, not exact.
#[test]
fn pendulum_rate_sets_the_small_swing() {
    let mut m = make(
        &PENDULUM,
        &[(param!(PENDULUM, "lift"), 0.01), (param!(PENDULUM, "rate"), 2.0)],
    );
    let [_, _, x, _] = render::<4>(m.as_mut(), &pulse(24_001), 64);
    // Two swings a second at 48 kHz: one swing is 24,000 frames.
    let start = x[0];
    assert!(
        (x[24_000] - start).abs() < start.abs() * 0.1,
        "{start} then {}",
        x[24_000]
    );
    assert!(x[12_000] * start < 0.0, "halfway it is on the other side");
}

/// Pendulum gives the same output in blocks of 1 and of 64.
#[test]
fn pendulum_is_block_size_invariant() {
    let params = [(param!(PENDULUM, "lift"), 0.9), (param!(PENDULUM, "rate"), 5.0)];
    let mut a = make(&PENDULUM, &params);
    let mut b = make(&PENDULUM, &params);
    let one = render::<4>(a.as_mut(), &pulse(9_600), 1);
    let many = render::<4>(b.as_mut(), &pulse(9_600), 64);
    assert_eq!(one, many);
}

/// Pendulum: reset hangs it at rest again.
#[test]
fn pendulum_reset_hangs_it() {
    let mut m = make(&PENDULUM, &[(param!(PENDULUM, "rate"), 5.0)]);
    let _ = render::<4>(m.as_mut(), &pulse(4_800), 64);
    m.reset();
    let [a1, _, _, y] = render::<4>(m.as_mut(), &vec![0.0; 64], 64);
    assert_eq!((a1[63], y[63]), (0.5, -1.0));
}

/// The scope shows the last swings of the tip, not a speck: its window is
/// [`SCOPE_SWINGS`] slow swings at any rate (living-systems.md, Pendulum,
/// rule 6).
#[test]
fn the_pendulum_s_scope_shows_several_swings() {
    let trail = PENDULUM.panel.widgets.iter().find_map(|w| match w.kind {
        kudelma_core::WidgetKind::XyScope { trail, .. } => trail,
        _ => None,
    });
    let trail = trail.expect("the scope keeps a trail of its own");
    let rate = &PENDULUM.params[Pendulum::RATE];
    assert_eq!(trail.rate, rate.name);
    let swings = trail.seconds(rate.default) * rate.default;
    assert_eq!(swings, f32::from(SCOPE_SWINGS));
}
