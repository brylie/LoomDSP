//! Autosave and crash recovery (`docs/design/autosave.md`).
//!
//! While the open patch has unsaved changes, a copy of it is kept in a
//! folder of this session's own, under the recovery folder. A writer thread
//! does the file work, so the UI thread never waits on a disk. At start,
//! folders left by sessions that did not exit cleanly are found, and the
//! newest copy is offered back.
//!
//! Each session holds an OS file lock on its folder's `lock` file for its
//! whole run. The OS releases it when the process ends, however it ends, so
//! a folder whose lock is free belongs to a session that is gone.

use crate::files;
use crate::undo::History;
use kudelma_host_desktop::audio_folder::{self, AudioStore, EncodedAudio, LeftBehind, Purpose, Saved};
use kudelma_host_desktop::patch_file::PatchFileError;
use kudelma_patch::Patch;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

/// Quiet time after the last change before a copy is written.
pub const QUIET: Duration = Duration::from_secs(2);
/// Longest wait for a copy while changes keep coming.
pub const LONGEST: Duration = Duration::from_secs(10);
/// Wait before trying again after a failed write.
pub const RETRY: Duration = Duration::from_secs(10);
/// Longest wait at exit for a write in progress.
pub const EXIT_WAIT: Duration = Duration::from_secs(2);
/// How often the app checks whether a copy is due.
pub const TICK: Duration = Duration::from_millis(500);

const PATCH: &str = "patch.ron";
const INFO: &str = "info.ron";
const LOCK: &str = "lock";
const SCAN_LOCK: &str = "scan.lock";

/// The per-user recovery folder (autosave.md, Where the recovery copy
/// lives).
pub fn default_root() -> Result<PathBuf, String> {
    use etcetera::BaseStrategy;
    let home = |_| "no home folder".to_string();
    #[cfg(target_os = "macos")]
    let root = etcetera::base_strategy::Apple::new()
        .map_err(home)?
        .data_dir()
        .join("Kudelma");
    #[cfg(windows)]
    let root = etcetera::base_strategy::Windows::new()
        .map_err(home)?
        .cache_dir()
        .join("Kudelma");
    #[cfg(not(any(target_os = "macos", windows)))]
    let root = etcetera::base_strategy::Xdg::new()
        .map_err(home)?
        .state_dir()
        .ok_or("no state folder")?
        .join("kudelma");
    Ok(root.join("recovery"))
}

/// A file's modification time and size, to tell whether it changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub modified: SystemTime,
    pub size: u64,
}

impl Stamp {
    /// The stamp of the file at `path` now, or `None` if it cannot be read.
    pub fn of(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        Some(Self {
            modified: meta.modified().ok()?,
            size: meta.len(),
        })
    }
}

/// `info.ron`: facts about the copy next to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Info {
    pub version: u32,
    /// The current file when the copy was taken.
    pub file: Option<PathBuf>,
    /// The file's modification time when the session last opened or saved it.
    pub file_modified: Option<String>,
    /// The file's size at that moment.
    pub file_size: Option<u64>,
    /// When the copy was written.
    pub written: String,
    /// Whether the copy has all of the patch's audio.
    #[serde(default)]
    pub complete: bool,
    /// Whether a Save could not bring along audio that is in this folder.
    #[serde(default)]
    pub only_copy: bool,
}

impl Info {
    pub fn new(file: Option<&Path>, stamp: Option<Stamp>, written: SystemTime) -> Self {
        let stamp = file.and(stamp);
        Self {
            version: 1,
            // Absolute, so a later start from another folder finds it.
            file: file.map(|f| std::path::absolute(f).unwrap_or_else(|_| f.to_path_buf())),
            file_modified: stamp.and_then(|s| timestamp(s.modified)),
            file_size: stamp.map(|s| s.size),
            written: timestamp(written).unwrap_or_default(),
            complete: false,
            only_copy: false,
        }
    }

    /// The stamp the file had, as recorded.
    fn stamp(&self) -> Option<Stamp> {
        Some(Stamp {
            modified: parse_time(self.file_modified.as_deref()?)?,
            size: self.file_size?,
        })
    }
}

/// What the status bar says when autosave recovers from a failure. Every
/// other line from the autosave thread reports a problem.
pub const AUTOSAVE_WORKS: &str = "Autosave works again.";

/// What a tick has to tell the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// A write failed, so the changes are not protected against a crash.
    /// Sent once, not for each retry.
    Failed(String),
    /// A write worked after a failure.
    Works,
    /// Something that does not change whether autosave works.
    Note(String),
}

/// A time as RFC 3339 text in UTC, the form `info.ron` keeps.
fn timestamp(time: SystemTime) -> Option<String> {
    jiff::Timestamp::try_from(time).ok().map(|t| t.to_string())
}

fn parse_time(text: &str) -> Option<SystemTime> {
    text.parse::<jiff::Timestamp>().ok().map(SystemTime::from)
}

/// A time as the offer shows it, in local time: "20 October, 14:31".
pub fn local_time(time: SystemTime) -> String {
    match jiff::Timestamp::try_from(time) {
        Ok(t) => t
            .to_zoned(jiff::tz::TimeZone::system())
            .strftime("%-d %B, %H:%M")
            .to_string(),
        Err(_) => "an unknown time".to_string(),
    }
}

/// What became of the file the copy was taken from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileState {
    /// The patch was never saved, or the copy says nothing about its file.
    NeverSaved,
    /// The file has the time and size it had when the copy's session last
    /// opened or saved it.
    Unchanged(PathBuf),
    /// The file was changed since.
    Changed(PathBuf),
    /// The file is gone.
    Missing(PathBuf),
}

/// A session folder left by a session that did not exit cleanly, with a
/// copy in it. Its lock is held while this value lives, so no other
/// instance offers or deletes it; dropping it releases the lock and leaves
/// the folder for a later start.
#[derive(Debug)]
pub struct Orphan {
    dir: PathBuf,
    lock: Option<File>,
    info: Option<Info>,
    written: SystemTime,
}

impl Orphan {
    /// The copy.
    pub fn patch_path(&self) -> PathBuf {
        self.dir.join(PATCH)
    }

    /// The name the offer shows: the file name, or "Untitled".
    pub fn name(&self) -> String {
        files::display_name(self.info.as_ref().and_then(|i| i.file.as_deref()))
    }

    /// When the copy was written.
    pub fn written(&self) -> SystemTime {
        self.written
    }

    /// Reads the copy's file now. A copy without a readable `info.ron` is
    /// treated as a patch never saved, so it cannot be paired with the
    /// wrong file.
    pub fn file_state(&self) -> FileState {
        let Some(info) = &self.info else {
            return FileState::NeverSaved;
        };
        let Some(file) = &info.file else {
            return FileState::NeverSaved;
        };
        match Stamp::of(file) {
            None if !file.exists() => FileState::Missing(file.clone()),
            Some(now) if Some(now) == info.stamp() => FileState::Unchanged(file.clone()),
            _ => FileState::Changed(file.clone()),
        }
    }

    /// The offer's title and text (autosave.md, The offer at start).
    pub fn question(&self) -> (String, String) {
        let name = self.name();
        let title = format!("Restore unsaved changes to \"{name}\"?");
        let mut text = format!(
            "Kudelma did not close properly. A copy of your unsaved changes from {} was kept.",
            local_time(self.written)
        );
        match self.file_state() {
            FileState::Changed(_) => {
                text.push_str(&format!(
                    "\n\n\"{name}\" has changed since this copy was taken. Restoring will not overwrite it."
                ));
            }
            FileState::Missing(_) => text.push_str(&format!("\n\n\"{name}\" no longer exists.")),
            FileState::NeverSaved | FileState::Unchanged(_) => {}
        }
        if self.info.as_ref().is_some_and(|info| info.only_copy) {
            text.push_str("\n\nIt has audio that could not be saved anywhere else. Discard deletes that audio.");
        }
        (title, text)
    }

    /// Reads the copy.
    pub fn load(&self) -> Result<Patch, String> {
        crate::patch_file::load(self.patch_path()).map_err(|e| e.to_string())
    }

    /// Deletes the folder: the user chose Discard, or the copy now lives on
    /// in a new session.
    pub fn discard(mut self) -> io::Result<()> {
        remove_copy(&self.dir)?;
        // Windows cannot delete a file that is still open.
        self.lock = None;
        remove_session_dir(&self.dir)
    }

    /// The audio files of a copy that has all of its audio, by folder and name:
    /// they may still not be whole. `None` when it lacks some.
    pub fn files_to_check(&self) -> Option<Vec<(PathBuf, String)>> {
        self.info.as_ref().filter(|info| info.complete)?;
        let mut patch = self.load().ok()?;
        let base = audio_folder::folder_of(&self.patch_path());
        let mut files = Vec::new();
        patch.each_data(|_, _, entry| {
            if let Some((file, _)) = entry.file() {
                files.push((base.clone(), file));
            }
        });
        Some(files)
    }

    /// Notes in the folder whether it has the only copy of some audio, so that
    /// a later start can say so.
    fn note_only_copy(&mut self, only_copy: bool) {
        let info = self.info.get_or_insert_with(|| Info::new(None, None, self.written));
        if info.only_copy != only_copy {
            info.only_copy = only_copy;
            // Without it, only the warning is missing.
            let _ = write_info(&self.dir, info);
        }
    }

    /// Whether `patch` names a file in this folder.
    fn is_used_by(&self, patch: &Patch) -> bool {
        let folder = audio_folder::folder_of(&self.patch_path());
        let mut used = false;
        patch.clone().each_data(|_, _, entry| {
            used |= entry.file().is_some_and(|(_, base)| base.as_deref() == Some(&*folder));
        });
        used
    }

    /// Whether one of `files` is in this folder.
    fn has_one_of<'a>(&self, files: impl IntoIterator<Item = &'a PathBuf>) -> bool {
        let folder = audio_folder::folder_of(&self.patch_path());
        files.into_iter().any(|file| file.starts_with(&folder))
    }
}

/// What the user chose when offered a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Restore,
    Discard,
    NotNow,
}

/// How a test answers the crash recovery question, which the app asks
/// once its window is open (`App::ask_recovery`).
#[cfg(test)]
pub trait Prompt {
    /// The answer to the question about `orphan`.
    fn ask(&mut self, orphan: &Orphan) -> Choice;
}

/// The crash recovery question about `orphan`, as a native dialog asks it.
/// Its answer goes through [`choice`].
pub fn question(orphan: &Orphan) -> kudelma_ui::effect::Question {
    let (title, text) = orphan.question();
    kudelma_ui::effect::Question {
        level: kudelma_ui::effect::Level::Warning,
        title,
        text,
        buttons: vec!["Restore".to_string(), "Discard".to_string(), "Not Now".to_string()],
    }
}

/// What the button pressed in [`question`] chooses. A dialog closed with no
/// button keeps the copy, as Not Now does.
pub fn choice(answer: kudelma_ui::effect::Choice) -> Choice {
    match answer {
        Some(0) => Choice::Restore,
        Some(1) => Choice::Discard,
        _ => Choice::NotNow,
    }
}

/// What [`start`] found.
pub struct Startup {
    pub session: Session,
    /// The newest orphan with a copy, to offer. Older ones are left for
    /// later starts.
    pub orphan: Option<Orphan>,
}

/// Opens this run's session folder under `root` and looks for orphans
/// (autosave.md, How the app knows the last run crashed). The recovery copy gets
/// its audio from the bytes in `encoded`, where they are there.
///
/// # Errors
///
/// When the folder cannot be made, locked, or read, or the thread that writes does
/// not start. Then there is no recovery copy in this run.
pub fn start(root: &Path, encoded: &EncodedAudio) -> Result<Startup, String> {
    start_with(root, writer(encoded.clone()))
}

fn start_with(root: &Path, perform: Perform) -> Result<Startup, String> {
    let failed = |what: &str, path: &Path, e: io::Error| format!("cannot {what} {}: {e}", path.display());
    fs::create_dir_all(root).map_err(|e| failed("create", root, e))?;
    let scan_path = root.join(SCAN_LOCK);
    let scan = lock_file(&scan_path).map_err(|e| failed("open", &scan_path, e))?;
    // Waits for an instance starting at the same moment to finish its scan.
    scan.lock().map_err(|e| failed("lock", &scan_path, e))?;

    let dir = new_session_dir(root).map_err(|e| failed("create a folder in", root, e))?;
    let lock_path = dir.join(LOCK);
    let lock = lock_file(&lock_path).map_err(|e| failed("create", &lock_path, e))?;
    lock.try_lock().map_err(|e| failed("lock", &lock_path, e.into()))?;

    let mut orphans = Vec::new();
    for entry in fs::read_dir(root).map_err(|e| failed("read", root, e))?.flatten() {
        let other = entry.path();
        if other == dir || !other.is_dir() {
            continue;
        }
        // A folder without a lock file was left before its session took
        // its lock: it is an orphan too.
        let Ok(other_lock) = lock_file(&other.join(LOCK)) else {
            continue;
        };
        if other_lock.try_lock().is_err() {
            // Another instance is running, or the lock cannot be taken:
            // leave the folder alone.
            continue;
        }
        if other.join(PATCH).is_file() {
            orphans.push(Orphan::found(other, other_lock));
        } else {
            // No unsaved work was left there.
            let _ = remove_copy(&other);
            drop(other_lock);
            let _ = remove_session_dir(&other);
        }
    }
    drop(scan);

    orphans.sort_by_key(|o| std::cmp::Reverse(o.written));
    // The rest are released, and offered at later starts.
    let orphan = (!orphans.is_empty()).then(|| orphans.remove(0));
    let session = Session::new(dir, lock, perform).map_err(|e| format!("cannot start the autosave thread: {e}"))?;
    Ok(Startup { session, orphan })
}

impl Orphan {
    fn found(dir: PathBuf, lock: File) -> Self {
        let info = fs::read_to_string(dir.join(INFO))
            .ok()
            .and_then(|text| ron::from_str::<Info>(&text).ok());
        let written = info
            .as_ref()
            .and_then(|i| parse_time(&i.written))
            .or_else(|| fs::metadata(dir.join(PATCH)).and_then(|m| m.modified()).ok())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        Self {
            dir,
            lock: Some(lock),
            info,
            written,
        }
    }
}

/// Opens (or creates) a file to lock.
fn lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).truncate(false).write(true).open(path)
}

/// Creates a folder named `<start time>-<process ID>`.
fn new_session_dir(root: &Path) -> io::Result<PathBuf> {
    let base = format!(
        "{}-{}",
        jiff::Timestamp::now().strftime("%Y%m%dT%H%M%S"),
        std::process::id()
    );
    let mut n = 0;
    loop {
        let name = if n == 0 { base.clone() } else { format!("{base}-{n}") };
        let dir = root.join(name);
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            // Two sessions in one process in the same second (tests).
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Deletes a copy: `info.ron` first, then `patch.ron`, so a crash between
/// the two never leaves an `info.ron` that names another patch's file. The
/// audio goes last, so a patch never names audio that is gone.
fn remove_copy(dir: &Path) -> io::Result<()> {
    remove_texts(dir)?;
    audio_folder::delete_all(&dir.join(PATCH))
}

/// Deletes `info.ron`, then `patch.ron`, and leaves the audio.
fn remove_texts(dir: &Path) -> io::Result<()> {
    [INFO, PATCH]
        .iter()
        .try_for_each(|name| remove_if_there(&dir.join(name)))
}

/// Writes `info.ron`.
fn write_info(dir: &Path, info: &Info) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(info, ron::ser::PrettyConfig::new()).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(INFO), &text).map_err(|e| e.to_string())
}

/// Deletes one file. A file that is not there is no error.
fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Deletes a session folder whose copy is gone: the files this app puts in
/// one, by name, and then the folder. A folder with something else in it
/// stays, and that is no error: the player may have put it there.
fn remove_session_dir(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        // What a write that was cut off leaves (`patch_file::save`,
        // [`write_atomic`]).
        let temporary = name.ends_with(".tmp") && [INFO, PATCH].iter().any(|of| name.starts_with(&format!(".{of}.")));
        if name == LOCK || temporary {
            remove_if_there(&dir.join(&*name))?;
        }
    }
    match fs::remove_dir(dir) {
        Err(e) if e.kind() != io::ErrorKind::DirectoryNotEmpty => Err(e),
        _ => Ok(()),
    }
}

/// Work for the writer thread.
#[derive(Debug)]
pub enum Job {
    Write(Box<Patch>, Info),
    /// Deletes the copy, and leaves its audio for the next one.
    Delete,
    /// Deletes the copy and its audio: another patch is open.
    Clear,
}

/// Does a job in a session folder, and returns what the player should know
/// of a job that worked. Tests replace it to block or fail.
pub type Perform = Box<dyn FnMut(&Path, &Job) -> Result<Vec<String>, Failure> + Send>;

/// Why a job failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// The patch makes a file that is too large to open again. To try again
    /// with the same patch does the same.
    TooLarge,
    /// Anything else, which a later try may not meet.
    Other(String),
}

impl Failure {
    /// What to say of it, once.
    fn said(&self) -> String {
        match self {
            // Save refuses the patch too, so it is no way out.
            Self::TooLarge => "Autosave failed: the patch is too large to save or autosave, because its file would be larger than 64 MB. Your changes are not protected against a crash.".to_string(),
            Self::Other(error) => format!(
                "Autosave failed: {error}. Your changes are not protected against a crash. Save to keep them."
            ),
        }
    }

    /// Whether `other` is said in the same way, whatever its error is.
    fn is_like(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Other(error.to_string())
    }
}

impl From<PatchFileError> for Failure {
    fn from(error: PatchFileError) -> Self {
        match error {
            PatchFileError::TooLargeToSave => Self::TooLarge,
            error => Self::Other(error.to_string()),
        }
    }
}

/// What does a session's jobs. It knows which audio it has written, so audio
/// is written once however often the patch is.
fn writer(encoded: EncodedAudio) -> Perform {
    let mut store = AudioStore::default().with_encoded(encoded);
    Box::new(move |dir, job| perform(&mut store, dir, job))
}

/// Does one job.
fn perform(store: &mut AudioStore, dir: &Path, job: &Job) -> Result<Vec<String>, Failure> {
    match job {
        Job::Write(patch, info) => {
            // A copy for another file goes first, so a crash between the
            // two writes below can never pair this patch with that file.
            // A pending delete that this write replaced lands here.
            let old = fs::read_to_string(dir.join(INFO))
                .ok()
                .and_then(|text| ron::from_str::<Info>(&text).ok());
            if old.is_none_or(|old| old.file != info.file) {
                remove_texts(dir)?;
            }
            crate::patch_file::check_size(patch)?;
            let target = dir.join(PATCH);
            let saved = store.save((**patch).clone(), &target, Purpose::Recovery, |patch| {
                crate::patch_file::save_recovery(patch, &target)
            })?;
            let complete = saved.unwritten.is_empty() && saved.left_behind.is_empty();
            let info = Info {
                complete,
                ..info.clone()
            };
            write_info(dir, &info).map_err(Failure::Other)?;
            Ok(missing_audio(&saved))
        }
        Job::Delete => Ok(remove_texts(dir).map(|()| Vec::new())?),
        Job::Clear => Ok(remove_copy(dir).map(|()| Vec::new())?),
    }
}

/// What to say of audio a recovery copy could not take along.
fn missing_audio(saved: &Saved) -> Vec<String> {
    let mut lines = Vec::new();
    if !saved.unwritten.is_empty() {
        lines.push("Autosave could not write all of the audio. Save to keep it.".to_string());
    }
    lines.extend(
        saved
            .left_behind
            .iter()
            .map(|left| format!("Autosave could not copy {}: {}.", left.file, left.reason)),
    );
    lines
}

/// Writes through a temporary file and a rename, so a crash never leaves
/// half a file.
pub(crate) fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    let temp = path.with_file_name(format!(".{name}.tmp"));
    fs::write(&temp, text)?;
    fs::rename(&temp, path)
}

#[derive(Default)]
struct WriterState {
    /// The next job. A newer one replaces it if the writer has not started it.
    job: Option<(u64, Job)>,
    busy: bool,
    stop: bool,
    done: Vec<(u64, Result<Vec<String>, Failure>)>,
    /// Set at clean exit: the session's lock, closed by the thread before
    /// it deletes the folder.
    finish: Option<File>,
    /// Set once the thread ended its clean-exit work: true if it deleted
    /// the folder. A failed delete ends the wait too.
    finished: Option<bool>,
}

struct Shared {
    state: Mutex<WriterState>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, WriterState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The recovery writer thread.
struct Writer {
    shared: Arc<Shared>,
    next: u64,
}

impl Writer {
    /// Starts the thread. The system can refuse a new thread; then autosave
    /// is off for this run, as when the folder cannot be made.
    fn spawn(dir: PathBuf, mut perform: Perform) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(WriterState::default()),
            changed: Condvar::new(),
        });
        let thread = shared.clone();
        std::thread::Builder::new()
            .name("kudelma-recovery".to_string())
            .spawn(move || {
                loop {
                    let (id, job) = {
                        let mut state = thread.lock();
                        loop {
                            if state.stop {
                                return;
                            }
                            if let Some(lock) = state.finish.take() {
                                drop(state);
                                // On this thread, so a slow disk cannot
                                // hold up the window closing.
                                let _ = remove_copy(&dir);
                                // Windows cannot delete a file that is still open.
                                drop(lock);
                                let deleted = remove_session_dir(&dir).is_ok();
                                let mut state = thread.lock();
                                state.finished = Some(deleted);
                                thread.changed.notify_all();
                                return;
                            }
                            if let Some(job) = state.job.take() {
                                state.busy = true;
                                break job;
                            }
                            state = thread.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
                        }
                    };
                    let result = perform(&dir, &job);
                    let mut state = thread.lock();
                    state.busy = false;
                    state.done.push((id, result));
                    thread.changed.notify_all();
                }
            })?;
        Ok(Self { shared, next: 0 })
    }

    /// Hands a job to the thread, in place of any it has not started.
    fn send(&mut self, job: Job) -> u64 {
        self.next += 1;
        self.shared.lock().job = Some((self.next, job));
        self.shared.changed.notify_all();
        self.next
    }

    fn take_done(&self) -> Vec<(u64, Result<Vec<String>, Failure>)> {
        std::mem::take(&mut self.shared.lock().done)
    }

    /// Clean exit: drops any job not started, lets the thread finish the
    /// one in progress, then has it close `lock` and delete the folder.
    /// Waits up to `wait` for all of that, and returns false if the folder
    /// was not deleted in time.
    fn finish(&self, lock: File, wait: Duration) -> bool {
        let mut state = self.shared.lock();
        state.job = None;
        state.finish = Some(lock);
        self.shared.changed.notify_all();
        let (state, _) = self
            .shared
            .changed
            .wait_timeout_while(state, wait, |s| s.finished.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        state.finished == Some(true)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.changed.notify_all();
    }
}

/// What the schedule asks the writer to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Boxed: a patch is much larger than the other variant.
    Write(Box<Patch>),
    Delete,
}

/// When to write or delete the copy (autosave.md, When autosave runs).
/// Plain state and times, so tests drive it with a fake clock. The patches it
/// compares with let go of their audio, so it keeps none in memory.
#[derive(Debug, Default)]
pub struct Schedule {
    /// The target at the last tick: the patch to keep, or `None` when the
    /// patch has no unsaved changes.
    seen: Option<Option<Patch>>,
    last_change: Option<Instant>,
    /// The first change not yet on disk.
    first_unwritten: Option<Instant>,
    /// What the folder holds, as far as the writer reported.
    on_disk: Option<Patch>,
    /// True after a failed job: it may have changed the folder part way,
    /// so `on_disk` is not trusted until a job succeeds.
    unknown: bool,
    /// The job sent and not yet reported, with its target.
    sending: Option<(u64, Option<Patch>)>,
    /// After a failure, no attempt before this time.
    retry_at: Option<Instant>,
    /// The patch that was too large to write: not tried again as it is.
    refused: Option<Patch>,
    /// Write at the next tick, without the quiet time.
    write_now: bool,
}

impl Schedule {
    /// Called on every tick with what the folder should hold. Returns the
    /// job to send, if one is due.
    pub fn tick(&mut self, now: Instant, target: Option<Patch>) -> Option<Action> {
        if self.seen.as_ref() != Some(&target) {
            self.last_change = Some(now);
            self.seen = Some(target.clone().map(Patch::let_go_of_audio));
        }
        if self.is_refused(target.as_ref()) {
            self.write_now = false;
        }
        if (!self.unknown && target == self.on_disk) || self.is_refused(target.as_ref()) {
            self.first_unwritten = None;
            return None;
        }
        let first = *self.first_unwritten.get_or_insert(now);
        if self.sending.as_ref().is_some_and(|(_, t)| *t == target) {
            return None;
        }
        if !self.may_try(now) {
            return None;
        }
        match target {
            // Only unsaved work is copied: delete at once.
            None => Some(Action::Delete),
            Some(patch) => {
                let quiet = self.last_change.is_some_and(|t| now.duration_since(t) >= QUIET);
                let overdue = now.duration_since(first) >= LONGEST;
                (quiet || overdue || self.write_now).then(|| {
                    self.write_now = false;
                    // Changes made from here on wait at most another 10 s,
                    // so a long gesture writes every 10 s, not every tick.
                    self.first_unwritten = Some(now);
                    Action::Write(Box::new(patch))
                })
            }
        }
    }

    /// Whether no failure says to wait.
    fn may_try(&self, now: Instant) -> bool {
        self.retry_at.is_none_or(|at| now >= at)
    }

    /// Notes that a job for `target` was sent.
    pub fn sent(&mut self, id: u64, target: Option<Patch>) {
        self.sending = Some((id, target.map(Patch::let_go_of_audio)));
    }

    /// Whether `target` is the patch that was too large to write.
    fn is_refused(&self, target: Option<&Patch>) -> bool {
        self.refused.is_some() && self.refused.as_ref() == target
    }

    /// Notes the writer's report on a job.
    pub fn done(&mut self, id: u64, result: Result<(), &Failure>, now: Instant) {
        let Some((sent, target)) = self.sending.take() else {
            return;
        };
        if sent != id {
            // An older job finished; the newer one is still on its way.
            self.sending = Some((sent, target));
            return;
        }
        match result {
            Ok(()) => {
                self.on_disk = target;
                self.unknown = false;
                self.retry_at = None;
                self.refused = None;
            }
            Err(Failure::TooLarge) => {
                self.unknown = true;
                self.retry_at = None;
                self.refused = target;
            }
            Err(Failure::Other(_)) => {
                self.unknown = true;
                self.retry_at = Some(now + RETRY);
            }
        }
    }

    /// True when the folder holds what the last tick asked for, or cannot, and
    /// no job is under way: nothing is due until the target changes.
    pub fn settled(&self) -> bool {
        let on_disk = !self.unknown && self.seen.as_ref() == Some(&self.on_disk);
        self.sending.is_none() && !self.write_now && (on_disk || self.stopped())
    }

    /// True when the last tick asked for a patch that was too large to write.
    fn stopped(&self) -> bool {
        self.is_refused(self.seen.as_ref().and_then(Option::as_ref))
    }

    /// Writes at the next tick, without waiting for quiet.
    pub fn write_now(&mut self) {
        self.write_now = true;
    }
}

/// This run's recovery folder, its lock, and its writer.
pub struct Session {
    /// The session folder. The writer owns the work on it; tests look in.
    #[cfg(test)]
    dir: PathBuf,
    lock: Option<File>,
    writer: Writer,
    schedule: Schedule,
    /// What was said of a failed write, from then until one succeeds.
    failing: Option<Failure>,
    /// The orphan a restore came from. Deleted once this session's own
    /// copy is on disk and the patch no longer needs a file in it.
    restored_from: Option<Orphan>,
    /// Whether this session has written, with all of its audio, or saved what
    /// it restored.
    copied: bool,
    /// The last job sent before the restore. It says nothing about what was restored.
    adopted_after: u64,
    /// Whether the audio of an earlier patch is to be deleted.
    clear: bool,
    /// The job that deletes it, while it is under way.
    clearing: Option<u64>,
    /// Whether the open patch or its undo history names a file in the
    /// restored folder.
    orphan_in_use: bool,
    /// Whether a Save left a file of the restored folder behind: then the
    /// folder has the only copy, and stays.
    keep_orphan: bool,
    /// Whether a check still reads the restored folder.
    checking: bool,
    /// What the last write said, so a line is not repeated at each write.
    said: Vec<String>,
}

impl Session {
    fn new(dir: PathBuf, lock: File, perform: Perform) -> io::Result<Self> {
        Ok(Self {
            writer: Writer::spawn(dir.clone(), perform)?,
            #[cfg(test)]
            dir,
            lock: Some(lock),
            schedule: Schedule::default(),
            failing: None,
            restored_from: None,
            copied: false,
            adopted_after: 0,
            clear: false,
            clearing: None,
            orphan_in_use: false,
            keep_orphan: false,
            checking: false,
            said: Vec::new(),
        })
    }

    /// How many jobs the writer was sent.
    #[cfg(test)]
    pub fn jobs(&self) -> u64 {
        self.writer.next
    }

    /// The session folder.
    #[cfg(test)]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Keeps the orphan a restore came from until this session has a copy,
    /// and writes that copy at the next tick.
    pub fn adopt(&mut self, orphan: Orphan) {
        self.restored_from = Some(orphan);
        self.copied = false;
        self.adopted_after = self.writer.next;
        self.keep_orphan = false;
        self.checking = false;
        self.schedule.write_now();
    }

    /// Notes whether a check still reads the restored folder: it stays until then.
    pub fn check_orphan(&mut self, checking: bool) {
        self.checking = checking;
    }

    /// Notes whether `patch`, the open one, or its undo history names a file
    /// in the restored folder. Called before each tick.
    pub fn note_use(&mut self, patch: &Patch, history: &mut History) {
        self.orphan_in_use = self
            .restored_from
            .as_ref()
            .is_some_and(|orphan| orphan.is_used_by(patch) || orphan.has_one_of(&history.audio_files()));
    }

    /// Notes what a Save of the open patch left behind.
    pub fn left_behind(&mut self, left: &[LeftBehind]) {
        self.keep_orphan = self
            .restored_from
            .as_ref()
            .is_some_and(|orphan| orphan.has_one_of(left.iter().map(|left| &left.path)));
        if let Some(orphan) = &mut self.restored_from {
            orphan.note_only_copy(self.keep_orphan);
        }
    }

    /// Notes that another patch was opened: the audio of the earlier one's
    /// copy goes. A restored folder that has the only copy of some audio stays,
    /// for the next start to offer: no Save of this patch says anything about it.
    pub fn another_patch(&mut self) {
        self.clear = true;
        self.clearing = None;
        self.checking = false;
        if std::mem::take(&mut self.keep_orphan) {
            self.restored_from = None;
        }
    }

    /// Reads the writer's reports, then sends a job if one is due. `target`
    /// is the patch to keep, or `None` when nothing needs keeping. `info` gets the
    /// copy that is about to be written: it returns the facts for it, and names the files
    /// that hold its audio, for audio the copy has no room for. Returns
    /// what the player should be told, oldest first.
    pub fn tick(&mut self, now: Instant, target: Option<Patch>, info: impl FnOnce(&mut Patch) -> Info) -> Vec<Report> {
        let mut reports = Vec::new();
        for (id, result) in self.writer.take_done() {
            self.schedule.done(id, result.as_ref().map(|_| ()), now);
            if self.clearing.is_some_and(|clearing| id >= clearing) {
                self.clearing = None;
                // A copy that lacks audio deleted none.
                self.clear = !result.as_ref().is_ok_and(Vec::is_empty);
            }
            match result {
                Ok(lines) => {
                    if self.failing.take().is_some() {
                        reports.push(Report::Works);
                    }
                    let new = lines.iter().filter(|line| !self.said.contains(line));
                    reports.extend(new.cloned().map(Report::Note));
                    self.copied |= lines.is_empty() && id > self.adopted_after;
                    self.said = lines;
                }
                Err(e) => {
                    if !self.failing.as_ref().is_some_and(|said| said.is_like(&e)) {
                        reports.push(Report::Failed(e.said()));
                        self.failing = Some(e);
                    }
                }
            }
        }
        if self.copied
            && !self.orphan_in_use
            && !self.keep_orphan
            && !self.checking
            && let Some(orphan) = self.restored_from.take()
            && let Err(e) = orphan.discard()
        {
            reports.push(Report::Note(format!("Could not delete the old recovery copy: {e}")));
        }
        let job = match self.schedule.tick(now, target.clone()) {
            Some(Action::Write(mut patch)) => {
                let info = info(&mut patch);
                Some(Job::Write(patch, info))
            }
            // Also when no copy is there: only the audio is.
            action if self.clear && target.is_none() => {
                let due = action.is_some() || (self.clearing.is_none() && self.schedule.may_try(now));
                due.then_some(Job::Clear)
            }
            Some(Action::Delete) => Some(Job::Delete),
            None => None,
        };
        if let Some(job) = job {
            // The clean-up of a write deletes the audio of an earlier patch too.
            let clears = self.clear && !matches!(job, Job::Delete);
            let id = self.writer.send(job);
            if clears {
                self.clearing = Some(id);
            }
            self.schedule.sent(id, target);
        }
        reports
    }

    /// True when the copy matches the last target and nothing is under way,
    /// so ticks can stop until the patch changes ([`Schedule::settled`]).
    pub fn settled(&self) -> bool {
        // Beside a copy that lacks audio, the earlier audio waits for the
        // next job: to try again at every tick would do the same.
        self.schedule.settled() && (!self.clear || self.schedule.on_disk.is_some() || self.schedule.stopped())
    }

    /// Clean exit: the writer finishes its job in progress and deletes the
    /// folder. If that takes longer than [`EXIT_WAIT`] (a stuck write, a
    /// slow disk), the app goes on without it: the folder is left for the
    /// next start, and this returns false.
    pub fn finish(self) -> bool {
        self.finish_within(EXIT_WAIT)
    }

    fn finish_within(mut self, wait: Duration) -> bool {
        // The player kept what they wanted, or chose not to.
        if self.copied
            && !self.keep_orphan
            && let Some(orphan) = self.restored_from.take()
        {
            let _ = orphan.discard();
        }
        match self.lock.take() {
            Some(lock) => self.writer.finish(lock, wait),
            None => false,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
