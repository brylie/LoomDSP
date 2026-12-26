use super::*;
use crate::descriptor::fixtures::*;
use crate::{input_index, output_index, param_index};

/// Looked up at compile time, the way modules name their indices.
const NAMED_CUTOFF: usize = param_index!(NAMED, "cutoff");

const NAMED_CUTOFF_IN: usize = input_index!(NAMED, "cutoff");

const NAMED_HIGH_OUT: usize = output_index!(NAMED, "high");

/// Each lookup searches its own list, at compile time and at run time.
#[test]
fn indices_are_found_by_name_in_their_own_list() {
    assert_eq!((NAMED_CUTOFF, NAMED_CUTOFF_IN, NAMED_HIGH_OUT), (1, 1, 1));
    assert_eq!(NAMED.param_index("gain"), Some(0));
    assert_eq!(NAMED.input_index("in"), Some(0));
    assert_eq!(NAMED.output_index("low"), Some(0));
    // `in` is an input, not a parameter or an output.
    assert_eq!(NAMED.param_index("in"), None);
    assert_eq!(NAMED.output_index("in"), None);
}

/// Only the whole name matches: not a prefix, a longer name, or another case.
#[test]
fn only_the_exact_name_matches() {
    for name in ["cut", "cutoffs", "Cutoff", ""] {
        assert_eq!(NAMED.param_index(name), None, "{name:?}");
        assert_eq!(NAMED.input_index(name), None, "{name:?}");
    }
}

/// A range widget's two parameters load with one range: a saved one they agree
/// on that holds both, or else the smallest that does, and no saved value
/// changes (control-ranges.md, Ranges on a range widget).
#[test]
fn a_range_widgets_parameters_load_with_one_range() {
    const R1: ParamRange = ParamRange::new(-1.0, 1.0);
    const R5: ParamRange = ParamRange::new(-5.0, 5.0);
    const R10: ParamRange = ParamRange::new(-10.0, 10.0);
    const OFFERED: &[ParamRange] = &[R1, R5, R10];
    static PARAMS: [ParamSpec; 3] = [
        param("a", -10.0, 10.0, 0.0, "").ranges(OFFERED, R1),
        param("b", -10.0, 10.0, 1.0, "").ranges(OFFERED, R1),
        param("alone", -10.0, 10.0, 1.0, "").ranges(OFFERED, R1),
    ];
    static WIDGETS: [Widget; 1] = [Widget::range(0, 0, "a", "b", "Span")];
    let d = ModuleDescriptor {
        params: &PARAMS,
        panel: Panel::new(6, 2, &WIDGETS),
        ..NAMED
    };
    assert_eq!(d.range_partner(0), Some(1));
    assert_eq!(d.range_partner(1), Some(0));
    assert_eq!(d.range_partner(2), None);

    let load = |index, saved: [Option<ParamRange>; 2], values: [f32; 2]| {
        let at = |spec: &ParamSpec| usize::from(spec.name == "b");
        d.load_range(index, |spec| saved[at(spec)], |spec| values[at(spec)])
    };
    assert_eq!(load(0, [None, None], [0.0, 1.0]), Some((R1, false)), "the default");
    assert_eq!(
        load(0, [None, None], [0.0, 3.0]),
        Some((R5, false)),
        "holds both, no report"
    );
    assert_eq!(
        load(1, [None, None], [0.0, 3.0]),
        Some((R5, false)),
        "the same for both"
    );
    assert_eq!(
        load(0, [Some(R10), Some(R10)], [0.0, 1.0]),
        Some((R10, false)),
        "agreed"
    );
    assert_eq!(
        load(0, [Some(R1), Some(R10)], [0.0, 1.0]),
        Some((R1, true)),
        "they differ"
    );
    assert_eq!(
        load(1, [Some(R1), Some(R10)], [0.0, 1.0]),
        Some((R1, true)),
        "the same for both"
    );
    assert_eq!(
        load(0, [Some(R1), Some(R1)], [0.0, 3.0]),
        Some((R5, true)),
        "does not hold both"
    );
}

/// A voice-count module like Voice assigner: `mode` filtered by `voices`, and
/// `unison` shown only in Oldest and Quietest.
static COUNTED: ModuleDescriptor = ModuleDescriptor {
    id: "test.counted",
    version: 1,
    name: "Counted",
    category: "Test",
    family: crate::Family::Interface,
    description: "",
    inputs: &[],
    outputs: &[],
    params: &[
        param("voices", 1.0, 16.0, 1.0, "").integer(),
        param("mode", 0.0, 3.0, 2.0, "")
            .integer()
            .choices(&["Oldest", "Quietest", "Legato", "Retrigger"])
            .choices_by_count("voices", 2),
        param("unison", 1.0, 4.0, 1.0, "").integer().shown_when("mode", &[0, 1]),
    ],
    role: ModuleRole::UnitDelay,
    panel: Panel::new(
        12,
        4,
        &[
            Widget::number(0, 0, "unison"),
            Widget::light(6, 0, "held").shown_when("mode", &[0, 1]),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};
const COUNTED_MODE: usize = param_index!(COUNTED, "mode");
const COUNTED_UNISON: usize = param_index!(COUNTED, "unison");

/// A control with two conditions, as Repeater's Count: `count` shows in
/// Burst, whatever the time mode, and in Fit, whatever the mode.
static EITHER: ModuleDescriptor = ModuleDescriptor {
    id: "test.either",
    name: "Either",
    params: &[
        param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["Held", "Burst"]),
        param("time_mode", 0.0, 1.0, 0.0, "").integer().choices(&["Set", "Fit"]),
        param("count", 1.0, 8.0, 4.0, "")
            .integer()
            .shown_when("mode", &[1])
            .or_when("time_mode", &[1]),
    ],
    panel: Panel::new(12, 4, &[Widget::number(0, 0, "count")]),
    ..COUNTED
};
/// As [`EITHER`], with a second condition on a choice that is not there.
static BAD_EITHER: ModuleDescriptor = ModuleDescriptor {
    params: &[
        param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["Held", "Burst"]),
        param("time_mode", 0.0, 1.0, 0.0, "").integer().choices(&["Set", "Fit"]),
        param("count", 1.0, 8.0, 4.0, "")
            .integer()
            .shown_when("mode", &[1])
            .or_when("time_mode", &[2]),
    ],
    ..EITHER
};

/// With two conditions, either one shows the control and its widget.
#[test]
fn either_condition_shows_a_control() {
    let count = param_index!(EITHER, "count");
    let widget = &EITHER.panel.widgets[0];
    for (mode, time_mode, shown) in [(0.0, 0.0, false), (1.0, 0.0, true), (0.0, 1.0, true), (1.0, 1.0, true)] {
        let values = [mode, time_mode, 4.0];
        assert_eq!(EITHER.is_shown(count, &values), shown, "{values:?}");
        assert_eq!(EITHER.is_widget_shown(widget, &values), shown, "{values:?}");
    }
}

/// The registry checks the second condition as it checks the first.
#[test]
fn a_second_condition_must_name_choices_that_exist() {
    EITHER.check_panel().unwrap();
    let error = BAD_EITHER.check_panel().unwrap_err();
    assert!(error.contains("`count`: shown when `time_mode`"), "{error}");
}

/// The effective value of a count-filtered choice is the stored one when the
/// count offers it, else the first choice offered there.
#[test]
fn a_count_filtered_choice_acts_with_the_mode_that_plays() {
    // 8 voices, stored Legato: plays Oldest.
    assert_eq!(COUNTED.effective_value(COUNTED_MODE, &[8.0, 2.0, 1.0]), 0.0);
    // 8 voices, stored Quietest: kept.
    assert_eq!(COUNTED.effective_value(COUNTED_MODE, &[8.0, 1.0, 1.0]), 1.0);
    // 1 voice, stored Oldest: plays Legato.
    assert_eq!(COUNTED.effective_value(COUNTED_MODE, &[1.0, 0.0, 1.0]), 2.0);
    // 1 voice, stored Retrigger: kept.
    assert_eq!(COUNTED.effective_value(COUNTED_MODE, &[1.0, 3.0, 1.0]), 3.0);
    // A parameter with no count filter acts with its stored value.
    assert_eq!(COUNTED.effective_value(COUNTED_UNISON, &[8.0, 2.0, 3.0]), 3.0);
}

/// Missing values count as defaults, and an index past the parameters does
/// not panic.
#[test]
fn effective_value_falls_back_on_short_values_and_bad_indices() {
    // No values: 1 voice, default Legato.
    assert_eq!(COUNTED.effective_value(COUNTED_MODE, &[]), 2.0);
    // Only the count: the stored mode is its default, Legato, which falls
    // back to Oldest at 8 voices.
    assert_eq!(COUNTED.effective_value(COUNTED_MODE, &[8.0]), 0.0);
    assert_eq!(COUNTED.effective_value(99, &[8.0, 2.0, 1.0]), 0.0);
    assert!(COUNTED.is_shown(COUNTED_UNISON, &[8.0]));
}

/// A control and a display widget hide by the effective choice, not the
/// stored one, so a control never hides while it still changes the sound.
#[test]
fn hiding_follows_the_effective_choice() {
    let [unison, light] = COUNTED.panel.widgets else {
        panic!("two widgets");
    };
    for (values, shown) in [
        ([8.0, 0.0, 1.0], true),  // 8 voices, Oldest
        ([8.0, 2.0, 1.0], true),  // 8 voices, stored Legato plays Oldest
        ([1.0, 2.0, 1.0], false), // 1 voice, Legato
        ([1.0, 0.0, 1.0], false), // 1 voice, stored Oldest plays Legato
    ] {
        assert_eq!(COUNTED.is_shown(COUNTED_UNISON, &values), shown, "{values:?}");
        assert_eq!(COUNTED.is_widget_shown(unison, &values), shown, "{values:?}");
        assert_eq!(COUNTED.is_widget_shown(light, &values), shown, "{values:?}");
    }
}

/// A count parameter whose default is above one, for the missing-count rule.
static COUNTED_EIGHT: ModuleDescriptor = ModuleDescriptor {
    params: &[
        param("voices", 1.0, 16.0, 8.0, "").integer(),
        param("mode", 0.0, 3.0, 2.0, "")
            .integer()
            .choices(&["Oldest", "Quietest", "Legato", "Retrigger"])
            .choices_by_count("voices", 2),
    ],
    ..COUNTED
};

/// A count missing from the values counts as the count parameter's default,
/// as `effective_value` says of any missing value: at a default of 8 voices,
/// a missing count offers Oldest and Quietest, so a stored Legato plays Oldest.
#[test]
fn a_missing_count_counts_as_its_default() {
    let mode = param_index!(COUNTED_EIGHT, "mode");
    assert_eq!(COUNTED_EIGHT.effective_value(mode, &[]), 0.0);
    assert_eq!(COUNTED.effective_value(COUNTED_MODE, &[]), 2.0);
}

/// A drive that reads in dB by its mode, as Drive's does: +12, +30, and
/// +48 dB at 1, with the middle mode the default.
static BY_MODE: ModuleDescriptor = ModuleDescriptor {
    id: "test.by-mode",
    params: &[
        param("mode", 0.0, 2.0, 1.0, "")
            .integer()
            .choices(&["Gentle", "Middle", "Hard"]),
        param("drive", 0.0, 1.0, 0.4, "").reads_in_db_per("mode", &[12.0, 30.0, 48.0]),
    ],
    panel: Panel::EMPTY,
    ..COUNTED
};
const BY_MODE_MODE: usize = param_index!(BY_MODE, "mode");
const BY_MODE_DRIVE: usize = param_index!(BY_MODE, "drive");

/// A value that reads in dB by a choice takes the span of the choice held,
/// and of the default choice when the values leave it out; typed text reads
/// back in the same span, and the control's spec agrees.
#[test]
fn a_span_by_choice_reads_in_the_choice_held() {
    for (mode, text) in [(0.0, "+5 dB"), (1.0, "+12 dB"), (2.0, "+19 dB")] {
        let spec = BY_MODE.spec_at(BY_MODE_DRIVE, &[mode, 0.4]).unwrap();
        assert_eq!(spec.value_text(0.4), text, "mode {mode}");
        assert_eq!(spec.read_value_text(text), Ok(text_db(text) / spec.db_span().unwrap()));
        let control = BY_MODE.control_spec(BY_MODE_DRIVE, &[mode, 0.4]).unwrap();
        assert_eq!(control.value_text(0.4), text, "mode {mode}, control");
    }
    let defaults = BY_MODE.spec_at(BY_MODE_DRIVE, &[]).unwrap();
    assert_eq!(defaults.range_text(), "0 to 1 (shown as 0 dB to +30 dB)");
    // A choice past the end, as a stale saved value might be, takes the last.
    let past = BY_MODE.spec_at(BY_MODE_DRIVE, &[7.0, 0.4]).unwrap();
    assert_eq!(past.db_span(), Some(48.0));
    // A parameter that reads in no span by choice is as declared.
    assert_eq!(BY_MODE.spec_at(BY_MODE_MODE, &[]), Some(BY_MODE.params[BY_MODE_MODE]));
}

/// The number of dB in a value text such as "+12 dB".
fn text_db(text: &str) -> f32 {
    text.trim_end_matches(" dB").parse().unwrap()
}

/// A measure that takes no values, such as the widest text, sees every
/// choice's span.
#[test]
fn every_span_is_offered_for_a_measure() {
    let drive = BY_MODE.params[BY_MODE_DRIVE];
    let tops: Vec<String> = drive.each_db_span().map(|spec| spec.value_text(1.0)).collect();
    assert_eq!(tops, ["+12 dB", "+30 dB", "+48 dB"]);
    let fixed = drive.with_db_span(36.0);
    assert_eq!(fixed.each_db_span().count(), 1);
}

/// A span by choice that skips `spec_at` stops a debug build, so a test
/// finds every path that formats a value without the module's values.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "resolve it with ModuleDescriptor::spec_at")]
fn an_unresolved_span_by_choice_stops_a_debug_build() {
    let _ = BY_MODE.params[BY_MODE_DRIVE].value_text(0.4);
}

/// The registry refuses a span by choice that names no choice of the same
/// module, or has a span count other than the choice count, and passes
/// Drive's form.
#[test]
fn a_span_by_choice_is_checked() {
    assert_eq!(BY_MODE.check_panel(), Ok(()));
    let check = |drive: ParamSpec| {
        let params: &'static [ParamSpec] = Box::leak(Box::new([BY_MODE.params[BY_MODE_MODE], drive]));
        let descriptor: &'static ModuleDescriptor = Box::leak(Box::new(ModuleDescriptor { params, ..BY_MODE }));
        descriptor.check_panel().unwrap_err()
    };
    let drive = |by: &'static str, spans: &'static [f32]| param("drive", 0.0, 1.0, 0.4, "").reads_in_db_per(by, spans);
    assert!(check(drive("nope", &[12.0, 30.0, 48.0])).contains("not a choice"));
    assert!(check(drive("drive", &[12.0, 30.0, 48.0])).contains("not a choice"));
    assert!(check(drive("mode", &[12.0, 30.0])).contains("2 spans for 3 choices"));
    assert!(check(drive("mode", &[12.0, f32::NAN, 48.0])).contains("finite and above 0"));
    assert!(check(drive("mode", &[])).contains("finite and above 0"));
}

/// A value that reads in dB by a choice names the default choice beside
/// its range at the defaults, as the help pages show it; another value
/// reads its range alone.
#[test]
fn a_span_by_choice_names_its_choice() {
    assert_eq!(
        BY_MODE.range_text_at_defaults(BY_MODE_DRIVE).as_deref(),
        Some("0 to 1 (shown as 0 dB to +30 dB in Middle)")
    );
    let mode = param_index!(BY_MODE, "mode");
    assert_eq!(
        BY_MODE.range_text_at_defaults(mode),
        Some(BY_MODE.params[mode].range_text())
    );
    assert_eq!(BY_MODE.range_text_at_defaults(BY_MODE.params.len()), None);
}

/// The default frame length of a loaded file: One cycle below 2,048 samples,
/// and for a file that is not whole frames of 2,048 up to 65,536 samples;
/// 2,048 otherwise (`docs/design/wavetables.md`, Frame length).
#[test]
fn a_loaded_file_takes_the_default_frame_length() {
    assert_eq!(wavetable_default_length(600), 600);
    assert_eq!(wavetable_default_length(1_500), 1_500);
    assert_eq!(wavetable_default_length(3_000), 3_000);
    assert_eq!(wavetable_default_length(2_048), 2_048);
    assert_eq!(wavetable_default_length(64 * 1_024), 2_048);
    assert_eq!(wavetable_default_length(65_536 + 1), 2_048);
    assert_eq!(wavetable_default_length(256 * 4_096), 2_048);
}

/// A stated length is one of the five, or the whole file from 2 to 65,536
/// samples, and never longer than the file (`docs/design/wavetables.md`, In
/// the patch file).
#[test]
fn a_stated_frame_length_is_read_only_when_it_holds() {
    for good in [256, 512, 1_024, 2_048, 3_000] {
        assert_eq!(wavetable_length_problem(3_000, good), None, "{good}");
    }
    for bad in [0, 1, 300, 2_999, 8_192] {
        assert!(wavetable_length_problem(3_000, bad).is_some(), "{bad}");
    }
    assert_eq!(
        wavetable_length_problem(3_000, 4_096),
        Some("the audio is shorter than one frame")
    );
    assert_eq!(wavetable_length_problem(2, 2), None);
    assert!(wavetable_length_problem(1, 1).is_some());
    assert!(wavetable_length_problem(65_537, 65_537).is_some());
}

/// The levels take 11.06 frames of 2,048 for each frame of 2,048, and 12.06
/// for any other length, for the whole frames played, up to 256
/// (`docs/design/wavetables.md`, rule 26).
#[test]
fn the_levels_count_for_the_frames_played() {
    let mb = |samples: usize| (samples * 4) as f64 / 1e6;
    let full = wavetable_level_samples(256 * 2_048, 2_048);
    assert!((mb(full) - 23.2).abs() < 0.05, "{}", mb(full));
    let narrow = wavetable_level_samples(256 * 1_024, 1_024);
    assert!((mb(narrow) - 25.3).abs() < 0.05, "{}", mb(narrow));
    assert_eq!(wavetable_frames(256 * 4_096, 2_048), 256, "at most 256 frames");
    assert_eq!(wavetable_frames(3_000, 256), 11);
    assert_eq!(
        wavetable_level_samples(600, 600),
        kudelma_dsp::wavetable::levels::ALL_SAMPLES
    );
}

/// The Frame length list offers One cycle and each length that holds a frame
/// and is not the whole file (`docs/design/wavetables.md`, the defaults and
/// the list).
#[test]
fn the_frame_length_list_offers_what_holds_a_frame() {
    use crate::wavetable_length_choices as choices;
    assert_eq!(choices(1_500), [1_500, 256, 512, 1_024]);
    assert_eq!(choices(1_024), [1_024, 256, 512]);
    assert_eq!(choices(2_048), [2_048, 256, 512, 1_024]);
    assert_eq!(choices(64 * 1_024), [65_536, 256, 512, 1_024, 2_048, 4_096]);
    assert_eq!(choices(65_537), [256, 512, 1_024, 2_048, 4_096]);
    assert_eq!(choices(3), [3]);
    assert!(choices(1).is_empty());
}

/// [`COUNTED`] with a slot that shows in Oldest and Quietest, as `unison`
/// does, and a slot that always shows.
static COUNTED_SLOTS: ModuleDescriptor = ModuleDescriptor {
    id: "test.counted_slots",
    data: &[
        crate::DataSlotSpec {
            name: "notes",
            label: "Notes",
            description: "A test slot.",
            kind: crate::DataKind::Notes,
            saved: true,
            default: crate::DataDefault::Empty,
            shown_when: None,
        }
        .shown_when("mode", &[0, 1]),
        crate::DataSlotSpec {
            name: "always",
            label: "Always",
            description: "A test slot.",
            kind: crate::DataKind::Notes,
            saved: true,
            default: crate::DataDefault::Empty,
            shown_when: None,
        },
    ],
    ..COUNTED
};

/// A slot hides by the effective choice, as a parameter does, and a slot
/// with no condition, or an index past the slots, is shown.
#[test]
fn a_slot_hides_by_the_effective_choice() {
    for values in [[8.0, 0.0, 1.0], [8.0, 2.0, 1.0], [1.0, 2.0, 1.0], [1.0, 0.0, 1.0]] {
        let shown = COUNTED.is_shown(COUNTED_UNISON, &values);
        assert_eq!(COUNTED_SLOTS.is_slot_shown(0, &values), shown, "{values:?}");
        assert!(COUNTED_SLOTS.is_slot_shown(1, &values));
        assert!(COUNTED_SLOTS.is_slot_shown(9, &values));
    }
}

/// Bounds by a choice read every span at the defaults, and one span reads
/// alone, with no empty alternative after it (ADR-0095).
#[test]
fn bounds_by_a_choice_name_each_alternative() {
    static TWO: ModuleDescriptor = ModuleDescriptor {
        id: "test.bounds-two",
        params: &[
            param("value", -1.0, 1.0, 0.0, "").bounds_per("range", &[(0.0, 1.0), (-1.0, 1.0)]),
            param("range", 0.0, 1.0, 0.0, "")
                .integer()
                .choices(&["0 to 1", "-1 to 1"]),
        ],
        panel: Panel::EMPTY,
        ..COUNTED
    };
    static ONE: ModuleDescriptor = ModuleDescriptor {
        id: "test.bounds-one",
        params: &[
            param("value", -1.0, 1.0, 0.0, "").bounds_per("range", &[(0.0, 1.0)]),
            param("range", 0.0, 0.0, 0.0, "").integer().choices(&["0 to 1"]),
        ],
        panel: Panel::EMPTY,
        ..COUNTED
    };
    assert_eq!(
        TWO.range_text_at_defaults(param_index!(TWO, "value")).as_deref(),
        Some("0 to 1, or -1 to 1 on \"-1 to 1\"")
    );
    assert_eq!(
        ONE.range_text_at_defaults(param_index!(ONE, "value")).as_deref(),
        Some("0 to 1")
    );
}

/// A shown number below 0 takes the true minus sign (U+2212), as wide as
/// the plus, while a hyphen in a word stays (control-ranges.md, Showing the
/// value): in the shared texts every face and readout writes with.
#[test]
fn shown_numbers_take_the_true_minus_sign() {
    assert_eq!(minus_signs("-1 to 1"), "\u{2212}1 to 1");
    assert_eq!(minus_signs("Pre-delay -3"), "Pre-delay \u{2212}3");
    assert_eq!(minus_signs("Low-pass"), "Low-pass");
    assert_eq!(percent_text(-0.4), "\u{2212}40%");
    assert_eq!(percent_text(-0.001), "0%");
    assert_eq!(note_text(-0.12 / 120.0), "C4 \u{2212}12¢");
    assert_eq!(note_text(0.12 / 120.0), "C4 +12¢");
    assert_eq!(note_text(-60.0 / 120.0), "C\u{2212}1");
    assert_eq!(near_note_text(-60.0 / 120.0), "C\u{2212}1");
    assert_eq!(near_note_text(0.05 / 120.0), "C4", "5 cents off");
    assert_eq!(near_note_text(-0.05 / 120.0), "C4", "5 cents below");
    assert_eq!(near_note_text(0.06 / 120.0), "C4 +6¢");
    assert_eq!(near_note_text(-0.12 / 120.0), "C4 \u{2212}12¢");
    assert_eq!(format::read_note_name("C\u{2212}1"), Some(-60.0));
    assert_eq!(format::read_note_name("C-1"), Some(-60.0));
    assert_eq!(crate::seconds_text(-0.0124, None), "\u{2212}12.4 ms");
    let range = DisplayRange {
        min: -1.0,
        max: 1.0,
        unit: "V",
        format: DisplayFormat::Number { decimals: 2 },
    };
    assert_eq!(range.text(-0.42), "\u{2212}0.42 V");
    assert_eq!(range.text(-0.001), "0.00 V");
    assert_eq!(range.text(0.42), "0.42 V");
}

/// An output with a lamp beside its jack that shows only in mode 1.
static LAMPED: ModuleDescriptor = ModuleDescriptor {
    id: "test.lamped",
    version: 1,
    name: "Lamped",
    category: "Test",
    family: crate::Family::Interface,
    description: "",
    inputs: &[],
    outputs: &[port("out")],
    params: &[param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["Plain", "Lit"])],
    role: ModuleRole::UnitDelay,
    panel: Panel::new(
        3,
        3,
        &[Widget::light(0, 0, "lit").beside("out").shown_when("mode", &[1])],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// A hidden lamp beside a jack counts for nothing, so a tile whose only
/// lamp is hidden keeps the plain output column, as the canvas draws it
/// (module-faces.md, A lamp beside one jack).
#[test]
fn a_hidden_lamp_does_not_widen_the_outputs() {
    assert!(!LAMPED.has_port_lamp(&[]), "hidden at the default mode");
    assert!(!LAMPED.has_port_lamp(&[0.0]));
    assert!(LAMPED.has_port_lamp(&[1.0]));
}

/// One note text with any spelling: the sharps by default, and a table of
/// names when a chord spells its notes, in the same form, with the true
/// minus and the cents.
#[test]
fn a_note_text_takes_its_names() {
    let flats = format::CHORD_NAMES;
    assert_eq!(note_text(3.0 / 120.0), "D#4");
    assert_eq!(format::note_text_in(3.0 / 120.0, &flats), "Eb4");
    assert_eq!(format::note_text_in(-62.0 / 120.0, &flats), "Bb\u{2212}2");
    assert_eq!(format::note_text_in(10.14 / 120.0, &flats), "Bb4 +14¢");
    assert_eq!(format::note_text_in(0.0, &format::SHARP_NAMES), note_text(0.0));
}
