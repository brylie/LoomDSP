//! Tests of the Bit Reducer's face.

use super::*;

/// The default parameters with `values` set.
fn params(values: &[(usize, f32)]) -> Vec<f32> {
    let mut params: Vec<f32> = REDUCER.params.iter().map(|spec| spec.default).collect();
    for &(index, value) in values {
        params[index] = value;
    }
    params
}

/// The rates the tests sweep, low to high over the knob.
const RATES: [f32; 7] = [20.0, 100.0, 500.0, 2_000.0, 8_000.0, 30_000.0, 96_000.0];

/// Every drawn level is 0 or a whole number of steps down from the top, and
/// the picture never leaves the half wave's range.
#[test]
fn the_levels_are_whole_steps() {
    for bits in [1.0, 2.0, 8.0, 16.0, 24.0] {
        for rate in RATES {
            let params = params(&[(Reducer::BITS, bits), (Reducer::RATE, rate), (Reducer::JITTER, 1.0)]);
            let step = Drawn::new(&params).step;
            for i in 0..500 {
                let y = stepped(&params, i as f32 / 500.0);
                assert!((0.0..=1.0).contains(&y), "{bits} {rate}: {y}");
                let steps = (1.0 - y) / step;
                assert!(
                    y == 0.0 || (steps - steps.round()).abs() < 1e-4,
                    "{bits} {rate}: {y} by {step}"
                );
            }
        }
    }
}

/// The handle stands on a step the picture draws: the wave is at or under
/// it just before, and over it just after.
#[test]
fn the_handle_stands_on_a_step() {
    for bits in [1.0, 2.0, 8.0, 16.0, 24.0] {
        for rate in RATES {
            for jitter in [0.0, 1.0] {
                let params = params(&[(Reducer::BITS, bits), (Reducer::RATE, rate), (Reducer::JITTER, jitter)]);
                let [x, y] = corner(&params, 0);
                assert!((0.0..=0.5).contains(&x), "{bits} {rate} {jitter}: {x}");
                let (before, after) = (stepped(&params, x - 1e-3), stepped(&params, x + 1e-3));
                // A handle held at the edge has no step on the plot.
                assert!(
                    y < after && (x == 0.0 || before <= y + 1e-5),
                    "{bits} {rate} {jitter}: {before} {y} {after}"
                );
            }
        }
    }
}

/// From 5 bits up a higher rate always moves the handle right, and at any
/// rate more bits always move it up, for every small turn of either knob.
#[test]
fn the_handle_follows_the_knobs() {
    for bits in [5.0, 8.0, 16.0, 24.0] {
        let places: Vec<f32> = (0..=100)
            .map(|i| 20.0 * 4_800.0_f32.powf(i as f32 / 100.0))
            .map(|rate| corner(&params(&[(Reducer::BITS, bits), (Reducer::RATE, rate)]), 0)[0])
            .collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{bits}: {places:?}");
    }
    for rate in RATES {
        let heights: Vec<f32> = (0..=92)
            .map(|i| 1.0 + i as f32 * 0.25)
            .map(|bits| corner(&params(&[(Reducer::BITS, bits), (Reducer::RATE, rate)]), 0)[1])
            .collect();
        assert!(heights.windows(2).all(|pair| pair[0] < pair[1]), "{rate}: {heights:?}");
    }
}

/// Jitter makes the holds uneven and keeps their order; without it they are
/// even.
#[test]
fn jitter_makes_the_holds_uneven() {
    let widths = |jitter: f32| -> Vec<f32> {
        let drawn = Drawn::new(&params(&[(Reducer::JITTER, jitter)]));
        (-3..3)
            .map(|i| (drawn.start(i + 1) - drawn.start(i)) / drawn.hold)
            .collect()
    };
    assert!(widths(0.0).iter().all(|w| (w - 1.0).abs() < 1e-4));
    let uneven = widths(1.0);
    assert!(uneven.iter().all(|&w| w > 0.0), "{uneven:?}");
    assert!(uneven.iter().any(|w| (w - 1.0).abs() > 0.1), "{uneven:?}");
}

/// Smooth rounds the corners: just after a step the wave is still between
/// the two levels.
#[test]
fn smooth_rounds_the_corners() {
    let soft = params(&[(Reducer::SMOOTH, 1.0)]);
    let drawn = Drawn::new(&soft);
    let [x, _] = corner(&soft, 0);
    let index = drawn.hold_at(x + 1e-3);
    let (from, to) = (drawn.value(index - 1), drawn.value(index));
    let y = stepped(&soft, x + 0.1 * drawn.hold);
    assert!(from < y && y < to, "{from} {y} {to}");
}

/// The row says when the picture is coarser than the sound.
#[test]
fn the_row_says_how_coarsely_it_is_drawn() {
    let say = |values: &[(usize, f32)]| {
        words(&PanelRead {
            data: &[],
            displays: &[],
            params: &params(values),
            tempo: 120.0,
            quarters_per_bar: 4.0,
            inputs_cabled: 0,
            link: None,
        })
    };
    assert_eq!(say(&[]), "Bits 8, drawn coarser, 8 kHz");
    assert_eq!(say(&[(Reducer::BITS, 2.0)]), "Bits 2, 8 kHz");
    assert_eq!(
        say(&[(Reducer::BITS, 3.0), (Reducer::RATE, 500.0)]),
        "Bits 3, drawn coarser, 500 Hz"
    );
}
