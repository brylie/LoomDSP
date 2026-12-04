//! The one way in for a patch that opens while the window is there: a file, an example
//! from module help, or a recovery copy (module-data.md, Before a patch opens).
//!
//! It is read, its audio is looked at, the items it links are checked, the player is
//! asked about unsaved changes, and it opens.

use super::{Checks, Request, Stage, Subject, Waiting};
use crate::dialogs::RecoveryOffer;
use crate::file_commands::NextOutput;
use crate::opening::{ReadFile, Start};
use crate::question::{AfterDiscard, Opened, Question};
use crate::recovery::Stamp;
use crate::{App, files, settings};
use loom_host_desktop::audio_file::Looks;
use loom_host_desktop::audio_folder::{AudioStore, folder_of};
use loom_host_desktop::opening::{Asked, Decision, Way};
use loom_patch::Patch;
use loom_patch::data::name;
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

    /// What it is, as messages name it.
    pub(super) fn kind(&self) -> Opened {
        match self {
            Self::File(_) | Self::Dropped { .. } => Opened::Patch,
            Self::Example(_) => Opened::Example,
            Self::Copy { .. } => Opened::Copy,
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
            _ => format!("{} was not opened", name::quoted(&self.name())),
        }
    }
}

impl Checks {
    /// The open that waits for an answer, when its number is `id`.
    fn take_asked(&mut self, id: u64) -> Option<Waiting> {
        self.open.take_if(|open| open.id == id && open.is_asked())
    }
}

impl Waiting {
    /// Whether the player is asked about it.
    pub(super) fn is_asked(&self) -> bool {
        matches!(self.stage, Stage::Asks(..) | Stage::Last(..))
    }

    /// What a question about it is for.
    fn after_question(&self) -> AfterDiscard {
        AfterDiscard::Open {
            id: self.id,
            name: self.request.name(),
            what: match &self.request {
                Request::Open(what) => what.kind(),
                _ => Opened::Patch,
            },
        }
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
            self.alerts.announce(waiting.request.checking());
            waiting.stage = Stage::look(Box::new(read));
            self.checks.open = Some(waiting);
            self.start_looks();
        } else {
            let ReadFile { patch, stamp } = read;
            waiting.stage = Stage::Looked(Box::new(patch.looked(Looks::default())), stamp);
            if self.overlays.question.is_some() {
                self.take_back_quit();
                self.checks.open = Some(waiting);
            } else if self.open_goes_on(waiting) {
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
            // Nothing comes up over a drag.
            if self.checks.open.as_ref().is_some_and(Waiting::is_ready) && self.is_dragging() {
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
        if let Stage::Refused(why) = stage {
            self.refuse_open(waiting, why);
            return false;
        }
        // Not started, and let go before a question.
        let next = match self.next_output() {
            Ok(next) => next,
            Err(why) => {
                self.open_failed(waiting, Err(why));
                return false;
            }
        };
        let registry = Arc::clone(self.session.controller.registry());
        let (decided, stamp) = match stage {
            Stage::Looked(looked, stamp) => (looked.decide(&registry, next.rate, waiting.yes), stamp),
            Stage::Check {
                subject: Subject::Open(opening, stamp),
                found,
                ..
            } => (opening.again(&registry, next.rate, Some(found.so_far())), stamp),
            Stage::Last(opening, stamp) if opening.rate() == next.rate => (Ok(Decision::Open(opening)), stamp),
            Stage::Last(opening, stamp) => (opening.again(&registry, next.rate, None), stamp),
            stage @ (Stage::Look { .. } | Stage::Check { .. } | Stage::Asks(..) | Stage::Refused(_)) => {
                waiting.stage = stage;
                self.checks.open = Some(waiting);
                return false;
            }
        };
        let opening = match decided {
            Ok(Decision::Open(opening)) => opening,
            Ok(Decision::Ask(asked)) => {
                self.ask_about_audio(waiting, asked, stamp);
                return false;
            }
            Err(limit) => {
                self.refuse_open(waiting, limit.of_opened());
                return false;
            }
        };
        if opening.needs_check() {
            self.wait_for_check(waiting, Subject::Open(opening, stamp));
            return true;
        }
        if waiting.asks && self.asks_before(&waiting) {
            let next = waiting.after_question();
            self.overlays.ask(Question::discard(self.patch_name(), next));
            if let Some(call) = waiting.call.take() {
                self.answer_asked(call);
            }
            waiting.stage = Stage::Last(opening, stamp);
            self.checks.open = Some(waiting);
        } else {
            self.open_ready(waiting, next, Start::Opening(opening, stamp));
        }
        false
    }

    /// Asks the player about the large audio of `waiting`. A command of the control
    /// channel hears that now.
    fn ask_about_audio(&mut self, mut waiting: Waiting, asked: Box<Asked>, stamp: Option<Stamp>) {
        let name = waiting.request.name();
        let replaced = self.has_content().then(|| self.patch_name());
        let needs = asked.needs();
        let way = match &waiting.request {
            Request::Open(Opens::Copy { .. }) => Way::Restore,
            _ => Way::Open,
        };
        let title = needs.title(way, &name);
        let text = needs.question(way, &name, replaced.as_deref());
        self.overlays
            .ask(Question::large_audio(waiting.after_question(), title, text));
        if let Some(call) = waiting.call.take() {
            self.answer_asked(call);
        }
        waiting.stage = Stage::Asks(asked, stamp);
        self.checks.open = Some(waiting);
    }

    /// Asks about the large audio of the patch at `path`, which a run was started with.
    pub(crate) fn ask_at_start(&mut self, path: PathBuf, asked: Box<Asked>, stamp: Option<Stamp>) {
        let waiting = self.waiting_for(Request::Open(Opens::File(path)), Stage::Refused(super::TOO_LONG));
        self.ask_about_audio(waiting, asked, stamp);
    }

    /// Goes on with the open of `next`: the player said yes to its large audio.
    pub(crate) fn open_anyway(&mut self, next: &AfterDiscard) {
        let AfterDiscard::Open { id, .. } = next else { return };
        let asks = |open: &mut Waiting| open.id == *id && matches!(open.stage, Stage::Asks(..));
        let Some(mut waiting) = self.checks.open.take_if(asks) else {
            return;
        };
        let stage = std::mem::replace(&mut waiting.stage, Stage::Refused(super::TOO_LONG));
        let Stage::Asks(asked, stamp) = stage else { return };
        waiting.yes = Some(*asked.needs());
        waiting.stage = Stage::Last(Box::new(asked.yes()), stamp);
        self.open_goes_on(waiting);
    }

    /// Whether the player is asked about unsaved changes before `waiting` opens.
    fn asks_before(&mut self, waiting: &Waiting) -> bool {
        self.finish_edits();
        let given_up = waiting.given_up.as_ref() == Some(&self.edits_now());
        (self.unsaved() && !given_up) || self.saves.patch_waits()
    }

    /// Goes on with the open `id`: the player answered the question about unsaved changes.
    pub(crate) fn open_answered(&mut self, id: u64) {
        let is_last = |open: &mut Waiting| open.id == id && matches!(open.stage, Stage::Last(..));
        let Some(mut waiting) = self.checks.open.take_if(is_last) else {
            return;
        };
        waiting.given_up = Some(self.edits_now());
        self.open_goes_on(waiting);
    }

    /// The player does not open what the question about unsaved changes was for, or its
    /// save did not happen. Nothing is said here.
    pub(crate) fn open_not_done(&mut self, next: &AfterDiscard) {
        let AfterDiscard::Open { id, .. } = next else { return };
        let Some(waiting) = self.checks.take_asked(*id) else {
            return;
        };
        self.let_go(waiting);
    }

    /// The player cancelled a question, or the save that it started, so `next` does not
    /// go on.
    pub(crate) fn cancel_open(&mut self, next: &AfterDiscard) {
        if let AfterDiscard::Open { id, .. } = next
            && let Some(waiting) = self.checks.take_asked(*id)
        {
            self.open_cancelled(waiting);
        }
    }

    /// The player does not open what `waiting` is for, and hears so. A recovery copy is
    /// offered again.
    pub(super) fn open_cancelled(&mut self, mut waiting: Waiting) {
        self.alerts.announce(waiting.request.cancelled());
        if let Some(call) = waiting.call.take() {
            call.answer(Err(super::CANCELLED.to_string()));
        }
        self.say_start_notes(&waiting);
        self.let_go(waiting);
    }

    /// Says the warnings of the start again, beside what is said of the patch that was
    /// given then.
    fn say_start_notes(&mut self, waiting: &Waiting) {
        if let Some(file) = waiting.request.opened_file()
            && let Some((_, notes)) = self.start_notes.take_if(|(path, _)| path == file)
        {
            self.add_warning(&notes);
        }
    }

    /// Stops the work of an open that does not go on. A recovery copy is offered again.
    fn let_go(&mut self, mut waiting: Waiting) {
        waiting.give_up(&mut self.checks.looks);
        if let Request::Open(Opens::Copy { offer, .. }) = waiting.request {
            self.recovery_offer = Some(*offer);
        }
    }

    /// Lets an open go whose question, and the save that it started, are gone. One that
    /// was dropped takes its question with it.
    pub(super) fn settle_open(&mut self) {
        let last = self.checks.open.as_ref();
        let last = last.filter(|open| open.is_asked()).map(|open| open.id);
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
        if let Some(waiting) = self.checks.open.take_if(|open| open.is_asked()) {
            self.add_warning(&waiting.request.cancelled());
            self.let_go(waiting);
        }
    }

    /// Opens what nothing is left to ask about.
    fn open_ready(&mut self, waiting: Waiting, next: NextOutput, start: Start) {
        let Request::Open(what) = waiting.request else { return };
        let replaced = self.try_replace_on(next, start);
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
        self.say_start_notes(&waiting);
        if let Some(call) = waiting.call {
            self.answer_opened(call, false);
        }
    }
}
