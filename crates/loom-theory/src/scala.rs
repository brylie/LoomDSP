//! Scala scale files (`.scl`): a tuning written as text, one pitch per line.
//!
//! A file holds comment lines, which start with `!`, then a description
//! line, which may be empty, then the number of notes, then that many
//! pitches. A pitch with a point is cents (`701.955`, `408.`); without one it
//! is a ratio (`3/2`), or a whole number meaning that number over 1 (`2`).
//! Spaces and tabs before a pitch are ignored, and so is anything after it on
//! its line. The first note, 1/1 at 0 cents, is not written.
//!
//! LoomDSP reads what a [`Tuning`] can hold, and refuses the rest with the
//! line that broke the rule. These rules are LoomDSP's, not the format
//! text's:
//!
//! - The last pitch is the period, usually 2/1, the octave. This is the
//!   common reading of the format; its text does not say it.
//! - 1 to 64 notes ([`MAX_CLASSES`]). The format allows 0 notes, which is
//!   1/1 alone; LoomDSP needs a period, so it refuses that.
//! - Pitches in rising order, above 1/1, each above the one before, with the
//!   period above every other pitch. The format text says nothing on order.
//! - A period of at least [`MIN_PERIOD_CENTS`].
//! - No pitch above [`MAX_PITCH_CENTS`], and no ratio part past `u64`.
//! - Cents written as digits with a point and an optional sign: no exponent,
//!   `inf`, `nan`, or hex.
//!
//! Whitespace-only lines after the description are skipped, so a blank line
//! after the last pitch is not an extra pitch. Lines end in LF, CRLF, or a
//! lone CR. [`decode`] turns a file's bytes into text: UTF-8 with its byte
//! order mark dropped, or else Latin-1, which the format names for files.
//!
//! Source: the Huygens-Fokker Foundation, "Scala scale file format"
//! (<https://www.huygens-fokker.org/scala/scl_format.html>, read 2026-12-06).
//! Only the format's description was read, never a program's source (ADR-0018).
//! The rules on the period, limits, order, and blank lines are LoomDSP's own.

use crate::MAX_CLASSES;
use crate::tuning::{Tuning, cents};

/// The highest pitch a file may hold: 64 octaves, 76,800 cents. It keeps
/// every class and period finite and far inside `f64`, well above any real
/// tuning.
pub const MAX_PITCH_CENTS: f64 = 76_800.0;

/// The smallest period a file may have: 1 cent. *Why:* the quantiser counts
/// periods in an `i32`, and a tiny period would overflow that count and play
/// a wrong note. No real tuning comes near it.
pub const MIN_PERIOD_CENTS: f64 = 1.0;

/// The longest pitch, in characters, that is read. A longer one is not a
/// pitch. *Why:* a pitch is kept as it is written, so its length is bounded.
pub const MAX_PITCH_CHARS: usize = 64;

/// The most characters of a token an error holds, so a long line does not
/// travel in the error. One more than a message shows (80), so the message
/// can show that the token was cut.
pub const MAX_QUOTED_CHARS: usize = 81;

/// One pitch as the file writes it, and its cents above 1/1.
#[derive(Debug, Clone, PartialEq)]
pub struct Pitch {
    /// The pitch as written, with nothing around it.
    token: String,
    /// Its cents above 1/1.
    cents: f64,
}

impl Pitch {
    /// The pitch as written: `"3/2"`, `"701.955"`.
    #[inline]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Its cents above 1/1.
    #[inline]
    pub fn cents(&self) -> f64 {
        self.cents
    }
}

/// Why a token is not a pitch LoomDSP reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchError {
    /// It is not cents with a point, a ratio, or a whole number, or it is
    /// longer than [`MAX_PITCH_CHARS`].
    NotAPitch,
    /// A ratio over zero, such as `3/0`.
    ZeroDenominator,
    /// A ratio of zero, such as `0/1` or `0`.
    ZeroNumerator,
    /// A part of a ratio is past `u64`.
    NumberTooLarge,
    /// Above [`MAX_PITCH_CENTS`].
    AboveLimit,
}

/// Reads one pitch: cents with a point, a ratio, or a whole number. `token`
/// is the pitch alone, with no space around it. Both a file and a patch read
/// their pitches through this one function.
#[inline]
pub fn parse_pitch(token: &str) -> Result<Pitch, PitchError> {
    if token.is_empty() || token.chars().count() > MAX_PITCH_CHARS {
        return Err(PitchError::NotAPitch);
    }
    let cents = if token.contains('.') {
        cents_of(token)?
    } else {
        ratio_cents(token)?
    };
    if cents > MAX_PITCH_CENTS {
        return Err(PitchError::AboveLimit);
    }
    Ok(Pitch {
        token: token.to_owned(),
        cents,
    })
}

/// Cents written `[+-]digits.digits`, where either side of the point may be
/// empty but not both. A value too long for `f64` is infinite, and so above
/// the limit; nothing in the grammar gives NaN.
fn cents_of(token: &str) -> Result<f64, PitchError> {
    let unsigned = token.strip_prefix(['+', '-']).unwrap_or(token);
    let (whole, part) = unsigned.split_once('.').ok_or(PitchError::NotAPitch)?;
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(part) || (whole.is_empty() && part.is_empty()) {
        return Err(PitchError::NotAPitch);
    }
    token.parse::<f64>().map_err(|_| PitchError::NotAPitch)
}

/// A ratio `n/d`, or a whole number `n` for `n/1`, as cents. Each part is
/// digits only, so a ratio is never negative.
fn ratio_cents(token: &str) -> Result<f64, PitchError> {
    let (numerator, denominator) = token.split_once('/').unwrap_or((token, "1"));
    let part = |s: &str| -> Result<u64, PitchError> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PitchError::NotAPitch);
        }
        s.parse::<u64>().map_err(|_| PitchError::NumberTooLarge)
    };
    let (n, d) = (part(numerator)?, part(denominator)?);
    if d == 0 {
        return Err(PitchError::ZeroDenominator);
    }
    if n == 0 {
        return Err(PitchError::ZeroNumerator);
    }
    Ok(cents(n as f64 / d as f64))
}

/// Why a list of pitches makes no tuning, and which pitch broke the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// No pitches: a tuning needs a period.
    NoNotes,
    /// More than [`MAX_CLASSES`] pitches.
    TooManyNotes,
    /// The pitch at this index, counted from 0, is not above the one before
    /// it (1/1 for the first).
    NotRising(usize),
    /// The last pitch, the period, is not above every other pitch.
    PeriodNotHighest(usize),
    /// The period, at this index, is under [`MIN_PERIOD_CENTS`].
    PeriodTooSmall(usize),
}

/// The tuning of `pitches`: class 0 at 0 cents, each pitch but the last as a
/// class, and the last as the period.
#[inline]
pub fn tuning_of(pitches: &[Pitch]) -> Result<Tuning, BuildError> {
    if pitches.is_empty() {
        return Err(BuildError::NoNotes);
    }
    if pitches.len() > MAX_CLASSES {
        return Err(BuildError::TooManyNotes);
    }
    let last = pitches.len() - 1;
    let mut classes = [0.0; MAX_CLASSES];
    let mut before = 0.0;
    for (index, pitch) in pitches.iter().enumerate() {
        // A pitch is never NaN: its grammar has no way to write one.
        if pitch.cents <= before {
            return Err(if index == last && index > 0 {
                BuildError::PeriodNotHighest(index)
            } else {
                BuildError::NotRising(index)
            });
        }
        if index < last {
            classes[index + 1] = pitch.cents;
        }
        before = pitch.cents;
    }
    if pitches[last].cents < MIN_PERIOD_CENTS {
        return Err(BuildError::PeriodTooSmall(last));
    }
    // The checks above are those `from_cents` makes, so it never refuses here.
    Tuning::from_cents(&classes[..pitches.len()], pitches[last].cents).ok_or(BuildError::NotRising(last))
}

/// A Scala file LoomDSP can play.
#[derive(Debug, Clone, PartialEq)]
pub struct ScalaFile {
    /// The description line, as written, with its line end removed.
    description: String,
    /// The pitches, the period last.
    pitches: Vec<Pitch>,
    /// The tuning they make.
    tuning: Tuning,
}

impl ScalaFile {
    /// The description line, as written. It may be empty.
    #[inline]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The pitches, the period last.
    #[inline]
    pub fn pitches(&self) -> &[Pitch] {
        &self.pitches
    }

    /// The tuning the pitches make.
    #[inline]
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }
}

/// Why a file is refused, and the line, counted from 1, where it broke the
/// rule. Comment and blank lines count, as an editor shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScalaError {
    /// The line, or `None` for a fault of the whole file.
    pub line: Option<usize>,
    /// What was wrong.
    pub reason: ScalaReason,
}

/// What was wrong with a Scala file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalaReason {
    /// The bytes are not text: they hold a NUL.
    NotText,
    /// The line where the number of notes belongs is missing, or is not a
    /// whole number.
    NoCount,
    /// The number of notes is 0.
    NoNotes,
    /// The number of notes is past [`MAX_CLASSES`]: the number as written,
    /// at most [`MAX_QUOTED_CHARS`] characters.
    TooManyNotes(String),
    /// A pitch line that holds no pitch LoomDSP reads: the token as written,
    /// at most [`MAX_QUOTED_CHARS`] characters, and why.
    Pitch(String, PitchError),
    /// The first pitch is not above 1/1.
    NotAboveUnison,
    /// A pitch that is not above the one before it.
    NotRising,
    /// The last pitch, the period, is not above every other pitch.
    PeriodNotHighest,
    /// The period is under [`MIN_PERIOD_CENTS`].
    PeriodTooSmall,
    /// Fewer pitches than the file says.
    TooFewPitches {
        /// How many the file says.
        count: usize,
        /// How many follow.
        found: usize,
    },
    /// A pitch after as many as the file says.
    ExtraPitch {
        /// How many the file says.
        count: usize,
    },
}

/// A file's bytes as text: UTF-8 with its byte order mark dropped, or else
/// Latin-1, one character per byte. Bytes with a NUL are not text.
#[inline]
pub fn decode(bytes: &[u8]) -> Result<String, ScalaError> {
    if bytes.contains(&0) {
        return Err(ScalaError {
            line: None,
            reason: ScalaReason::NotText,
        });
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    Ok(match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    })
}

/// Reads a Scala file from its text. See the module's documentation for
/// what is read and what is refused.
#[inline]
pub fn parse(text: &str) -> Result<ScalaFile, ScalaError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let at = |line: usize, reason: ScalaReason| ScalaError {
        line: Some(line),
        reason,
    };
    // Each line with its number, comments left out.
    let mut lines = lines(text).filter(|(_, line)| !line.starts_with('!'));
    let mut last_line = 1;
    // The description is the first line that is not a comment, even when it
    // is empty: the format writes an empty line for no description.
    let Some((number, description)) = lines.next() else {
        return Err(at(last_line, ScalaReason::NoCount));
    };
    last_line = number;
    let mut lines = lines.filter(|(_, line)| !line.trim().is_empty());
    let Some((count_line, count)) = lines.next() else {
        return Err(at(last_line, ScalaReason::NoCount));
    };
    let count = count.trim();
    if count.is_empty() || !count.bytes().all(|b| b.is_ascii_digit()) {
        return Err(at(count_line, ScalaReason::NoCount));
    }
    let count = match count.parse::<usize>() {
        Ok(0) => return Err(at(count_line, ScalaReason::NoNotes)),
        Ok(count) if count <= MAX_CLASSES => count,
        _ => return Err(at(count_line, ScalaReason::TooManyNotes(quoted(count)))),
    };
    last_line = count_line;
    let mut pitches = Vec::with_capacity(count);
    let mut pitch_lines = Vec::with_capacity(count);
    for (number, line) in lines {
        let token = line.split_whitespace().next().unwrap_or("");
        if pitches.len() == count {
            return Err(at(number, ScalaReason::ExtraPitch { count }));
        }
        let pitch = parse_pitch(token).map_err(|error| at(number, ScalaReason::Pitch(quoted(token), error)))?;
        pitches.push(pitch);
        pitch_lines.push(number);
        last_line = number;
    }
    // The last line of the file, blank ones included.
    let end = lines_count(text).max(last_line);
    if pitches.len() < count {
        return Err(at(
            end,
            ScalaReason::TooFewPitches {
                count,
                found: pitches.len(),
            },
        ));
    }
    let tuning = tuning_of(&pitches).map_err(|error| match error {
        BuildError::NotRising(0) => at(pitch_lines[0], ScalaReason::NotAboveUnison),
        BuildError::NotRising(index) => at(pitch_lines[index], ScalaReason::NotRising),
        BuildError::PeriodNotHighest(index) => at(pitch_lines[index], ScalaReason::PeriodNotHighest),
        BuildError::PeriodTooSmall(index) => at(pitch_lines[index], ScalaReason::PeriodTooSmall),
        // The count's checks above come first.
        BuildError::NoNotes => at(count_line, ScalaReason::NoNotes),
        BuildError::TooManyNotes => at(count_line, ScalaReason::TooManyNotes(count.to_string())),
    })?;
    Ok(ScalaFile {
        description: description.to_owned(),
        pitches,
        tuning,
    })
}

/// At most [`MAX_QUOTED_CHARS`] characters of `token`.
fn quoted(token: &str) -> String {
    token.chars().take(MAX_QUOTED_CHARS).collect()
}

/// The lines of `text`, each with its number from 1, split at LF, CRLF, or a
/// lone CR. A line end at the very end starts no new line.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = Some(text);
    let mut number = 0;
    std::iter::from_fn(move || {
        let left = rest?;
        if left.is_empty() {
            rest = None;
            return None;
        }
        number += 1;
        match left.find(['\n', '\r']) {
            Some(end) => {
                let skip = if left[end..].starts_with("\r\n") { 2 } else { 1 };
                rest = Some(&left[end + skip..]);
                Some((number, &left[..end]))
            }
            None => {
                rest = None;
                Some((number, left))
            }
        }
    })
}

/// How many lines `text` has, as [`lines`] counts them, at least 1.
fn lines_count(text: &str) -> usize {
    lines(text).count().max(1)
}

#[cfg(test)]
mod tests;
