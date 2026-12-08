//! Saves that wait for their audio files (`docs/design/module-data.md`, A save
//! that waits).
//!
//! A save that has audio to write makes the files off the UI thread, in rounds of
//! work, and ends with the patch as it is then. One that has none ends at once.
//! One save of the patch waits at a time, with what goes on after it, and saves to
//! the library wait in a row of their own, so they outlive the patch. Quit waits
//! for that row, and for work that it stopped.

use crate::clipboard::Copied;
use crate::control::Call;
use crate::question::{AfterDiscard, Kind, Opened, Question};
use crate::undo::History;
use crate::whole_audio::Edits;
use crate::{App, Message, alerts, files};
use loom_host_desktop::audio_file::{self, Stamp};
use loom_host_desktop::audio_folder::{AudioProblem, AudioStore, Plan, Ready, Saved, Work, WorkError};
use loom_host_desktop::patch_file::PatchFileError;
use loom_patch::Patch;
use loom_patch::data::name::{self, visible};
use loom_ui::Effects;
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often the work goes round again for audio that the patch got meanwhile.
/// Audio of files that it named before does not count.
const MOST_ROUNDS: u8 = 2;
/// How long Quit waits for work that it stopped.
const STOP_WAIT: Duration = Duration::from_secs(2);
/// How many saves to the library wait at most, and commands for one save.
const MOST_WAIT: usize = 16;
/// What a bug in the work is logged as.
const WORK: &str = "a save";
/// Why a Save As stops when the file it was to replace is another one.
const CHANGED: &str = "it changed on the disk meanwhile";

/// What became of a save that was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Written {
    /// The patch was written.
    Done,
    /// It is written once its audio is.
    Waits,
    /// It was not written. The status bar says why.
    Not,
}

impl Written {
    /// Whether nothing went wrong so far.
    pub(crate) fn is_fine(self) -> bool {
        self != Self::Not
    }
}

/// Where a save goes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Target {
    /// The file.
    pub path: PathBuf,
    /// For a file that the player chose for this save: what was there then.
    pub chosen: Option<Option<Stamp>>,
}

impl Target {
    /// The patch's own file, or one a command names.
    pub(crate) fn known(path: PathBuf) -> Self {
        Self { path, chosen: None }
    }

    /// A file that the player chose now.
    pub(crate) fn chosen(path: PathBuf) -> Self {
        let there = Stamp::at(&path);
        Self {
            path,
            chosen: Some(there),
        }
    }

    /// Notes the file that this app wrote at `path`, when that is this one.
    fn wrote(&mut self, path: &Path) {
        if let Some(there) = &mut self.chosen
            && is_same(&self.path, path)
        {
            *there = Stamp::at(&self.path);
        }
    }

    /// Notes that a save asked for after this one wrote `path`. When that is this
    /// file, this save would put the older work back, so it fails. The
    /// `chosen` it sets also makes the save's line spoken, which matters only
    /// when the file has gone, since otherwise `changed` fails it first.
    fn overtaken(&mut self, path: &Path) {
        if self.chosen.is_none() && is_same(&self.path, path) {
            self.chosen = Some(None);
        }
    }

    /// Whether it is another file now, or one came up there.
    fn changed(&self) -> bool {
        self.chosen.is_some_and(|there| Stamp::at(&self.path) != there)
    }
}

/// Whether two paths may be one file. Disks differ in what they make of capitals.
fn may_be_same(a: &Path, b: &Path) -> bool {
    a == b || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Whether `written`, which is there, is the file at `path`.
fn is_same(path: &Path, written: &Path) -> bool {
    may_be_same(path, written) && Stamp::at(path) == Stamp::at(written)
}

/// What a round of work gave, on its way to the UI thread.
#[derive(Clone)]
pub(crate) struct Made(Arc<Mutex<Option<Result<Ready, WorkError>>>>);

impl std::fmt::Debug for Made {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Made")
    }
}

impl Made {
    /// Takes it, once.
    fn take(&self) -> Option<Result<Ready, WorkError>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// A round of work that runs or has ended.
#[derive(Debug)]
struct Round {
    id: u64,
    /// Tells the work to stop.
    stop: Arc<AtomicBool>,
    /// What it gave.
    made: Option<Result<Ready, WorkError>>,
    /// How many came before it.
    before: u8,
}

/// The save of the patch that waits.
struct PatchSave {
    target: Target,
    round: Round,
    /// What goes on after it.
    next: Option<AfterDiscard>,
    /// The control channel's commands that wait for it.
    calls: Vec<Call>,
    /// Whether it waits for the end of a drag, and said so.
    dragged: bool,
    /// Which save of the patch it is. One that takes its place has the same.
    slot: u64,
    /// When it was asked for, among all saves.
    order: u64,
}

/// A save to the library that waits.
struct LibrarySave {
    name: String,
    target: Target,
    file: Patch,
    /// The save of the patch that goes first.
    after: Option<u64>,
    /// Its work, once it has started.
    round: Option<Round>,
    /// When it was asked for, among all saves.
    order: u64,
    /// Control channel commands that wait for it to end
    /// (`save_selection`, control-channel.md).
    calls: Vec<Call>,
    /// What of a saved group lost audio that was not in memory, as
    /// `Sampler without its audio`: the save warns with it, as Copy does
    /// (sub-patches.md, Saved groups).
    lost_audio: Option<String>,
}

/// A Quit that waits for the library.
struct Quit {
    /// The patch as it was then: one that was edited is asked about.
    edits: Edits,
}

/// The saves that wait.
#[derive(Default)]
pub(crate) struct Saves {
    patch: Option<PatchSave>,
    /// In the order of the presses.
    library: VecDeque<LibrarySave>,
    /// The files of the library, apart from those of the patch.
    library_store: AudioStore,
    quit: Option<Quit>,
    /// Rounds of work, and saves of the patch, that were started.
    rounds: u64,
    slots: u64,
    /// Saves that were asked for.
    orders: u64,
    /// Work that was told to stop and has not ended.
    stopped: BTreeSet<u64>,
    /// When Quit waits no longer for that.
    quit_by: Option<Instant>,
    /// What the status bar says of a save.
    said: String,
    /// Makes work panic.
    #[cfg(test)]
    panics: bool,
}

impl Saves {
    /// Whether a save of the patch waits.
    pub(crate) fn patch_waits(&self) -> bool {
        self.patch.is_some()
    }

    /// What goes on after the save of the patch that waits.
    pub(crate) fn next(&self) -> Option<&AfterDiscard> {
        self.patch.as_ref()?.next.as_ref()
    }

    /// Whether a save to the library that waits will write the file at `path`.
    pub(crate) fn library_writes(&self, path: &Path) -> bool {
        self.library.iter().any(|save| may_be_same(&save.target.path, path))
    }

    /// Whether a save that waits will write the file at `path`.
    pub(crate) fn writes(&self, path: &Path) -> bool {
        let patch = self.patch.iter().any(|save| may_be_same(&save.target.path, path));
        patch || self.library_writes(path)
    }

    /// The number of a save that is asked for now.
    fn next_order(&mut self) -> u64 {
        self.orders += 1;
        self.orders
    }

    /// Tells work to stop, when it still runs. What it made goes.
    fn stop(&mut self, round: Round) {
        round.stop.store(true, Ordering::Relaxed);
        if round.made.is_none() {
            self.stopped.insert(round.id);
        }
    }

    /// Stops the save of the patch.
    fn stop_patch(&mut self) {
        if let Some(save) = self.patch.take() {
            self.stop(save.round);
            for call in save.calls {
                call.answer(Err("the save was stopped".to_string()));
            }
        }
    }

    /// Stops all saves.
    fn stop_all(&mut self) {
        self.stop_patch();
        for save in std::mem::take(&mut self.library) {
            if let Some(round) = save.round {
                self.stop(round);
            }
            for call in save.calls {
                call.answer(Err("the save was stopped".to_string()));
            }
        }
        self.quit = None;
    }

    /// Keeps `call` until the save to the library at `path` has ended.
    pub(crate) fn hold_library(&mut self, call: Call, path: &Path) {
        match self.library.iter_mut().rev().find(|save| save.target.path == path) {
            Some(save) if save.calls.len() < MOST_WAIT => save.calls.push(call),
            Some(_) => call.answer(Err(format!("{MOST_WAIT} commands wait for this save already"))),
            None => call.answer(Err("the save was stopped".to_string())),
        }
    }

    /// Keeps `call` until the save of the patch has ended.
    pub(crate) fn hold(&mut self, call: Call) {
        match &mut self.patch {
            Some(save) if save.calls.len() < MOST_WAIT => save.calls.push(call),
            Some(_) => call.answer(Err(format!("{MOST_WAIT} commands wait for this save already"))),
            None => call.answer(Err("the save was stopped".to_string())),
        }
    }

    /// The round of work with this number, when it is wanted.
    fn round_mut(&mut self, id: u64) -> Option<&mut Round> {
        let patch = self.patch.iter_mut().map(|save| &mut save.round);
        let library = self.library.iter_mut().filter_map(|save| save.round.as_mut());
        patch.chain(library).find(|round| round.id == id)
    }
}

/// The name of the file at `path`, in quotes, for a message.
fn file_name(path: &Path) -> String {
    name::quoted(&files::display_name(Some(path)))
}

/// What waits for a save, as the status bar says it.
fn then_what(next: &AfterDiscard) -> String {
    match next {
        AfterDiscard::New => "opening a new patch".to_string(),
        AfterDiscard::Close => "quitting".to_string(),
        AfterDiscard::Open { name, what, .. } => match what {
            Opened::Patch => format!("opening {}", name::quoted(name)),
            Opened::Example => "opening an example".to_string(),
            Opened::Copy => "restoring the unsaved changes".to_string(),
        },
    }
}

/// What did not happen, as a save failed that it waited for.
fn not_done(next: &AfterDiscard) -> String {
    match next {
        AfterDiscard::New => "No new patch was opened.".to_string(),
        AfterDiscard::Close => "LoomDSP did not quit.".to_string(),
        AfterDiscard::Open { name, what, .. } => what.not_opened(name),
    }
}

/// The sentences on files of the patch that another program changed or deleted.
fn said_of_lost(saved: &Saved) -> Vec<String> {
    let changed = match saved.changed.as_slice() {
        [] => None,
        [(old, new)] => Some(format!(
            "Another program changed {}, so this patch keeps its audio in {}.",
            name::quoted(old),
            name::quoted(new)
        )),
        several => Some(format!(
            "Another program changed {} audio files, so this patch keeps its audio in new files.",
            several.len()
        )),
    };
    let missing = match saved.missing.as_slice() {
        [] => None,
        [file] => Some(format!("{} was missing, so it was written again.", name::quoted(file))),
        several => Some(format!(
            "{} audio files were missing, so they were written again.",
            several.len()
        )),
    };
    changed.into_iter().chain(missing).collect()
}

/// The files that a save leaves in their place. Undo may bring back a module whose
/// audio is only on disk. A save after that, or after a paste, finds the file of audio
/// that is in memory.
fn files_to_keep(history: &mut History, copied: &Copied, store: &AudioStore) -> BTreeSet<PathBuf> {
    let mut keep = history.audio_files();
    let copied = copied.audio.iter().flat_map(|copied| copied.buffers());
    for audio in history.audio().chain(copied) {
        keep.extend(store.files_of(audio));
    }
    keep
}

impl App {
    /// Saves the patch to `target`, then does `next`. A save of the patch that waits
    /// already is joined when it goes to the same place, and stopped when it does not:
    /// what waits for it waits for this one.
    pub(crate) fn begin_save(&mut self, target: Target, next: Option<AfterDiscard>) -> Written {
        let joins = |save: &PatchSave| target.chosen.is_none() && save.target.path == target.path;
        if self.saves.patch.as_ref().is_some_and(joins) {
            return self.join_save(next);
        }
        let (mut next, mut calls) = (next, Vec::new());
        let slot = match self.saves.patch.take() {
            Some(old) => {
                next = next.or(old.next);
                calls = old.calls;
                self.saves.stop(old.round);
                old.slot
            }
            None => {
                self.saves.slots += 1;
                self.saves.slots
            }
        };
        let goes = Goes {
            target,
            next,
            calls,
            slot,
            order: self.saves.next_order(),
            before: None,
        };
        self.go_on_saving(goes, Ready::default())
    }

    /// A second save joins the one that waits.
    pub(crate) fn join_save(&mut self, next: Option<AfterDiscard>) -> Written {
        if let Some(save) = &mut self.saves.patch {
            save.next = next.or(save.next.take());
        }
        self.say_saving();
        Written::Waits
    }

    /// Says what the save of the patch waits for.
    fn say_saving(&mut self) {
        let Some(save) = &self.saves.patch else { return };
        let name = file_name(&save.target.path);
        let said = match &save.next {
            _ if save.dragged => format!("Saving {name} when the drag ends"),
            Some(next) => format!("Saving {name}, then {}", then_what(next)),
            None => format!("Saving {name}"),
        };
        self.announce_saving(said);
    }

    /// Announces a save that waits.
    fn announce_saving(&mut self, said: String) {
        self.alerts.announce(said.clone());
        self.saves.said = said;
    }

    /// Takes back what the status bar says of a save that goes on no more.
    fn unsay_saving(&mut self) {
        let said = std::mem::take(&mut self.saves.said);
        if !said.is_empty() && self.alerts.status() == said {
            self.alerts.say("");
        }
    }

    /// Stops the save of the patch, as Don't Save does.
    pub(crate) fn stop_save(&mut self) {
        if self.saves.patch_waits() {
            self.saves.stop_patch();
            self.unsay_saving();
        }
    }

    /// The patch that was to open after the save does not any more. The save goes on.
    pub(crate) fn forget_open_after_save(&mut self) {
        if let Some(save) = &mut self.saves.patch {
            save.next = None;
            self.say_saving();
        }
    }

    /// The player does not want what waited for a save any more. The save goes on.
    pub(crate) fn forget_after_save(&mut self) {
        if self.take_back_quit() {
            self.say_library();
        }
        if let Some(save) = &mut self.saves.patch
            && save.next.take().is_some()
        {
            self.say_saving();
        }
    }

    /// A drag is open. Groups of steps that another action may end are ended, as
    /// any save does.
    pub(crate) fn is_dragging(&mut self) -> bool {
        self.close_part_authors_edit();
        self.close_pending_arrow_group();
        self.reader_event(crate::edits::ReaderEvent::Close);
        self.session.edits.gesture_open()
    }

    /// Starts a round of work off the UI thread.
    fn start_round(&mut self, work: Work, before: u8) -> Round {
        self.saves.rounds += 1;
        let id = self.saves.rounds;
        let stop = Arc::new(AtomicBool::new(false));
        let asked = Arc::clone(&stop);
        let folder = work.folder_name().to_string();
        #[cfg(test)]
        let panics = self.saves.panics;
        self.effect(Effects::work(move || {
            let made = audio_file::guarded(WORK, || {
                #[cfg(test)]
                assert!(!panics, "a bug");
                Ok(work.run(&|| asked.load(Ordering::Relaxed)))
            });
            let made = made.unwrap_or_else(|_| {
                let reason = AudioProblem::Failed;
                Err(WorkError::Failed(PatchFileError::Audio { folder, reason }))
            });
            Message::AudioMade(id, Made(Arc::new(Mutex::new(Some(made)))))
        }));
        Round {
            id,
            stop,
            made: None,
            before,
        }
    }

    /// A round of work ended.
    pub(crate) fn audio_made(&mut self, id: u64, made: &Made) {
        self.saves.stopped.remove(&id);
        // What no save wants goes with its files.
        let made = made.take();
        if let Some(round) = self.saves.round_mut(id) {
            round.made = made;
        }
    }

    /// Goes on with the saves that can. Runs after every message.
    pub(crate) fn pump_saves(&mut self) {
        if self.quit {
            return;
        }
        self.pump_patch_save();
        self.pump_library();
        self.pump_quit();
    }

    /// Goes on with the save of the patch, when its work has ended.
    fn pump_patch_save(&mut self) {
        let Some(save) = &self.saves.patch else { return };
        if save.round.made.is_none() {
            return;
        }
        let fails = matches!(save.round.made, Some(Err(_)));
        // The question may be whether to go on.
        if save.next.is_some() && self.overlays.question.is_some() {
            return;
        }
        if !fails && self.is_dragging() {
            if let Some(save) = &mut self.saves.patch
                && !std::mem::replace(&mut save.dragged, true)
            {
                self.say_saving();
            }
            return;
        }
        let Some(save) = self.saves.patch.take() else { return };
        self.saves.said.clear();
        let goes = Goes {
            target: save.target,
            next: save.next,
            calls: save.calls,
            slot: save.slot,
            order: save.order,
            before: Some(save.round.before),
        };
        match save.round.made {
            Some(Ok(ready)) => {
                // What is typed has no place to go to after these.
                if goes.next.is_some() && !self.ready_to_save() {
                    if let Some(next) = &goes.next {
                        self.alerts.warn_after(&not_done(next));
                        self.open_not_done(next);
                    }
                    self.answer_saved(goes.calls, false);
                    return;
                }
                self.go_on_saving(goes, ready);
            }
            Some(Err(WorkError::Failed(error))) => {
                self.save_failed(goes, &not_saved(&error));
            }
            // Its answer was asked for, so it was not stopped.
            Some(Err(WorkError::Stopped)) | None => self.answer_saved(goes.calls, false),
        }
    }

    /// Saves the patch as it is now, when all of its audio is ready. Otherwise the
    /// work goes round again.
    fn go_on_saving(&mut self, goes: Goes, ready: Ready) -> Written {
        self.close_part_authors_edit();
        let patch = self.current_patch();
        if let Err(error) = crate::patch_file::check_size(&patch) {
            return self.save_failed(goes, &not_saved(&error));
        }
        if goes.target.changed() {
            return self.save_failed(goes, &format!("{CHANGED}. Save again."));
        }
        let store = &mut self.session.audio.store;
        match store.plan(patch.clone(), &goes.target.path, ready) {
            Plan::Work(work) => {
                let before = goes.before.map_or(0, |before| before + u8::from(work.counts()));
                if before > MOST_ROUNDS {
                    return self.save_failed(goes, "its audio changed while it was being saved. Save again.");
                }
                let round = self.start_round(work, before);
                self.saves.patch = Some(PatchSave {
                    target: goes.target,
                    round,
                    next: goes.next,
                    calls: goes.calls,
                    dragged: false,
                    slot: goes.slot,
                    order: goes.order,
                });
                self.say_saving();
                Written::Waits
            }
            Plan::Ready(ready) => self.write_patch(goes, patch, ready),
        }
    }

    /// Writes `patch` with its audio, which is `ready`. On success the target
    /// becomes the current file and the unsaved mark clears.
    fn write_patch(&mut self, goes: Goes, patch: Patch, ready: Ready) -> Written {
        let path = goes.target.path.clone();
        let store = &mut self.session.audio.store;
        store.keep(files_to_keep(&mut self.session.edits.history, &self.copied, store));
        let write = |patch: &Patch| crate::patch_file::save(patch, &path);
        let saved = match store.save_ready(patch.clone(), &path, ready, write) {
            Ok(saved) => saved,
            Err(error) => return self.save_failed(goes, &not_saved(&error)),
        };
        self.checks.saved();
        self.wrote(&path, goes.order);
        self.alerts.clear(alerts::Cause::File);
        self.run_files.left_behind(&saved.left_behind);
        let short = format!("Saved {}", file_name(&path));
        let long = format!("saved {}", visible(&path.display().to_string()));
        let waited = goes.before.is_some().then_some(long.as_str());
        self.say_saved(&short, &long, &saved, waited, false);
        self.session.audio.store.patch_saved(&patch);
        self.session.document.saved(path, patch);
        self.session.edits.history.mark_saved();
        self.remember_current();
        // The file holds the work now: the copy goes.
        self.autosave(Instant::now());
        self.answer_saved(goes.calls, true);
        if let Some(next) = goes.next {
            self.proceed(next);
        }
        Written::Done
    }

    /// The save with the number `order` wrote `path`: those after it know the file,
    /// and one to the library from before it does not put older work back.
    fn wrote(&mut self, path: &Path, order: u64) {
        let older = self.saves.library.iter_mut().filter(|save| save.order < order);
        older.for_each(|save| save.target.overtaken(path));
        let patch = self.saves.patch.iter_mut().filter(|save| save.order > order);
        let library = self.saves.library.iter_mut().filter(|save| save.order > order);
        let waiting = patch
            .map(|save| &mut save.target)
            .chain(library.map(|save| &mut save.target));
        waiting.for_each(|target| target.wrote(path));
        // What is asked about is a save that is still to come.
        let question = self.overlays.question.as_mut().and_then(Question::target_mut);
        question.into_iter().for_each(|target| target.wrote(path));
        if let Some(target) = self.asked_target() {
            target.wrote(path);
        }
    }

    /// Says why the patch was not saved, and what did not go on then.
    fn save_failed(&mut self, goes: Goes, why: &str) -> Written {
        let mut message = format!("Could not save {}: {why}", file_name(&goes.target.path));
        if let Some(next) = &goes.next {
            message = format!("{message} {}", not_done(next));
            self.open_not_done(next);
        }
        self.show_error(&message);
        self.alerts.error(alerts::Cause::File, message);
        self.answer_saved(goes.calls, false);
        Written::Not
    }

    /// Says what was saved, which files another program changed or deleted, and
    /// which audio was not copied. `spoken` is what a screen reader hears when
    /// the player waited for it, and `None` when they did not. It is a
    /// warning when audio was not copied or `warn` says so, as for a group
    /// saved without its audio.
    fn say_saved(&mut self, short: &str, long: &str, saved: &Saved, spoken: Option<&str>, warn: bool) {
        let lost = said_of_lost(saved);
        let left = saved
            .left_behind
            .iter()
            .map(|left| format!("{} was not copied: {}", name::quoted(&left.file), left.reason));
        let left = left.collect::<Vec<String>>().join("; ");
        // A warning is heard as shown, so it starts from the short line,
        // without the path, as Copy's warning has none.
        let mut said = match (lost.is_empty(), warn) {
            (true, false) => long.to_string(),
            (true, true) => short.to_string(),
            (false, _) => format!("{short}. {}", lost.join(" ")),
        };
        if !left.is_empty() {
            let dot = if said.ends_with('.') { "" } else { "." };
            said = format!("{said}{dot} {left}");
        }
        if warn || !lost.is_empty() || !left.is_empty() {
            self.alerts.warn(said);
        } else if let Some(words) = spoken {
            self.alerts.announce_as(said, words);
        } else {
            self.alerts.say(said);
        }
    }

    /// Answers the control channel's commands that waited for a save.
    fn answer_saved(&mut self, calls: Vec<Call>, saved: bool) {
        for call in calls {
            self.answer_save(call, saved);
        }
    }

    /// [`App::save_library_written`] for a test, with no audio left out: true
    /// when the file was written or waits.
    #[cfg(test)]
    pub(crate) fn save_library_file(&mut self, file: Patch, target: Target, name: String) -> bool {
        self.save_library_written(file, target, name, None).is_fine()
    }

    /// Writes `file`, the sub-patch or group `name`, to the library, after
    /// the saves that wait already, and says whether it was written now,
    /// waits, or could not be. The same file to the same place again is one
    /// save. `lost_audio` names what of a saved group lost audio that was
    /// not in memory, which the save then says.
    pub(crate) fn save_library_written(
        &mut self,
        file: Patch,
        target: Target,
        name: String,
        lost_audio: Option<String>,
    ) -> Written {
        let order = self.saves.next_order();
        let mut to_it = self.saves.library.iter_mut().rev();
        if let Some(last) = to_it.find(|save| save.target.path == target.path)
            && last.file == file
        {
            // A newer choice in the dialog takes the place of the older; a
            // target nobody chose keeps the stamp of the one that was chosen,
            // so a file that appeared since still stops the write.
            if target.chosen.is_some() {
                last.target = target;
            }
            last.lost_audio = last.lost_audio.take().or(lost_audio);
            // It is asked for now.
            last.order = order;
            self.say_library();
            return Written::Waits;
        }
        if self.saves.library.len() >= MOST_WAIT {
            let why = format!("{MOST_WAIT} saves to the library wait already. Save again later.");
            self.library_failed(&name, &target.path, &why);
            return Written::Not;
        }
        if let Some(folder) = target.path.parent()
            && let Err(error) = std::fs::create_dir_all(folder)
        {
            self.library_failed(&name, &target.path, &format!("{error}."));
            return Written::Not;
        }
        self.saves.library_store.learn(&self.session.audio.store);
        let save = LibrarySave {
            name,
            target,
            file,
            after: self.saves.patch.as_ref().map(|save| save.slot),
            round: None,
            order,
            calls: Vec::new(),
            lost_audio,
        };
        let waits = save.after.is_some() || !self.saves.library.is_empty();
        if waits {
            self.saves.library.push_back(save);
            self.say_library();
            return Written::Waits;
        }
        self.go_on_library(save, None, Ready::default())
    }

    /// Says which save to the library is under way.
    fn say_library(&mut self) {
        let Some(save) = self.saves.library.front() else { return };
        let then = if self.saves.quit.is_some() {
            ", then quitting"
        } else {
            ""
        };
        let said = format!("Saving {}{then}", name::quoted(&save.name));
        self.announce_saving(said);
    }

    /// Goes on with the saves to the library that can.
    fn pump_library(&mut self) {
        loop {
            let patch_slot = self.saves.patch.as_ref().map(|save| save.slot);
            let Some(save) = self.saves.library.front() else { return };
            let ready = match &save.round {
                Some(round) => round.made.is_some(),
                None => save.after.is_none() || save.after != patch_slot,
            };
            if !ready {
                return;
            }
            let Some(mut save) = self.saves.library.pop_front() else {
                return;
            };
            self.saves.said.clear();
            match save.round.take() {
                None => {
                    self.go_on_library(save, None, Ready::default());
                }
                Some(Round {
                    made: Some(Ok(ready)),
                    before,
                    ..
                }) => {
                    self.go_on_library(save, Some(before), ready);
                }
                Some(Round { made, .. }) => {
                    let why = match made {
                        Some(Err(WorkError::Failed(error))) => format!("{error}."),
                        _ => "it was stopped.".to_string(),
                    };
                    self.library_failed(&save.name, &save.target.path, &why);
                    self.answer_saved(save.calls, false);
                }
            }
            if self.saves.quit.is_some() {
                self.say_library();
            }
            if let (Some(save), Some(question)) = (self.saves.library.front(), self.overlays.question.as_mut()) {
                question.still_saving(name::shown(&save.name));
            }
        }
    }

    /// Writes a save to the library when all of its audio is ready. Otherwise there is
    /// work first.
    fn go_on_library(&mut self, mut save: LibrarySave, before: Option<u8>, ready: Ready) -> Written {
        let encoded = self.session.audio.store.encoded().clone();
        let mut store = std::mem::take(&mut self.saves.library_store).with_encoded(encoded);
        let path = save.target.path.clone();
        let why = if let Err(error) = crate::patch_file::check_size(&save.file) {
            format!("{error}.")
        } else if save.target.changed() {
            format!("{CHANGED}. Save again.")
        } else if let Some(why) = save.file.group.then(|| self.not_a_group(&path)).flatten() {
            // Asked again as the file is written: a save that waited before
            // this one may have put a sub-patch there (sub-patches.md, Saved
            // groups).
            why
        } else {
            match store.plan(save.file.clone(), &path, ready) {
                Plan::Work(work) => {
                    let before = before.map_or(0, |before| before + u8::from(work.counts()));
                    if before <= MOST_ROUNDS {
                        self.saves.library_store = store;
                        save.round = Some(self.start_round(work, before));
                        self.saves.library.push_front(save);
                        self.say_library();
                        return Written::Waits;
                    }
                    "its audio changed while it was being saved. Save again.".to_string()
                }
                Plan::Ready(ready) => {
                    store.keep(files_to_keep(&mut self.session.edits.history, &self.copied, &store));
                    let write = |patch: &Patch| crate::patch_file::save(patch, &path);
                    // A saved group says how many tiles it holds. A screen
                    // reader hears the short line when the player waited
                    // for it: on the dialog or on its audio (sub-patches.md,
                    // Library and Saved groups).
                    let count = save
                        .file
                        .group
                        .then(|| crate::clipboard::tiles(group_tiles(&save.file)));
                    let spoken = before.is_some() || save.target.chosen.is_some();
                    match store.save_ready(save.file, &path, ready, write) {
                        Ok(saved) => {
                            self.saves.library_store = store;
                            self.checks.saved();
                            self.wrote(&path, save.order);
                            self.alerts.clear(alerts::Cause::File);
                            let quoted = name::quoted(&save.name);
                            let name = name::shown(&save.name);
                            let path = visible(&path.display().to_string());
                            // Audio left out is said as Copy says it
                            // (clipboard.md, Audio).
                            let (short, long) = match (&save.lost_audio, &count) {
                                // As Copy says it, of the modules that lost
                                // their audio (clipboard.md, Audio).
                                (Some(lost), _) => (format!("Saved {quoted}: {lost}"), String::new()),
                                (None, Some(count)) => (
                                    format!("Saved {quoted}: {count}"),
                                    format!("saved {name} ({count}) to {path}"),
                                ),
                                (None, None) => (format!("Saved {quoted}"), format!("saved {name} to {path}")),
                            };
                            let spoken = spoken.then_some(short.as_str());
                            self.say_saved(&short, &long, &saved, spoken, save.lost_audio.is_some());
                            self.answer_saved(save.calls, true);
                            // A new or changed item shows in the slots' Swap lists.
                            self.refresh_library_items();
                            return Written::Done;
                        }
                        Err(error) => format!("{error}."),
                    }
                }
            }
        };
        self.saves.library_store = store;
        self.library_failed(&save.name, &path, &why);
        self.answer_saved(save.calls, false);
        Written::Not
    }

    /// Says why a sub-patch was not saved. A Quit that waited does not go on.
    fn library_failed(&mut self, name: &str, path: &Path, why: &str) -> bool {
        let name = name::shown(name);
        let mut message = visible(&format!("Could not save {name} to \"{}\": {why}", path.display()));
        if self.take_back_quit() {
            message = format!("{message} {}", not_done(&AfterDiscard::Close));
        }
        self.show_error(&message);
        self.alerts.error(alerts::Cause::File, message);
        false
    }

    /// Quits, now that the patch is dealt with. Waits for saves to the library, and
    /// asks whether to when it waits already.
    pub(crate) fn quit_after_saves(&mut self) {
        let Some(save) = self.saves.library.front() else {
            self.quit = true;
            return;
        };
        if self.saves.quit.is_some() {
            self.overlays.ask(Question::quit_anyway(name::shown(&save.name)));
            return;
        }
        // It is newer than an open that waits for its check.
        self.checks.drop_open(None);
        self.saves.quit = Some(Quit {
            edits: self.edits_now(),
        });
        self.say_library();
    }

    /// Closes the question whether to quit anyway.
    fn drop_quit_question(&mut self) {
        let is_open = matches!(
            self.overlays.question.as_ref().map(Question::kind),
            Some(Kind::QuitAnyway { .. })
        );
        if is_open {
            self.overlays.question = None;
        }
    }

    /// A Quit that waits does not go on. Whether there was one.
    pub(crate) fn take_back_quit(&mut self) -> bool {
        let waited = self.saves.quit.take().is_some();
        if waited {
            self.drop_quit_question();
        }
        waited
    }

    /// Quits once the library has all of its files.
    fn pump_quit(&mut self) {
        if !self.saves.library.is_empty() || self.saves.quit.is_none() {
            return;
        }
        self.drop_quit_question();
        if self.overlays.question.is_some() {
            return;
        }
        let Some(quit) = self.saves.quit.take() else { return };
        self.finish_edits();
        if quit.edits == self.edits_now() && !self.saves.patch_waits() {
            self.quit = true;
        } else {
            self.after_discard(AfterDiscard::Close);
        }
    }

    /// Stops all saves as the app quits. True while it waits for their work to end.
    pub(crate) fn quit_waits(&mut self) -> bool {
        self.saves.stop_all();
        self.unsay_saving();
        if self.saves.stopped.is_empty() {
            return false;
        }
        let now = self.clock.now();
        now < *self.saves.quit_by.get_or_insert(now + STOP_WAIT)
    }

    /// When Quit waits no longer for work that it stopped.
    pub(crate) fn quit_deadline(&self) -> Option<loom_ui::Deadline<Message>> {
        self.saves.quit_by.map(|at| loom_ui::Deadline {
            at,
            message: Message::QuitLimit,
        })
    }

    /// Saves the patch to `path`, and waits for its audio. True when it was written.
    #[cfg(test)]
    pub(crate) fn write_to(&mut self, path: PathBuf) -> bool {
        let written = self.begin_save(Target::known(path), None);
        self.end_save(written.is_fine())
    }

    /// Save, and waits for its audio. True when the patch was written.
    #[cfg(test)]
    pub(crate) fn save_now(&mut self) -> bool {
        let fine = self.save();
        self.end_save(fine)
    }

    /// Runs the work of a save that was `fine` so far, unless it is held. True when
    /// the patch was written.
    #[cfg(test)]
    fn end_save(&mut self, fine: bool) -> bool {
        if fine && self.saves.patch_waits() {
            self.send(Message::Tick);
            return !self.saves.patch_waits() && self.alerts.status().to_lowercase().starts_with("saved");
        }
        fine
    }
}

/// A save of the patch as it goes on.
struct Goes {
    target: Target,
    next: Option<AfterDiscard>,
    calls: Vec<Call>,
    slot: u64,
    order: u64,
    /// How many rounds came before the last one, when there was one.
    before: Option<u8>,
}

/// Why a patch is not saved, and what the player can do.
fn not_saved(error: &PatchFileError) -> String {
    let what_helps = match error {
        PatchFileError::AudioTooLarge => " Remove some audio, then save again.",
        _ => "",
    };
    format!("{error}. Your changes are not saved.{what_helps}")
}

/// How many tiles a saved group's file holds: its modules, less the parts
/// that fill its slots, which are not tiles of their own.
fn group_tiles(file: &Patch) -> usize {
    let parts = file.modules.iter().filter_map(|m| m.slot.as_ref()?.part).count();
    file.modules.len() - parts
}

#[cfg(test)]
mod tests;
