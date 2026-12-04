//! The names of audio files (`docs/design/module-data.md`, Buffer data).
//!
//! A patch names its audio as a folder next to it and a file in that folder. A
//! patch can come from anyone, so a name is checked when it is read and again
//! before anything is written, copied, or deleted.

use super::DataPlace;

/// Longest folder name, in bytes.
const MAX_FOLDER: usize = 100;
/// Longest file name, in bytes.
const MAX_FILE: usize = 200;
/// Longest middle of a name this app makes, before it is cut.
const MAX_MIDDLE: usize = 120;
/// What is kept of a middle that is cut.
const CUT_MIDDLE: usize = 60;
/// Length of `~` and the 16 digits of a hash.
const HASH: usize = 17;

/// The end of every audio folder's name.
pub const FOLDER_END: &str = ".audio";

/// The end of every audio file's name (ADR-0063).
pub const FILE_END: &str = ".flac";

/// A name that is not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadName;

/// The folder and the file of a reference, checked.
///
/// # Errors
///
/// A name that could reach outside the patch's folder, or that some system
/// does not accept.
pub fn split(reference: &str) -> Result<(&str, &str), BadName> {
    let (folder, file) = reference.split_once('/').ok_or(BadName)?;
    if folder_is_allowed(folder) && file_is_allowed(file) {
        Ok((folder, file))
    } else {
        Err(BadName)
    }
}

/// Checks a reference, as [`split`].
///
/// # Errors
///
/// As [`split`].
pub fn check(reference: &str) -> Result<(), BadName> {
    split(reference).map(|_| ())
}

/// Whether `name` is an audio folder's name: one plain name, as a player may
/// give a patch in any language.
pub fn folder_is_allowed(name: &str) -> bool {
    name.len() <= MAX_FOLDER
        && name.ends_with(FOLDER_END)
        && !name.starts_with('.')
        && !name.starts_with(' ')
        && !name.chars().any(is_unusable)
        && !is_reserved(name)
}

/// A character that a folder's name cannot have on some system, or that a
/// player cannot see.
fn is_unusable(c: char) -> bool {
    matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || is_hidden(c)
}

/// Whether `name` is an audio file's name.
pub fn file_is_allowed(name: &str) -> bool {
    name.len() <= MAX_FILE
        && name.ends_with(FILE_END)
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'%' | b'~' | b'.' | b'-'))
        && !is_reserved(name)
}

/// A character a player cannot see, or that changes how the text around it
/// reads: control characters, the direction marks, and the other invisible ones.
pub fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

/// Text from a file or a dialog as a message shows it: with no hidden
/// characters, and cut when it is long.
pub fn shown(text: &str) -> String {
    without_hidden(text, 80)
}

/// [`shown`] in quotes, with no quote inside: a name can read as a sentence, and the
/// quotes show where it ends.
pub fn quoted(text: &str) -> String {
    format!("\"{}\"", shown(&text.replace('"', "'")))
}

/// As [`shown`], but cut only when it is very long: a path, whose end says which file
/// it is, or a message of another part.
pub fn visible(text: &str) -> String {
    without_hidden(text, 4_096)
}

/// The first `most` characters of `text` that are not hidden.
fn without_hidden(text: &str, most: usize) -> String {
    let mut left = text.chars().filter(|&c| !is_hidden(c));
    let mut shown: String = left.by_ref().take(most).collect();
    if left.next().is_some() {
        shown.push('…');
    }
    shown
}

/// Whether Windows keeps this name for a device, whatever follows the dot.
fn is_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") {
        return true;
    }
    let Some(number) = upper.strip_prefix("COM").or_else(|| upper.strip_prefix("LPT")) else {
        return false;
    };
    matches!(
        number,
        "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}"
    )
}

/// The name of the audio folder of a patch file named `file`: the same with
/// `.audio` for `.ron`. A name that cannot be used as it is has `_` for its unusable
/// characters, and a long one is cut, so every patch can save its audio. Such a
/// name, and that of a file that does not end in `.ron`, ends in a hash of the
/// whole, so two patches never share a folder.
pub fn folder_of(file: &str) -> String {
    let stem = file.strip_suffix(".ron").unwrap_or(file);
    let longest = MAX_FOLDER - FOLDER_END.len();
    let mut kept: String = stem.chars().map(|c| if is_unusable(c) { '_' } else { c }).collect();
    if kept.is_empty() || kept.starts_with(['.', ' ']) || is_reserved(&kept) {
        kept.insert(0, '_');
    }
    // A name that looks like one this made gets a hash too.
    if kept == stem && file.len() > stem.len() && kept.len() <= longest && !ends_in_hash(&kept) {
        return kept + FOLDER_END;
    }
    while kept.len() > longest - HASH {
        kept.pop();
    }
    format!("{kept}~{:016x}{FOLDER_END}", fnv1a(file.as_bytes()))
}

/// Whether `name` ends in `~` and the 16 digits of a hash.
fn ends_in_hash(name: &str) -> bool {
    let end = name.len().checked_sub(HASH).and_then(|at| name.get(at..));
    end.and_then(|end| end.strip_prefix('~'))
        .is_some_and(|hash| hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The file name of one entry's audio: `a-<where>-<slot>.<n>.flac`. Everything
/// but ASCII letters and digits is written as `%` and two hexadecimal digits.
/// `<where>` is the module's ID; in a sub-patch, its definition's key, `.`, and
/// the ID; for a part a slot holds, with `.held.` and the module kind after it.
pub fn file_of(place: &DataPlace, n: u32) -> String {
    format!("a-{}.{n}{FILE_END}", middle(place))
}

/// The part of a file name that says whose audio it is. A long one is cut and
/// ends in a hash of the whole.
pub fn middle(place: &DataPlace) -> String {
    let id = place.module.to_string();
    let mut parts: Vec<&str> = place.definition.as_deref().into_iter().collect();
    parts.push(&id);
    if let Some(kind) = &place.held {
        parts.extend(["held", kind.as_str()]);
    }
    let encoded: Vec<String> = parts.iter().map(|part| encode(part)).collect();
    let middle = format!("{}-{}", encoded.join("."), encode(&place.slot));
    if middle.len() <= MAX_MIDDLE {
        return middle;
    }
    let whole = format!("{}-{}", parts.join("."), place.slot);
    format!("{}~{:016x}", &middle[..CUT_MIDDLE], fnv1a(whole.as_bytes()))
}

/// `text` with everything but ASCII letters and digits as `%XX`.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The 64-bit FNV-1a hash (Fowler, Noll, and Vo). Written out because a file
/// name must not change when Rust's own hash does.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The number in a file name of the form this app writes, or `None` for any
/// other name. A name that was cut may end inside a `%XX`.
pub fn number_in(file: &str) -> Option<u32> {
    if !file_is_allowed(file) {
        return None;
    }
    let (middle, number) = file.strip_prefix("a-")?.strip_suffix(FILE_END)?.rsplit_once('.')?;
    let plain = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
    let number: u32 = plain.then(|| number.parse().ok())??;
    let (body, hashed) = match middle.split_once('~') {
        Some((body, hash)) => (
            body,
            hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()) && body.len() == CUT_MIDDLE,
        ),
        None => (middle, middle.contains('-') && percents_are_whole(middle)),
    };
    let letters = body
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'%'));
    (hashed && letters && !body.is_empty()).then_some(number)
}

/// Whether every `%` is followed by two hexadecimal digits.
fn percents_are_whole(text: &str) -> bool {
    text.split('%').skip(1).all(|rest| {
        let digits = rest.as_bytes();
        digits.len() >= 2 && digits[..2].iter().all(u8::is_ascii_hexdigit)
    })
}

#[cfg(test)]
mod tests;
