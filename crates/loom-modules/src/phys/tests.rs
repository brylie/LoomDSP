use super::*;
use loom_core::testing::{output_high, run};

const RATE: f32 = 48_000.0;

/// A module from `descriptor` with these parameters set and reset.
fn make(descriptor: &ModuleDescriptor, params: &[(&str, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = descriptor.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 64,
    });
    for (name, value) in params {
        m.set_param(descriptor.param_index(name).unwrap(), *value);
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
    let mut m = make(&BOUNCE, &[("fall", 0.1), ("keep", 0.64)]);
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
    let mut m = make(&BOUNCE, &[("fall", 0.01)]);
    render::<3>(m.as_mut(), &pulse(1_000), 64);
    let mut values = [0.0];
    m.displays(&mut values);
    assert_eq!(values[0], 1.0);
}

/// Brownian: the position stays from -1 to 1 and moves; the same seed gives
/// the same path at every block size, and another seed another path.
#[test]
fn brownian_wanders_inside_the_walls() {
    let frames = 48_000;
    let mut a = make(&BROWNIAN, &[("speed", 2.0), ("seed", 3.0)]);
    let [position, velocity] = render::<2>(a.as_mut(), &vec![0.0; frames], 64);
    assert!(position.iter().all(|p| (-1.0..=1.0).contains(p)));
    assert!(velocity.iter().all(|v| (-1.0..=1.0).contains(v)));
    assert!(position.iter().any(|&p| p.abs() > 0.1));
    let mut b = make(&BROWNIAN, &[("speed", 2.0), ("seed", 3.0)]);
    let [again, _] = render::<2>(b.as_mut(), &vec![0.0; frames], 1);
    assert_eq!(position, again);
    let mut c = make(&BROWNIAN, &[("speed", 2.0), ("seed", 4.0)]);
    let [other, _] = render::<2>(c.as_mut(), &vec![0.0; frames], 64);
    assert_ne!(position, other);
}

/// Brownian: a reset puts the particle back in the middle and replays the
/// same path.
#[test]
fn brownian_reset_replays_the_path() {
    let frames = 2_000;
    let mut reset = vec![0.0; 2 * frames];
    reset[frames] = 1.0;
    let mut m = make(&BROWNIAN, &[("speed", 1.0)]);
    let [position, _] = render::<2>(m.as_mut(), &reset, 64);
    assert_eq!(position[frames], 0.0);
    assert_eq!(position[..frames], position[frames..]);
}
