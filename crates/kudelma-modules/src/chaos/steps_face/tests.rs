use super::*;
use crate::chaos::ITERATED_MAP;
use kudelma_dsp::systems::iterated_map::IteratedMap as Map;

/// Chaos Steps's parameters at their defaults, with Chaos set.
fn params(chaos: f32) -> Vec<f32> {
    let mut values: Vec<f32> = ITERATED_MAP.params.iter().map(|p| p.default).collect();
    values[IteratedMap::CHAOS] = chaos;
    values
}

/// The hump is the map the module steps: from every value, the next is the
/// hump's height there.
#[test]
fn the_hump_is_the_map() {
    for chaos in [0.0, 0.5, 1.0] {
        let values = params(chaos);
        let mut map = Map::new(0.3);
        for _ in 0..50 {
            let before = map.value();
            let after = map.step(f64::from(chaos));
            assert!((after - next(&values, before)).abs() < 1e-9, "from {before} at {chaos}");
        }
    }
}

/// The hump starts and ends on the floor, and the handle is its top: 0.7 at
/// no Chaos, the whole height at full.
#[test]
fn the_handle_is_the_humps_top() {
    for (chaos, top) in [(0.0, 0.7), (1.0, 1.0)] {
        let values = params(chaos);
        let runs = shape(&values);
        let hump = &runs[1].points;
        assert_eq!((hump[0], hump[hump.len() - 1]), ([0.0, 0.0], [1.0, 0.0]));
        let highest = hump.iter().map(|p| p[1]).fold(0.0f32, f32::max);
        assert_eq!(handle(&values, 0), [0.5, highest]);
        assert!((highest - top).abs() < 1e-6, "{highest} at {chaos}");
    }
}
