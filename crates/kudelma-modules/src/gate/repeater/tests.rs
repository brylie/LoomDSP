use super::*;
use kudelma_core::testing::{output_high, run_with_transport};
use kudelma_core::{TimeSignature, TransportInfo, TransportSettings};

/// One sample is a millisecond, so times in seconds are easy to read.
const RATE: f32 = 1_000.0;
const BURST: f32 = 1.0;
const NOTES: f32 = 1.0;

/// What the outputs did: the frames of each trigger and end, and the gate as
/// spans from its first high frame to the frame after its last.
#[derive(Debug, PartialEq, Clone)]
struct Played {
    triggers: Vec<usize>,
    gates: Vec<(usize, usize)>,
    ends: Vec<usize>,
}

/// A repeater at [`RATE`] with these parameters.
fn repeater(params: &[(usize, f32)]) -> Repeater {
    repeater_at(RATE, params)
}

/// A repeater at `rate` with these parameters.
fn repeater_at(rate: f32, params: &[(usize, f32)]) -> Repeater {
    let mut module = Repeater::new(&ModuleConfig {
        sample_rate: rate,
        max_block: 512,
    });
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module
}

/// A signal that is high in each span, from its first frame to before its last.
fn spans(frames: usize, high: &[(usize, usize)]) -> Vec<f32> {
    (0..frames)
        .map(|i| trigger(high.iter().any(|&(from, to)| (from..to).contains(&i))))
        .collect()
}

/// The frames where `out` is high.
fn frames_high(out: &[f32]) -> Vec<usize> {
    (0..out.len()).filter(|&i| output_high(out[i])).collect()
}

/// A transport at `tempo` in 4/4 at [`RATE`], running or stopped.
fn transport(tempo: f64, running: bool) -> TransportInfo {
    transport_at(RATE, tempo, running)
}

/// A transport at `tempo` in 4/4 at `rate`, running or stopped.
fn transport_at(rate: f32, tempo: f64, running: bool) -> TransportInfo {
    TransportInfo::new(
        rate,
        TransportSettings {
            tempo,
            time_signature: TimeSignature::FOUR_FOUR,
            running,
        },
        0.0,
    )
}

/// Plays `gate` and `reset` at [`RATE`] in blocks of `block` frames.
fn play(module: &mut Repeater, gate: &[f32], reset: &[f32], block: usize, transport: TransportInfo) -> Played {
    play_at(module, RATE, gate, reset, block, transport)
}

/// Plays `gate` and `reset` at `rate` in blocks of `block` frames.
fn play_at(
    module: &mut Repeater,
    rate: f32,
    gate: &[f32],
    reset: &[f32],
    block: usize,
    transport: TransportInfo,
) -> Played {
    let frames = gate.len();
    let mut outs = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
    let mut at = 0;
    while at < frames {
        let to = (at + block).min(frames);
        let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(|out| &mut out[at..to]).collect();
        run_with_transport(
            module,
            rate,
            transport.later(at),
            &[&gate[at..to], &reset[at..to]],
            &[true, true],
            &mut parts,
            &[],
        );
        at = to;
    }
    let mut gates: Vec<(usize, usize)> = Vec::new();
    for i in frames_high(&outs[1]) {
        match gates.last_mut() {
            Some(span) if span.1 == i => span.1 = i + 1,
            _ => gates.push((i, i + 1)),
        }
    }
    Played {
        triggers: frames_high(&outs[0]),
        gates,
        ends: frames_high(&outs[2]),
    }
}

/// Plays with no reset and a stopped transport at 120 BPM.
fn play_simple(module: &mut Repeater, gate: &[f32], block: usize) -> Played {
    let silent = vec![0.0; gate.len()];
    play(module, gate, &silent, block, transport(120.0, false))
}

/// While high, repeat k fires on the first frame at or after k spacings from
/// the edge, even when the spacing is not a whole number of frames, and the
/// frames are the same at every block size.
#[test]
fn repeats_land_on_exact_spacings_at_every_block_size() {
    // 12.5 ms at 1 sample per ms: due at 100, 112.5, 125, 137.5, ...
    let gate = spans(200, &[(100, 160)]);
    let mut first = None;
    for block in [1, 77, 512] {
        let mut module = repeater(&[(Repeater::TIME, 0.0125)]);
        let played = play_simple(&mut module, &gate, block);
        assert_eq!(played.triggers, vec![100, 113, 125, 138, 150], "block {block}");
        if let Some(first) = &first {
            assert_eq!(&played, first, "block {block}");
        }
        first = Some(played);
    }
}

/// While high stops at the fall: the gate ends there, and End fires on that
/// frame because a repeat fired.
#[test]
fn while_high_stops_at_the_fall() {
    let gate = spans(100, &[(10, 45)]);
    let mut module = repeater(&[(Repeater::TIME, 0.01), (Repeater::WIDTH, 0.8)]);
    let played = play_simple(&mut module, &gate, 64);
    assert_eq!(played.triggers, vec![10, 20, 30, 40]);
    assert_eq!(played.gates, vec![(10, 18), (20, 28), (30, 38), (40, 45)]);
    assert_eq!(played.ends, vec![45]);
}

/// A burst fires Count repeats from the edge, whatever the input does, and
/// End fires with the last.
#[test]
fn a_burst_fires_count_repeats() {
    let gate = spans(200, &[(5, 6)]);
    let mut module = repeater(&[(Repeater::MODE, BURST), (Repeater::COUNT, 5.0), (Repeater::TIME, 0.02)]);
    let played = play_simple(&mut module, &gate, 32);
    assert_eq!(played.triggers, vec![5, 25, 45, 65, 85]);
    assert_eq!(played.ends, vec![85]);
    assert_eq!(played.gates.len(), 5);
    assert_eq!(played.gates[4], (85, 95));
}

/// A new edge restarts the repeats from that edge, in both modes; an
/// interrupted burst does not fire End.
#[test]
fn a_new_edge_restarts() {
    let gate = spans(200, &[(0, 1), (30, 31)]);
    let mut module = repeater(&[(Repeater::MODE, BURST), (Repeater::COUNT, 4.0), (Repeater::TIME, 0.02)]);
    let played = play_simple(&mut module, &gate, 7);
    assert_eq!(played.triggers, vec![0, 20, 30, 50, 70, 90]);
    assert_eq!(played.ends, vec![90]);
}

/// Reset stops the repeats and lowers the gate, and End does not fire.
#[test]
fn reset_stops_without_end() {
    let gate = spans(100, &[(0, 1)]);
    let reset = spans(100, &[(25, 26)]);
    let mut module = repeater(&[(Repeater::MODE, BURST), (Repeater::COUNT, 8.0), (Repeater::TIME, 0.01)]);
    let played = play(&mut module, &gate, &reset, 13, transport(120.0, false));
    assert_eq!(played.triggers, vec![0, 10, 20]);
    assert_eq!(played.gates.last(), Some(&(20, 25)));
    assert!(played.ends.is_empty());
}

/// The gate is high at least one frame and low at least one before the
/// next repeat, at both ends of Width.
#[test]
fn the_gate_keeps_one_frame_each_way() {
    let gate = spans(60, &[(0, 60)]);
    for (width, length) in [(0.0, 1), (1.0, 9)] {
        let mut module = repeater(&[(Repeater::TIME, 0.01), (Repeater::WIDTH, width)]);
        let played = play_simple(&mut module, &gate, 60);
        assert_eq!(played.gates[0], (0, length), "width {width}");
        assert_eq!(played.gates[1].0, 10, "width {width}");
    }
}

/// Notes space the repeats by the note length at the tempo, while stopped too.
#[test]
fn notes_follow_the_tempo() {
    let gate = spans(1_000, &[(0, 1_000)]);
    // At 120 BPM and 1 sample per ms, a 1/16 note is 125 samples.
    for running in [true, false] {
        let mut module = repeater(&[(Repeater::TIME_MODE, NOTES)]);
        let silent = vec![0.0; gate.len()];
        let played = play(&mut module, &gate, &silent, 100, transport(120.0, running));
        assert_eq!(
            played.triggers,
            vec![0, 125, 250, 375, 500, 625, 750, 875],
            "running {running}"
        );
    }
}

/// A turned knob changes the next gap, not the ones before it.
#[test]
fn the_spacing_is_read_at_each_repeat() {
    let gate = spans(100, &[(0, 100)]);
    let silent = vec![0.0; gate.len()];
    let mut module = repeater(&[(Repeater::TIME, 0.01)]);
    let mut triggers = play(&mut module, &gate[..25], &silent[..25], 25, transport(120.0, false)).triggers;
    module.set_param(Repeater::TIME, 0.02);
    let later = play(
        &mut module,
        &gate[25..],
        &silent[25..],
        75,
        transport(120.0, false).later(25),
    );
    triggers.extend(later.triggers.iter().map(|i| i + 25));
    // The repeat at 20 set the next due time at 30, before the turn.
    assert_eq!(triggers, vec![0, 10, 20, 30, 50, 70, 90]);
}

/// While high, End fires once per run, on the frame of the fall, and only
/// if a repeat fired since the rise; a high gate falls at once. At block
/// sizes 1, 77, and 512, with four runs: a fall during a gate, a fall
/// between gates, a run reset before its fall (so no repeat is left to end
/// and End does not fire), and a long run whose fall is its only End.
#[test]
fn while_high_ends_once_per_run() {
    let gate = spans(400, &[(10, 23), (40, 57), (80, 90), (120, 380)]);
    let reset = spans(400, &[(85, 86)]);
    for block in [1, 77, 512] {
        let mut module = repeater(&[(Repeater::TIME, 0.01)]);
        let played = play(&mut module, &gate, &reset, block, transport(120.0, false));
        // A fall during a gate ends it at once; a fall between gates leaves
        // the last one as it was; the reset run's fall at 90 fires nothing.
        assert_eq!(played.ends, vec![23, 57, 380], "block {block}");
        assert!(played.gates.contains(&(20, 23)), "block {block}: {:?}", played.gates);
        assert!(played.gates.contains(&(50, 55)), "block {block}: {:?}", played.gates);
        assert!(played.gates.contains(&(80, 85)), "block {block}: {:?}", played.gates);
        // The long run repeats 26 times and ends once.
        let long = played.triggers.iter().filter(|&&i| (120..380).contains(&i)).count();
        assert_eq!(long, 26, "block {block}");
    }
}

/// An input that rises only to 0.15 never crosses the gate's high threshold
/// (ADR-0068): no repeat, no gate, and no End.
#[test]
fn a_rise_below_the_threshold_is_no_run() {
    let gate: Vec<f32> = (0..100)
        .map(|i| if (10..50).contains(&i) { 0.15 } else { 0.0 })
        .collect();
    let mut module = repeater(&[]);
    let played = play_simple(&mut module, &gate, 32);
    assert!(played.triggers.is_empty() && played.gates.is_empty() && played.ends.is_empty());
}

/// At 48 kHz, a time of 12.5 ms, which an `f32` holds as 0.012500000186 s,
/// fires each of 100 repeats on its exact frame, 600 apart: the tolerance
/// grows with the time since the edge, as the error does.
#[test]
fn a_hundred_repeats_land_on_their_exact_frames() {
    const RATE_48K: f32 = 48_000.0;
    let frames = 600 * 100;
    let gate = spans(frames, &[(0, frames)]);
    let silent = vec![0.0; frames];
    for block in [1, 77, 512] {
        let mut module = repeater_at(RATE_48K, &[(Repeater::TIME, 0.0125)]);
        let played = play_at(
            &mut module,
            RATE_48K,
            &gate,
            &silent,
            block,
            transport_at(RATE_48K, 120.0, false),
        );
        let expected: Vec<usize> = (0..100).map(|k| 600 * k).collect();
        assert_eq!(played.triggers, expected, "block {block}");
    }
}

/// After a million frames of one run, a repeat due on a whole frame still
/// fires on that frame: the tolerance stops at half a frame, so it never
/// reaches back to the frame before.
#[test]
fn a_long_run_stays_on_its_frames() {
    let frames = 1_000_500;
    let gate = spans(frames, &[(0, frames)]);
    let silent = vec![0.0; frames];
    let mut module = repeater(&[(Repeater::TIME, 0.125)]);
    let played = play(&mut module, &gate, &silent, 512, transport(120.0, false));
    let expected: Vec<usize> = (0..=frames / 125).map(|k| 125 * k).filter(|&i| i < frames).collect();
    assert_eq!(played.triggers, expected);
}

/// The count is read at each due repeat. Lowered below the repeats a burst
/// has fired, it ends the burst at the next due time with End and no
/// repeat; lowered to a count still ahead, the burst stops there.
#[test]
fn a_lowered_count_ends_the_burst_at_its_next_due_time() {
    let gate = spans(100, &[(0, 1)]);
    let silent = vec![0.0; gate.len()];
    for (count, triggers, end) in [(2.0, vec![0, 10, 20, 30], 40), (5.0, vec![0, 10, 20, 30, 40], 40)] {
        let mut module = repeater(&[(Repeater::MODE, BURST), (Repeater::COUNT, 8.0), (Repeater::TIME, 0.01)]);
        let first = play(&mut module, &gate[..35], &silent[..35], 35, transport(120.0, false));
        assert!(first.ends.is_empty(), "count {count}: no End before the turn");
        module.set_param(Repeater::COUNT, count);
        let later = play(
            &mut module,
            &gate[35..],
            &silent[35..],
            65,
            transport(120.0, false).later(35),
        );
        let mut all = first.triggers;
        all.extend(later.triggers.iter().map(|i| i + 35));
        assert_eq!(all, triggers, "count {count}");
        let ends: Vec<usize> = later.ends.iter().map(|i| i + 35).collect();
        assert_eq!(ends, vec![end], "count {count}");
    }
}

/// An input that is high at a reset must fall and rise again to start a
/// new run.
#[test]
fn a_reset_while_high_waits_for_a_new_rise() {
    let gate = spans(100, &[(0, 50), (70, 100)]);
    let reset = spans(100, &[(25, 26)]);
    let mut module = repeater(&[(Repeater::TIME, 0.01)]);
    let played = play(&mut module, &gate, &reset, 16, transport(120.0, false));
    assert_eq!(played.triggers, vec![0, 10, 20, 70, 80, 90]);
    assert!(played.ends.is_empty(), "{:?}", played.ends);
}

/// A parameter index past the last changes nothing.
#[test]
fn an_unknown_parameter_changes_nothing() {
    let mut module = repeater(&[]);
    module.set_param(REPEATER.params.len(), 0.5);
    let fresh = repeater(&[]);
    assert_eq!(
        (
            module.burst,
            module.time_mode,
            module.time,
            module.note,
            module.count,
            module.width
        ),
        (
            fresh.burst,
            fresh.time_mode,
            fresh.time,
            fresh.note,
            fresh.count,
            fresh.width
        )
    );
}

/// The count of repeats in a run stops at its largest value, so a run
/// that goes on for weeks still ends with `end` on its fall.
#[test]
fn the_repeat_count_saturates() {
    let mut module = repeater(&[]);
    let mut run = Run {
        burst: false,
        edge: 0.0,
        due: 0.0,
        interval: None,
        fired: u32::MAX,
        repeating: true,
    };
    module.fire(&mut run, 10.0, 0.5);
    assert_eq!(run.fired, u32::MAX);
}

/// The choice Fit of `time_mode`.
const FIT: f32 = 2.0;

/// In Fit, `count` even repeats fill the time to the next gate, for every
/// count, at every block size. The first gate, with nothing measured, uses
/// Time, and no repeat falls on the next gate.
#[test]
fn fit_spreads_the_count_over_the_time_between_gates() {
    const PERIOD: usize = 12_000;
    let gate = spans(
        3 * PERIOD,
        &[(0, 10), (PERIOD, PERIOD + 10), (2 * PERIOD, 2 * PERIOD + 10)],
    );
    for count in [1, 2, 3, 4, 7, 64] {
        let params = [
            (Repeater::MODE, BURST),
            (Repeater::TIME_MODE, FIT),
            (Repeater::TIME, 0.1),
            (Repeater::COUNT, count as f32),
        ];
        // The first run is every 100 frames. The others are on the first
        // frame at or after each exact share.
        let first = (0..count).map(|k| k * 100);
        let fitted = (1..3).flat_map(|n| (0..count).map(move |k| n * PERIOD + (k * PERIOD).div_ceil(count)));
        let expected: Vec<usize> = first.chain(fitted).collect();
        for block in [1, 77, 512] {
            let played = play_simple(&mut repeater(&params), &gate, block);
            assert_eq!(played.triggers, expected, "count {count}, block {block}");
        }
    }
}

/// In Fit and While high, the fall of the gate stops the run, so only the
/// repeats inside the gate play.
#[test]
fn fit_while_high_stops_at_the_fall() {
    let gate = spans(200, &[(0, 1), (100, 160)]);
    let params = [(Repeater::TIME_MODE, FIT), (Repeater::COUNT, 4.0)];
    let played = play_simple(&mut repeater(&params), &gate, 77);
    assert_eq!(played.triggers, [0, 100, 125, 150]);
}

/// A long pause between steady gates changes no spacing after it.
#[test]
fn a_pause_does_not_stretch_a_fitted_run() {
    let gate = spans(61_000, &[(0, 1), (100, 101), (60_100, 60_101), (60_200, 60_201)]);
    let params = [
        (Repeater::MODE, BURST),
        (Repeater::TIME_MODE, FIT),
        (Repeater::COUNT, 2.0),
        (Repeater::TIME, 0.02),
    ];
    let played = play_simple(&mut repeater(&params), &gate, 512);
    assert_eq!(played.triggers, [0, 20, 100, 150, 60_100, 60_150, 60_200, 60_250]);
}

/// Repeats that would last under two frames keep two, one high and one low,
/// so the next gate cuts the run short.
#[test]
fn a_fitted_run_keeps_two_frames_a_repeat() {
    let gate = spans(30, &[(0, 1), (10, 11), (20, 21)]);
    let params = [
        (Repeater::MODE, BURST),
        (Repeater::TIME_MODE, FIT),
        (Repeater::COUNT, 64.0),
        (Repeater::TIME, 0.004),
    ];
    let played = play_simple(&mut repeater(&params), &gate, 77);
    assert_eq!(played.triggers, [0, 4, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28]);
    assert!(played.ends.is_empty(), "{:?}", played.ends);
}

/// The measure runs in every time mode, and a reset keeps it, so a switch to
/// Fit finds it ready.
#[test]
fn the_measure_is_ready_before_fit() {
    let mut module = repeater(&[(Repeater::MODE, BURST), (Repeater::COUNT, 2.0)]);
    let gate = spans(150, &[(0, 1), (100, 101)]);
    play(
        &mut module,
        &gate,
        &spans(150, &[(120, 121)]),
        77,
        transport(120.0, false),
    );
    module.set_param(Repeater::TIME_MODE, FIT);
    let played = play_simple(&mut module, &spans(150, &[(50, 51)]), 77);
    // 100 frames from the last gate, so two repeats 50 apart.
    assert_eq!(played.triggers, [50, 100]);
}
