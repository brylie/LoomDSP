//! Copy and cut wait for the clipboard's answer (`docs/design/clipboard.md`,
//! When the clipboard does not take the text).
//!
//! A write answers on a later turn whether the clipboard took the text
//! (`kudelma_ui::ClipboardWritten`). Copy says what it copied only then, and
//! cut deletes only then, so a clipboard another app holds never loses the
//! modules it was given. The copy or cut waiting is kept on the session:
//! New and Open replace it, so a late answer never reaches another patch.

use crate::clipboard::{CopiedAudio, Done};
use crate::{App, Message};
use kudelma_patch::ModulePath;
use kudelma_ui::ClipboardWritten;

/// The warning when a copy or cut could not write the clipboard.
pub const COULD_NOT_WRITE: &str = "Couldn't copy to the clipboard";

/// The warning when a cut could not write the clipboard: nothing went.
pub const CUT_NOT_WRITTEN: &str = "Couldn't copy to the clipboard, so nothing was cut";

/// The note when the patch changed before a cut's answer came: the
/// clipboard holds the modules, and they stay.
pub const CUT_OVERTAKEN: &str = "Copied, not cut: the patch changed before the clipboard answered";

/// Which copy or cut a clipboard answer is for: the session it was asked in,
/// and its number there. Session numbers are never given twice in a run, so
/// an answer for a patch that is no longer open matches nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteRequest {
    /// The session's number (`PatchSession::id`).
    pub(crate) session: u64,
    /// The write's number in that session.
    pub(crate) number: u64,
}

/// A copy or cut waiting for the clipboard's answer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PendingWrite {
    /// Which write it is.
    pub(crate) request: WriteRequest,
    /// What it does once the clipboard took the text.
    pub(crate) then: Then,
    /// The audio that goes with the text.
    pub(crate) audio: Option<CopiedAudio>,
}

/// What a copy or cut does once the clipboard took its text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Then {
    /// Says what was copied, such as "Copied Filter".
    Say(Done),
    /// Deletes the tiles that were copied, as the one undo step `step`
    /// names, if the patch is as it was when the cut was asked for, then
    /// says `said`.
    Cut {
        /// The tiles the clipboard holds.
        ids: Vec<u32>,
        /// The controller's revision when the cut was asked for.
        revision: u64,
        /// The level the canvas showed then.
        level: ModulePath,
        /// The undo step's name, such as "cut Filter".
        step: String,
        /// The status line's text, such as "Cut Filter".
        said: Done,
    },
}

impl App {
    /// Starts waiting for the clipboard's answer to a write that does
    /// `then`. A later write replaces this one, so only the latest copy or
    /// cut acts. `audio` is what a paste of the text gets back.
    pub(crate) fn begin_write(&mut self, then: Then, audio: Option<CopiedAudio>) {
        self.session.clipboard_writes += 1;
        let request = self.latest_write();
        self.session.clipboard_write = Some(PendingWrite { request, then, audio });
    }

    /// The latest write this session asked for.
    pub(crate) fn latest_write(&self) -> WriteRequest {
        WriteRequest {
            session: self.session.id,
            number: self.session.clipboard_writes,
        }
    }

    /// The message the answer to the latest write comes back as.
    pub(crate) fn write_reply(&self) -> impl FnOnce(ClipboardWritten) -> Message + Send + 'static {
        let request = self.latest_write();
        move |written| Message::ClipboardWritten { request, written }
    }

    /// The clipboard answered the write `request`. A refusal is always
    /// said, so it never passes silently, and a cut deletes nothing. An
    /// accepted copy says what it copied. An accepted cut deletes its
    /// tiles as one undo step, unless the patch changed, the level moved,
    /// or a gesture is open since it was asked for. An answer for a write
    /// a later one replaced, or for another patch, does nothing else.
    pub(crate) fn clipboard_written(&mut self, request: WriteRequest, written: ClipboardWritten) {
        let pending = self
            .session
            .clipboard_write
            .take_if(|pending| pending.request == request);
        if written == ClipboardWritten::Refused {
            let cut = matches!(
                pending,
                Some(PendingWrite {
                    then: Then::Cut { .. },
                    ..
                })
            );
            self.alerts
                .warn(if cut { CUT_NOT_WRITTEN } else { COULD_NOT_WRITE }.to_string());
            return;
        }
        let Some(pending) = pending else { return };
        self.copied.audio = pending.audio;
        match pending.then {
            Then::Say(said) => said.say(&mut self.alerts),
            Then::Cut {
                ids,
                revision,
                level,
                step,
                said,
            } => {
                let unchanged = revision == self.session.controller.revision()
                    && level == self.session.level
                    && !self.session.edits.gesture_open();
                if !unchanged {
                    self.alerts.warn(CUT_OVERTAKEN.to_string());
                    return;
                }
                self.session.step_name = Some(step);
                self.edit(|app| {
                    if app.delete_modules(&ids) {
                        said.say(&mut app.alerts);
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
