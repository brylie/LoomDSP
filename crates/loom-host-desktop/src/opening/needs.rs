//! What a patch needs, and how the player reads it (module-data.md, The question).

use crate::audio_file::{Amounts, Limits, memory_text, rate_text, size_text};
use loom_patch::data::name::quoted;

/// What opens, as the player knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// A patch.
    Open,
    /// A recovery copy.
    Restore,
}

impl Way {
    /// `Open`, as a title begins.
    fn verb(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Restore => "Restore",
        }
    }

    /// `Opening`, as a sentence begins.
    fn doing(self) -> &'static str {
        match self {
            Self::Open => "Opening",
            Self::Restore => "Restoring",
        }
    }
}

/// What a patch needs, as the player is asked about it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Needs {
    /// Its audio. Converted audio without room is not in it.
    pub amounts: Amounts,
    /// How many files are silent.
    pub silent: usize,
    /// The engine's rate, in Hz.
    pub rate: f32,
    /// How much audio a patch may hold.
    pub limits: Limits,
}

impl Needs {
    /// Whether the player is asked about it.
    pub fn asks(&self) -> bool {
        self.is_large() || self.silent > 0
    }

    /// Whether it is past an asking point.
    fn is_large(&self) -> bool {
        self.amounts.asks(&self.limits)
    }

    /// Whether some of it is more than in `other`.
    pub(super) fn is_more_than(&self, other: &Self) -> bool {
        self.amounts.files > other.amounts.files
            || self.amounts.memory() > other.amounts.memory()
            || self.silent > other.silent
    }

    /// The title of the question about the patch `name`.
    pub fn title(&self, way: Way, name: &str) -> String {
        let name = quoted(name);
        let verb = way.verb();
        match self.is_large() {
            true => format!("{verb} {name} with large audio?"),
            false => format!("{verb} {name} with some audio silent?"),
        }
    }

    /// The text of the question about the patch `name`. `replaced` is the open patch,
    /// when it has content.
    pub fn question(&self, way: Way, name: &str, replaced: Option<&str>) -> String {
        let name = quoted(name);
        let files = size_text(self.amounts.files);
        let memory = self.memory();
        let mut sentences = Vec::new();
        if self.amounts.files > self.limits.ask_files {
            let usual = size_text(self.limits.ask_files);
            sentences.push(format!("{name} holds {files} of audio. The usual limit is {usual}."));
            sentences.extend(memory.map(|memory| format!("It needs about {memory} of memory.")));
        } else if let Some(memory) = memory.filter(|_| self.is_large()) {
            sentences.push(format!(
                "{name} holds {files} of audio, but needs about {memory} of memory."
            ));
        }
        if self.silent > 0 {
            let silent = files_text(self.silent);
            let them = them(self.silent);
            sentences.push(format!(
                "At {}, {silent} will be silent. A lower sample rate brings {them} back.",
                rate_text(self.rate)
            ));
        }
        if let Some(replaced) = replaced {
            sentences.push(format!("{} it replaces {}.", way.doing(), quoted(replaced)));
        }
        sentences.push(match way {
            Way::Open => "Open it only if you trust where it came from.".to_string(),
            // A copy is the player's own, but the patch it was made of may not be.
            Way::Restore => "Restore it only if you trust the patch it came from.".to_string(),
        });
        sentences.join(" ")
    }

    /// The memory that it needs, as `about` says it. `None` when that is none, as of a
    /// file that this version cannot play.
    fn memory(&self) -> Option<String> {
        let bytes = self.amounts.memory();
        (bytes > 0).then(|| memory_text(bytes))
    }

    /// Why it is asked about, in the words of a line in the terminal.
    pub(super) fn reasons(&self) -> String {
        let mut reasons = Vec::new();
        if self.is_large() {
            let memory = self.memory();
            let memory = memory.map(|memory| format!(" and needs about {memory} of memory"));
            reasons.push(format!(
                "it holds {} of audio{}",
                size_text(self.amounts.files),
                memory.unwrap_or_default()
            ));
        }
        if self.silent > 0 {
            reasons.push(format!(
                "{} would be silent at {}",
                files_text(self.silent),
                rate_text(self.rate)
            ));
        }
        reasons.join(", and ")
    }

    /// The line of a run with nobody to ask, which does not open the patch `name`.
    pub fn not_opened(&self, name: &str) -> String {
        let without = match self.is_large() {
            true => String::new(),
            false => format!(" without {}", them(self.silent)),
        };
        format!(
            "Could not open {}: {}. Use --large-audio to open it{without}.",
            quoted(name),
            self.reasons()
        )
    }

    /// The line of a run that a control client drives, which asks about the patch `name`
    /// at its start.
    pub fn not_open_yet(&self, name: &str) -> String {
        format!(
            "{} is not open yet: {}. Answer with open-anyway or cancel.",
            quoted(name),
            self.reasons()
        )
    }
}

/// `1 file`, and `3 files`.
fn files_text(count: usize) -> String {
    match count {
        1 => "1 file".to_string(),
        count => format!("{count} files"),
    }
}

/// How the files that are silent are called after they were named.
fn them(count: usize) -> &'static str {
    match count {
        1 => "it",
        _ => "them",
    }
}

#[cfg(test)]
mod tests;
