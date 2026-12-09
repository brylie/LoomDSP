use super::*;
use loom_core::testing::run_with_transport;
use loom_core::{ModuleConfig, TimeSignature, TransportInfo, TransportSettings};

const SAMPLE_RATE: f32 = 48_000.0;
/// Frames per beat at 120 BPM and 48 kHz.
const BEAT: usize = 24_000;

/// A new Clock with its defaults and then `params` set.
fn clock(params: &[(usize, f32)]) -> Box<dyn Module> {
    let ModuleRole::Dsp(create) = CLOCK.role else {
        unreachable!("the Clock is a DSP module")
    };
    let mut module = create(&ModuleConfig {
        sample_rate: SAMPLE_RATE,
        max_block: 1024,
    });
    for (index, param) in CLOCK.params.iter().enumerate() {
        module.set_param(index, param.default);
    }
    for &(index, value) in params {
        module.set_param(index, value);
    }
    module
}

/// Runs one call of `frames` frames and returns phase, trigger, gate.
fn call(module: &mut dyn Module, transport: TransportInfo, frames: usize) -> [Vec<f32>; 3] {
    let [phase, trigger, gate, ..] = call_all(module, transport, frames);
    [phase, trigger, gate]
}

/// Runs one call of `frames` frames and returns every output: phase,
/// trigger, and gates 1 to 4.
fn call_all(module: &mut dyn Module, transport: TransportInfo, frames: usize) -> [Vec<f32>; 6] {
    let mut outputs: [Vec<f32>; 6] = std::array::from_fn(|_| vec![0.0; frames]);
    {
        let mut slices: Vec<&mut [f32]> = outputs.iter_mut().map(Vec::as_mut_slice).collect();
        run_with_transport(module, SAMPLE_RATE, transport, &[], &[], &mut slices, &[]);
    }
    outputs
}

/// Frames where `signal` is high.
fn highs(signal: &[f32]) -> Vec<usize> {
    signal
        .iter()
        .enumerate()
        .filter(|&(_, &x)| x > 0.5)
        .map(|(i, _)| i)
        .collect()
}

fn running(time_signature: TimeSignature) -> TransportSettings {
    TransportSettings {
        time_signature,
        ..TransportSettings::default()
    }
}

/// Rates in beats: bars follow the metre, notes do not.
#[test]
fn rates_in_beats() {
    assert_eq!(rate_beats(0, 4.0), 16.0);
    assert_eq!(rate_beats(6, 3.5), 3.5);
    assert_eq!(rate_beats(7, 4.0), 6.0);
    assert_eq!(rate_beats(QUARTER, 3.5), 1.0);
    assert_eq!(rate_beats(13, 4.0), 1.5);
    assert!((rate_beats(14, 4.0) - 2.0 / 3.0).abs() < 1e-15);
    assert_eq!(rate_beats(21, 4.0), 0.125);
    assert_eq!(NOTE_LENGTHS.len(), 24);
    assert_eq!(NOTE_LENGTHS[QUARTER], "1/4");
    assert_eq!(rate_index(f32::NAN), 0);
    assert_eq!(rate_index(99.0), 23);
}

/// A playing transport from bar 1 fires on frame 0 and on every beat,
/// and the gate is high for the first half of each beat.
#[test]
fn quarter_notes_fire_on_each_beat() {
    let mut module = clock(&[]);
    let transport = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.0);
    let [phase, trig, gate] = call(module.as_mut(), transport, 4 * BEAT + 1);
    assert_eq!(highs(&trig), [0, BEAT, 2 * BEAT, 3 * BEAT, 4 * BEAT]);
    assert_eq!(phase[BEAT / 2], 0.5);
    assert_eq!(gate[0], 1.0);
    assert_eq!(gate[BEAT / 2 - 1], 1.0);
    assert_eq!(gate[BEAT / 2], 0.0);
    assert_eq!(highs(&gate).len(), 4 * BEAT / 2 + 1);
}

/// The gate width sets the high part of each cycle.
#[test]
fn gate_width_sets_the_high_part() {
    let mut module = clock(&[(WIDTH, 0.25)]);
    let transport = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.0);
    let [_, _, gate] = call(module.as_mut(), transport, BEAT);
    assert_eq!(highs(&gate).len(), BEAT / 4);
}

/// A module added halfway through a cycle does not fire until the next
/// cycle starts.
#[test]
fn joining_mid_cycle_waits_for_the_next_cycle() {
    let mut module = clock(&[]);
    let transport = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.5);
    let [_, trig, _] = call(module.as_mut(), transport, BEAT);
    assert_eq!(highs(&trig), [BEAT / 2]);
}

/// A stopped transport fires nothing and holds the phase, even across a
/// reset. Starting from bar 1 fires once, on the first frame.
#[test]
fn stopped_transport_holds_and_start_from_bar_one_fires_once() {
    let mut module = clock(&[]);
    let stopped = TransportSettings {
        running: false,
        ..TransportSettings::default()
    };
    let held = TransportInfo::new(SAMPLE_RATE, stopped, 2.25);
    let [phase, trig, _] = call(module.as_mut(), held, 256);
    assert!(phase.iter().all(|&p| p == 0.25));
    assert!(highs(&trig).is_empty());
    // A reset while stopped jumps to 0, but nothing fires yet.
    let reset = TransportInfo::new(SAMPLE_RATE, stopped, 0.0).with_jump(true);
    let [phase, trig, _] = call(module.as_mut(), reset, 256);
    assert!(phase.iter().all(|&p| p == 0.0));
    assert!(highs(&trig).is_empty());
    // Start: bar 1 fires on its first frame.
    let start = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.0);
    let [_, trig, _] = call(module.as_mut(), start, 256);
    assert_eq!(highs(&trig), [0]);
}

/// Starting again where a stop left off, mid-cycle, fires no trigger.
#[test]
fn continuing_mid_cycle_does_not_fire() {
    let mut module = clock(&[]);
    let stopped = TransportSettings {
        running: false,
        ..TransportSettings::default()
    };
    call(module.as_mut(), TransportInfo::new(SAMPLE_RATE, stopped, 1.3), 64);
    let start = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 1.3);
    let [_, trig, _] = call(module.as_mut(), start, 64);
    assert!(highs(&trig).is_empty());
}

/// A reset while playing fires once on bar 1, however far the position
/// jumped (rule 8).
#[test]
fn reset_while_playing_fires_once() {
    let mut module = clock(&[]);
    let settings = running(TimeSignature::FOUR_FOUR);
    call(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.3), 64);
    let reset = TransportInfo::new(SAMPLE_RATE, settings, 0.0).with_jump(true);
    let [_, trig, _] = call(module.as_mut(), reset, 64);
    assert_eq!(highs(&trig), [0]);
}

/// A jump that lands mid-cycle, such as a new time signature under a bar
/// rate, fires nothing, even when the phase moves by more than half.
#[test]
fn a_jump_mid_cycle_does_not_fire() {
    let mut module = clock(&[(RATE, 6.0)]);
    call(
        module.as_mut(),
        TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 1.0),
        64,
    );
    // At position 1 the bar phase is 0.25 in 4/4 and 0.8 in 5/16 (1.25 beats a bar).
    let jumped = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::new(5, 16)), 1.0).with_jump(true);
    let [phase, trig, _] = call(module.as_mut(), jumped, 64);
    assert!((phase[0] - 0.8).abs() < 1e-6);
    assert!(highs(&trig).is_empty());
}

/// Turning the rate moves the phase at once but fires no trigger.
#[test]
fn a_rate_change_does_not_fire() {
    let mut module = clock(&[]);
    let settings = running(TimeSignature::FOUR_FOUR);
    call(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.9), 64);
    // 1/4 at 0.9 beats is phase 0.9; 1/2 is phase 0.45: a jump of more than half.
    module.set_param(RATE, 9.0);
    let [phase, trig, _] = call(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.9), 64);
    assert!((phase[0] - 0.45).abs() < 1e-6);
    assert!(highs(&trig).is_empty());
}

/// A triplet quarter wraps three times in two beats, and is back on the
/// beat grid at bar 1 of each two beats.
#[test]
fn triplets_fire_three_times_in_two_beats() {
    let mut module = clock(&[(RATE, 14.0)]);
    let transport = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.0);
    let [_, trig, _] = call(module.as_mut(), transport, 2 * BEAT + 1);
    assert_eq!(highs(&trig), [0, 16_000, 32_000, 48_000]);
}

/// Index of `swing`.
const SWING: usize = SWINGS[0];
/// Index of `swing2`.
const SWING2: usize = SWINGS[1];
/// Index of `ratio2`.
const RATIO2: usize = RATIOS[0];
/// Index of `ratio3`.
const RATIO3: usize = RATIOS[1];
/// Index of the rate 1/16.
const SIXTEENTH: f32 = 18.0;

/// Frames where `signal` goes from low to high, counting frame 0 when it
/// starts high.
fn rises(signal: &[f32]) -> Vec<usize> {
    rises_after(signal, 0.0)
}

/// Frames where `signal` goes from low to high, where `before` is its level
/// on the frame before the first, the last level of the previous call. So
/// frame 0 counts only when the signal was low before it.
fn rises_after(signal: &[f32], before: f32) -> Vec<usize> {
    let mut previous = before;
    let mut rises = Vec::new();
    for (i, &x) in signal.iter().enumerate() {
        if x > 0.5 && previous <= 0.5 {
            rises.push(i);
        }
        previous = x;
    }
    rises
}

/// The ratio names run from 1/16 to 16 times, "Same" leaves the cycle as it
/// is, and the cycle lengths follow the names.
#[test]
fn ratios_in_beats() {
    assert_eq!(RATIO_NAMES.len(), 31);
    assert_eq!(RATIO_NAMES[0], "1/16");
    assert_eq!(RATIO_NAMES[SAME], "Same");
    assert_eq!(RATIO_NAMES[30], "16 times");
    assert_eq!(ratio_beats(SAME, 2.0 / 3.0).to_bits(), (2.0_f64 / 3.0).to_bits());
    assert_eq!(ratio_beats(0, 1.0), 16.0);
    assert_eq!(ratio_beats(13, 1.0), 3.0);
    assert_eq!(ratio_beats(17, 1.0), 1.0 / 3.0);
    assert_eq!(ratio_beats(30, 1.0), 1.0 / 16.0);
    assert_eq!(ratio_index(f32::NAN), 0);
    assert_eq!(ratio_index(99.0), 30);
}

/// With every swing at 50, the phase is `TransportInfo::phase_at` bit for
/// bit, at 10^5 frames for each of several rates, in 4/4, 3/4, and 7/8, and
/// gates 2 to 4 at "Same" are the main gate.
#[test]
fn swing_50_is_phase_at_bit_for_bit() {
    for time_signature in [
        TimeSignature::FOUR_FOUR,
        TimeSignature::new(3, 4),
        TimeSignature::new(7, 8),
    ] {
        for rate in [0.0, 7.0, 12.0, 14.0, 19.0, 23.0] {
            let mut module = clock(&[(RATE, rate)]);
            let settings = TransportSettings {
                tempo: 300.0,
                ..running(time_signature)
            };
            let transport = TransportInfo::new(SAMPLE_RATE, settings, 0.37);
            let [phase, _, gate, gate2, gate3, gate4] = call_all(module.as_mut(), transport, 100_000);
            let beats = rate_beats(rate as usize, transport.quarters_per_bar());
            for (i, &p) in phase.iter().enumerate() {
                assert_eq!(p.to_bits(), transport.phase_at(i, beats).to_bits(), "{rate} at {i}");
            }
            assert_eq!(gate, gate2);
            assert_eq!(gate, gate3);
            assert_eq!(gate, gate4);
        }
    }
}

/// A swing of two thirds on eighths makes the second eighth of each pair
/// start at two thirds of the quarter note, on the main gate and on Gate 2.
#[test]
fn a_swing_of_two_thirds_moves_the_second_eighth() {
    let mut module = clock(&[(RATE, 15.0), (SWING, 2.0 / 3.0), (SWING2, 2.0 / 3.0)]);
    let transport = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.0);
    let [_, trig, gate, gate2, ..] = call_all(module.as_mut(), transport, 2 * BEAT);
    let expected = [0, 2 * BEAT / 3, BEAT, BEAT + 2 * BEAT / 3];
    let near = |frames: Vec<usize>| {
        assert_eq!(frames.len(), expected.len(), "{frames:?}");
        for (&got, &want) in frames.iter().zip(&expected) {
            assert!(got.abs_diff(want) <= 1, "{frames:?}");
        }
    };
    near(highs(&trig));
    near(rises(&gate));
    near(rises(&gate2));
}

/// An LFO on `swing` and on `swing2` gives exactly one trigger and one
/// rise of each gate per cycle, 30 bars of 1/16, on the same frames at
/// block sizes 1, 77, and 512.
#[test]
fn modulated_swing_gives_one_wrap_per_cycle() {
    use loom_core::testing::run_assigned_with_context;
    // A lower sample rate keeps the run at block size 1 short.
    let sample_rate = 8_000.0;
    let settings = TransportSettings {
        tempo: 300.0,
        ..running(TimeSignature::FOUR_FOUR)
    };
    // 30 bars at 300 BPM.
    let frames = 30 * 4 * 8_000 * 60 / 300;
    // Two LFOs across the swing range, not in step with the cycles.
    let lfo = |period: f32| -> Vec<f32> {
        (0..frames)
            .map(|i| 0.65 + 0.15 * (std::f32::consts::TAU * i as f32 / period).sin())
            .collect()
    };
    let (swing, swing2) = (lfo(2_917.0), lfo(1_303.0));
    let render = |block: usize| -> [Vec<f32>; 6] {
        let mut module = clock(&[(RATE, SIXTEENTH)]);
        let start = TransportInfo::new(sample_rate, settings, 0.0);
        let mut outputs: [Vec<f32>; 6] = std::array::from_fn(|_| vec![0.0; frames]);
        let mut at = 0;
        while at < frames {
            let n = block.min(frames - at);
            let ctx = loom_core::ProcessContext::new(sample_rate, n, &[]).with_transport(start.later(at));
            let mut slices: Vec<&mut [f32]> = outputs.iter_mut().map(|o| &mut o[at..at + n]).collect();
            let assigned = [(SWING, &swing[at..at + n]), (SWING2, &swing2[at..at + n])];
            run_assigned_with_context(module.as_mut(), &ctx, &[], &[], &mut slices, &assigned);
            at += n;
        }
        outputs
    };
    let whole = render(512);
    let cycles = 30 * 16;
    assert_eq!(highs(&whole[1]).len(), cycles);
    assert_eq!(rises(&whole[2]).len(), cycles);
    assert_eq!(rises(&whole[3]).len(), cycles);
    // The swing moved the beats: some second sixteenths are late.
    let even = frames / cycles;
    assert!(highs(&whole[1]).iter().any(|&f| f % even > 1));
    for block in [1, 77] {
        assert_eq!(render(block), whole, "block size {block}");
    }
}

/// A rate change, a ratio change, and a jump in the middle of a cycle
/// raise no gate, the main gate included, even when the phase moves by more
/// than half a cycle, which a wrap detector that was not re-armed would take
/// for a wrap.
#[test]
fn a_change_mid_cycle_raises_no_gate() {
    let settings = running(TimeSignature::FOUR_FOUR);
    // Joined at 0.2 of a quarter: every phase is below the width, but no
    // cycle has started, so no gate is high.
    let mut module = clock(&[]);
    let joined = call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.2), 64);
    for gate in &joined[2..] {
        assert!(highs(gate).is_empty());
    }
    // A rate change. At 0.95 of a quarter every phase is past the width of
    // 25%, and every gate is low. A rate of 1 bar puts the phase at 0.2375:
    // down by 0.71, and below the width.
    let mut module = clock(&[(WIDTH, 0.25)]);
    call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.0), 64);
    call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.95), 64);
    module.set_param(RATE, 6.0);
    let moved = call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.95), 64);
    assert!((moved[0][0] - 0.2375).abs() < 1e-6);
    assert!(highs(&moved[1]).is_empty());
    for gate in &moved[2..] {
        assert!(highs(gate).is_empty());
    }
    // A ratio change. Gate 2 at "Same" is low at 0.3 of a quarter, past the
    // width. "3 times" moves its phase to 0.9: up by 0.6.
    let mut module = clock(&[(WIDTH, 0.25)]);
    call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.0), 64);
    let before = call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.3), 64);
    assert!(highs(&before[3]).is_empty());
    module.set_param(RATIO2, 17.0);
    let turned = call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.3), 64);
    assert!(highs(&turned[3]).is_empty());
    // A jump. At 0.95 of a quarter every gate is low; a jump to 0.1 moves
    // every phase down by 0.85, to below the width.
    let mut module = clock(&[(WIDTH, 0.25)]);
    call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.0), 64);
    call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.95), 64);
    let jumped = TransportInfo::new(SAMPLE_RATE, settings, 0.1).with_jump(true);
    let jumped = call_all(module.as_mut(), jumped, 64);
    assert!(highs(&jumped[1]).is_empty());
    for gate in &jumped[2..] {
        assert!(highs(gate).is_empty());
    }
}

/// A swing turned in the middle of a pair leaves the phase as it is until
/// the next pair's first frame, and moves it from there (clock.md, Held per
/// pair).
#[test]
fn a_swing_change_waits_for_the_next_pair() {
    // Eighths, so a pair is a quarter note.
    let mut module = clock(&[(RATE, 15.0)]);
    let settings = running(TimeSignature::FOUR_FOUR);
    call_all(
        module.as_mut(),
        TransportInfo::new(SAMPLE_RATE, settings, 0.0),
        BEAT / 4,
    );
    module.set_param(SWING, 0.75);
    // From a quarter of the way through pair 0 to half way through pair 1.
    let transport = TransportInfo::new(SAMPLE_RATE, settings, 0.25);
    let frames = 5 * BEAT / 4;
    let [phase, ..] = call_all(module.as_mut(), transport, frames);
    let next_pair = 3 * BEAT / 4;
    for (i, &p) in phase.iter().enumerate() {
        let expected = if i < next_pair {
            transport.phase_at(i, 0.5)
        } else {
            transport.swing_at(i, 0.5).phase(0.75)
        };
        assert_eq!(p.to_bits(), expected.to_bits(), "at {i}");
    }
    // The swing moved the phase in the next pair: at a third of a pair the
    // first eighth is under half way, not two thirds.
    let third = next_pair + BEAT / 3;
    assert!((phase[third] - 4.0 / 9.0).abs() < 1e-5, "{}", phase[third]);
}

/// At 16 times a 1/32 triplet and tempo 299, a cycle of about 50.17 frames
/// that is not a whole number of frames, with a width of 1 percent, Gate 2
/// is high on each wrap frame, also where the phase is already past the
/// width, and low on the next. The main gate, about 802.7 frames a cycle,
/// rises once a cycle too.
#[test]
fn short_cycles_still_give_a_gate() {
    let mut module = clock(&[(RATE, 23.0), (RATIO2, 30.0), (WIDTH, 0.01)]);
    let settings = TransportSettings {
        tempo: 299.0,
        ..running(TimeSignature::FOUR_FOUR)
    };
    let transport = TransportInfo::new(SAMPLE_RATE, settings, 0.0);
    let frames = 5_000;
    let [_, _, gate, gate2, _, _] = call_all(module.as_mut(), transport, frames);
    let quarter = f64::from(SAMPLE_RATE) * 60.0 / 299.0;
    let cycle2 = quarter / 192.0;
    let cycle = quarter / 12.0;
    let count = |length: f64| ((frames - 1) as f64 / length).floor() as usize + 1;
    // One rise in each cycle, on the frame where it starts.
    let rises2 = rises(&gate2);
    assert_eq!(rises2.len(), count(cycle2), "{rises2:?}");
    for (n, &frame) in rises2.iter().enumerate() {
        assert_eq!(frame, (n as f64 * cycle2).ceil() as usize, "{rises2:?}");
        assert_eq!(gate2[frame + 1], 0.0);
    }
    assert_eq!(highs(&gate2), rises2);
    let rises1 = rises(&gate);
    assert_eq!(rises1.len(), count(cycle), "{rises1:?}");
    // Some wrap frames start past the width, and still raise the gate.
    let beats = 1.0 / 192.0;
    assert!(rises2.iter().any(|&f| transport.phase_at(f, beats) >= 0.01));
}

/// "3 times" and "1/3" meet the main cycle on bar 1 and every three cycles
/// of the rate, and meet again after a stop and a reset.
#[test]
fn ratios_meet_on_bar_one() {
    let mut module = clock(&[(RATIO2, 17.0), (RATIO3, 13.0)]);
    let settings = running(TimeSignature::FOUR_FOUR);
    let [_, trig, _, gate2, gate3, _] = call_all(
        module.as_mut(),
        TransportInfo::new(SAMPLE_RATE, settings, 0.0),
        3 * BEAT + 1,
    );
    assert_eq!(highs(&trig), [0, BEAT, 2 * BEAT, 3 * BEAT]);
    assert_eq!(rises(&gate2).len(), 10);
    assert!(
        rises(&gate2)
            .iter()
            .all(|&f| f % (BEAT / 3) <= 1 || f % (BEAT / 3) >= BEAT / 3 - 1)
    );
    assert_eq!(rises(&gate3), [0, 3 * BEAT]);
    // Every gate is high at position 3, a wrap of each. A stop is a
    // note-off: every gate is low from the first stopped frame.
    let stopped = TransportSettings {
        running: false,
        ..settings
    };
    let held = call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, stopped, 1.4), 64);
    for gate in &held[2..] {
        assert!(highs(gate).is_empty());
    }
    let reset = call_all(
        module.as_mut(),
        TransportInfo::new(SAMPLE_RATE, stopped, 0.0).with_jump(true),
        64,
    );
    // Started from bar 1: every gate rises on the first frame, from the low
    // level the stop left.
    let [_, trig, gate, gate2, gate3, gate4] =
        call_all(module.as_mut(), TransportInfo::new(SAMPLE_RATE, settings, 0.0), 64);
    assert_eq!(highs(&trig), [0]);
    for (n, gate) in [gate, gate2, gate3, gate4].iter().enumerate() {
        assert_eq!(rises_after(gate, reset[n + 2][63]), [0], "gate {}", n + 1);
    }
}

/// The swing, ratio, gate, and light entries have the values clock.md gives
/// them, written here as literals: swing 0.5 to 0.8 (50 to 80 %), default 0.5; ratio a
/// whole choice of 31 from 0 to 30, default 15, "Same"; gates of type gate
/// with a default of 0; trigger lights; and the gate rows one row of knobs
/// apart under the main row. Each is checked on the descriptor's entries
/// and on the helpers called at run time through `black_box`, so a change to
/// a helper fails here, and the helpers' lines count as run.
#[test]
fn the_descriptor_entries_are_as_the_spec_says() {
    use std::hint::black_box;
    fn swing(spec: &ParamSpec, name: &str) {
        assert_eq!(
            (spec.min, spec.max, spec.default, spec.unit),
            (0.5, 0.8, 0.5, ""),
            "{name}"
        );
        assert!(!spec.options.integer, "{name}");
    }
    fn ratio(spec: &ParamSpec, name: &str) {
        assert_eq!((spec.min, spec.max, spec.default), (0.0, 30.0, 15.0), "{name}");
        assert!(spec.options.integer, "{name}");
        assert_eq!(spec.options.choices.len(), 31, "{name}");
        assert_eq!(spec.options.choices[15], "Same", "{name}");
    }
    fn gate(port: &PortSpec, name: &str) {
        assert_eq!(port.signal, SignalType::Gate, "{name}");
        assert!(matches!(port.default, PortDefault::Value(v) if v == 0.0), "{name}");
        assert_eq!(port.channels, Channels::PerChannel, "{name}");
    }
    fn light(spec: &DisplaySpec) {
        assert!(matches!(spec.kind, DisplayKind::Trigger), "{}", spec.name);
    }
    for name in ["swing", "swing2", "swing3", "swing4"] {
        swing(&CLOCK.params[CLOCK.param_index(name).unwrap()], name);
    }
    swing(&black_box(swing_param)("s", "S", ""), "swing_param");
    for name in ["ratio2", "ratio3", "ratio4"] {
        ratio(&CLOCK.params[CLOCK.param_index(name).unwrap()], name);
    }
    ratio(&black_box(ratio_param)("r", "R", ""), "ratio_param");
    for name in ["gate2", "gate3", "gate4"] {
        gate(&CLOCK.outputs[CLOCK.output_index(name).unwrap()], name);
    }
    gate(&black_box(gate_port)("g", "G", ""), "gate_port");
    CLOCK.displays.iter().for_each(light);
    light(&black_box(gate_light)("l", "L", ""));
    // The ring takes the first 4 rows, then one row of knobs of 3 rows each.
    assert_eq!(black_box(gate_row)(2), 7);
    assert_eq!([gate_row(3), gate_row(4)], [10, 13]);
    assert_eq!(CLOCK.panel.height, 16);
}

/// While stopped, an assigned swing moving from 50 to 80 moves the phase
/// output, and the frames are the same at block sizes 1, 77, and 512: the
/// swing is read again on every stopped frame.
#[test]
fn a_stopped_swing_follows_its_assignment_at_any_block_size() {
    use loom_core::testing::run_assigned_with_context;
    let frames = 1024;
    let stopped = TransportSettings {
        running: false,
        ..running(TimeSignature::FOUR_FOUR)
    };
    let start = TransportInfo::new(SAMPLE_RATE, stopped, 0.25);
    let swing: Vec<f32> = (0..frames)
        .map(|i| 0.5 + 0.3 * i as f32 / (frames - 1) as f32)
        .collect();
    let render = |block: usize| -> Vec<f32> {
        let mut module = clock(&[(RATE, 15.0)]);
        let mut outputs: [Vec<f32>; 6] = std::array::from_fn(|_| vec![0.0; frames]);
        let mut at = 0;
        while at < frames {
            let n = block.min(frames - at);
            let ctx = loom_core::ProcessContext::new(SAMPLE_RATE, n, &[]).with_transport(start.later(at));
            let mut slices: Vec<&mut [f32]> = outputs.iter_mut().map(|o| &mut o[at..at + n]).collect();
            run_assigned_with_context(
                module.as_mut(),
                &ctx,
                &[],
                &[],
                &mut slices,
                &[(SWING, &swing[at..at + n])],
            );
            at += n;
        }
        outputs[0].clone()
    };
    let whole = render(512);
    // A quarter of the way through the pair: 0.25 / share of the first eighth.
    assert_eq!(whole[0], 0.5);
    assert!((whole[frames - 1] - 0.3125).abs() < 1e-6, "{}", whole[frames - 1]);
    for block in [1, 77] {
        assert_eq!(render(block), whole, "block size {block}");
    }
}

/// The fall at Stop does not flash a light: after every gate rises and the
/// lights are read, a stopped call leaves all four lights at 0.
#[test]
fn a_stop_flashes_no_light() {
    let mut module = clock(&[]);
    let mut lights = [0.0; 4];
    call_all(
        module.as_mut(),
        TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.0),
        64,
    );
    module.displays(&mut lights);
    assert_eq!(lights, [1.0; 4], "every gate rose on bar 1");
    let stopped = TransportSettings {
        running: false,
        ..running(TimeSignature::FOUR_FOUR)
    };
    let held = call_all(
        module.as_mut(),
        TransportInfo::new(SAMPLE_RATE, stopped, 64.0 / BEAT as f64),
        64,
    );
    assert!(held[2..].iter().all(|gate| highs(gate).is_empty()));
    module.displays(&mut lights);
    assert_eq!(lights, [0.0; 4]);
}

/// A swing outside its range is held at its ends, and NaN plays even. A
/// value for an index the Clock does not have changes nothing.
#[test]
fn swing_values_are_held_in_range() {
    assert_eq!(held_swing(f32::NAN), SWING_MIN);
    assert_eq!(held_swing(0.1), SWING_MIN);
    assert_eq!(held_swing(0.95), SWING_MAX);
    assert_eq!(held_swing(0.6), 0.6);
    let mut module = clock(&[]);
    module.set_param(CLOCK.params.len(), 0.7);
    let transport = TransportInfo::new(SAMPLE_RATE, running(TimeSignature::FOUR_FOUR), 0.0);
    let [phase, ..] = call_all(module.as_mut(), transport, 64);
    assert_eq!(phase[32].to_bits(), transport.phase_at(32, 1.0).to_bits());
}
