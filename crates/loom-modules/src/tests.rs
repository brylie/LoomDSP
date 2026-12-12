/// Unipolar modulation outputs declare their range explicitly.
#[test]
fn envelope_and_velocity_are_unipolar() {
    for port in [&super::env::ENVELOPE.outputs[0], &super::midi::NOTE_IN.outputs[2]] {
        assert_eq!(port.range, loom_core::PortRange::Span(0.0, 1.0));
        assert_eq!(port.polarity(), loom_core::Polarity::Unipolar);
    }
}

#[test]
fn all_modules_register() {
    assert_eq!(super::registry().len(), super::ALL.len());
}

#[test]
fn panels_follow_the_spec() {
    // docs/design/panels.md, Module panels on tiles: a knob for every
    // parameter except these, and lights on MIDI Note and Envelope. Button's
    // `on` is the button itself. Its `mode` stays in the inspector.
    let inspector_only = [
        ("loom.osc.noise", "seed"),
        ("loom.gate.chance", "seed"),
        ("loom.mod.random", "seed"),
        ("loom.mod.fractal-noise", "seed"),
        ("loom.phys.brownian", "seed"),
        ("loom.phase.coupled", "seed"),
        ("loom.route.selector", "seed"),
        ("loom.route.selector", "repeats"),
        ("loom.voice.spread", "seed"),
        ("loom.io.midi-note", "channel"),
        ("loom.io.midi-note", "bend_range"),
        ("loom.control.button", "mode"),
        ("loom.display.scope", "edge"),
        ("loom.display.meter", "view"),
        ("loom.display.meter", "window"),
        ("loom.display.spectrum", "tilt"),
        ("loom.display.spectrum", "peak_hold"),
        // The roots are marked on the keys grid (scale-and-tuning.md), which
        // is not built yet; until then they are set in the inspector.
        ("loom.pitch.scale", "root1"),
        ("loom.pitch.scale", "root2"),
        ("loom.pitch.scale", "root3"),
        ("loom.pitch.scale", "root4"),
        ("loom.pitch.scale", "root5"),
        ("loom.pitch.scale", "root6"),
        ("loom.pitch.scale", "root7"),
        ("loom.pitch.scale", "root8"),
        // Chord's scale setting and root are in the inspector (p2-modules.md,
        // Chord, Panel).
        ("loom.note.chord", "scale"),
        ("loom.note.chord", "root"),
        ("loom.pitch.math", "scale"),
        ("loom.note.variation", "scale"),
        ("loom.note.repeat", "scale"),
        ("loom.logic.shift-register", "seed"),
    ];
    for descriptor in super::ALL {
        // The modules the editor and the flattener add have no panel: they
        // are never on the canvas (sub-patches.md, The modules the
        // flattener adds).
        if super::INTERNAL.iter().any(|d| std::ptr::eq(*d, *descriptor)) {
            assert!(descriptor.panel.widgets.is_empty(), "{}", descriptor.id);
            continue;
        }
        let panel = &descriptor.panel;
        for param in descriptor.params {
            let widget = panel.widgets.iter().find(|w| w.binds(param.name));
            if descriptor.id == "loom.control.button" && param.name == "on" {
                assert!(
                    matches!(
                        widget.map(|w| w.kind),
                        Some(loom_core::WidgetKind::Button {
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
            if descriptor.id == "loom.display.scope" && param.name == "auto" {
                assert_eq!(
                    widget.map(|w| w.kind),
                    Some(loom_core::WidgetKind::Toggle),
                    "scope.auto"
                );
                continue;
            }
            // The amplifier's response is a list, not a knob.
            if descriptor.id == "loom.level.amplifier" && param.name == "response" {
                assert!(
                    matches!(widget.map(|w| w.kind), Some(loom_core::WidgetKind::Select)),
                    "amp.response"
                );
                continue;
            }
            // Convert's mode is a list, not a knob.
            if descriptor.id == "loom.math.convert" && param.name == "mode" {
                assert!(
                    matches!(widget.map(|w| w.kind), Some(loom_core::WidgetKind::Select)),
                    "convert.mode"
                );
                continue;
            }
            // The State Machine's moves are a table in the inspector
            // (logic-and-gate-tools.md, State Machine, Panel).
            if descriptor.id == "loom.logic.state-machine" && param.name != "states" {
                assert!(widget.is_none(), "{}.{}", descriptor.id, param.name);
                continue;
            }
            // Choice controls that stand in for a knob on these modules.
            let non_knob = [
                ("loom.io.midi-note", "mode"),
                ("loom.voice.assign", "mode"),
                ("loom.voice.merge", "mode"),
                ("loom.voice.merge", "hand_off"),
                ("loom.voice.spread", "mode"),
                ("loom.io.audio-in", "pair"),
                ("loom.io.audio-in", "mute"),
                ("loom.gate.euclidean", "source"),
                ("loom.clock.quantise", "source"),
                ("loom.route.selector", "mode"),
                ("loom.phase.wrap", "mode"),
                ("loom.phase.warp", "shape"),
                ("loom.mix.crossfade", "law"),
                ("loom.mix.mixer", "mute1"),
                ("loom.mix.mixer", "mute2"),
                ("loom.mix.mixer", "mute3"),
                ("loom.mix.mixer", "mute4"),
                ("loom.mix.stereo", "mute1"),
                ("loom.mix.stereo", "mute2"),
                ("loom.mix.stereo", "mute3"),
                ("loom.mix.stereo", "mute4"),
                ("loom.logic.compare", "mode"),
                ("loom.logic.logic", "mode"),
                ("loom.logic.logic", "invert"),
                ("loom.logic.memory", "mode"),
                ("loom.mod.sample-hold", "mode"),
                ("loom.mod.random", "mode"),
                ("loom.mod.random", "distribution"),
                ("loom.osc.noise", "colour"),
                ("loom.mod.lfo", "sync"),
                ("loom.mod.lfo", "shape"),
                ("loom.mod.envelope", "mode"),
                ("loom.filter.ladder", "slope"),
                ("loom.io.midi-controller", "source"),
                ("loom.clock.transport", "run"),
                ("loom.filter.crossover", "bands"),
                ("loom.fx.dynamics", "mode"),
                ("loom.fx.dynamics", "detect"),
                ("loom.fx.dynamics", "match"),
                ("loom.filter.eq", "low_slope"),
                ("loom.filter.eq", "high_slope"),
                ("loom.display.xy", "range"),
                ("loom.display.xy", "rotate"),
                ("loom.gate.shaper", "length_mode"),
                ("loom.gate.shaper", "delay_mode"),
                ("loom.gate.shaper", "retrigger"),
                ("loom.fx.delay", "mode"),
                ("loom.fx.delay", "time_mode"),
                ("loom.fx.delay", "note"),
                ("loom.fx.delay", "change"),
                ("loom.fx.delay", "interval"),
                ("loom.fx.reverb", "mode"),
                ("loom.fx.reverb", "interval"),
                ("loom.distort.shaper", "curve"),
                ("loom.distort.shaper", "match"),
                ("loom.distort.reducer", "dither"),
                ("loom.distort.drive", "mode"),
                ("loom.distort.drive", "match"),
                ("loom.distort.reducer", "smooth"),
                ("loom.pitch.scale", "tuning"),
                ("loom.pitch.scale", "mode"),
                ("loom.pitch.quantise", "mode"),
                ("loom.pitch.quantise", "scale"),
                ("loom.mod.envelope", "loop"),
                ("loom.note.chord", "read"),
                // Chord's step reader, shared, so it keeps Chord's key.
                ("loom.note.arpeggiator", "read"),
                ("loom.note.chord", "mode"),
                ("loom.note.strum", "direction"),
                ("loom.note.strum", "mode"),
                ("loom.note.hold", "length_mode"),
                ("loom.note.hold", "latch"),
                ("loom.note.hold", "mode"),
                ("loom.note.arpeggiator", "read"),
                ("loom.note.arpeggiator", "pattern"),
                ("loom.note.arpeggiator", "mode"),
                ("loom.note.repeat", "pattern"),
                ("loom.note.repeat", "time_mode"),
                ("loom.note.repeat", "mode"),
                ("loom.display.number", "show"),
                ("loom.fx.delay-line", "quality"),
                ("loom.filter.all-pass", "quality"),
                ("loom.mod.envelope-follower", "detect"),
                ("loom.mod.envelope-follower", "filter"),
                ("loom.mod.function-generator", "time_mode"),
                ("loom.mod.function-generator", "rise_note"),
                ("loom.mod.function-generator", "fall_note"),
                ("loom.mod.function-generator", "after"),
                ("loom.mod.function-generator", "loop"),
                ("loom.math.function", "function"),
                ("loom.logic.shift-register", "mode"),
                ("loom.logic.shift-register", "source"),
                ("loom.gate.repeater", "mode"),
                ("loom.gate.repeater", "time_mode"),
                ("loom.filter.slope", "response"),
                ("loom.filter.slope", "slope"),
                ("loom.filter.comb", "form"),
                ("loom.filter.low-pass-gate", "mode"),
                ("loom.filter.all-pass-stage", "order"),
                ("loom.filter.bank", "tuning"),
            ];
            if non_knob.contains(&(descriptor.id, param.name)) {
                assert!(
                    matches!(
                        widget.map(|w| w.kind),
                        Some(loom_core::WidgetKind::Toggle | loom_core::WidgetKind::Select)
                    ),
                    "{}.{}",
                    descriptor.id,
                    param.name
                );
                continue;
            }
            // The controls that panel-widgets.md, Which modules use which
            // widget, moves off a knob.
            use loom_core::WidgetKind::{Fader, Number, Range};
            let moved = match (descriptor.id, param.name) {
                ("loom.io.midi-note", "voices")
                | ("loom.note.chord", "voices" | "division" | "steps" | "inversion" | "spread")
                | ("loom.distort.shaper", "harmonic")
                | ("loom.voice.assign", "voices" | "unison")
                | ("loom.clock.transport", "tempo")
                | ("loom.gate.euclidean", "steps" | "hits" | "rotation")
                | ("loom.io.midi-controller", "controller" | "channel")
                | ("loom.mod.lfo", "cycles")
                | ("loom.mod.fractal-noise", "layers")
                | ("loom.route.selector", "count")
                | ("loom.pitch.scale", "scales")
                | ("loom.clock.divide", "division" | "offset")
                | ("loom.clock.counter", "steps")
                | ("loom.gate.step-select", "steps")
                | ("loom.logic.shift-register", "length")
                | ("loom.logic.state-machine", "states")
                | ("loom.gate.repeater", "count")
                | ("loom.phase.ratio", "multiply" | "divide")
                | ("loom.phase.split", "parts")
                | ("loom.clock.quantise", "steps")
                | ("loom.phase.span", "bars")
                | ("loom.voice.split", "first")
                | ("loom.fx.delay", "taps")
                | ("loom.filter.bank", "bands")
                | ("loom.fx.subharmonic", "division")
                | ("loom.pitch.math", "scale_steps" | "octave" | "semitones" | "ratio_top" | "ratio_bottom")
                | ("loom.note.variation", "scale_steps" | "seed")
                | ("loom.note.strum", "voices" | "seed")
                | ("loom.note.hold", "voices")
                | ("loom.note.arpeggiator", "division" | "octaves" | "voices" | "seed")
                | ("loom.note.repeat", "repeats" | "scale_steps" | "voices") => Some(Number),
                ("loom.mix.mixer" | "loom.mix.stereo", "level1" | "level2" | "level3" | "level4") => {
                    Some(Fader { vertical: true })
                }
                ("loom.mix.crossfade", "mix") => Some(Fader { vertical: false }),
                ("loom.mod.random" | "loom.level.clamp", "low" | "high") => Some(Range {
                    high: "high",
                    vertical: false,
                }),
                ("loom.note.filter", "lowest_note" | "highest_note") => Some(Range {
                    high: "highest_note",
                    vertical: false,
                }),
                ("loom.note.filter", "lowest_velocity" | "highest_velocity") => Some(Range {
                    high: "highest_velocity",
                    vertical: false,
                }),
                _ => None,
            };
            if let Some(kind) = moved {
                assert_eq!(widget.map(|w| w.kind), Some(kind), "{}.{}", descriptor.id, param.name);
                continue;
            }
            let knob = widget.is_some_and(|w| w.kind == loom_core::WidgetKind::Knob);
            let expected = !inspector_only.contains(&(descriptor.id, param.name));
            assert_eq!(knob, expected, "{}.{}", descriptor.id, param.name);
        }
        let lights: Vec<&str> = panel
            .widgets
            .iter()
            .filter(|w| w.kind == loom_core::WidgetKind::Light)
            .map(|w| w.bind())
            .collect();
        let expected: &[&str] = match descriptor.id {
            "loom.io.midi-note" | "loom.voice.assign" | "loom.note.chord" | "loom.note.arpeggiator" => &["gate"],
            "loom.io.audio-in" => &["active"],
            "loom.mod.envelope" => &["level"],
            "loom.logic.memory" => &["state"],
            // Trigger lights (panels.md, Lights for one-sample triggers).
            // Phase Trigger's face has the lamp instead (module-faces.md,
            // Which phase ring is which; #947 plan, question 12).
            "loom.clock.divide" | "loom.phase.span" => &["fired"],
            "loom.clock.quantise" => &["waiting", "fired"],
            "loom.clock.start-reset" => &["started", "stopped", "reset"],
            "loom.clock.clock" => &["fired", "fired2", "fired3", "fired4"],
            "loom.clock.transport" => &["beat"],
            "loom.phase.from-clock" => &["running"],
            "loom.clock.counter" => &["wrapped"],
            "loom.gate.shaper" | "loom.mod.envelope-follower" => &["gate"],
            "loom.gate.repeater" => &["fired"],
            "loom.logic.state-machine" => &["changed"],
            "loom.phase.coupled" => &["fired1", "fired2", "fired3", "fired4"],
            "loom.phys.bounce" => &["landed"],
            _ => &[],
        };
        assert_eq!(lights, expected, "{}", descriptor.id);
        let meters: Vec<&str> = panel
            .widgets
            .iter()
            .filter(|w| w.kind == loom_core::WidgetKind::Meter)
            .map(|w| w.bind())
            .collect();
        let expected: &[&str] = match descriptor.id {
            "loom.display.meter" => &["out"],
            "loom.fx.dynamics" => &["reduction"],
            "loom.mod.envelope-follower" => &["out"],
            _ => &[],
        };
        assert_eq!(meters, expected, "{}", descriptor.id);
        let scopes: Vec<&str> = panel
            .widgets
            .iter()
            .filter(|w| w.kind == loom_core::WidgetKind::Scope)
            .map(|w| w.bind())
            .collect();
        let expected: &[&str] = if descriptor.id == "loom.display.scope" {
            &["out"]
        } else {
            &[]
        };
        assert_eq!(scopes, expected, "{}", descriptor.id);
    }
}

/// Amplifier gain and Audio In gain are level trims, so a player reads
/// them in decibels: unity gain is 0 dB and silence is minus infinity
/// (#646, modulation.md, Parameter mapping).
#[test]
fn level_trims_read_in_decibels() {
    for (descriptor, name) in [(&crate::level::AMP, "gain"), (&crate::io::AUDIO_IN, "gain")] {
        let param = &descriptor.params[descriptor.param_index(name).unwrap()];
        assert_eq!(param.value_text(1.0), "0.0 dB", "{}.{name}", descriptor.id);
        assert_eq!(param.value_text(0.0), "−∞ dB", "{}.{name}", descriptor.id);
        assert_eq!(param.default_text(), "0.0 dB", "{}.{name}", descriptor.id);
    }
}

/// The times that must reach 0, so they are on the time mapping: 0 at the
/// bottom, then logarithmic from 1 ms (modulation.md, Parameter mapping).
const TIMES_FROM_0: [(&str, &str); 8] = [
    ("loom.route.selector", "fade"),
    ("loom.note.strum", "time"),
    ("loom.note.variation", "delay"),
    ("loom.io.midi-controller", "smoothing"),
    ("loom.mod.random", "glide"),
    ("loom.gate.shaper", "delay"),
    ("loom.fx.reverb", "pre_delay"),
    ("loom.clock.start-reset", "delay"),
];

/// Every time that reaches 0 is on the time mapping, and the short times a
/// player wants get the travel: 10 ms sits at 20% or more of each knob, and
/// Fade's and Smoothing's defaults sit between 10% and 50% (module audit
/// A-28; modulation.md, Parameter mapping). Reverb's pre-delay is left out
/// of the default check: its 20 ms default is a room's gap, not a short
/// smoothing time.
#[test]
fn times_that_reach_0_use_the_time_mapping() {
    use loom_core::ParamMapping;
    for (id, name) in TIMES_FROM_0 {
        let descriptor = super::ALL.iter().find(|d| d.id == id).expect(id);
        let param = &descriptor.params[descriptor.param_index(name).expect(name)];
        assert_eq!(
            param.options.mapping,
            ParamMapping::Time {
                floor: loom_core::TIME_FLOOR
            },
            "{id}.{name}"
        );
        let ten_ms = param.normalize(0.01);
        assert!(ten_ms >= 0.2, "{id}.{name}: 10 ms at {ten_ms}");
        if matches!(name, "fade" | "smoothing") {
            let default = param.normalize(param.default);
            assert!((0.1..=0.5).contains(&default), "{id}.{name}: default at {default}");
        }
    }
}

#[test]
fn parameters_in_hz_and_seconds_are_logarithmic() {
    use loom_core::ParamMapping;
    for descriptor in super::ALL {
        for param in descriptor.params {
            // The times that reach 0 are on the time mapping, checked by
            // `times_that_reach_0_use_the_time_mapping`.
            if TIMES_FROM_0.contains(&(descriptor.id, param.name)) {
                continue;
            }
            // The Envelope's delay and hold start at 0 (instant): linear with
            // a range switch (envelope.md, Ports and parameters), so the short range
            // gives short times the travel.
            if [("loom.mod.envelope", "delay"), ("loom.mod.envelope", "hold")].contains(&(descriptor.id, param.name)) {
                assert_eq!(param.options.mapping, ParamMapping::Linear);
                continue;
            }
            // The two Mixers' levels, Amplifier gain, Audio In gain, the
            // Envelope follower's gain, and every effect's Output read in
            // decibels (modulation.md, Parameter mapping; ADR-0076, rule 2).
            let trim = [
                ("loom.level.amplifier", "gain"),
                ("loom.io.audio-in", "gain"),
                ("loom.mod.envelope-follower", "gain"),
            ]
            .contains(&(descriptor.id, param.name))
                || param.name == "output";
            let mixer = matches!(descriptor.id, "loom.mix.mixer" | "loom.mix.stereo");
            if trim || mixer && param.name.starts_with("level") {
                assert_eq!(param.options.mapping, ParamMapping::Decibels { floor: -60.0 });
                continue;
            }
            // A ratio and a Q are heard as multiples, as a frequency is, and
            // so is Brownian's speed: it sets how far the particle moves per
            // second, a rate over three decades like a frequency.
            let multiple = [
                ("loom.fx.dynamics", "ratio"),
                ("loom.filter.eq", "mid_q"),
                ("loom.phys.brownian", "speed"),
            ];
            let expected = if matches!(param.unit, "Hz" | "s") || multiple.contains(&(descriptor.id, param.name)) {
                ParamMapping::Logarithmic
            } else {
                ParamMapping::Linear
            };
            assert_eq!(param.options.mapping, expected, "{}.{}", descriptor.id, param.name);
        }
    }
}

/// Every built-in logarithmic parameter maps within 1e-6 of the formula in
/// modulation.md, worked out in double precision (#387).
#[test]
fn logarithmic_parameters_map_to_a_millionth() {
    use loom_core::ParamMapping;
    let mut checked = 0;
    for descriptor in super::ALL {
        for param in descriptor.params {
            if param.options.mapping != ParamMapping::Logarithmic {
                continue;
            }
            checked += 1;
            let mapper = param.mapper();
            let (min, max) = (f64::from(param.min), f64::from(param.max));
            for step in 0..=10_000 {
                let t = step as f32 / 10_000.0;
                let exact = min * (max / min).powf(f64::from(t));
                let error = (f64::from(mapper.denormalize(t)) / exact - 1.0).abs();
                assert!(
                    error <= 1e-6,
                    "{}.{} at {t}: off by {error:e}",
                    descriptor.id,
                    param.name
                );
            }
        }
    }
    assert!(checked > 20, "{checked} logarithmic parameters");
}

/// Every built-in module follows the text rules (port-and-parameter-text.md,
/// Module names and summaries; #458): Title Case names, summaries of at
/// most two sentences, and no requirement IDs, method names, or sales
/// words in any descriptor text.
#[test]
fn module_text_follows_the_rules() {
    const JOINING: [&str; 7] = ["and", "or", "of", "the", "a", "to", "in"];
    const DENIED: [&str; 9] = [
        "polyblep",
        "polyblamp",
        "trapezoidal",
        "nyquist",
        "warm",
        "rich",
        "classic",
        "pristine",
        "ideal",
    ];
    let words = |text: &str| -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        for (i, word) in d.name.split([' ', '-']).enumerate() {
            let first = word.chars().next().unwrap_or(' ');
            let joining = i > 0 && JOINING.contains(&word);
            if !(joining || first.is_uppercase() || first.is_ascii_digit()) {
                problems.push(format!("{}: `{}` is not Title Case", d.id, d.name));
            }
        }
        let sentences = d
            .description
            .split_terminator(['.', '!', '?'])
            .filter(|s| s.trim_start().starts_with(|c: char| c.is_uppercase()))
            .count();
        if sentences > 2 {
            problems.push(format!("{}: the summary has {sentences} sentences", d.id));
        }
        let mut texts = vec![d.name, d.description];
        texts.extend(d.inputs.iter().chain(d.outputs).flat_map(|p| [p.label, p.description]));
        texts.extend(d.params.iter().flat_map(|p| [p.label, p.description]));
        texts.extend(d.displays.iter().flat_map(|v| [v.label, v.description]));
        for text in texts {
            if text.contains("FR-") {
                problems.push(format!("{}: `{text}` names a requirement", d.id));
            }
            for word in words(text) {
                if DENIED.contains(&word.as_str()) {
                    problems.push(format!("{}: `{text}` uses `{word}`", d.id));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A choice parameter's range and default read as its choice names.
#[test]
fn choice_ranges_read_as_names() {
    let env = crate::registry().resolve("loom.mod.envelope").unwrap();
    let mode = env.params.iter().find(|p| p.name == "mode").unwrap();
    assert_eq!(mode.range_text(), "ADSR, AD, or AR");
    assert_eq!(mode.default_text(), "ADSR");
    let lfo = crate::registry().resolve("loom.mod.lfo").unwrap();
    let shape = lfo.params.iter().find(|p| p.name == "shape").unwrap();
    assert!(shape.range_text().contains(", or "), "{}", shape.range_text());
}

/// Every built-in panel reads top to bottom as view, then choices, then
/// continuous controls (panels.md, Panel layout, principles 1 to 3): no
/// result view starts below a choice or knob, and no choice starts
/// below a knob.
#[test]
fn panels_put_the_view_first_then_choices_then_knobs() {
    use loom_core::WidgetKind as K;
    let rank = |kind: &K| match kind {
        K::Shape { .. } | K::Scope | K::Meter => Some(0),
        K::Segmented { .. } | K::Select | K::Radio => Some(1),
        K::Knob => Some(2),
        _ => None,
    };
    for d in crate::registry().iter() {
        let ranked: Vec<_> = d
            .panel
            .widgets
            .iter()
            .filter_map(|w| rank(&w.kind).map(|r| (r, w.y, w.bind())))
            .collect();
        for &(ra, ya, a) in &ranked {
            for &(rb, yb, b) in &ranked {
                assert!(
                    !(ra < rb && ya > yb),
                    "{}: `{a}` sits below `{b}`, which should come after it",
                    d.id
                );
            }
        }
    }
}

/// Every named choice a built-in tile shows is a select list, or a toggle
/// when its names are exactly Off and On. The four knobs are the ones the
/// spec names, with their reasons (panels.md, Panel layout, principle 6).
/// Every toggle and button holds a parameter named Off and On, so the
/// inspector shows it as a switch (module audit A-21).
#[test]
fn every_named_choice_is_a_list_or_a_toggle() {
    use loom_core::WidgetKind as K;
    let mut knobs = Vec::new();
    let mut lists = 0;
    // The on and off parameters of module audit A-21: each keeps a Toggle
    // or a Button on its tile.
    let mut switches = vec![
        ("loom.clock.transport", "run"),
        ("loom.control.button", "on"),
        ("loom.mix.mixer", "mute1"),
        ("loom.mix.mixer", "mute2"),
        ("loom.mix.mixer", "mute3"),
        ("loom.mix.mixer", "mute4"),
        ("loom.mix.stereo", "mute1"),
        ("loom.mix.stereo", "mute2"),
        ("loom.mix.stereo", "mute3"),
        ("loom.mix.stereo", "mute4"),
        ("loom.io.audio-in", "mute"),
        ("loom.display.scope", "auto"),
        ("loom.display.xy", "rotate"),
        ("loom.logic.logic", "invert"),
    ];
    for d in crate::registry().iter() {
        for w in d.panel.widgets {
            assert!(
                !matches!(w.kind, K::Radio | K::Segmented { .. }),
                "{}: `{}` shows every choice at once",
                d.id,
                w.bind()
            );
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
                switches.retain(|&(id, name)| (id, name) != (d.id, param.name));
                continue;
            }
            if param.options.choices.is_empty() {
                continue;
            }
            match w.kind {
                K::Select => lists += 1,
                K::Knob => knobs.push((d.id, param.name)),
                _ => panic!("{}.{} is a {:?}", d.id, param.name, w.kind),
            }
        }
    }
    knobs.sort_unstable();
    assert_eq!(
        knobs,
        [
            ("loom.clock.clock", "note"),
            ("loom.clock.clock", "ratio2"),
            ("loom.clock.clock", "ratio3"),
            ("loom.clock.clock", "ratio4"),
            ("loom.clock.transport", "beat_unit"),
            ("loom.gate.repeater", "note"),
            ("loom.gate.shaper", "delay_note"),
            ("loom.gate.shaper", "note"),
            ("loom.note.hold", "note"),
            ("loom.note.repeat", "note"),
        ]
    );
    assert!(lists >= 24, "{lists} lists");
    assert!(
        switches.is_empty(),
        "not a Toggle or a Button on the tile: {switches:?}"
    );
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
            d.panel.width <= widest + 1 || d.panel.widgets.is_empty(),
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
    let span = loom_core::PortRange::Span(0.0, 1.0);
    let selector = &super::route::SELECTOR;
    let scale = &super::pitch::SCALE;
    assert_eq!(selector.inputs[selector.input_index("select").unwrap()].range, span);
    assert_eq!(scale.inputs[scale.input_index("select").unwrap()].range, span);
    assert_eq!(scale.outputs[scale.output_index("scale").unwrap()].range, span);
}

/// Every parameter of a role is filled by at least one module that fills
/// the role, so a slot never offers a control that no choice has (module
/// audit A-10). A role that no built module fills yet is skipped: its
/// parameters wait for the module its spec names.
#[test]
fn every_role_parameter_has_a_module_behind_it() {
    let mut missing = Vec::new();
    for role in loom_core::roles::ALL {
        let fillers: Vec<_> = super::ALL
            .iter()
            .filter(|d| d.id.starts_with("loom."))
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

/// A parameter in octaves is a whole number, since the modules round it
/// (module audit A-22, oscillators.md). The Filter Bank's Spacing is the
/// one exception: a distance between bands, not a transposition, so it is
/// continuous (filters.md, Filter Bank).
#[test]
fn octaves_are_whole_numbers() {
    let distances = [("loom.filter.bank", "spacing")];
    for descriptor in super::ALL {
        for param in descriptor.params.iter().filter(|p| p.unit == "oct") {
            if distances.contains(&(descriptor.id, param.name)) {
                continue;
            }
            assert!(param.options.integer, "{} {}", descriptor.id, param.name);
        }
    }
}

/// A whole octave reads as a whole number, with no decimals: a Sine one
/// octave down reads "-1 oct" (module audit A-22).
#[test]
fn a_whole_octave_reads_whole() {
    let octave = &crate::osc::SINE.params[crate::osc::SINE.param_index("octave").unwrap()];
    assert_eq!(octave.value_text(-1.0), "-1 oct");
    assert_eq!(octave.value_text(0.0), "0 oct");
}

/// An on and off parameter is a choice named Off and On, so the inspector
/// shows a switch and the help page names the two values (module audit
/// A-21, panels.md, Choice names). A transient one is a momentary button,
/// not a state, and stays a plain number.
#[test]
fn on_and_off_parameters_are_named() {
    let mut unnamed = Vec::new();
    for descriptor in super::ALL.iter().filter(|d| d.id.starts_with("loom.")) {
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
/// with a unit, such as Octave, is an amount and may be a knob. The
/// exception is the one panels.md, principle 11, names.
#[test]
fn counts_are_numbers_on_the_tile() {
    let exceptions = [("loom.clock.transport", "beats")];
    let mut knobs = Vec::new();
    for descriptor in super::ALL.iter().filter(|d| d.id.starts_with("loom.")) {
        for widget in descriptor.panel.widgets {
            if widget.kind != loom_core::WidgetKind::Knob {
                continue;
            }
            for name in widget.params() {
                let Some(index) = descriptor.param_index(name) else {
                    continue;
                };
                let param = &descriptor.params[index];
                if param.options.integer
                    && param.unit.is_empty()
                    && param.options.choices.is_empty()
                    && !exceptions.contains(&(descriptor.id, param.name))
                {
                    knobs.push(format!("{} {}", descriptor.id, param.name));
                }
            }
        }
    }
    assert!(knobs.is_empty(), "counts shown as knobs: {knobs:?}");
}

/// No frequency knob goes past 20 kHz, where the modules hold every
/// frequency below half the sample rate (module audit A-20). The Bit
/// Reducer's rate is a sample rate, not a frequency in the sound: at or
/// above the engine's sample rate it takes every sample, so it reaches
/// 96 kHz (shapers.md, Bit Reducer parameters).
#[test]
fn frequencies_stop_at_20_khz() {
    let exceptions = [("loom.distort.reducer", "rate")];
    for descriptor in super::ALL {
        for param in descriptor.params.iter().filter(|p| p.unit == "Hz") {
            if exceptions.contains(&(descriptor.id, param.name)) {
                continue;
            }
            assert!(param.max <= 20_000.0, "{} {}: {}", descriptor.id, param.name, param.max);
        }
    }
}

/// Every built-in module ID is `loom.<slug>.<name>` (ADR-0075): the slug is a
/// category in `CATEGORIES`, the descriptor's category is that slug's name,
/// its family is that slug's family, and the name is lowercase words joined
/// by hyphens. Every module in `ALL` has an ID that starts with `loom.`; the
/// `loom.` modules among the test modules (such as the Buffer Reader while it
/// is a test module) follow the same rule. `loom.internal.*` is outside it.
#[test]
fn module_ids_follow_their_category() {
    for d in super::ALL {
        assert!(
            d.id.starts_with("loom."),
            "{}: a built-in module ID starts with `loom.`",
            d.id
        );
    }
    let loom_tests = super::test_modules::ALL.iter().filter(|d| d.id.starts_with("loom."));
    for d in super::ALL.iter().chain(loom_tests) {
        let rest = &d.id["loom.".len()..];
        let (slug, name) = rest
            .split_once('.')
            .unwrap_or_else(|| panic!("{}: no name after the slug", d.id));
        if slug == "internal" {
            continue;
        }
        let category =
            loom_core::category_by_slug(slug).unwrap_or_else(|| panic!("{}: '{slug}' is not a category slug", d.id));
        assert_eq!(d.category, category.name, "{}: category", d.id);
        assert_eq!(d.family, category.family, "{}: family", d.id);
        let words_ok = name
            .split('-')
            .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
        assert!(words_ok, "{}: a module name is lowercase words joined by hyphens", d.id);
    }
}

/// Every parameter key whose saved value means the same everywhere: a share
/// (0 to 1, or -1 to 1, shown as a percent) or a level trim (a gain from 0,
/// read in decibels). A key some module uses another way is left out, so a
/// match in the sources can only be that kind of value (ADR-0076, rules 1
/// and 2).
fn keys_of_one_kind(kind: fn(&loom_core::ParamSpec) -> bool) -> Vec<(&'static str, f32, f32)> {
    let mut keys: std::collections::BTreeMap<&str, Option<(f32, f32)>> = Default::default();
    for descriptor in super::ALL {
        for param in descriptor.params {
            let entry = keys.entry(param.name).or_insert(Some((param.min, param.max)));
            *entry = match (*entry, kind(param)) {
                (Some((min, max)), true) => Some((min.min(param.min), max.max(param.max))),
                _ => None,
            };
        }
    }
    keys.into_iter()
        .filter_map(|(key, range)| range.map(|(min, max)| (key, min, max)))
        .collect()
}

/// The number written right after `at` in `line`, if one is. A number
/// with no point is a place on a panel or a count, not a value, so only one
/// with a point counts.
fn number_after(line: &str, at: usize) -> Option<f32> {
    // A module sheet case writes `Number(50.0)`.
    let rest = line[at..].strip_prefix("Number(").unwrap_or(&line[at..]);
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '_')))
        .unwrap_or(rest.len());
    let number = &rest[..end];
    number
        .contains('.')
        .then(|| number.replace('_', "").parse().ok())
        .flatten()
}

/// The key before each `", ` or `": ` in `line`, and each upper-case
/// constant before `, ` after `::`, with the place after the separator.
/// Gives false finds as well; the caller looks each one up in a list of
/// keys.
fn keys_in(line: &str) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for separator in ["\", ", "\": "] {
        for (at, _) in line.match_indices(separator) {
            // `param("gain", -10.0, ...)` builds a test's own descriptor,
            // where the key means something else; `.param(` sets a value.
            if let Some(open) = line[..at].rfind('"')
                && !(line[..open].ends_with("param(") && !line[..open].ends_with(".param("))
            {
                found.push((line[open + 1..at].to_string(), at + separator.len()));
            }
        }
    }
    for (at, _) in line.match_indices(", ") {
        let before = &line[..at];
        let start = before
            .trim_end_matches(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            .len();
        if start < at && before[..start].ends_with("::") {
            found.push((before[start..].to_lowercase(), at + 2));
        }
    }
    found
}

/// A test that sets a share or a level trim by a number writes it in the
/// saved unit: a share from 0 to 1, never a percent, and a trim as a gain,
/// never in dB. The harness and the controller clamp what they are given,
/// so 55.0 for a share would quietly play as 100%. This reads every Rust
/// source in the workspace for a key or its index constant followed by a
/// number, and fails on one out of the key's range (Audit PR B,
/// condition 2).
#[test]
fn literal_shares_and_trims_are_in_their_saved_unit() {
    let shares = keys_of_one_kind(|p| p.reads_as_percent() && p.min >= -1.0 && p.max <= 1.0);
    let trims = keys_of_one_kind(|p| matches!(p.options.mapping, loom_core::ParamMapping::Decibels { .. }));
    let keys: std::collections::HashMap<&str, (f32, f32)> = shares
        .iter()
        .chain(&trims)
        .map(|&(key, min, max)| (key, (min, max)))
        .collect();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // loom-core and loom-test build their own descriptors for their tests,
    // with keys that mean other things there.
    let mut stack: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|crate_dir| !crate_dir.ends_with("loom-core") && !crate_dir.ends_with("loom-test"))
        .flat_map(|crate_dir| {
            [
                crate_dir.join("src"),
                crate_dir.join("tests"),
                crate_dir.join("benches"),
            ]
        })
        .filter(|dir| dir.is_dir())
        .collect();
    let mut wrong = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                for (key, after) in keys_in(line) {
                    let Some(&(min, max)) = keys.get(key.as_str()) else {
                        continue;
                    };
                    let value = number_after(line, after);
                    if value.is_some_and(|v| v < min || v > max) {
                        let place = path.strip_prefix(&root).unwrap_or(&path).display();
                        wrong.push(format!("{place}:{}: {key} {value:?}", n + 1));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "values outside the saved range:\n{}",
        wrong.join("\n")
    );
}

/// Every key of a module (ports, parameters, displays) with its label.
fn keys_and_labels(d: &loom_core::ModuleDescriptor) -> Vec<(&'static str, &'static str)> {
    let mut keys: Vec<_> = d.inputs.iter().chain(d.outputs).map(|p| (p.name, p.label)).collect();
    keys.extend(d.params.iter().map(|p| (p.name, p.label)));
    keys.extend(d.displays.iter().map(|p| (p.name, p.label)));
    keys
}

/// Keys that use other words than their labels, each for a reason
/// (port-and-parameter-text.md, Keys).
const KEYS_NOT_FROM_LABELS: [(&str, &str); 15] = [
    // Lights named for their event, captioned with the event's verb.
    ("loom.clock.counter", "wrapped"),
    ("loom.clock.start-reset", "started"),
    ("loom.clock.start-reset", "stopped"),
    // The echo time now, a display; its label is what a player calls it.
    ("loom.fx.delay", "time_now"),
    // Named for the phase they move; the labels give the number.
    ("loom.phase.warp", "quarter"),
    ("loom.phase.warp", "three_quarters"),
    // The scale in use, captioned "Scale" beside the scale it shows.
    ("loom.pitch.scale", "active"),
    // Left as they are by the audit's ruling (ADR-0076, Q9).
    ("loom.note.chord", "read"),
    // Chord's step reader, shared, so it keeps Chord's key.
    ("loom.note.arpeggiator", "read"),
    ("loom.display.number", "show"),
    // A sharp note name: the label writes `#`, which a key cannot hold.
    ("loom.mod.note-values", "c_sharp"),
    ("loom.mod.note-values", "d_sharp"),
    ("loom.mod.note-values", "f_sharp"),
    ("loom.mod.note-values", "g_sharp"),
    ("loom.mod.note-values", "a_sharp"),
];

/// The parameters labelled Gain or Level that are saved as a number of dB,
/// because the value is itself a boost or a level of a made signal
/// (ADR-0076, rule 2).
const NUMBERS_OF_DB: &[(&str, &str)] = &[
    ("loom.filter.eq", "low_gain"),
    ("loom.filter.eq", "mid_gain"),
    ("loom.filter.eq", "high_gain"),
    ("loom.level.constant", "level"),
];

/// Factors whose convention is read in percent past 100, such as a stereo
/// width shown 0 to 200% (ADR-0076, rule 1). None is built yet: the module
/// that adds one adds its entry.
const PERCENT_PAST_ONE: &[(&str, &str)] = &[];

/// Every entry of an allowlist names a module and a key that exist, so a
/// rename or a removal never leaves a stale entry that excuses nothing, or
/// excuses the next module that takes the name.
#[test]
fn every_allowlist_entry_names_a_real_key() {
    let registry = crate::registry();
    let lists: [(&str, &[(&str, &str)]); 3] = [
        ("KEYS_NOT_FROM_LABELS", &KEYS_NOT_FROM_LABELS),
        ("NUMBERS_OF_DB", NUMBERS_OF_DB),
        ("PERCENT_PAST_ONE", PERCENT_PAST_ONE),
    ];
    for (list, entries) in lists {
        for &(id, key) in entries {
            let d = registry
                .resolve(id)
                .unwrap_or_else(|_| panic!("{list}: no module {id}"));
            assert!(
                keys_and_labels(d).iter().any(|&(k, _)| k == key),
                "{list}: {id} has no key `{key}`"
            );
        }
    }
    for &(id, key) in NUMBERS_OF_DB.iter().chain(PERCENT_PAST_ONE) {
        let d = registry.resolve(id).expect("checked above");
        assert!(d.param_index(key).is_some(), "{id}.{key} is not a parameter");
    }
}

/// The short words a key may use for a longer one: the acronyms of
/// ADR-0075, `mod`, `freq`, and the symbol `q` (ADR-0076, Keys).
const SHORT_WORDS: &[&str] = &["lfo", "svf", "midi", "adsr", "mod", "freq", "q"];

/// Whole words of four letters or fewer that keys use. A key word that
/// short is either one of these or on [`SHORT_WORDS`], so a new clipped
/// word, such as `res` for resonance, is a visible decision. `a`, `b`,
/// `x`, and `y` are the names of an input pair or an axis; `a` to `g` are
/// also the note names.
const WHOLE_SHORT_WORDS: &[&str] = &[
    "a", "add", "as", "auto", "b", "back", "band", "bar", "bars", "beat", "bend", "bias", "bits", "c", "cut", "d",
    "done", "drop", "e", "edge", "end", "f", "fade", "fall", "fire", "form", "g", "gain", "gate", "hand", "held",
    "high", "hits", "hold", "in", "jump", "keep", "knee", "law", "left", "loop", "low", "mid", "mix", "mode", "mute",
    "note", "now", "off", "on", "open", "out", "pair", "pan", "part", "pass", "peak", "pre", "pull", "rate", "read",
    "real", "rest", "rise", "root", "run", "seed", "show", "size", "step", "stop", "sub", "sync", "taps", "tilt",
    "time", "tone", "top", "tune", "unit", "view", "walk", "wrap", "x", "y",
];

/// Every key is lower-case words joined by underscores, a number right
/// after its word, and uses its label's words: so a key spells its words
/// out, as the label does, and the allowed short words (`lfo`, `svf`,
/// `midi`, `adsr`, `mod`, `freq`, `q`) appear only where the label writes
/// them. The ports `in` and `out` are the shared names for a signal's way
/// in and out, whatever the label (ADR-0075, ADR-0076;
/// port-and-parameter-text.md, Keys).
#[test]
fn keys_follow_the_name_rule() {
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        let mut keys = keys_and_labels(d);
        keys.extend(d.data.iter().map(|slot| (slot.name, "")));
        for (key, label) in keys {
            let form = key.split('_').all(|word| {
                let letters = word.trim_end_matches(|c: char| c.is_ascii_digit());
                !letters.is_empty() && letters.bytes().all(|b| b.is_ascii_lowercase())
            });
            if !form {
                problems.push(format!("{}.{key}: not lower-case words joined by underscores", d.id));
                continue;
            }
            for word in key.split('_') {
                let letters = word.trim_end_matches(|c: char| c.is_ascii_digit());
                if letters.len() <= 4 && !SHORT_WORDS.contains(&letters) && !WHOLE_SHORT_WORDS.contains(&letters) {
                    problems.push(format!(
                        "{}.{key}: `{letters}` is a short word on neither list: spell it out, or add it to \
                         SHORT_WORDS (ADR-0076) or, if it is a whole word, to WHOLE_SHORT_WORDS",
                        d.id
                    ));
                }
            }
            if label.is_empty() || matches!(key, "in" | "out") || KEYS_NOT_FROM_LABELS.contains(&(d.id, key)) {
                continue;
            }
            let label_words: Vec<String> = label
                .split([' ', '-', '+'])
                .map(|w| w.trim_end_matches(|c: char| !c.is_alphanumeric()).to_lowercase())
                .collect();
            for word in key.split('_') {
                let letters = word.trim_end_matches(|c: char| c.is_ascii_digit());
                if !label_words
                    .iter()
                    .any(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()) == letters)
                {
                    problems.push(format!(
                        "{}.{key}: `{letters}` is not a word of the label \"{label}\"",
                        d.id
                    ));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Labels and choice names are in sentence case: the first letter is a
/// capital, and a later word has a capital only if it is an allowed
/// acronym, symbol, or unit (ADR-0075; port-and-parameter-text.md, rule 4).
#[test]
fn labels_are_in_sentence_case() {
    const CAPITALS: [&str; 13] = [
        "MIDI", "LFO", "SVF", "ADSR", "AD", "AR", "RMS", "BPM", "dB", "Hz", "kHz", "Q", "dB/oct",
    ];
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        let mut labels: Vec<&str> = keys_and_labels(d).into_iter().map(|(_, label)| label).collect();
        labels.extend(d.params.iter().flat_map(|p| p.options.choices.iter().copied()));
        for label in labels {
            let first = label.chars().next().unwrap_or(' ');
            let first_word = label.split(' ').next().unwrap_or("");
            if first.is_lowercase() && !CAPITALS.contains(&first_word) {
                problems.push(format!("{}: \"{label}\" starts in lower case", d.id));
            }
            for word in label.split(' ').skip(1) {
                if word.chars().any(char::is_uppercase) && !CAPITALS.contains(&word) {
                    problems.push(format!("{}: \"{label}\" has the capital word `{word}`", d.id));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Whether `label` names a level control: Gain, Level, or Output, alone,
/// with a number, or at the end of a longer label ("Low gain").
fn names_a_level(label: &str) -> bool {
    ["Gain", "Level", "Output"].iter().any(|word| {
        let lower = word.to_lowercase();
        label == *word
            || label
                .strip_prefix(word)
                .is_some_and(|rest| rest.trim().parse::<u32>().is_ok())
            || label.ends_with(&format!(" {lower}"))
    })
}

/// Saved values follow their unit (ADR-0076, rules 1 to 3): no parameter
/// has the unit "%"; a percent parameter is a share within -1 to 1, or a
/// factor on the short list whose convention reads past 100%; and a
/// parameter labelled Gain, Level, or Output reads in dB, with the decibel
/// mapping or as a number of dB. A number of dB is allowed only where the
/// value is itself a boost or a level of a made signal: an EQ band's gain
/// and Level Constant's level.
#[test]
fn saved_values_follow_their_unit() {
    let mut problems = Vec::new();
    for d in crate::registry().iter() {
        for p in d.params {
            if p.unit == "%" {
                problems.push(format!("{}.{}: the unit \"%\"", d.id, p.name));
            }
            if p.options.percent && (p.min < -1.0 || p.max > 1.0) && !PERCENT_PAST_ONE.contains(&(d.id, p.name)) {
                problems.push(format!("{}.{}: a percent from {} to {}", d.id, p.name, p.min, p.max));
            }
            if names_a_level(p.label) {
                let mapped = matches!(p.options.mapping, loom_core::ParamMapping::Decibels { .. });
                let in_db = p.unit == "dB" && NUMBERS_OF_DB.contains(&(d.id, p.name));
                if !(mapped || in_db) {
                    problems.push(format!("{}.{} \"{}\": does not read in dB", d.id, p.name, p.label));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
