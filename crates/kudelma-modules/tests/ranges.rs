//! Control ranges for wide parameters (`docs/design/control-ranges.md`):
//! a selected range limits the control, so the controller, modulation, and
//! MIDI all stay inside it, while a signal on a cable is never clamped.

use kudelma_core::{
    EngineConfig, EngineParts, KudelmaError, MidiControl, MidiEvent, ModuleId, OutputRef, OutputSafety, ParamRange,
    create_engine, input, output, param,
};
use kudelma_modules::{io, level, lfo, math};

const FINE: ParamRange = ParamRange::new(-0.1, 0.1);
const DEFAULT: ParamRange = ParamRange::new(-1.0, 1.0);
const WIDE: ParamRange = ParamRange::new(-10.0, 10.0);

/// An engine with the output safety stage off, so outputs read exactly.
fn engine() -> EngineParts {
    let config = EngineConfig {
        output_safety: OutputSafety::Off,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    create_engine(kudelma_modules::registry(), config)
}

/// Scale `depth` of `module`, and its selected range.
fn depth(parts: &EngineParts, module: ModuleId) -> (f32, Option<ParamRange>) {
    let node = parts.controller.graph().node(module).unwrap();
    (node.params[0], node.range(0))
}

/// Renders `frames` frames and returns the left channel.
fn render(parts: &mut EngineParts, frames: usize) -> Vec<f32> {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    parts.engine.process(&mut left, &mut right);
    left
}

/// Rule 6: a smaller range clamps the value, a wider one keeps it. Each
/// module keeps its own range, and edits are clamped to the range.
#[test]
fn a_smaller_range_clamps_and_a_wider_one_keeps_the_value() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let (one, two) = (
        c.add_module(&level::SCALE).unwrap(),
        c.add_module(&level::SCALE).unwrap(),
    );
    c.set_param(one, 0, 0.8).unwrap();
    c.set_param(two, 0, 0.8).unwrap();
    assert_eq!(depth(&parts, one), (0.8, Some(DEFAULT)));

    let c = &mut parts.controller;
    c.set_range(one, 0, FINE).unwrap();
    assert_eq!(depth(&parts, one), (0.1, Some(FINE)), "smaller: clamped");
    assert_eq!(
        depth(&parts, two),
        (0.8, Some(DEFAULT)),
        "the other module keeps its own"
    );

    let c = &mut parts.controller;
    c.set_range(one, 0, WIDE).unwrap();
    assert_eq!(depth(&parts, one), (0.1, Some(WIDE)), "wider: kept");
    // An edit is clamped to the selected range.
    let c = &mut parts.controller;
    c.set_range(one, 0, FINE).unwrap();
    assert_eq!(c.set_param(one, 0, 7.0).unwrap(), 0.1);

    let refused = parts.controller.set_range(one, 0, ParamRange::new(-2.0, 2.0));
    assert!(matches!(refused, Err(KudelmaError::NoSuchRange { .. })), "{refused:?}");
    assert_eq!(depth(&parts, one), (0.1, Some(FINE)), "a refusal changes nothing");
}

/// Rules 4 and 5: modulation depth is a share of the selected range, and
/// the modulated value stays inside it. Changing the range reaches the
/// engine with the next commit (rule 8).
#[test]
fn modulation_stays_inside_the_selected_range() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let one = c.add_module(&math::CONSTANT).unwrap();
    c.set(one, param!(math::CONSTANT, "value"), 1.0).unwrap();
    let scale = c.add_module(&level::SCALE).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(one, output!(math::CONSTANT, "out"), scale, input!(level::SCALE, "in"))
        .unwrap();
    c.connect_ports(scale, output!(level::SCALE, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.set_param(scale, 0, 0.0).unwrap();
    c.set_range(scale, 0, FINE).unwrap();
    // A full-scale source at full depth: far past the top of the range.
    c.add_assignment(OutputRef { module: one, port: 0 }, scale, 0, 1.0)
        .unwrap();
    c.commit().unwrap();
    let left = render(&mut parts, 4_800);
    let last = *left.last().unwrap();
    assert!((last - 0.1).abs() < 1e-6, "clamped to the top of -0.1 to 0.1: {last}");
    assert!(left.iter().all(|&x| x <= 0.1 + 1e-6));

    parts.controller.set_range(scale, 0, DEFAULT).unwrap();
    parts.controller.commit().unwrap();
    let last = *render(&mut parts, 4_800).last().unwrap();
    assert!((last - 1.0).abs() < 1e-6, "now the top of -1 to 1: {last}");
}

/// Rule 4: a MIDI control change spans the selected range, as the knob does.
#[test]
fn a_control_change_spans_the_selected_range() {
    const CC: MidiControl = MidiControl {
        channel: 0,
        controller: 20,
    };
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set_range(scale, 0, FINE).unwrap();
    c.map_midi(CC, scale, 0).unwrap();
    c.commit().unwrap();
    for (value, expected) in [(127, 0.1), (0, -0.1)] {
        assert!(
            parts
                .midi
                .send(MidiEvent::control_change(0, CC.channel, CC.controller, value))
        );
        render(&mut parts, 64);
        parts.controller.sync_midi();
        let (depth, _) = depth(&parts, scale);
        assert!((depth - expected).abs() < 1e-6, "CC {value}: {depth}");
    }
}

/// `set_range` refuses a module or parameter that does not exist, and a
/// range the parameter does not offer, naming the parameter and the range.
/// The parameter's full range is accepted: a loaded value that no listed
/// range holds keeps it (rule 7).
#[test]
fn set_range_refuses_what_is_not_offered() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    assert!(matches!(
        c.set_range(ModuleId(99), 0, FINE),
        Err(KudelmaError::UnknownModule(_))
    ));
    assert!(matches!(
        c.set_range(scale, 7, FINE),
        Err(KudelmaError::NoSuchParam { .. })
    ));
    let error = c.set_range(lfo, 0, FINE).unwrap_err();
    assert!(matches!(error, KudelmaError::NoSuchRange { .. }), "{error:?}");
    let error = c.set_range(scale, 0, ParamRange::new(0.0, 2.0)).unwrap_err();
    assert_eq!(
        error.to_string(),
        format!("parameter `depth` of module {scale} offers no range 0 to 2")
    );

    c.set_range(scale, 0, WIDE).unwrap();
    c.set_param(scale, 0, 9.0).unwrap();
    // -10 to 10 is both listed and the full range; the full range of a
    // parameter is always accepted.
    let full = ParamRange::new(-10.0, 10.0);
    c.set_range(scale, 0, full).unwrap();
    assert_eq!(depth(&parts, scale), (9.0, Some(full)));
}

/// A range change that must clamp the value, while the command queue is
/// full, fails and leaves both the range and the value as they were.
#[test]
fn a_failed_clamp_keeps_the_old_range() {
    let config = EngineConfig {
        command_capacity: 4,
        ..EngineConfig::with_sample_rate(48_000.0)
    };
    let mut parts = create_engine(kudelma_modules::registry(), config);
    let c = &mut parts.controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set_param(scale, 0, 0.8).unwrap();
    // In the engine now, so its edits are commands. A new module takes its
    // values directly until the commit (live patching spec, rule 7).
    c.commit().unwrap();
    // Fill the queue: the engine is not running, so nothing drains it.
    while c.set_param(scale, 0, 0.8).is_ok() {}
    let error = c.set_range(scale, 0, FINE).unwrap_err();
    assert!(matches!(error, KudelmaError::QueueFull), "{error:?}");
    assert_eq!(depth(&parts, scale), (0.8, Some(DEFAULT)));
    // Editing a parameter that does not exist names it.
    let c = &mut parts.controller;
    assert!(matches!(
        c.set_param(scale, 9, 0.0),
        Err(KudelmaError::NoSuchParam { .. })
    ));
    assert!(matches!(
        c.set_params(scale, &[(9, 0.0)]),
        Err(KudelmaError::NoSuchParam { .. })
    ));
}

/// A limit narrows only what MIDI sweeps: the overlap with the selected
/// range, or the limit alone when they do not overlap, because the file
/// saves the value clamped to it. The knob's spec is unchanged
/// (sub-patches.md, MIDI follows the range).
#[test]
fn a_limit_narrows_only_the_midi_span() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set_range(scale, 0, FINE).unwrap();
    let spans = |c: &kudelma_core::Controller| {
        let node = c.graph().node(scale).unwrap();
        let (knob, midi) = (node.spec(0).unwrap(), node.midi_spec(0).unwrap());
        ((knob.min, knob.max), (midi.min, midi.max))
    };
    assert_eq!(spans(c), ((-0.1, 0.1), (-0.1, 0.1)), "no limit");
    c.set_limits([(scale, 0, ParamRange::new(0.0, 0.5))]).unwrap();
    assert_eq!(spans(c), ((-0.1, 0.1), (0.0, 0.1)), "the overlap");
    c.set_limits([(scale, 0, ParamRange::new(0.5, 1.0))]).unwrap();
    assert_eq!(spans(c), ((-0.1, 0.1), (0.5, 1.0)), "no overlap: the limit");
    c.set_limits([]).unwrap();
    assert_eq!(c.graph().node(scale).unwrap().limit(0), None, "cleared");
}

/// `set_limits` cuts a limit to the parameter's bounds and refuses one
/// with nothing left, a missing module or parameter, or NaN, changing
/// nothing.
#[test]
fn set_limits_refuses_what_is_not_a_span() {
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set_limits([(scale, 0, ParamRange::new(-50.0, 0.5))]).unwrap();
    let kept = c.graph().node(scale).unwrap().limit(0);
    assert_eq!(kept, Some(ParamRange::new(-10.0, 0.5)), "cut to the bounds");
    for (module, index, limit) in [
        (scale, 0, ParamRange::new(20.0, 30.0)),
        (scale, 0, ParamRange::new(0.5, 0.5)),
        (scale, 0, ParamRange::new(f32::NAN, 0.5)),
    ] {
        let refused = c.set_limits([(module, index, limit)]);
        assert!(matches!(refused, Err(KudelmaError::InvalidLimit { .. })), "{refused:?}");
    }
    assert!(matches!(
        c.set_limits([(ModuleId(99), 0, FINE)]),
        Err(KudelmaError::UnknownModule(_))
    ));
    assert!(matches!(
        c.set_limits([(scale, 9, FINE)]),
        Err(KudelmaError::NoSuchParam { .. })
    ));
    assert_eq!(
        c.graph().node(scale).unwrap().limit(0),
        kept,
        "a refusal changes nothing"
    );
}

/// A waiting pickup reports the value the hardware stands for in the
/// narrower span MIDI sweeps, so each control can place the ghost mark on
/// its own scale.
#[test]
fn a_waiting_pickup_reports_the_value_in_the_swept_span() {
    const CC: MidiControl = MidiControl {
        channel: 0,
        controller: 21,
    };
    let mut parts = engine();
    let c = &mut parts.controller;
    let scale = c.add_module(&level::SCALE).unwrap();
    c.set_param(scale, 0, 0.05).unwrap();
    c.set_limits([(scale, 0, ParamRange::new(0.0, 0.1))]).unwrap();
    let options = kudelma_core::MidiMappingOptions {
        mode: kudelma_core::MidiMode::Pickup,
        ..kudelma_core::MidiMappingOptions::DEFAULT
    };
    c.map_midi_with(CC, scale, 0, options).unwrap();
    c.commit().unwrap();
    assert!(
        parts
            .midi
            .send(MidiEvent::control_change(0, CC.channel, CC.controller, 127))
    );
    render(&mut parts, 64);
    let waiting = parts.controller.midi_waiting();
    assert_eq!(waiting.len(), 1, "the pickup waits");
    // CC 127 stands for the top of the limit, not of the knob's -1 to 1.
    assert!((waiting[0].value - 0.1).abs() < 1e-6, "{:?}", waiting[0]);
}

/// When a new limit renews a mapping, a control change the engine applied
/// after the graph last synced is dropped on both sides: the graph keeps
/// its value, and the engine plays that value after the swap, so what
/// shows and what plays agree. Each step renders 0.1 s, past the
/// constant's 5 ms glide. (sub-patches.md, MIDI follows the range).
#[test]
fn a_renewed_mapping_plays_what_the_graph_holds() {
    const CC: MidiControl = MidiControl {
        channel: 0,
        controller: 22,
    };
    let value = param!(math::CONSTANT, "value").index();
    let mut parts = engine();
    let c = &mut parts.controller;
    let one = c.add_module(&math::CONSTANT).unwrap();
    let out = c.add_module(&io::AUDIO_OUT).unwrap();
    c.connect_ports(one, output!(math::CONSTANT, "out"), out, input!(io::AUDIO_OUT, "in"))
        .unwrap();
    c.set_limits([(one, value, ParamRange::new(0.0, 0.5))]).unwrap();
    c.map_midi(CC, one, value).unwrap();
    c.commit().unwrap();
    let send = |parts: &mut EngineParts, value: u8| {
        assert!(
            parts
                .midi
                .send(MidiEvent::control_change(0, CC.channel, CC.controller, value))
        );
        *render(parts, 4_800).last().unwrap()
    };
    assert!((send(&mut parts, 127) - 0.5).abs() < 1e-6);
    assert!(send(&mut parts, 0).abs() < 1e-6);
    parts.controller.sync_midi();
    let held = parts.controller.graph().node(one).unwrap().params[value];
    assert!(held.abs() < 1e-6, "the graph holds 0: {held}");

    // Played, but not synced yet, when the range narrows.
    assert!((send(&mut parts, 127) - 0.5).abs() < 1e-6);
    parts
        .controller
        .set_limits([(one, value, ParamRange::new(0.1, 0.2))])
        .unwrap();
    parts.controller.commit().unwrap();
    let playing = *render(&mut parts, 4_800).last().unwrap();
    parts.controller.sync_midi();
    let shown = parts.controller.graph().node(one).unwrap().params[value];
    assert_eq!(shown, held, "the stale control change is not copied into the graph");
    assert_eq!(playing, shown, "the engine plays what the graph holds");
}
