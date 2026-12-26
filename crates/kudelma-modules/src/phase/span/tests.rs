use super::*;
use kudelma_core::{ModuleConfig, TimeSignature, TransportInfo, TransportSettings};

const RATE: f32 = 48_000.0;

/// A Phase Span of `bars` bars, as the `Controller` starts one.
fn module(bars: f32) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = SPAN.role else {
        unreachable!()
    };
    let mut m = create(&ModuleConfig {
        sample_rate: RATE,
        max_block: 4_096,
    });
    m.set_param(SpanPhase::BARS, bars);
    m
}

/// A running transport in `signature` at `position` quarter notes.
fn transport(signature: TimeSignature, position: f64) -> TransportInfo {
    TransportInfo::new(
        RATE,
        TransportSettings {
            time_signature: signature,
            ..TransportSettings::default()
        },
        position,
    )
}

/// The phase, trigger, and bar outputs of `m` over `frames` frames.
fn render(m: &mut dyn Module, transport: TransportInfo, frames: usize) -> [Vec<f32>; 3] {
    let zeros = vec![0.0; frames];
    let mut outs = [zeros.clone(), zeros.clone(), zeros.clone()];
    let mut end = zeros.clone();
    let ctx = ProcessContext::new(RATE, frames, &[]).with_transport(transport);
    let [phase, trigger, bar] = &mut outs;
    kudelma_core::testing::run_with_context(m, &ctx, &[&zeros], &[false], &mut [phase, trigger, &mut end, bar]);
    outs
}

/// One bar of span equals the bar phase bit for bit.
#[test]
fn one_bar_is_the_bar_phase() {
    for signature in [
        TimeSignature::FOUR_FOUR,
        TimeSignature::new(3, 4),
        TimeSignature::new(7, 8),
    ] {
        let t = transport(signature, 5.3);
        let [phase, ..] = render(module(1.0).as_mut(), t, 4_096);
        for (i, &p) in phase.iter().enumerate() {
            assert_eq!(p.to_bits(), t.bar_phase_at(i).to_bits(), "{signature}, frame {i}");
        }
    }
}

/// A new module at any position reads the same as one that played there
/// from bar 1: the value is a function of the position only.
#[test]
fn the_value_depends_only_on_the_position() {
    let four = TimeSignature::FOUR_FOUR;
    for position in [0.0, 3.99, 16.0, 47.25, 1_000.5] {
        let [phase, _, bar] = render(module(8.0).as_mut(), transport(four, position), 1);
        let span = 8.0 * 4.0;
        let want = (position / span).fract() as f32;
        assert!(
            (phase[0] - want).abs() < 1e-6,
            "{position}: {} against {want}",
            phase[0]
        );
        let want_bar = ((position / 4.0).floor() as u64) % 8;
        assert_eq!((bar[0] * 8.0) as u64, want_bar, "{position}");
    }
}

/// The trigger fires at bar 1 and then at each span start, and nowhere
/// else; a module added mid-span does not fire.
#[test]
fn the_trigger_fires_only_at_span_starts() {
    // 120 BPM: a quarter note is 24 000 frames, a bar of 4/4 96 000.
    let t = transport(TimeSignature::FOUR_FOUR, 0.0);
    let [_, trigger, _] = render(module(2.0).as_mut(), t, 400_000);
    let fired: Vec<usize> = (0..trigger.len()).filter(|&i| trigger[i] > 0.5).collect();
    assert_eq!(fired, [0, 192_000, 384_000]);
    let mid = transport(TimeSignature::FOUR_FOUR, 3.0);
    let [_, trigger, _] = render(module(2.0).as_mut(), mid, 1_000);
    assert!(trigger.iter().all(|&v| v == 0.0));
}

/// While stopped the phase holds and nothing fires.
#[test]
fn a_stopped_transport_holds_and_does_not_fire() {
    let stopped = TransportInfo::new(
        RATE,
        TransportSettings {
            running: false,
            ..TransportSettings::default()
        },
        0.0,
    );
    let [phase, trigger, _] = render(module(4.0).as_mut(), stopped, 512);
    assert!(phase.iter().all(|&p| p == 0.0));
    assert!(trigger.iter().all(|&v| v == 0.0));
}

/// The bar output agrees with the phase on every frame: it is
/// `floor(phase × bars)`, and 0 on each frame that fires. It scans the
/// frames around many span starts at odd tempos, where two separate
/// quotients once disagreed (97 BPM, 3 bars, frame 16 745 567).
#[test]
fn the_bar_agrees_with_the_phase_at_every_span_start() {
    let mut starts = 0;
    for tempo in 97..=173 {
        for bars in [3u32, 4, 5, 7] {
            let settings = TransportSettings {
                tempo: f64::from(tempo),
                ..TransportSettings::default()
            };
            let start = TransportInfo::new(RATE, settings, 0.0);
            let span = f64::from(bars) * 4.0 * 60.0 / f64::from(tempo) * f64::from(RATE);
            let mut frames: Vec<u64> = (1..=60).map(|k| (f64::from(k) * span).round() as u64).collect();
            if tempo == 97 && bars == 3 {
                frames.push(16_745_567);
            }
            for frame in frames {
                let mut m = module(bars as f32);
                let first = frame - 3;
                let [phase, fired, bar] = render(m.as_mut(), start.later(first as usize), 6);
                assert!(
                    fired.contains(&1.0),
                    "{tempo} BPM, {bars} bars: no start near frame {frame}"
                );
                starts += 1;
                for i in 0..6 {
                    let counted = ((f64::from(phase[i]) * f64::from(bars)).floor() as u64).min(u64::from(bars) - 1);
                    let want = fraction(counted, u64::from(bars));
                    let at = first as usize + i;
                    assert_eq!(
                        bar[i], want,
                        "{tempo} BPM, {bars} bars, frame {at}: bar disagrees with phase {}",
                        phase[i]
                    );
                    if fired[i] == 1.0 {
                        assert_eq!(
                            bar[i], 0.0,
                            "{tempo} BPM, {bars} bars, frame {at}: a start not in bar 0"
                        );
                    }
                }
            }
        }
    }
    assert!(starts > 18_000);
}

/// The sample rate of the tests below. At 120 BPM a quarter note is 500
/// frames, and a bar of 4/4 is 2,000.
const SLOW: f32 = 1_000.0;

/// What a Phase Span played: whole phase and bar outputs, and the frames of
/// each trigger.
#[derive(Default, Debug, PartialEq)]
struct Played {
    phase: Vec<f32>,
    bar: Vec<f32>,
    starts: Vec<usize>,
    ends: Vec<usize>,
}

/// A transport at [`SLOW`], `tempo` BPM in 4/4, at `position` quarter notes.
fn slow(tempo: f64, position: f64, running: bool) -> TransportInfo {
    let settings = TransportSettings {
        tempo,
        running,
        ..TransportSettings::default()
    };
    TransportInfo::new(SLOW, settings, position)
}

/// A Phase Span of `bars` bars in Once.
fn once(bars: f32) -> Box<dyn Module> {
    let mut m = module(bars);
    m.set_param(SpanPhase::MODE, 1.0);
    m
}

/// Plays `frames` frames more onto `played`, in blocks of `block`, with a
/// trigger in `start` on each of the frames `at`, counted over all of
/// `played`.
fn play(m: &mut dyn Module, played: &mut Played, transport: TransportInfo, frames: usize, at: &[usize], block: usize) {
    let mut done = 0;
    while done < frames {
        let n = block.min(frames - done);
        let first = played.phase.len();
        let start: Vec<f32> = (first..first + n).map(|i| trigger(at.contains(&i))).collect();
        let mut outs = [vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]];
        let mut parts: Vec<&mut [f32]> = outs.iter_mut().map(|out| &mut out[..]).collect();
        kudelma_core::testing::run_with_transport(m, SLOW, transport.later(done), &[&start], &[true], &mut parts, &[]);
        let high = |out: &[f32]| -> Vec<usize> { (0..n).filter(|&i| out[i] > 0.5).map(|i| first + i).collect() };
        played.starts.extend(high(&outs[1]));
        played.ends.extend(high(&outs[2]));
        played.phase.extend(&outs[0]);
        played.bar.extend(&outs[3]);
        done += n;
    }
}

/// A run of 4 bars started at bar 2, beat 3 ends at bar 6, beat 3, to the
/// frame, at every block size. Its phase and bar count from its own start,
/// and after its end the phase waits just below 1 for good.
#[test]
fn a_run_lasts_its_bars_from_where_it_started() {
    for block in [1, 77, 512] {
        let mut played = Played::default();
        // From bar 2, so beat 3 is 1,000 frames in.
        play(
            once(4.0).as_mut(),
            &mut played,
            slow(120.0, 4.0, true),
            30_000,
            &[1_000],
            block,
        );
        assert_eq!((&played.starts[..], &played.ends[..]), (&[1_000][..], &[9_000][..]));
        assert!(played.phase[..=1_000].iter().all(|&p| p == 0.0), "block {block}");
        assert_eq!(played.phase[3_000], 0.25);
        assert_eq!(played.bar[2_999..=3_000], [0.0, 0.25]);
        assert!(played.phase[1_000..9_000].is_sorted());
        assert!(played.phase[9_000..].iter().all(|&p| p == 1.0_f32.next_down()));
        assert!(played.bar[9_000..].iter().all(|&b| b == 0.75));
    }
}

/// A tempo change in a run changes how long it lasts in time, not in bars.
#[test]
fn a_run_follows_a_tempo_change() {
    for block in [1, 77, 512] {
        let mut m = once(4.0);
        let mut played = Played::default();
        play(m.as_mut(), &mut played, slow(120.0, 4.0, true), 3_000, &[1_000], block);
        // At 10 quarter notes, 4 into the run. The other 12 last 250 frames
        // each.
        play(m.as_mut(), &mut played, slow(240.0, 10.0, true), 5_000, &[], block);
        assert_eq!(played.ends, [6_000], "block {block}");
    }
}

/// A stop holds the phase, and the run goes on after it.
#[test]
fn a_stop_holds_a_run() {
    let mut m = once(1.0);
    let mut played = Played::default();
    play(m.as_mut(), &mut played, slow(120.0, 0.0, true), 500, &[0], 77);
    play(m.as_mut(), &mut played, slow(120.0, 1.0, false), 700, &[], 77);
    assert!(played.phase[500..].iter().all(|&p| p == 0.25));
    play(m.as_mut(), &mut played, slow(120.0, 1.0, true), 2_000, &[], 77);
    assert_eq!(played.ends, [500 + 700 + 1_500]);
}

/// A return to bar 1 drops the run with no end. A start on the same frame
/// counts, and so does a run that is over: the phase goes back to 0.
#[test]
fn a_return_to_bar_one_drops_a_run() {
    for (first, at, starts) in [
        (500, &[0][..], &[0][..]),
        (500, &[0, 500], &[0, 500]),
        (2_500, &[0], &[0]),
    ] {
        let mut m = once(1.0);
        let mut played = Played::default();
        play(m.as_mut(), &mut played, slow(120.0, 1.0, true), first, at, 77);
        let ends = played.ends.len();
        let top = slow(120.0, 0.0, true).with_reset(true);
        play(m.as_mut(), &mut played, top, 400, at, 77);
        assert_eq!(played.phase[first], 0.0);
        assert_eq!(played.starts, starts);
        assert_eq!(played.ends.len(), ends, "no end from the return");
    }
}

/// Any other jump leaves the run where it was: it goes on, and its length
/// stays.
#[test]
fn a_run_goes_on_over_a_jump() {
    let mut m = once(1.0);
    let mut played = Played::default();
    play(m.as_mut(), &mut played, slow(120.0, 1.0, true), 500, &[0], 77);
    let far = slow(120.0, 40.0, true).with_jump(true);
    play(m.as_mut(), &mut played, far, 2_000, &[], 77);
    assert!((played.phase[500] - 0.25).abs() < 1e-6, "{}", played.phase[500]);
    assert_eq!(played.ends, [2_000]);
}

/// A start during a run begins it again, with no end. A start on the frame a
/// run is over fires both.
#[test]
fn a_new_start_begins_again() {
    let mut played = Played::default();
    play(
        once(1.0).as_mut(),
        &mut played,
        slow(120.0, 0.0, true),
        6_000,
        &[0, 700, 2_700],
        77,
    );
    assert_eq!(played.starts, [0, 700, 2_700]);
    assert_eq!(played.ends, [2_700, 4_700]);
    assert_eq!(played.phase[2_700], 0.0);
}

/// A start while the transport is stopped waits at 0, and the run begins
/// when the transport does.
#[test]
fn a_start_while_stopped_waits_for_the_transport() {
    let mut m = once(1.0);
    let mut played = Played::default();
    play(m.as_mut(), &mut played, slow(120.0, 3.0, false), 300, &[100], 77);
    assert!(played.starts.is_empty());
    play(m.as_mut(), &mut played, slow(120.0, 3.0, true), 2_500, &[], 77);
    assert_eq!((&played.starts[..], &played.ends[..]), (&[300][..], &[2_300][..]));
}

/// The length is fixed at the start: a turn of Bars does not reach the run.
#[test]
fn a_run_keeps_its_length() {
    let mut m = once(1.0);
    let mut played = Played::default();
    play(m.as_mut(), &mut played, slow(120.0, 0.0, true), 500, &[0], 77);
    m.set_param(SpanPhase::BARS, 8.0);
    play(m.as_mut(), &mut played, slow(120.0, 1.0, true), 3_000, &[], 77);
    assert_eq!(played.ends, [2_000]);
}

/// A change of mode fires nothing, and Once then waits at 0.
#[test]
fn a_change_of_mode_fires_nothing() {
    let mut m = module(1.0);
    let mut played = Played::default();
    play(m.as_mut(), &mut played, slow(120.0, 1.0, true), 500, &[], 77);
    m.set_param(SpanPhase::MODE, 1.0);
    play(m.as_mut(), &mut played, slow(120.0, 2.0, true), 3_000, &[], 77);
    assert!(played.phase[500..].iter().all(|&p| p == 0.0));
    m.set_param(SpanPhase::MODE, 0.0);
    // At 8 quarter notes, the start of a bar, less one frame.
    play(m.as_mut(), &mut played, slow(120.0, 7.998, true), 100, &[], 77);
    assert_eq!((played.starts, played.ends), (vec![3_501], vec![3_501]));
}

/// In Repeat, `end` fires where one span ends and the next begins, and not
/// at the first start, where no span ends. `start` does nothing.
#[test]
fn repeat_ends_each_span_where_the_next_begins() {
    let mut played = Played::default();
    play(
        module(1.0).as_mut(),
        &mut played,
        slow(120.0, 0.0, true),
        5_000,
        &[300],
        77,
    );
    assert_eq!(played.starts, [0, 2_000, 4_000]);
    assert_eq!(played.ends, [2_000, 4_000]);
}
