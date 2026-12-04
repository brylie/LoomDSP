//! What a patch needs, and how the player reads it (module-data.md, The question).

use crate::audio_file::{Amounts, Limits, memory_text, rate_text, size_text};
use loom_patch::data::name::{quoted, shown};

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
    pub fn title(&self, name: &str) -> String {
        let name = quoted(name);
        match self.is_large() {
            true => format!("Open {name} with large audio?"),
            false => format!("Open {name} with some audio silent?"),
        }
    }

    /// The text of the question about the patch `name`. `replaced` is the open patch,
    /// when it has content.
    pub fn question(&self, name: &str, replaced: Option<&str>) -> String {
        let name = quoted(name);
        let files = size_text(self.amounts.files);
        let memory = memory_text(self.amounts.memory());
        let mut sentences = Vec::new();
        if self.amounts.files > self.limits.ask_files {
            let usual = size_text(self.limits.ask_files);
            sentences.push(format!(
                "{name} holds {files} of audio. The usual limit is {usual}. It needs about {memory} of memory."
            ));
        } else if self.is_large() {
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
            sentences.push(format!("Opening it replaces {}.", quoted(replaced)));
        }
        sentences.push("Open it only if you trust where it came from.".to_string());
        sentences.join(" ")
    }

    /// Why it is asked about, in the words of a line in the terminal.
    pub(super) fn reasons(&self) -> String {
        let mut reasons = Vec::new();
        if self.is_large() {
            reasons.push(format!(
                "it holds {} of audio and needs about {} of memory",
                size_text(self.amounts.files),
                memory_text(self.amounts.memory())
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
            shown(name),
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
