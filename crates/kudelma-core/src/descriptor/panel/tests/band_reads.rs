//! The registry refuses a face's band that reads a trigger or gate, as it
//! refuses a readout of one (telemetry.md, Gate values, rule 5).

use super::*;

/// A level, a gate, and a trigger, for a response curve's band to read.
static BAND_DISPLAYS: [DisplaySpec; 3] = [
    DisplaySpec {
        name: "level",
        label: "Level",
        description: "A level.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    },
    DisplaySpec {
        name: "open",
        label: "Open",
        description: "A gate.",
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
        text: None,
    },
    DisplaySpec {
        name: "hit",
        label: "Hit",
        description: "A trigger.",
        kind: DisplayKind::Trigger,
        range: DisplayRange::UNIT,
        text: None,
    },
];

/// The registry's verdict on `panel`, a response curve whose band reads
/// one of [`BAND_DISPLAYS`], on a filter-like module.
fn reading(panel: &'static [Widget; 3]) -> Result<(), String> {
    ModuleDescriptor {
        panel: Panel::new(8, 7, panel),
        displays: &BAND_DISPLAYS,
        ..NAMED
    }
    .check_panel()
}

/// A band reads the latest value, so a level passes, and a gate or a
/// trigger is refused: reading one would take its latch from the light
/// watcher. Without the check, the subscription quietly drops the band.
#[test]
fn a_band_cannot_read_a_trigger_or_gate() {
    static LEVEL: FaceSpec = FaceSpec {
        reads: &["level"],
        ..FACE
    };
    static GATE: FaceSpec = FaceSpec {
        reads: &["open"],
        ..FACE
    };
    static TRIGGER: FaceSpec = FaceSpec {
        reads: &["hit"],
        ..FACE
    };
    static LEVEL_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &LEVEL),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    static GATE_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &GATE),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    static TRIGGER_PANEL: [Widget; 3] = [
        Widget::face(0, 0, 8, 4, &TRIGGER),
        Widget::knob(0, 4, "cutoff"),
        Widget::knob(3, 4, "gain"),
    ];
    assert_eq!(reading(&LEVEL_PANEL), Ok(()));
    for (name, panel) in [("open", &GATE_PANEL), ("hit", &TRIGGER_PANEL)] {
        let error = reading(panel).unwrap_err();
        assert!(
            error.contains(&format!("reads `{name}`: a band cannot show a trigger or gate")),
            "{error}"
        );
    }
}
