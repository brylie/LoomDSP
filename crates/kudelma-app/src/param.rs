//! Slider steps and text for parameters. The mapping between values and
//! slider positions is `ParamSpec::normalize` and `denormalize` in
//! `kudelma-core`, shared with the engine's modulation.

use kudelma_core::{ParamMapping, ParamSpec};

/// The first of `known` that sits exactly at `position`. A value's place rounds,
/// so going there and back can move its last bits, and 1000 Hz would come back as
/// 999.99994 Hz. `known` holds the values a control can return to, such as its
/// default. The ends are the bounds, and take no known value.
pub fn known_at(spec: &ParamSpec, position: f32, known: &[f32]) -> Option<f32> {
    let inside = position > 0.0 && position < 1.0;
    known
        .iter()
        .copied()
        .find(|&value| inside && spec.clamp(value) == value && spec.normalize(value) == position)
}

/// The value at `position`: the known one that sits there ([`known_at`]), or else
/// what the mapping gives.
pub fn value_at(spec: &ParamSpec, position: f32, known: &[f32]) -> f32 {
    known_at(spec, position, known).unwrap_or_else(|| spec.denormalize(position))
}

/// Slider step in slider positions (0 to 1). Whole-number parameters move
/// one value per step, so the slider snaps to them.
pub fn slider_step(spec: &ParamSpec) -> f32 {
    if spec.options.integer && spec.max > spec.min {
        1.0 / (spec.max - spec.min)
    } else {
        0.001
    }
}

/// A linear parameter whose span (`max - min`) is under this shows
/// [`FINE_DIGITS`] decimals, so one 1% step of a span of 0.01 or more
/// changes the text (control-ranges.md, Showing the value).
const FINE_SPAN: f64 = 0.1;

/// Decimals on a span under [`FINE_SPAN`].
const FINE_DIGITS: usize = 4;

/// Most decimals any value shows. The rule never asks for more than
/// [`FINE_DIGITS`]; this guards against a span it cannot otherwise reach.
const MAX_DIGITS: usize = 6;

/// Value with a sensible number of digits and its unit, or its choice name
/// when the parameter names its values (panels.md, Choice names).
///
/// The span comes from `spec`, so callers pass the ranged spec
/// (`ParamSpec::in_range`, as `Node::spec` gives it). A linear parameter
/// on a span under 0.1 shows 4 decimals; otherwise the value's size picks
/// them, as it always has (control-ranges.md, Showing the value).
///
/// A negative number shows the minus sign (U+2212), never a hyphen, so
/// beside a digit of one width it does not stand apart and read as a dash
/// ([`with_minus_signs`]).
///
/// A signed parameter shows its sign at 0 and above too, "+0.00", but a
/// signed whole number shows none at 0, "0 oct" ([`with_sign`]).
pub fn format(spec: &ParamSpec, value: f32) -> String {
    with_sign(spec, with_minus_signs(&format_text(spec, value)))
}

/// `text` with a plus before it when the parameter is signed and the text
/// starts with a digit, so a bipolar value reads "+0.50" and "+0.00" beside
/// "−0.50" (module-faces.md, rule 8; `ParamSpec::signed`). Text that starts
/// with a sign or a word keeps it, and a value that cannot be negative
/// never shows a plus. A share of a narrower range on a front panel, "10%",
/// is a place from 0% to 100% and takes no sign. A whole number at 0 is
/// exactly 0, so it hides no crossing and shows no plus: "0 oct", "0 st". A
/// percent and a level keep theirs. `ParamSpec::read_value_text` reads the
/// plus back.
pub(crate) fn with_sign(spec: &ParamSpec, text: String) -> String {
    let signed = spec.options.signed && !spec.options.share_of_range;
    let counted = spec.options.integer && !spec.reads_as_percent() && spec.unit != "dB";
    let exactly_zero = counted && (text == "0" || text.starts_with("0 "));
    if signed && !exactly_zero && text.starts_with(|c: char| c.is_ascii_digit()) {
        format!("+{text}")
    } else {
        text
    }
}

/// The value as a hover text and a screen reader say it: [`format()`],
/// then for a share of a way that way, "70% A" (`ParamSpec::share_of`;
/// module-faces.md, The fork form).
pub fn words(spec: &ParamSpec, value: f32) -> String {
    spec.value_words(&format(spec, value))
}

/// A range's end as [`format()`] shows it, but with no plus: a range in
/// words reads "−1.00 to 1.00", since a range does not move and "+1" at its
/// end reads oddly (designer, 2026-12-21; panel-widgets.md, Number).
pub fn range_end(spec: &ParamSpec, value: f32) -> String {
    let mut unsigned = *spec;
    unsigned.options.signed = false;
    format(&unsigned, value)
}

/// [`format()`] before its hyphens become minus signs.
fn format_text(spec: &ParamSpec, value: f32) -> String {
    // A note reads as its name, "E4", and 0 may read as a word, "All"
    // (`ParamSpec::reads_as_note`, `ParamSpec::reads_zero_as`).
    if spec.options.note_name || (spec.options.zero_word.is_some() && value == 0.0) {
        return spec.value_text(value);
    }
    // A value with a centre reads in its words, "Dark 40%" (delay-effect.md,
    // rule 18). The value field still holds the number, so typing edits it.
    if spec.options.centred.is_some() {
        return spec.value_text(value);
    }
    // A mix with a named middle reads in its words, "70% ring"
    // (`ParamSpec::mix_words`; shapers.md, Ring Modulator).
    if spec.options.mix_words.is_some() {
        return spec.value_text(value);
    }
    // A 0-to-1 value that is a gain reads in whole dB, "+9 dB"
    // (`ParamSpec::reads_in_db`; shapers.md, Parameters).
    if spec.db_span().is_some() {
        return spec.value_text(value);
    }
    // A value that moves smoothly but reads in whole units, "8 bits"
    // (`ParamSpec::reads_whole`; shapers.md, Bit Reducer).
    if spec.options.whole_one.is_some() {
        return spec.value_text(value);
    }
    // A frequency has one format wherever it shows, a knob's or a face's
    // (module-faces.md, rule 8; G8, G17).
    if spec.unit == "Hz" && spec.options.choices.is_empty() {
        return hz_text(value);
    }
    // So has a level (rule 8; control-ranges.md, Showing the value).
    if let Some(text) = db_text(spec, value) {
        return text;
    }
    // And a time (rule 8; module-faces.md, The taps face).
    if is_seconds(spec) {
        return kudelma_core::seconds_text(f64::from(value), seconds_step(spec));
    }
    format_digits(spec, value, shown_digits(spec, value))
}

/// The decimals a value shows on a tile: those of its parameter's larger
/// bound, and at least enough that one 1% step of the span changes the
/// text, so every value of one parameter reads alike: Remap's "+0.00"
/// beside "+1.00" on -1 to 1 (control-ranges.md, The rule). A whole number,
/// a span under [`FINE_SPAN`], and a bad span keep [`digits`]. The typed
/// field keeps every digit ([`format_exact`]).
fn shown_digits(spec: &ParamSpec, value: f32) -> usize {
    let digits = digits(spec, value);
    let span = f64::from(spec.max) - f64::from(spec.min);
    let linear = matches!(spec.options.mapping, ParamMapping::Linear);
    let typed = spec.options.typed_digits.is_some();
    if spec.options.integer || typed || !linear || !span.is_finite() || span < FINE_SPAN {
        return digits;
    }
    let bound = spec.min.abs().max(spec.max.abs());
    // In f64 and with a little room, so a step of exactly 0.01 or 0.1 is
    // not pushed one decimal finer by rounding.
    let needed = (-(span / 100.0).log10() - 1e-9).ceil().max(0.0) as usize;
    size_digits(bound).max(needed).min(digits)
}

/// Whether a parameter is a time in seconds, with no names or words of its
/// own, so it reads in the one format for seconds.
fn is_seconds(spec: &ParamSpec) -> bool {
    spec.unit == "s" && spec.options.choices.is_empty() && !spec.reads_as_percent()
}

/// One 1% step of a linear time's span, so each band of the format shows
/// the decimals that make the step change the text (control-ranges.md,
/// Which parameters). `None` for any other mapping, and for a span that is
/// not finite or not above 0: an exposed range comes from a patch file.
fn seconds_step(spec: &ParamSpec) -> Option<f64> {
    let span = f64::from(spec.max) - f64::from(spec.min);
    (matches!(spec.options.mapping, ParamMapping::Linear) && span.is_finite() && span > 0.0).then_some(span / 100.0)
}

/// The widest span, in dB, whose 1% step may not change a text with one
/// decimal: 10 dB, and as much more as two single-precision bounds that
/// stand 10 dB apart can differ from that.
const DB_SPAN: f64 = 10.001;

/// Whether a parameter is in dB, with no names and a span wide enough for
/// one decimal. On a narrower one, which only an exposed range gives, the
/// text keeps its digits, so a 1% step still changes it.
fn is_short_db(spec: &ParamSpec) -> bool {
    spec.unit == "dB" && spec.options.choices.is_empty() && f64::from(spec.max) - f64::from(spec.min) > DB_SPAN
}

/// A level in the one format a knob and a face share, with one decimal:
/// "−46.6 dB". A level that can be negative always shows its sign, so 0 is
/// "+0.0 dB" (module-faces.md, rule 8). The minus is the one a gain in
/// decibels shows (`ParamSpec::value_text`). `None` for a parameter that is
/// no level.
fn db_text(spec: &ParamSpec, value: f32) -> Option<String> {
    if spec.options.mapping.reads_in_decibels() {
        let text = spec.value_text(value);
        // A gain of 1 comes with no sign.
        return Some(match text.starts_with(|c: char| c.is_ascii_digit()) {
            true => format!("+{text}"),
            false => text,
        });
    }
    if !is_short_db(spec) {
        return None;
    }
    let tenths = db_rounded(value);
    let sign = if tenths < 0.0 {
        "−"
    } else if spec.min < 0.0 {
        "+"
    } else {
        ""
    };
    Some(format!("{sign}{:.1} dB", tenths.abs()))
}

/// A level rounded as [`db_text`] shows it. Never minus zero.
fn db_rounded(db: f32) -> f32 {
    (db * 10.0).round() / 10.0 + 0.0
}

/// A frequency in the one format a knob and a face share: kilohertz with
/// one decimal from 1 kHz, "1.2 kHz", whole hertz from 10 Hz, "600 Hz", and
/// two decimals below, as a slow LFO's "0.30 Hz" (module-faces.md, rule 8).
pub(crate) fn hz_text(hz: f32) -> String {
    let hz = hz_rounded(hz);
    if hz >= 1_000.0 {
        format!("{:.1} kHz", hz / 1_000.0)
    } else if hz >= 10.0 {
        format!("{hz:.0} Hz")
    } else {
        format!("{hz:.2} Hz")
    }
}

/// A frequency rounded as [`hz_text`] shows it, so a screen reader's number
/// is the text's.
fn hz_rounded(hz: f32) -> f32 {
    let step = if hz >= 1_000.0 {
        100.0
    } else if hz >= 10.0 {
        1.0
    } else {
        0.01
    };
    (hz / step).round() * step
}

/// [`format()`] with the precision the value's size gives, in the
/// parameter's own unit: what a value field shows for typing, so the
/// text a player edits is the value, not its rounding. A share of a
/// narrower range is in whole percents (panels.md, Values on the front
/// panel).
///
/// A negative number shows the minus sign, as [`format()`] does, and
/// `ParamSpec::read_value_text` reads it back.
pub fn format_exact(spec: &ParamSpec, value: f32) -> String {
    with_sign(spec, with_minus_signs(&exact_text(spec, value)))
}

/// [`format_exact`] before its hyphens become minus signs.
fn exact_text(spec: &ParamSpec, value: f32) -> String {
    // Only a parameter with names is asked, because naming clamps the
    // value, and a clamp to bounds that are not a span would panic.
    if let Some(name) = Some(spec)
        .filter(|spec| !spec.options.choices.is_empty())
        .and_then(|spec| spec.choice_name(value))
    {
        return shown_name(name);
    }
    if spec.reads_as_percent()
        || spec.options.mapping.reads_in_decibels()
        || spec.options.note_name
        || (spec.options.zero_word.is_some() && value == 0.0)
    {
        return spec.value_text(value);
    }
    // A time keeps every digit it has, so the field holds the value and not
    // the rounding of a band, in the unit the knob shows: "375.1 ms", "5 ms",
    // "1.5 s" (module-faces.md, rule 8).
    if is_seconds(spec) {
        return seconds_exact(value);
    }
    // A value that reads in dB is typed in dB: the knob's text, to a tenth
    // of a dB, "+9 dB" or "+10.8 dB", which `parse_value_text` reads back.
    if let Some(span) = spec.db_span() {
        let db = (span * value * 10.0).round() / 10.0 + 0.0;
        return if db > 0.0 {
            format!("+{db} dB")
        } else if db < 0.0 {
            format!("−{} dB", -db)
        } else {
            "0 dB".to_string()
        };
    }
    // A value that reads in whole units is typed in tenths of them, "7.6
    // bits", as a value in dB is, so the field shows where it is between
    // two whole units, and `parse_value_text` reads it back.
    if let Some(one) = spec.options.whole_one {
        return spec.whole_text(one, (value * 10.0).round() / 10.0);
    }
    format_digits(spec, value, digits(spec, value))
}

/// The icon of each choice of parameter `spec` of the module with ID
/// `module`, in the order of its names, or none unless every one has an
/// icon: the choices that pick the module's icon (ADR-0110). Only the lines
/// are drawn: the dot that tells an LFO from an Oscillator in a header hides
/// the middle of the wave at a list's size (visual-system.md, Module icons).
pub(crate) fn choice_icons(module: &str, spec: &ParamSpec) -> Vec<kudelma_style::Icon> {
    if kudelma_style::icon_param(module) != Some(spec.name) {
        return Vec::new();
    }
    spec.value_names()
        .iter()
        .map(|name| kudelma_style::choice_icon(module, name).map(|(line, _)| (line, "")))
        .collect::<Option<_>>()
        .unwrap_or_default()
}

/// A choice's name as the screen shows it, with [`with_minus_signs`]: "-1
/// to 1" reads "−1 to 1". The patch file keeps the name as written
/// (ADR-0092).
pub(crate) fn shown_name(name: &str) -> String {
    with_minus_signs(name)
}

/// `text` with each hyphen before a digit as the minus sign
/// ([`kudelma_core::minus_signs`]). A hyphen inside a word, as in "Low-pass",
/// stays.
pub(crate) fn with_minus_signs(text: &str) -> String {
    kudelma_core::minus_signs(text)
}

/// The plain number `value` with `digits` decimals and the spec's unit,
/// for a parameter with no names, words, or format of its own.
fn format_digits(spec: &ParamSpec, value: f32, digits: usize) -> String {
    if let Some(name) = Some(spec)
        .filter(|spec| !spec.options.choices.is_empty())
        .and_then(|spec| spec.choice_name(value))
    {
        return shown_name(name);
    }
    if spec.reads_as_percent()
        || spec.options.mapping.reads_in_decibels()
        || spec.options.note_name
        || (spec.options.zero_word.is_some() && value == 0.0)
        || is_seconds(spec)
        || spec.db_span().is_some()
        || spec.options.whole_one.is_some()
    {
        return exact_text(spec, value);
    }
    let number = format!("{value:.digits$}");
    // A value just below 0 rounds to 0, never "-0".
    let number = match number.strip_prefix('-') {
        Some(rest) if rest.parse::<f64>().is_ok_and(|n| n == 0.0) => rest.to_string(),
        _ => number,
    };
    if spec.unit.is_empty() {
        number
    } else {
        format!("{number} {}", spec.unit)
    }
}

/// A time with every digit it has: in milliseconds below 1 s, as the one
/// format for seconds writes it, with the fewest decimals that type back to
/// the very value, and in seconds from 1 s. From a minute it is the knob's
/// text, "3 h 20 min", where that types back to the very value. Zero is
/// "0 ms".
fn seconds_exact(value: f32) -> String {
    let value = value + 0.0;
    if value.abs() < 1.0 {
        let ms = f64::from(value) * 1000.0;
        for decimals in 0..=9 {
            let text = format!("{ms:.decimals$}");
            // As `ParamSpec::read_value_text` reads "ms": in double
            // precision, rounded once.
            if text.parse::<f64>().is_ok_and(|typed| (typed * 0.001) as f32 == value) {
                return format!("{text} ms");
            }
        }
    }
    if value >= 60.0 {
        let text = kudelma_core::seconds_text(f64::from(value), None);
        if kudelma_core::read_long_time(&text).is_some_and(|typed| typed as f32 == value) {
            return text;
        }
    }
    format!("{} s", decimal(value))
}

/// The number a screen reader reports in parameter units. Use the same
/// rounding as the widget, except for decibels, which display a different unit.
pub(crate) fn spoken_value(spec: &ParamSpec, value: f32) -> f64 {
    if spec.options.mapping.reads_in_decibels() {
        // A gain has no unit to round to. Six digits drop the last bits that a
        // position loses, so 0.25 is never read out as 0.25000003.
        return format!("{value:.5e}").parse().expect("formatted float");
    }
    if spec.unit == "Hz" && spec.options.choices.is_empty() {
        return decimal(hz_rounded(value));
    }
    if is_short_db(spec) {
        return decimal(db_rounded(value));
    }
    // A time's text changes its unit and decimals by band, so the number
    // is the value itself, in seconds.
    if is_seconds(spec) {
        return decimal(value + 0.0);
    }
    let digits = digits(spec, value);
    let scale = 10_f64.powi(digits as i32);
    (f64::from(value) * scale).round_ties_even() / scale
}

/// Widens the shortest decimal spelling, so a single-precision bound does
/// not acquire extra spoken digits.
pub(crate) fn decimal(value: f32) -> f64 {
    value.to_string().parse().expect("formatted float")
}

/// Decimals for `value` of a parameter that is not a choice or in
/// decibels. A whole number shows none. Otherwise the value's size gives
/// the floor, and a linear parameter on a fine span shows at least
/// [`FINE_DIGITS`]. The span is worked out in `f64`, so two finite `f32`
/// bounds cannot overflow, and a span that is not finite or not above 0
/// keeps the floor: an exposed range comes from a patch file, so the span
/// is not trusted.
fn digits(spec: &ParamSpec, value: f32) -> usize {
    if spec.options.integer {
        return 0;
    }
    if let Some(typed) = spec.options.typed_digits {
        return usize::from(typed).min(MAX_DIGITS);
    }
    let floor = size_digits(value);
    let span = f64::from(spec.max) - f64::from(spec.min);
    let fine =
        matches!(spec.options.mapping, ParamMapping::Linear) && span.is_finite() && span > 0.0 && span < FINE_SPAN;
    let digits = if fine { floor.max(FINE_DIGITS) } else { floor };
    digits.min(MAX_DIGITS)
}

/// Decimals from the value's size alone: 0 for 1,000 and up, 1 from 100,
/// 2 from 1, and 3 below 1.
fn size_digits(value: f32) -> usize {
    match value.abs() {
        v if v >= 1000.0 => 0,
        v if v >= 100.0 => 1,
        v if v >= 1.0 => 2,
        _ => 3,
    }
}

/// A slider's number and range, in the units the user sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SliderNumber {
    /// The value now.
    pub value: f64,
    /// The lowest value.
    pub min: f64,
    /// The highest value.
    pub max: f64,
    /// The amount one Increment moves, when it is one amount everywhere.
    pub step: Option<f64>,
}

impl SliderNumber {
    /// A parameter slider in native units, shared by the inspector and tile.
    pub(crate) fn parameter(spec: &ParamSpec, position: f32, share: Option<f32>) -> Self {
        let min = decimal(spec.min);
        let max = decimal(spec.max);
        let step = share
            .filter(|_| spec.options.mapping == ParamMapping::Linear)
            .map(|share| decimal(((max - min) * decimal(share)) as f32))
            .filter(|step| step.is_finite() && *step > 0.0);
        Self {
            value: spoken_value(spec, spec.denormalize(position)).clamp(min, max),
            min,
            max,
            step,
        }
    }
}

#[cfg(test)]
mod tests;
