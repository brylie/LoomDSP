//! Questions drawn inside the window: unsaved changes, Replace, and errors
//! (`docs/design/files.md`, Asking before losing work).
//!
//! A native message box stopped the app while it was open, and on Linux it
//! needed another program. This one needs nothing, but nothing stops either:
//! `update` goes on running, so what a question blocks is listed on purpose
//! (`Message::allowed_during_question` in `lib.rs`), and each question
//! carries what to do after its answer.

use crate::files;
use crate::saving::Target;
use loom_patch::Patch;
use loom_patch::data::name::quoted;
use serde::Serialize;

/// What to do once unsaved changes are dealt with.
#[derive(Debug, Clone)]
pub enum AfterDiscard {
    /// Start an empty patch.
    New,
    /// Open the patch that waits for the answer, by its number and its name.
    Open { id: u64, name: String, what: Opened },
    /// Quit.
    Close,
}

/// What opens, as messages name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// A patch file.
    Patch,
    /// An example from module help.
    Example,
    /// A recovery copy.
    Copy,
}

impl Opened {
    /// What is said of `name`, when the player does not open it or something stops that.
    pub(crate) fn not_opened(self, name: &str) -> String {
        match self {
            Self::Patch | Self::Example => format!("{} was not opened.", quoted(name)),
            Self::Copy => "The unsaved changes were not restored yet.".to_string(),
        }
    }
}

/// One button of a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Save,
    DontSave,
    Cancel,
    Replace,
    Ok,
    QuitAnyway,
    OpenAnyway,
}

impl Answer {
    /// The words on the button.
    pub fn label(self) -> &'static str {
        match self {
            Self::Save => "Save",
            Self::DontSave => "Don't Save",
            Self::Cancel => "Cancel",
            Self::Replace => "Replace",
            Self::Ok => "OK",
            Self::QuitAnyway => "Quit anyway",
            Self::OpenAnyway => "Open anyway",
        }
    }

    /// The name the control channel's `toolbar` command uses for the button.
    pub fn name(self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::DontSave => "dont-save",
            Self::Cancel => "cancel",
            Self::Replace => "replace",
            Self::Ok => "ok",
            Self::QuitAnyway => "quit-anyway",
            Self::OpenAnyway => "open-anyway",
        }
    }
}

/// What is being asked, and what its answer goes on to do.
#[derive(Debug, Clone)]
pub enum Kind {
    /// The patch has unsaved changes, and `next` would drop them.
    Discard { name: String, next: AfterDiscard },
    /// Saving to `target` would replace another file. `next` runs once it is
    /// saved. Without one, the save was all that was asked for.
    Replace { target: Target, next: Option<AfterDiscard> },
    /// Save to library would replace the file at `target` with the sub-patch
    /// `name`, written as `file` (sub-patches.md, Library).
    ReplaceLibrary {
        target: Target,
        file: Box<Patch>,
        name: String,
    },
    /// The sub-patch `name` is still being saved to the library, and Quit would
    /// stop that (module-data.md, A save that waits).
    QuitAnyway { name: String },
    /// The patch that waits, `next`, has large audio (module-data.md, The question).
    LargeAudio {
        next: AfterDiscard,
        title: String,
        text: String,
    },
    /// Something failed. One button, so it cannot be a question.
    Error { message: String },
}

/// The open question.
#[derive(Debug, Clone)]
pub struct Question {
    kind: Kind,
    /// Which answer Enter would give, by index into [`Self::answers`].
    highlight: usize,
    /// The answer it starts on, which also has the primary style. *Why:* the
    /// strongest colour must not point at overwriting a file.
    primary: Answer,
}

/// A question message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// A button was pressed.
    Answer(Answer),
    /// Tab or an arrow key moved the highlight, by this many buttons.
    Move(isize),
    /// Enter: give the highlighted answer.
    Activate,
    /// Escape: stop, changing nothing.
    Escape,
}

/// What the question shows, for tests and the control channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    pub title: String,
    pub text: String,
    /// The buttons, by the names the control channel uses for them.
    pub buttons: Vec<&'static str>,
    /// The button Enter would press.
    pub highlight: &'static str,
    /// The button with the primary style: the safe answer.
    pub primary: &'static str,
}

impl Question {
    /// Asks about the unsaved changes in the patch called `name`.
    pub fn discard(name: String, next: AfterDiscard) -> Self {
        Self::starting_on(Kind::Discard { name, next }, Answer::Save)
    }

    /// Asks whether saving may replace the file at `target`.
    pub fn replace(target: Target, next: Option<AfterDiscard>) -> Self {
        Self::starting_on(Kind::Replace { target, next }, Answer::Cancel)
    }

    /// Asks whether Save to library may replace the file at `target`.
    pub fn replace_library(target: Target, file: Patch, name: String) -> Self {
        Self::starting_on(
            Kind::ReplaceLibrary {
                target,
                file: Box::new(file),
                name,
            },
            Answer::Cancel,
        )
    }

    /// Asks whether to quit while the sub-patch `name` is saved to the library.
    pub fn quit_anyway(name: String) -> Self {
        Self::starting_on(Kind::QuitAnyway { name }, Answer::Cancel)
    }

    /// Asks about the large audio of the patch that waits, `next`.
    pub fn large_audio(next: AfterDiscard, title: String, text: String) -> Self {
        Self::starting_on(Kind::LargeAudio { next, title, text }, Answer::Cancel)
    }

    /// Says that something failed.
    pub fn error(message: String) -> Self {
        Self::starting_on(Kind::Error { message }, Answer::Ok)
    }

    /// A question whose highlight starts on the safe answer. *Why:* a stray
    /// Enter must never lose work or overwrite a file.
    fn starting_on(kind: Kind, safe: Answer) -> Self {
        let mut question = Self {
            kind,
            highlight: 0,
            primary: safe,
        };
        question.highlight = question.answers().iter().position(|&a| a == safe).unwrap_or(0);
        question
    }

    /// The buttons, in the order they are drawn.
    pub fn answers(&self) -> &'static [Answer] {
        match self.kind {
            Kind::Discard { .. } => &[Answer::Save, Answer::DontSave, Answer::Cancel],
            Kind::Replace { .. } | Kind::ReplaceLibrary { .. } => &[Answer::Replace, Answer::Cancel],
            Kind::QuitAnyway { .. } => &[Answer::Cancel, Answer::QuitAnyway],
            Kind::LargeAudio { .. } => &[Answer::Cancel, Answer::OpenAnyway],
            Kind::Error { .. } => &[Answer::Ok],
        }
    }

    /// The answer Enter would give.
    pub fn highlighted(&self) -> Answer {
        self.answers()[self.highlight]
    }

    /// The answer Escape gives: the one that changes nothing.
    pub fn safe_answer(&self) -> Answer {
        match self.kind {
            Kind::Error { .. } => Answer::Ok,
            _ => Answer::Cancel,
        }
    }

    /// Moves the highlight, wrapping around.
    pub fn step(&mut self, by: isize) {
        let count = self.answers().len() as isize;
        self.highlight = (self.highlight as isize + by).rem_euclid(count) as usize;
    }

    /// What is being asked.
    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    /// What goes on after the answer.
    pub(crate) fn next(&self) -> Option<&AfterDiscard> {
        match &self.kind {
            Kind::Discard { next, .. } | Kind::LargeAudio { next, .. } => Some(next),
            Kind::Replace { next, .. } => next.as_ref(),
            _ => None,
        }
    }

    /// The target of the save that the answer allows.
    pub(crate) fn target_mut(&mut self) -> Option<&mut Target> {
        match &mut self.kind {
            Kind::Replace { target, .. } | Kind::ReplaceLibrary { target, .. } => Some(target),
            _ => None,
        }
    }

    /// Asks about quitting while another sub-patch is saved, when that is the question.
    pub(crate) fn still_saving(&mut self, now: String) {
        if let Kind::QuitAnyway { name } = &mut self.kind {
            *name = now;
        }
    }

    /// The words on the button `answer`.
    pub(crate) fn label(&self, answer: Answer) -> &'static str {
        let restores = matches!(self.next(), Some(AfterDiscard::Open { what: Opened::Copy, .. }));
        match answer {
            Answer::OpenAnyway if restores => "Restore anyway",
            answer => answer.label(),
        }
    }

    /// What is being asked, which is then the caller's to act on.
    pub fn into_kind(self) -> Kind {
        self.kind
    }

    /// The title and the sentence under it.
    fn words(&self) -> (String, String) {
        match &self.kind {
            Kind::Discard { name, next } => (
                match next {
                    AfterDiscard::Open { name: opens, what, .. } => {
                        let doing = match what {
                            Opened::Patch | Opened::Example => "opening",
                            Opened::Copy => "restoring",
                        };
                        format!("Save changes to {} before {doing} {}?", quoted(name), quoted(opens))
                    }
                    AfterDiscard::New | AfterDiscard::Close => format!("Save changes to {}?", quoted(name)),
                },
                "Your changes will be lost if you do not save them.".to_string(),
            ),
            Kind::Replace { target, .. } | Kind::ReplaceLibrary { target, .. } => {
                let name = files::display_name(Some(&target.path));
                let text = if target.chosen == Some(None) {
                    format!("\"{name}\" is still being saved. Replace it?")
                } else {
                    "A file with this name already exists. Saving replaces it.".to_string()
                };
                (format!("Replace \"{name}\"?"), text)
            }
            Kind::QuitAnyway { name } => (
                "Quit anyway?".to_string(),
                format!("\"{name}\" is still being saved to the library."),
            ),
            Kind::LargeAudio { title, text, .. } => (title.clone(), text.clone()),
            Kind::Error { message } => ("LoomDSP".to_string(), message.clone()),
        }
    }

    /// What the question shows.
    pub fn model(&self) -> Model {
        let (title, text) = self.words();
        Model {
            title,
            text,
            buttons: self.answers().iter().map(|a| a.name()).collect(),
            highlight: self.highlighted().name(),
            primary: self.primary.name(),
        }
    }
}

/// What a key press means while the question owns the input, from the
/// runtime, which keeps every press from what is under it (ui-layer.md,
/// section 6, rule 6, step 2; `App::question_key`): the question's own keys (Tab,
/// Shift+Tab, and the arrows move among the answers; Enter gives the
/// highlighted one and Escape the safe one, neither on a repeat), or the
/// panic shortcut, which is always heard (panic.md). Every other key, Backspace, Delete, and the editing
/// shortcuts among them, means nothing and goes no further.
pub(crate) fn key_of(key: &loom_ui_core::KeyEvent) -> Option<crate::Message> {
    use loom_ui_core::{Key, KeyEvent};
    let KeyEvent::Pressed {
        key, modifiers, repeat, ..
    } = key
    else {
        return None;
    };
    let message = match key {
        Key::Character('.') if modifiers.shortcut() && !repeat => return Some(crate::Message::Panic),
        Key::Tab if modifiers.shift => Message::Move(-1),
        Key::Tab | Key::Right | Key::Down => Message::Move(1),
        Key::Left | Key::Up => Message::Move(-1),
        Key::Enter if !repeat => Message::Activate,
        Key::Escape if !repeat => Message::Escape,
        _ => return None,
    };
    Some(crate::Message::Question(message))
}

mod panel;

#[cfg(test)]
mod tests;
