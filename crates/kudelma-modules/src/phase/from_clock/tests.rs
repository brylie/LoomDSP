use super::super::{PhaseScale, PhaseTrigger};
use super::*;
use kudelma_core::BlockFlag;
use kudelma_core::signal::WrapDetector;
use kudelma_core::testing::run;
use kudelma_dsp::phase::LAST;

/// A clock input of `frames` frames with a trigger on each frame in `at`.
fn clock(frames: usize, at: &[usize]) -> Vec<f32> {
    (0..frames).map(|i| trigger(at.contains(&i))).collect()
}

/// The phase and running outputs for `input`, run in blocks of `block`.
fn follow(input: &[f32], block: usize) -> (Vec<f32>, Vec<f32>) {
    let mut module = FromClock::default();
    let (mut phase, mut running) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    for ((input, phase), running) in input
        .chunks(block)
        .zip(phase.chunks_mut(block))
        .zip(running.chunks_mut(block))
    {
        run(&mut module, 48_000.0, &[input], &[true], &mut [phase, running], &[]);
    }
    (phase, running)
}

/// The frames where a Phase Trigger on `phase` fires.
fn fires(phase: &[f32]) -> Vec<usize> {
    let mut module = PhaseTrigger {
        wrap: WrapDetector::new(),
        fired: BlockFlag::default(),
    };
    let mut out = vec![0.0; phase.len()];
    run(&mut module, 48_000.0, &[phase], &[true], &mut [&mut out], &[]);
    (0..out.len()).filter(|&i| out[i] == trigger(true)).collect()
}

/// The frames where `gate` goes from low to high and from high to low.
fn edges(gate: &[f32]) -> Vec<usize> {
    (0..gate.len())
        .filter(|&i| gate[i] != if i == 0 { 0.0 } else { gate[i - 1] })
        .collect()
}

/// A steady clock gives a phase that rises by 1 / period per sample and wraps
/// on each trigger, from the third one on (spec, acceptance).
#[test]
fn a_steady_clock_gives_a_phase() {
    let ticks: Vec<usize> = (0..10).map(|n| 100 + 1_000 * n).collect();
    let input = clock(10_100, &ticks);
    let (phase, running) = follow(&input, 512);
    for (i, &phase) in phase.iter().enumerate().skip(1_100) {
        let place = ((i - 100) % 1_000) as f32 / 1_000.0;
        assert!((phase - place).abs() < 1e-6, "frame {i}: {phase} {place}");
    }
    assert_eq!(edges(&running), [1_100], "running from the second trigger");
    // Nothing wraps before there is a period, so Phase Trigger fires on the
    // first frame, as on any phase at 0, and then from the third trigger on.
    let expected: Vec<usize> = [0].into_iter().chain((2..10).map(|n| ticks[n])).collect();
    assert_eq!(fires(&phase), expected);
}

/// Before the second trigger the phase is 0 and `running` is low, also with no
/// trigger at all (spec, acceptance).
#[test]
fn it_waits_for_the_second_trigger() {
    let (phase, running) = follow(&clock(3_000, &[]), 512);
    assert!(phase.iter().chain(&running).all(|&x| x == 0.0));
    let (phase, running) = follow(&clock(3_000, &[10, 2_000]), 512);
    assert!(phase[..2_001].iter().all(|&x| x == 0.0));
    assert_eq!(edges(&running), [2_000]);
}

/// A late trigger leaves the phase just below 1, with no early wrap (spec,
/// acceptance). The phase wraps once, on the trigger.
#[test]
fn a_late_trigger_holds_the_phase() {
    let (phase, running) = follow(&clock(3_000, &[0, 1_000, 2_500]), 512);
    assert!(phase[2_000..2_500].iter().all(|&x| x == LAST));
    assert_eq!(phase[2_500], 0.0);
    assert_eq!(fires(&phase), [0, 2_500]);
    assert_eq!(edges(&running), [1_000], "still running");
}

/// A trigger at the next period's length is the new period at once.
#[test]
fn the_latest_period_counts() {
    let (phase, _) = follow(&clock(3_000, &[0, 1_000, 1_500]), 512);
    assert!((phase[1_250] - 0.25).abs() < 1e-6);
    assert!((phase[1_750] - 0.5).abs() < 1e-6, "half of the new period of 500");
}

/// A clock that doubles its speed sends the phase back from just under a half,
/// which is too small a jump to be a wrap. So Phase Trigger does not fire on
/// that trigger, and Phase Scale with a Divide counts one cycle too few. Both
/// go on from the next trigger (clock.md, Clock to Phase).
#[test]
fn doubling_the_speed_is_not_a_wrap() {
    let (phase, _) = follow(&clock(3_000, &[0, 1_000, 1_500, 2_000, 2_500]), 512);
    assert!((phase[1_499] - 0.499).abs() < 1e-6);
    assert_eq!(fires(&phase), [0, 2_000, 2_500]);
    let mut scale = PhaseScale::new();
    scale.set_param(PhaseScale::DIVIDE, 2.0);
    let (reset, mut halved) = (vec![0.0; phase.len()], vec![0.0; phase.len()]);
    run(
        &mut scale,
        48_000.0,
        &[&phase, &reset],
        &[true, false],
        &mut [&mut halved],
        &[],
    );
    assert!(halved[1_500] < 1e-6, "the wrap at 1500 is not counted");
    assert!((halved[2_000] - 0.5).abs() < 1e-6, "so the one at 2000 is the first");
    assert!(halved[2_500] < 1e-6, "and the one at 2500 is the second");
}

/// After two periods with no trigger the clock has stopped: `running` goes low
/// and the phase holds (spec, acceptance). A trigger exactly two periods after
/// the last one is in time, one frame later is not.
#[test]
fn it_stops_after_two_periods() {
    for gap in [1_999, 2_000] {
        let last = 1_000 + gap;
        let (phase, running) = follow(&clock(6_000, &[0, 1_000, last]), 512);
        assert_eq!(edges(&running), [1_000], "gap {gap}: still running");
        assert_eq!(phase[last], 0.0, "gap {gap}");
        assert!(phase[last + 100] > 0.0, "gap {gap}: it runs on at the new period");
    }
    let (phase, running) = follow(&clock(6_000, &[0, 1_000, 3_001]), 512);
    assert_eq!(edges(&running), [1_000, 3_001]);
    assert!(phase[2_000..3_001].iter().all(|&x| x == LAST), "it holds");
    assert!(phase[3_001..].iter().all(|&x| x == 0.0), "a new measurement");
}

/// After a stop, the next trigger starts a new measurement: it wraps the held
/// phase, so it fires, and the one after it finds the phase at 0 and does not.
#[test]
fn it_starts_again_after_a_stop() {
    let (phase, running) = follow(&clock(12_000, &[0, 1_000, 2_000, 8_000, 9_000, 10_000]), 512);
    assert_eq!(edges(&running), [1_000, 4_001, 9_000]);
    assert_eq!(fires(&phase), [0, 2_000, 8_000, 10_000]);
}

/// Two triggers close together, as from a bouncing switch, measure a tiny
/// period. The clock then counts as stopped, so a whole period passes at 0.
#[test]
fn a_bounce_measures_a_tiny_period() {
    let (phase, running) = follow(&clock(4_500, &[0, 1_000, 1_003, 2_000, 3_000]), 512);
    assert_eq!(edges(&running), [1_000, 1_010, 3_000]);
    assert!(phase[1_010..2_000].iter().all(|&x| x == LAST));
    assert!(phase[2_000..=3_000].iter().all(|&x| x == 0.0));
}

/// A high clock is one trigger, however long it stays high, and a bad value is
/// low.
#[test]
fn it_follows_rising_edges() {
    let mut input = clock(4_000, &[]);
    input[0..500].fill(1.0);
    input[1_000..1_500].fill(1.0);
    input[1_600] = f32::NAN;
    let (phase, running) = follow(&input, 512);
    assert_eq!(edges(&running), [1_000, 3_001]);
    assert!((phase[1_250] - 0.25).abs() < 1e-6);
}

/// The output is the same at any block size.
#[test]
fn block_size_does_not_change_the_output() {
    let input = clock(9_000, &[0, 1_000, 2_000, 2_700, 3_400, 5_000, 8_000, 8_010, 8_500]);
    let whole = follow(&input, input.len());
    for block in [1, 77, 512] {
        assert_eq!(follow(&input, block), whole, "block {block}");
    }
}

/// The phase never reaches 1, and every point of a multiplied clock comes on
/// time, also where the period does not divide evenly.
#[test]
fn a_multiplied_clock_is_on_time() {
    for period in [7usize, 999, 1_000, 24_000] {
        let input = clock(period * 4, &[0, period, 2 * period, 3 * period]);
        let (phase, _) = follow(&input, 512);
        assert!(phase.iter().all(|&x| x < 1.0));
        for parts in [2, 3, 4, 5, 6, 7, 8] {
            for k in 0..period {
                let step = (f64::from(phase[period + k]) * parts as f64).floor() as usize;
                assert_eq!(step, k * parts / period, "period {period}, {parts} parts, sample {k}");
            }
        }
    }
}
