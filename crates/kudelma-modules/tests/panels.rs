//! What the panels of the subtractive example show while a note plays
//! (`docs/design/panels.md`, acceptance criteria; issue #92).
//!
//! These checks were manual: run the app, hold a note, and watch the lights
//! and meters. Here the same patch plays the same note headlessly, and the
//! tests read what the app would draw from: display values for lights, and
//! meter readings for meters. Each runs at host buffer sizes 1, 77, and 512,
//! as the module harness does, because display values and meter readings
//! are published once per block.

use crate::common;

use common::*;
use kudelma_core::{EngineParts, ModuleId, ProbeId, ProbeKind, display, input, output, param};
use kudelma_modules::{display, env, filter, level, logic, midi, phase};

/// A light sits beside what it reports, never just above a knob: no
/// built-in panel has a light in the column of a knob right below it, at
/// most a row between, where the two read as one control (panels.md, Panel
/// layout, rule 4).
///
/// The criterion first said no light may sit anywhere in a knob's column
/// above it. That could not hold for a panel whose knobs fill every
/// column of their row, as Envelope's once did. The rule is about a light directly above a
/// knob reading as one control with it, so it checks just above (Brylie
/// accepted the wording, 2026-11-30).
#[test]
fn no_light_sits_above_a_knob() {
    use kudelma_core::WidgetKind;
    for descriptor in kudelma_modules::ALL {
        let widgets = descriptor.panel.widgets;
        for light in widgets.iter().filter(|w| w.kind == WidgetKind::Light) {
            let (width, height) = descriptor.widget_size(light);
            let columns = light.x..light.x + width;
            for knob in widgets.iter().filter(|w| w.kind == WidgetKind::Knob) {
                let (knob_width, _) = descriptor.widget_size(knob);
                let shares_a_column = columns.start < knob.x + knob_width && knob.x < columns.end;
                let just_below = knob.y >= light.y + height && knob.y <= light.y + height + 1;
                assert!(
                    !(shares_a_column && just_below),
                    "{}: the light {} sits above the knob {}",
                    descriptor.id,
                    light.bind(),
                    knob.bind()
                );
            }
        }
    }
}

/// Built-in tiles use a knob for a continuous value that is played, and a
/// number for one that is set to an exact amount. A read-only shape or a
/// named choice does not change that input grammar. Only the controls with
/// a task for another widget differ: tempo, mixer levels and pans, a crossfade, the
/// point of an XY pad, and two ends of a range (panel-widgets.md, Which modules use which widget).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from each descriptor's own panel and face data (ADR-0080)"
)]
fn continuous_panel_controls_are_knobs_or_numbers() {
    use kudelma_modules::{mix, note, rand, transport, ui};
    let tasks = [
        param!(transport::TRANSPORT, "tempo"),
        param!(mix::MIXER, "level1"),
        param!(mix::MIXER, "level2"),
        param!(mix::MIXER, "level3"),
        param!(mix::MIXER, "level4"),
        param!(mix::STEREO_MIXER, "level1"),
        param!(mix::STEREO_MIXER, "level2"),
        param!(mix::STEREO_MIXER, "level3"),
        param!(mix::STEREO_MIXER, "level4"),
        param!(mix::STEREO_MIXER, "pan1"),
        param!(mix::STEREO_MIXER, "pan2"),
        param!(mix::STEREO_MIXER, "pan3"),
        param!(mix::STEREO_MIXER, "pan4"),
        param!(mix::CROSSFADE, "mix"),
        param!(rand::RANDOM, "low"),
        param!(level::CLAMP, "low"),
        param!(note::FILTER, "lowest_note"),
        param!(note::FILTER, "lowest_velocity"),
        param!(ui::XY_PAD, "x"),
    ];
    let task = |descriptor: &kudelma_core::ModuleDescriptor, name: &str| {
        tasks.iter().any(|key| key.is_of(descriptor) && key.name() == name)
    };
    for descriptor in kudelma_modules::ALL {
        for widget in descriptor.panel.widgets.iter().filter(|widget| widget.is_control()) {
            let param = &descriptor.params[descriptor.param_index(widget.bind()).unwrap()];
            if !param.options.integer && !task(descriptor, widget.bind()) {
                assert!(
                    // A crossing grid's cell holds a level, as a knob does
                    // (panel-widgets.md, Crossing grid).
                    matches!(
                        widget.kind,
                        kudelma_core::WidgetKind::Knob
                            | kudelma_core::WidgetKind::Number { .. }
                            | kudelma_core::WidgetKind::Crossings { .. }
                    ),
                    "{}.{} is {:?}",
                    descriptor.id,
                    widget.bind(),
                    widget.kind
                );
            }
        }
    }
}

/// Module IDs in `patch-library/patches/subtractive.ron`.
const MIDI_NOTE: ModuleId = ModuleId(1);
const FILTER: ModuleId = ModuleId(4);
const FILTER_ENVELOPE: ModuleId = ModuleId(5);
const AMP_ENVELOPE: ModuleId = ModuleId(7);
const VCA: ModuleId = ModuleId(8);

const BLOCKS: [usize; 3] = [1, 77, 512];

/// Two and a half seconds, with a note held from 0.1 s to 1.0 s.
const FRAMES: usize = 120_000;
const NOTE_ON: f32 = 0.1;
const NOTE_OFF: f32 = 1.0;

fn note() -> [Note; 1] {
    [Note {
        note: 57,
        on: (NOTE_ON * SAMPLE_RATE) as usize,
        off: (NOTE_OFF * SAMPLE_RATE) as usize,
    }]
}

#[test]
fn midi_note_gate_light_follows_the_held_note() {
    for block in BLOCKS {
        let mut parts = load("subtractive.ron");
        let gate = watch(
            &mut parts,
            FRAMES,
            block,
            &note(),
            MIDI_NOTE,
            display!(midi::NOTE_IN, "gate"),
        );
        assert_eq!(at(&gate, 0.05), 0.0, "block {block}: dark before the note");
        assert_eq!(at(&gate, 0.5), 1.0, "block {block}: lit while the note is held");
        assert_eq!(at(&gate, 1.5), 0.0, "block {block}: dark after the note");
    }
}

#[test]
fn envelope_lights_follow_their_levels() {
    // (module, sustain level in the patch)
    for (envelope, sustain) in [(AMP_ENVELOPE, 0.7), (FILTER_ENVELOPE, 0.2)] {
        for block in BLOCKS {
            let mut parts = load("subtractive.ron");
            let level = watch(
                &mut parts,
                FRAMES,
                block,
                &note(),
                envelope,
                display!(env::ENVELOPE, "level"),
            );
            let at = |seconds| at(&level, seconds);
            let case = format!("{envelope:?}, block {block}");
            assert_eq!(at(0.05), 0.0, "{case}: dark before the note");
            assert!(
                max_between(&level, NOTE_ON, NOTE_ON + 0.1) > 0.9,
                "{case}: the attack lights it fully"
            );
            assert!(
                (at(0.9) - sustain).abs() < 0.01,
                "{case}: holds at sustain {sustain}, got {}",
                at(0.9)
            );
            // Release: it fades, never jumps up, and goes dark.
            let fading = at(NOTE_OFF + 0.05);
            assert!(0.0 < fading && fading < sustain, "{case}: fading, got {fading}");
            let after: Vec<f32> = level
                .iter()
                .filter(|&&(f, _)| f as f32 >= NOTE_OFF * SAMPLE_RATE)
                .map(|&(_, v)| v)
                .collect();
            assert!(after.windows(2).all(|w| w[1] <= w[0]), "{case}: the release only falls");
            assert_eq!(at(2.4), 0.0, "{case}: dark after the release");
        }
    }
}

/// Adds a Level Meter fed from `output` of `module`, and a meter probe on
/// its output, as the app does for a meter on screen.
fn add_level_meter(parts: &mut EngineParts, module: ModuleId, output: kudelma_core::OutputKey) -> ProbeId {
    let meter = parts.controller.add_module(&display::METER).unwrap();
    parts
        .controller
        .connect_ports(module, output, meter, input!(display::METER, "in"))
        .unwrap();
    let out = parts.controller.output(meter, output!(display::METER, "out")).unwrap();
    let probe = parts.controller.add_probe(out, ProbeKind::Meter).unwrap();
    parts.controller.commit().unwrap();
    probe
}

#[test]
fn a_level_meter_after_the_vca_rises_with_a_note_and_falls_after_it() {
    for block in BLOCKS {
        let mut parts = load("subtractive.ron");
        let probe = add_level_meter(&mut parts, VCA, output!(level::AMP, "out"));
        let readings = meter_readings(&mut parts, FRAMES, block, &note());
        let level = |from, to| level_between(&readings, probe, from, to);

        assert_eq!(level(0.0, NOTE_ON), (0.0, 0.0), "block {block}: silent before the note");
        // About -18 dB RMS while held: well clear of the -60 dB floor.
        let (peak, rms) = level(0.3, NOTE_OFF);
        assert!(
            rms > 0.05 && peak > 0.1,
            "block {block}: up while held, got {peak} {rms}"
        );
        // The envelope ends at exactly 0, so the VCA's output does too.
        assert_eq!(level(2.0, 2.5), (0.0, 0.0), "block {block}: silent after the release");
    }
}

#[test]
fn a_level_meter_on_the_filter_output_shows_the_drone() {
    // The saw runs all the time and only the VCA is gated, so the filter's
    // output is never silent. A meter there stays up with no note held.
    // This is correct, and it is why issue #92's check moved after the VCA.
    for block in BLOCKS {
        let mut parts = load("subtractive.ron");
        let probe = add_level_meter(&mut parts, FILTER, output!(filter::SVF, "low_pass"));
        let readings = meter_readings(&mut parts, FRAMES, block, &note());
        let level = |from, to| level_between(&readings, probe, from, to);
        // About -5 dB RMS before, during, and after the note.
        for (from, to) in [(0.0, NOTE_ON), (0.3, NOTE_OFF), (2.0, 2.5)] {
            let (_, rms) = level(from, to);
            assert!(rms > 0.3, "block {block}: up from {from} s to {to} s, got {rms}");
        }
    }
}

/// A Clock Divide and a Phase Trigger fed by a MIDI Note gate, with the
/// divide firing on every trigger. The gate's rise is a one-sample trigger
/// out of both, and its fall is one more out of the Phase Trigger.
fn trigger_lights() -> (EngineParts, ModuleId, ModuleId) {
    let mut parts = kudelma_core::create_engine(
        kudelma_modules::registry(),
        kudelma_core::EngineConfig::with_sample_rate(SAMPLE_RATE),
    );
    let c = &mut parts.controller;
    let note = c.add_module(&midi::NOTE_IN).unwrap();
    let divide = c.add_module(&logic::DIVIDE).unwrap();
    let phase = c.add_module(&phase::PHASE_TRIGGER).unwrap();
    c.set(divide, param!(logic::DIVIDE, "division"), 1.0).unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "gate"),
        divide,
        input!(logic::DIVIDE, "clock"),
    )
    .unwrap();
    c.connect_ports(
        note,
        output!(midi::NOTE_IN, "gate"),
        phase,
        input!(phase::PHASE_TRIGGER, "phase"),
    )
    .unwrap();
    c.commit().unwrap();
    (parts, divide, phase)
}

/// The reads of a trace that saw the light lit, as seconds.
fn lit(trace: &Trace) -> Vec<f32> {
    trace
        .iter()
        .filter(|&&(_, value)| value == 1.0)
        .map(|&(frame, _)| frame as f32 / SAMPLE_RATE)
        .collect()
}

/// A one-sample trigger lights a trigger light at the next read, at every
/// block size, though the latest value is 0 by then (panels.md, Lights for
/// one-sample triggers). Each trigger is seen by exactly one read.
#[test]
fn one_sample_triggers_light_trigger_lights() {
    for block in BLOCKS {
        let (mut parts, divide, _) = trigger_lights();
        let fired = watch(
            &mut parts,
            FRAMES,
            block,
            &note(),
            divide,
            display!(logic::DIVIDE, "fired"),
        );
        let seen = lit(&fired);
        assert_eq!(seen.len(), 1, "block {block}: {seen:?}");
        assert!(
            seen[0] > NOTE_ON && seen[0] <= NOTE_ON + 512.0 / SAMPLE_RATE + 1e-6,
            "block {block}: {seen:?}"
        );

        let (mut parts, _, phase) = trigger_lights();
        let fired = watch(
            &mut parts,
            FRAMES,
            block,
            &note(),
            phase,
            display!(phase::PHASE_TRIGGER, "fired"),
        );
        // The first frame reads phase 0, which counts as a wrap. Then the
        // gate's rise and fall.
        let seen = lit(&fired);
        assert_eq!(seen.len(), 3, "block {block}: {seen:?}");
        assert!(seen[1] > NOTE_ON && seen[2] > NOTE_OFF, "block {block}: {seen:?}");
    }
}
