//! Tests for Shimmer's interval fade (reverb.md, rule 18).

use super::IntervalFade;

/// The fade's length in frames for these tests.
const LENGTH: u32 = 8;

/// Plays `fade` for `frames`, with `changes` made at their frames, and
/// gives the weights at every frame, all on the interval now when no fade
/// runs.
fn play(fade: &mut IntervalFade, frames: u32, changes: &[(u32, u32)]) -> Vec<[f32; 3]> {
    (0..frames)
        .map(|frame| {
            for &(at, to) in changes {
                if at == frame {
                    fade.change(to, LENGTH);
                }
            }
            let weights = fade.weights(LENGTH).unwrap_or_else(|| IntervalFade::only(fade.now()));
            fade.advance(LENGTH);
            weights
        })
        .collect()
}

/// With no change, all the weight stays on the interval it starts at, and
/// no fade runs.
#[test]
fn with_no_change_the_interval_holds() {
    let mut fade = IntervalFade::new(1);
    assert_eq!(fade.weights(LENGTH), None);
    fade.change(1, LENGTH);
    assert_eq!(fade.weights(LENGTH), None);
    assert_eq!(fade.now(), 1);
}

/// A change fades from the old interval to the new one over the fade's
/// length, with a raised cosine, and ends with all the weight on the new
/// one.
#[test]
fn a_change_fades_over_its_length() {
    let mut fade = IntervalFade::new(0);
    let weights = play(&mut fade, LENGTH + 3, &[(0, 2)]);
    assert_eq!(weights[0], [1.0, 0.0, 0.0]);
    for (n, w) in weights.iter().enumerate().take(LENGTH as usize + 1) {
        let share = (0.5 - 0.5 * (core::f64::consts::PI * n as f64 / f64::from(LENGTH)).cos()) as f32;
        assert!((w[2] - share).abs() < 1e-6, "frame {n}: {w:?}");
        assert_eq!(w[1], 0.0, "frame {n}");
    }
    assert_eq!(weights[LENGTH as usize], [0.0, 0.0, 1.0]);
    assert_eq!(fade.weights(LENGTH), None);
    assert_eq!(fade.now(), 2);
}

/// Through any run of changes, a change back and a third interval during
/// a fade included, the weights sum to 1 at every frame and no weight moves
/// by more than the raised cosine's largest step, so nothing drops at once.
#[test]
fn the_weights_sum_to_one_and_never_step() {
    // The raised cosine's largest step, half-way: sin(π / 2L).
    let largest = (core::f64::consts::PI / f64::from(2 * LENGTH)).sin() as f32 + 1e-6;
    for changes in [
        &[(2, 1), (5, 2)][..],
        &[(2, 1), (4, 0)],
        &[(0, 1), (1, 2), (2, 0), (3, 1)],
        &[(3, 2), (7, 1), (11, 0)],
    ] {
        let mut fade = IntervalFade::new(0);
        let weights = play(&mut fade, 40, changes);
        for (n, w) in weights.iter().enumerate() {
            assert!(
                (w.iter().sum::<f32>() - 1.0).abs() < 1e-6,
                "{changes:?}, frame {n}: {w:?}"
            );
            assert!(
                w.iter().all(|x| (-1e-6..=1.0 + 1e-6).contains(x)),
                "{changes:?}, frame {n}: {w:?}"
            );
        }
        for (n, pair) in weights.windows(2).enumerate() {
            for i in 0..3 {
                let step = (pair[1][i] - pair[0][i]).abs();
                assert!(step <= largest, "{changes:?}, frame {n}, interval {i}: steps by {step}");
            }
        }
        let last = weights.last().expect("frames");
        assert_eq!(*last, IntervalFade::only(fade.now()), "{changes:?}");
    }
}

/// A third interval during a fade keeps the interval fading out at the
/// weight it had, and fades it out from there, where the Delay's blend
/// drops the smaller share at once.
#[test]
fn a_third_interval_fades_out_both_others() {
    let mut fade = IntervalFade::new(0);
    let weights = play(&mut fade, 6, &[(0, 1), (3, 2)]);
    // Frame 3 is the first frame of the fade to 2: interval 0 still has the
    // weight it had at frame 3 of the first fade.
    assert!(weights[3][0] > 0.0 && weights[3][1] > 0.0, "{:?}", weights[3]);
    assert_eq!(weights[3][2], 0.0);
    assert!(weights[4][0] < weights[3][0] && weights[4][1] < weights[3][1]);
}
