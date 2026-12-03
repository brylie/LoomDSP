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
use crate::{App, Message, browser, files};
use loom_canvas::BrowserPlacement;
use loom_core::{ModuleId, Registry};
use loom_host_desktop::audio_file::{self, AudioCheck, WholeAudio};
use loom_patch::data::name;
use loom_patch::{IsWholeAudio, Library, LibraryError, ModulePath, Patch};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long an open, an added item, and a library part wait for their check.
const LIMIT: Duration = Duration::from_secs(30);
/// What a check reads, as a report of a bug in it says.
const CHECKED: &str = "the audio of a patch";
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
    /// Of what a check `found`. A file that it did not see is not whole. Without
    /// one, [`CheckedLibrary::needs_check`] says whether one is needed.
    pub(crate) fn new(library: RigLibrary, found: Option<WholeAudio>) -> Self {
        let unseen = Rc::new(Cell::new(false));
        let saw = Rc::clone(&unseen);
        let ask = move |base: &Path, file: &str| match &found {
            Some(found) => found.get(base, file).unwrap_or(false),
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
    /// A library part, by its path in the library, that goes into a slot.
    Swap { slot: u32, part: String, file: PathBuf },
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
    waiting: Option<Waiting>,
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

    /// Whether something waits for a check.
    pub(crate) fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// Lets what waits go, without its answer.
    pub(crate) fn drop_waiting(&mut self) {
        self.found = None;
        if let Some(waiting) = self.waiting.take() {
            waiting.stop.store(true, Ordering::Relaxed);
            if let Some(call) = waiting.call {
                call.answer(Err("another patch took its place".to_string()));
            }
        }
    }

    /// Forgets what a check found for a patch that is not opened now.
    pub(crate) fn forget_found(&mut self) {
        self.found = None;
    }

    /// Stops all checks, as their patch goes.
    pub(crate) fn stop(&mut self) {
        self.drop_waiting();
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

    /// Keeps `call` until what waits is done.
    pub(crate) fn hold(&mut self, call: Call) {
        match &mut self.waiting {
            Some(waiting) => waiting.call = Some(call),
            None => call.answer(Err("another patch took its place".to_string())),
        }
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
/// window yet and nobody who waits for it.
pub(crate) fn check_now(file: &Path, library: RigLibrary, test_modules: bool) -> WholeAudio {
    let found = WholeAudio::default();
    let check = AudioCheck::filling(found.clone(), || false);
    let _ = audio_file::guarded(CHECKED, || {
        check_linked(file, library, check, &crate::registry(test_modules));
        Ok(())
    });
    found
}

impl App {
    /// The library for a patch at `path` that opens now. With what a check found,
    /// when there was one.
    pub(crate) fn library_to_open(&mut self, path: &Path) -> CheckedLibrary {
        let found = self.checks.take_found(path);
        CheckedLibrary::new(self.rig.library(), found)
    }

    /// Checks the audio of all that `request` links, and goes on with it then. It
    /// takes the place of what waited before.
    pub(crate) fn wait_for_check(&mut self, request: Request) {
        self.checks.drop_waiting();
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
        self.checks.waiting = Some(Waiting {
            request,
            id: self.checks.started,
            since: self.clock.now(),
            ready: !started,
            found,
            stop,
            edits: self.edits_now(),
            saves: self.checks.saves,
            call: None,
        });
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
        if let Some(waiting) = &mut self.checks.waiting
            && waiting.id == id
        {
            waiting.ready = true;
        }
        if let Some(restored) = self.checks.restored.take_if(|restored| restored.id == id) {
            let Restored {
                session, files, found, ..
            } = restored;
            if session == self.session.id {
                let whole = files.iter().all(|(base, file)| found.get(base, file) == Some(true));
                self.session.audio.store.checked(whole);
                self.run_files.orphan_checked();
                self.autosave(Instant::now());
            }
        }
    }

    /// When what waits goes on without the rest of its check.
    pub(crate) fn check_deadline(&self) -> Option<loom_ui::Deadline<Message>> {
        let waiting = self.checks.waiting.as_ref().filter(|waiting| !waiting.ready)?;
        Some(loom_ui::Deadline {
            at: waiting.since + LIMIT,
            message: Message::AudioCheckLimit,
        })
    }

    /// What waits has waited long enough.
    pub(crate) fn audio_check_limit(&mut self) {
        if let Some(waiting) = &mut self.checks.waiting {
            waiting.ready = true;
        }
    }

    /// Goes on with what waited, once it can. Runs after every message.
    pub(crate) fn pump_checks(&mut self) {
        if self.quit {
            self.checks.stop();
            return;
        }
        let blocked = match &self.checks.waiting {
            Some(waiting) if waiting.ready => match waiting.request {
                // The question may be about the patch that would go.
                Request::Open { .. } => self.overlays.question.is_some(),
                Request::Insert { .. } | Request::Swap { .. } => self.session.edits.gesture_open(),
            },
            _ => return,
        };
        if blocked {
            return;
        }
        let Some(waiting) = self.checks.waiting.take() else {
            return;
        };
        waiting.stop.store(true, Ordering::Relaxed);
        // What a save has written meanwhile may be what was read.
        let found = (waiting.saves == self.checks.saves).then(|| waiting.found.so_far());
        let name = waiting.request.name();
        match waiting.request {
            Request::Open { path, next } => {
                if let Some(found) = found {
                    self.checks.found = Some((path.clone(), found, waiting.saves));
                }
                match waiting.call {
                    Some(call) => self.open_for_call(call, &path),
                    None => {
                        self.finish_edits();
                        if waiting.edits == self.edits_now() && !self.saves.patch_waits() {
                            self.proceed(next);
                        } else {
                            self.after_discard(next);
                        }
                    }
                }
            }
            Request::Insert {
                item,
                linked,
                placement,
                level,
            } => {
                if self.session.hierarchy.nearest_level(&level) == level {
                    self.insert_item(item, linked, placement, level, found);
                } else {
                    self.alerts
                        .warn(format!("{name} was not added: the place for it is gone"));
                }
            }
            Request::Swap { slot, part, .. } => {
                let tile = ModuleId(slot);
                let is_slot = matches!(
                    self.session.hierarchy.tile(self.session.controller.graph(), tile),
                    Some(loom_patch::Tile::Slot(_))
                );
                if is_slot {
                    self.swap_slot_checked(slot, SwapTarget::Library(part), found);
                } else {
                    self.alerts.warn(format!("{name} was not put in: its slot is gone"));
                }
            }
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
