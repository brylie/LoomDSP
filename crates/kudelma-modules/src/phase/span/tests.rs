use super::*;
use kudelma_core::{ModuleConfig, TimeSignature, TransportInfo, TransportSettings};

const RATE: f32 = 48_000.0;

/// A Span Phase of `bars` bars, as the `Controller` starts one.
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
    let mut outs = [vec![0.0; frames], vec![0.0; frames], vec![0.0; frames]];
    let ctx = ProcessContext::new(RATE, frames, &[]).with_transport(transport);
    let [a, b, c] = &mut outs;
    kudelma_core::testing::run_with_context(m, &ctx, &[], &[], &mut [a, b, c]);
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
