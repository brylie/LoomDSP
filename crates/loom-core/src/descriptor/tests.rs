use super::*;
use crate::descriptor::fixtures::*;

/// Looked up at compile time, the way modules name their indices.
const NAMED_CUTOFF: usize = NAMED.param_index("cutoff").unwrap();

const NAMED_CUTOFF_IN: usize = NAMED.input_index("cutoff").unwrap();

const NAMED_HIGH_OUT: usize = NAMED.output_index("high").unwrap();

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
const COUNTED_MODE: usize = COUNTED.param_index("mode").unwrap();
const COUNTED_UNISON: usize = COUNTED.param_index("unison").unwrap();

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
    let mode = COUNTED_EIGHT.param_index("mode").unwrap();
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
const BY_MODE_MODE: usize = BY_MODE.param_index("mode").unwrap();
const BY_MODE_DRIVE: usize = BY_MODE.param_index("drive").unwrap();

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
    let mode = BY_MODE.param_index("mode").unwrap();
    assert_eq!(
        BY_MODE.range_text_at_defaults(mode),
        Some(BY_MODE.params[mode].range_text())
    );
    assert_eq!(BY_MODE.range_text_at_defaults(BY_MODE.params.len()), None);
}
