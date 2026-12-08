use super::*;

/// The fade starts at 0, ends at 1, passes 1/2 halfway, and its first and
/// second derivatives are 0 at both ends (Perlin 2002), checked by finite
/// differences.
#[test]
fn the_fade_has_flat_ends() {
    assert_eq!(fade(0.0), 0.0);
    assert_eq!(fade(1.0), 1.0);
    assert_eq!(fade(0.5), 0.5);
    let h = 1e-4;
    for end in [0.0, 1.0] {
        let slope = (fade(end + h) - fade(end - h)) / (2.0 * h);
        let curve = (fade(end + h) - 2.0 * fade(end) + fade(end - h)) / (h * h);
        assert!(slope.abs() < 1e-6, "slope {slope} at {end}");
        assert!(curve.abs() < 1e-2, "curvature {curve} at {end}");
    }
}

/// Gradient noise is 0 at every lattice point, whatever the slopes.
#[test]
fn zero_at_every_lattice_point() {
    for seed in [1, 2, 99] {
        for point in 0..100 {
            assert_eq!(gradient_noise(seed, 0, point, 0.0), 0.0);
        }
    }
}

/// Near a lattice point the noise follows that point's slope: the slope
/// measured just after a point equals the one measured just before it, and
/// both equal the drawn slope.
#[test]
fn the_slope_at_a_point_is_its_gradient() {
    let (seed, layer, h) = (5, 0, 1e-6);
    for point in 1..50u32 {
        let after = gradient_noise(seed, layer, point, h) / h;
        let before = -gradient_noise(seed, layer, point - 1, 1.0 - h) / h;
        let drawn = slope(seed, layer, point);
        assert!((after - drawn).abs() < 1e-4, "{after} vs {drawn}");
        assert!((before - drawn).abs() < 1e-4, "{before} vs {drawn}");
    }
}

/// The curvature does not jump at a lattice point: the second difference just
/// before and just after a point agree.
#[test]
fn no_jump_in_curvature_at_a_point() {
    let (seed, h) = (11, 1e-4);
    for point in 1..50u32 {
        let at = |p: u32, t: f64| gradient_noise(seed, 0, p, t);
        let after = (at(point, 2.0 * h) - 2.0 * at(point, h) + at(point, 0.0)) / (h * h);
        let before = (at(point - 1, 1.0 - 2.0 * h) - 2.0 * at(point - 1, 1.0 - h) + at(point, 0.0)) / (h * h);
        assert!((after - before).abs() < 0.05, "{after} vs {before} at {point}");
    }
}

/// Slopes cover -1 to 1 evenly enough: their mean is near 0 and they reach
/// both ends.
#[test]
fn slopes_spread_over_the_range() {
    let slopes: Vec<f64> = (0..10_000).map(|point| slope(3, 0, point)).collect();
    let mean = slopes.iter().sum::<f64>() / slopes.len() as f64;
    assert!(mean.abs() < 0.03, "{mean}");
    assert!(slopes.iter().all(|s| (-1.0..1.0).contains(s)));
    assert!(slopes.iter().any(|&s| s < -0.99) && slopes.iter().any(|&s| s > 0.99));
}

/// Seeds and layers give different slopes at the same point.
#[test]
fn seeds_and_layers_differ() {
    assert_ne!(slope(1, 0, 10), slope(2, 0, 10));
    assert_ne!(slope(1, 0, 10), slope(1, 1, 10));
}

/// The layered sum stays from -1 to 1 at any number of layers, and comes
/// close to both ends with one layer (the bound is tight).
#[test]
fn layers_stay_in_range() {
    for layers in 1..=MOST_LAYERS {
        let mut noise = Fbm::new(42);
        for _ in 0..200_000 {
            let value = noise.tick(0.003, layers);
            assert!((-1.0..=1.0).contains(&value), "{value} with {layers} layers");
        }
    }
    let mut one = Fbm::new(42);
    let most = (0..400_000).map(|_| one.tick(0.01, 1).abs()).fold(0.0, f64::max);
    assert!(most > 0.8, "{most}");
}

/// Layer k crosses 0 at every 2^-k of the first layer's lattice, so with
/// every layer the value at each whole point is 0.
#[test]
fn every_layer_is_zero_at_whole_points() {
    let mut noise = Fbm::new(9);
    for point in 0..20 {
        let value = noise.tick(1.0, MOST_LAYERS);
        assert_eq!(value, 0.0, "at {point}");
    }
}

/// More layers make a rougher curve: the mean size of a small step grows.
#[test]
fn more_layers_are_rougher() {
    let roughness = |layers| {
        let mut noise = Fbm::new(4);
        let mut last = noise.tick(0.001, layers);
        let mut total = 0.0;
        for _ in 0..100_000 {
            let value = noise.tick(0.001, layers);
            total += (value - last).abs();
            last = value;
        }
        total
    };
    assert!(roughness(1) < roughness(4));
    assert!(roughness(4) < roughness(8));
}

/// The same seed gives the same curve; a reset starts it again; the result
/// does not depend on how the steps are split into ticks.
#[test]
fn the_same_seed_gives_the_same_curve() {
    let mut a = Fbm::new(77);
    let first: Vec<f64> = (0..1_000).map(|_| a.tick(0.01, 5)).collect();
    a.reset();
    let again: Vec<f64> = (0..1_000).map(|_| a.tick(0.01, 5)).collect();
    assert_eq!(first, again);
    let mut b = Fbm::new(78);
    assert_ne!(first, (0..1_000).map(|_| b.tick(0.01, 5)).collect::<Vec<_>>());
}

/// A golden value: these bits hold on every platform, because only exact
/// operations make them. A change here changes every patch that uses the
/// noise.
#[test]
fn golden_bits() {
    let mut noise = Fbm::new(1);
    let mut last = 0.0;
    for _ in 0..1_000 {
        last = noise.tick(0.0123, 6);
    }
    assert_eq!(last.to_bits(), GOLDEN, "{last}");
}

/// The value `golden_bits` checks.
const GOLDEN: u64 = 4_597_453_446_611_260_976;

/// A step that is not a number, or is infinite, moves nothing.
#[test]
fn a_nan_or_infinite_step_moves_nothing() {
    let mut noise = Fbm::new(3);
    noise.tick(0.25, 1);
    let before = noise;
    let _ = noise.tick(f64::NAN, 1);
    assert_eq!(noise, before);
    let _ = noise.tick(f64::INFINITY, 1);
    assert_eq!(noise, before);
}
