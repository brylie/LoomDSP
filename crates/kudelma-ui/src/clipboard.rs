//! The system clipboard, on a thread of its own (ui-layer.md, section 8,
//! rule 2).
//!
//! One thread does every read and write: Windows opens its clipboard on one
//! thread at a time. It keeps two handles. The writing one never leaves the
//! thread, because on Linux the app that copied serves the text while it
//! keeps its clipboard alive, so a read that goes wrong must never take our
//! copy with it. The reading one is lent to a helper thread for each read,
//! so a read that never finishes holds only itself (see `Reader`). The
//! thread is the only place a system call may block, so a driver never
//! waits on it: a write sends and goes on, and a read answers later,
//! through a closure.
//!
//! [`Clipboard::system`] is the one for the process, shared by every driver
//! in it, as several plugin instances in one host are. It reads and writes
//! text only. A read that cannot complete answers
//! [`ClipboardText::Refused`], never empty, so the app can say so.
//!
//! On Linux nothing waits at quit: what was copied stays only if the
//! desktop's clipboard manager took it. On Wayland the compositor's
//! data-control protocol is used where it has one, and X11 through XWayland
//! where it does not. A Wayland read goes through our own code, not
//! `arboard`'s, so it ends at a deadline (`wayland.rs`, `pipe.rs`).

use crate::effect::{ClipboardText, ClipboardWritten};
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::Duration;

#[cfg(target_os = "linux")]
mod pipe;
#[cfg(target_os = "linux")]
mod wayland;

/// How long the clipboard's thread waits for one read from its backend
/// before it answers [`ClipboardText::Refused`] and goes on to the next job.
/// *Why:* an owner that does not answer must not hold every later read and
/// write. On X11, `arboard` waits 4 seconds, then answers as if the
/// clipboard were empty. A second is shorter than that, so a clipboard that
/// does not answer reads as refused, never empty, and is long enough for
/// one that answers at all.
pub const BACKEND_READ_LIMIT: Duration = Duration::from_secs(1);

/// How long a Wayland read waits for the app that copied to send its text,
/// in all, before it answers [`ClipboardText::Refused`] and closes the
/// pipe. *Why:* `arboard` reads that pipe with no limit, so an owner that
/// stopped held the read for good. This is shorter than
/// [`BACKEND_READ_LIMIT`], so the read ends by itself and hands its handle
/// back, and the next paste tries again at once.
pub const WAYLAND_READ_LIMIT: Duration = Duration::from_millis(750);

/// The most a Wayland read takes from the app that copied: 16 MiB. Past it,
/// the read answers [`ClipboardText::Refused`] and closes the pipe. *Why:*
/// within its deadline an owner could still send far more than any text,
/// and the read must not grow without bound. No patch or field text comes
/// near it.
pub const MAX_TEXT: usize = 16 * 1024 * 1024;

/// What the clipboard thread reads and writes through: the system's
/// clipboard, or a fake in a test.
pub trait Backend: Send + 'static {
    /// The clipboard's text, nothing, or a refusal.
    fn get(&mut self) -> ClipboardText;
    /// Puts `text` on the clipboard. Returns whether the clipboard took it.
    fn set(&mut self, text: String) -> bool;
}

/// One job for the thread.
enum Job {
    /// Put this text on the clipboard, and say whether it took it.
    Write(String, Box<dyn FnOnce(ClipboardWritten) + Send>),
    /// Read the clipboard, and give the answer to this.
    Read(Box<dyn FnOnce(ClipboardText) + Send>),
}

/// A handle to a clipboard thread. Clones share the thread.
#[derive(Clone)]
pub struct Clipboard {
    jobs: Sender<Job>,
}

impl std::fmt::Debug for Clipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clipboard").finish_non_exhaustive()
    }
}

impl Clipboard {
    /// A clipboard thread over the backends `open` makes: one to write
    /// through, and one to read through, opened again only after a read
    /// failed hard. The thread ends when the last handle goes.
    pub fn new<B: Backend>(open: impl FnMut() -> B + Send + 'static) -> Self {
        Self::with_wait(open, |answer: &Answer<B>| answer.recv_timeout(BACKEND_READ_LIMIT))
    }

    /// [`Clipboard::new`] with its own wait for each read's helper, in place
    /// of waiting at most [`BACKEND_READ_LIMIT`]. *Why:* a test must not
    /// judge on the clock whether a read was late. On a loaded machine a
    /// helper that answers at once can still miss any short limit, so the
    /// tests end the wait when their fake says it holds the read.
    fn with_wait<B: Backend>(open: impl FnMut() -> B + Send + 'static, mut wait: impl Wait<B>) -> Self {
        let (jobs, queue) = mpsc::channel::<Job>();
        let mut open = open;
        // A failed spawn leaves the queue dropped, so every read answers
        // `Refused` and every write is lost: the app still never waits.
        let _ = std::thread::Builder::new()
            .name("kudelma-ui clipboard".to_owned())
            .spawn(move || {
                let mut writer: Option<B> = None;
                let mut reader = Reader::default();
                for job in queue {
                    match job {
                        Job::Write(text, answer) => answer(if writer.get_or_insert_with(&mut open).set(text) {
                            ClipboardWritten::Accepted
                        } else {
                            ClipboardWritten::Refused
                        }),
                        Job::Read(answer) => answer(reader.read(&mut open, &mut wait)),
                    }
                }
            });
        Self { jobs }
    }

    /// The system clipboard, one for the process, made on first use.
    pub fn system() -> Self {
        static SYSTEM: OnceLock<Clipboard> = OnceLock::new();
        SYSTEM.get_or_init(|| Self::new(System::<Desktop>::default)).clone()
    }

    /// Puts `text` on the clipboard, and does not wait: `answer` hears
    /// whether the clipboard took it, on the clipboard's thread. With the
    /// thread gone, it answers `Refused` at once.
    pub fn write(&self, text: String, answer: impl FnOnce(ClipboardWritten) + Send + 'static) {
        if let Err(mpsc::SendError(Job::Write(_, answer))) = self.jobs.send(Job::Write(text, Box::new(answer))) {
            answer(ClipboardWritten::Refused);
        }
    }

    /// Reads the clipboard, and gives the answer to `answer`, on the
    /// clipboard's thread. With the thread gone, it answers `Refused` at
    /// once.
    pub fn read(&self, answer: impl FnOnce(ClipboardText) + Send + 'static) {
        if let Err(mpsc::SendError(Job::Read(answer))) = self.jobs.send(Job::Read(Box::new(answer))) {
            answer(ClipboardText::Refused);
        }
    }
}

/// A native clipboard handle: the desktop's, or a fake in a test, so the
/// opening and opening again of [`System`] is tested with no display.
trait Native: Sized + Send + 'static {
    /// Opens a handle.
    fn open() -> Result<Self, arboard::Error>;
    /// The clipboard's text, nothing, or a refusal.
    fn get_text(&mut self) -> ClipboardText;
    /// Puts `text` on the clipboard.
    fn set_text(&mut self, text: String) -> Result<(), arboard::Error>;
}

impl Native for arboard::Clipboard {
    fn open() -> Result<Self, arboard::Error> {
        Self::new()
    }

    fn get_text(&mut self) -> ClipboardText {
        answer(Self::get_text(self))
    }

    fn set_text(&mut self, text: String) -> Result<(), arboard::Error> {
        // Linux: never waits (no `SetExtLinux::wait`), so a quit never
        // pauses; the desktop's clipboard manager keeps the text, if it runs.
        Self::set_text(self, text)
    }
}

/// The desktop's clipboard: `arboard` (or a fake in a test) for every write
/// and most reads, and on Linux our own read when `arboard` chose Wayland,
/// so that read has a deadline. The choice is made once, when the handle
/// opens.
struct Desktop<A = arboard::Clipboard> {
    /// The handle every write goes through.
    arboard: A,
    /// Whether reads go through our Wayland read (`wayland.rs`).
    #[cfg(target_os = "linux")]
    wayland: bool,
}

impl<A: Native> Native for Desktop<A> {
    fn open() -> Result<Self, arboard::Error> {
        Ok(Self {
            arboard: A::open()?,
            #[cfg(target_os = "linux")]
            wayland: wayland::arboard_uses_wayland(),
        })
    }

    fn get_text(&mut self) -> ClipboardText {
        #[cfg(target_os = "linux")]
        if self.wayland {
            return wayland::read_text(WAYLAND_READ_LIMIT);
        }
        self.arboard.get_text()
    }

    fn set_text(&mut self, text: String) -> Result<(), arboard::Error> {
        self.arboard.set_text(text)
    }
}

/// The system's clipboard, opened on first use and opened again after a
/// write failed, so a clipboard another app held only refuses that read or
/// loses that write.
struct System<N = Desktop> {
    clipboard: Option<N>,
}

impl<N> Default for System<N> {
    fn default() -> Self {
        Self { clipboard: None }
    }
}

impl<N: Native> System<N> {
    /// The clipboard, opened if it is not yet.
    fn open(&mut self) -> Option<&mut N> {
        if self.clipboard.is_none() {
            self.clipboard = N::open().ok();
        }
        self.clipboard.as_mut()
    }
}

impl<N: Native> Backend for System<N> {
    fn get(&mut self) -> ClipboardText {
        let Some(clipboard) = self.open() else {
            return ClipboardText::Refused;
        };
        clipboard.get_text()
    }

    fn set(&mut self, text: String) -> bool {
        let Some(clipboard) = self.open() else {
            return false;
        };
        let taken = clipboard.set_text(text).is_ok();
        if !taken {
            self.clipboard = None;
        }
        taken
    }
}

/// How many reads answer `Refused` at once while the reading handle is out
/// with a stuck read, before the next one gives that read up and tries
/// again with a new handle. *Why:* a clipboard that was stuck may answer
/// again, such as after the app that held it quits, and the user must not
/// be refused for good. It counts reads, not time, because the crate never
/// reads the clock.
pub const READS_BEFORE_RETRY: usize = 3;

/// How many reads may be stuck at once. A stuck read cannot be cancelled,
/// so each keeps its thread and handle until it ends; past this many, every
/// read answers `Refused` until one does. *Why:* a clipboard that stays
/// stuck must not gather one blocked thread per paste. No backend holds a
/// read for good now (X11 ends at 4 seconds, Wayland at
/// [`WAYLAND_READ_LIMIT`]), so this is a safety net.
pub const MAX_STUCK_READS: usize = 2;

/// The handle the clipboard's thread reads through, apart from the one it
/// writes through, so a stuck read never takes the writing one, which
/// holds our copy on Linux.
///
/// Each read runs on a helper thread that holds the handle. A read that
/// does not finish in time leaves it out with its helper. While it is out,
/// reads answer `Refused` at once, with no new thread, until it comes back
/// or [`READS_BEFORE_RETRY`] of them have, when the next read gives the
/// stuck one up and opens a new handle, if fewer than [`MAX_STUCK_READS`]
/// are stuck.
struct Reader<B> {
    /// Here, or not opened yet, or lost to a read that failed hard or was
    /// given up.
    ready: Option<B>,
    /// Reads that did not finish in time, oldest first: each answer comes
    /// back on its channel, with its handle.
    stuck: Vec<Answer<B>>,
    /// Reads refused at once since the last read reached a backend.
    refused: usize,
}

impl<B> Default for Reader<B> {
    fn default() -> Self {
        Self {
            ready: None,
            stuck: Vec::new(),
            refused: 0,
        }
    }
}

/// Where a read's helper sends its answer, with the handle it read
/// through.
type Answer<B> = Receiver<(ClipboardText, B)>;

/// How the clipboard's thread waits for one read's helper: the answer, or
/// [`RecvTimeoutError::Timeout`] when the read is late, or
/// [`RecvTimeoutError::Disconnected`] when it failed hard. The app waits at
/// most [`BACKEND_READ_LIMIT`].
trait Wait<B>: FnMut(&Answer<B>) -> Result<(ClipboardText, B), RecvTimeoutError> + Send + 'static {}

impl<B, W> Wait<B> for W where W: FnMut(&Answer<B>) -> Result<(ClipboardText, B), RecvTimeoutError> + Send + 'static {}

impl<B: Backend> Reader<B> {
    /// One read, waiting for its helper as `wait` does. `Refused` when the
    /// handle is still out, the read is late, or it failed hard.
    fn read(&mut self, open: &mut impl FnMut() -> B, wait: &mut impl Wait<B>) -> ClipboardText {
        self.collect_late();
        // While the handle is out, refuse at once, until enough reads have
        // that this one gives the stuck read up: it keeps its thread and
        // handle until it ends, and this read goes on with a new handle.
        let out = self.ready.is_none() && !self.stuck.is_empty();
        if out && (self.refused < READS_BEFORE_RETRY || self.stuck.len() >= MAX_STUCK_READS) {
            self.refused += 1;
            return ClipboardText::Refused;
        }
        self.refused = 0;
        let mut backend = self.ready.take().unwrap_or_else(open);
        let (sender, answer) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("kudelma-ui clipboard read".to_owned())
            .spawn(move || {
                let text = backend.get();
                let _ = sender.send((text, backend));
            });
        if spawned.is_err() {
            return ClipboardText::Refused;
        }
        match wait(&answer) {
            Ok((text, backend)) => {
                self.ready = Some(backend);
                text
            }
            Err(RecvTimeoutError::Timeout) => {
                self.stuck.push(answer);
                ClipboardText::Refused
            }
            // It failed hard: the next read opens another handle.
            Err(RecvTimeoutError::Disconnected) => ClipboardText::Refused,
        }
    }

    /// Takes in the stuck reads that ended. Their answers are stale; the
    /// first good handle is kept to read through, and the rest go.
    fn collect_late(&mut self) {
        let ready = &mut self.ready;
        self.stuck.retain(|late| match late.try_recv() {
            Ok((_, backend)) => {
                if ready.is_none() {
                    *ready = Some(backend);
                }
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
    }
}

/// What `arboard`'s read gave, as a [`ClipboardText`]: no text on the
/// clipboard is empty, and every other failure, such as a clipboard another
/// app holds on Windows, is refused, never empty.
fn answer(read: Result<String, arboard::Error>) -> ClipboardText {
    match read {
        Ok(text) => ClipboardText::from_text(Some(text)),
        Err(arboard::Error::ContentNotAvailable) => ClipboardText::Empty,
        Err(_) => ClipboardText::Refused,
    }
}

/// What a pipe read gave, as a [`ClipboardText`]: bytes are text if they
/// are UTF-8, and refused if not; no bytes are empty; and a read that could
/// not finish (`None`) is refused, never empty.
#[cfg(any(test, target_os = "linux"))]
fn text_of(read: Option<Vec<u8>>) -> ClipboardText {
    match read.map(String::from_utf8) {
        Some(Ok(text)) => ClipboardText::from_text(Some(text)),
        Some(Err(_)) | None => ClipboardText::Refused,
    }
}

#[cfg(test)]
mod tests;
