use super::*;

/// A parameter for test descriptors.
const fn param(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> loom_core::ParamSpec {
    loom_core::ParamSpec {
        name,
        label: name,
        description: "A test parameter.",
        min,
        max,
        default,
        unit,
        options: loom_core::ParamOptions::DEFAULT,
    }
}

const CUTOFF: ParamSpec = param("cutoff", 20.0, 20_000.0, 1_000.0, "Hz").logarithmic();
const GAIN: ParamSpec = param("gain", -10.0, 10.0, 1.0, "");

#[test]
fn whole_numbers_snap() {
    let channel = param("channel", 0.0, 16.0, 0.0, "").integer();
    assert_eq!(channel.denormalize(0.52), 8.0);
    assert_eq!(format(&channel, 3.0), "3");
    assert!((slider_step(&channel) - 1.0 / 16.0).abs() < 1e-6);
}

#[test]
fn whole_numbers_step_one_value_over_a_wide_range() {
    // The noise seed spans 1 to 65,535. One slider step is one seed.
    let seed = param("seed", 1.0, 65_535.0, 1.0, "").integer();
    assert!((slider_step(&seed) - 1.0 / 65_534.0).abs() < 1e-9);
}

/// A parameter that names its values shows the name, never the number.
#[test]
fn named_values_show_their_names() {
    let mode = param("mode", 0.0, 1.0, 0.0, "")
        .integer()
        .choices(&["Toggle", "Momentary"]);
    assert_eq!(format(&mode, 0.0), "Toggle");
    assert_eq!(format(&mode, 1.0), "Momentary");
    // Clamped and rounded first, as the engine does.
    assert_eq!(format(&mode, 0.7), "Momentary");
    assert_eq!(format(&mode, 5.0), "Momentary");
}

#[test]
fn formats_with_units() {
    assert_eq!(format(&CUTOFF, 1000.0), "1.0 kHz");
    assert_eq!(format(&CUTOFF, 600.4), "600 Hz");
    assert_eq!(format(&CUTOFF, 0.3), "0.30 Hz");
    assert_eq!(
        format_exact(&CUTOFF, 1000.0),
        "1000 Hz",
        "a value field keeps its precision"
    );
    assert_eq!(format(&GAIN, 0.25), "0.250");
}

/// The UI's text for the Mixer's levels is what the spec shows, because this
/// is the function the inspector and the tile call (modulation.md, Parameter
/// mapping).
#[test]
fn the_mixer_levels_read_in_decibels() {
    let mixer = loom_modules::ALL
        .iter()
        .find(|descriptor| descriptor.id == "loom.mix.mixer")
        .expect("the Mixer is built in");
    let level = mixer.params.iter().find(|spec| spec.name == "level1").expect("level1");
    assert_eq!(format(level, 1.0), "+0.0 dB");
    assert_eq!(format(level, 0.5), "−6.0 dB");
    assert_eq!(format(level, 0.0), "−∞ dB");
    assert_eq!(format(level, 2.0), "+6.0 dB");
}

/// A level has one format on a knob and on a face: one decimal, and its sign
/// when it can be negative (module-faces.md, rule 8). A value field keeps the
/// value's precision, and a screen reader's number is the text's.
#[test]
fn a_level_shows_one_decimal_and_its_sign() {
    let gain = param("gain", -24.0, 24.0, 0.0, "dB");
    for (value, text) in [
        (-0.938, "−0.9 dB"),
        (-12.0, "−12.0 dB"),
        (0.0, "+0.0 dB"),
        (-0.04, "+0.0 dB"),
        (6.04, "+6.0 dB"),
    ] {
        assert_eq!(format(&gain, value), text);
        assert_eq!(crate::faces::value_words(&gain, value), text, "a face says the same");
    }
    assert_eq!(format_exact(&gain, -0.938), "-0.938 dB");
    assert_eq!(spoken_value(&gain, -0.938), -0.9);
    let knee = param("knee", 0.0, 24.0, 6.0, "dB");
    assert_eq!(format(&knee, 6.0), "6.0 dB", "it is never negative");
}

/// A step of 1% changes a level's text, on its own range and on a narrow one
/// an exposed range gives (control-ranges.md, Which step is visible).
#[test]
fn every_one_percent_step_changes_a_levels_text() {
    // The last four are 10 dB wide, where a value can fall on a rounding
    // edge. The bounds of two of them stand a little more than 10 dB apart,
    // as single precision holds them.
    for (min, max) in [
        (-24.0, 24.0),
        (0.0, 10.0),
        (-60.0, 0.0),
        (0.0, 1.0),
        (0.0, 0.5),
        (0.0, 10.5),
        (-9.95, 0.05),
        (-9.75, 0.25),
        (-9.85, 0.15),
        (-35.15, -25.15),
    ] {
        let spec = param("gain", min, max, min, "dB");
        for step in 0..100 {
            let here = spec.denormalize(step as f32 / 100.0);
            let next = spec.denormalize((step + 1) as f32 / 100.0);
            assert_ne!(
                format(&spec, here),
                format(&spec, next),
                "{min} to {max} at step {step}"
            );
        }
    }
}

/// The range from -0.01 to 0.01, the finest Scale offers, and one a
/// sub-patch surface's exposed range can give (control-ranges.md, Showing
/// the value).
const FINE: loom_core::ParamRange = loom_core::ParamRange::new(-0.01, 0.01);

/// On a span under 0.1 a linear value shows 4 decimals, so 0.0004 reads as
/// itself and not as "0.000" (control-ranges.md, Showing the value).
#[test]
fn a_fine_range_shows_four_decimals() {
    let fine = GAIN.in_range(FINE);
    assert_eq!(format(&fine, 0.0004), "0.0004");
    assert_eq!(format(&fine, 0.00041), "0.0004");
    assert_eq!(format(&fine, -0.01), "-0.0100");
    assert_eq!(
        format(&param("drift", -10.0, 10.0, 0.0, "st").in_range(FINE), 0.0004),
        "0.0004 st"
    );
    // Under 0.01, which only an exposed range gives, it still shows 4.
    let finer = GAIN.in_range(loom_core::ParamRange::new(0.0, 0.001));
    assert_eq!(format(&finer, 0.0004), "0.0004");
}

/// Scale's factor on its finest range shows a depth of 0.002 as itself
/// (control-ranges.md, Showing the value; ADR-0072).
#[test]
fn scales_fine_range_shows_a_small_depth() {
    let factor = scale_factor();
    assert_eq!(factor.options.ranges[0], FINE, "the finest range comes first");
    assert_eq!(format(&factor.in_range(FINE), 0.002), "0.0020");
}

/// Scale's factor, which offers every control range from -0.01 to 0.01 up
/// to 0 to 10.
fn scale_factor() -> &'static loom_core::ParamSpec {
    loom_modules::ALL
        .iter()
        .find(|descriptor| descriptor.id == "loom.level.factor-offset")
        .and_then(|scale| scale.params.iter().find(|spec| spec.name == "factor"))
        .expect("Scale's factor")
}

/// One 1% step of the knob, the arrow-key step, changes the text from any
/// place on the fine range and on every range Scale's factor offers
/// (control-ranges.md, Which step is visible).
#[test]
fn every_one_percent_step_changes_the_text() {
    let factor = scale_factor();
    assert!(!factor.options.ranges.is_empty(), "the factor offers ranges");
    for range in std::iter::once(FINE).chain(factor.options.ranges.iter().copied()) {
        let spec = factor.in_range(range);
        for step in 0..100 {
            let here = spec.denormalize(step as f32 / 100.0);
            let next = spec.denormalize((step + 1) as f32 / 100.0);
            assert_ne!(format(&spec, here), format(&spec, next), "{range} at step {step}");
        }
    }
}

/// Every span of 0.1 or more keeps today's text: 0 to 1 shows "1.00", and
/// -0.1 to 0.1 shows 3 decimals.
#[test]
fn other_ranges_keep_todays_text() {
    let unit = GAIN.in_range(loom_core::ParamRange::new(0.0, 1.0));
    assert_eq!(format(&unit, 1.0), "1.00");
    assert_eq!(format(&unit, 0.25), "0.250");
    let tenth = GAIN.in_range(loom_core::ParamRange::new(-0.1, 0.1));
    assert_eq!(format(&tenth, 0.05), "0.050");
    assert_eq!(format(&tenth, 0.0004), "0.000");
    let wide = GAIN.in_range(loom_core::ParamRange::new(-10.0, 10.0));
    assert_eq!(format(&wide, 5.0), "5.00");
    assert_eq!(format(&GAIN, 0.0004), "0.000", "the full range too");
}

/// A whole number shows no decimals on any range, fine or not.
#[test]
fn a_whole_number_shows_no_decimals_on_any_range() {
    let first = param("first", 0.0, 16.0, 1.0, "").integer();
    assert_eq!(format(&first, 1.0), "1");
    assert_eq!(format(&first.in_range(loom_core::ParamRange::new(1.0, 1.05)), 1.0), "1");
    assert_eq!(format(&first.in_range(loom_core::ParamRange::new(0.0, 2.0)), 1.0), "1");
}

/// A logarithmic or decibel parameter keeps today's text, even on a span
/// under 0.1.
#[test]
fn logarithmic_and_decibel_parameters_keep_todays_text() {
    let narrow = CUTOFF.in_range(loom_core::ParamRange::new(100.0, 100.05));
    assert_eq!(format(&narrow, 100.0), format(&CUTOFF, 100.0));
    assert_eq!(format_exact(&narrow, 100.0), "100.0 Hz");
    let low = CUTOFF.in_range(loom_core::ParamRange::new(0.5, 0.55));
    assert_eq!(format_exact(&low, 0.5004), "0.500 Hz");
    let level = param("level", 0.0, 2.0, 1.0, "").decibels();
    let narrow = level.in_range(loom_core::ParamRange::new(0.0, 0.05));
    assert_eq!(format(&narrow, 1.0), format(&level, 1.0));
}

/// A span that is 0, a subnormal, as wide as `f32` allows, or not a
/// number gives a short string, never a panic: an exposed range comes from
/// a patch file and is checked only by `is_span` (control-ranges.md, Bad
/// spans).
#[test]
fn odd_spans_give_a_short_string() {
    let spans = [
        (0.5, 0.5),
        (0.0, 1e-45),
        (-3e38, 3e38),
        (f32::MIN, f32::MAX),
        (f32::NAN, 1.0),
        (0.0, f32::NAN),
        (0.0, f32::INFINITY),
        (1.0, 0.0),
    ];
    for (min, max) in spans {
        let spec = ParamSpec { min, max, ..GAIN };
        for value in [0.0, 0.0004, 0.5, -0.5, f32::NAN] {
            let text = format(&spec, value);
            assert!(!text.is_empty() && text.len() <= 8, "{min} to {max}, {value}: {text:?}");
        }
    }
    let subnormal = ParamSpec {
        min: 0.0,
        max: 1e-45,
        ..GAIN
    };
    assert_eq!(format(&subnormal, 0.0), "0.0000", "a tiny span is still a span");
    let flat = ParamSpec {
        min: 0.5,
        max: 0.5,
        ..GAIN
    };
    assert_eq!(format(&flat, 0.5), "0.500", "a span of 0 uses today's rules");
}

/// A position that is exactly a known value's own gives that value, and any
/// other gives what the mapping gives. The ends give the bounds.
#[test]
fn a_known_values_place_gives_that_value() {
    let spec = ParamSpec {
        name: "cutoff",
        label: "Cutoff",
        description: "A test parameter.",
        min: 20.0,
        max: 20_000.0,
        default: 1_000.0,
        unit: "Hz",
        options: loom_core::ParamOptions::DEFAULT,
    }
    .logarithmic();
    for hz in [50.0, 100.0, 800.0, 1_000.0, 12_000.0] {
        assert_eq!(value_at(&spec, spec.normalize(hz), &[440.0, hz]), hz);
    }
    assert_eq!(value_at(&spec, 0.25, &[1_000.0]), spec.denormalize(0.25));
    // Out of range, so it sits at the end, where the bound wins.
    assert_eq!(value_at(&spec, 1.0, &[30_000.0]), 20_000.0);
    assert_eq!(value_at(&spec, 0.0, &[1.0]), 20.0);
}

/// A gain is told in six digits, so the last bits that a position loses are not
/// read out.
#[test]
fn a_gain_is_told_in_six_digits() {
    let level = ParamSpec {
        name: "level",
        label: "Level",
        description: "A test parameter.",
        min: 0.0,
        max: 2.0,
        default: 1.0,
        unit: "",
        options: loom_core::ParamOptions::DEFAULT,
    }
    .decibels();
    assert_eq!(spoken_value(&level, 0.25f32.next_up()), 0.25);
    assert_eq!(spoken_value(&level, 0.123_456_7), 0.123_457);
}

/// A knob with a centre shows its words, and its value field holds the
/// number, so typing edits the value (delay-effect.md, rule 18).
#[test]
fn a_centred_knob_shows_its_words() {
    let spec = ParamSpec {
        name: "tone",
        label: "Tone",
        description: "Darkens or thins the repeats.",
        min: -1.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: loom_core::ParamOptions::DEFAULT,
    }
    .centred(&loom_core::Centred {
        below: "Dark",
        centre: "Flat",
        above: "Thin",
        below_typed: "",
        above_typed: "",
    });
    assert_eq!(format(&spec, -0.4), "Dark 40%");
    assert_eq!(format(&spec, 0.0), "Flat");
    assert_eq!(format(&spec, 0.4), "Thin 40%");
    assert_eq!(format_exact(&spec, -0.4), "-0.400");
}

/// A time reads in the one format for seconds on a knob, keeps every digit
/// in the value field in the same unit, and is told to a screen reader in seconds
/// (module-faces.md, rule 8 and The taps face).
#[test]
fn a_time_reads_in_the_one_format_for_seconds() {
    let time = param("time", 0.001, 2.0, 0.5, "s").logarithmic();
    assert_eq!(format(&time, 0.375), "375 ms");
    assert_eq!(format(&time, 0.00004), "0.04 ms");
    assert_eq!(format(&time, 0.0124), "12.4 ms");
    assert_eq!(format(&time, 1.5), "1.5 s");
    assert_eq!(format(&time, 0.9996), "1.0 s");
    assert_eq!(format_exact(&time, 0.3751), "375.1 ms");
    assert_eq!(format_exact(&time, 0.005), "5 ms", "the tile's unit, as \"5.0 ms\"");
    assert_eq!(format_exact(&time, 0.0), "0 ms");
    assert_eq!(format_exact(&time, 1.5), "1.5 s");
    assert_eq!(spoken_value(&time, 0.3751), 0.3751);
    let delay = param("delay", 0.0, 2.0, 0.0, "s");
    assert_eq!(format(&delay, 1.5), "1.50 s", "a linear span takes its decimals");
    assert_eq!(format(&delay, 0.0), "0 ms");
}

/// Every time in seconds the modules offer, on its full span and on each
/// control range: a linear one changes its text on each 1% step, the value
/// field's text types back to the very value, and a knob's text types back
/// to a value that shows the same text (control-ranges.md, Which
/// parameters; panel-widgets.md, Typing a value).
#[test]
fn every_time_steps_and_types_back() {
    let times = loom_modules::ALL
        .iter()
        .flat_map(|descriptor| descriptor.params.iter().map(move |spec| (descriptor.id, spec)))
        .filter(|(_, spec)| spec.unit == "s" && spec.options.choices.is_empty());
    let mut count = 0;
    for (id, spec) in times {
        count += 1;
        let ranges = std::iter::once(None).chain(spec.options.ranges.iter().copied().map(Some));
        for range in ranges {
            let spec = range.map_or(*spec, |range| spec.in_range(range));
            let name = format!("{id}.{} on {range:?}", spec.name);
            for step in 0..=100 {
                let here = spec.denormalize(step as f32 / 100.0);
                let text = format(&spec, here);
                let exact = format_exact(&spec, here);
                assert_eq!(spec.read_value_text(&exact), Ok(here), "{name}: {exact}");
                let typed = spec.read_value_text(&text).unwrap_or_else(|_| panic!("{name}: {text}"));
                assert_eq!(format(&spec, typed), text, "{name}: {text} typed back");
                if step < 100 && matches!(spec.options.mapping, ParamMapping::Linear) {
                    let next = format(&spec, spec.denormalize((step + 1) as f32 / 100.0));
                    assert_ne!(text, next, "{name} at step {step}");
                }
            }
        }
    }
    assert!(count > 10, "the modules offer times in seconds");
}

/// A drive that reads in dB is typed in dB: the value field holds the
/// knob's text to a tenth of a dB, and that text reads back to the value
/// within one dB step (shapers.md, Parameters).
#[test]
fn a_drive_in_db_types_and_reads_back_in_db() {
    let spec = &loom_modules::distort::shaper::SHAPER.params[1];
    assert_eq!(spec.name, "drive");
    assert_eq!(format(spec, 0.25), "+9 dB");
    assert_eq!(format_exact(spec, 0.25), "+9 dB");
    assert_eq!(format_exact(spec, 0.0), "0 dB");
    let text = format_exact(spec, 0.3);
    assert_eq!(text, "+10.8 dB");
    let back = spec.parse_value_text(&text).unwrap();
    assert!((back - 0.3).abs() <= 1.0 / 36.0, "{back}");
    assert_eq!(spec.parse_value_text(&format(spec, 0.25)).unwrap(), 0.25);
}

/// The Bit Reducer's Bits read in whole bits on the knob, "1 bit" at 1, and
/// the value field holds tenths that read back to the value (shapers.md,
/// Bit Reducer).
#[test]
fn bits_read_whole_and_type_in_tenths() {
    let spec = &loom_modules::distort::reducer::REDUCER.params[0];
    assert_eq!(spec.name, "bits");
    assert_eq!(format(spec, 8.0), "8 bits");
    assert_eq!(format(spec, 7.6), "8 bits");
    assert_eq!(format(spec, 1.0), "1 bit");
    assert_eq!(format_exact(spec, 7.6), "7.6 bits");
    assert_eq!(format_exact(spec, 8.0), "8 bits");
    assert_eq!(format_exact(spec, 1.0), "1 bit");
    assert_eq!(format_exact(spec, 1.04), "1 bit");
    for value in [1.0, 3.7, 7.6, 12.3, 24.0] {
        let back = spec.parse_value_text(&format_exact(spec, value)).unwrap();
        assert!((back - value).abs() < 1e-5, "{value} read back as {back}");
    }
}
