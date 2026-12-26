//! A time in words, and a note length in words, as the delays' and the
//! reverb's readouts and spoken lines say them.

/// A time as the readout and the spoken line say it, in the one format for
/// seconds: "1.4 ms", "16.0 ms", "375 ms", "8.0 s" (module-faces.md, The
/// taps face; delay-effect.md, Panel; reverb.md, Panel).
pub(crate) fn time_text(seconds: f32) -> String {
    kudelma_core::seconds_text(f64::from(seconds), None)
}

/// A note's name in spoken words: "1/8 dotted" is "a dotted eighth".
pub(crate) fn note_words(name: &str) -> String {
    let (length, kind) = match name.split_once(' ') {
        Some((length, rest)) if length.contains('/') => (length, rest),
        _ => (name, ""),
    };
    let length = match (length, name) {
        ("1/2", _) => "half",
        ("1/4", _) => "quarter",
        ("1/8", _) => "eighth",
        ("1/16", _) => "sixteenth",
        ("1/32", _) => "thirty-second",
        (_, bar) => {
            return match bar.strip_prefix("1 bar").map(str::trim) {
                Some("dotted") => "a dotted bar".to_string(),
                Some("triplet") => "a bar triplet".to_string(),
                // "1 bar", "4 bars", and "4 bars dotted" say themselves.
                _ => bar.to_string(),
            };
        }
    };
    match kind {
        "dotted" => format!("a dotted {length}"),
        "triplet" => format!("{} {length} triplet", article(length)),
        _ => format!("{} {length}", article(length)),
    }
}

/// "an" before a vowel sound, else "a".
fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}

#[cfg(test)]
mod tests;
