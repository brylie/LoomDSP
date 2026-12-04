//! The one way in for a patch that opens while the window is there: a file, an example
//! from module help, or a recovery copy (module-data.md, Before a patch opens).
//!
//! It is read, its audio is looked at, the items it links are checked, the player is
//! asked about unsaved changes, and it opens.

use super::{Checks, Request, Stage, Subject, Waiting};
use crate::dialogs::RecoveryOffer;
use crate::opening::{ReadFile, Start};
use crate::question::{AfterDiscard, Question};
use crate::{App, files, settings};
use loom_host_desktop::audio_file::Looks;
use loom_host_desktop::audio_folder::{AudioStore, folder_of};
use loom_patch::Patch;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// What opens in place of the open patch.
#[derive(Debug)]
pub(crate) enum Opens {
    /// A patch file.
    File(PathBuf),
    /// A patch file that was dropped on the window. `several` says that other files came
    /// with it.
    Dropped { path: PathBuf, several: bool },
    /// An example from module help, as an untitled copy.
    Example(Box<Patch>),
    /// The recovery copy that was offered. Its folder stays locked meanwhile.
    Copy {
        offer: Box<RecoveryOffer>,
        /// What knows of the audio files of the song it is a copy of, as they were at the
        /// Restore.
        before: Option<Box<AudioStore>>,
    },
}

impl Opens {
    /// The file it is in.
    pub(super) fn file(&self) -> Option<&Path> {
        match self {
            Self::File(path) | Self::Dropped { path, .. } => Some(path),
            Self::Example(_) | Self::Copy { .. } => None,
        }
    }

    /// Its name as the player knows it.
    pub(super) fn name(&self) -> String {
        match self {
            Self::File(path) | Self::Dropped { path, .. } => files::display_name(Some(path)),
            Self::Example(patch) if patch.metadata.name.is_empty() => files::display_name(None),
            Self::Example(patch) => patch.metadata.name.clone(),
            Self::Copy { offer, .. } => offer.orphan.name(),
        }
    }

    /// The folder where its audio is looked at.
    pub(super) fn folder(&self) -> PathBuf {
        match self {
            Self::File(path) | Self::Dropped { path, .. } => folder_of(path),
            Self::Example(_) => PathBuf::new(),
            Self::Copy { offer, .. } => folder_of(&offer.orphan.patch_path()),
        }
    }

    /// What the player is told when something newer took its place.
    pub(super) fn gone(&self) -> String {
        match self {
            Self::Copy { .. } => "The unsaved changes were not restored. They are kept for the next start".to_string(),
            _ => format!("\"{}\" was not opened", loom_patch::data::name::shown(&self.name())),
        }
    }
}

impl Checks {
    /// The open that waits for the answer about unsaved changes, when its number is `id`.
    fn take_last(&mut self, id: u64) -> Option<Waiting> {
        let is_last = |open: &mut Waiting| open.id == id && matches!(open.stage, Stage::Last(..));
        self.open.take_if(is_last)
    }
}

impl App {
    /// Opens the patch at `path` in place of this one. False also when it first waits.
    pub(crate) fn open_path(&mut self, path: &Path) -> bool {
        self.begin_open(Opens::File(path.to_path_buf()), true)
    }

    /// Opens the patch at `path` for a command of the control channel, which asks nothing
    /// about unsaved changes. False also when it first waits.
    pub(crate) fn open_for_command(&mut self, path: &Path) -> bool {
        self.begin_open(Opens::File(path.to_path_buf()), false)
    }

    /// Opens `what` in place of the open patch, and says so. It takes the place of an open
    /// that waits. `asks` says whether the player is asked about unsaved changes. False
    /// also when it first waits for a look at the audio that it names.
    pub(crate) fn begin_open(&mut self, what: Opens, asks: bool) -> bool {
        let session = self.session.id;
        self.checks.drop_open(what.file());
        let waiting = self.waiting_for(Request::Open(what), Stage::Refused(super::TOO_LONG));
        self.read_open(Waiting { asks, ..waiting });
        self.session.id != session
    }

    /// Reads what `waiting` opens, also when that was read before, and goes on with it.
    fn read_open(&mut self, mut waiting: Waiting) {
        let Request::Open(what) = &waiting.request else { return };
        let library = self.rig.library();
        let read = match what {
            Opens::File(path) | Opens::Dropped { path, .. } => ReadFile::of(path, &library),
            Opens::Example(patch) => Ok(ReadFile::patch((**patch).clone())),
            Opens::Copy { offer, .. } => offer.orphan.load().map(ReadFile::patch),
        };
        let mut read = match read {
            Ok(read) => read,
            Err(why) => {
                self.open_failed(waiting, Err(why));
                return;
            }
        };
        // Those of every patch, which a test makes small.
        read.patch.limits = self.session.audio.store.limits;
        waiting.saves = self.checks.saves;
        waiting.since = self.clock.now();
        if read.names_audio() {
            // A Quit that waits is older.
            self.take_back_quit();
            self.alerts.announce(format!("Checking {}", waiting.request.name()));
            waiting.stage = Stage::look(Box::new(read));
            self.checks.open = Some(waiting);
            self.start_looks();
        } else {
            let ReadFile { patch, stamp } = read;
            waiting.stage = Stage::Looked(Box::new(patch.looked(Looks::default())), stamp);
            if self.open_goes_on(waiting) {
                self.pump_open();
            }
        }
    }

    /// Goes on with the open that waits, as far as it can.
    pub(super) fn pump_open(&mut self) {
        loop {
            // The question may be about the patch that would go.
            if self.overlays.question.is_some() {
                return;
            }
            let Some(waiting) = self.checks.open.take_if(|waiting| waiting.is_ready()) else {
                return;
            };
            // One whose check could not start goes on at once.
            if !self.open_goes_on(waiting) {
                return;
            }
        }
    }

    /// Goes on with an open that was looked at or checked. Whether it waits for its
    /// check then.
    fn open_goes_on(&mut self, mut waiting: Waiting) -> bool {
        let stage = std::mem::replace(&mut waiting.stage, Stage::Refused(super::TOO_LONG));
        if let Stage::Check { stop, .. } = &stage {
            stop.store(true, Ordering::Relaxed);
        }
        // A save has written since, which may be what was read.
        if waiting.saves != self.checks.saves {
            self.read_open(waiting);
            return false;
        }
        let registry = Arc::clone(self.session.controller.registry());
        let rate = self.session.controller.config().sample_rate;
        let decided = match stage {
            Stage::Look { .. } | Stage::Last(..) => return false,
            Stage::Refused(why) => Err(why),
            Stage::Looked(looked, stamp) => match looked.decide(&registry, rate) {
                Ok(decided) => Ok((decided.unasked(), stamp)),
                Err(limit) => Err(limit.of_opened()),
            },
            Stage::Check { subject, found, .. } => {
                let Subject::Open(opening, stamp) = subject else {
                    return false;
                };
                match opening.again(&registry, rate, Some(found.so_far())) {
                    Ok(decided) => Ok((decided.unasked(), stamp)),
                    Err(limit) => Err(limit.of_opened()),
                }
            }
        };
        let (opening, stamp) = match decided {
            Ok(decided) => decided,
            Err(why) => {
                self.refuse_open(waiting, why);
                return false;
            }
        };
        if opening.needs_check() {
            self.wait_for_check(waiting, Subject::Open(opening, stamp));
            return true;
        }
        waiting.stage = Stage::Last(opening, stamp);
        if waiting.asks && self.asks_before(&waiting) {
            let next = AfterDiscard::Open {
                id: waiting.id,
                name: waiting.request.name(),
                is_example: matches!(waiting.request, Request::Open(Opens::Example(_))),
            };
            self.overlays.ask(Question::discard(self.patch_name(), next));
            self.checks.open = Some(waiting);
        } else {
            self.open_ready(waiting);
        }
        false
    }

    /// Whether the player is asked about unsaved changes before `waiting` opens.
    fn asks_before(&mut self, waiting: &Waiting) -> bool {
        self.finish_edits();
        let given_up = waiting.given_up.as_ref() == Some(&self.edits_now());
        (self.unsaved() && !given_up) || self.saves.patch_waits()
    }

    /// Goes on with the open `id`: the player answered the question about unsaved changes.
    pub(crate) fn open_answered(&mut self, id: u64) {
        let Some(mut waiting) = self.checks.take_last(id) else {
            return;
        };
        if waiting.saves == self.checks.saves {
            self.open_ready(waiting);
        } else {
            // What was written may be what was read.
            waiting.given_up = Some(self.edits_now());
            self.read_open(waiting);
        }
    }

    /// The player does not open what the question about unsaved changes was for, or its
    /// save did not happen. Nothing is said here.
    pub(crate) fn open_not_done(&mut self, next: &AfterDiscard) {
        let AfterDiscard::Open { id, .. } = next else { return };
        let Some(waiting) = self.checks.take_last(*id) else {
            return;
        };
        if let Request::Open(Opens::Copy { offer, .. }) = waiting.request {
            self.recovery_offer = Some(*offer);
        }
        if let Some(call) = waiting.call {
            call.answer(Err(super::DROPPED.to_string()));
        }
    }

    /// The player cancelled the question about unsaved changes, or the save that it
    /// started, so `next` does not go on.
    pub(crate) fn cancel_open(&mut self, next: &AfterDiscard) {
        if let AfterDiscard::Open { name, .. } = next {
            self.alerts.announce(format!("\"{name}\" was not opened."));
            self.open_not_done(next);
        }
    }

    /// Lets an open go whose question, and the save that it started, are gone. One that
    /// was dropped takes its question with it.
    pub(super) fn settle_open(&mut self) {
        let last = match &self.checks.open {
            Some(open) if matches!(open.stage, Stage::Last(..)) => Some(open.id),
            _ => None,
        };
        let is_last = |next: &AfterDiscard| matches!(next, AfterDiscard::Open { id, .. } if Some(*id) == last);
        let is_gone = |next: &AfterDiscard| matches!(next, AfterDiscard::Open { .. }) && !is_last(next);
        let asked = self.overlays.question.as_ref().and_then(Question::next);
        if asked.is_some_and(is_gone) {
            self.overlays.question = None;
        }
        if self.saves.next().is_some_and(is_gone) {
            self.forget_open_after_save();
        }
        let asked = self.overlays.question.as_ref().and_then(Question::next);
        let mut nexts = asked.into_iter().chain(self.saves.next()).chain(self.dialog_next());
        if nexts.any(is_last) {
            return;
        }
        if let Some(id) = last {
            let name = self.checks.open.as_ref().map(|open| open.request.name());
            let name = name.unwrap_or_default();
            self.add_warning(&format!("\"{name}\" was not opened."));
            self.open_not_done(&AfterDiscard::Open {
                id,
                name,
                is_example: false,
            });
        }
    }

    /// Opens what nothing is left to ask about.
    fn open_ready(&mut self, waiting: Waiting) {
        let Stage::Last(opening, stamp) = waiting.stage else {
            return;
        };
        let Request::Open(what) = waiting.request else { return };
        let replaced = self.try_replace_with(Start::Opening(opening, stamp));
        let opened = match what {
            Opens::File(path) => self.file_opened(&path, replaced, None),
            Opens::Dropped { path, several } => self.file_opened(&path, replaced, Some(several)),
            Opens::Example(_) => self.report_replaced(replaced, |_| {}),
            Opens::Copy { offer, before } => self.copy_opened(*offer, before, replaced),
        };
        if let Some(call) = waiting.call {
            self.answer_opened(call, opened);
        }
    }

    /// Says that the file at `path` opened, or why it did not. `dropped` says whether
    /// other files came with one that was dropped.
    fn file_opened(&mut self, path: &Path, replaced: Result<bool, String>, dropped: Option<bool>) -> bool {
        let opened = self.report_replaced(replaced, |app| {
            app.say_opened(path);
            app.remember_current();
            if let Some(several) = dropped {
                app.drop_opened(path, several);
            }
        });
        if let Some((_, notes)) = self.start_notes.take().filter(|(file, _)| file == path) {
            self.add_warning(&notes);
        }
        opened
    }

    /// A dropped patch opened. Overlays close only now, so Cancel changes nothing. When
    /// others came with it, the status says so and keeps any notes about what loaded
    /// differently.
    fn drop_opened(&mut self, path: &Path, several: bool) {
        if self.overlays.preferences().is_some() {
            self.preferences(settings::Message::Close);
        }
        if several {
            let notes = crate::file_commands::join_notes(self.session.document.load_notes());
            let name = files::display_name(Some(path));
            let notes = if notes.is_empty() {
                notes
            } else {
                format!(" Note: {notes}.")
            };
            self.alerts
                .warn(format!("Opened \"{name}\". Drop one patch at a time.{notes}"));
        }
    }

    /// Why `waiting` does not open, in its own words: the file could not be read.
    fn open_failed(&mut self, waiting: Waiting, read: Result<bool, String>) {
        let Request::Open(what) = waiting.request else { return };
        let opened = match what {
            Opens::File(path) | Opens::Dropped { path, .. } => self.file_opened(&path, read, None),
            Opens::Example(_) => self.report_replaced(read, |_| {}),
            Opens::Copy { offer, before } => self.copy_opened(*offer, before, read),
        };
        if let Some(call) = waiting.call {
            self.answer_opened(call, opened);
        }
    }

    /// Says why a patch that was looked at does not open, in the window and to its
    /// command.
    fn refuse_open(&mut self, waiting: Waiting, why: &str) {
        if matches!(waiting.request, Request::Open(Opens::Copy { .. })) {
            self.open_failed(waiting, Err(why.to_string()));
            return;
        }
        let refused = waiting.request.refused(why);
        self.show_error(&refused);
        self.alerts.error(crate::alerts::Cause::File, refused);
        if let Some(call) = waiting.call {
            self.answer_opened(call, false);
        }
    }
}
