use super::*;

/// A port for test descriptors.
const fn port(name: &'static str, signal: crate::SignalType) -> crate::PortSpec {
    crate::PortSpec {
        name,
        label: name,
        signal,
        description: "A test port.",
        default: crate::PortDefault::Value(0.0),
        range: crate::PortRange::Signal,
        channels: crate::Channels::PerChannel,
    }
}

/// A parameter for test descriptors.
const fn param(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> crate::ParamSpec {
    crate::ParamSpec {
        name,
        label: name,
        description: "A test parameter.",
        min,
        max,
        default,
        unit,
        options: crate::ParamOptions::DEFAULT,
    }
}

/// A level display value for test descriptors.
const fn display(name: &'static str) -> crate::DisplaySpec {
    crate::DisplaySpec {
        name,
        label: name,
        description: "A test display value.",
        kind: crate::DisplayKind::Level,
        range: crate::descriptor::DisplayRange::UNIT,
        text: None,
    }
}

#[test]
fn parses_kinds() {
    assert_eq!(
        // Kept as text (ADR-0080): parses kind text, on purpose.
        // ast-grep-ignore: module-id-literal
        ModuleKind::parse("core.osc.sine@2").unwrap(),
        ModuleKind {
            // ast-grep-ignore: module-id-literal
            id: "core.osc.sine".into(),
            version: 2
        }
    );
    // ast-grep-ignore: module-id-literal
    assert_eq!(ModuleKind::parse("core.osc.sine").unwrap().version, 1);
    assert!(ModuleKind::parse("@1").is_err());
    assert!(ModuleKind::parse("x@y").is_err());
}

/// A registered role identifies Transport and checks the Run gate index.
#[test]
fn transport_role_validates_its_run_gate() {
    static CLOCK: ModuleDescriptor = ModuleDescriptor {
        id: "test.transport",
        version: 1,
        name: "Transport",
        category: "Test",
        family: crate::Family::TimeAndRhythm,
        description: "A test transport.",
        inputs: &[
            port("reset", crate::SignalType::Gate),
            port("run", crate::SignalType::Gate),
        ],
        outputs: &[],
        params: &[],
        role: ModuleRole::Transport {
            create: crate::graph::UNKNOWN_DESCRIPTOR.role.factory().unwrap(),
            run_input: 1,
        },
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    static WRONG: ModuleDescriptor = ModuleDescriptor {
        role: ModuleRole::Transport {
            create: crate::graph::UNKNOWN_DESCRIPTOR.role.factory().unwrap(),
            run_input: 0,
        },
        ..CLOCK
    };
    let mut registry = Registry::new();
    assert!(matches!(
        registry.register(&WRONG),
        Err(KudelmaError::InvalidDescriptor { reason, .. }) if reason.contains("Run gate")
    ));
    registry.register(&CLOCK).unwrap();
    assert_eq!(registry.transport().unwrap().id, CLOCK.id);
    assert!(registry.is_transport_kind("test.transport@2"));
}

/// A Patch or Own scale setting (TR-08): the plain one registers, and one
/// that is not a graph-shaping Patch or Own choice, Patch by default, or a
/// second one, is refused.
#[test]
fn a_scale_setting_is_one_graph_shaping_patch_or_own() {
    const SETTING: crate::ParamSpec = param("scale", 0.0, 1.0, 0.0, "")
        .integer()
        .shapes_graph()
        .patch_scale()
        .choices(&["Patch", "Own"]);
    static GOOD: ModuleDescriptor = ModuleDescriptor {
        id: "test.follows",
        version: 1,
        name: "Follows",
        category: "Test",
        family: crate::Family::NotesAndPitch,
        description: "A test follower.",
        inputs: &[],
        outputs: &[port("out", crate::SignalType::Pitch)],
        params: &[SETTING],
        role: crate::graph::UNKNOWN_DESCRIPTOR.role,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    static TWO: ModuleDescriptor = ModuleDescriptor {
        id: "test.two",
        params: &[
            SETTING,
            crate::ParamSpec {
                name: "other",
                ..SETTING
            },
        ],
        ..GOOD
    };
    static NOT_GRAPH: ModuleDescriptor = ModuleDescriptor {
        id: "test.not-graph",
        params: &[param("scale", 0.0, 1.0, 0.0, "")
            .integer()
            .patch_scale()
            .choices(&["Patch", "Own"])],
        ..GOOD
    };
    static OTHER_NAMES: ModuleDescriptor = ModuleDescriptor {
        id: "test.other-names",
        params: &[param("scale", 0.0, 1.0, 0.0, "")
            .integer()
            .shapes_graph()
            .patch_scale()
            .choices(&["Own", "Patch"])],
        ..GOOD
    };
    static OWN_FIRST: ModuleDescriptor = ModuleDescriptor {
        id: "test.own-first",
        params: &[param("scale", 0.0, 1.0, 1.0, "")
            .integer()
            .shapes_graph()
            .patch_scale()
            .choices(&["Patch", "Own"])],
        ..GOOD
    };
    let mut registry = Registry::new();
    registry.register(&GOOD).unwrap();
    for (descriptor, words) in [
        (&TWO, "at most one"),
        (&NOT_GRAPH, "graph-shaping whole number"),
        (&OTHER_NAMES, "Patch and Own"),
        (&OWN_FIRST, "Patch by default"),
    ] {
        let error = registry.register(descriptor).unwrap_err();
        assert!(error.to_string().contains(words), "{}: {error}", descriptor.id);
    }
}

/// The Scale and Tuning role needs a PerChannel active-scale output at its
/// declared index, has no Voices or Stereo port, and is registered once.
#[test]
fn the_scale_role_checks_its_output_and_is_registered_once() {
    fn tables(_: &[f32], _: &[crate::SlotData]) -> crate::ScaleTables {
        crate::ScaleTables::DEFAULT
    }
    static SCALE: ModuleDescriptor = ModuleDescriptor {
        id: "test.scale",
        version: 1,
        name: "Scale",
        category: "Test",
        family: crate::Family::NotesAndPitch,
        description: "A test Scale and Tuning module.",
        inputs: &[port("clock", crate::SignalType::Gate)],
        outputs: &[
            port("root", crate::SignalType::Pitch),
            port("scale", crate::SignalType::Modulation),
        ],
        params: &[],
        role: ModuleRole::Scale {
            create: crate::graph::UNKNOWN_DESCRIPTOR.role.factory().unwrap(),
            output: 1,
            tables,
        },
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    static PAST: ModuleDescriptor = ModuleDescriptor {
        id: "test.past",
        role: ModuleRole::Scale {
            create: crate::graph::UNKNOWN_DESCRIPTOR.role.factory().unwrap(),
            output: 2,
            tables,
        },
        ..SCALE
    };
    static STEREO: ModuleDescriptor = ModuleDescriptor {
        id: "test.stereo",
        inputs: &[port("clock", crate::SignalType::Gate).with_channels(Channels::Stereo)],
        ..SCALE
    };
    static SECOND: ModuleDescriptor = ModuleDescriptor {
        id: "test.second",
        ..SCALE
    };
    let mut registry = Registry::new();
    for (descriptor, words) in [(&PAST, "active-scale output"), (&STEREO, "Voices or Stereo")] {
        let error = registry.register(descriptor).unwrap_err();
        assert!(error.to_string().contains(words), "{}: {error}", descriptor.id);
    }
    registry.register(&SCALE).unwrap();
    let error = registry.register(&SECOND).unwrap_err();
    assert!(error.to_string().contains("only one Scale and Tuning type"), "{error}");
}

#[test]
fn refuses_input_defaults_that_are_not_finite() {
    static NAN_DEFAULT: ModuleDescriptor = ModuleDescriptor {
        id: "test.nan",
        version: 1,
        name: "NaN",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[port("in", crate::SignalType::Modulation).with_default(PortDefault::Value(f32::NAN))],
        outputs: &[],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    let error = Registry::new().register(&NAN_DEFAULT).unwrap_err();
    assert!(error.to_string().contains("finite"), "{error}");
}

/// A DSP module with the given ports, for the stereo checks.
macro_rules! with_ports {
    ($inputs:expr, $outputs:expr) => {{
        static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
            id: "test.ports",
            version: 1,
            name: "Ports",
            category: "Test",
            family: crate::Family::Interface,
            description: "",
            inputs: $inputs,
            outputs: $outputs,
            params: &[],
            role: ModuleRole::Dsp(|_| unreachable!("never created")),
            panel: crate::Panel::EMPTY,
            displays: &[],
            data: &[],
            roles: &[],
        };
        Registry::new().register(&DESCRIPTOR)
    }};
}

/// Own phase stands in for a phase, so only a phase input may default to
/// it (oscillators.md, rule 8).
#[test]
fn own_phase_default_needs_a_phase_input() {
    let wrong = with_ports!(
        &[port("in", crate::SignalType::Pitch).with_default(PortDefault::OwnPhase)],
        &[]
    );
    let error = wrong.unwrap_err();
    assert!(error.to_string().contains("own phase"), "{error}");
    let right = with_ports!(
        &[port("phase", crate::SignalType::Phase).with_default(PortDefault::OwnPhase)],
        &[]
    );
    assert!(right.is_ok(), "{right:?}");
}

/// Port spans must be finite and strictly increasing on both sides.
#[test]
fn rejects_invalid_port_ranges() {
    use crate::{PortRange, SignalType};
    for result in [
        with_ports!(
            &[port("in", SignalType::Audio).with_range(PortRange::Span(f32::NAN, 1.0))],
            &[]
        ),
        with_ports!(
            &[],
            &[port("out", SignalType::Audio).with_range(PortRange::Span(0.0, f32::INFINITY))]
        ),
        with_ports!(
            &[port("in", SignalType::Audio).with_range(PortRange::Span(1.0, 1.0))],
            &[]
        ),
        with_ports!(
            &[],
            &[port("out", SignalType::Audio).with_range(PortRange::Span(1.0, -1.0))]
        ),
    ] {
        assert!(result.unwrap_err().to_string().contains("port range"));
    }
    with_ports!(
        &[],
        &[port("out", SignalType::Audio).with_range(PortRange::Span(0.0, 5.0))]
    )
    .unwrap();
}

/// Signal conventions and explicit spans derive the modulation polarity.
#[test]
fn nominal_ranges_derive_polarity() {
    use crate::{Polarity, PortRange, SignalType};
    for (signal, range, polarity) in [
        (SignalType::Audio, (-1.0, 1.0), Polarity::Bipolar),
        (SignalType::Modulation, (-1.0, 1.0), Polarity::Bipolar),
        (SignalType::Pitch, (-0.5, 0.5), Polarity::Bipolar),
        (SignalType::Phase, (0.0, 1.0), Polarity::Unipolar),
        (SignalType::Gate, (0.0, 1.0), Polarity::Unipolar),
    ] {
        let p = port("out", signal);
        assert_eq!(p.nominal_range(), range);
        assert_eq!(p.polarity(), polarity);
    }
    let p = port("out", SignalType::Modulation).with_range(PortRange::Span(0.0, 5.0));
    assert_eq!(p.nominal_range(), (0.0, 5.0));
    assert_eq!(p.polarity(), Polarity::Unipolar);
}

#[test]
fn refuses_downmix_outputs() {
    let error = with_ports!(
        &[],
        &[port("out", crate::SignalType::Audio).with_channels(Channels::Downmix)]
    )
    .unwrap_err();
    assert!(error.to_string().contains("output cannot be Downmix"), "{error}");
}

#[test]
fn refuses_per_channel_inputs_on_stereo_modules() {
    let error = with_ports!(
        &[port("in", crate::SignalType::Audio)],
        &[port("out", crate::SignalType::Audio).with_channels(Channels::Stereo)]
    )
    .unwrap_err();
    assert!(error.to_string().contains("Stereo port"), "{error}");
    let error = with_ports!(
        &[
            port("in", crate::SignalType::Audio).with_channels(Channels::Stereo),
            port("gain", crate::SignalType::Modulation),
        ],
        &[]
    )
    .unwrap_err();
    assert!(error.to_string().contains("Stereo port"), "{error}");
}

#[test]
fn accepts_stereo_modules_with_downmix_inputs() {
    with_ports!(
        &[
            port("in", crate::SignalType::Audio).with_channels(Channels::Stereo),
            port("gain", crate::SignalType::Modulation).with_channels(Channels::Downmix),
        ],
        &[port("out", crate::SignalType::Audio).with_channels(Channels::Stereo)]
    )
    .unwrap();
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks the registry's and the descriptor's own lookups (ADR-0080)"
)]
fn registers_undocumented_modules_with_notes() {
    static QUIET: ModuleDescriptor = ModuleDescriptor {
        id: "test.quiet",
        version: 1,
        name: "Quiet",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[crate::PortSpec {
            name: "in",
            label: "In",
            signal: crate::SignalType::Audio,
            description: "",
            default: PortDefault::Value(0.0),

            range: crate::PortRange::Signal,
            channels: crate::Channels::PerChannel,
        }],
        outputs: &[port("out", crate::SignalType::Audio)],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    let mut registry = Registry::new();
    registry.register(&QUIET).unwrap();
    assert!(registry.get("test.quiet").is_some());
    let notes: Vec<String> = registry.notes().iter().map(ToString::to_string).collect();
    assert_eq!(notes, ["test.quiet: input `in` has no description"]);
}

/// A display value with no label or description loads, with a note,
/// as a port or parameter does.
#[test]
fn notes_undocumented_display_values() {
    static DARK: ModuleDescriptor = ModuleDescriptor {
        id: "test.dark",
        version: 1,
        name: "Dark",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[],
        outputs: &[],
        params: &[],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[crate::DisplaySpec {
            name: "busy",
            label: " ",
            description: "",
            kind: crate::DisplayKind::Trigger,
            range: crate::descriptor::DisplayRange::UNIT,
            text: None,
        }],
        data: &[],
        roles: &[],
    };
    let mut registry = Registry::new();
    registry.register(&DARK).unwrap();
    let notes: Vec<String> = registry.notes().iter().map(ToString::to_string).collect();
    assert_eq!(
        notes,
        [
            "test.dark: display value `busy` has no label",
            "test.dark: display value `busy` has no description"
        ]
    );
}

/// control-ranges.md: the registry refuses a range outside the
/// parameter, a range with `min >= max`, a default range not in the
/// list, a default value outside the default range, and ranges on a
/// logarithmic or whole-number parameter.
#[test]
fn refuses_bad_ranges() {
    use crate::ParamRange as R;
    macro_rules! with_param {
        ($param:expr) => {{
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.ranges",
                version: 1,
                name: "Ranges",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[],
                outputs: &[],
                params: &[$param],
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::EMPTY,
                displays: &[],
                data: &[],
                roles: &[],
            };
            Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string())
        }};
    }
    const LIST: &[R] = &[R::new(-1.0, 1.0), R::new(-10.0, 10.0)];
    assert_eq!(
        with_param!(param("gain", -10.0, 10.0, 1.0, "").ranges(LIST, R::new(-1.0, 1.0))),
        Ok(())
    );
    let refused = [
        (
            with_param!(param("gain", -5.0, 5.0, 1.0, "").ranges(LIST, R::new(-1.0, 1.0))),
            "range -10 to 10 is outside",
        ),
        (
            with_param!(param("gain", -10.0, 10.0, 1.0, "").ranges(&[R::new(1.0, 1.0)], R::new(1.0, 1.0))),
            "not below its maximum",
        ),
        (
            with_param!(param("gain", -10.0, 10.0, 1.0, "").ranges(LIST, R::new(0.0, 1.0))),
            "the default range is not in the list",
        ),
        (
            with_param!(param("gain", -10.0, 10.0, 5.0, "").ranges(LIST, R::new(-1.0, 1.0))),
            "the default value 5 is outside the default range -1 to 1",
        ),
        (
            with_param!(
                param("cutoff", 1.0, 10.0, 1.0, "")
                    .logarithmic()
                    .ranges(&[R::new(1.0, 10.0)], R::new(1.0, 10.0))
            ),
            "only linear parameters",
        ),
        (
            with_param!(
                param("steps", -10.0, 10.0, 1.0, "")
                    .integer()
                    .ranges(LIST, R::new(-1.0, 1.0))
            ),
            "only linear parameters",
        ),
    ];
    for (result, expected) in refused {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}

/// Choice names go on whole-number parameters only, one per value, and
/// none empty. The error names the parameter.
#[test]
fn refuses_bad_choice_names() {
    macro_rules! with_param {
        ($param:expr) => {{
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.choices",
                version: 1,
                name: "Choices",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[],
                outputs: &[],
                params: &[$param],
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::EMPTY,
                displays: &[],
                data: &[],
                roles: &[],
            };
            Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string())
        }};
    }
    assert_eq!(
        with_param!(
            param("mode", 0.0, 1.0, 0.0, "")
                .integer()
                .choices(&["Toggle", "Momentary"])
        ),
        Ok(())
    );
    let refused = [
        (
            with_param!(
                param("mode", 0.0, 2.0, 0.0, "")
                    .integer()
                    .choices(&["Toggle", "Momentary"])
            ),
            "parameter `mode`: 2 choice names for 3 values",
        ),
        (
            with_param!(param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["Toggle", " "])),
            "parameter `mode`: a choice name is empty",
        ),
        (
            with_param!(param("mix", 0.0, 1.0, 0.0, "").choices(&["Dry", "Wet"])),
            "parameter `mix`: choice names need a whole-number parameter",
        ),
    ];
    for (result, expected) in refused {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}

/// A DSP module with the given parameters, for registry checks.
macro_rules! with_params {
        ($($param:expr),*) => {{
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.params",
                version: 1,
                name: "Params",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[],
                outputs: &[],
                params: &[$($param),*],
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::EMPTY,
                displays: &[],
                data: &[],
                roles: &[],
            };
            &DESCRIPTOR
        }};
    }

/// Every parameter has usable base bounds and a default inside them, even
/// when its control has no range presets. A fixed value is valid.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks the registry's and the descriptor's own lookups (ADR-0080)"
)]
fn checks_the_bounds_of_a_plain_parameter() {
    for descriptor in [
        with_params!(param("gain", 1.0, 0.0, 0.5, "")),
        with_params!(param("gain", f32::NAN, 1.0, 0.0, "")),
        with_params!(param("gain", 0.0, f32::INFINITY, 0.0, "")),
        with_params!(param("gain", 0.0, 1.0, 2.0, "")),
        with_params!(param("gain", 0.0, 1.0, f32::NAN, "")),
    ] {
        let mut registry = Registry::new();
        let error = registry.register(descriptor).unwrap_err().to_string();
        assert!(error.contains("test.params") && error.contains("gain"), "{error}");
        assert!(registry.get(descriptor.id).is_none());
    }
    let fixed = with_params!(param("gain", 1.0, 1.0, 1.0, ""));
    assert!(Registry::new().register(fixed).is_ok());
}

#[test]
fn refuses_impossible_logarithmic_parameters() {
    let whole = with_params!(param("count", 1.0, 100.0, 1.0, "").integer().logarithmic());
    let error = Registry::new().register(whole).unwrap_err();
    assert!(error.to_string().contains("whole-number"), "{error}");
    let from_zero = with_params!(param("time", 0.0, 10.0, 1.0, "s").logarithmic());
    let error = Registry::new().register(from_zero).unwrap_err();
    assert!(error.to_string().contains("minimum above 0"), "{error}");
    let fine = with_params!(param("time", 0.001, 10.0, 1.0, "s").logarithmic());
    assert!(Registry::new().register(fine).is_ok());
}

/// The registry refuses what a decibel mapping cannot do (modulation.md,
/// Parameter mapping).
#[test]
fn refuses_impossible_decibel_parameters() {
    let whole = with_params!(param("level", 0.0, 2.0, 1.0, "").integer().decibels());
    let error = Registry::new().register(whole).unwrap_err();
    assert!(error.to_string().contains("whole-number"), "{error}");
    let above = with_params!(param("level", 0.5, 2.0, 1.0, "").decibels());
    let error = Registry::new().register(above).unwrap_err();
    assert!(error.to_string().contains("minimum of 0"), "{error}");
    let below = with_params!(param("level", -1.0, 2.0, 1.0, "").decibels());
    let error = Registry::new().register(below).unwrap_err();
    assert!(error.to_string().contains("minimum of 0"), "{error}");
    let no_top = with_params!(param("level", 0.0, 0.0, 0.0, "").decibels());
    let error = Registry::new().register(no_top).unwrap_err();
    assert!(error.to_string().contains("maximum above 0"), "{error}");
    let ranged = with_params!(
        param("level", 0.0, 2.0, 1.0, "")
            .ranges(
                &[crate::ParamRange::new(0.0, 1.0), crate::ParamRange::new(0.0, 2.0)],
                crate::ParamRange::new(0.0, 2.0)
            )
            .decibels()
    );
    let error = Registry::new().register(ranged).unwrap_err();
    assert!(error.to_string().contains("control ranges"), "{error}");
    let high_floor = with_params!(param("level", 0.0, 1.0, 1.0, "").decibels_from(3.0));
    let error = Registry::new().register(high_floor).unwrap_err();
    assert!(error.to_string().contains("floor"), "{error}");
    let fine = with_params!(param("level", 0.0, 2.0, 1.0, "").decibels());
    assert!(Registry::new().register(fine).is_ok());
}

/// A fader taper needs a gain from 0 with room above unity, and no
/// control ranges (module-faces.md, The Levels face).
#[test]
fn refuses_impossible_fader_parameters() {
    let whole = with_params!(param("level", 0.0, 2.0, 1.0, "").integer().fader());
    let error = Registry::new().register(whole).unwrap_err();
    assert!(error.to_string().contains("whole-number"), "{error}");
    let above = with_params!(param("level", 0.5, 2.0, 1.0, "").fader());
    let error = Registry::new().register(above).unwrap_err();
    assert!(error.to_string().contains("minimum of 0"), "{error}");
    let no_room = with_params!(param("level", 0.0, 1.0, 1.0, "").fader());
    let error = Registry::new().register(no_room).unwrap_err();
    assert!(error.to_string().contains("maximum above 1"), "{error}");
    let fine = with_params!(param("level", 0.0, 2.0, 1.0, "").fader());
    assert!(Registry::new().register(fine).is_ok());
}

/// A transient parameter must be a whole number with a default of 0
/// (transient-params.md, rules 1 and 2).
#[test]
fn refuses_impossible_transient_parameters() {
    let continuous = with_params!(param("hold", 0.0, 1.0, 0.0, "").transient());
    let error = Registry::new().register(continuous).unwrap_err();
    assert!(error.to_string().contains("whole number"), "{error}");
    let held = with_params!(param("hold", 0.0, 1.0, 1.0, "").integer().transient());
    let error = Registry::new().register(held).unwrap_err();
    assert!(error.to_string().contains("default to 0"), "{error}");
    let fine = with_params!(param("hold", 0.0, 1.0, 0.0, "").integer().transient());
    assert!(Registry::new().register(fine).is_ok());
}

/// Only a parameter with choice names can be unmodulated: the flag is for a
/// setting such as Quality, not for a value modulation could move.
#[test]
fn refuses_an_unmodulated_parameter_with_no_choices() {
    let plain = with_params!(param("quality", 0.0, 1.0, 0.0, "").integer().unmodulated());
    let error = Registry::new().register(plain).unwrap_err();
    assert!(error.to_string().contains("choice names"), "{error}");
    let fine = with_params!(
        param("quality", 0.0, 1.0, 0.0, "")
            .integer()
            .choices(&["Standard", "High"])
            .unmodulated()
    );
    assert!(Registry::new().register(fine).is_ok());
}

/// A DSP module with two parameters, one display value, and a panel.
macro_rules! with_panel {
        ($width:expr, $height:expr, [$($widget:expr),*]) => {
            with_panel!($width, $height, [$($widget),*], [])
        };
        ($width:expr, $height:expr, [$($widget:expr),*], [$($label:expr),*]) => {{
            use crate::Widget;
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.panel",
                version: 1,
                name: "Panel",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[],
                outputs: &[port("out", crate::SignalType::Audio)],
                params: &[
                    param("level", 0.0, 1.0, 0.5, ""),
                    param("on", 0.0, 1.0, 0.0, "").integer(),
                    param("slope", 0.0, 3.0, 0.0, "").integer().choices(&["6", "12", "18", "24"]),
                    param("mode", 0.0, 1.0, 0.0, "").integer(),
                    param("hold", 0.0, 1.0, 0.0, "").integer().transient(),
                ],
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::new($width, $height, &[$($widget),*]).labels(&[$($label),*]),
                displays: &[display("busy")],
                data: &[],
                roles: &[],
            };
            Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string())
        }};
    }

#[test]
fn accepts_a_panel_that_fits() {
    let result = with_panel!(
        15,
        9,
        [
            Widget::knob(0, 0, "level"),
            Widget::toggle(3, 0, "on"),
            Widget::select(6, 0, "slope"),
            Widget::light(0, 3, "busy"),
            Widget::meter(12, 0, "out")
        ]
    );
    assert_eq!(result, Ok(()));
}

#[test]
fn refuses_panels_that_do_not_fit() {
    let refused = [
        (
            with_panel!(3, 3, [Widget::knob(0, 0, "volume")]),
            "`volume` (Knob): no such parameter",
        ),
        (with_panel!(3, 2, [Widget::toggle(0, 0, "level")]), "a toggle needs"),
        (
            with_panel!(3, 4, [Widget::select(0, 0, "slope")]),
            "`slope` (Select): outside the panel",
        ),
        (
            with_panel!(9, 6, [Widget::fader(0, 0, "level").wide(1)]),
            "a given width leaves room for what it draws",
        ),
        (
            with_panel!(9, 3, [Widget::select(0, 0, "slope").wide(3)]),
            "a given width leaves room for what it draws",
        ),
        (
            with_panel!(9, 3, [Widget::number(0, 0, "level").wide(2)]),
            "a given width leaves room for what it draws",
        ),
        // A knob takes a width, but never less than its own 3 units.
        (
            with_panel!(9, 3, [Widget::knob(0, 0, "level").wide(2)]),
            "a given width leaves room for what it draws",
        ),
        (
            with_panel!(9, 3, [Widget::knob(0, 0, "level").high(1)]),
            "a given height leaves room for what it draws",
        ),
        (
            with_panel!(9, 3, [Widget::knob(0, 0, "level").lettered("L")]),
            "only a toggle can be a button with a letter",
        ),
        (
            with_panel!(6, 3, [Widget::select(0, 0, "slope").wide(7)]),
            "`slope` (Select): outside the panel",
        ),
        (
            with_panel!(3, 2, [Widget::light(0, 0, "idle")]),
            "no such display value",
        ),
        (
            with_panel!(3, 6, [Widget::meter(0, 0, "wet")]),
            "`wet` (Meter): no such output",
        ),
        (
            with_panel!(9, 5, [Widget::scope(0, 0, "wet")]),
            "`wet` (Scope): no such output",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "level", "hold", "mode")]),
            "a button needs",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "hold", "missing")]),
            "no such mode parameter",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "hold", "level")]),
            "mode must be a whole-number parameter from 0 to 1",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "hold", "slope")]),
            "mode must be a whole-number parameter from 0 to 1",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "hold", "on")]),
            "mode must be a different parameter",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "mode", "mode")]),
            "mode must be a different parameter",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "on", "mode")]),
            "hold must be a different parameter",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "missing", "mode")]),
            "no such hold parameter",
        ),
        (
            with_panel!(6, 3, [Widget::button(0, 0, "on", "slope", "mode")]),
            "hold must be a whole-number parameter from 0 to 1",
        ),
        (with_panel!(3, 2, [Widget::knob(0, 0, "level")]), "outside the panel"),
        (
            with_panel!(6, 4, [Widget::knob(0, 0, "level"), Widget::toggle(2, 1, "on")]),
            "`on` (Toggle): overlaps `level`",
        ),
    ];
    for (result, expected) in refused {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn refuses_too_many_display_values() {
    static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
        id: "test.displays",
        version: 1,
        name: "Displays",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[],
        outputs: &[],
        params: &[],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[
            display("a"),
            display("b"),
            display("c"),
            display("d"),
            display("e"),
            display("f"),
            display("g"),
            display("h"),
            display("i"),
        ],
        data: &[],
        roles: &[],
    };
    let error = Registry::new().register(&DESCRIPTOR).unwrap_err();
    assert!(error.to_string().contains("more than 8 display values"), "{error}");
}

/// A module with exactly `MAX_DISPLAYS` (8) display values is accepted.
#[test]
fn accepts_the_most_display_values() {
    static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
        id: "test.eight_displays",
        version: 1,
        name: "Eight Displays",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[],
        outputs: &[],
        params: &[],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[
            display("a"),
            display("b"),
            display("c"),
            display("d"),
            display("e"),
            display("f"),
            display("g"),
            display("h"),
        ],
        data: &[],
        roles: &[],
    };
    assert_eq!(DESCRIPTOR.displays.len(), crate::MAX_DISPLAYS);
    Registry::new().register(&DESCRIPTOR).unwrap();
}

/// A unit delay or audio output with a default the engine would ignore
/// is refused, and the error names the module and the port.
#[test]
fn refuses_ignored_input_defaults_on_delay_and_output_roles() {
    static DELAY_VALUE: ModuleDescriptor = ModuleDescriptor {
        id: "test.delay_default",
        version: 1,
        name: "Delay Default",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[port("in", crate::SignalType::Audio).with_default(PortDefault::Value(0.5))],
        outputs: &[port("out", crate::SignalType::Audio)],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    static OUTPUT_TRANSPORT: ModuleDescriptor = ModuleDescriptor {
        id: "test.output_default",
        version: 1,
        name: "Output Default",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[crate::PortSpec {
            channels: Channels::Stereo,
            ..port("in", crate::SignalType::Audio).with_default(PortDefault::Playing)
        }],
        outputs: &[],
        params: &[],
        role: ModuleRole::AudioOutput,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    for (descriptor, port_name) in [(&DELAY_VALUE, "in"), (&OUTPUT_TRANSPORT, "in")] {
        let text = Registry::new().register(descriptor).unwrap_err().to_string();
        assert!(text.contains(descriptor.id), "{text}");
        assert!(text.contains(&format!("\"{port_name}\"")), "{text}");
        assert!(text.contains("ignores"), "{text}");
    }
}

/// `shown_when` names a choice parameter, or an on and off switch, of
/// the same module, and choices it has (ADR-0030). Count filtering needs two nonempty groups
/// and an integer count that can cross one. The errors name what is wrong.
#[test]
fn refuses_bad_mode_conditions() {
    macro_rules! with {
        ($params:expr, $widgets:expr) => {{
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.modes",
                version: 1,
                name: "Modes",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[],
                outputs: &[],
                params: $params,
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::new(9, 5, $widgets),
                displays: &[],
                data: &[],
                roles: &[],
            };
            Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string())
        }};
    }
    const MODE: crate::ParamSpec = param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["A", "B"]);
    assert_eq!(
        with!(
            &[MODE, param("depth", 0.0, 1.0, 0.0, "").shown_when("mode", &[1])],
            &[crate::Widget::select(0, 0, "mode"), crate::Widget::knob(6, 0, "depth")]
        ),
        Ok(())
    );
    const COUNT: crate::ParamSpec = param("count", 1.0, 16.0, 1.0, "").integer();
    assert_eq!(with!(&[COUNT, MODE.choices_by_count("count", 1)], &[]), Ok(()));
    let bad_count_choices = [
        (
            with!(&[COUNT, MODE.choices_by_count("count", 0)], &[]),
            "both lists nonempty",
        ),
        (
            with!(&[COUNT, MODE.choices_by_count("count", 2)], &[]),
            "both lists nonempty",
        ),
        (
            with!(&[COUNT, MODE.choices_by_count("count", 3)], &[]),
            "both lists nonempty",
        ),
        (with!(&[MODE.choices_by_count("missing", 1)], &[]), "integer count"),
        (
            with!(
                &[param("count", 1.0, 16.0, 1.0, ""), MODE.choices_by_count("count", 1)],
                &[]
            ),
            "integer count",
        ),
        (
            with!(
                &[
                    param("count", 0.0, 16.0, 1.0, "").integer(),
                    MODE.choices_by_count("count", 1)
                ],
                &[]
            ),
            "integer count",
        ),
        (
            with!(
                &[
                    param("count", 1.0, 1.0, 1.0, "").integer(),
                    MODE.choices_by_count("count", 1)
                ],
                &[]
            ),
            "integer count",
        ),
    ];
    for (result, expected) in bad_count_choices {
        let error = result.unwrap_err();
        assert!(error.contains("parameter `mode`"), "{error}");
        assert!(error.contains(expected), "{error}");
    }
    let refused = [
        (
            with!(&[MODE, param("depth", 0.0, 1.0, 0.0, "").shown_when("nope", &[0])], &[]),
            "shown when `nope`: no such parameter",
        ),
        (
            with!(&[MODE, param("depth", 0.0, 1.0, 0.0, "").shown_when("mode", &[2])], &[]),
            "names a choice the parameter does not have",
        ),
        (
            with!(
                &[
                    param("gain", 0.0, 2.0, 0.0, ""),
                    param("depth", 0.0, 1.0, 0.0, "").shown_when("gain", &[0])
                ],
                &[]
            ),
            "needs a parameter with choice names",
        ),
    ];
    for (result, expected) in refused {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}

/// Two widgets may share a place only when they never show together: both
/// show only under choices of one parameter, and no choice shows both
/// (panels.md, A shared place). A control's condition is its parameter's
/// `shown_when`, and a display's is its own.
#[test]
fn two_widgets_share_a_place_only_when_never_shown_together() {
    macro_rules! with {
        ($widgets:expr) => {{
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.shared",
                version: 1,
                name: "Shared",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[],
                outputs: &[],
                params: &[
                    param("mode", 0.0, 2.0, 0.0, "").integer().choices(&["A", "B", "C"]),
                    param("other", 0.0, 2.0, 0.0, "").integer().choices(&["A", "B", "C"]),
                    param("depth", 0.0, 1.0, 0.0, "").shown_when("mode", &[1]),
                    param("rate", 0.0, 1.0, 0.0, "").shown_when("mode", &[2]),
                    param("tone", 0.0, 1.0, 0.0, "").shown_when("mode", &[0, 2]),
                    param("width", 0.0, 1.0, 0.0, "").shown_when("mode", &[1, 2]),
                    param("level", 0.0, 1.0, 0.0, ""),
                    param("spread", 0.0, 1.0, 0.0, "").shown_when("other", &[2]),
                ],
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::new(6, 3, $widgets),
                displays: &[display("busy")],
                data: &[],
                roles: &[],
            };
            Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string())
        }};
    }
    // Shown under no choice in common: they may share.
    assert_eq!(
        with!(&[crate::Widget::knob(0, 0, "depth"), crate::Widget::knob(0, 0, "rate")]),
        Ok(())
    );
    assert_eq!(
        with!(&[crate::Widget::knob(0, 0, "depth"), crate::Widget::knob(0, 0, "tone")]),
        Ok(())
    );
    assert_eq!(
        with!(&[
            crate::Widget::knob(0, 0, "depth"),
            crate::Widget::light(0, 0, "busy").shown_when("mode", &[0, 2])
        ]),
        Ok(())
    );
    // Shown together under some choice, always, or by another parameter:
    // refused.
    let refused = [
        (
            with!(&[crate::Widget::knob(0, 0, "depth"), crate::Widget::knob(0, 0, "width")]),
            "`width` (Knob): overlaps `depth`",
        ),
        (
            with!(&[crate::Widget::knob(0, 0, "depth"), crate::Widget::knob(0, 0, "level")]),
            "`level` (Knob): overlaps `depth`",
        ),
        (
            with!(&[crate::Widget::knob(0, 0, "depth"), crate::Widget::knob(0, 0, "spread")]),
            "`spread` (Knob): overlaps `depth`",
        ),
        (
            with!(&[
                crate::Widget::knob(0, 0, "depth"),
                crate::Widget::light(0, 0, "busy").shown_when("mode", &[1])
            ]),
            "`busy` (Light): overlaps `depth`",
        ),
        (
            with!(&[crate::Widget::knob(0, 0, "depth"), crate::Widget::light(0, 0, "busy")]),
            "`busy` (Light): overlaps `depth`",
        ),
    ];
    for (result, expected) in refused {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}

/// A module that declares a role it does not fit is refused, naming the
/// parameter (FR-SDK-08, sub-patches.md Roles). One that fits registers
/// its role too.
#[test]
fn refuses_a_role_declaration_missing_a_parameter() {
    static NO_CUTOFF: ModuleDescriptor = ModuleDescriptor {
        id: "test.nocutoff",
        version: 1,
        name: "No cutoff",
        category: "Test",
        family: crate::Family::FiltersAndEffects,
        description: "",
        inputs: &[port("in", crate::SignalType::Audio)],
        outputs: &[port("out", crate::SignalType::Audio)],
        params: &[param("resonance", 0.0, 1.0, 0.2, "")],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[crate::FillsRole::of(&crate::roles::FILTER)],
    };
    static FITS: ModuleDescriptor = ModuleDescriptor {
        id: "test.fits",
        version: 1,
        name: "Fits",
        category: "Test",
        family: crate::Family::FiltersAndEffects,
        description: "",
        inputs: &[port("in", crate::SignalType::Audio)],
        outputs: &[port("low", crate::SignalType::Audio)],
        params: &[param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz")],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[crate::FillsRole {
            outputs: &[("out", "low")],
            ..crate::FillsRole::of(&crate::roles::FILTER)
        }],
    };
    let mut registry = Registry::new();
    let error = registry.register(&NO_CUTOFF).unwrap_err().to_string();
    assert!(
        error.contains("role core.role.filter@1 needs parameter `cutoff`; the module has none"),
        "{error}"
    );
    assert!(
        registry.role("core.role.filter").is_none(),
        "a refused module registers no role"
    );
    registry.register(&FITS).unwrap();
    assert_eq!(registry.role("core.role.filter").map(|r| r.name), Some("Filter"));
    assert_eq!(
        registry.resolve_role("core.role.filter@1").unwrap().id,
        "core.role.filter"
    );
    assert!(matches!(
        registry.resolve_role("core.role.filter@2"),
        Err(KudelmaError::UnsupportedRoleVersion { supported: 1, .. })
    ));
    assert!(matches!(
        registry.resolve_role("core.role.other@1"),
        Err(KudelmaError::UnknownRole(_))
    ));
    assert_eq!(registry.parts_of("core.role.filter").len(), 1);
    assert_eq!(registry.roles().count(), 1);
}

/// An internal module is registered and resolved like any other, but the
/// browser's list leaves it out.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks the registry's and the descriptor's own lookups (ADR-0080)"
)]
fn internal_modules_are_not_browsable() {
    static HIDDEN: ModuleDescriptor = ModuleDescriptor {
        id: "test.hidden",
        version: 1,
        name: "Hidden",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[port("in", crate::SignalType::Audio)],
        outputs: &[port("out", crate::SignalType::Audio)],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    let mut registry = Registry::new();
    registry.register_internal(&HIDDEN).unwrap();
    assert!(registry.is_internal("test.hidden"));
    assert!(registry.resolve("test.hidden@1").is_ok());
    assert_eq!(registry.browsable().count(), 0);
    assert_eq!(registry.iter().count(), 1);
}

/// A module refused for a duplicate id leaves no role behind.
#[test]
fn a_refused_duplicate_registers_no_role() {
    static FIRST: ModuleDescriptor = ModuleDescriptor {
        id: "test.dup",
        version: 1,
        name: "First",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[port("in", crate::SignalType::Audio)],
        outputs: &[port("out", crate::SignalType::Audio)],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    static SECOND: ModuleDescriptor = ModuleDescriptor {
        id: "test.dup",
        version: 1,
        name: "Second",
        category: "Test",
        family: crate::Family::Modulation,
        description: "",
        inputs: &[],
        outputs: &[port("out", crate::SignalType::Modulation)],
        params: &[],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[crate::FillsRole::of(&crate::roles::MODULATOR)],
    };
    let mut registry = Registry::new();
    registry.register(&FIRST).unwrap();
    assert!(registry.register(&SECOND).is_err());
    assert!(registry.role("core.role.modulator").is_none());
}

/// Two different role descriptors with one id in one module's list are
/// refused before either is registered.
#[test]
fn two_roles_with_one_id_in_one_descriptor_are_refused() {
    static OTHER_FILTER: crate::RoleDescriptor = crate::RoleDescriptor {
        id: "core.role.filter",
        version: 1,
        name: "Other filter",
        description: "",
        inputs: &[],
        outputs: &[],
        params: &[],
        thru: false,
    };
    static TWICE: ModuleDescriptor = ModuleDescriptor {
        id: "test.twice",
        version: 1,
        name: "Twice",
        category: "Test",
        family: crate::Family::FiltersAndEffects,
        description: "",
        inputs: &[port("in", crate::SignalType::Audio)],
        outputs: &[port("out", crate::SignalType::Audio)],
        params: &[param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz")],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[
            crate::FillsRole::of(&crate::roles::FILTER),
            crate::FillsRole::of(&OTHER_FILTER),
        ],
    };
    let mut registry = Registry::new();
    let error = registry.register(&TWICE).unwrap_err().to_string();
    assert!(error.contains("registered twice under one id"), "{error}");
    assert!(registry.role("core.role.filter").is_none());
}

/// A DSP module descriptor with these data slots, for the checks below.
fn with_data(data: &'static [crate::DataSlotSpec]) -> &'static ModuleDescriptor {
    Box::leak(Box::new(ModuleDescriptor {
        id: "test.data",
        version: 1,
        name: "Data",
        category: "Test",
        family: crate::Family::Sources,
        description: "A test module with data.",
        inputs: &[],
        outputs: &[],
        params: &[],
        role: crate::graph::UNKNOWN_DESCRIPTOR.role,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data,
        roles: &[],
    }))
}

/// A buffer slot with these limits.
const fn buffer(
    name: &'static str,
    channels: usize,
    max_seconds: f32,
    frame_length: Option<u32>,
) -> crate::DataSlotSpec {
    crate::DataSlotSpec {
        name,
        label: "Slot",
        description: "A test slot.",
        kind: crate::DataKind::Buffer(crate::BufferSpec {
            channels,
            max_seconds,
            frame_length,
            wavetable: false,
            files: true,
        }),
        saved: true,
        default: crate::DataDefault::Empty,
        shown_when: None,
    }
}

/// The reason a registration is refused, or `None` when it is accepted.
fn refused(data: &'static [crate::DataSlotSpec]) -> Option<String> {
    match Registry::new().register(with_data(data)) {
        Ok(()) => None,
        Err(KudelmaError::InvalidDescriptor { reason, .. }) => Some(reason),
        Err(other) => panic!("unexpected error: {other}"),
    }
}

/// Data slots are found by name, and two of a module's slots never share
/// one (module-data.md, Data slots).
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "edge: checks the registry's and the descriptor's own lookups (ADR-0080)"
)]
fn data_slots_have_unique_names() {
    static OK: &[crate::DataSlotSpec] = &[buffer("a", 1, 1.0, None), buffer("b", 2, 1800.0, Some(2048))];
    assert_eq!(refused(OK), None);
    assert_eq!(with_data(OK).data_index("b"), Some(1));
    assert_eq!(with_data(OK).data_index("c"), None);
    static TWICE: &[crate::DataSlotSpec] = &[buffer("a", 1, 1.0, None), buffer("a", 1, 1.0, None)];
    assert_eq!(refused(TWICE).as_deref(), Some("data slot `a` is declared twice"));
}

/// A slot's name is a plain ID, since it is in patch files and file names.
#[test]
fn a_data_slots_name_is_a_plain_id() {
    static PLAIN: &[crate::DataSlotSpec] = &[buffer("wave_table2", 1, 1.0, None)];
    assert_eq!(refused(PLAIN), None);
    static BLANK: &[crate::DataSlotSpec] = &[buffer(" ", 1, 1.0, None)];
    assert_eq!(refused(BLANK).as_deref(), Some("a data slot needs a name"));
    static PATH: &[crate::DataSlotSpec] = &[buffer("my/slot", 1, 1.0, None)];
    static LINE: &[crate::DataSlotSpec] = &[buffer("slot\n", 1, 1.0, None)];
    static CASE: &[crate::DataSlotSpec] = &[buffer("Slot", 1, 1.0, None)];
    static WIDE: &[crate::DataSlotSpec] = &[buffer("ääni", 1, 1.0, None)];
    for refused_name in [PATH, LINE, CASE, WIDE] {
        assert_eq!(
            refused(refused_name).as_deref(),
            Some("a data slot's name holds only lowercase letters, digits, and _")
        );
    }
}

/// Limits that make no sense are refused, whatever the kind.
#[test]
fn data_slots_need_sensible_limits() {
    static NO_NAME: &[crate::DataSlotSpec] = &[buffer(" ", 1, 1.0, None)];
    static THREE_CHANNELS: &[crate::DataSlotSpec] = &[buffer("a", 3, 1.0, None)];
    static NO_LENGTH: &[crate::DataSlotSpec] = &[buffer("a", 1, 0.0, None)];
    static NAN: &[crate::DataSlotSpec] = &[buffer("a", 1, f32::NAN, None)];
    static TOO_LONG: &[crate::DataSlotSpec] = &[buffer("a", 1, 1800.1, None)];
    static FRAME: &[crate::DataSlotSpec] = &[buffer("a", 1, 1.0, Some(1))];
    for bad in [NO_NAME, THREE_CHANNELS, NO_LENGTH, NAN, TOO_LONG, FRAME] {
        assert!(refused(bad).is_some(), "{bad:?}");
    }
    static MANY: &[crate::DataSlotSpec] = &[buffer("a", 1, 1.0, None); 9];
    assert_eq!(refused(MANY).as_deref(), Some("too many data slots"));
}

/// A slot of `kind` that starts as `default`.
const fn slot_of(kind: crate::DataKind, default: crate::DataDefault) -> crate::DataSlotSpec {
    crate::DataSlotSpec {
        kind,
        default,
        ..buffer("a", 1, 1.0, None)
    }
}

/// A curve slot's options are checked, and its default must fit them.
#[test]
fn curve_slots_need_sensible_limits() {
    use crate::{CurveMarker, CurvePoint, CurveSpec, DataDefault, DataKind};
    const fn curve(wrap: bool, markers: &'static [CurveMarker]) -> DataKind {
        DataKind::Curve(CurveSpec {
            wrap,
            odd: false,
            markers,
        })
    }
    static UP: &[CurvePoint] = &[CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.0)];
    static FLAT: &[CurvePoint] = &[CurvePoint::new(0.0, 0.5), CurvePoint::new(1.0, 0.5)];
    static OUTSIDE: &[CurvePoint] = &[CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.5)];
    static ONE: &[CurvePoint] = &[CurvePoint::new(0.0, 0.0)];
    static OK: &[crate::DataSlotSpec] = &[slot_of(
        curve(
            true,
            &[CurveMarker::new("hold", "Hold"), CurveMarker::new("end", "End")],
        ),
        DataDefault::Curve(FLAT),
    )];
    assert_eq!(refused(OK), None);
    static MARKERS: &[crate::DataSlotSpec] = &[slot_of(
        curve(false, &[CurveMarker::new("m", "M"); 9]),
        DataDefault::Empty,
    )];
    assert_eq!(refused(MARKERS).as_deref(), Some("a curve slot has at most 8 markers"));
    static TWICE: &[crate::DataSlotSpec] = &[slot_of(
        curve(false, &[CurveMarker::new("a", "A"), CurveMarker::new("a", "A")]),
        DataDefault::Empty,
    )];
    static BLANK: &[crate::DataSlotSpec] = &[slot_of(
        curve(false, &[CurveMarker::new(" ", "Blank")]),
        DataDefault::Empty,
    )];
    for bad in [TWICE, BLANK] {
        let reason = refused(bad);
        assert_eq!(
            reason.as_deref(),
            Some("each marker of a curve slot needs a name of its own")
        );
    }
    static UNLABELLED: &[crate::DataSlotSpec] = &[slot_of(
        curve(false, &[CurveMarker::new("hold", " ")]),
        DataDefault::Empty,
    )];
    assert_eq!(
        refused(UNLABELLED).as_deref(),
        Some("each marker of a curve slot needs a label")
    );
    static NOT_WRAPPED: &[crate::DataSlotSpec] = &[slot_of(curve(true, &[]), DataDefault::Curve(UP))];
    // The straight line does not end where it starts.
    static STRAIGHT: &[crate::DataSlotSpec] = &[slot_of(curve(true, &[]), DataDefault::Empty)];
    static PAST: &[crate::DataSlotSpec] = &[slot_of(curve(false, &[]), DataDefault::Curve(OUTSIDE))];
    static SHORT: &[crate::DataSlotSpec] = &[slot_of(curve(false, &[]), DataDefault::Curve(ONE))];
    static GATES: &[crate::DataSlotSpec] = &[slot_of(curve(false, &[]), DataDefault::Gates(&[&[0]]))];
    static AUDIO: &[crate::DataSlotSpec] = &[slot_of(buffer("a", 1, 1.0, None).kind, DataDefault::Curve(FLAT))];
    // A default's markers must be the slot's, on points the curve has.
    static MARKED: &[crate::DataSlotSpec] = &[slot_of(
        curve(false, &[CurveMarker::new("hold", "Hold")]),
        DataDefault::MarkedCurve(UP, &[("hold", 1)]),
    )];
    assert_eq!(refused(MARKED), None);
    static UNDECLARED: &[crate::DataSlotSpec] = &[slot_of(
        curve(false, &[CurveMarker::new("hold", "Hold")]),
        DataDefault::MarkedCurve(UP, &[("loop", 1)]),
    )];
    static PAST_POINTS: &[crate::DataSlotSpec] = &[slot_of(
        curve(false, &[CurveMarker::new("hold", "Hold")]),
        DataDefault::MarkedCurve(UP, &[("hold", 2)]),
    )];
    for bad in [
        NOT_WRAPPED,
        STRAIGHT,
        PAST,
        SHORT,
        GATES,
        AUDIO,
        UNDECLARED,
        PAST_POINTS,
    ] {
        assert_eq!(
            refused(bad).as_deref(),
            Some("a data slot's default must fit the slot"),
            "{bad:?}"
        );
    }
}

/// A pattern slot has 1 to 8 lanes of 1 to 64 steps, and its default has room
/// in them.
#[test]
fn pattern_slots_need_sensible_limits() {
    use crate::{DataDefault, DataKind, LaneKind, PatternSpec};
    const fn pattern(lanes: &'static [LaneKind], steps: usize) -> DataKind {
        DataKind::Pattern(PatternSpec {
            lanes,
            steps,
            attributes: false,
        })
    }
    static OK: &[crate::DataSlotSpec] = &[slot_of(
        pattern(&[LaneKind::Gates, LaneKind::Both], 4),
        DataDefault::Gates(&[&[0, 3], &[1]]),
    )];
    assert_eq!(refused(OK), None);
    static NO_LANE: &[crate::DataSlotSpec] = &[slot_of(pattern(&[], 4), DataDefault::Empty)];
    static LANES: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates; 9], 4), DataDefault::Empty)];
    static NO_STEP: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates], 0), DataDefault::Empty)];
    static STEPS: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates], 65), DataDefault::Empty)];
    for (bad, reason) in [
        (NO_LANE, "a pattern slot has 1 to 8 lanes"),
        (LANES, "a pattern slot has 1 to 8 lanes"),
        (NO_STEP, "a pattern slot has 1 to 64 steps"),
        (STEPS, "a pattern slot has 1 to 64 steps"),
    ] {
        assert_eq!(refused(bad).as_deref(), Some(reason));
    }
    static PAST: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Gates], 4), DataDefault::Gates(&[&[4]]))];
    static HUGE: &[crate::DataSlotSpec] = &[slot_of(
        pattern(&[LaneKind::Gates], 4),
        DataDefault::Gates(&[&[usize::MAX]]),
    )];
    static LANE: &[crate::DataSlotSpec] = &[slot_of(
        pattern(&[LaneKind::Gates], 4),
        DataDefault::Gates(&[&[], &[0]]),
    )];
    static VALUES: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Values], 4), DataDefault::Gates(&[&[0]]))];
    static CHORDS: &[crate::DataSlotSpec] = &[slot_of(pattern(&[LaneKind::Chords], 4), DataDefault::Gates(&[&[0]]))];
    for bad in [PAST, HUGE, LANE, VALUES, CHORDS] {
        assert_eq!(
            refused(bad).as_deref(),
            Some("a data slot's default must fit the slot"),
            "{bad:?}"
        );
    }
}

/// Only a module with an instance can read data.
#[test]
fn only_dsp_modules_have_data_slots() {
    static SLOT: &[crate::DataSlotSpec] = &[buffer("a", 1, 1.0, None)];
    static DELAY: ModuleDescriptor = ModuleDescriptor {
        id: "test.delay-data",
        version: 1,
        name: "Delay",
        category: "Test",
        family: crate::Family::Sources,
        description: "A test delay with data.",
        inputs: &[port("in", crate::SignalType::Audio)],
        outputs: &[port("out", crate::SignalType::Audio)],
        params: &[],
        role: ModuleRole::UnitDelay,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: SLOT,
        roles: &[],
    };
    let error = Registry::new().register(&DELAY).unwrap_err();
    assert!(
        error.to_string().contains("only DSP modules can have data slots"),
        "{error}"
    );
}

/// A module of `role`, which the engine runs itself, with the ports that
/// role needs and these parameters and display values.
fn engine_run(
    role: ModuleRole,
    params: &'static [crate::ParamSpec],
    displays: &'static [crate::DisplaySpec],
) -> &'static ModuleDescriptor {
    let (inputs, outputs): (&'static [crate::PortSpec], &'static [crate::PortSpec]) = match role {
        ModuleRole::AudioOutput => {
            static STEREO_IN: [crate::PortSpec; 1] = [crate::PortSpec {
                channels: Channels::Stereo,
                ..port("in", crate::SignalType::Audio)
            }];
            (&STEREO_IN, &[])
        }
        _ => {
            static IN: [crate::PortSpec; 1] = [port("in", crate::SignalType::Audio)];
            static OUT: [crate::PortSpec; 1] = [port("out", crate::SignalType::Audio)];
            (&IN, &OUT)
        }
    };
    Box::leak(Box::new(ModuleDescriptor {
        id: "test.engine-run",
        version: 1,
        name: "Engine Run",
        category: "Test",
        family: crate::Family::Interface,
        description: "A test module the engine runs itself.",
        inputs,
        outputs,
        params,
        role,
        panel: crate::Panel::EMPTY,
        displays,
        data: &[],
        roles: &[],
    }))
}

/// The unit delay and the audio output have no instance, so nothing would
/// read a parameter or fill a display value: the registry refuses either
/// on both roles, and takes both roles bare.
#[test]
fn engine_run_roles_take_no_parameters_or_display_values() {
    static GAIN: [crate::ParamSpec; 1] = [param("gain", 0.0, 1.0, 1.0, "")];
    static LEVEL: [crate::DisplaySpec; 1] = [display("level")];
    for role in [ModuleRole::UnitDelay, ModuleRole::AudioOutput] {
        assert!(Registry::new().register(engine_run(role, &[], &[])).is_ok());
        for (params, displays) in [(&GAIN[..], &[][..]), (&[][..], &LEVEL[..])] {
            let text = Registry::new()
                .register(engine_run(role, params, displays))
                .unwrap_err()
                .to_string();
            assert!(
                text.contains("takes no parameters and shows no display values"),
                "{text}"
            );
        }
    }
}

/// A slot's longest length follows the sample rate, and a table holds 256
/// whole frames at any rate.
#[test]
fn a_buffer_slot_says_how_many_frames_it_holds() {
    let spec = |max_seconds, frame_length| crate::BufferSpec {
        channels: 1,
        max_seconds,
        frame_length,
        wavetable: false,
        files: true,
    };
    assert_eq!(spec(1.5, None).max_frames(48_000.0), 72_000);
    assert_eq!(spec(1.5, Some(2048)).max_frames(48_000.0), 256 * 2048);
    assert_eq!(spec(1.5, Some(2048)).max_frames(44_100.0), 256 * 2048);
}

/// What a mode says an unplugged input plays (ADR-0066): an input the
/// module has, a parameter with choice names, one entry per choice name,
/// unused names the module has, each only an input or only a parameter,
/// and one parameter per input.
/// `unplugged_text` follows the choice, and the input's default where the
/// entry is empty; `cabled_text` and `cable_unused_text` say what a cable
/// does.
#[test]
fn checks_and_reads_what_an_unplugged_input_plays() {
    macro_rules! with {
        ($params:expr) => {{
            static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
                id: "test.unplugged",
                version: 1,
                name: "Unplugged",
                category: "Test",
                family: crate::Family::Interface,
                description: "",
                inputs: &[
                    port("phase", crate::SignalType::Phase).with_default(crate::PortDefault::BarPhase),
                    port("clock", crate::SignalType::Gate),
                ],
                outputs: &[],
                params: $params,
                role: ModuleRole::Dsp(|_| unreachable!("never created")),
                panel: crate::Panel::EMPTY,
                displays: &[],
                data: &[],
                roles: &[],
            };
            (
                &DESCRIPTOR,
                Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string()),
            )
        }};
    }
    const MODE: crate::ParamSpec = param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["A", "B"]);
    let (descriptor, result) = with!(&[
        MODE.unplugged("phase", &["", "runs at its own rate"], &["clock", "rate"]),
        param("rate", 0.0, 1.0, 0.0, ""),
        param("depth", 0.0, 1.0, 0.0, ""),
    ]);
    assert_eq!(result, Ok(()));
    assert_eq!(descriptor.unplugged_text(0, &[0.0]), "reads bar phase");
    assert_eq!(descriptor.unplugged_text(0, &[1.0]), "runs at its own rate");
    assert_eq!(
        descriptor.unplugged_text(0, &[]),
        "reads bar phase",
        "the default choice"
    );
    assert_eq!(
        descriptor.unplugged_text(0, &[7.0]),
        "runs at its own rate",
        "a value past the last choice is the last choice"
    );
    assert_eq!(descriptor.unplugged_text(2, &[1.0]), "", "no such input");
    assert_eq!(descriptor.cabled_text(0), Some("drives the module in every mode"));
    assert_eq!(descriptor.cabled_text(1), None, "no mode reads the clock");
    let unused = "Not used while a phase cable is connected";
    for name in ["mode", "rate", "clock"] {
        assert_eq!(
            descriptor.cable_unused_text(name, |i| i == 0).as_deref(),
            Some(unused),
            "{name}"
        );
        assert_eq!(descriptor.cable_unused_text(name, |_| false), None, "{name}, unplugged");
    }
    assert_eq!(descriptor.cable_unused_text("depth", |_| true), None, "not listed");
    let refused = [
        (with!(&[MODE.unplugged("nope", &["", "x"], &[])]).1, "no such input"),
        (
            with!(&[MODE.unplugged("phase", &["x"], &[])]).1,
            "one entry for each choice",
        ),
        (
            with!(&[param("plain", 0.0, 1.0, 0.0, "").unplugged("phase", &[], &[])]).1,
            "no choice names needs one entry",
        ),
        (
            with!(&[param("plain", 0.0, 1.0, 0.0, "").sets_unplugged("phase", &[" "], "x", &[])]).1,
            "no choice names needs one entry, not empty",
        ),
        (
            with!(&[param("plain", 0.0, 1.0, 0.0, "").sets_unplugged("phase", &["x", "y"], "x", &[])]).1,
            "no choice names needs one entry",
        ),
        (
            with!(&[param("plain", 0.0, 1.0, 0.0, "").sets_unplugged("phase", &["x"], "", &[])]).1,
            "needs words for what a cable does",
        ),
        (
            with!(&[MODE.sets_unplugged("phase", &["x"], "y", &[])]).1,
            "needs one entry for each choice name",
        ),
        (
            with!(&[MODE.unplugged("phase", &["", "x"], &["nope"])]).1,
            "no input or parameter `nope`",
        ),
        (
            with!(&[
                MODE.unplugged("phase", &["", "x"], &["clock"]),
                param("clock", 0.0, 1.0, 0.0, "")
            ])
            .1,
            "`clock` is both an input and a parameter",
        ),
        (
            with!(&[
                MODE.unplugged("phase", &["", "x"], &[]),
                param("other", 0.0, 1.0, 0.0, "")
                    .integer()
                    .choices(&["A", "B"])
                    .unplugged("phase", &["", "y"], &[])
            ])
            .1,
            "another parameter already says",
        ),
    ];
    for (result, expected) in refused {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}

/// A parameter with no choices that sets an input's unplugged source
/// (ADR-0078): its one entry is read at every value, a cable says the
/// parameter's own words, and the parameter and each unused name it lists
/// read "Not used" while the input has a cable.
#[test]
fn a_source_parameter_says_what_an_unplugged_input_plays() {
    static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
        id: "test.source",
        version: 1,
        name: "Source",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[
            port("in", crate::SignalType::Audio),
            port("mod", crate::SignalType::Audio),
        ],
        outputs: &[],
        params: &[
            param("frequency", 0.1, 20_000.0, 100.0, "Hz")
                .logarithmic()
                .sets_unplugged("mod", &["plays its own sine"], "replaces the own sine", &["shape"]),
            param("shape", 0.0, 1.0, 0.0, ""),
            param("mix", 0.0, 1.0, 1.0, ""),
        ],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    assert_eq!(
        Registry::new().register(&DESCRIPTOR).map_err(|error| error.to_string()),
        Ok(())
    );
    for values in [&[][..], &[0.1], &[440.0], &[20_000.0]] {
        assert_eq!(DESCRIPTOR.unplugged_text(1, values), "plays its own sine", "{values:?}");
    }
    assert_eq!(DESCRIPTOR.unplugged_text(0, &[]), "reads 0", "the input's own default");
    assert_eq!(DESCRIPTOR.cabled_text(1), Some("replaces the own sine"));
    assert_eq!(DESCRIPTOR.cabled_text(0), None);
    for name in ["frequency", "shape"] {
        assert_eq!(
            DESCRIPTOR.cable_unused_text(name, |i| i == 1).as_deref(),
            Some("Not used while a mod cable is connected"),
            "{name}"
        );
        assert_eq!(DESCRIPTOR.cable_unused_text(name, |_| false), None, "{name}, unplugged");
    }
    assert_eq!(DESCRIPTOR.cable_unused_text("mix", |_| true), None, "not listed");
}

/// A wavetable slot of `channels` with `frame_length`, and `default`.
const fn wavetable(channels: usize, frame_length: Option<u32>, default: crate::DataDefault) -> crate::DataSlotSpec {
    crate::DataSlotSpec {
        name: "table",
        label: "Table",
        description: "A test wavetable.",
        kind: crate::DataKind::Buffer(crate::BufferSpec {
            channels,
            max_seconds: 1.0,
            frame_length,
            wavetable: true,
            files: true,
        }),
        saved: true,
        default,
        shown_when: None,
    }
}

/// Criterion "The registry" (wavetables.md): a built-in default needs the
/// `wavetable` option, and the option needs a mono slot with a frame length of
/// 256, 512, 1,024, 2,048, or 4,096. A slot of no files needs the option too
/// (module-data.md, Built-in tables only).
#[test]
fn the_registry_checks_the_wavetable_option() {
    use crate::{Builtin, DataDefault};
    static BASIC: &[crate::DataSlotSpec] = &[wavetable(1, Some(2_048), DataDefault::Builtin(Builtin::Basic))];
    static EMPTY: &[crate::DataSlotSpec] = &[wavetable(1, Some(256), DataDefault::Empty)];
    static LONGEST: &[crate::DataSlotSpec] = &[wavetable(1, Some(4_096), DataDefault::Builtin(Builtin::PulseWidth))];
    for accepted in [BASIC, EMPTY, LONGEST] {
        assert_eq!(refused(accepted), None);
    }
    static NOT_A_TABLE: &[crate::DataSlotSpec] = &[crate::DataSlotSpec {
        default: DataDefault::Builtin(Builtin::Harmonics),
        ..buffer("a", 1, 1.0, Some(2_048))
    }];
    assert_eq!(
        refused(NOT_A_TABLE).as_deref(),
        Some("a built-in table is the default only of a wavetable slot")
    );
    static STEREO: &[crate::DataSlotSpec] = &[wavetable(2, Some(2_048), DataDefault::Empty)];
    assert_eq!(refused(STEREO).as_deref(), Some("a wavetable slot is mono"));
    static NO_FRAMES: &[crate::DataSlotSpec] = &[wavetable(1, None, DataDefault::Empty)];
    static ODD: &[crate::DataSlotSpec] = &[wavetable(1, Some(300), DataDefault::Empty)];
    static LONG: &[crate::DataSlotSpec] = &[wavetable(1, Some(8_192), DataDefault::Empty)];
    for frames in [NO_FRAMES, ODD, LONG] {
        assert_eq!(
            refused(frames).as_deref(),
            Some("a wavetable slot's frame length must be 256, 512, 1024, 2048, or 4096 samples")
        );
    }
    static NO_FILES: &[crate::DataSlotSpec] = &[crate::DataSlotSpec {
        kind: crate::DataKind::Buffer(crate::BufferSpec {
            channels: 1,
            max_seconds: 1.0,
            frame_length: None,
            wavetable: false,
            files: false,
        }),
        ..buffer("a", 1, 1.0, None)
    }];
    assert_eq!(
        refused(NO_FILES).as_deref(),
        Some("a buffer slot without files holds built-in tables, so it needs the wavetable option")
    );
}

/// A wavetable slot holds 256 frames of 4,096 whatever its frame length and
/// rate, and keeps its audio whole, as only the build of its levels cuts it
/// to frames.
#[test]
fn a_wavetable_slot_keeps_its_audio_whole() {
    let table = crate::BufferSpec {
        channels: 1,
        max_seconds: 1.0,
        frame_length: Some(256),
        wavetable: true,
        files: true,
    };
    assert_eq!(table.max_frames(48_000.0), crate::MAX_WAVETABLE_SAMPLES);
    assert_eq!(table.max_frames(44_100.0), 1_048_576);
    assert_eq!(table.kept_frames(3_000, 48_000.0), 3_000);
    assert_eq!(table.kept_frames(2_000_000, 48_000.0), 1_048_576);
    let frames = crate::BufferSpec {
        wavetable: false,
        files: true,
        ..table
    };
    assert_eq!(frames.kept_frames(3_000, 48_000.0), 2_816);
}

/// The registry refuses what a time mapping cannot do (modulation.md,
/// Parameter mapping).
#[test]
fn refuses_impossible_time_parameters() {
    let refused = |result: Result<(), KudelmaError>, text: &str| {
        let error = result.unwrap_err();
        assert!(error.to_string().contains(text), "{error}");
    };
    let whole = with_params!(param("time", 0.0, 2.0, 0.0, "s").integer().time());
    refused(Registry::new().register(whole).map(drop), "whole-number");
    let above = with_params!(param("time", 0.01, 2.0, 0.1, "s").time());
    refused(Registry::new().register(above).map(drop), "minimum of 0");
    let short = with_params!(param("time", 0.0, 0.0005, 0.0, "s").time());
    refused(Registry::new().register(short).map(drop), "floor");
    let at_floor = with_params!(param("time", 0.0, 0.001, 0.0, "s").time());
    refused(Registry::new().register(at_floor).map(drop), "floor");
    let ranged = with_params!(
        param("time", 0.0, 2.0, 0.0, "s")
            .ranges(
                &[crate::ParamRange::new(0.0, 1.0), crate::ParamRange::new(0.0, 2.0)],
                crate::ParamRange::new(0.0, 2.0)
            )
            .time()
    );
    refused(Registry::new().register(ranged).map(drop), "control ranges");
    let short_default = with_params!(param("time", 0.0, 2.0, 0.0005, "s").time());
    refused(Registry::new().register(short_default).map(drop), "default");
    let fine = with_params!(param("time", 0.0, 2.0, 0.0, "s").time());
    assert!(Registry::new().register(fine).is_ok());
    let at_floor = with_params!(param("time", 0.0, 2.0, 0.001, "s").time());
    assert!(Registry::new().register(at_floor).is_ok());
}

/// A module's label needs text and room, stays inside its panel, and
/// never covers a widget; a heading beside a knob is accepted
/// (panel-widgets.md, Label).
#[test]
fn a_panel_label_must_fit() {
    use crate::LabelSpec;
    let beside = with_panel!(6, 3, [Widget::knob(3, 0, "level")], [LabelSpec::new(0, 1, 3, "In 1")]);
    assert_eq!(beside, Ok(()));
    let refused = [
        (
            with_panel!(6, 3, [Widget::knob(3, 0, "level")], [LabelSpec::new(0, 0, 3, " ")]),
            "needs text and room",
        ),
        (
            with_panel!(6, 3, [Widget::knob(3, 0, "level")], [LabelSpec::new(4, 0, 3, "Out")]),
            "outside the panel",
        ),
        (
            with_panel!(6, 3, [Widget::knob(3, 0, "level")], [LabelSpec::new(2, 1, 3, "In")]),
            "overlaps `level`",
        ),
    ];
    for (result, expected) in refused {
        let error = result.expect_err(expected);
        assert!(error.contains(expected), "{error}");
    }
}

/// A port range or value bounds may follow a choice only when the choice is
/// graph-shaping, named, first by default, and has one span for each name;
/// the bounds must lie inside the value's own and hold its default, and
/// a choice with bounds of its own is never followed, so nothing resolves
/// through itself (ADR-0095).
#[test]
fn a_range_follows_only_a_graph_shaping_choice() {
    use crate::{PortRange, SignalType};
    const SPANS: &[(f32, f32)] = &[(0.0, 1.0), (-1.0, 1.0)];
    const CHOICE: crate::ParamSpec = param("range", 0.0, 1.0, 0.0, "")
        .integer()
        .shapes_graph()
        .choices(&["0 to 1", "-1 to 1"]);
    const VALUE: crate::ParamSpec = param("value", -1.0, 1.0, 0.0, "").bounds_per("range", SPANS);
    static GOOD: ModuleDescriptor = ModuleDescriptor {
        id: "test.follows-a-choice",
        version: 1,
        name: "Follows a choice",
        category: "Test",
        family: crate::Family::Interface,
        description: "A test.",
        inputs: &[],
        outputs: &[port("out", SignalType::Modulation).with_range(PortRange::PerChoice {
            param: "range",
            spans: SPANS,
        })],
        params: &[VALUE, CHOICE],
        role: crate::graph::UNKNOWN_DESCRIPTOR.role,
        panel: crate::Panel::EMPTY,
        displays: &[],
        data: &[],
        roles: &[],
    };
    static NO_CHOICE: ModuleDescriptor = ModuleDescriptor {
        id: "test.no-choice",
        params: &[VALUE],
        ..GOOD
    };
    static NOT_GRAPH: ModuleDescriptor = ModuleDescriptor {
        id: "test.not-graph",
        params: &[
            VALUE,
            param("range", 0.0, 1.0, 0.0, "")
                .integer()
                .choices(&["0 to 1", "-1 to 1"]),
        ],
        ..GOOD
    };
    static SECOND_FIRST: ModuleDescriptor = ModuleDescriptor {
        id: "test.second-first",
        params: &[
            VALUE,
            param("range", 0.0, 1.0, 1.0, "")
                .integer()
                .shapes_graph()
                .choices(&["0 to 1", "-1 to 1"]),
        ],
        ..GOOD
    };
    static ONE_SPAN: ModuleDescriptor = ModuleDescriptor {
        id: "test.one-span",
        outputs: &[port("out", SignalType::Modulation).with_range(PortRange::PerChoice {
            param: "range",
            spans: &[(0.0, 1.0)],
        })],
        ..GOOD
    };
    static EMPTY_SPAN: ModuleDescriptor = ModuleDescriptor {
        id: "test.empty-span",
        outputs: &[port("out", SignalType::Modulation).with_range(PortRange::PerChoice {
            param: "range",
            spans: &[(0.0, 1.0), (1.0, 1.0)],
        })],
        ..GOOD
    };
    static OUTSIDE: ModuleDescriptor = ModuleDescriptor {
        id: "test.outside",
        params: &[param("value", 0.0, 1.0, 0.0, "").bounds_per("range", SPANS), CHOICE],
        ..GOOD
    };
    static SELF_BOUNDS: ModuleDescriptor = ModuleDescriptor {
        id: "test.self-bounds",
        params: &[
            VALUE,
            param("range", 0.0, 1.0, 0.0, "")
                .integer()
                .shapes_graph()
                .choices(&["0 to 1", "-1 to 1"])
                .bounds_per("range", &[(0.0, 1.0), (0.0, 1.0)]),
        ],
        ..GOOD
    };
    let mut registry = Registry::new();
    registry.register(&GOOD).unwrap();
    for (descriptor, words) in [
        (&NO_CHOICE, "does not have"),
        (&NOT_GRAPH, "graph-shaping choice"),
        (&SECOND_FIRST, "default is its first"),
        (&ONE_SPAN, "one span for each choice"),
        (&EMPTY_SPAN, "finite, increasing"),
        (&OUTSIDE, "inside its min and max"),
        (&SELF_BOUNDS, "own bounds follow a choice"),
    ] {
        let error = registry.register(descriptor).unwrap_err();
        assert!(error.to_string().contains(words), "{}: {error}", descriptor.id);
    }
}

/// A module has at most one display value for each voice (telemetry.md,
/// Voice values, rule 1).
#[test]
fn refuses_two_voice_values() {
    const fn voices(name: &'static str) -> crate::DisplaySpec {
        crate::DisplaySpec {
            kind: crate::DisplayKind::Voices,
            ..display(name)
        }
    }
    static DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
        id: "test.two_voice_values",
        version: 1,
        name: "Two Voice Values",
        category: "Test",
        family: crate::Family::Interface,
        description: "",
        inputs: &[],
        outputs: &[],
        params: &[],
        role: ModuleRole::Dsp(|_| unreachable!("never created")),
        panel: crate::Panel::EMPTY,
        displays: &[voices("a"), voices("b")],
        data: &[],
        roles: &[],
    };
    let error = Registry::new().register(&DESCRIPTOR).unwrap_err();
    assert!(error.to_string().contains("for each voice"), "{error}");
    static ONE: ModuleDescriptor = ModuleDescriptor {
        id: "test.one_voice_value",
        displays: &[voices("a"), display("b")],
        ..DESCRIPTOR
    };
    Registry::new().register(&ONE).unwrap();
}
