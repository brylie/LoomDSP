//! Data that a patch file holds itself: curves, patterns, notes, and
//! imported tunings (`docs/design/module-data.md`, In the patch file).
//!
//! Reading keeps no more than the limits of a kind, however long the text is,
//! and counts what it left out.

use kudelma_core::{Cut, Lane, SlotData};
use std::sync::Arc;

mod read;
mod write;

/// Longest name in a chord or of a marker, in bytes. An entry with a longer one
/// is kept as text.
pub const MAX_NAME: usize = 256;

/// Data of a known kind that is written in the patch file.
#[derive(Debug, Clone)]
pub struct Inline {
    /// What the entry holds.
    content: Content,
    /// Whether the slot is written with the patch. Not written itself.
    pub saved: bool,
}

/// What an entry holds: one of the two, as a value can take 40 times the memory
/// of its text.
#[derive(Debug, Clone)]
enum Content {
    /// The value, shared with every copy of the module, and what was past the
    /// limits of its kind when it was read.
    Value(SlotData, Cut),
    /// The entry as the patch has it. Its value is read when it is needed.
    Text(Arc<str>),
}

/// Two entries are equal when they hold the same value.
impl PartialEq for Inline {
    fn eq(&self, other: &Self) -> bool {
        let same_text = matches!((&self.content, &other.content), (Content::Text(a), Content::Text(b)) if a == b);
        self.saved == other.saved && (same_text || self.value() == other.value())
    }
}

impl Inline {
    /// The entry of a slot that holds `value`.
    pub fn new(value: SlotData, saved: bool) -> Self {
        Self {
            content: Content::Value(value, Cut::default()),
            saved,
        }
    }

    /// The entry that `text` is, when it is of a kind that is written inline.
    /// It keeps the text that `kept` gives, and the value when that is none. Only
    /// an entry of a known kind is asked for it, as that reads the text again.
    pub(super) fn read<'a>(text: &str, kept: impl FnOnce() -> Option<&'a str>) -> Option<Self> {
        let (value, cut) = value_of(text)?;
        Some(match kept() {
            Some(kept) => Self::from_text(kept.into()),
            None => Self {
                content: Content::Value(value, cut),
                saved: true,
            },
        })
    }

    /// The entry that was read from `text` before.
    pub(super) fn from_text(text: Arc<str>) -> Self {
        Self {
            content: Content::Text(text),
            saved: true,
        }
    }

    /// The value.
    pub fn value(&self) -> SlotData {
        self.value_and_cut().0
    }

    /// The value, and what was past the limits of its kind when it was read.
    pub(super) fn value_and_cut(&self) -> (SlotData, Cut) {
        match &self.content {
            Content::Value(value, cut) => (value.clone(), *cut),
            Content::Text(text) => value_of(text).unwrap_or_default(),
        }
    }

    /// The entry as the patch had it, for a module that gets it back as it was.
    pub fn text(&self) -> Option<&str> {
        match &self.content {
            Content::Text(text) => Some(text),
            Content::Value(..) => None,
        }
    }

    /// Holds `value`, which the entry's slot takes. As its text when `room`, the
    /// memory that the patch has for such values, is used up.
    pub(super) fn set(&mut self, value: SlotData, room: &mut usize) {
        let size = size_of_value(&value);
        self.content = match room.checked_sub(size) {
            Some(rest) => {
                *room = rest;
                Content::Value(value, Cut::default())
            }
            None => Content::Text(write::text_of(&value).into()),
        };
    }

    /// Writes the value as this build does, however the patch wrote it.
    pub(crate) fn forget_text(&mut self) {
        if let Content::Text(text) = &mut self.content {
            let (value, _) = value_of(text).unwrap_or_default();
            *text = write::text_of(&value).into();
        }
    }

    /// Takes what was past the limits of the kind, as it has been said.
    pub(super) fn take_cut(&mut self) -> Cut {
        match &mut self.content {
            Content::Value(_, cut) => std::mem::take(cut),
            Content::Text(_) => Cut::default(),
        }
    }

    /// The entry as the patch writes it: the text it was read from, if it still
    /// has it.
    pub(super) fn written(&self) -> String {
        match &self.content {
            Content::Text(text) => text.to_string(),
            Content::Value(value, _) => write::text_of(value),
        }
    }
}

/// The value that `text` is, and what did not fit its kind.
fn value_of(text: &str) -> Option<(SlotData, Cut)> {
    Some(super::parse::<read::Written>(text)?.value())
}

/// The bytes that the lists of `value` take. Curves and notes take less than
/// their text does.
fn size_of_value(value: &SlotData) -> usize {
    let SlotData::Pattern(pattern) = value else { return 0 };
    let lane = |lane: &Lane| match lane {
        Lane::Steps(steps) => size_of_val(&steps[..]),
        Lane::Chords(chords) => size_of_val(&chords[..]),
    };
    pattern.lanes().iter().map(|one| size_of_val(one) + lane(one)).sum()
}

/// Whether `text` can be put in a patch file that does not turn on any other
/// syntax.
pub(super) fn is_plain(text: &str) -> bool {
    ron::from_str::<read::Written>(text).is_ok()
}

#[cfg(test)]
mod tests;
