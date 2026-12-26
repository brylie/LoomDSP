//! Registry checks for a bar face that counts steps (module-faces.md,
//! Counting steps), and for a waveform face's row (The Waveform face).

use crate::descriptor::fixtures::*;
use crate::descriptor::*;

/// The step display a count reads, counted from 1.
static STEP: [DisplaySpec; 1] = [DisplaySpec {
    name: "step",
    label: "Step",
    description: "The step now, from 1.",
    kind: DisplayKind::Level,
    range: DisplayRange {
        min: 1.0,
        max: 64.0,
        unit: "",
        format: crate::DisplayFormat::Number { decimals: 0 },
    },
    text: None,
}];

/// A whole-number count from 1, and a free number.
static COUNTS: [ParamSpec; 2] = [param("steps", 1.0, 64.0, 4.0, "").integer(), GAIN];

/// A bar face that counts by `steps` and reads `reads`.
const fn face(reads: &'static [&'static str], steps: &'static str) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Bar,
        handles: &[],
        reads,
        mode: None,
        draws: FaceDraw::Bar(BarDraw::Steps {
            step: "step",
            steps,
            fires: None,
        }),
    }
}

/// Checks a module with this face across a 12 by 4 panel.
fn check(face: &'static FaceSpec) -> Result<(), String> {
    let widgets: &'static [Widget] = Box::leak(Box::new([Widget::face(0, 0, 12, 4, face)]));
    ModuleDescriptor {
        displays: &STEP,
        params: &COUNTS,
        panel: Panel::new(12, 4, widgets),
        ..NAMED
    }
    .check_panel()
}

/// A count that reads its step and counts by a whole number passes; one
/// that does not read its step, or counts by a free number, is refused.
#[test]
fn a_bar_of_steps_reads_its_step_and_counts_by_a_whole_number() {
    static GOOD: FaceSpec = face(&["step"], "steps");
    static BLIND: FaceSpec = face(&[], "steps");
    static FREE: FaceSpec = face(&["step"], "gain");
    assert_eq!(check(&GOOD), Ok(()));
    let error = check(&BLIND).unwrap_err();
    assert!(error.contains("so it must read it"), "{error}");
    let error = check(&FREE).unwrap_err();
    assert!(error.contains("a whole number from 1"), "{error}");
}

/// A waveform face with those `words`, at the left of its row or not.
const fn wave(words: Option<PanelText>, words_left: bool) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Waveform,
        handles: &[],
        reads: &[],
        mode: None,
        draws: FaceDraw::Waveform(WaveformDraw {
            wave: |_, _, _| 0.0,
            handle: |_, _| [0.0, 0.0],
            start: |_| 0.0,
            range: [-1.0, 1.0],
            phase: None,
            out: None,
            notes: None,
            row: |_| true,
            words,
            words_left,
            under: None,
            tick: None,
            note: None,
            place: None,
            said: &[],
            capture: None,
        }),
    }
}

/// A module's own words at the left of the row need the words, and nothing
/// else at the left.
#[test]
fn a_waveforms_row_needs_its_words() {
    static GOOD: FaceSpec = wave(Some(|_| String::new()), true);
    static RIGHT: FaceSpec = wave(Some(|_| String::new()), false);
    static EMPTY: FaceSpec = wave(None, true);
    assert_eq!(check(&GOOD), Ok(()));
    assert_eq!(check(&RIGHT), Ok(()));
    let error = check(&EMPTY).unwrap_err();
    assert!(error.contains("a waveform face's row"), "{error}");
}

/// A waveform's handle may twin a whole number, alone or with a second one
/// (module-faces.md, A whole number's handle).
#[test]
fn a_waveforms_handle_may_step_a_whole_number() {
    static STEPS: FaceSpec = FaceSpec {
        handles: &[Handle::along("steps")],
        ..wave(None, false)
    };
    static BOTH: FaceSpec = FaceSpec {
        handles: &[Handle::both("steps", "gain")],
        ..wave(None, false)
    };
    let check = |face: &'static FaceSpec| {
        let widgets: &'static [Widget] = Box::leak(Box::new([
            Widget::face(0, 0, 12, 4, face),
            Widget::knob(0, 4, "steps"),
            Widget::knob(3, 4, "gain"),
        ]));
        ModuleDescriptor {
            displays: &STEP,
            params: &COUNTS,
            panel: Panel::new(12, 7, widgets),
            ..NAMED
        }
        .check_panel()
    };
    assert_eq!(check(&STEPS), Ok(()));
    assert_eq!(check(&BOTH), Ok(()));
}

/// A count of pulses lets a whole number from 0 through, and its handles
/// are the count and that number: a number from 1 has no first pulse, and
/// a handle on any other parameter has no place on the row.
#[test]
fn a_bar_of_pulses_has_handles_for_its_count_and_the_one_through() {
    static PULSES: [ParamSpec; 3] = [
        param("steps", 1.0, 64.0, 4.0, "").integer(),
        param("offset", 0.0, 63.0, 0.0, "").integer(),
        param("late", 1.0, 64.0, 1.0, "").integer(),
    ];
    /// A face that lets `fires` through, with `handles`.
    const fn pulses(fires: &'static str, handles: &'static [Handle]) -> FaceSpec {
        FaceSpec {
            handles,
            draws: FaceDraw::Bar(BarDraw::Steps {
                step: "step",
                steps: "steps",
                fires: Some(fires),
            }),
            ..face(&["step"], "steps")
        }
    }
    static GOOD: FaceSpec = pulses("offset", &[Handle::along("steps"), Handle::along("offset")]);
    static FROM_ONE: FaceSpec = pulses("late", &[]);
    static ELSEWHERE: FaceSpec = pulses("offset", &[Handle::along("late")]);
    let check = |face: &'static FaceSpec| {
        let widgets: &'static [Widget] = Box::leak(Box::new([
            Widget::face(0, 0, 12, 4, face),
            Widget::number(0, 4, "steps").wide(4),
            Widget::number(4, 4, "offset").wide(4),
            Widget::number(8, 4, "late").wide(4),
        ]));
        ModuleDescriptor {
            displays: &STEP,
            params: &PULSES,
            panel: Panel::new(12, 7, widgets),
            ..NAMED
        }
        .check_panel()
    };
    assert_eq!(check(&GOOD), Ok(()));
    let error = check(&FROM_ONE).unwrap_err();
    assert!(error.contains("a whole number from 0"), "{error}");
    let error = check(&ELSEWHERE).unwrap_err();
    assert!(error.contains("a bar face's handles are its count"), "{error}");
}
