//! Text for numbers, notes, and gains, shared by parameters and displays.

use kudelma_dsp::decibels::{db_to_gain, gain_to_db};

/// Names joined as a sentence lists them: "A or B", "A, B, or C".
pub(super) fn list_text(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first, second] => format!("{first} or {second}"),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
    }
}

/// `text` with each hyphen before a digit, at the start or after a space,
/// as the true minus sign (U+2212), which is as wide as the plus: "-1 to 1"
/// reads "−1 to 1". A hyphen inside a word, as in "Low-pass", stays. Every
/// shown number goes through it, and every reader of typed text takes both.
pub fn minus_signs(text: &str) -> String {
    let mut shown = String::with_capacity(text.len() + 2);
    let mut previous = ' ';
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let minus = c == '-' && previous == ' ' && chars.peek().is_some_and(char::is_ascii_digit);
        shown.push(if minus { '\u{2212}' } else { c });
        previous = c;
    }
    shown
}

/// A plain number as the screen shows it, with the true minus sign below
/// 0: a port's range in the inspector, "−1 to 1".
pub fn shown_number(value: f32) -> String {
    minus_signs(&value.to_string())
}

/// A number as help text shows it: no trailing zeros, and 0 for -0, which
/// reads as 0 to people.
pub fn number_text(value: f32) -> String {
    if value == 0.0 {
        "0".to_string()
    } else {
        value.to_string()
    }
}

/// A gain as a player reads it: "−6.0 dB", "0.0 dB", "+6.0 dB", or "−∞ dB".
/// It uses the true minus sign, and [`ParamSpec::parse_value_text`](crate::ParamSpec::parse_value_text) reads
/// everything it writes.
pub fn decibel_text(gain: f32) -> String {
    if gain <= 0.0 {
        return "−∞ dB".to_string();
    }
    let db = (gain_to_db(gain) * 10.0).round() / 10.0;
    if db > 0.0 {
        format!("+{db:.1} dB")
    } else if db < 0.0 {
        format!("−{:.1} dB", -db)
    } else {
        // Rounding can leave -0.0, and "−0.0 dB" means nothing to a player.
        "0.0 dB".to_string()
    }
}

/// A gain in whole dB, as a drive reads: "0 dB", "+9 dB", "−6 dB", with the
/// true minus sign.
pub(super) fn whole_decibel_text(db: f32) -> String {
    let db = db.round();
    if db > 0.0 {
        format!("+{db} dB")
    } else if db < 0.0 {
        format!("−{} dB", -db)
    } else {
        "0 dB".to_string()
    }
}

/// A typed gain in decibels: what [`decibel_text`] writes, an ASCII minus,
/// or "-inf". A plain number is in dB too.
pub(super) fn parse_decibels(text: &str) -> Option<f32> {
    let text = text.trim().replace(',', ".").replace('−', "-").to_lowercase();
    let number = text.strip_suffix("db").unwrap_or(&text).trim_end();
    if matches!(number, "-inf" | "-∞") {
        return Some(0.0);
    }
    // Rust reads "NaN" and "inf" as numbers. A player never means them.
    number.parse::<f32>().ok().filter(|db| db.is_finite()).map(db_to_gain)
}

/// The names of the 12 notes from C, with sharps, for a note with no
/// chord behind it (panel-widgets.md, Note names).
pub const SHARP_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// The names of the 12 notes from C in the chord words' spelling, one for
/// each pitch class: a chord's root and the notes of a named chord
/// (panel-widgets.md, Note names).
pub const CHORD_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

/// A pitch as a note name and cents, with the true minus sign (U+2212) in
/// a low octave and in cents below the note: "C−1", "C4 −12¢". Pitch is 0.1 per octave, with 0.0 as
/// middle C (ADR-0007), which is C4, or note 60 in MIDI. Names are sharps
/// ([`SHARP_NAMES`]); a chord's notes take the chord's spelling through
/// [`note_text_in`].
pub fn note_text(pitch: f32) -> String {
    note_text_in(pitch, &SHARP_NAMES)
}

/// [`note_text`] with `names`, the 12 notes' names from C, so one form
/// serves every spelling: "Eb4" with the chord words' names.
pub fn note_text_in(pitch: f32, names: &[&str; 12]) -> String {
    let semitones = 60.0 + f64::from(pitch) * 120.0;
    let nearest = semitones.round();
    let cents = ((semitones - nearest) * 100.0).round() as i32;
    let note = nearest as i64;
    let name = names[note.rem_euclid(12) as usize];
    let octave = note.div_euclid(12) - 1;
    // An octave below 0 shows the true minus sign, "C−1"; typing reads
    // either sign ([`read_note_name`]).
    let octave = minus_signs(&octave.to_string());
    if cents == 0 {
        format!("{name}{octave}")
    } else {
        let sign = if cents < 0 { '\u{2212}' } else { '+' };
        format!("{name}{octave} {sign}{}¢", cents.unsigned_abs())
    }
}

/// [`note_text`], with the cents left out up to 5 cents from the note: "G4"
/// at 4 cents above it, "G4 +12¢" at 12. For a note of a tuning, where so
/// small a difference says nothing about which note plays.
pub fn near_note_text(pitch: f32) -> String {
    const CENTS_SHOWN: f64 = 5.0;
    let cents = (f64::from(pitch) * 12_000.0).round();
    let nearest = (cents / 100.0).round() * 100.0;
    if (cents - nearest).abs() > CENTS_SHOWN {
        note_text(pitch)
    } else {
        note_text((nearest / 12_000.0) as f32)
    }
}

/// A typed note name as semitones from middle C: "C4" is 0, "e4" is 4,
/// "C#3" and "Db3" are -11. A sharp is `#` or `♯`, a flat `b` or `♭`, and
/// the octave may be below 0, as "C-1". `None` for anything else.
pub fn read_note_name(text: &str) -> Option<f32> {
    let text = text.trim();
    let mut chars = text.chars();
    let base = match chars.next()?.to_ascii_lowercase() {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (shift, octave) = if let Some(octave) = rest.strip_prefix(['#', '♯']) {
        (1, octave)
    } else if let Some(octave) = rest.strip_prefix(['b', '♭']) {
        (-1, octave)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.trim().replace('−', "-").parse().ok()?;
    let semitones = (octave + 1) * 12 + base + shift - 60;
    Some(semitones as f32)
}

/// A share as a whole percent, the value times 100: 0.55 reads "55%". The
/// one rounding for a percent: the knob, a face's readout, and a spoken
/// line all call it, so a value never reads one way on the knob and
/// another in words. It works in double precision, and -0.001 reads "0%",
/// never "-0%". A share below 0 reads with the true minus sign, "−40%".
pub fn percent_text(value: f32) -> String {
    minus_signs(&format!("{}%", percent_points(value)))
}

/// A share in whole percentage points, as [`percent_text`] reads it: 0.55
/// gives 55. For words that use the number, as "Spread 70%: repeats
/// alternate sides", so the number and the text never disagree.
pub fn percent_points(value: f32) -> f64 {
    // Adding zero turns -0.0 into 0.0, so it never reads "-0%".
    (f64::from(value) * 100.0).round() + 0.0
}
