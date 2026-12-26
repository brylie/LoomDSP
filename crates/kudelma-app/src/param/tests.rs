use super::*;
use kudelma_modules::{distort, level, mix};

/// A parameter for test descriptors.
const fn param(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> kudelma_core::ParamSpec {
    kudelma_core::ParamSpec {
        name,
        label: name,
        description: "A test parameter.",
        min,
        max,
        default,
        unit,
        options: kudelma_core::ParamOptions::DEFAULT,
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
    assert_eq!(format(&GAIN, 0.25), "0.25", "a span of 20 needs no third decimal");
    assert_eq!(format_exact(&GAIN, 0.25), "0.250", "the typed field keeps its digits");
}

/// The UI's text for the Mixer's levels is what the spec shows, because this
/// is the function the inspector and the tile call (modulation.md, Parameter
/// mapping).
#[test]
fn the_mixer_levels_read_in_decibels() {
    let mixer = &mix::MIXER;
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
    assert_eq!(format_exact(&gain, -0.938), "\u{2212}0.938 dB");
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
const FINE: kudelma_core::ParamRange = kudelma_core::ParamRange::new(-0.01, 0.01);

/// On a span under 0.1 a linear value shows 4 decimals, so 0.0004 reads as
/// itself and not as "0.000" (control-ranges.md, Showing the value).
#[test]
fn a_fine_range_shows_four_decimals() {
    let fine = GAIN.in_range(FINE);
    assert_eq!(format(&fine, 0.0004), "0.0004");
    assert_eq!(format(&fine, 0.00041), "0.0004");
    assert_eq!(format(&fine, -0.01), "\u{2212}0.0100");
    assert_eq!(
        format(&param("drift", -10.0, 10.0, 0.0, "st").in_range(FINE), 0.0004),
        "0.0004 st"
    );
    // Under 0.01, which only an exposed range gives, it still shows 4.
    let finer = GAIN.in_range(kudelma_core::ParamRange::new(0.0, 0.001));
    assert_eq!(format(&finer, 0.0004), "0.0004");
}

/// Depth and Offset's depth on its finest range shows a depth of 0.002 as itself,
/// with its sign
/// (control-ranges.md, Showing the value; ADR-0072).
#[test]
fn scales_fine_range_shows_a_small_depth() {
    let depth = scale_factor();
    assert_eq!(depth.options.ranges[0], FINE, "the finest range comes first");
    assert_eq!(
        format(&depth.in_range(FINE), 0.002),
        "+0.0020",
        "signed, as a bipolar value"
    );
}

/// Depth and Offset's depth, which offers every control range from -0.01 to 0.01 up
/// to 0 to 10.
fn scale_factor() -> &'static kudelma_core::ParamSpec {
    kudelma_modules::ALL
        .iter()
        .find(|descriptor| descriptor.id == level::SCALE.id)
        .and_then(|scale| scale.params.iter().find(|spec| spec.name == "depth"))
        .expect("Depth and Offset's depth")
}

/// One 1% step of the knob, the arrow-key step, changes the text from any
/// place on the fine range and on every range Depth and Offset's depth offers
/// (control-ranges.md, Which step is visible).
#[test]
fn every_one_percent_step_changes_the_text() {
    let depth = scale_factor();
    assert!(!depth.options.ranges.is_empty(), "the depth offers ranges");
    for range in std::iter::once(FINE).chain(depth.options.ranges.iter().copied()) {
        let spec = depth.in_range(range);
        for step in 0..100 {
            let here = spec.denormalize(step as f32 / 100.0);
            let next = spec.denormalize((step + 1) as f32 / 100.0);
            assert_ne!(format(&spec, here), format(&spec, next), "{range} at step {step}");
        }
    }
}

/// A value shows the decimals of its parameter's larger bound, and at
/// least enough for a 1% step of the span, so every value of one parameter
/// reads alike: 0 to 1 and -1 to 1 show 2 decimals, -0.1 to 0.1 shows 3.
#[test]
fn a_parameters_values_read_alike() {
    let unit = GAIN.in_range(kudelma_core::ParamRange::new(0.0, 1.0));
    assert_eq!(format(&unit, 1.0), "1.00");
    assert_eq!(format(&unit, 0.25), "0.25");
    let both = GAIN.in_range(kudelma_core::ParamRange::new(-1.0, 1.0));
    assert_eq!(format(&both, 0.0), "0.00", "as on Remap, beside 1.00");
    assert_eq!(format(&both, -0.5), "\u{2212}0.50");
    let tenth = GAIN.in_range(kudelma_core::ParamRange::new(-0.1, 0.1));
    assert_eq!(format(&tenth, 0.05), "0.050");
    assert_eq!(format(&tenth, 0.0004), "0.000");
    let wide = GAIN.in_range(kudelma_core::ParamRange::new(-10.0, 10.0));
    assert_eq!(format(&wide, 5.0), "5.00");
    assert_eq!(format(&wide, 0.0), "0.00");
    assert_eq!(format(&GAIN, 0.0004), "0.00", "the full range too");
    let hertz = param("rate", 0.0, 1000.0, 1.0, "");
    assert_eq!(format(&hertz, 440.0), "440");
    assert_eq!(format(&hertz, 5.0), "5");
    assert_eq!(format_exact(&hertz, 5.0), "5.00", "the typed field keeps its digits");
}

/// A whole number shows no decimals on any range, fine or not.
#[test]
fn a_whole_number_shows_no_decimals_on_any_range() {
    let first = param("first", 0.0, 16.0, 1.0, "").integer();
    assert_eq!(format(&first, 1.0), "1");
    assert_eq!(
        format(&first.in_range(kudelma_core::ParamRange::new(1.0, 1.05)), 1.0),
        "1"
    );
    assert_eq!(
        format(&first.in_range(kudelma_core::ParamRange::new(0.0, 2.0)), 1.0),
        "1"
    );
}

/// A logarithmic or decibel parameter keeps today's text, even on a span
/// under 0.1.
#[test]
fn logarithmic_and_decibel_parameters_keep_todays_text() {
    let narrow = CUTOFF.in_range(kudelma_core::ParamRange::new(100.0, 100.05));
    assert_eq!(format(&narrow, 100.0), format(&CUTOFF, 100.0));
    assert_eq!(format_exact(&narrow, 100.0), "100.0 Hz");
    let low = CUTOFF.in_range(kudelma_core::ParamRange::new(0.5, 0.55));
    assert_eq!(format_exact(&low, 0.5004), "0.500 Hz");
    let level = param("level", 0.0, 2.0, 1.0, "").decibels();
    let narrow = level.in_range(kudelma_core::ParamRange::new(0.0, 0.05));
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
            assert!(
                !text.is_empty() && text.chars().count() <= 8,
                "{min} to {max}, {value}: {text:?}"
            );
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
        options: kudelma_core::ParamOptions::DEFAULT,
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
        options: kudelma_core::ParamOptions::DEFAULT,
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
        options: kudelma_core::ParamOptions::DEFAULT,
    }
    .centred(&kudelma_core::Centred {
        below: "Dark",
        centre: "Flat",
        above: "Thin",
        below_typed: "",
        above_typed: "",
    });
    assert_eq!(format(&spec, -0.4), "Dark 40%");
    assert_eq!(format(&spec, 0.0), "Flat");
    assert_eq!(format(&spec, 0.4), "Thin 40%");
    assert_eq!(format_exact(&spec, -0.4), "\u{2212}0.400");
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
    let times = kudelma_modules::ALL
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
    let spec = &distort::shaper::SHAPER.params[1];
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
    let spec = &distort::reducer::REDUCER.params[0];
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

/// A value just below 0 rounds to "0", never "-0", as an octave of -0.4
/// would on a sheet's widest-text cell.
#[test]
fn a_value_just_below_zero_reads_as_zero() {
    let octave = param("octave", -4.0, 4.0, 0.0, "").integer();
    assert_eq!(format(&octave, -0.4), "0");
    assert_eq!(format(&octave, -1.0), "\u{2212}1");
    assert!(!format(&GAIN, -0.0001).starts_with('-'));
}

/// A coefficient typed from a book shows its 4 decimals on the tile as in
/// the field, so the tile confirms what was typed: Biquad's "-1.8227".
#[test]
fn a_typed_coefficient_shows_its_digits() {
    let spec = param("back1", -2.0, 2.0, 0.0, "").typed(4);
    assert_eq!(format(&spec, -1.8227), "\u{2212}1.8227");
    assert_eq!(format(&spec, 1.0), "1.0000");
    assert_eq!(format_exact(&spec, -1.8227), "\u{2212}1.8227");
}

/// A choice's name shows a minus sign before a digit, and keeps a hyphen
/// inside a word: "-1 to 1" reads "−1 to 1", "ping-pong" stays.
#[test]
fn a_choice_shows_a_minus_sign() {
    assert_eq!(shown_name("-1 to 1"), "\u{2212}1 to 1");
    assert_eq!(shown_name("0 to 1"), "0 to 1");
    assert_eq!(shown_name("-10 to -1"), "\u{2212}10 to \u{2212}1");
    assert_eq!(shown_name("ping-pong"), "ping-pong");
    assert_eq!(shown_name("x-1"), "x-1");
}

/// A negative value shows the minus sign (U+2212), never a hyphen, so it
/// does not stand apart from a digit of one width and read as a dash: the
/// Envelope's curve at its minimum reads "−1.00". The field's exact text
/// uses it too and types back to the value, and a screen reader still gets
/// the negative number (ui-layer.md, section 8, rule 6).
#[test]
fn a_negative_value_uses_the_minus_sign() {
    let curve = param("curve", -1.0, 1.0, 0.0, "");
    let shown = format(&curve, -1.0);
    assert_eq!(shown, "\u{2212}1.00");
    assert!(!shown.contains('-'), "{shown:?}");
    let exact = format_exact(&curve, -0.25);
    assert_eq!(exact, "\u{2212}0.250");
    assert_eq!(curve.read_value_text(&exact), Ok(-0.25));
    assert_eq!(curve.read_value_text(&shown), Ok(-1.0));
    let position = curve.normalize(-1.0);
    assert_eq!(SliderNumber::parameter(&curve, position, None).value, -1.0);
}

/// A bipolar value shows its sign at every value, so 0 reads "+0.00"
/// beside "+0.50" and "−0.50" and a crossing of zero never hides
/// (module-faces.md, rule 8). A value just below 0 rounds to "+0.00",
/// never "−0.00". The field shows the plus too and types back. A whole
/// number at 0 is exactly 0, so it shows no sign: "0 st".
#[test]
fn a_bipolar_value_shows_its_sign() {
    let offset = param("offset", -1.0, 1.0, 0.0, "").signed();
    assert_eq!(format(&offset, 0.5), "+0.50");
    assert_eq!(format(&offset, 0.0), "+0.00");
    assert_eq!(format(&offset, -0.0001), "+0.00");
    assert_eq!(format(&offset, -0.5), "\u{2212}0.50");
    for value in [-1.0, -0.25, 0.0, 0.25, 1.0] {
        let exact = format_exact(&offset, value);
        assert!(!exact.starts_with(|c: char| c.is_ascii_digit()), "{exact:?}");
        assert_eq!(offset.read_value_text(&exact), Ok(value), "{exact:?}");
    }
    let semitones = param("shift", -24.0, 24.0, 0.0, "st").integer().signed();
    assert_eq!(format(&semitones, 0.0), "0 st");
    assert_eq!(format_exact(&semitones, 0.0), "0 st");
    let steps = param("steps", -24.0, 24.0, 0.0, "").integer().signed();
    assert_eq!(format(&steps, 0.0), "0");
    assert_eq!(format(&steps, 1.0), "+1");
    let fine = param("fine", -24.0, 24.0, 0.0, "st").signed();
    assert!(format(&fine, 0.0).starts_with("+0."), "it shows decimals");
    let level = param("level", -24.0, 24.0, 0.0, "dB").integer().signed();
    assert!(format(&level, 0.0).starts_with('+'), "a level keeps its sign");
    assert_eq!(format(&semitones, 7.0), "+7 st");
    assert_eq!(format(&semitones, -7.0), "\u{2212}7 st");
    assert_eq!(semitones.read_value_text("+7 st"), Ok(7.0));
}

/// A bipolar share reads as a signed percent, "+40%", "+0%", "−40%", and
/// types back.
#[test]
fn a_bipolar_percent_shows_its_sign() {
    let amount = param("amount", -1.0, 1.0, 0.0, "").percent().signed();
    assert_eq!(format(&amount, 0.4), "+40%");
    assert_eq!(format(&amount, 0.0), "+0%");
    assert_eq!(format(&amount, -0.4), "\u{2212}40%");
    for value in [-0.4, 0.0, 0.4] {
        let exact = format_exact(&amount, value);
        assert_eq!(amount.read_value_text(&exact), Ok(value), "{exact:?}");
    }
}

/// A value that cannot be negative never shows a plus: "0.50", "0.00".
#[test]
fn a_unipolar_value_shows_no_plus() {
    let depth = param("depth", 0.0, 1.0, 0.0, "");
    assert_eq!(format(&depth, 0.5), "0.50");
    assert_eq!(format(&depth, 0.0), "0.00");
    assert_eq!(format_exact(&depth, 0.5), "0.500");
    let share = param("share", 0.0, 1.0, 0.0, "").percent();
    assert_eq!(format(&share, 0.0), "0%");
    assert_eq!(format(&share, 0.4), "40%");
}

/// A signed level keeps its one sign, never "++": "+0.0 dB", "+3.0 dB".
#[test]
fn a_signed_level_has_one_sign() {
    let trim = param("trim", -24.0, 24.0, 0.0, "dB").signed();
    assert_eq!(format(&trim, 0.0), "+0.0 dB");
    assert_eq!(format(&trim, 3.0), "+3.0 dB");
    assert_eq!(format(&trim, -3.0), "\u{2212}3.0 dB");
}

/// Every signed parameter of every built-in module, on its own range and
/// on each control range it offers, shows a sign at its ends and at 0, but
/// a whole number shows none at 0 ("0 oct"), and the field's text types back to the very value (module-faces.md, rule 8).
#[test]
fn every_signed_value_types_back() {
    for descriptor in kudelma_modules::ALL {
        for param in descriptor.params.iter().filter(|param| param.options.signed) {
            let ranges = param.options.ranges.iter().map(|&range| param.in_range(range));
            for spec in std::iter::once(*param).chain(ranges) {
                for value in [spec.min, 0.0, spec.max].into_iter().filter(|&v| spec.clamp(v) == v) {
                    let id = format!("{}.{} on {} to {}", descriptor.id, param.name, spec.min, spec.max);
                    let shown = format(&spec, value);
                    let bare = shown.starts_with(|c: char| c.is_ascii_digit());
                    let counted = spec.options.integer && !spec.reads_as_percent() && spec.unit != "dB";
                    assert_eq!(bare, counted && value == 0.0, "{id}: {shown:?}");
                    let exact = format_exact(&spec, value);
                    assert_eq!(spec.read_value_text(&exact), Ok(value), "{id}: {exact:?}");
                }
            }
        }
    }
}

/// A signed parameter keeps its plus on a control range that does not run
/// below 0, such as Depth and Offset's depth on 0 to 1: the parameter is bipolar, so
/// its text reads alike on every range it offers.
#[test]
fn a_signed_value_keeps_its_plus_on_a_unipolar_range() {
    let depth = scale_factor().in_range(kudelma_core::ParamRange::new(0.0, 1.0));
    assert_eq!(format(&depth, 0.5), "+0.50");
}

/// A new Voice Spread starts on its finest range, where its starting amount
/// reads as itself and sits off the middle of the knob, so a player sees it
/// and can turn it.
#[test]
fn a_new_voice_spread_shows_its_amount() {
    use kudelma_modules::voice::{SPREAD, SPREAD_DEFAULT_RANGE};
    let amount = SPREAD
        .params
        .iter()
        .find(|p| p.name == "amount")
        .expect("Voice Spread has an amount");
    let knob = amount.in_range(SPREAD_DEFAULT_RANGE);
    assert_eq!(format(&knob, amount.default), "+0.0003");
    assert!(
        knob.normalize(amount.default) > 0.51,
        "the knob shows the amount off its middle"
    );
}

/// The Delay's Ping-pong shows "Off", "50%" and "Full" on its tile and in
/// its field, while its position, the number a screen reader gives, stays
/// the saved value.
#[test]
fn ping_pong_shows_its_words_and_keeps_its_number() {
    use kudelma_modules::fx::delay::DELAY;
    let spread = DELAY
        .params
        .iter()
        .find(|p| p.name == "spread")
        .expect("the Delay has a spread");
    for (value, text) in [(0.0, "Off"), (0.5, "50%"), (1.0, "Full")] {
        assert_eq!(format(spread, value), text);
        assert_eq!(format_exact(spread, value), text);
        assert_eq!(spread.normalize(value), value);
    }
}

/// A list draws the lines of each choice's icon and not the LFO's dot, which
/// the header keeps, and its shapes still differ (visual-system.md, Module
/// icons).
#[test]
fn a_list_leaves_out_the_dot() {
    use kudelma_modules::lfo::LFO;
    let spec = &LFO.params[kudelma_core::param_index!(LFO, "shape")];
    let icons = choice_icons(LFO.id, spec);
    assert_eq!(icons.len(), spec.options.choices.len());
    let lines: std::collections::BTreeSet<_> = icons.iter().map(|icon| icon.0).collect();
    assert_eq!(lines.len(), icons.len(), "each shape has its own wave");
    for (choice, (line, fill)) in spec.options.choices.iter().zip(icons) {
        let header = kudelma_style::choice_icon(LFO.id, choice).unwrap();
        assert_eq!((line, fill), (header.0, ""), "{choice}");
        assert!(!header.1.is_empty(), "{choice} keeps its dot in the header");
    }
}
