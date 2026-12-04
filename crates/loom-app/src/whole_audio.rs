//! Looks at audio files, and checks whether they are whole, off the UI thread
//! (module-data.md, The look, and Whole files).
//!
//! A patch that names audio files waits for a look at them before it opens. A
//! linked library item is taken only when its audio is whole, so a patch that links
//! such items then waits for a check too. So do a library item and a library part. A
//! restore does not wait for its check, which only says whether a save may clean up.

use crate::control::Call;
use crate::opening::ReadFile;
use crate::question::AfterDiscard;
use crate::slots::SwapTarget;
use crate::{App, Message, browser, files, recovery, terminal};
use loom_canvas::BrowserPlacement;
use loom_core::{ModuleId, Registry};
use loom_host_desktop::audio_file::{self, AudioCheck, Named, WholeAudio};
use loom_host_desktop::audio_folder::folder_of;
use loom_host_desktop::opening::{Added, ItemCheck, Looked, Opening, TOO_LONG};
use loom_patch::ModulePath;
use loom_patch::data::name;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

mod looks;
use looks::{Looks, Turn};

/// How long an open, an added item, and a library part wait for their look, and then
/// for their check.
pub(crate) const LIMIT: Duration = Duration::from_secs(30);
/// What a check reads, as a report of a bug in it says.
const CHECKED: &str = "the audio of a patch";
/// Why a part did not go in, when the player chose another for its slot.
pub(crate) const CHOSEN: &str = "another choice was made for its slot";
/// The answer to a command whose open did not happen.
const DROPPED: &str = "the open was dropped for something newer";
/// Most checks that run at a time. One that does not end, as on a disk that does
/// not answer, counts until it does.
const MOST_RUNNING: usize = 4;
/// Why nothing is looked at, when earlier looks hang.
const HANGS: &str = "earlier checks of audio have not ended. Check the disk, or restart LoomDSP";

/// What waits for a look or a check.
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

    /// The folder of its file, the same however the path to it is written.
    fn folder(&self) -> PathBuf {
        folder_of(self.file())
    }

    /// What the player is told when it does not go on, for the reason `why`.
    fn refused(&self, why: &str) -> String {
        let name = name::quoted(&self.name());
        match self {
            Self::Open { .. } => format!("Could not open {name}: {why}. The current patch is unchanged."),
            Self::Insert { .. } => format!("{name} was not added: {why}"),
            Self::Swap { .. } => format!("{name} was not put in: {why}"),
        }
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

/// A patch that was looked at.
enum Subject {
    /// A patch to open, and what its file was.
    Open(Box<Opening>, Option<recovery::Stamp>),
    /// A library item or part.
    Part(Box<Looked>),
}

impl Subject {
    /// The check of the items it links.
    fn check(&self) -> ItemCheck {
        match self {
            Self::Open(opening, _) => opening.check(),
            Self::Part(looked) => looked.check(),
        }
    }
}

/// How far a request is.
enum Stage {
    /// Its audio is looked at, by the look that `running` says, once it has its turn.
    Look {
        read: Box<ReadFile>,
        named: Arc<Named>,
        running: Option<u64>,
        /// The newest look in its way, when all of those were dropped and may never end.
        behind: Option<u64>,
    },
    /// Its audio was looked at.
    Looked(Box<Looked>, Option<recovery::Stamp>),
    /// Its audio could not be looked at.
    Refused(&'static str),
    /// The items it links are checked. It goes on as soon as it can, once it is
    /// `ready`: the check ended, or its time did.
    Check {
        subject: Subject,
        /// What the check found so far.
        found: WholeAudio,
        /// Tells it to give up.
        stop: Arc<AtomicBool>,
        ready: bool,
        /// Which check it is.
        job: u64,
    },
}

impl Waiting {
    /// Whether its time runs.
    fn is_timed(&self) -> bool {
        match &self.stage {
            Stage::Look { running, behind, .. } => {
                running.is_some() || behind.is_some() || matches!(self.request, Request::Open { .. })
            }
            Stage::Check { ready, .. } => !ready,
            Stage::Looked(..) | Stage::Refused(_) => false,
        }
    }

    /// Whether it goes on as soon as it can.
    fn is_ready(&self) -> bool {
        match &self.stage {
            Stage::Look { .. } => false,
            Stage::Looked(..) | Stage::Refused(_) => true,
            Stage::Check { ready, .. } => *ready,
        }
    }

    /// Its time is over.
    fn time_over(&mut self, looks: &mut Looks) {
        match &mut self.stage {
            // One that waited for its turn may be refused then, or have it.
            Stage::Look {
                running: None,
                behind: behind @ Some(_),
                ..
            } if !matches!(self.request, Request::Open { .. }) => {
                looks.waited_behind(&self.request.folder());
                *behind = None;
            }
            Stage::Look { running, .. } => {
                match running {
                    Some(id) => looks.time_over(*id),
                    None => looks.waited_for(&self.request.folder()),
                }
                self.stage = Stage::Refused(TOO_LONG);
            }
            // What it finds later is not used, also when a question keeps it waiting.
            Stage::Check { ready, found, stop, .. } => {
                *ready = true;
                *found = found.so_far();
                stop.store(true, Ordering::Relaxed);
            }
            Stage::Looked(..) | Stage::Refused(_) => {}
        }
    }

    /// Stops its work, and answers its command.
    fn give_up(self, looks: &mut Looks) {
        match &self.stage {
            Stage::Look { running: Some(id), .. } => looks.drop(*id),
            Stage::Check { stop, .. } => stop.store(true, Ordering::Relaxed),
            _ => {}
        }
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

/// A request, and how far it is.
struct Waiting {
    request: Request,
    /// Which one it is.
    id: u64,
    /// When its look or its check started.
    since: Instant,
    stage: Stage,
    /// The patch as the player had it when it was asked for.
    edits: Edits,
    /// [`Checks::saves`] then.
    saves: u64,
    /// The control channel's command that waits for it.
    call: Option<Call>,
    /// Whether it is an item or a part that needs no check.
    unchecked: bool,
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
    /// A patch that can open, which the player is asked about again, what its file was,
    /// and [`Checks::saves`] as it was read.
    opening: Option<(Box<Opening>, Option<recovery::Stamp>, u64)>,
    /// The looks that have not ended.
    looks: Looks,
    /// A clone is held by each check that has not ended.
    running: Arc<()>,
    /// Requests and checks started.
    started: u64,
    /// Files that a save has written in this run.
    saves: u64,
}

impl Checks {
    /// Notes that a save wrote a patch.
    pub(crate) fn saved(&mut self) {
        self.saves += 1;
    }

    /// Whether an open waits for a look or a check.
    pub(crate) fn open_waits(&self) -> bool {
        self.open.is_some()
    }

    /// Lets the open that waits go, without its answer. `newer` is the file that is
    /// opened in its place.
    pub(crate) fn drop_open(&mut self, newer: Option<&Path>) {
        self.opening = None;
        if let Some(open) = self.open.take() {
            if newer != Some(open.request.file()) {
                self.dropped.push(format!("\"{}\" was not opened", open.request.name()));
            }
            open.give_up(&mut self.looks);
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
            waiting.give_up(&mut self.looks);
        }
    }

    /// Forgets a patch that could open, and is not opened now.
    pub(crate) fn forget_opening(&mut self) {
        self.opening = None;
    }

    /// Stops all that waits, as its patch goes.
    pub(crate) fn stop(&mut self) {
        self.drop_open(None);
        for waiting in std::mem::take(&mut self.parts) {
            self.dropped.push(waiting.request.gone());
            waiting.give_up(&mut self.looks);
        }
        if let Some(restored) = self.restored.take() {
            restored.stop.store(true, Ordering::Relaxed);
        }
    }

    /// The patch at `path` when it can open, and the player was only asked about unsaved
    /// changes since.
    pub(crate) fn take_opening(&mut self, path: &Path) -> Option<(Box<Opening>, Option<recovery::Stamp>)> {
        let (opening, stamp, saves) = self.opening.take()?;
        (opening.file() == Some(path) && saves == self.saves).then_some((opening, stamp))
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

/// What a check finds of all that a patch links, for a run that has no window yet. It
/// waits for it at most as long as a window would.
pub(crate) fn check_now(opening: &Opening, registry: &Arc<Registry>) -> WholeAudio {
    let items = opening.check();
    let registry = Arc::clone(registry);
    let file = opening.file().unwrap_or_else(|| Path::new(""));
    check_by(file, LIMIT, move |check| items.run(check, &registry))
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
    /// Looks at the audio that `read` names, and goes on with `request` then. An open
    /// takes the place of an older one, and a part that of an older one for the same
    /// slot. Other items and parts wait in order.
    pub(crate) fn wait_for_look(&mut self, request: Request, read: Box<ReadFile>) {
        self.checks.forget_opening();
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
        self.checks.started += 1;
        let waiting = Waiting {
            request,
            id: self.checks.started,
            since: self.clock.now(),
            stage: Stage::Look {
                named: Arc::new(read.patch.named()),
                read,
                running: None,
                behind: None,
            },
            edits: self.edits_now(),
            saves: self.checks.saves,
            call: None,
            unchecked: false,
        };
        if matches!(waiting.request, Request::Open { .. }) {
            self.checks.open = Some(waiting);
        } else if std::mem::take(&mut self.checks.again) {
            self.checks.parts.push_front(waiting);
        } else {
            self.checks.parts.push_back(waiting);
        }
        self.start_looks();
    }

    /// Starts each look that has its turn. An open goes before items and parts that
    /// have not started.
    fn start_looks(&mut self) {
        let now = self.clock.now();
        let mut work = Vec::new();
        let Checks { open, parts, looks, .. } = &mut self.checks;
        for waiting in open.iter_mut().chain(parts) {
            let is_open = matches!(waiting.request, Request::Open { .. });
            let folder = waiting.request.folder();
            let Stage::Look {
                named, running, behind, ..
            } = &mut waiting.stage
            else {
                continue;
            };
            if running.is_some() {
                continue;
            }
            let turn = looks.turn(&folder, named, is_open);
            let in_its_way = match turn {
                Turn::Behind(look) => Some(look),
                Turn::Now | Turn::Later | Turn::Never => None,
            };
            // The time of an open runs since it was asked for.
            if in_its_way.is_some() && in_its_way != *behind && !is_open {
                waiting.since = now;
            }
            *behind = in_its_way;
            match turn {
                Turn::Later | Turn::Behind(_) => {}
                Turn::Never => waiting.stage = Stage::Refused(HANGS),
                Turn::Now => {
                    let started = looks.start(&folder, named);
                    *running = Some(started.id);
                    work.push((started, Arc::clone(named)));
                    if !is_open {
                        waiting.since = now;
                    }
                }
            }
        }
        for (started, named) in work {
            self.effect(loom_ui::Effects::work(move || {
                let looked = audio_file::guarded(CHECKED, || {
                    Ok(named.look(&started.reading, &|| started.stop.load(Ordering::Relaxed)))
                });
                Message::AudioLooked(started.id, looked.unwrap_or_default())
            }));
        }
    }

    /// The look `id` ended, and found `found`.
    pub(crate) fn audio_looked(&mut self, id: u64, found: audio_file::Looks) {
        self.checks.looks.ended(id);
        for waiting in self.checks.waiting() {
            if !matches!(waiting.stage, Stage::Look { running: Some(look), .. } if look == id) {
                continue;
            }
            let stage = std::mem::replace(&mut waiting.stage, Stage::Refused(TOO_LONG));
            if let Stage::Look { read, .. } = stage {
                waiting.stage = Stage::Looked(Box::new(read.patch.looked(found)), read.stamp);
            }
            break;
        }
        self.check_parts();
    }

    /// Starts the checks of the items and parts that were looked at, also of one that
    /// is not the next to go in.
    fn check_parts(&mut self) {
        let mut parts = std::mem::take(&mut self.checks.parts);
        for waiting in &mut parts {
            if let Stage::Looked(looked, _) = &waiting.stage
                && !waiting.unchecked
            {
                if self.audio_added(looked, None).needs_check {
                    let stage = std::mem::replace(&mut waiting.stage, Stage::Refused(TOO_LONG));
                    let Stage::Looked(looked, _) = stage else { continue };
                    waiting.stage = self.check_stage(Subject::Part(looked));
                    waiting.since = self.clock.now();
                } else {
                    waiting.unchecked = true;
                }
            }
        }
        self.checks.parts = parts;
    }

    /// Starts the check of the items that `subject` links.
    fn check_stage(&mut self, subject: Subject) -> Stage {
        let items = subject.check();
        let registry = Arc::clone(self.session.controller.registry());
        let found = WholeAudio::default();
        let stop = Arc::new(AtomicBool::new(false));
        let check = {
            let stop = Arc::clone(&stop);
            AudioCheck::filling(found.clone(), move || stop.load(Ordering::Relaxed))
        };
        let started = self.start_check(move || items.run(check, &registry));
        Stage::Check {
            subject,
            found,
            stop,
            ready: !started,
            job: self.checks.started,
        }
    }

    /// Checks the items that `subject` links. `waiting` goes on with it then.
    fn wait_for_check(&mut self, mut waiting: Waiting, subject: Subject) {
        waiting.stage = self.check_stage(subject);
        waiting.since = self.clock.now();
        if matches!(waiting.request, Request::Open { .. }) {
            self.checks.open = Some(waiting);
        } else {
            self.checks.parts.push_front(waiting);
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
        for waiting in self.checks.waiting() {
            if let Stage::Check { job, ready, .. } = &mut waiting.stage
                && *job == id
            {
                *ready = true;
            }
        }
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

    /// When the time of what waits is over.
    pub(crate) fn check_deadline(&self) -> Option<loom_ui::Deadline<Message>> {
        let checks = &self.checks;
        let timed = checks.open.iter().chain(&checks.parts);
        let next = timed
            .filter(|waiting| waiting.is_timed())
            .min_by_key(|waiting| waiting.since)?;
        Some(loom_ui::Deadline {
            at: next.since + LIMIT,
            message: Message::AudioCheckLimit(next.id),
        })
    }

    /// The time of what waits as `id` is over.
    pub(crate) fn audio_check_limit(&mut self, id: u64) {
        let Checks { open, parts, looks, .. } = &mut self.checks;
        if let Some(waiting) = open.iter_mut().chain(parts).find(|waiting| waiting.id == id) {
            waiting.time_over(looks);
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
        self.start_looks();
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
            let Some(waiting) = self.checks.parts.pop_front_if(|waiting| waiting.is_ready()) else {
                return;
            };
            self.part_goes_on(waiting);
            // No message of the player's says so.
            self.session.document.may_have_changed();
        }
    }

    /// Goes on with an item or a part that was looked at or checked.
    fn part_goes_on(&mut self, mut waiting: Waiting) {
        let is_there = match &waiting.request {
            Request::Insert { level, .. } => self.session.hierarchy.nearest_level(level) == *level,
            Request::Swap { slot, role, .. } => {
                self.session.hierarchy.slot(ModuleId(*slot)).map(|slot| slot.role.id) == Some(*role)
            }
            Request::Open { .. } => false,
        };
        if !is_there {
            self.alerts.warn(waiting.request.gone());
            return;
        }
        let stage = std::mem::replace(&mut waiting.stage, Stage::Refused(TOO_LONG));
        let (looked, whole) = match stage {
            Stage::Look { .. } => return,
            Stage::Refused(why) => {
                self.alerts.warn(waiting.request.refused(why));
                return;
            }
            Stage::Looked(looked, _) => (looked, None),
            Stage::Check {
                subject, found, stop, ..
            } => {
                stop.store(true, Ordering::Relaxed);
                let Subject::Part(looked) = subject else { return };
                (looked, Some(found.so_far()))
            }
        };
        // A save has written since, which may be what was read. One that is read again
        // keeps its turn.
        if waiting.saves != self.checks.saves {
            self.checks.again = true;
            self.read_part(waiting.request);
            self.checks.again = false;
            return;
        }
        let added = self.audio_added(&looked, whole.as_ref());
        if added.needs_check {
            self.wait_for_check(waiting, Subject::Part(looked));
            return;
        }
        self.add_part(waiting.request, added);
    }

    /// Adds what was `read` for `request`: at once when it names no audio, and else
    /// after a look.
    pub(crate) fn add_read(&mut self, request: Request, read: ReadFile) {
        if read.names_audio() {
            self.wait_for_look(request, Box::new(read));
        } else {
            let added = self.audio_added(&read.patch.looked(audio_file::Looks::default()), None);
            self.add_part(request, added);
        }
    }

    /// Adds a library item or a part, as it was read.
    fn add_part(&mut self, request: Request, added: Added) {
        match request {
            Request::Insert {
                item,
                linked,
                placement,
                level,
            } => self.insert_added(&item, linked, placement, level, added),
            Request::Swap { slot, part, .. } => self.swap_added(slot, part, added),
            Request::Open { .. } => {}
        }
    }

    /// Reads a library item or a part again.
    fn read_part(&mut self, request: Request) {
        match request {
            Request::Insert {
                item,
                linked,
                placement,
                level,
            } => self.insert_item(item, linked, placement, level),
            Request::Swap { slot, part, .. } => self.swap_slot(slot, SwapTarget::Library(part)),
            Request::Open { .. } => {}
        }
    }

    /// What a library item, or a part, adds to the patch.
    fn audio_added(&self, looked: &Looked, whole: Option<&WholeAudio>) -> Added {
        let controller = &self.session.controller;
        let rate = controller.config().sample_rate;
        let beside = self.audio_count().amounts;
        looked.added(controller.registry(), rate, beside, whole)
    }

    /// Goes on with the open that waits, as far as it can.
    fn pump_open(&mut self) {
        // One whose check could not start goes on at once.
        while self.open_goes_on() {}
    }

    /// Goes on with the open that waits, when it can. Whether it waits again.
    fn open_goes_on(&mut self) -> bool {
        // The question may be about the patch that would go.
        if self.overlays.question.is_some() {
            return false;
        }
        let Some(mut waiting) = self.checks.open.take_if(|waiting| waiting.is_ready()) else {
            return false;
        };
        let Request::Open { path, next } = waiting.request.clone() else {
            return false;
        };
        let saved = waiting.saves != self.checks.saves;
        let stage = std::mem::replace(&mut waiting.stage, Stage::Refused(TOO_LONG));
        let registry = Arc::clone(self.session.controller.registry());
        let rate = self.session.controller.config().sample_rate;
        let decided = match stage {
            Stage::Look { .. } => return false,
            Stage::Refused(why) => Err(why),
            Stage::Looked(looked, stamp) => match looked.decide(&registry, rate) {
                Ok(decided) => Ok((decided.unasked(), stamp)),
                Err(limit) => Err(limit.of_opened()),
            },
            Stage::Check {
                subject, found, stop, ..
            } => {
                stop.store(true, Ordering::Relaxed);
                let Subject::Open(opening, stamp) = subject else {
                    return false;
                };
                match opening.again(&registry, rate, Some(found.so_far())) {
                    Ok(decided) => Ok((decided.unasked(), stamp)),
                    Err(limit) => Err(limit.of_opened()),
                }
            }
        };
        match decided {
            // A save has written since, which may be what was read.
            _ if saved => self.checks.opening = None,
            Err(why) => {
                let refused = waiting.request.refused(why);
                self.refuse_open(refused, waiting.call);
                return false;
            }
            Ok((opening, stamp)) if opening.needs_check() => {
                self.wait_for_check(waiting, Subject::Open(opening, stamp));
                return true;
            }
            Ok((opening, stamp)) => self.checks.opening = Some((opening, stamp, waiting.saves)),
        }
        if let Some(call) = waiting.call {
            self.open_for_call(call, &path);
            return false;
        }
        // Its answer forgets what can open, so it is kept past it.
        let opening = self.checks.opening.take();
        self.finish_edits();
        let asks = waiting.edits != self.edits_now() || self.saves.patch_waits();
        self.checks.opening = opening;
        if asks {
            self.ask_or_proceed(next);
        } else {
            self.proceed(next);
        }
        false
    }

    /// Says why a patch does not open, in the window and to its command.
    fn refuse_open(&mut self, refused: String, call: Option<Call>) {
        self.show_error(&refused);
        self.alerts.error(crate::alerts::Cause::File, refused);
        if let Some(call) = call {
            self.answer_opened(call, false);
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
