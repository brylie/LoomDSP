//! Checks over every built-in module's ports and panel.

use super::*;
use crate::{
    acoustic, chaos, clock, display, distort, dynamics, env, field, filter, fx, gate, io, level, lfo, logic, math,
    midi, mix, note, osc, pattern, phase, phys, pitch, rand, route, seq, transport, ui, voice,
};
use kudelma_core::WidgetKind::{self, Fader, Number, Range, XyPad};
use kudelma_core::{ModuleDescriptor, ParamKey, param};
use kudelma_core::{input_index, output_index};

/// Unipolar modulation outputs declare their range explicitly.
#[test]
fn envelope_and_velocity_are_unipolar() {
    for port in [&env::ENVELOPE.outputs[0], &midi::NOTE_IN.outputs[2]] {
        assert_eq!(port.range, kudelma_core::PortRange::Span(0.0, 1.0));
        assert_eq!(port.polarity(), kudelma_core::Polarity::Unipolar);
    }
}

#[test]
fn all_modules_register() {
    assert_eq!(crate::registry().len(), crate::ALL.len());
}

/// The controls panel-widgets.md, Which modules use which widget, moves off
/// a knob, and the widget each gets.
const MOVED: &[(&[ParamKey], WidgetKind)] = &[
    (
        &[
            param!(midi::NOTE_IN, "voices"),
            param!(note::CHORD_SEQUENCER, "voices"),
            param!(note::CHORD_SEQUENCER, "division"),
            param!(note::CHORD_SEQUENCER, "steps"),
            param!(note::CHORD_SEQUENCER, "inversion"),
            param!(pitch::CHORD, "inversion"),
            param!(pitch::CHORD, "spread"),
            param!(seq::LANES, "division"),
            param!(distort::shaper::SHAPER, "harmonic"),
            param!(voice::ASSIGN, "voices"),
            param!(voice::ASSIGN, "unison"),
            param!(transport::TRANSPORT, "tempo"),
            param!(gate::EUCLID, "steps"),
            param!(gate::EUCLID, "hits"),
            param!(gate::EUCLID, "rotation"),
            param!(gate::AUTOMATON, "steps"),
            param!(gate::AUTOMATON, "rule"),
            param!(gate::MARKOV, "steps"),
            param!(gate::MARKOV, "weight"),
            param!(gate::MARKOV, "seed"),
            param!(midi::CONTROLLER_IN, "controller"),
            param!(midi::CONTROLLER_IN, "channel"),
            param!(midi::KEY_STATE, "key"),
            param!(midi::KEY_STATE, "channel"),
            param!(lfo::LFO, "cycles"),
            param!(rand::FRACTAL_NOISE, "layers"),
            param!(field::VORONOI, "seeds"),
            param!(pattern::ESCAPE_TIME, "limit"),
            param!(route::SELECTOR, "count"),
            param!(route::DISTRIBUTOR, "count"),
            param!(logic::VALUE_STACK, "size"),
            param!(logic::TO_BITS, "bits"),
            param!(logic::FROM_BITS, "bits"),
            param!(pitch::SCALE, "scales"),
            param!(logic::DIVIDE, "division"),
            param!(logic::DIVIDE, "offset"),
            param!(logic::COUNTER, "steps"),
            param!(logic::STEP_SELECT, "steps"),
            param!(logic::SHIFT_REGISTER, "length"),
            param!(logic::STATE_MACHINE, "states"),
            param!(gate::REPEATER, "count"),
            param!(phase::SCALE, "multiply"),
            param!(phase::SCALE, "divide"),
            param!(phase::SPLIT, "parts"),
            param!(clock::QUANTISE, "steps"),
            param!(phase::SPAN, "bars"),
            param!(voice::SPLIT, "first"),
            param!(fx::delay::DELAY, "taps"),
            param!(osc::MODAL, "modes"),
            param!(osc::ADDITIVE, "partials"),
            param!(fx::modulated_delay::MODULATED_DELAY, "copies"),
            param!(filter::bank::BANK, "bands"),
            param!(fx::subharmonic::SUBHARMONIC, "division"),
            param!(pitch::MATH, "scale_steps"),
            param!(pitch::MATH, "octave"),
            param!(pitch::MATH, "semitones"),
            param!(pitch::MATH, "ratio_top"),
            param!(pitch::MATH, "ratio_bottom"),
            param!(note::VARIATION, "scale_steps"),
            param!(note::VARIATION, "seed"),
            // The noise of a snare drum's wires (drum.md, Controls).
            param!(acoustic::DRUM, "seed"),
            // The hiss of the plates (cymbal.md, Controls).
            param!(acoustic::CYMBAL, "seed"),
            // The hits of the beads (shaker.md, Controls).
            param!(acoustic::SHAKER, "seed"),
            // The noise of the hair, and the players (bowed-string.md, Controls).
            param!(acoustic::BOWED_STRING, "seed"),
            param!(acoustic::STRING_SECTION, "seed"),
            param!(note::STRUM, "voices"),
            param!(note::STRUM, "seed"),
            param!(note::HOLD, "voices"),
            param!(note::ARPEGGIATOR, "division"),
            param!(note::ARPEGGIATOR, "octaves"),
            param!(note::ARPEGGIATOR, "voices"),
            param!(note::ARPEGGIATOR, "seed"),
            param!(note::REPEAT, "repeats"),
            param!(note::REPEAT, "scale_steps"),
            param!(note::REPEAT, "voices"),
            param!(ui::KEYBOARD, "octave"),
        ],
        Number { symbol: None },
    ),
    // Settings a player sets to an exact amount and then leaves: a time, a
    // corner frequency, a curve, an octave, a coefficient. The number is
    // the control, with a symbol for its name where one is clear
    // (panel-widgets.md, Number).
    (
        &[
            param!(chaos::CHAOTIC_SOURCE, "octave"),
            param!(clock::START_RESET, "delay"),
            param!(env::ENVELOPE, "delay"),
            param!(env::ENVELOPE, "attack"),
            param!(env::ENVELOPE, "hold"),
            param!(env::ENVELOPE, "decay"),
            param!(env::ENVELOPE, "sustain"),
            param!(env::ENVELOPE, "release"),
            param!(env::ENVELOPE, "curve"),
            param!(env::FUNCTION_GENERATOR, "rise"),
            param!(env::FUNCTION_GENERATOR, "fall"),
            param!(env::FUNCTION_GENERATOR, "curve"),
            param!(env::SEGMENT_ENVELOPE, "length"),
            param!(crate::eq::EQ, "low_cut"),
            param!(crate::eq::EQ, "low_freq"),
            param!(crate::eq::EQ, "mid_freq"),
            param!(crate::eq::EQ, "high_freq"),
            param!(crate::eq::EQ, "high_cut"),
            param!(filter::biquad::BIQUAD, "forward0"),
            param!(filter::biquad::BIQUAD, "forward1"),
            param!(filter::biquad::BIQUAD, "forward2"),
            param!(filter::biquad::BIQUAD, "back1"),
            param!(filter::biquad::BIQUAD, "back2"),
            param!(level::REMAP, "in_low"),
            param!(level::REMAP, "in_high"),
            param!(level::REMAP, "out_low"),
            param!(level::REMAP, "out_high"),
            param!(level::SLEW, "rise"),
            param!(level::SLEW, "fall"),
            param!(note::CHORD_SEQUENCER, "octave"),
            param!(pitch::CHORD, "octave"),
            param!(osc::OSCILLATOR, "octave"),
            param!(osc::WAVETABLE, "octave"),
            param!(osc::SWEEP, "start"),
            param!(osc::SWEEP, "end"),
            param!(osc::SWEEP, "time"),
            param!(osc::MODAL, "octave"),
            // Beside an input, where a knob has no room.
            param!(osc::ADDITIVE, "tune"),
            param!(osc::ADDITIVE, "octave"),
            param!(phase::PHASE, "octave"),
            param!(transport::TRANSPORT, "beats"),
        ],
        Number { symbol: None },
    ),
    // The two constants show one plain value at a time: it is dragged,
    // typed, and modulated like a knob (ADR-0094).
    (
        &[
            param!(math::CONSTANT, "value"),
            param!(math::CONSTANT, "level"),
            param!(math::PITCH_CONSTANT, "semitones"),
        ],
        Number { symbol: None },
    ),
    // The LFO's settings sit in one row of value boxes under its wave,
    // which shows what they do; Offset, Amount and Skew also drag as
    // handles on the wave (module-faces.md, Waveform).
    (
        &[
            param!(lfo::LFO, "rate"),
            param!(lfo::LFO, "time"),
            param!(lfo::LFO, "amount"),
            param!(lfo::LFO, "offset"),
            param!(lfo::LFO, "skew"),
            param!(lfo::LFO, "position"),
        ],
        Number { symbol: None },
    ),
    // A lane's length steps by one while it plays, and Formant's peak
    // count one at a time (panel-widgets.md, Number).
    (
        &[
            param!(seq::LANES, "steps1"),
            param!(seq::LANES, "steps2"),
            param!(seq::LANES, "steps3"),
            param!(seq::LANES, "steps4"),
            param!(filter::formant::FORMANT, "peaks"),
        ],
        Number { symbol: None },
    ),
    (
        &[param!(mix::MIXER, "level1"), param!(mix::STEREO_MIXER, "level1")],
        Fader {
            vertical: true,
            meters: Some("in1"),
        },
    ),
    (
        &[param!(mix::MIXER, "level2"), param!(mix::STEREO_MIXER, "level2")],
        Fader {
            vertical: true,
            meters: Some("in2"),
        },
    ),
    (
        &[param!(mix::MIXER, "level3"), param!(mix::STEREO_MIXER, "level3")],
        Fader {
            vertical: true,
            meters: Some("in3"),
        },
    ),
    (
        &[param!(mix::MIXER, "level4"), param!(mix::STEREO_MIXER, "level4")],
        Fader {
            vertical: true,
            meters: Some("in4"),
        },
    ),
    (
        &[
            param!(mix::STEREO_MIXER, "pan1"),
            param!(mix::STEREO_MIXER, "pan2"),
            param!(mix::STEREO_MIXER, "pan3"),
            param!(mix::STEREO_MIXER, "pan4"),
        ],
        Fader {
            vertical: false,
            meters: None,
        },
    ),
    (
        &[param!(mix::CROSSFADE, "mix")],
        Fader {
            vertical: false,
            meters: None,
        },
    ),
    (
        &[param!(ui::XY_PAD, "x"), param!(ui::XY_PAD, "y")],
        XyPad {
            y: "y",
            corners: Some(["top_left", "top_right", "bottom_left", "bottom_right"]),
        },
    ),
    (
        &[
            param!(rand::RANDOM, "low"),
            param!(rand::RANDOM, "high"),
            param!(level::CLAMP, "low"),
            param!(level::CLAMP, "high"),
        ],
        Range {
            high: "high",
            vertical: false,
        },
    ),
    (
        &[
            param!(note::FILTER, "lowest_note"),
            param!(note::FILTER, "highest_note"),
        ],
        Range {
            high: "highest_note",
            vertical: false,
        },
    ),
    (
        &[
            param!(note::FILTER, "lowest_velocity"),
            param!(note::FILTER, "highest_velocity"),
        ],
        Range {
            high: "highest_velocity",
            vertical: false,
        },
    ),
];

/// The modules with lights, and the display each light binds (panels.md).
const LIGHTS: &[(&[&ModuleDescriptor], &[&str])] = &[
    // Gate lamps beside their jacks, of the Gate kind.
    (&[&midi::NOTE_IN, &voice::ASSIGN, &note::ARPEGGIATOR], &["gate"]),
    // Chord's light stays on the panel: it names four states, and a lamp
    // only says on or off.
    (&[&note::CHORD_SEQUENCER], &["gate"]),
    (&[&io::AUDIO_IN], &["active"]),
    (&[&midi::KEY_STATE], &["held", "any"]),
    (&[&logic::MEMORY], &["state"]),
    // Trigger lights (panels.md, Lights for one-sample triggers).
    (&[&logic::DIVIDE], &["fired"]),
    (&[&phase::SPAN], &["fired", "ended"]),
    (&[&phase::PHASE, &phase::WRAP, &phase::SCALE, &phase::SHIFT], &["fired"]),
    (&[&phase::WARP, &phase::MIRROR, &phase::SPLIT], &["fired"]),
    (&[&clock::QUANTISE], &["waiting", "fired"]),
    (&[&clock::START_RESET], &["run", "started", "stopped", "reset"]),
    (&[&clock::CLOCK], &["fired"]),
    (&[&phase::FROM_CLOCK], &["running", "fired"]),
    (&[&logic::COUNTER], &["wrapped"]),
    (&[&gate::SHAPER, &env::ENVELOPE_FOLLOWER], &["gate"]),
    (&[&gate::REPEATER], &["fired"]),
    (&[&logic::STATE_MACHINE], &["changed"]),
    (&[&rand::CHANCE], &["a", "b"]),
    (&[&logic::LOGIC], &["out"]),
    (&[&phase::COUPLED], &["fired1", "fired2", "fired3", "fired4"]),
    (&[&phys::BOUNCE], &["landed"]),
    (&[&field::VORONOI], &["cross"]),
    (&[&chaos::ATTRACTOR], &["step"]),
    (&[&chaos::ITERATED_MAP], &["step"]),
    (&[&pattern::ESCAPE_TIME], &["escape"]),
    (&[&osc::SWEEP], &["swept"]),
];

/// The modules with meters, and what each meter binds (panels.md).
const METERS: &[(&[&ModuleDescriptor], &[&str])] = &[
    (&[&display::METER], &["out"]),
    (&[&dynamics::DYNAMICS], &["reduction"]),
    (&[&env::ENVELOPE_FOLLOWER], &["out"]),
    (&[&mix::MIXER, &mix::STEREO_MIXER], &["out"]),
    // In the row of their one port (module-faces.md, The meter in a port row).
    (&[&crate::io::AUDIO_OUT], &["in"]),
    (&[&crate::io::AUDIO_IN], &["out"]),
];

#[test]
fn panels_follow_the_spec() {
    // docs/design/panels.md, Module panels on tiles: a knob for every
    // parameter except these, and lights on MIDI Note and Envelope. Button's
    // `on` is the button itself. Its `mode` stays in the inspector.
    let inspector_only = INSPECTOR_ONLY;
    let mut wrong = Vec::new();
    for descriptor in crate::ALL {
        // The modules the editor and the flattener add have no panel: they
        // are never on the canvas (sub-patches.md, The modules the
        // flattener adds).
        if crate::INTERNAL.iter().any(|d| std::ptr::eq(*d, *descriptor)) {
            assert!(descriptor.panel.widgets.is_empty(), "{}", descriptor.id);
            continue;
        }
        let panel = &descriptor.panel;
        for (key, param) in descriptor.param_keys().zip(descriptor.params) {
            let widget = panel.widgets.iter().find(|w| w.binds(param.name));
            if descriptor.id == ui::BUTTON.id && param.name == "on" {
                assert!(
                    matches!(
                        widget.map(|w| w.kind),
                        Some(kudelma_core::WidgetKind::Button {
                            mode: "mode",
                            hold: "hold"
                        })
                    ),
                    "button.on"
                );
                continue;
            }
            // A transient parameter is reached through its widget only
            // (transient-params.md): Button's `hold` is the button.
            if param.is_transient() {
                continue;
            }
            // The scope's `auto` is a toggle (panels.md, Scope module).
            if descriptor.id == display::SCOPE.id && param.name == "auto" {
                assert_eq!(
                    widget.map(|w| w.kind),
                    Some(kudelma_core::WidgetKind::Toggle),
                    "scope.auto"
                );
                continue;
            }
            // The amplifier's response is a two-way box, not a knob.
            if descriptor.id == level::AMP.id && param.name == "response" {
                assert!(
                    matches!(widget.map(|w| w.kind), Some(kudelma_core::WidgetKind::TwoWay)),
                    "amp.response"
                );
                continue;
            }
            // Convert's mode is a list, not a knob.
            if descriptor.id == math::CONVERT.id && param.name == "mode" {
                assert!(
                    matches!(widget.map(|w| w.kind), Some(kudelma_core::WidgetKind::Select)),
                    "convert.mode"
                );
                continue;
            }
            // The State Machine's moves are a table in the inspector
            // (logic-and-gate-tools.md, State Machine, Panel).
            if descriptor.id == logic::STATE_MACHINE.id && param.name != "states" {
                assert!(widget.is_none(), "{}.{}", descriptor.id, param.name);
                continue;
            }
            // A crossing grid's cell holds a level and a mute.
            if matches!(widget.map(|w| w.kind), Some(kudelma_core::WidgetKind::Crossings { .. })) {
                continue;
            }
            // Choice controls that stand in for a knob on these modules.
            let non_knob = NON_KNOB;
            if non_knob.contains(&key) {
                assert!(
                    matches!(
                        widget.map(|w| w.kind),
                        Some(
                            kudelma_core::WidgetKind::Toggle
                                | kudelma_core::WidgetKind::Select
                                | kudelma_core::WidgetKind::TwoWay
                        )
                    ),
                    "{}.{}",
                    descriptor.id,
                    param.name
                );
                continue;
            }
            // The controls that panel-widgets.md, Which modules use which
            // widget, moves off a knob.
            let moved = MOVED
                .iter()
                .find(|(keys, _)| keys.contains(&key))
                .map(|(_, kind)| *kind);
            if let Some(kind) = moved {
                let found = widget.map(|w| match w.kind {
                    // A symbol is a name drawn as a picture, not a widget of
                    // its own.
                    Number { .. } => Number { symbol: None },
                    other => other,
                });
                if found != Some(kind) {
                    wrong.push(format!("{}.{} is {found:?}, not {kind:?}", descriptor.id, param.name));
                }
                continue;
            }
            let knob = widget.is_some_and(|w| w.kind == kudelma_core::WidgetKind::Knob);
            let expected = !inspector_only.contains(&key);
            if knob != expected {
                wrong.push(format!(
                    "{}.{} is {:?}",
                    descriptor.id,
                    param.name,
                    widget.map(|w| w.kind)
                ));
            }
        }
        let lights: Vec<&str> = panel
            .widgets
            .iter()
            .filter(|w| w.kind == kudelma_core::WidgetKind::Light)
            .map(|w| w.bind())
            .collect();
        let expected = LIGHTS
            .iter()
            .find(|(modules, _)| modules.iter().any(|d| std::ptr::eq(*d, *descriptor)))
            .map_or(&[][..], |(_, binds)| *binds);
        assert_eq!(lights, expected, "{}", descriptor.id);
        let meters: Vec<&str> = panel
            .widgets
            .iter()
            .filter(|w| w.kind == kudelma_core::WidgetKind::Meter)
            .map(|w| w.bind())
            .collect();
        let expected = METERS
            .iter()
            .find(|(modules, _)| modules.iter().any(|d| std::ptr::eq(*d, *descriptor)))
            .map_or(&[][..], |(_, binds)| *binds);
        assert_eq!(meters, expected, "{}", descriptor.id);
        let scopes: Vec<&str> = panel
            .widgets
            .iter()
            .filter(|w| w.kind == kudelma_core::WidgetKind::Scope)
            .map(|w| w.bind())
            .collect();
        let expected: &[&str] = if descriptor.id == display::SCOPE.id {
            &["out"]
        } else {
            &[]
        };
        assert_eq!(scopes, expected, "{}", descriptor.id);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every built-in panel reads top to bottom as view, then choices, then
/// continuous controls (panels.md, Panel layout, principles 1 to 3): no
/// result view starts below a choice or knob, and no choice starts
/// below a knob. String Section's Players may: it heads its own row, the
/// section's, and changes nothing in the bow's row above it.
#[test]
fn panels_put_the_view_first_then_choices_then_knobs() {
    use kudelma_core::WidgetKind as K;
    let rank = |kind: &K| match kind {
        K::Shape { .. } | K::Scope | K::Meter => Some(0),
        K::Select => Some(1),
        K::Knob => Some(2),
        _ => None,
    };
    let mut wrong = Vec::new();
    for d in crate::registry().iter() {
        let ranked: Vec<_> = d
            .panel
            .widgets
            .iter()
            .filter_map(|w| rank(&w.kind).map(|r| (r, w.y, w.bind())))
            .collect();
        for &(ra, ya, a) in &ranked {
            for &(rb, yb, b) in &ranked {
                let heads_its_row = param!(acoustic::STRING_SECTION, "players");
                if ra < rb && ya > yb && !(heads_its_row.is_of(d) && heads_its_row.name() == a) {
                    wrong.push(format!("{}: `{a}` sits below `{b}`", d.id));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "should come first:\n{}", wrong.join("\n"));
}

/// Every named choice a built-in tile shows is a select list or a two-way
/// box, or a toggle when its names are exactly Off and On. The knobs are the ones the
/// spec names, with their reasons (panels.md, Panel layout, principle 6).
/// Every toggle and button holds a parameter named Off and On, so the
/// inspector shows it as a switch (module audit A-21).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from each descriptor's own panel and face data (ADR-0080)"
)]
fn every_named_choice_is_a_list_or_a_toggle() {
    use kudelma_core::WidgetKind as K;
    let mut knobs = Vec::new();
    let mut lists = 0;
    // The on and off parameters of module audit A-21: each keeps a Toggle
    // or a Button on its tile.
    let mut switches = SWITCHES.to_vec();
    for d in crate::registry().iter() {
        for w in d.panel.widgets {
            let Some(param) = d.param_index(w.bind()).map(|index| &d.params[index]) else {
                continue;
            };
            if !w.is_control() {
                continue;
            }
            if matches!(w.kind, K::Toggle | K::Button { .. }) {
                // A transient one on a Button is a press, not a state
                // (panels.md, Choice names).
                let press = param.options.transient && matches!(w.kind, K::Button { .. });
                assert!(
                    param.is_off_on() || press,
                    "{}.{} is not named Off and On",
                    d.id,
                    param.name
                );
                switches.retain(|key| !(key.is_of(d) && key.name() == param.name));
                continue;
            }
            if param.options.choices.is_empty() {
                continue;
            }
            match w.kind {
                K::Select | K::TwoWay => lists += 1,
                K::Knob => knobs.push((d.id, param.name)),
                _ => panic!("{}.{} is a {:?}", d.id, param.name, w.kind),
            }
        }
    }
    knobs.sort_unstable();
    let mut expected = [
        param!(clock::CLOCK, "note"),
        param!(gate::REPEATER, "note"),
        param!(gate::SHAPER, "delay_note"),
        param!(gate::SHAPER, "note"),
    ]
    .map(|key| (key.descriptor().id, key.name()));
    expected.sort_unstable();
    assert_eq!(knobs, expected);
    assert!(lists >= 24, "{lists} lists");
    assert!(
        switches.is_empty(),
        "not a Toggle or a Button on the tile: {switches:?}"
    );
}

/// The choice widget on every built-in tile fits its choices
/// (panel-widgets.md, Which choice widget?): two names are a two-way box and
/// not a list that opens to show one other name, Off and On are a switch, and
/// a list that starts with "Off" says why, since "Off" beside amounts is a
/// switch and a setting. Only a reader can tell a thing or not, such as Loop
/// or Once, from two equal choices, such as Peak or RMS.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from each descriptor's own panel (ADR-0080)"
)]
fn a_choice_widget_fits_its_choices() {
    use kudelma_core::WidgetKind as K;
    let mut wrong = Vec::new();
    let mut boxes = 0;
    for d in crate::registry().iter() {
        for w in d.panel.widgets {
            if !matches!(w.kind, K::Select | K::TwoWay) {
                continue;
            }
            let Some(param) = d.param_index(w.bind()).map(|index| &d.params[index]) else {
                continue;
            };
            let choices = param.options.choices;
            let at = format!("{}.{} {choices:?}", d.id, param.name);
            if param.is_off_on() {
                wrong.push(format!("{at}: a switch"));
            } else if w.kind == K::TwoWay {
                boxes += 1;
            } else if choices.len() == 2 {
                wrong.push(format!("{at}: a two-way box, or a switch"));
            }
            let off_first = choices.len() > 2 && choices[0] == "Off";
            match param.options.off_reason {
                None if off_first => wrong.push(format!("{at}: a switch and a setting, or `off_is_a_choice`")),
                Some(why) if why.is_empty() || !off_first => wrong.push(format!("{at}: a reason with no use")),
                _ => {}
            }
        }
    }
    assert!(wrong.is_empty(), "the wrong widget:\n{}", wrong.join("\n"));
    assert!(boxes >= 40, "{boxes} two-way boxes");
}

/// True when every widget of `d`'s panel stands on its port rows, as part
/// cells do: the panel's width is then the tile's, which the cells and the
/// labels beside them need (module-faces.md, The part cells).
fn on_port_rows(d: &kudelma_core::ModuleDescriptor) -> bool {
    d.panel.widgets.iter().all(|w| {
        w.face_spec()
            .is_some_and(|face| matches!(face.draws, kudelma_core::FaceDraw::Parts(_)))
    })
}

/// No built-in panel is more than one grid unit wider than its widest
/// row of widgets needs (principle 7: no empty quarters).
#[test]
fn panels_are_no_wider_than_their_rows() {
    for d in crate::registry().iter() {
        let widest = d
            .panel
            .widgets
            .iter()
            .map(|w| w.x + d.widget_size(w).0)
            .max()
            .unwrap_or(0);
        assert!(
            d.panel.width <= widest + 1 || d.panel.widgets.is_empty() || on_port_rows(d),
            "{}: the panel is {} wide, its widest row {widest}",
            d.id,
            d.panel.width
        );
    }
}

/// "Which one of N" is a phase from 0 to 1 on both sides: Scale and
/// Tuning's `scale` output and the `select` inputs it can drive (module
/// audit A-12).
#[test]
fn which_one_of_n_is_a_phase() {
    let span = kudelma_core::PortRange::Span(0.0, 1.0);
    let selector = &route::SELECTOR;
    let scale = &pitch::SCALE;
    assert_eq!(selector.inputs[input_index!(route::SELECTOR, "select")].range, span);
    assert_eq!(scale.inputs[input_index!(pitch::SCALE, "select")].range, span);
    assert_eq!(scale.outputs[output_index!(pitch::SCALE, "scale")].range, span);
}

/// Every parameter of a role is filled by at least one module that fills
/// the role, so a slot never offers a control that no choice has (module
/// audit A-10). A role that no built module fills yet is skipped: its
/// parameters wait for the module its spec names.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from each descriptor's own panel and face data (ADR-0080)"
)]
fn every_role_parameter_has_a_module_behind_it() {
    let mut missing = Vec::new();
    for role in kudelma_core::roles::ALL {
        let fillers: Vec<_> = crate::ALL
            .iter()
            .filter(|d| d.id.starts_with("core."))
            .flat_map(|d| {
                d.roles
                    .iter()
                    .filter(|f| std::ptr::eq(f.role, *role))
                    .map(move |f| (d, f))
            })
            .collect();
        if fillers.is_empty() {
            continue;
        }
        for param in role.params {
            let filled = fillers
                .iter()
                .any(|(d, f)| d.param_index(&f.own_param(param.name)).is_some());
            if !filled {
                missing.push(format!("{} {}", role.id, param.name));
            }
        }
    }
    assert!(missing.is_empty(), "role parameters no module fills: {missing:?}");
}

/// An on and off parameter is a choice named Off and On, so the inspector
/// shows a switch and the help page names the two values (module audit
/// A-21, panels.md, Choice names). A transient one is a momentary button,
/// not a state, and stays a plain number.
#[test]
fn on_and_off_parameters_are_named() {
    let mut unnamed = Vec::new();
    for descriptor in crate::ALL.iter().filter(|d| d.id.starts_with("core.")) {
        for param in descriptor.params {
            let off_on = param.options.integer && param.min == 0.0 && param.max == 1.0;
            if off_on && !param.options.transient && param.options.choices.is_empty() {
                unnamed.push(format!("{} {}", descriptor.id, param.name));
            }
        }
    }
    assert!(unnamed.is_empty(), "on and off parameters with no names: {unnamed:?}");
}

/// A count of things is a Number on the tile, never a Knob (module audit
/// A-30): a whole number with no unit and no choice names. A whole number
/// with a unit, such as Octave, is an amount and may be a knob.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from each descriptor's own panel and face data (ADR-0080)"
)]
fn counts_are_numbers_on_the_tile() {
    let mut knobs = Vec::new();
    for descriptor in crate::ALL.iter().filter(|d| d.id.starts_with("core.")) {
        for widget in descriptor.panel.widgets {
            if widget.kind != kudelma_core::WidgetKind::Knob {
                continue;
            }
            for name in widget.params() {
                let Some(index) = descriptor.param_index(name) else {
                    continue;
                };
                let param = &descriptor.params[index];
                if param.options.integer && param.unit.is_empty() && param.options.choices.is_empty() {
                    knobs.push(format!("{} {}", descriptor.id, param.name));
                }
            }
        }
    }
    assert!(knobs.is_empty(), "counts shown as knobs: {knobs:?}");
}

/// Every number drawn as a symbol shows the symbol its parameter names, and
/// no other number has one (panel-widgets.md, Number, A symbol). The check
/// above that a control is a number leaves the symbol out, so this one
/// compares it.
#[test]
fn each_symbol_is_the_one_its_parameter_names() {
    use crate::symbols::*;
    use kudelma_core::Symbol;
    let expected: &[(&str, &str, &Symbol)] = &[
        (crate::eq::EQ.id, "low_cut", SYMBOL_LOWCUT),
        (crate::eq::EQ.id, "low_freq", SYMBOL_LOWSHELF),
        (crate::eq::EQ.id, "mid_freq", SYMBOL_BELL),
        (crate::eq::EQ.id, "high_freq", SYMBOL_HIGHSHELF),
        (crate::eq::EQ.id, "high_cut", SYMBOL_HIGHCUT),
        (env::ENVELOPE.id, "delay", SYMBOL_DELAY),
        (env::ENVELOPE.id, "attack", SYMBOL_ATTACK),
        (env::ENVELOPE.id, "hold", SYMBOL_HOLD),
        (env::ENVELOPE.id, "decay", SYMBOL_DECAY),
        (env::ENVELOPE.id, "sustain", SYMBOL_SUSTAIN),
        (env::ENVELOPE.id, "release", SYMBOL_RELEASE),
        (env::ENVELOPE.id, "curve", SYMBOL_CURVE),
        (level::SLEW.id, "rise", SYMBOL_RISE),
        (level::SLEW.id, "fall", SYMBOL_FALL),
        (osc::SWEEP.id, "start", SYMBOL_START),
        (osc::SWEEP.id, "end", SYMBOL_END),
        (osc::SWEEP.id, "time", SYMBOL_TIME),
        (env::FUNCTION_GENERATOR.id, "rise", SYMBOL_RISE),
        (env::FUNCTION_GENERATOR.id, "fall", SYMBOL_FALL),
        (env::FUNCTION_GENERATOR.id, "curve", SYMBOL_CURVE),
        (crate::lfo::LFO.id, "rate", SYMBOL_RATE),
        (crate::lfo::LFO.id, "time", SYMBOL_RATE),
        (crate::lfo::LFO.id, "cycles", SYMBOL_RATE),
        (crate::lfo::LFO.id, "amount", SYMBOL_AMOUNT),
        (crate::lfo::LFO.id, "offset", SYMBOL_OFFSET),
        (crate::lfo::LFO.id, "skew", SYMBOL_SKEW),
        (crate::lfo::LFO.id, "position", SYMBOL_POSITION),
    ];
    let mut found = Vec::new();
    for d in crate::ALL {
        for w in d.panel.widgets {
            if let Number { symbol: Some(symbol) } = w.kind {
                found.push((d.id, w.bind(), *symbol));
            }
        }
    }
    let wanted: Vec<_> = expected
        .iter()
        .map(|(id, param, symbol)| (*id, *param, **symbol))
        .collect();
    let key = |e: &(&str, &str, Symbol)| (e.0.to_string(), e.1.to_string());
    found.sort_by_key(key);
    let mut wanted = wanted;
    wanted.sort_by_key(key);
    assert_eq!(found, wanted);
}

/// A row that stands half a unit right never closes up: no widget on the
/// panel can hide. The app closes up a panel in whole units, so a hidden
/// widget could leave a half-unit row overlapping its neighbour (panels.md,
/// Half a unit).
#[test]
fn a_half_unit_row_is_on_a_panel_that_never_closes_up() {
    for d in crate::registry().iter() {
        if d.panel.half_right.is_empty() {
            continue;
        }
        for w in d.panel.widgets {
            let hides = w.shown_when.is_some()
                || d.params
                    .iter()
                    .any(|p| p.options.shown_when.is_some() && w.binds(p.name));
            assert!(!hides, "{}: a widget can hide on a panel with a half-unit row", d.id);
        }
    }
}
