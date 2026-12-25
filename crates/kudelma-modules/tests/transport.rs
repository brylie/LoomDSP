//! The Transport module in the engine (`docs/design/clock.md`, Controls
//! live on the Transport module, Starting and stopping, rules 8, 10, 11).

use crate::common;

use common::*;
use kudelma_core::{
    EngineConfig, EngineParts, InputRef, KudelmaError, ModuleId, OutputKey, OutputSafety, TRANSPORT_GRID, input,
    output, param,
};
use kudelma_modules::{io, level, lfo, mix, osc, phase, transport, ui};

/// Frames in one bar at 120 BPM in 4/4 and 48 kHz.
const BAR: usize = 96_000;

/// An engine at 48 kHz with the safety stage off, `block`-frame blocks, and
/// a Transport. `build` adds the rest of the patch.
fn engine(block: usize, build: impl FnOnce(&mut kudelma_core::Controller, ModuleId)) -> (EngineParts, ModuleId) {
    let config = EngineConfig {
        max_block: block,
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), config);
    let transport = parts.controller.add_module(&transport::TRANSPORT).unwrap();
    build(&mut parts.controller, transport);
    parts.controller.commit().unwrap();
    (parts, transport)
}

/// Sends `port` of `module` to the left output and `right` of `other` to
/// the right.
fn listen(c: &mut kudelma_core::Controller, left: (ModuleId, OutputKey), right: (ModuleId, OutputKey)) {
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    let join = c.add_module(&mix::JOIN).unwrap();
    c.connect_ports(left.0, left.1, join, input!(mix::JOIN, "left"))
        .unwrap();
    c.connect_ports(right.0, right.1, join, input!(mix::JOIN, "right"))
        .unwrap();
    c.connect_ports(join, output!(mix::JOIN, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
}

/// Frames where `signal` is high.
fn highs(signal: &[f32]) -> Vec<usize> {
    (0..signal.len()).filter(|&i| signal[i] > 0.5).collect()
}

/// A patch has one Transport: a second is refused, and the one it has
/// cannot be removed.
#[test]
fn a_patch_has_exactly_one_transport() {
    let (mut parts, transport) = engine(128, |_, _| {});
    let c = &mut parts.controller;
    assert_eq!(c.transport_module(), Some(transport));
    assert!(matches!(
        c.add_module(&transport::TRANSPORT),
        Err(KudelmaError::SecondTransport(id)) if id == transport
    ));
    assert!(matches!(
        c.remove_module(transport),
        Err(KudelmaError::TransportCannotBeRemoved(id)) if id == transport
    ));
    assert_eq!(c.transport_module(), Some(transport));
}

/// `Controller::refuses` says what adding refuses: nothing while the
/// controller has no Transport, and a second Transport once it has one,
/// with the same error adding gives and the words the player reads
/// (module-browser.md, Rows that cannot be added).
#[test]
fn refuses_says_what_adding_refuses() {
    let transport = &transport::TRANSPORT;
    let mut parts = kudelma_core::create_engine(kudelma_modules::registry(), EngineConfig::default());
    let c = &mut parts.controller;
    assert!(c.refuses(transport).is_none(), "no Transport yet");
    let first = c.add_module(transport).unwrap();
    let why = c.refuses(transport).expect("a second is refused");
    assert!(matches!(why, KudelmaError::SecondTransport(id) if id == first));
    assert_eq!(why.to_string(), "This patch already has a Transport.");
    assert_eq!(
        c.add_module(transport).unwrap_err().to_string(),
        why.to_string(),
        "adding refuses with the same error"
    );
    let sine = &osc::OSCILLATOR;
    assert!(c.refuses(sine).is_none(), "other modules are never refused");
}

/// Run on the panel stops and starts the transport: stopping holds the
/// phases, running continues from there. Reset returns to bar 1 and fires
/// the jump trigger once.
#[test]
fn run_and_reset_on_the_panel() {
    let (mut parts, transport) = engine(256, |c, t| {
        listen(
            c,
            (t, output!(transport::TRANSPORT, "bar_phase")),
            (t, output!(transport::TRANSPORT, "jump")),
        )
    });
    let (bar, jump) = render_with(&mut parts, 16 * 1024, 256, &[], |frame, parts| {
        let c = &mut parts.controller;
        match frame {
            2048 => drop(c.set(transport, param!(transport::TRANSPORT, "run"), 0.0)),
            4096 => drop(c.set(transport, param!(transport::TRANSPORT, "run"), 1.0)),
            8192 => drop(c.set(transport, param!(transport::TRANSPORT, "reset"), 1.0)),
            9216 => drop(c.set(transport, param!(transport::TRANSPORT, "reset"), 0.0)),
            _ => {}
        }
    });
    let held = bar[2048];
    assert!(held > bar[2047]);
    assert!(
        bar[2048..=4096].iter().all(|&x| x == held),
        "a stop holds the bar phase"
    );
    assert!(bar[4097] > held, "running continues");
    assert_eq!(bar[8192], 0.0, "reset returns to bar 1");
    assert_eq!(highs(&jump), [8192], "one jump, at the reset");
}

/// The reset trigger fires on a reset, running or stopped, and not on a
/// new time signature, which fires only the jump trigger. The same at block
/// sizes 1, 77, and 512.
#[test]
fn the_reset_trigger_fires_only_on_a_reset() {
    // A whole number of blocks at every size: 77 × 512.
    const STEP: usize = 39_424;
    for block in [1, 77, 512] {
        let (mut parts, transport) = engine(block, |c, t| {
            listen(
                c,
                (t, output!(transport::TRANSPORT, "jump")),
                (t, output!(transport::TRANSPORT, "reset")),
            )
        });
        let (jump, reset) = render_with(&mut parts, 8 * STEP, block, &[], |frame, parts| {
            let c = &mut parts.controller;
            match frame / STEP {
                _ if frame % STEP != 0 => {}
                2 => drop(c.set(transport, param!(transport::TRANSPORT, "beats"), 3.0)),
                3 => drop(c.set(transport, param!(transport::TRANSPORT, "run"), 0.0)),
                4 => drop(c.set(transport, param!(transport::TRANSPORT, "reset"), 1.0)),
                5 => drop(c.set(transport, param!(transport::TRANSPORT, "run"), 1.0)),
                6 => drop(c.set(transport, param!(transport::TRANSPORT, "reset"), 0.0)),
                7 => drop(c.set(transport, param!(transport::TRANSPORT, "reset"), 1.0)),
                _ => {}
            }
        });
        assert_eq!(highs(&jump), [2 * STEP, 4 * STEP, 7 * STEP], "block {block}");
        assert_eq!(highs(&reset), [4 * STEP, 7 * STEP], "block {block}");
    }
}

/// A MIDI Start plays from the top, so it fires the reset trigger. A Song
/// Position Pointer while playing is a jump but not a reset, and a Stop and
/// a Continue fire neither. The same at block sizes 1, 77, and 512.
#[test]
fn midi_start_fires_the_reset_trigger_and_a_song_position_does_not() {
    let render_clock = |block| {
        let (mut parts, _) = engine(block, |c, t| {
            listen(
                c,
                (t, output!(transport::TRANSPORT, "jump")),
                (t, output!(transport::TRANSPORT, "reset")),
            )
        });
        let input = kudelma_core::MidiInputId(1);
        parts.controller.open_midi_input(input).unwrap();
        parts.controller.select_midi_clock(Some(input), false).unwrap();
        let start = 1024;
        let pointer = start + 10_500;
        let (stop, resume) = (start + 20_500, start + 22_000);
        let end = start + 30_001;
        // Start, a pulse every 1000 frames, a pointer to bar 2 (16
        // sixteenths) between two pulses, then a Stop, a Continue, and more
        // pulses: Continue plays on from where it stopped.
        let mut events: Vec<(usize, Vec<u8>)> = vec![(start, vec![0xfa])];
        events.extend((0..=20).map(|pulse| (start + pulse * 1000, vec![0xf8])));
        events.push((pointer, vec![0xf2, 16, 0]));
        events.push((stop, vec![0xfc]));
        events.push((resume - 500, vec![0xfb]));
        events.extend((22..=30).map(|pulse| (start + pulse * 1000, vec![0xf8])));
        events.sort_by_key(|(at, _)| *at);
        let mut out = (vec![0.0; end], vec![0.0; end]);
        let mut next = events.into_iter().peekable();
        for frame in (0..end).step_by(block) {
            let limit = (frame + block).min(end);
            while next.peek().is_some_and(|(at, _)| *at < limit) {
                let (at, bytes) = next.next().unwrap();
                assert!(
                    parts
                        .midi
                        .send(kudelma_core::MidiEvent::from_bytes((at - frame) as u32, &bytes).from_input(input))
                );
            }
            parts.engine.process(&mut out.0[frame..limit], &mut out.1[frame..limit]);
        }
        assert_eq!(highs(&out.0), [start, pointer], "block {block}");
        assert!(
            out.0[resume..].iter().all(|&x| x == 0.0),
            "a Continue is no jump, block {block}"
        );
        assert_eq!(highs(&out.1), [start], "block {block}");
        out
    };
    let reference = render_clock(1);
    assert_eq!(reference, render_clock(77));
    assert_eq!(reference, render_clock(512));
}

/// The bar and beat triggers fire on the same frames as the trigger of a Phase Ratio on
/// the bar and beat phase outputs, in normal playback.
#[test]
fn bar_and_beat_triggers_agree_with_a_phase_modules() {
    for (phase, trigger) in [
        (
            output!(transport::TRANSPORT, "bar_phase"),
            output!(transport::TRANSPORT, "on_bar"),
        ),
        (
            output!(transport::TRANSPORT, "beat_phase"),
            output!(transport::TRANSPORT, "on_beat"),
        ),
    ] {
        let (mut parts, _) = engine(512, |c, t| {
            let watch = c.add_module(&phase::SCALE).unwrap();
            c.connect_ports(t, phase, watch, input!(phase::SCALE, "phase")).unwrap();
            listen(c, (t, trigger), (watch, output!(phase::SCALE, "trigger")));
        });
        let (own, watched) = render(&mut parts, 2 * BAR + 1, 512, &[]);
        assert_eq!(highs(&own), highs(&watched), "{trigger}");
        // Bar 1 fires on frame 0 too, but the output's fade-in, which runs
        // even with the safety stage off, scales that frame to 0.
        let expected: Vec<usize> = if trigger.index() == output!(transport::TRANSPORT, "on_bar").index() {
            vec![BAR, 2 * BAR]
        } else {
            (1..=8).map(|beat| beat * BAR / 4).collect()
        };
        assert_eq!(highs(&own), expected, "{trigger}");
    }
}

/// The beat follows the time signature's bottom number, as the Beats knob
/// says (module audit A-09). Tempo stays in quarter notes, so at 120 BPM a
/// bar of 6/8 is three quarter notes, 72 000 frames, and its six beats are
/// 12 000 frames apart. In 2/2 a bar has two beats, 48 000 frames apart.
/// The same at block sizes 1, 77, and 512.
#[test]
fn the_beat_follows_the_bottom_number() {
    for block in [1, 77, 512] {
        for (numerator, denominator, bar, beats) in [(6.0, 3.0, 72_000, 6), (2.0, 1.0, BAR, 2)] {
            let (mut parts, _) = engine(block, |c, t| {
                c.set(t, param!(transport::TRANSPORT, "beats"), numerator).unwrap();
                c.set(t, param!(transport::TRANSPORT, "beat_unit"), denominator)
                    .unwrap();
                listen(
                    c,
                    (t, output!(transport::TRANSPORT, "on_beat")),
                    (t, output!(transport::TRANSPORT, "beat_phase")),
                );
            });
            let (beat, phase) = render(&mut parts, bar + 1, block, &[]);
            let at = format!("{numerator}/{denominator}, block {block}");
            // Beat 1 at frame 0 is under the fade-in.
            let expected: Vec<usize> = (1..=beats).map(|n| n * bar / beats).collect();
            assert_eq!(highs(&beat), expected, "{at}");
            let half = bar / beats / 2;
            assert!((phase[half] - 0.5).abs() < 1e-3, "{at}: {}", phase[half]);
        }
    }
}

/// Rule 10: a new time signature while playing is a jump. The jump trigger
/// fires once and no skipped bar triggers burst out, at block sizes 1, 32,
/// and 1024.
#[test]
fn a_time_signature_change_is_one_jump() {
    let run = |block: usize| {
        let (mut parts, transport) = engine(block, |c, t| {
            listen(
                c,
                (t, output!(transport::TRANSPORT, "jump")),
                (t, output!(transport::TRANSPORT, "on_bar")),
            )
        });
        render_with(&mut parts, 3 * BAR, block, &[], |frame, parts| {
            // Half way through bar 2, in buffers of every size.
            if frame == 147 * 1024 {
                parts
                    .controller
                    .set(transport, param!(transport::TRANSPORT, "beats"), 3.0)
                    .unwrap();
            }
        })
    };
    let reference = run(1024);
    for block in [1, 32] {
        assert!(run(block) == reference, "block size {block}");
    }
    let (jump, bar) = &reference;
    assert_eq!(highs(jump), [147 * 1024]);
    // Bar 2 at 96 000 (bar 1 at frame 0 is under the fade-in), then the
    // 3/4 grid from position 0: bar lines every 72 000 frames, the first
    // after the change at 216 000.
    assert_eq!(highs(bar), [BAR, 216_000]);
}

/// Rule 11: with cables on `run` and `reset`, the transport is the same at
/// block sizes 1, 32, and 1024, and an edge takes effect 1 to 32 frames
/// later, on the grid.
#[test]
fn run_and_reset_inputs_are_read_on_the_grid() {
    // Square LFOs make edges at frames that are not on the grid.
    let sources = |c: &mut kudelma_core::Controller| {
        let run = c.add_module(&lfo::LFO).unwrap();
        c.set(run, param!(lfo::LFO, "rate"), 7.0).unwrap();
        c.set(run, param!(lfo::LFO, "shape"), 4.0).unwrap();
        let reset = c.add_module(&lfo::LFO).unwrap();
        c.set(reset, param!(lfo::LFO, "rate"), 3.0).unwrap();
        c.set(reset, param!(lfo::LFO, "shape"), 4.0).unwrap();
        (run, reset)
    };
    let frames = 48_000;
    let run = |block: usize| {
        let (mut parts, _) = engine(block, |c, t| {
            let (run, reset) = sources(c);
            c.connect_ports(run, output!(lfo::LFO, "out"), t, input!(transport::TRANSPORT, "run"))
                .unwrap();
            c.connect_ports(
                reset,
                output!(lfo::LFO, "out"),
                t,
                input!(transport::TRANSPORT, "reset"),
            )
            .unwrap();
            listen(
                c,
                (t, output!(transport::TRANSPORT, "playing")),
                (t, output!(transport::TRANSPORT, "bar_phase")),
            );
        });
        render(&mut parts, frames, block, &[])
    };
    let reference = run(1024);
    for block in [1, 32] {
        assert!(run(block) == reference, "block size {block}");
    }

    // Where the run square changes, rendered alone.
    let (mut parts, _) = engine(1024, |c, _| {
        let (run, reset) = sources(c);
        listen(c, (run, output!(lfo::LFO, "out")), (reset, output!(lfo::LFO, "out")));
    });
    let (gate, _) = render(&mut parts, frames, 1024, &[]);
    // After the output's fade-in, so levels are exact.
    let start = 1024;
    let edges: Vec<usize> = (start..frames)
        .filter(|&i| (gate[i] > 0.5) != (gate[i - 1] > 0.5))
        .collect();
    let (playing, _) = &reference;
    let changes: Vec<usize> = (start..frames).filter(|&i| playing[i] != playing[i - 1]).collect();
    assert!(edges.len() >= 4, "{edges:?}");
    assert_eq!(changes.len(), edges.len());
    for (edge, change) in edges.iter().zip(&changes) {
        assert_eq!(change % TRANSPORT_GRID, 0, "on the grid");
        assert!(
            (1..=TRANSPORT_GRID).contains(&(change - edge)),
            "edge {edge}, change {change}"
        );
    }
}

/// A cable on `run` decides; removing it leaves the transport as it was,
/// and the Run toggle works again.
#[test]
fn removing_the_run_cable_leaves_the_transport_as_it_was() {
    let (mut parts, transport) = engine(256, |c, t| {
        let button = c.add_module(&ui::BUTTON).unwrap();
        c.connect_ports(
            button,
            output!(ui::BUTTON, "gate"),
            t,
            input!(transport::TRANSPORT, "run"),
        )
        .unwrap();
        listen(
            c,
            (t, output!(transport::TRANSPORT, "playing")),
            (t, output!(transport::TRANSPORT, "bar_phase")),
        );
    });
    // The button's gate is low, so the transport stops, though Run is on.
    let (playing, _) = render(&mut parts, 1024, 256, &[]);
    assert_eq!(*playing.last().unwrap(), 0.0);
    parts
        .controller
        .disconnect(InputRef {
            module: transport,
            port: 0,
        })
        .unwrap();
    parts.controller.commit().unwrap();
    let (playing, _) = render(&mut parts, 1024, 256, &[]);
    assert!(playing.iter().all(|&x| x == 0.0), "still stopped");
    // The toggle works again: off, as the app shows it after the cable
    // goes, then on.
    parts
        .controller
        .set(transport, param!(transport::TRANSPORT, "run"), 0.0)
        .unwrap();
    render(&mut parts, 256, 256, &[]);
    parts
        .controller
        .set(transport, param!(transport::TRANSPORT, "run"), 1.0)
        .unwrap();
    let (playing, _) = render(&mut parts, 1024, 256, &[]);
    assert!(playing.iter().all(|&x| x == 1.0), "running again");
}

/// A fresh Transport with a low cable on `run` never moves: `playing` is 0
/// from frame 0 and no bar trigger fires, though Run is on. A high gate
/// then starts bar 1 with its trigger, on the grid (#413 review). This is
/// also what a rebuilt engine sees, since it makes fresh modules.
#[test]
fn a_fresh_transport_waits_for_a_low_run_cable() {
    for block in [1, 77, 512] {
        let mut button = None;
        let (mut parts, _) = engine(block, |c, t| {
            let b = c.add_module(&ui::BUTTON).unwrap();
            c.connect_ports(b, output!(ui::BUTTON, "gate"), t, input!(transport::TRANSPORT, "run"))
                .unwrap();
            button = Some(b);
            listen(
                c,
                (t, output!(transport::TRANSPORT, "playing")),
                (t, output!(transport::TRANSPORT, "on_bar")),
            );
        });
        let (playing, bar) = render(&mut parts, 2048, block, &[]);
        assert!(playing.iter().all(|&x| x == 0.0), "block {block}: playing");
        assert!(highs(&bar).is_empty(), "block {block}: bar trigger");
        parts
            .controller
            .set(button.unwrap(), param!(ui::BUTTON, "on"), 1.0)
            .unwrap();
        let (playing, bar) = render(&mut parts, 512, block, &[]);
        let start = playing.iter().position(|&x| x == 1.0).expect("starts");
        assert!(start <= TRANSPORT_GRID + block, "block {block}: starts at {start}");
        assert_eq!(highs(&bar), vec![start], "block {block}: bar 1 fires once");
    }
}

/// After a low cable on `run` goes, turning Run off and on again before the
/// next block still starts the transport (#413 review).
#[test]
fn run_edited_off_and_on_after_the_cable_goes_starts() {
    let (mut parts, transport) = engine(256, |c, t| {
        let button = c.add_module(&ui::BUTTON).unwrap();
        c.connect_ports(
            button,
            output!(ui::BUTTON, "gate"),
            t,
            input!(transport::TRANSPORT, "run"),
        )
        .unwrap();
        listen(
            c,
            (t, output!(transport::TRANSPORT, "playing")),
            (t, output!(transport::TRANSPORT, "bar_phase")),
        );
    });
    let (playing, _) = render(&mut parts, 1024, 256, &[]);
    assert_eq!(*playing.last().unwrap(), 0.0);
    parts
        .controller
        .disconnect(InputRef {
            module: transport,
            port: 0,
        })
        .unwrap();
    parts.controller.commit().unwrap();
    parts
        .controller
        .set(transport, param!(transport::TRANSPORT, "run"), 0.0)
        .unwrap();
    parts
        .controller
        .set(transport, param!(transport::TRANSPORT, "run"), 1.0)
        .unwrap();
    let (playing, _) = render(&mut parts, 1024, 256, &[]);
    assert_eq!(*playing.last().unwrap(), 1.0, "Run is on, so it plays");
}

/// A deliberately late final pulse wraps the bar once, at its frame, even at odd block sizes.
#[test]
fn midi_clock_does_not_wrap_until_the_bar_pulse() {
    let render_clock = |block| {
        let (mut parts, _) = engine(block, |c, t| {
            listen(
                c,
                (t, output!(transport::TRANSPORT, "bar_phase")),
                (t, output!(transport::TRANSPORT, "on_bar")),
            )
        });
        let input = kudelma_core::MidiInputId(1);
        parts.controller.open_midi_input(input).unwrap();
        parts.controller.select_midi_clock(Some(input), false).unwrap();
        let start = 1024;
        let end_of_bar = start + BAR + 125;
        let end = end_of_bar + 1;
        let events: Vec<_> = std::iter::once((start, 0xfa))
            .chain((0..=96).map(|pulse| (if pulse == 96 { end_of_bar } else { start + pulse * 1000 }, 0xf8)))
            .collect();
        let mut out = (vec![0.0; end], vec![0.0; end]);
        let mut next = events.into_iter().peekable();
        for frame in (0..end).step_by(block) {
            let limit = (frame + block).min(end);
            while next.peek().is_some_and(|&(at, _)| at < limit) {
                let (at, byte) = next.next().unwrap();
                assert!(
                    parts
                        .midi
                        .send(kudelma_core::MidiEvent::from_bytes((at - frame) as u32, &[byte]).from_input(input))
                );
            }
            parts.engine.process(&mut out.0[frame..limit], &mut out.1[frame..limit]);
        }
        assert!(out.0[end_of_bar - 1] > 0.99);
        assert_eq!(out.0[end_of_bar], 0.0);
        assert_eq!(highs(&out.1), [start, end_of_bar]);
        out
    };
    let reference = render_clock(1);
    assert_eq!(reference, render_clock(77));
    assert_eq!(reference, render_clock(512));
}

/// An unpatched Phase Ratio reads the bar phase (clock.md): it fires on
/// exactly the frames of the Transport's bar trigger while the transport
/// runs, and stays low before it starts and after it stops. The Transport
/// runs while a toggle Button is on. The same at block sizes 1, 77, and
/// 512.
#[test]
fn a_phase_scale_with_no_cable_fires_with_the_bar() {
    for block in [1, 77, 512] {
        let mut run = None;
        let (mut parts, _) = engine(block, |c, transport_id| {
            let toggle = c.add_module(&ui::BUTTON).unwrap();
            c.connect_ports(
                toggle,
                output!(ui::BUTTON, "gate"),
                transport_id,
                input!(transport::TRANSPORT, "run"),
            )
            .unwrap();
            let trigger = c.add_module(&phase::SCALE).unwrap();
            listen(
                c,
                (transport_id, output!(transport::TRANSPORT, "on_bar")),
                (trigger, output!(phase::SCALE, "trigger")),
            );
            run = Some(toggle);
        });
        let run = run.unwrap();
        let on = param!(ui::BUTTON, "on");

        let (bars, fired) = render(&mut parts, 3000, block, &[]);
        assert_eq!(
            (highs(&bars), highs(&fired)),
            (vec![], vec![]),
            "block {block}: before the start"
        );

        parts.controller.set(run, on, 1.0).unwrap();
        let (bars, fired) = render(&mut parts, 2 * BAR + 500, block, &[]);
        let bar_starts = highs(&bars);
        assert_eq!(bar_starts.len(), 3, "block {block}: bars 1, 2 and 3 start");
        assert_eq!(
            highs(&fired),
            bar_starts,
            "block {block}: the same frames as the bar trigger"
        );

        parts.controller.set(run, on, 0.0).unwrap();
        let (bars, fired) = render(&mut parts, BAR + 500, block, &[]);
        assert_eq!(
            (highs(&bars), highs(&fired)),
            (vec![], vec![]),
            "block {block}: after the stop"
        );
    }
}

/// A run of Phase Span in Once goes on over a new time signature and a new
/// tempo that come in one edit: its phase does not step, and it lasts the
/// quarter notes it had at its start (clock.md, Phase Span details).
#[test]
fn a_run_keeps_its_quarters_over_a_new_signature_and_tempo() {
    /// The frame of the start, and the frame of the edit.
    const START: usize = 48 * 1024;
    const EDIT: usize = 96 * 1024;
    /// Frames in a quarter note at 120 BPM and at 180 BPM.
    const BEFORE: f64 = 24_000.0;
    const AFTER: f64 = 16_000.0;
    for block in [1, 32, 1024] {
        let mut start = None;
        let (mut parts, transport) = engine(block, |c, _| {
            let span = c.add_module(&phase::SPAN).unwrap();
            c.set(span, param!(phase::SPAN, "mode"), 1.0).unwrap();
            c.set(span, param!(phase::SPAN, "bars"), 1.0).unwrap();
            let level = c.add_module(&level::CONSTANT).unwrap();
            c.set(level, param!(level::CONSTANT, "level"), -60.0).unwrap();
            c.connect_ports(
                level,
                output!(level::CONSTANT, "out"),
                span,
                input!(phase::SPAN, "start"),
            )
            .unwrap();
            start = Some(level);
            listen(
                c,
                (span, output!(phase::SPAN, "phase")),
                (span, output!(phase::SPAN, "end")),
            );
        });
        let start = start.unwrap();
        let (phase, end) = render_with(&mut parts, 160 * 1024, block, &[], |frame, parts| {
            let c = &mut parts.controller;
            if frame == START {
                c.set(start, param!(level::CONSTANT, "level"), 0.0).unwrap();
            }
            if frame == EDIT {
                // 7/8: "8" is the fourth choice.
                c.set(transport, param!(transport::TRANSPORT, "beats"), 7.0).unwrap();
                c.set(transport, param!(transport::TRANSPORT, "beat_unit"), 3.0)
                    .unwrap();
                c.set(transport, param!(transport::TRANSPORT, "tempo"), 180.0).unwrap();
            }
        });
        let first = phase.iter().position(|&p| p > 0.0).expect("the run begins");
        assert!((START..START + 1024).contains(&first), "block {block}: {first}");
        let ends = highs(&end);
        assert_eq!(ends.len(), 1, "block {block}: {ends:?}");
        let played = (EDIT - first) as f64 / BEFORE;
        let expected = EDIT as f64 + (4.0 - played) * AFTER;
        assert!(
            (ends[0] as f64 - expected).abs() <= 2.0,
            "block {block}: ends at {}, not {expected}",
            ends[0]
        );
        // One frame at 180 BPM is the largest move of the phase.
        let most = (1.01 / (4.0 * AFTER)) as f32;
        for i in first + 1..ends[0] {
            let step = phase[i] - phase[i - 1];
            assert!((0.0..=most).contains(&step), "block {block}, frame {i}: {step}");
        }
        let last = phase[ends[0] - 1];
        assert!(last >= 1.0 - 2.0 * most, "block {block}: the phase ends at {last}");
    }
}
