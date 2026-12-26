//! The words a face says: lists joined with "and", a value in its unit's one
//! format, and Spectrum's peak (module-faces.md, rule 8 and G8).

/// "a", "a and b", "a, b, and c".
pub(super) fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// `text` with its first letter capital.
pub(super) fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// A parameter's value in a face's one fixed format for its unit (rule 8;
/// navigator, 2026-12-02): a frequency as [`hz_words`], a level in dB as
/// its knob shows it, a time in the one format for seconds, and any other
/// number with two decimals and its unit.
/// So every face says a value of one unit the same way, whatever the knob's
/// range. A negative number shows the minus sign, as the knob does
/// ([`crate::param::with_minus_signs`]), and a signed value shows its
/// plus at 0 and above, as the knob does ([`crate::param::with_sign`]).
pub(crate) fn value_words(spec: &kudelma_core::ParamSpec, value: f32) -> String {
    crate::param::with_sign(spec, crate::param::with_minus_signs(&words_of(spec, value)))
}

/// [`value_words`] before its hyphens become minus signs.
fn words_of(spec: &kudelma_core::ParamSpec, value: f32) -> String {
    // A named choice reads its name, "1/8 dotted", and a percent in whole
    // points, "40%", as the spoken line says it (delay-effect.md, When the
    // face is built).
    if !spec.options.choices.is_empty() {
        return crate::param::format(spec, value);
    }
    // A mix with a named middle reads its knob's words, "70% ring".
    if spec.options.mix_words.is_some() {
        return crate::param::format(spec, value);
    }
    // A percent with words for its ends says them, "Off" and "Full", as
    // its knob does.
    if spec.options.percent {
        return spec.value_text(value);
    }
    match spec.unit {
        "" if spec.options.integer => crate::param::format(spec, value),
        "Hz" => hz_words(value),
        "dB" | "s" => crate::param::format(spec, value),
        "" => format!("{value:.2}"),
        unit => format!("{value:.2} {unit}"),
    }
}

/// A frequency in the face's spoken words: "220 Hz", "1.2 kHz".
pub(crate) fn hz_words(hz: f32) -> String {
    crate::param::hz_text(hz)
}

/// A level in the face's spoken words: "minus 12 dB", "0 dB".
fn db_words(db: f32) -> String {
    let rounded = db.round();
    if rounded < 0.0 {
        format!("minus {} dB", -rounded)
    } else {
        format!("{rounded} dB")
    }
}

/// Spectrum's words after its name: the peak, "Peak at 220 Hz, minus 12
/// dB.", or "Silent." before its first analysis and while nothing is above
/// the floor; then the settings that change the drawing, each only while it
/// is on (module-faces.md, Spectrum's face).
pub(crate) fn spectrum_words(peak: Option<[f32; 2]>, tilt: bool, hold: bool) -> Vec<String> {
    let mut words = vec![match peak {
        Some([hz, db]) => format!("Peak at {}, {}.", hz_words(hz), db_words(db)),
        None => "Silent.".to_string(),
    }];
    if tilt {
        words.push("Tilt 4.5 dB per octave.".to_string());
    }
    if hold {
        words.push("Hold on.".to_string());
    }
    words
}
