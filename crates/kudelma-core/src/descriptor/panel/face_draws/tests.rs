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
        draws: FaceDraw::Bar(BarDraw::Steps { step: "step", steps }),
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

/// A waveform face with its row for its own words, and those `words`.
const fn wave(words: Option<PanelText>, words_row: bool) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Waveform,
        handles: &[],
        reads: &[],
        mode: None,
        draws: FaceDraw::Waveform(WaveformDraw {
            wave: |_, _| 0.0,
            handle: |_, _| [0.0, 0.0],
            start: |_| 0.0,
            range: [-1.0, 1.0],
            phase: None,
            notes: None,
            words,
            words_row,
            under: None,
            tick: None,
            note: None,
            said: &[],
            capture: None,
        }),
    }
}

/// A row for a module's own words needs the words.
#[test]
fn a_waveforms_row_needs_its_words() {
    static GOOD: FaceSpec = wave(Some(|_| String::new()), true);
    static CORNER: FaceSpec = wave(Some(|_| String::new()), false);
    static EMPTY: FaceSpec = wave(None, true);
    assert_eq!(check(&GOOD), Ok(()));
    assert_eq!(check(&CORNER), Ok(()));
    let error = check(&EMPTY).unwrap_err();
    assert!(error.contains("a waveform face's row"), "{error}");
}

/// A handle on a whole number is refused on every face but a waveform, which
/// has a place for each value, and there it runs along x alone
/// (module-faces.md, A whole number as a handle's twin).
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
    let error = check(&BOTH).unwrap_err();
    assert!(error.contains("not a whole number"), "{error}");
}
