//! Checks of whole audio files, off the UI thread (module-data.md, Whole
//! files).
//!
//! A linked library item is taken only when its audio is whole. So a patch
//! that links such items waits for a check before it opens, and so do a
//! library item and a library part that link them. A restore does not wait:
//! its check only says whether a save may clean up.

use crate::control::Call;
use crate::question::AfterDiscard;
use crate::settings::RigLibrary;
use crate::slots::SwapTarget;
use crate::{App, Message, browser, files, terminal};
use loom_canvas::BrowserPlacement;
use loom_core::{ModuleId, Registry};
use loom_host_desktop::audio_file::{self, AudioCheck, WholeAudio};
use loom_patch::data::name;
use loom_patch::{IsWholeAudio, Library, LibraryError, ModulePath, Patch};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long an open, an added item, and a library part wait for their check.
const LIMIT: Duration = Duration::from_secs(30);
/// What a check reads, as a report of a bug in it says.
const CHECKED: &str = "the audio of a patch";
/// Why a part did not go in, when the player chose another for its slot.
pub(crate) const CHOSEN: &str = "another choice was made for its slot";
/// The answer to a command whose open did not happen.
const DROPPED: &str = "the open was dropped for something newer";
/// Most checks that run at a time. One that does not end, as on a disk that does
/// not answer, counts until it does.
const MOST_RUNNING: usize = 4;

/// A library whose audio files are asked about in one way.
pub(crate) struct CheckedLibrary {
    library: RigLibrary,
    /// Tells whether a file is whole.
    ask: Rc<RefCell<IsWholeAudio>>,
    /// Whether a file was asked about that no check has seen.
    unseen: Rc<Cell<bool>>,
}

impl CheckedLibrary {
    /// Of what a check `found`. A file that it did not see is not whole, and neither
    /// is one that is gone or changed since. Without
    /// one, [`CheckedLibrary::needs_check`] says whether one is needed.
    pub(crate) fn new(library: RigLibrary, found: Option<WholeAudio>) -> Self {
        let unseen = Rc::new(Cell::new(false));
        let saw = Rc::clone(&unseen);
        let ask = move |base: &Path, file: &str| match &found {
            Some(found) => found.is_whole_still(base, file),
            None => {
                saw.set(true);
                false
            }
        };
        Self {
            library,
            ask: Rc::new(RefCell::new(ask)),
            unseen,
        }
    }

    /// One that reads the files it is asked about.
    fn reading(library: RigLibrary, mut check: AudioCheck) -> Self {
        Self {
            library,
            ask: Rc::new(RefCell::new(move |base: &Path, file: &str| check.is_whole(base, file))),
            unseen: Rc::default(),
        }
    }

    /// Whether what was read from this library needs a check first.
    pub(crate) fn needs_check(&self) -> bool {
        self.unseen.get()
    }
}

impl Library for CheckedLibrary {
    fn read(&self, path: &str) -> Result<Patch, LibraryError> {
        self.library.read(path)
    }

    fn audio_check(&self) -> Box<IsWholeAudio> {
        let ask = Rc::clone(&self.ask);
        Box::new(move |base, file| (ask.borrow_mut())(base, file))
    }
}

/// What waits for a check.
#[derive(Debug, Clone)]
pub(crate) enum Request {
    /// A patch that is opened. Not [`AfterDiscard::OpenDialog`]: its file is
    /// known by now.
    Open { path: PathBuf, next: AfterDiscard },
    /// A library item that is added to a level.
    Insert {
        item: browser::LibraryItem,
        linked: bool,
        placement: BrowserPlacement,
        level: ModulePath,
    },
    /// A library part, by its path in the library, that goes into a slot of a role.
    Swap {
        slot: u32,
        role: &'static str,
        part: String,
        file: PathBuf,
    },
}

impl Request {
    /// The file that is read first.
    fn file(&self) -> &Path {
        match self {
            Self::Open { path, .. } => path,
            Self::Insert { item, .. } => &item.path,
            Self::Swap { file, .. } => file,
        }
    }

    /// Its name as the player reads it.
    fn name(&self) -> String {
        let name = match self {
            Self::Open { path, .. } => return name::shown(&files::display_name(Some(path))),
            Self::Insert { item, .. } => item.name.as_str().into(),
            Self::Swap { file, .. } => file.file_stem().unwrap_or_default().to_string_lossy(),
        };
        name::shown(&name)
    }

    /// What the player is told when what it is for is gone.
    fn gone(&self) -> String {
        let name = self.name();
        match self {
            Self::Open { .. } => format!("\"{name}\" was not opened"),
            Self::Insert { .. } => format!("{name} was not added: the place for it is gone"),
            Self::Swap { .. } => format!("{name} was not put in: its slot is gone"),
        }
    }
}

impl Waiting {
    /// Ends its check, and returns what that found. `None` when a save has written
    /// since, which may be what was read.
    fn end(&self, saves: u64) -> Option<WholeAudio> {
        self.stop.store(true, Ordering::Relaxed);
        (self.saves == saves).then(|| self.found.so_far())
    }

    /// Stops its check, and answers its command.
    fn give_up(self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(call) = self.call {
            call.answer(Err(DROPPED.to_string()));
        }
    }
}

/// What tells whether the player changed the patch.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Edits {
    steps: u64,
    info: loom_patch::Metadata,
    authors: bool,
    draft: bool,
}

/// A request, and its check.
struct Waiting {
    request: Request,
    /// Which check it is.
    id: u64,
    /// When it started.
    since: Instant,
    /// Whether it goes on as soon as it can: its check ended, or its time did.
    ready: bool,
    /// What the check found so far.
    found: WholeAudio,
    /// Tells the check to give up.
    stop: Arc<AtomicBool>,
    /// The patch as the player had it then.
    edits: Edits,
    /// [`Checks::saves`] then.
    saves: u64,
    /// The control channel's command that waits for it.
    call: Option<Call>,
}

/// A check after a restore.
struct Restored {
    id: u64,
    session: u64,
    files: Vec<(PathBuf, String)>,
    found: WholeAudio,
    stop: Arc<AtomicBool>,
}

/// The checks of whole audio files.
#[derive(Default)]
pub(crate) struct Checks {
    /// The open that waits.
    open: Option<Waiting>,
    /// The items and parts that wait, in the order they were asked for.
    parts: VecDeque<Waiting>,
    /// Whether what is asked for now is the first of them, read again.
    again: bool,
    /// What was dropped, as the player is told.
    dropped: Vec<String>,
    restored: Option<Restored>,
    /// What the check of a patch found that the player is asked about again, and
    /// [`Checks::saves`] as it started.
    found: Option<(PathBuf, WholeAudio, u64)>,
    /// A clone is held by each check that has not ended.
    running: Arc<()>,
    /// Checks started.
    started: u64,
    /// Files that a save has written in this run.
    saves: u64,
}

impl Checks {
    /// Notes that a save wrote a patch.
    pub(crate) fn saved(&mut self) {
        self.saves += 1;
    }

    /// Whether an open waits for a check.
    pub(crate) fn open_waits(&self) -> bool {
        self.open.is_some()
    }

    /// Lets the open that waits go, without its answer. `newer` is the file that is
    /// opened in its place.
    pub(crate) fn drop_open(&mut self, newer: Option<&Path>) {
        self.found = None;
        if let Some(open) = self.open.take() {
            if newer != Some(open.request.file()) {
                self.dropped.push(format!("\"{}\" was not opened", open.request.name()));
            }
            open.give_up();
        }
    }

    /// Lets a part that waits for `slot` go, for the reason `why`. Not said of one that
    /// is asked for again, the library part `newer`.
    pub(crate) fn drop_swap(&mut self, slot: u32, newer: Option<&str>, why: &str) {
        let of_slot = |waiting: &mut Waiting| matches!(waiting.request, Request::Swap { slot: of, .. } if of == slot);
        while let Some(at) = self.parts.iter_mut().position(of_slot) {
            let Some(waiting) = self.parts.remove(at) else { return };
            if !matches!(&waiting.request, Request::Swap { part, .. } if Some(&**part) == newer) {
                self.dropped
                    .push(format!("{} was not put in: {why}", waiting.request.name()));
            }
            waiting.give_up();
        }
    }

    /// Forgets what a check found for a patch that is not opened now.
    pub(crate) fn forget_found(&mut self) {
        self.found = None;
    }

    /// Stops all checks, as their patch goes.
    pub(crate) fn stop(&mut self) {
        self.drop_open(None);
        for waiting in std::mem::take(&mut self.parts) {
            self.dropped.push(waiting.request.gone());
            waiting.give_up();
        }
        if let Some(restored) = self.restored.take() {
            restored.stop.store(true, Ordering::Relaxed);
        }
    }

    /// What a check found for the patch at `path`, when the player was only asked
    /// about unsaved changes since.
    fn take_found(&mut self, path: &Path) -> Option<WholeAudio> {
        let (file, found, saves) = self.found.take()?;
        (file == path && saves == self.saves).then_some(found)
    }

    /// Keeps `call` until the open that waits is done.
    pub(crate) fn hold(&mut self, call: Call) {
        match &mut self.open {
            Some(waiting) => waiting.call = Some(call),
            None => call.answer(Err(DROPPED.to_string())),
        }
    }

    /// All that waits.
    fn waiting(&mut self) -> impl Iterator<Item = &mut Waiting> {
        self.open.iter_mut().chain(&mut self.parts)
    }
}

/// Reads the audio of all that the patch `file` links.
fn check_linked(file: &Path, library: RigLibrary, check: AudioCheck, registry: &Registry) {
    // What cannot be read is said by what reads it next.
    if let Ok(mut patch) = crate::patch_file::load(file) {
        patch.refresh_linked(&CheckedLibrary::reading(library, check), registry);
    }
}

/// What a check finds of all that the patch `file` links, for a run that has no
/// window yet. It waits for it at most as long as a window would.
pub(crate) fn check_now(file: &Path, library: RigLibrary, test_modules: bool) -> WholeAudio {
    let patch = file.to_path_buf();
    check_by(file, LIMIT, move |check| {
        check_linked(&patch, library, check, &crate::registry(test_modules));
    })
}

/// What `work` finds of the patch `file` within `limit`, on a thread of its own. A
/// line says what is waited for, and another one that it was not, or that it did not
/// start.
fn check_by(file: &Path, limit: Duration, work: impl FnOnce(AudioCheck) + Send + 'static) -> WholeAudio {
    let name = name::shown(&files::display_name(Some(file)));
    terminal::line(&format!("Checking {name}"));
    let found = WholeAudio::default();
    let stop = Arc::new(AtomicBool::new(false));
    let check = {
        let stop = Arc::clone(&stop);
        AudioCheck::filling(found.clone(), move || stop.load(Ordering::Relaxed))
    };
    let (end, ended) = std::sync::mpsc::channel();
    let thread = std::thread::Builder::new().name("loom-audio-check".to_string());
    let started = thread.spawn(move || {
        let _ = audio_file::guarded(CHECKED, || {
            work(check);
            Ok(())
        });
        let _ = end.send(());
    });
    if let Some(line) = unchecked_line(&name, started.is_ok(), || ended.recv_timeout(limit).is_ok(), limit) {
        stop.store(true, Ordering::Relaxed);
        terminal::line(&line);
    }
    found.so_far()
}

/// What is said of a check of the patch `name` that was not `started`, or has not
/// `ended` in the time of `limit`.
fn unchecked_line(name: &str, started: bool, ended: impl FnOnce() -> bool, limit: Duration) -> Option<String> {
    if !started {
        return Some(format!(
            "{name}: its library items were not checked. The stored copies are used."
        ));
    }
    (!ended()).then(|| {
        let seconds = limit.as_secs();
        format!(
            "{name}: its library items were not checked in {seconds} seconds. Where that is so, the stored copy is used."
        )
    })
}

impl App {
    /// The library for a patch at `path` that opens now. With what a check found,
    /// when there was one.
    pub(crate) fn library_to_open(&mut self, path: &Path) -> CheckedLibrary {
        let found = self.checks.take_found(path);
        CheckedLibrary::new(self.rig.library(), found)
    }

    /// Checks the audio of all that `request` links, and goes on with it then. An
    /// open takes the place of an older one, and a part that of an older one for the
    /// same slot. Other items and parts wait in order.
    pub(crate) fn wait_for_check(&mut self, request: Request) {
        self.checks.forget_found();
        match &request {
            Request::Open { path, .. } => {
                self.checks.drop_open(Some(path));
                // A Quit that waits is older.
                self.take_back_quit();
            }
            Request::Swap { slot, part, .. } => self.checks.drop_swap(*slot, Some(part), CHOSEN),
            Request::Insert { .. } => {}
        }
        self.alerts.announce(format!("Checking {}", request.name()));
        let file = request.file().to_path_buf();
        let library = self.rig.library();
        let registry = Arc::clone(self.session.controller.registry());
        let found = WholeAudio::default();
        let stop = Arc::new(AtomicBool::new(false));
        let check = {
            let stop = Arc::clone(&stop);
            AudioCheck::filling(found.clone(), move || stop.load(Ordering::Relaxed))
        };
        let started = self.start_check(move || check_linked(&file, library, check, &registry));
        let waiting = Waiting {
            request,
            id: self.checks.started,
            since: self.clock.now(),
            ready: !started,
            found,
            stop,
            edits: self.edits_now(),
            saves: self.checks.saves,
            call: None,
        };
        if matches!(waiting.request, Request::Open { .. }) {
            self.checks.open = Some(waiting);
        } else if std::mem::take(&mut self.checks.again) {
            self.checks.parts.push_front(waiting);
        } else {
            self.checks.parts.push_back(waiting);
        }
    }

    /// Checks whether `files` of a restored copy are whole, before a save may
    /// clean up.
    pub(crate) fn check_restored(&mut self, files: Vec<(PathBuf, String)>) {
        let found = WholeAudio::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut check = {
            let stop = Arc::clone(&stop);
            AudioCheck::filling(found.clone(), move || stop.load(Ordering::Relaxed))
        };
        let named = files.clone();
        let started = self.start_check(move || {
            // One that is not whole settles it.
            let _ = named.iter().all(|(base, file)| check.is_whole(base, file));
        });
        self.checks.restored = Some(Restored {
            id: self.checks.started,
            session: self.session.id,
            files,
            found,
            stop,
        });
        if started {
            self.run_files.check_orphan();
        } else {
            self.audio_checked(self.checks.started);
        }
    }

    /// Runs `work` off the UI thread, as a check of its own. False when too many
    /// run already: then nothing is checked.
    fn start_check(&mut self, work: impl FnOnce() + Send + 'static) -> bool {
        self.checks.started += 1;
        // One is the app's own.
        if Arc::strong_count(&self.checks.running) > MOST_RUNNING {
            return false;
        }
        let id = self.checks.started;
        let running = Arc::clone(&self.checks.running);
        self.effect(loom_ui::Effects::work(move || {
            let _ = audio_file::guarded(CHECKED, || {
                work();
                Ok(())
            });
            drop(running);
            Message::AudioChecked(id)
        }));
        true
    }

    /// The check `id` ended.
    pub(crate) fn audio_checked(&mut self, id: u64) {
        self.audio_check_limit(id);
        if let Some(restored) = self.checks.restored.take_if(|restored| restored.id == id) {
            let Restored {
                session, files, found, ..
            } = restored;
            if session == self.session.id {
                let whole = files.iter().all(|(base, file)| found.is_whole_still(base, file));
                self.session.audio.store.checked(whole);
                self.run_files.orphan_checked();
                self.autosave(Instant::now());
            }
        }
    }

    /// When what waits goes on without the rest of its check.
    pub(crate) fn check_deadline(&self) -> Option<loom_ui::Deadline<Message>> {
        let checks = &self.checks;
        let unready = checks.open.iter().chain(&checks.parts).filter(|waiting| !waiting.ready);
        let next = unready.min_by_key(|waiting| waiting.since)?;
        Some(loom_ui::Deadline {
            at: next.since + LIMIT,
            message: Message::AudioCheckLimit(next.id),
        })
    }

    /// What waits for the check `id` waits no longer, and takes what was found by now.
    pub(crate) fn audio_check_limit(&mut self, id: u64) {
        if let Some(waiting) = self.checks.waiting().find(|waiting| waiting.id == id) {
            waiting.ready = true;
            waiting.found = waiting.found.so_far();
            waiting.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Goes on with what waited, once it can, and says what was dropped. Runs after
    /// every message.
    pub(crate) fn pump_checks(&mut self) {
        if self.quit {
            self.checks.stop();
            self.checks.dropped.clear();
            return;
        }
        // Those that are for this patch go first.
        self.pump_parts();
        self.pump_open();
        for dropped in std::mem::take(&mut self.checks.dropped) {
            self.add_warning(&format!("{dropped}."));
        }
    }

    /// Goes on with the items and parts that can.
    fn pump_parts(&mut self) {
        loop {
            // Nothing behind a question changes, and no drag loses what it holds.
            if self.overlays.question.is_some() || self.session.edits.gesture_open() {
                return;
            }
            let Some(waiting) = self.checks.parts.pop_front_if(|waiting| waiting.ready) else {
                return;
            };
            let found = waiting.end(self.checks.saves);
            let gone = waiting.request.gone();
            // One that is read again keeps its turn.
            self.checks.again = true;
            match waiting.request {
                Request::Insert {
                    item,
                    linked,
                    placement,
                    level,
                } if self.session.hierarchy.nearest_level(&level) == level => {
                    self.insert_item(item, linked, placement, level, found);
                }
                Request::Swap { slot, role, part, .. }
                    if self.session.hierarchy.slot(ModuleId(slot)).map(|slot| slot.role.id) == Some(role) =>
                {
                    self.swap_slot_checked(slot, SwapTarget::Library(part), found);
                }
                _ => self.alerts.warn(gone),
            }
            self.checks.again = false;
            // No message of the player's says so.
            self.session.document.may_have_changed();
        }
    }

    /// Goes on with the open that waits, when it can.
    fn pump_open(&mut self) {
        // The question may be about the patch that would go.
        if self.overlays.question.is_some() {
            return;
        }
        let Some(waiting) = self.checks.open.take_if(|waiting| waiting.ready) else {
            return;
        };
        let found = waiting.end(self.checks.saves);
        let Request::Open { path, next } = waiting.request else {
            return;
        };
        let found = found.map(|found| (path.clone(), found, waiting.saves));
        if let Some(call) = waiting.call {
            self.checks.found = found;
            self.open_for_call(call, &path);
            return;
        }
        self.finish_edits();
        let asks = waiting.edits != self.edits_now() || self.saves.patch_waits();
        self.checks.found = found;
        if asks {
            self.ask_or_proceed(next);
        } else {
            self.proceed(next);
        }
    }

    /// What tells whether the player changed the patch, as it is now.
    pub(crate) fn edits_now(&self) -> Edits {
        Edits {
            steps: self.session.edits.history.changes(),
            info: self.session.document.info().clone(),
            authors: self.session.patch_info.part_authors_dirty(),
            draft: self.has_draft(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
