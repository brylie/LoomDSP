use super::*;
use crate::descriptor::fixtures::*;

const SEED: ParamSpec = param("seed", 1.0, 65_535.0, 1.0, "").integer();

#[test]
fn mappings_round_trip() {
    for spec in [CUTOFF, GAIN, SEED] {
        for value in [spec.min, spec.default, spec.max] {
            let back = spec.denormalize(spec.normalize(value));
            assert!(
                (back - value).abs() <= value.abs() * 1e-4 + 1e-4,
                "{}: {value} -> {back}",
                spec.name
            );
        }
    }
}

#[test]
fn linear_is_the_default() {
    assert_eq!(GAIN.options.mapping, ParamMapping::Linear);
    assert_eq!(GAIN.denormalize(0.5), 0.0);
    assert_eq!(GAIN.normalize(5.0), 0.75);
}

#[test]
fn logarithmic_steps_are_equal_ratios() {
    // The middle of the knob is the geometric middle of the range.
    assert!((CUTOFF.denormalize(0.5) - 632.46).abs() < 0.1);
    // A tenth of the knob is about one octave, anywhere on it.
    for start in [0.0, 0.3, 0.9] {
        let ratio = CUTOFF.denormalize(start + 0.1) / CUTOFF.denormalize(start);
        assert!((ratio - 1_000f32.powf(0.1)).abs() < 1e-3, "{ratio}");
        assert!((ratio - 2.0).abs() < 0.01);
    }
}

#[test]
fn whole_numbers_round_and_step_evenly() {
    assert_eq!(SEED.denormalize(0.5), 32_768.0);
    assert_eq!(SEED.denormalize(SEED.normalize(65_000.0)), 65_000.0);
    let step = 1.0 / (SEED.max - SEED.min);
    assert_eq!(SEED.denormalize(SEED.normalize(100.0) + step), 101.0);
}

const RANGES: &[ParamRange] = &[
    ParamRange::new(-0.1, 0.1),
    ParamRange::new(-1.0, 1.0),
    ParamRange::new(-5.0, 5.0),
];

const WIDE: ParamSpec = param("gain", -10.0, 10.0, 1.0, "").ranges(RANGES, ParamRange::new(-1.0, 1.0));

/// A selected range maps its bounds to positions 0 and 1, and clamps
/// values outside it and NaN as the full range does.
#[test]
fn a_selected_range_replaces_the_bounds() {
    let fine = WIDE.in_range(RANGES[0]);
    assert_eq!(fine.normalize(-0.1), 0.0);
    assert_eq!(fine.normalize(0.1), 1.0);
    assert_eq!(fine.normalize(0.05), 0.75);
    assert_eq!(fine.denormalize(0.5), 0.0);
    assert_eq!(fine.normalize(5.0), 1.0);
    assert_eq!(fine.clamp(5.0), 0.1);
    // The default is clamped into the range, for NaN and reset.
    assert_eq!(fine.denormalize(f32::NAN), 0.1);
    assert_eq!(fine.clamp(f32::NAN), 0.1);
    // 100 times finer than the full range.
    let full = WIDE.in_range(ParamRange::new(-10.0, 10.0));
    let step = |spec: ParamSpec| spec.denormalize(0.51) - spec.denormalize(0.5);
    assert!((step(full) / step(fine) - 100.0).abs() < 1e-2);
    assert_eq!(RANGES[0].to_string(), "-0.1 to 0.1");
    assert_eq!(ParamRange::new(0.0, 10.0).to_string(), "0 to 10");
}

/// Rule 7: a load never changes the value. It picks the default range,
/// the saved one, or the smallest that holds the value.
#[test]
fn a_loaded_range_holds_the_saved_value() {
    let (default, fine, half) = (RANGES[1], RANGES[0], RANGES[2]);
    assert_eq!(WIDE.default_range(), Some(default));
    assert_eq!(WIDE.load_range(None, 0.5), Some((default, false)));
    assert_eq!(WIDE.load_range(None, 3.0), Some((half, false)));
    assert_eq!(WIDE.load_range(Some(fine), 0.05), Some((fine, false)));
    // A saved range that does not hold the value, or is not offered.
    assert_eq!(WIDE.load_range(Some(fine), 5.0), Some((half, true)));
    assert_eq!(
        WIDE.load_range(Some(ParamRange::new(-2.0, 2.0)), 0.5),
        Some((default, true))
    );
    // No range in the list holds it: the full range.
    assert_eq!(WIDE.load_range(None, 8.0), Some((ParamRange::new(-10.0, 10.0), false)));
    assert_eq!(GAIN.load_range(None, 1.0), None);
    assert_eq!(WIDE.check_ranges(), Ok(()));
}

/// A named value reads its name, after clamping and rounding. A
/// parameter without names has none.
#[test]
fn choice_names_follow_the_value() {
    let slope = param("slope", 1.0, 4.0, 1.0, "")
        .integer()
        .choices(&["6 dB", "12 dB", "18 dB", "24 dB"]);
    assert_eq!(slope.choice_name(1.0), Some("6 dB"));
    assert_eq!(slope.choice_name(3.6), Some("24 dB"));
    assert_eq!(slope.choice_name(-5.0), Some("6 dB"));
    assert_eq!(slope.choice_name(f32::NAN), Some("6 dB"), "NaN is the default");
    assert_eq!(GAIN.choice_name(1.0), None);
    assert_eq!(slope.check_choices(), Ok(()));
    assert_eq!(GAIN.check_choices(), Ok(()));
}

/// A patch file tells choices apart by name, so a list never has one twice.
#[test]
fn a_list_never_has_a_name_twice() {
    let twice = param("mode", 0.0, 2.0, 0.0, "")
        .integer()
        .choices(&["Warm", "Hard", "Warm"]);
    assert!(
        twice
            .check_choices()
            .unwrap_err()
            .contains("two choices have the same name")
    );
}

#[test]
fn results_are_always_valid() {
    for spec in [CUTOFF, GAIN, SEED] {
        assert_eq!(spec.normalize(spec.max * 10.0), 1.0);
        assert_eq!(spec.normalize(-1e9), 0.0);
        assert_eq!(spec.denormalize(2.0), spec.max);
        assert_eq!(spec.denormalize(-1.0), spec.min);
        assert_eq!(spec.denormalize(f32::NAN), spec.default);
        assert_eq!(spec.normalize(f32::NAN), spec.normalize(spec.default));
    }
    let fixed = param("fixed", 1.0, 1.0, 1.0, "");
    assert_eq!(fixed.normalize(1.0), 0.0);
    assert_eq!(fixed.denormalize(0.5), 1.0);
}

/// A logarithmic mapping stays within 1e-6 of `min * (max / min)^t` in double
/// precision, over the whole travel and over ranges from a whisker to 32
/// octaves, and never leaves the range. Its ends are exactly the bounds.
#[test]
fn a_logarithmic_mapping_is_exact_to_a_millionth() {
    for (min, max) in [
        (20.0, 20_000.0),
        (0.001, 0.0011),
        (0.01, 10.0),
        (0.001, 16_777.0),
        (0.0001, 10.0),
        (2f32.powi(-16), 2f32.powi(16)),
    ] {
        let spec = param("log", min, max, min, "").logarithmic();
        let mapper = spec.mapper();
        for step in 0..=100_000 {
            let t = step as f32 / 100_000.0;
            let exact = f64::from(min) * (f64::from(max) / f64::from(min)).powf(f64::from(t));
            let value = mapper.denormalize(t);
            let error = (f64::from(value) / exact - 1.0).abs();
            assert!(
                error <= 1e-6,
                "{min} to {max} at {t}: {value} for {exact}, off by {error:e}"
            );
            assert!((min..=max).contains(&value), "{min} to {max} at {t}: {value}");
        }
        assert_eq!(mapper.denormalize(0.0), min);
        assert_eq!(mapper.denormalize(1.0), max);
    }
}

/// A mapper gives `denormalize`'s value to the last bit for every mapping, at
/// the ends, beyond them, and for what is not a number.
#[test]
fn a_mapper_is_denormalize() {
    let fixed = param("fixed", 1.0, 1.0, 1.0, "").logarithmic();
    for spec in [CUTOFF, GAIN, SEED, LEVEL, fixed, WIDE.in_range(RANGES[0])] {
        let mapper = spec.mapper();
        for t in [
            -1.0,
            -0.0,
            0.0,
            1e-9,
            0.1,
            0.5,
            0.999_999_9,
            1.0,
            2.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            let (value, direct) = (mapper.denormalize(t), spec.denormalize(t));
            assert_eq!(value.to_bits(), direct.to_bits(), "{} at {t}", spec.name);
            assert_eq!(value, spec.clamp(value), "{} at {t}", spec.name);
        }
    }
}

/// The decibel mapping's prepared span changes no value: it is the formula of
/// modulation.md to the last bit.
#[test]
fn a_decibel_mapper_follows_the_formula() {
    let ParamMapping::Decibels { floor } = LEVEL.options.mapping else {
        panic!("a level in decibels")
    };
    for step in 1..10_000 {
        let t = step as f32 / 10_000.0;
        let gain = db_to_gain(floor + t * (gain_to_db(LEVEL.max) - floor));
        assert_eq!(
            LEVEL.mapper().denormalize(t).to_bits(),
            LEVEL.clamp(gain).to_bits(),
            "{t}"
        );
    }
}

/// A typed value takes its unit and `k` in the forms players type, reads a
/// comma as a decimal point, rounds whole numbers, and clamps. Anything else is
/// refused by name (panel-widgets.md, Typing a value).
#[test]
fn typed_values_read_units_k_and_commas() {
    let hz = param("f", 20.0, 20_000.0, 1_000.0, "Hz");
    for (text, value) in [
        ("440", 440.0),
        ("440 Hz", 440.0),
        ("440Hz", 440.0),
        ("440 hz", 440.0),
        ("  440  ", 440.0),
        ("2k", 2000.0),
        ("2K", 2000.0),
        ("2k Hz", 2000.0),
        ("2kHz", 2000.0),
        ("2 kHz", 2000.0),
        ("1,5k", 1500.0),
        ("1000000", 20_000.0),
        ("-5", 20.0),
    ] {
        assert_eq!(hz.parse_value_text(text), Ok(value), "{text}");
    }
    assert_eq!(param("g", -60.0, 6.0, 0.0, "dB").parse_value_text("-6 dB"), Ok(-6.0));
    assert_eq!(
        param("n", 0.0, 10.0, 0.0, "").integer().parse_value_text("3.6"),
        Ok(4.0)
    );
    let whole = param("n", 0.0, 10.0, 0.0, "").integer();
    assert!(whole.parse_value_text("-0.4").unwrap().is_sign_positive(), "never -0");
    let around_zero = param("p", -1.0, 1.0, 0.0, "");
    assert!(around_zero.parse_value_text("-0").unwrap().is_sign_positive());

    for text in ["", " ", "-", "k", "abc", "NaN", "inf", "-inf", "Hz", "1 2", "1e99"] {
        let error = hz.parse_value_text(text).unwrap_err();
        assert_eq!(error.to_string(), "Type a number", "{text}");
    }
    let plain = param("p", 0.0, 1.0, 0.0, "");
    assert_eq!(plain.parse_value_text("abc").unwrap_err().to_string(), "Type a number");
}

/// A time in seconds also takes milliseconds, as its knob shows them; a bare
/// number stays in seconds. A parameter in any other unit refuses "ms"
/// (panel-widgets.md, Typing a value).
#[test]
fn a_time_takes_milliseconds() {
    let time = param("time", 0.0, 2.0, 0.5, "s");
    for (text, value) in [
        ("375 ms", 0.375),
        ("375ms", 0.375),
        ("375 MS", 0.375),
        ("1,5 ms", 0.0015),
        ("0.375", 0.375),
        ("0.375 s", 0.375),
        ("1.5s", 1.5),
        ("5000 ms", 2.0),
    ] {
        let read = time.parse_value_text(text).unwrap();
        assert!((read - value).abs() < 1e-7, "{text} read as {read}");
    }
    let hz = param("f", 20.0, 20_000.0, 1_000.0, "Hz");
    assert!(hz.parse_value_text("10 ms").is_err());
    let plain = param("p", 0.0, 1.0, 0.0, "");
    assert!(plain.parse_value_text("1 ms").is_err());
}

/// A 0 to 2 level in decibels, as on the Mixer.
const LEVEL: ParamSpec = param("level", 0.0, 2.0, 1.0, "").decibels();

/// The decibel mapping keeps its bottom, its 0 dB, and every gain above the
/// floor (modulation.md, Acceptance criteria: parameter mapping).
#[test]
fn decibels_map_position_and_gain() {
    assert_eq!(LEVEL.denormalize(0.0), 0.0);
    assert_eq!(LEVEL.normalize(0.0), 0.0);
    assert_eq!(LEVEL.denormalize(1.0), 2.0);
    let top = 20.0 * 2.0_f32.log10();
    assert!((LEVEL.normalize(1.0) - 60.0 / (60.0 + top)).abs() < 1e-5);
    for db in [-59.0_f32, -40.0, -12.0, -6.0, -0.5, 0.0, 3.0, 6.0] {
        let gain = 10.0_f32.powf(db / 20.0);
        let back = 20.0 * LEVEL.denormalize(LEVEL.normalize(gain)).log10();
        assert!((back - db).abs() < 1e-4, "{db} dB came back as {back} dB");
    }
}

/// Just above the bottom of the travel is the floor, and a gain below it
/// puts the control at the bottom.
#[test]
fn decibels_start_at_the_floor() {
    let just_above = LEVEL.denormalize(1e-6);
    assert!((20.0 * just_above.log10() + 60.0).abs() < 0.01, "{just_above}");
    assert_eq!(LEVEL.normalize(1e-4), 0.0);
    let deep: ParamSpec = param("level", 0.0, 1.0, 1.0, "").decibels_from(-80.0);
    assert!((20.0 * deep.denormalize(1e-6).log10() + 80.0).abs() < 0.01);
}

/// Bad inputs give a valid value, as for the other mappings.
#[test]
fn decibels_handle_bad_inputs() {
    assert_eq!(LEVEL.denormalize(f32::NAN), 1.0);
    assert_eq!(LEVEL.denormalize(-1.0), 0.0);
    assert_eq!(LEVEL.denormalize(2.0), 2.0);
    assert_eq!(LEVEL.normalize(9.0), 1.0);
    assert_eq!(LEVEL.normalize(-1.0), 0.0);
}

/// Decibel text uses the true minus sign, a plus for a boost, and one plain
/// zero, and it names the range for help.
#[test]
fn decibel_text_reads_as_the_spec_shows() {
    assert_eq!(LEVEL.value_text(1.0), "0.0 dB");
    assert_eq!(LEVEL.value_text(0.0), "−∞ dB");
    assert_eq!(LEVEL.value_text(2.0), "+6.0 dB");
    assert_eq!(LEVEL.value_text(0.5), "−6.0 dB");
    assert_eq!(LEVEL.value_text(1e-4), "−80.0 dB");
    assert_eq!(LEVEL.value_text(0.999_999), "0.0 dB");
    assert_eq!(LEVEL.range_text(), "0 to 2 (shown as −∞ to +6.0 dB)");
    assert_eq!(LEVEL.default_text(), "0.0 dB");
}

/// A player can type a value in dB in every form the spec names, a plain
/// number is in dB, and text that is not a number is refused.
#[test]
fn typed_decibels_set_the_gain() {
    let close = |text: &str, gain: f32| {
        let got = LEVEL.parse_value_text(text).unwrap();
        assert!((got - gain).abs() < 1e-3, "{text} gave {got}");
    };
    close("-6 dB", 0.501);
    close("-6dB", 0.501);
    close("−6.0 dB", 0.501);
    close("+3 db", 1.413);
    close("-6,0", 0.501);
    close("0", 1.0);
    close("-inf", 0.0);
    close("−∞", 0.0);
    close("−∞ dB", 0.0);
    close("12 dB", 2.0);
    let below = LEVEL.parse_value_text("-70 dB").unwrap();
    assert!((below - 10.0_f32.powf(-3.5)).abs() < 1e-6, "{below}");
    for bad in ["", "dB", "loud", "inf", "NaN", "3 Hz"] {
        let error = LEVEL.parse_value_text(bad).unwrap_err();
        assert_eq!(error.to_string(), "Type a number", "{bad}");
    }
}

/// Whatever the UI shows parses back to the same text, so committing what a
/// field shows never moves the value by more than the text's rounding.
#[test]
fn decibel_text_parses_back() {
    for gain in [0.0_f32, 1e-4, 0.001, 0.25, 0.5, 0.7, 1.0, 1.5, 2.0] {
        let text = LEVEL.value_text(gain);
        let back = LEVEL.parse_value_text(&text).unwrap();
        assert_eq!(LEVEL.value_text(back), text, "{gain}");
    }
}

/// Filtered controls retain the full parameter's stable choice values.
#[test]
fn count_choices_narrow_only_the_control_view() {
    let mode = param("mode", 0.0, 3.0, 2.0, "")
        .integer()
        .choices(&["Oldest", "Quietest", "Legato", "Retrigger"])
        .choices_by_count("voices", 2);
    let single = mode.for_count(1.0);
    let multiple = mode.for_count(8.0);
    assert_eq!((single.min, single.max), (2.0, 3.0));
    assert_eq!((multiple.min, multiple.max), (0.0, 1.0));
    assert_eq!(single.choice_name(3.0), Some("Retrigger"));
    assert_eq!(multiple.choice_name(1.0), Some("Quietest"));
    assert_eq!(mode.clamp(3.0), 3.0);
}

/// A linear parameter with no unit, on a range narrower than its own that
/// does not go below 0, reads and is typed as a percent of that range; every
/// other one keeps its numbers (panels.md, Values on the front panel).
#[test]
fn a_share_reads_and_parses_as_a_percent() {
    let gain = param("gain", -10.0, 10.0, 1.0, "");
    let share = |spec: ParamSpec, min, max| spec.in_range(ParamRange::new(min, max)).as_share(&spec);
    let narrow = share(gain, 0.0, 0.003);
    assert_eq!(narrow.value_text(0.0003), "10%");
    assert_eq!(narrow.value_text(0.0), "0%");
    assert_eq!(narrow.value_text(0.006), "200%", "past its end, the real value");
    assert_eq!(narrow.value_text(-0.000_001), "0%", "never -0%");
    for text in ["10", "10%", " 10 % "] {
        let value = narrow.parse_value_text(text).unwrap();
        assert!((value - 0.0003).abs() < 1e-8, "{text}");
    }
    assert_eq!(narrow.parse_value_text("150%").unwrap(), 0.003);
    assert!(narrow.parse_value_text("%").is_err());
    assert!(gain.parse_value_text("10%").is_err(), "a number is not a percent");
    for plain in [
        share(gain, -0.003, 0.003),
        share(gain, -10.0, 10.0),
        share(param("cutoff", 20.0, 20_000.0, 1000.0, "Hz"), 100.0, 200.0),
        share(param("curve", 0.0, 10.0, 1.0, "").integer(), 0.0, 2.0),
        share(param("time", 0.001, 10.0, 1.0, "").logarithmic(), 0.01, 1.0),
        share(param("level", 0.0, 1.0, 1.0, "").decibels(), 0.0, 0.5),
    ] {
        assert!(!plain.reads_as_percent(), "{}", plain.name);
    }
    // A span that is none, which only an edited file can ask for, is no
    // share of anything.
    for (min, max) in [(5.0, 1.0), (2.0, 2.0), (f32::NAN, 1.0), (0.0, f32::INFINITY)] {
        let spec = ParamSpec { min, max, ..gain };
        assert!(!spec.as_share(&gain).reads_as_percent(), "{min} to {max}");
    }
}

/// A value that is read is not clamped or rounded, and a text that is no
/// value is refused as it is when it is parsed.
#[test]
fn a_read_value_is_as_typed() {
    for (text, value) in [("30k", 30_000.0), ("1,5 Hz", 1.5), (" -4 hz ", -4.0)] {
        assert_eq!(CUTOFF.read_value_text(text), Ok(value), "{text}");
        assert_eq!(CUTOFF.parse_value_text(text), Ok(CUTOFF.clamp(value)), "{text}");
    }
    for text in ["", "abc", "nan", "inf", "Hz"] {
        assert_eq!(CUTOFF.read_value_text(text), Err(NotANumber), "{text}");
    }
}

/// `unplugged` sets what an input plays with no cable and the names a
/// cable leaves unused, and changes nothing else. Built at run time, so the
/// builder is measured too: the descriptors call it only in `static`s.
#[test]
fn unplugged_says_what_an_input_plays_and_what_a_cable_leaves_unused() {
    let base = std::hint::black_box(param("mode", 0.0, 1.0, 0.0, "").integer().choices(&["Free", "Synced"]));
    let spec = base.unplugged("phase", &["runs at its own rate", ""], &["rate"]);
    assert_eq!(
        spec.options.unplugged,
        Some(Unplugged {
            input: "phase",
            plays: &["runs at its own rate", ""],
            cabled: "drives the module in every mode",
            unused: &["rate"],
        })
    );
    assert_eq!(base.options.unplugged, None);
    assert_eq!(spec.options.choices, base.options.choices);
}

/// `sets_unplugged` sets what an input plays with no cable from a
/// parameter with no choices, with its own words for a cable (ADR-0078),
/// and changes nothing else.
#[test]
fn sets_unplugged_says_what_a_source_parameter_plays_and_what_a_cable_does() {
    let base = std::hint::black_box(param("frequency", 0.1, 20_000.0, 100.0, "Hz"));
    let spec = base.sets_unplugged("mod", &["plays its own sine"], "replaces the own sine", &[]);
    assert_eq!(
        spec.options.unplugged,
        Some(Unplugged {
            input: "mod",
            plays: &["plays its own sine"],
            cabled: "replaces the own sine",
            unused: &[],
        })
    );
    assert_eq!(base.options.unplugged, None);
    assert_eq!(spec.options.choices, base.options.choices);
}

/// Tone's words for a test: a range from -1 to 1 with a centre.
fn tone() -> ParamSpec {
    ParamSpec {
        name: "tone",
        label: "Tone",
        description: "Darkens or thins the repeats.",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .centred(&Centred {
        below: "Dark",
        centre: "Flat",
        above: "Thin",
        below_typed: "",
        above_typed: "",
    })
}

/// A centred value reads as its side's word and the share of the way to
/// that end, at least 1%, and only exactly 0 as the centre
/// (delay-effect.md, rule 18).
#[test]
fn centred_words_follow_the_value() {
    let spec = tone();
    assert_eq!(spec.value_text(-0.4), "Dark 40%");
    assert_eq!(spec.value_text(0.0), "Flat");
    assert_eq!(spec.value_text(0.4), "Thin 40%");
    assert_eq!(spec.value_text(-1.0), "Dark 100%");
    assert_eq!(spec.value_text(1.0), "Thin 100%");
    // Only exactly 0 is the centre: a share that rounds to 0% reads 1%,
    // never "Flat" or "Dark 0%", since the module treats it as a turn.
    assert_eq!(spec.value_text(-0.004), "Dark 1%");
    assert_eq!(spec.value_text(0.004), "Thin 1%");
    assert_eq!(spec.value_text(-0.0), "Flat");
    assert_eq!(spec.default_text(), "Flat");
    assert_eq!(spec.range_text(), "-1 to 1 (shown as Dark 100% to Thin 100%)");
}

/// The words of a pan, short on the panel, with a longer word to type.
fn pan() -> ParamSpec {
    tone().centred(&Centred {
        below: "L",
        centre: "Centre",
        above: "R",
        below_typed: "Left",
        above_typed: "Right",
    })
}

/// A side's longer typed word reads as its short word, in any case: "left
/// 40" and "l 40" are the same. A word that only starts with the letter is
/// refused, and the shown text keeps the short word.
#[test]
fn a_centred_side_types_in_as_its_word_or_its_longer_word() {
    let spec = pan();
    assert_eq!(spec.parse_value_text("left 40"), Ok(-0.4));
    assert_eq!(spec.parse_value_text("l 40"), Ok(-0.4));
    assert_eq!(spec.parse_value_text("Right 25%"), Ok(0.25));
    assert_eq!(spec.parse_value_text("R 25"), Ok(0.25));
    assert!(spec.parse_value_text("lots 40").is_err());
    assert_eq!(spec.value_text(-0.4), "L 40%");
}

/// A typed word must be empty, or a longer word that starts with its own
/// side's word, so it can never name the other side.
#[test]
fn a_centred_typed_word_starts_with_its_sides_word() {
    assert_eq!(pan().check_choices(), Ok(()));
    let words = |below_typed, above_typed| {
        tone()
            .centred(Box::leak(Box::new(Centred {
                below: "L",
                centre: "Centre",
                above: "R",
                below_typed,
                above_typed,
            })))
            .check_choices()
    };
    assert_eq!(words("left", "RIGHT"), Ok(()), "case is ignored");
    for (below, above) in [("Right", "Right"), ("L", "Right"), ("Left", "Left"), ("Left", "R")] {
        assert!(
            words(below, above).unwrap_err().contains("typed word"),
            "{below} and {above}"
        );
    }
}

/// A typed number still works, and so do the words.
#[test]
fn centred_values_are_typed_as_numbers_or_words() {
    let spec = tone();
    assert_eq!(spec.parse_value_text("-0.4"), Ok(-0.4));
    assert_eq!(spec.parse_value_text("0"), Ok(0.0));
    assert_eq!(spec.parse_value_text("Flat"), Ok(0.0));
    assert_eq!(spec.parse_value_text("dark 40%"), Ok(-0.4));
    assert_eq!(spec.parse_value_text("Thin 25"), Ok(0.25));
    assert_eq!(spec.parse_value_text("thin 300%"), Ok(1.0));
    assert!(spec.parse_value_text("murky").is_err());
    assert!(spec.parse_value_text("dark").is_err());
}

/// The registry refuses centred words on a range without a centre, beside
/// choice names, or with an empty word.
#[test]
fn centred_words_need_a_centre() {
    assert_eq!(tone().check_choices(), Ok(()));
    let one_sided = ParamSpec { min: 0.0, ..tone() };
    assert!(one_sided.check_choices().unwrap_err().contains("below 0 to above it"));
    let empty = tone().centred(&Centred {
        below: "Dark",
        centre: " ",
        above: "Thin",
        below_typed: "",
        above_typed: "",
    });
    assert!(empty.check_choices().unwrap_err().contains("empty"));
}

/// The Ring Modulator's Mix words for a test.
const RING_MIX: MixWords = MixWords {
    dry: "Dry",
    middle: "AM",
    wet: "Ring",
    middle_width: 0.02,
};

/// A mix from 0 to 1 that reads as the Ring Modulator's does.
fn ring_mix() -> ParamSpec {
    param("mix", 0.0, 1.0, 1.0, "").mix_words(&RING_MIX)
}

/// Mix words follow the value: "Dry" at 0 only, "AM" from 0.48 to 0.52,
/// "Ring" at 1 only, and a share with the top's word between, from 1% to
/// 99% (shapers.md, Ring Modulator parameters).
#[test]
fn mix_words_follow_the_value() {
    let spec = ring_mix();
    for (value, text) in [
        (0.0, "Dry"),
        (0.001, "1% ring"),
        (0.3, "30% ring"),
        (0.479, "48% ring"),
        (0.48, "AM"),
        (0.5, "AM"),
        (0.52, "AM"),
        (0.521, "52% ring"),
        (0.7, "70% ring"),
        (0.999, "99% ring"),
        (1.0, "Ring"),
    ] {
        assert_eq!(spec.value_text(value), text, "{value}");
    }
    assert_eq!(spec.range_text(), "0 to 1 (shown as Dry to Ring)");
    assert_eq!(spec.default_text(), "Ring");
}

/// A mix with words is typed as a number, a word, or a share of the way
/// to the top, with or without the top's word.
#[test]
fn mix_words_are_typed_as_numbers_or_words() {
    let spec = ring_mix();
    for (text, value) in [
        ("0.7", 0.7),
        ("dry", 0.0),
        ("Ring", 1.0),
        ("am", 0.5),
        ("70% ring", 0.7),
        ("70 ring", 0.7),
        ("70%", 0.7),
        ("300% ring", 1.0),
    ] {
        assert_eq!(spec.parse_value_text(text), Ok(value), "{text}");
    }
    for text in ["wet", "ring 70", "%"] {
        assert!(spec.parse_value_text(text).is_err(), "{text}");
    }
}

/// A mix narrowed on a surface reads and is typed as a share of its own
/// range, because mix words name places on the full range: at 0.2 to 0.6
/// the bottom is not "Dry", and "AM" is not a word it takes. The full
/// range keeps its words.
#[test]
fn a_narrowed_mix_reads_as_a_share() {
    let full = ring_mix();
    let narrow = full.in_range(ParamRange::new(0.2, 0.6)).as_share(&full);
    assert_eq!(narrow.value_text(0.2), "0%");
    assert_eq!(narrow.value_text(0.4), "50%");
    assert!(narrow.parse_value_text("am").is_err());
    let typed = narrow.parse_value_text("50%").unwrap();
    assert!((typed - 0.4).abs() < 1e-6, "{typed}");
    let whole = full.in_range(ParamRange::new(0.0, 1.0)).as_share(&full);
    assert_eq!(whole.value_text(0.0), "Dry");
    assert_eq!(whole.value_text(0.5), "AM");
}

/// The registry refuses mix words beside another kind of value text, with
/// an empty word, or with a middle width outside 0 to 0.5.
#[test]
fn mix_words_stand_alone() {
    assert_eq!(ring_mix().check_choices(), Ok(()));
    let percent = ring_mix().percent();
    assert!(percent.check_choices().unwrap_err().contains("mix words have no"));
    static EMPTY: MixWords = MixWords { middle: "", ..RING_MIX };
    assert!(
        ring_mix()
            .mix_words(&EMPTY)
            .check_choices()
            .unwrap_err()
            .contains("empty")
    );
    static WIDE: MixWords = MixWords {
        middle_width: 0.5,
        ..RING_MIX
    };
    assert!(
        ring_mix()
            .mix_words(&WIDE)
            .check_choices()
            .unwrap_err()
            .contains("width")
    );
}

/// A drive from 0 to 1 that reads as a gain, as the Wave Shaper's: +36 dB at 1.
fn drive() -> ParamSpec {
    ParamSpec {
        name: "drive",
        label: "Drive",
        description: "How hard the signal is pushed into the curve.",
        min: 0.0,
        max: 1.0,
        default: 0.25,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .reads_in_db(36.0)
}

/// The registry refuses a value that reads in dB on a range that is not 0
/// to 1, with a span that is not finite and above 0, or beside centred
/// words, a percent, or a decibel mapping.
#[test]
fn a_value_in_db_is_checked() {
    assert_eq!(drive().check_choices(), Ok(()));
    let refused = |spec: ParamSpec, why: &str| {
        let error = spec.check_choices().unwrap_err();
        assert!(error.contains(why), "{error}");
    };
    refused(ParamSpec { max: 2.0, ..drive() }, "range from 0 to 1");
    refused(ParamSpec { min: -1.0, ..drive() }, "range from 0 to 1");
    for span in [0.0, -36.0, f32::INFINITY, f32::NAN] {
        refused(drive().reads_in_db(span), "finite and above 0");
    }
    let words = &crate::Centred {
        below: "Dark",
        centre: "Flat",
        above: "Thin",
        below_typed: "",
        above_typed: "",
    };
    let mut centred = drive();
    centred.options.centred = Some(words);
    refused(centred, "no centred words");
    let mut percent = drive();
    percent.options.percent = true;
    refused(percent, "no centred words, percent");
    let mut decibels = drive();
    decibels.options.mapping = ParamMapping::Decibels { floor: -60.0 };
    refused(decibels, "decibel mapping");
}

/// A drive that reads in dB shows `span × value` in whole dB, with a plus
/// sign above 0 (shapers.md, Parameters).
#[test]
fn a_drive_reads_in_whole_db() {
    let spec = drive();
    assert_eq!(spec.value_text(0.25), "+9 dB");
    assert_eq!(spec.value_text(0.0), "0 dB");
    assert_eq!(spec.value_text(-0.0), "0 dB");
    assert_eq!(spec.value_text(1.0), "+36 dB");
    assert_eq!(spec.value_text(0.01), "0 dB");
    assert_eq!(spec.value_text(0.3), "+11 dB");
    // Below 0 the text has the true minus sign, as `whole_decibel_text`
    // writes every cut.
    assert_eq!(spec.value_text(-1.0 / 6.0), "−6 dB");
    assert_eq!(spec.default_text(), "+9 dB");
    assert_eq!(spec.range_text(), "0 to 1 (shown as 0 dB to +36 dB)");
}

/// Typed text reads back what it writes, and a plain number is in dB too.
#[test]
fn a_drive_in_db_is_typed_in_db() {
    let spec = drive();
    assert_eq!(spec.parse_value_text("+9 dB"), Ok(0.25));
    assert_eq!(spec.parse_value_text("18"), Ok(0.5));
    assert_eq!(spec.parse_value_text("36dB"), Ok(1.0));
    assert_eq!(spec.parse_value_text("0 dB"), Ok(0.0));
    assert_eq!(spec.parse_value_text("−6 dB"), Ok(0.0));
    assert_eq!(spec.parse_value_text("72 dB"), Ok(1.0));
    assert!(spec.parse_value_text("loud").is_err());
    assert!(spec.parse_value_text("inf dB").is_err());
    for step in 0..=36 {
        let value = step as f32 / 36.0;
        let text = spec.value_text(value);
        assert_eq!(spec.parse_value_text(&text).map(|v| spec.value_text(v)), Ok(text));
    }
}

/// A bit depth from 1 to 24 that reads in whole bits, as the Bit Reducer's.
fn depth() -> ParamSpec {
    ParamSpec {
        name: "bits",
        label: "Bits",
        description: "How many bits each sample keeps.",
        min: 1.0,
        max: 24.0,
        default: 8.0,
        unit: "bits",
        options: ParamOptions::DEFAULT,
    }
    .reads_whole("bit")
}

/// A value that reads in whole units shows the nearest whole number with
/// the unit, the word for one at 1, and its value is not rounded
/// (shapers.md, Bit Reducer).
#[test]
fn a_whole_value_reads_in_whole_units() {
    let spec = depth();
    assert_eq!(spec.value_text(8.0), "8 bits");
    assert_eq!(spec.value_text(7.6), "8 bits");
    assert_eq!(spec.value_text(7.4), "7 bits");
    assert_eq!(spec.value_text(1.0), "1 bit");
    assert_eq!(spec.value_text(1.49), "1 bit");
    assert_eq!(spec.value_text(1.5), "2 bits");
    assert_eq!(spec.value_text(-0.2), "0 bits");
    assert_eq!(spec.default_text(), "8 bits");
    assert_eq!(spec.range_text(), "1 bit to 24 bits");
    assert_eq!(spec.whole_text("bit", 7.6), "7.6 bits");
    assert_eq!(spec.whole_text("bit", 1.0), "1 bit");
}

/// Typed text is a number in the unit, with the unit, the word for one, or
/// neither, in any case; every whole value's text reads back.
#[test]
fn a_whole_value_is_typed_in_its_unit() {
    let spec = depth();
    for (text, value) in [
        ("8 bits", 8.0),
        ("1 bit", 1.0),
        ("7.6", 7.6),
        ("12BITS", 12.0),
        (" 3 Bit ", 3.0),
    ] {
        assert_eq!(spec.parse_value_text(text), Ok(value), "{text}");
    }
    assert!(spec.parse_value_text("many bits").is_err());
    assert!(spec.parse_value_text("inf bits").is_err());
    for bits in 1..=24 {
        let text = spec.value_text(bits as f32);
        assert_eq!(spec.parse_value_text(&text), Ok(bits as f32), "{text}");
    }
}

/// The registry refuses whole units without a unit or a word for one, or
/// beside centred words, a dB span, a percent, a decibel mapping, or names.
#[test]
fn a_whole_value_is_checked() {
    assert_eq!(depth().check_choices(), Ok(()));
    let refused = |spec: ParamSpec, why: &str| {
        let error = spec.check_choices().unwrap_err();
        assert!(error.contains(why), "{error}");
    };
    refused(ParamSpec { unit: "", ..depth() }, "needs a unit and a word for one");
    refused(depth().reads_whole(" "), "needs a unit and a word for one");
    let words = &crate::Centred {
        below: "Low",
        centre: "Mid",
        above: "High",
        below_typed: "",
        above_typed: "",
    };
    let mut centred = depth();
    centred.options.centred = Some(words);
    let mut percent = depth();
    percent.options.percent = true;
    let mut decibels = depth();
    decibels.options.mapping = ParamMapping::Decibels { floor: -60.0 };
    let mut named = depth();
    named.options.choices = &["Few", "Many"];
    for spec in [centred, depth().reads_in_db(36.0), percent, decibels, named] {
        refused(spec, "reads in whole units has no");
    }
}

/// A descriptor's own `percent()` reads and types a share as the value
/// times 100, as the Buffer Reader's `start` and `end` do: 0.25 shows "25%",
/// and "25" or "25%" types 0.25 (port-and-parameter-text.md, Levels and
/// saved values, rule 1).
#[test]
fn a_descriptor_can_ask_for_a_percent() {
    let start = param("start", 0.0, 1.0, 0.0, "").percent();
    assert!(start.options.percent);
    assert_eq!(start.value_text(0.25), "25%");
    assert_eq!(start.value_text(1.0), "100%");
    for text in ["25", "25%"] {
        assert_eq!(start.parse_value_text(text).unwrap(), 0.25, "{text}");
    }
}

/// A percent is the value times 100, not the place in the range, so a
/// share whose range does not start at 0 reads its own value: a swing of
/// 0.55 of 0.5 to 0.8 reads "55%", a feedback of -0.95 reads "−95%", and
/// typing "55%" sets 0.55.
#[test]
fn a_percent_reads_the_value_times_100() {
    let swing = param("swing", 0.5, 0.8, 0.5, "").percent();
    assert_eq!(swing.value_text(0.55), "55%");
    assert_eq!(swing.parse_value_text("55%").unwrap(), 0.55);
    let feedback = param("feedback", -0.95, 0.95, 0.5, "").percent();
    assert_eq!(feedback.value_text(-0.95), "\u{2212}95%");
    assert_eq!(feedback.value_text(0.0), "0%");
    assert_eq!(feedback.parse_value_text("-95").unwrap(), -0.95);
    assert_eq!(feedback.range_text(), "-0.95 to 0.95 (shown as \u{2212}95% to 95%)");
}

/// A percent descriptor exposed on a panel stays a percent of its value,
/// at its full range and on a narrower one, so the control shows what
/// typing reads: "25" typed gives 0.25, never 0.0025, and a narrower range
/// does not change what a value reads.
#[test]
fn a_percent_descriptor_stays_a_percent_on_a_panel() {
    let start = param("start", 0.0, 1.0, 0.0, "").percent();
    let full = start.in_range(ParamRange::new(0.0, 1.0)).as_share(&start);
    assert!(full.options.percent);
    assert_eq!(full.value_text(0.25), "25%");
    assert_eq!(full.parse_value_text("25").unwrap(), 0.25);
    let narrow = start.in_range(ParamRange::new(0.0, 0.5)).as_share(&start);
    assert!(narrow.options.percent && !narrow.options.share_of_range);
    assert_eq!(narrow.value_text(0.25), "25%", "the value, not a share of the range");
}

/// A smoothing time that reaches 0, as the Controller's: 0 to 0.5 s.
const SMOOTHING: ParamSpec = param("smoothing", 0.0, 0.5, 0.005, "s").time();

/// The time mapping's ends are exactly 0 and the maximum, and the floor is
/// the first stop above 0 (modulation.md, Parameter mapping).
#[test]
fn a_time_mapping_runs_from_0_to_its_maximum() {
    // Built at run time too, not only in a constant, so `time` runs here.
    let built = param("smoothing", 0.0, 0.5, 0.005, "s").time();
    assert_eq!(built.options.mapping, ParamMapping::Time { floor: TIME_FLOOR });
    assert_eq!(SMOOTHING.denormalize(0.0), 0.0);
    assert_eq!(SMOOTHING.denormalize(1.0), 0.5);
    assert_eq!(SMOOTHING.normalize(0.0), 0.0);
    assert_eq!(SMOOTHING.normalize(0.5), 1.0);
    assert_eq!(SMOOTHING.normalize(TIME_FLOOR), 0.0);
    // Just above the bottom, the travel has jumped to the floor.
    let first = SMOOTHING.denormalize(1e-6);
    assert!((TIME_FLOOR..TIME_FLOOR * 1.001).contains(&first), "{first}");
    // Equal steps above it are equal ratios: the middle is the geometric
    // middle of the floor and the maximum.
    let middle = SMOOTHING.denormalize(0.5);
    assert!((middle - (TIME_FLOOR * 0.5).sqrt()).abs() < 1e-6, "{middle}");
}

/// The time mapping rises at every step of the travel, so no two
/// positions give one time.
#[test]
fn a_time_mapping_rises_strictly() {
    let mut last = SMOOTHING.denormalize(0.0);
    for step in 1..=10_000 {
        let value = SMOOTHING.denormalize(step as f32 / 10_000.0);
        assert!(value > last, "step {step}: {value} after {last}");
        last = value;
    }
}

/// A time maps to its position and back within 2e-6, relative, from just
/// above the floor to the maximum, on each built-in time's maximum: 0.25,
/// 0.5, 1, 2, and 5 s. Glide's 5 s comes nearest, at about 1.4e-6.
#[test]
fn a_time_mapping_round_trips_above_its_floor() {
    for max in [0.25, 0.5, 1.0, 2.0, 5.0] {
        let spec = param("time", 0.0, max, 0.0, "s").time();
        for step in 0..=10_000 {
            let value = TIME_FLOOR * 1.0001 * (max / (TIME_FLOOR * 1.0001)).powf(step as f32 / 10_000.0);
            let value = value.min(max);
            let back = spec.denormalize(spec.normalize(value));
            assert!((back - value).abs() <= value * 2e-6, "{max}: {value} -> {back}");
        }
    }
}

/// A time between 0 and the floor is 0: it clamps and normalises to 0, so
/// 0.0005 s shows "0 ms". The floor itself stays the floor (modulation.md,
/// Parameter mapping; control-ranges.md, rule 3).
#[test]
fn a_time_below_its_floor_is_0() {
    assert_eq!(SMOOTHING.clamp(0.0005), 0.0);
    assert_eq!(SMOOTHING.clamp(TIME_FLOOR * 0.999), 0.0);
    assert_eq!(SMOOTHING.clamp(-1.0), 0.0);
    assert_eq!(SMOOTHING.clamp(TIME_FLOOR), TIME_FLOOR);
    assert_eq!(SMOOTHING.clamp(0.002), 0.002);
    assert_eq!(SMOOTHING.clamp(9.0), 0.5);
    assert_eq!(SMOOTHING.clamp(f32::NAN), 0.005);
    assert_eq!(SMOOTHING.normalize(0.0005), 0.0);
    assert_eq!(SMOOTHING.read_value_text("0.5 ms").map(|v| SMOOTHING.clamp(v)), Ok(0.0));
}

/// The range names the mapping, as "logarithmic" is named.
#[test]
fn a_time_mappings_range_names_it() {
    assert_eq!(SMOOTHING.range_text(), "0, or 1 ms to 0.5 s, logarithmic");
}

/// A narrowed time range, as a surface's Low and High give, moves the value
/// over the whole travel: logarithmic from its Low when that is above the
/// floor, so the bottom of the travel is never dead (sub-patches.md,
/// Exposing; modulation.md, Parameter mapping).
#[test]
fn a_narrowed_time_range_uses_the_whole_travel() {
    let narrow = SMOOTHING.in_range(ParamRange::new(0.01, 0.1));
    assert_eq!(narrow.normalize(0.01), 0.0);
    assert_eq!(narrow.normalize(0.1), 1.0);
    assert_eq!(narrow.denormalize(0.0), 0.01);
    assert_eq!(narrow.denormalize(1.0), 0.1);
    let middle = narrow.denormalize(0.5);
    assert!((middle - 0.001_f32.sqrt()).abs() < 1e-6, "{middle}");
    // A Low between 0 and the floor is the bottom, and the floor the next
    // stop; a value between them snaps to the Low.
    let low = SMOOTHING.in_range(ParamRange::new(0.0005, 0.1));
    assert_eq!(low.denormalize(0.0), 0.0005);
    assert_eq!(low.clamp(0.0007), 0.0005);
    assert!((low.denormalize(1e-6) - TIME_FLOOR).abs() < 1e-6);
    // A High at or below the floor maps linearly, with no snap.
    let short = SMOOTHING.in_range(ParamRange::new(0.0, 0.0008));
    assert_eq!(short.clamp(0.0004), 0.0004);
    assert_eq!(short.normalize(0.0004), 0.5);
    assert_eq!(short.denormalize(0.5), 0.0004);
}

/// A narrowed decibel range does the same: a straight line in dB from its
/// Low when that is above the floor, and linear when its High is at or
/// below the floor.
#[test]
fn a_narrowed_decibel_range_uses_the_whole_travel() {
    let mut level = param("level", 0.0, 2.0, 1.0, "");
    level.options.mapping = ParamMapping::Decibels { floor: -60.0 };
    let narrow = level.in_range(ParamRange::new(0.1, 1.0));
    assert_eq!(narrow.normalize(0.1), 0.0);
    assert_eq!(narrow.normalize(1.0), 1.0);
    assert_eq!(narrow.denormalize(0.0), 0.1);
    assert_eq!(narrow.denormalize(1.0), 1.0);
    // Halfway between -20 dB and 0 dB is -10 dB.
    let middle = narrow.denormalize(0.5);
    assert!((middle - 0.1_f32.sqrt()).abs() < 1e-5, "{middle}");
    let quiet = level.in_range(ParamRange::new(0.0, 0.0005));
    assert_eq!(quiet.normalize(0.00025), 0.5);
    assert_eq!(quiet.denormalize(0.5), 0.00025);
    // The full range is as before: 0 at the bottom, the floor next.
    assert_eq!(level.denormalize(0.0), 0.0);
    assert_eq!(level.normalize(0.0), 0.0);
}

/// A key: semitones from middle C that read as a note name.
const KEY: ParamSpec = param("key", -60.0, 67.0, 0.0, "st").integer().reads_as_note();

/// A MIDI channel where 0 listens to all of them.
const CHANNEL: ParamSpec = param("channel", 0.0, 16.0, 0.0, "").integer().reads_zero_as("All");

/// A value that reads as a note shows its name, is typed as a name or as
/// semitones, and its range reads in names too.
#[test]
fn a_note_value_reads_and_is_typed_as_a_name() {
    assert_eq!(KEY.value_text(0.0), "C4");
    assert_eq!(KEY.value_text(4.0), "E4");
    assert_eq!(KEY.value_text(-60.0), "C\u{2212}1");
    assert_eq!(KEY.value_text(67.0), "G9");
    assert_eq!(KEY.parse_value_text("E4"), Ok(4.0));
    assert_eq!(KEY.parse_value_text("c#3"), Ok(-11.0));
    assert_eq!(KEY.parse_value_text("Db3"), Ok(-11.0));
    assert_eq!(KEY.parse_value_text("C-1"), Ok(-60.0));
    assert_eq!(KEY.parse_value_text("7"), Ok(7.0));
    assert!(KEY.parse_value_text("H4").is_err());
    assert!(
        KEY.range_text().starts_with("-60 to 67 (shown as C\u{2212}1 to G9)"),
        "{}",
        KEY.range_text()
    );
    let fine = ParamSpec {
        options: ParamOptions {
            integer: false,
            ..KEY.options
        },
        ..KEY
    };
    assert_eq!(fine.value_text(4.3), "E4 +30¢");
}

/// A value with a word for 0 reads the word at 0 and a number elsewhere,
/// and typing the word sets 0.
#[test]
fn a_word_for_zero_reads_and_is_typed() {
    assert_eq!(CHANNEL.value_text(0.0), "All");
    assert_eq!(CHANNEL.value_text(3.0), "3");
    assert_eq!(CHANNEL.parse_value_text("all"), Ok(0.0));
    assert_eq!(CHANNEL.parse_value_text("5"), Ok(5.0));
    assert!(
        CHANNEL.range_text().starts_with("0 to 16 (shown as All to 16)"),
        "{}",
        CHANNEL.range_text()
    );
}

/// The registry refuses a note value or a word for 0 beside another kind
/// of text, and a word for 0 that is empty or outside the range.
#[test]
fn note_values_and_zero_words_are_checked() {
    assert!(KEY.check_choices().is_ok());
    assert!(CHANNEL.check_choices().is_ok());
    let error = KEY.percent().check_choices().unwrap_err();
    assert!(error.contains("reads as a note"), "{error}");
    let error = CHANNEL.reads_zero_as(" ").check_choices().unwrap_err();
    assert!(error.contains("a word for 0"), "{error}");
    let above = ParamSpec { min: 1.0, ..CHANNEL };
    assert!(above.check_choices().unwrap_err().contains("a word for 0"));
}

/// A share whose ends are settings of their own: "Off" at 0 and "Full"
/// at 1, as the Delay's Ping-pong reads.
const BOUNCE: ParamSpec = param("bounce", 0.0, 1.0, 1.0, "")
    .percent()
    .reads_zero_as("Off")
    .reads_one_as("Full");

/// A percent with words for its ends reads them only at exactly 0 and 1,
/// and its percent between, takes the words and the percents typed, says
/// the words in its range and default, and on a narrowed range reads
/// "Full" only at the saved 1, not at the narrowed top.
#[test]
fn a_percent_can_have_words_for_its_ends() {
    assert!(BOUNCE.check_choices().is_ok());
    assert_eq!(BOUNCE.value_text(0.0), "Off");
    assert_eq!(BOUNCE.value_text(0.5), "50%");
    assert_eq!(BOUNCE.value_text(0.996), "100%");
    assert_eq!(BOUNCE.value_text(1.0), "Full");
    assert_eq!(BOUNCE.default_text(), "Full");
    assert_eq!(BOUNCE.range_text(), "0 to 1 (shown as Off to Full)");
    for (text, value) in [
        ("off", 0.0),
        ("FULL", 1.0),
        (" full ", 1.0),
        ("0%", 0.0),
        ("100%", 1.0),
        ("50%", 0.5),
    ] {
        assert_eq!(BOUNCE.parse_value_text(text), Ok(value), "{text}");
    }
    let narrow = BOUNCE.in_range(ParamRange::new(0.0, 0.5)).as_share(&BOUNCE);
    assert_eq!(narrow.value_text(0.5), "50%");
    assert_eq!(narrow.value_text(0.0), "Off");
}

/// The registry refuses a word for 1 off a percent, empty, outside the
/// range, or beside other words.
#[test]
fn words_for_one_are_checked() {
    let error = param("bounce", 0.0, 1.0, 1.0, "")
        .reads_one_as("Full")
        .check_choices()
        .unwrap_err();
    assert!(error.contains("a word for 1"), "{error}");
    let error = BOUNCE.reads_one_as(" ").check_choices().unwrap_err();
    assert!(error.contains("a word for 1"), "{error}");
    let low = ParamSpec {
        max: 0.5,
        default: 0.0,
        ..BOUNCE
    };
    assert!(low.check_choices().unwrap_err().contains("a word for 1"));
    let worded = BOUNCE.reads_whole("bit");
    assert!(worded.check_choices().is_err());
}

/// A noise level in decibels that 0 turns off.
const NOISE_LEVEL: ParamSpec = param("noise", 0.0, 0.015_848_932, 0.0, "")
    .decibels_from(-84.0)
    .reads_zero_as("Off");

/// A level in decibels reads its word at 0 and its dB above, takes both
/// typed, and says so in its range. The bottom of the travel is 0, and just
/// above it is the floor, for a knob, a MIDI controller, and an assignment
/// alike, as all go through the position.
#[test]
fn a_level_in_decibels_can_have_a_word_for_zero() {
    assert!(NOISE_LEVEL.check_choices().is_ok());
    assert_eq!(NOISE_LEVEL.value_text(0.0), "Off");
    assert_eq!(NOISE_LEVEL.default_text(), "Off");
    assert_eq!(NOISE_LEVEL.value_text(0.001), "−60.0 dB");
    assert_eq!(NOISE_LEVEL.range_text(), "0 to 0.015848933 (shown as Off to −36.0 dB)");
    for text in ["off", "Off", " OFF ", "-inf", "−∞ dB"] {
        assert_eq!(NOISE_LEVEL.parse_value_text(text), Ok(0.0), "{text}");
    }
    for text in ["-60", "−60 dB"] {
        let gain = NOISE_LEVEL.parse_value_text(text).unwrap();
        assert!((gain - 0.001).abs() < 1e-8, "{text}: {gain}");
    }
    assert_eq!(NOISE_LEVEL.normalize(0.0), 0.0);
    assert_eq!(NOISE_LEVEL.denormalize(0.0), 0.0);
    assert_eq!(NOISE_LEVEL.value_text(NOISE_LEVEL.denormalize(1e-6)), "−84.0 dB");
    // A level with no word reads as before.
    assert_eq!(LEVEL.value_text(0.0), "−∞ dB");
    assert!(LEVEL.parse_value_text("off").is_err());
}

/// A fader taper puts each of its points where the taper says, reads in
/// dB, and maps there and back (module-faces.md, The Levels face).
#[test]
fn the_fader_taper_puts_unity_at_three_quarters() {
    let fader = ParamSpec {
        name: "level",
        label: "Level",
        description: "",
        min: 0.0,
        max: 2.0,
        default: 1.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .fader();
    assert!(fader.options.mapping.reads_in_decibels());
    assert_eq!(fader.normalize(0.0), 0.0);
    assert_eq!(fader.normalize(2.0), 1.0);
    assert!((fader.normalize(1.0) - 0.75).abs() < 1e-5);
    for (position, db) in FADER_TAPER.iter().copied().take(FADER_TAPER.len() - 1) {
        let gain = kudelma_dsp::decibels::db_to_gain(db);
        assert!((fader.normalize(gain) - position).abs() < 1e-4, "{db} dB");
        let back = fader.denormalize(position);
        assert!((back / gain - 1.0).abs() < 1e-3, "{position}: {back} against {gain}");
    }
    assert_eq!(fader.denormalize(0.0), 0.0);
    assert_eq!(fader.denormalize(1.0), 2.0);
    // Below the lowest point the gain falls straight to silence.
    let half = fader.denormalize(0.025);
    assert!((half - kudelma_dsp::decibels::db_to_gain(-60.0) * 0.5).abs() < 1e-7);
    // Every position maps there and back, and the travel only rises.
    let mut last = -1.0;
    for step in 0..=1000 {
        let t = step as f32 / 1000.0;
        let value = fader.denormalize(t);
        assert!(value >= last, "{t}");
        last = value;
        assert!((fader.normalize(value) - t).abs() < 1e-3, "{t}");
    }
}

/// A number reads with either minus sign, the hyphen a player types or the
/// true minus sign (U+2212) the app shows, while a configured word that
/// holds the minus sign still reads back as written.
#[test]
fn either_minus_sign_reads_and_a_word_with_one_reads_back() {
    let spec = param("offset", -2.0, 2.0, 0.0, "");
    assert_eq!(spec.read_value_text("-1.5"), Ok(-1.5));
    assert_eq!(spec.read_value_text("\u{2212}1.5"), Ok(-1.5));
    let floor = spec.reads_zero_as("\u{2212}\u{221e}");
    assert_eq!(floor.value_text(0.0), "\u{2212}\u{221e}");
    assert_eq!(floor.read_value_text(&floor.value_text(0.0)), Ok(0.0));
    assert_eq!(floor.read_value_text("\u{2212}0.5"), Ok(-0.5));
}

/// Every kind of value reads a number with either minus sign, after its
/// words are matched as written: a centred value, a mix, and a value in
/// whole units whose word for one holds the minus sign itself.
#[test]
fn each_kind_reads_either_minus_sign_after_its_words() {
    let tone = tone();
    assert_eq!(tone.read_value_text("\u{2212}0.4"), tone.read_value_text("-0.4"));
    assert_eq!(tone.read_value_text("\u{2212}0.4"), Ok(-0.4));
    let mix = ring_mix();
    assert_eq!(mix.read_value_text("\u{2212}0.25"), mix.read_value_text("-0.25"));
    assert!(mix.read_value_text("\u{2212}0.25").is_ok());
    let shift = param("shift", -4.0, 4.0, 0.0, "steps").reads_whole("\u{2212}step");
    assert_eq!(shift.read_value_text("1 \u{2212}step"), Ok(1.0));
    assert_eq!(shift.read_value_text("\u{2212}2 steps"), Ok(-2.0));
}

/// A signed value needs a range that runs below 0, and no names, words,
/// or note name, so a unipolar value never shows a plus.
#[test]
fn a_signed_value_runs_below_zero() {
    assert_eq!(param("offset", -1.0, 1.0, 0.0, "").signed().check_choices(), Ok(()));
    assert!(param("depth", 0.0, 1.0, 0.0, "").signed().check_choices().is_err());
    assert!(KEY.signed().check_choices().is_err());
    let named = param("mode", -1.0, 1.0, 0.0, "")
        .integer()
        .choices(&["Down", "Off", "Up"]);
    assert!(named.signed().check_choices().is_err());
}

/// Four instruments, with the first and the third held back.
const PICK: ParamSpec = param("pick", 0.0, 3.0, 1.0, "")
    .integer()
    .choices(&["A", "B", "C", "D"])
    .held_back(&[0, 2]);

/// A held choice keeps its place, its name, and its saved form. Only what is
/// offered leaves it out.
#[test]
fn a_held_choice_is_a_value_that_is_not_offered() {
    assert_eq!(PICK.offered_choices(), ["B", "D"]);
    assert_eq!(PICK.left_out_choices(), [0, 2]);
    assert_eq!(PICK.range_text(), "B or D");
    assert!(!PICK.holds_every_choice());
    assert_eq!(PICK.choice_name(2.0), Some("C"));
    assert_eq!(PICK.read_saved(&PICK.saved(2.0)), Ok(2.0));
    assert_eq!(PICK.clamp(0.0), 0.0);
    assert_eq!(PICK.value_names(), ["A", "B", "C", "D"]);
    assert_eq!(PICK.denormalize(0.0), 0.0, "a control still reaches every place");
}

/// With every choice held back, a list has nothing to leave out: whoever has
/// the module picks from all of them.
#[test]
fn every_choice_held_back_leaves_none_out() {
    let all = PICK.held_back(&[0, 1, 2, 3]);
    assert!(all.holds_every_choice());
    assert_eq!(all.offered_choices(), ["A", "B", "C", "D"]);
    assert!(all.left_out_choices().is_empty());
    assert_eq!(all.check_choices(), Ok(()));
    assert!(!param("plain", 0.0, 1.0, 0.0, "").holds_every_choice());
}

/// A hold that names no choice, names one twice, hides the default, or
/// meets a count filter is refused.
#[test]
fn a_hold_that_cannot_work_is_refused() {
    assert_eq!(PICK.check_choices(), Ok(()));
    for (spec, why) in [
        (PICK.held_back(&[4]), "no choice name"),
        (
            param("plain", 0.0, 1.0, 0.0, "").integer().held_back(&[0]),
            "no choice name",
        ),
        (PICK.held_back(&[0, 0]), "twice"),
        (PICK.held_back(&[1]), "the default is held back"),
        (PICK.choices_by_count("count", 2), "a count already picks"),
    ] {
        let refused = spec.check_choices().expect_err(why);
        assert!(refused.contains(why), "{refused}");
    }
}

/// A typed long time reads in seconds, and one too large for a parameter to
/// hold is refused, as any other number is.
#[test]
fn a_typed_long_time_past_any_number_is_refused() {
    let time = param("time", 60.0, 604_800.0, 600.0, "s");
    assert_eq!(time.parse_value_text("3 h 20 min"), Ok(12_000.0));
    let huge = format!("1{} min", "0".repeat(40));
    assert!(time.parse_value_text(&huge).is_err());
}
