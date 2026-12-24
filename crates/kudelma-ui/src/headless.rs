//! A driver with no window, for tests.
//!
//! [`Headless`] carries out effects in memory: the clipboard is a string,
//! background work runs inline and to its end, and a dialog, a question,
//! or a capture gets the answer a test gave first. With no answer it
//! panics, naming the effect, so no test passes by skipping one
//! (ui-layer.md, section 2, rules 3 and 4). The panic text starts with
//! [`NO_ANSWER`], followed by the effect's name from
//! [`names`]; tests may match on it.
//!
//! [`Harness`] holds a runtime, this driver, and a clock the test moves,
//! and runs turns until no message waits.

use crate::app::{App, WindowSpec};
use crate::driver::{Driver, Written};
use crate::effect::{Choice, ClipboardText, ClipboardWritten, FileRequest, Image, Job, NoGpu, Question, Reply, names};
use crate::event::{DriverEvent, WindowState};
use crate::runtime::{Next, Runtime};
use crate::waker::Waker;
use kudelma_ui_core::{Point, TextMeasure, UiId};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The start of the panic text for an effect the test gave no answer for.
pub const NO_ANSWER: &str = "the headless driver has no answer for";

/// The most turns [`Harness`] runs in a row before it decides the queue
/// never empties.
const MOST_TURNS: usize = 10_000;

/// A driver that keeps everything in memory.
#[derive(Debug)]
pub struct Headless {
    clipboard: Option<String>,
    /// Every read is refused, as a browser or a held clipboard would.
    refuse_reads: bool,
    /// Every write is refused, as a clipboard another app holds would.
    refuse_writes: bool,
    /// Writes wait, unanswered, until [`Headless::answer_writes`], so a
    /// test can act before the clipboard answers.
    hold_writes: bool,
    /// The writes waiting for an answer, oldest first.
    held: VecDeque<(String, Written)>,
    files: VecDeque<Option<PathBuf>>,
    choices: VecDeque<Choice>,
    captures: VecDeque<Result<Image, NoGpu>>,
    file_requests: Vec<FileRequest>,
    questions: Vec<Question>,
    window: Option<WindowSpec>,
    window_changes: usize,
    redraws: usize,
    exited: bool,
    accessibility: Option<accesskit::TreeUpdate>,
    /// Every update of what changed, oldest first, as a screen reader got
    /// them.
    changes: Vec<accesskit::TreeUpdate>,
}

impl Headless {
    /// A driver with an empty clipboard and no answers.
    pub fn new() -> Self {
        Self {
            clipboard: None,
            refuse_reads: false,
            refuse_writes: false,
            hold_writes: false,
            held: VecDeque::new(),
            files: VecDeque::new(),
            choices: VecDeque::new(),
            captures: VecDeque::new(),
            file_requests: Vec::new(),
            questions: Vec::new(),
            window: None,
            window_changes: 0,
            redraws: 0,
            accessibility: None,
            changes: Vec::new(),
            exited: false,
        }
    }

    /// The answer for the next file dialog.
    pub fn answer_file(&mut self, path: Option<PathBuf>) {
        self.files.push_back(path);
    }

    /// The answer for the next question: the index of the button pressed.
    pub fn answer_question(&mut self, choice: Choice) {
        self.choices.push_back(choice);
    }

    /// The answer for the next capture.
    pub fn answer_capture(&mut self, image: Result<Image, NoGpu>) {
        self.captures.push_back(image);
    }

    /// Sets the clipboard's text.
    pub fn set_clipboard(&mut self, text: Option<String>) {
        self.clipboard = text;
    }

    /// The clipboard's text.
    pub fn clipboard(&self) -> Option<&str> {
        self.clipboard.as_deref()
    }

    /// Makes every clipboard read answer [`ClipboardText::Refused`], or
    /// stops it, so a test can follow a refusal.
    pub fn refuse_reads(&mut self, refuse: bool) {
        self.refuse_reads = refuse;
    }

    /// Makes every clipboard write answer [`ClipboardWritten::Refused`] and
    /// leave the clipboard as it was, or stops it.
    pub fn refuse_writes(&mut self, refuse: bool) {
        self.refuse_writes = refuse;
    }

    /// Makes every clipboard write wait for [`Headless::answer_writes`], or
    /// stops it, so a test can change things before the answer comes.
    pub fn hold_writes(&mut self, hold: bool) {
        self.hold_writes = hold;
    }

    /// Answers the writes waiting, oldest first: refused while
    /// [`Headless::refuse_writes`] is on, else accepted. Returns how many.
    pub fn answer_writes(&mut self) -> usize {
        let held = std::mem::take(&mut self.held);
        let count = held.len();
        for (text, written) in held {
            self.write(text, written);
        }
        count
    }

    /// Carries out one write and answers it.
    fn write(&mut self, text: String, written: Written) {
        if self.refuse_writes {
            written.give(ClipboardWritten::Refused);
        } else {
            self.clipboard = Some(text);
            written.give(ClipboardWritten::Accepted);
        }
    }

    /// What a read finds now.
    fn read(&self) -> ClipboardText {
        if self.refuse_reads {
            ClipboardText::Refused
        } else {
            ClipboardText::from_text(self.clipboard.clone())
        }
    }

    /// Every file dialog shown, in order.
    pub fn file_requests(&self) -> &[FileRequest] {
        &self.file_requests
    }

    /// Every question asked, in order.
    pub fn questions(&self) -> &[Question] {
        &self.questions
    }

    /// The window spec last applied.
    pub fn window_spec(&self) -> Option<&WindowSpec> {
        self.window.as_ref()
    }

    /// How many times the runtime passed a changed window spec.
    pub fn window_changes(&self) -> usize {
        self.window_changes
    }

    /// How many frames it drew: one for each turn that said to draw.
    pub fn redraws(&self) -> usize {
        self.redraws
    }

    /// True once the app has asked to quit.
    pub fn exited(&self) -> bool {
        self.exited
    }

    /// The last whole accessibility tree the app gave, if any.
    pub fn accessibility(&self) -> Option<&accesskit::TreeUpdate> {
        self.accessibility.as_ref()
    }

    /// Takes the updates of what changed that a screen reader got since
    /// the last call, oldest first.
    pub fn take_accessibility_changes(&mut self) -> Vec<accesskit::TreeUpdate> {
        std::mem::take(&mut self.changes)
    }
}

impl Default for Headless {
    fn default() -> Self {
        Self::new()
    }
}

/// Panics for an effect with no answer.
fn no_answer(name: &str) -> ! {
    panic!("{NO_ANSWER} {name}; give one before the effect runs")
}

impl<M> Driver<M> for Headless {
    fn window(&mut self, spec: &WindowSpec) {
        self.window = Some(spec.clone());
        self.window_changes += 1;
    }

    /// Answers at once, unless writes are held.
    fn clipboard_write(&mut self, text: String, written: Written) {
        if self.hold_writes {
            self.held.push_back((text, written));
        } else {
            self.write(text, written);
        }
    }

    fn clipboard_read(&mut self, reply: Reply<ClipboardText, M>, waker: &Waker<M>) {
        waker.send(reply.give(self.read()));
    }

    /// Answers at once from the fake clipboard; the runtime puts the text
    /// in on the next turn.
    fn clipboard_paste(&mut self, paste: crate::Paste) {
        paste.give(self.read());
    }

    fn file_dialog(&mut self, request: FileRequest, reply: Reply<Option<PathBuf>, M>, waker: &Waker<M>) {
        let Some(answer) = self.files.pop_front() else {
            no_answer(names::FILE_DIALOG);
        };
        self.file_requests.push(request);
        waker.send(reply.give(answer));
    }

    fn ask(&mut self, question: Question, reply: Reply<Choice, M>, waker: &Waker<M>) {
        let Some(answer) = self.choices.pop_front() else {
            no_answer(names::ASK);
        };
        self.questions.push(question);
        waker.send(reply.give(answer));
    }

    fn capture(&mut self, reply: Reply<Result<Image, NoGpu>, M>, waker: &Waker<M>) {
        let Some(answer) = self.captures.pop_front() else {
            no_answer(names::CAPTURE);
        };
        waker.send(reply.give(answer));
    }

    fn work(&mut self, job: Job<M>, waker: &Waker<M>) {
        job.run(waker);
    }

    fn exit(&mut self) {
        self.exited = true;
    }

    /// Keeps the whole tree, as a screen reader would have it.
    fn accessibility(&mut self, whole: accesskit::TreeUpdate, changes: Option<accesskit::TreeUpdate>) {
        self.accessibility = Some(whole);
        self.changes.extend(changes);
    }
}

/// A runtime driven by [`Headless`], with a clock the test moves.
pub struct Harness<A: App> {
    runtime: Runtime<A>,
    driver: Headless,
    now: Instant,
    next: Next,
}

impl<A: App> Harness<A> {
    /// Starts `app` in a window that starts as
    /// `window`, with the clock at `start`. Runs the first turn, which
    /// reads the app's view, window spec, and deadline.
    pub fn new(app: A, window: WindowState, start: Instant) -> Self {
        let runtime = Runtime::new(app, window, Arc::new(|| {}));
        let mut harness = Self {
            runtime,
            driver: Headless::new(),
            now: start,
            next: Next {
                draw: false,
                again: false,
                frames: false,
                deadline: None,
            },
        };
        harness.step(DriverEvent::Woken);
        harness
    }

    /// Runs a turn for `event`, then more turns until no message waits.
    ///
    /// It returns the last turn's [`Next`], not the first's: a click, for
    /// one, queues the app's message for a turn of its own. To ask whether
    /// `event` drew a frame, compare [`Headless::redraws`] (through
    /// [`Harness::driver`]) before and after the step instead.
    ///
    /// # Panics
    ///
    /// If messages keep coming for more turns than any test needs.
    pub fn step(&mut self, event: DriverEvent) -> Next {
        self.turn(event);
        let mut turns = 1;
        while self.next.again {
            assert!(
                turns < MOST_TURNS,
                "the queue never empties: each turn queues another message"
            );
            self.turn(DriverEvent::Woken);
            turns += 1;
        }
        self.next
    }

    /// Runs one turn, and draws its frame at once when it says to. The
    /// frame is shown only when the test sends [`DriverEvent::Presented`].
    fn turn(&mut self, event: DriverEvent) {
        self.next = self.runtime.handle(event, self.now, &mut self.driver);
        if self.next.draw {
            self.driver.redraws += 1;
        }
    }

    /// Sends `message` through the runtime's waker, as a watcher thread
    /// would, and runs turns until no message waits.
    pub fn send(&mut self, message: A::Message) -> Next {
        self.runtime.waker().send(message);
        self.step(DriverEvent::Woken)
    }

    /// Moves the clock on by `by`, waking the runtime at each deadline on
    /// the way, as a driver waiting with a timer would.
    pub fn advance(&mut self, by: Duration) -> Next {
        let end = self.now + by;
        let mut wakes = 0;
        while let Some(at) = self.next.deadline.filter(|at| *at <= end) {
            assert!(
                wakes < MOST_TURNS,
                "the deadline never moves on: handling its message must set a later one"
            );
            self.now = self.now.max(at);
            self.step(DriverEvent::DeadlineReached);
            wakes += 1;
        }
        self.now = end;
        self.next
    }

    /// The node ID the runtime's tree gives the element with UI ID `id`,
    /// for a test that acts on it as a screen reader would.
    pub fn node_id(&mut self, id: &UiId) -> accesskit::NodeId {
        self.runtime.node_id(id)
    }

    /// The accessibility tree as the runtime builds it now, laid out with
    /// `text` first, as a driver lays out before it reads.
    pub fn accessibility_tree(&mut self, text: &mut dyn TextMeasure) -> accesskit::TreeUpdate {
        self.lay_out(text);
        self.runtime.accessibility_tree()
    }

    /// The clock.
    pub fn now(&self) -> Instant {
        self.now
    }

    /// What the last turn asked for.
    pub fn next(&self) -> Next {
        self.next
    }

    /// Lays the window out, as a driver does before it draws, with `text`
    /// measuring text.
    pub fn lay_out(&mut self, text: &mut dyn TextMeasure) {
        self.runtime.lay_out(text);
    }

    /// The app and the panels, as a driver that draws holds them
    /// ([`Runtime::parts`]): a layout through these settles the focus as
    /// [`Harness::lay_out`] does.
    pub fn parts(&mut self) -> (&A, crate::Panels<'_, A>) {
        self.runtime.parts()
    }

    /// Lets go of the runtime's focus outside a turn ([`Runtime::unfocus`]).
    #[cfg(any(test, feature = "testing"))]
    pub fn unfocus(&mut self) {
        self.runtime.unfocus();
    }

    /// Focuses what a press at `point` reaches, as a router does when the
    /// runtime's layer takes the press ([`Runtime::focus_at`]).
    pub fn focus_at(&mut self, point: Point) -> Option<UiId> {
        self.runtime.focus_at(point)
    }

    /// The runtime.
    pub fn runtime(&self) -> &Runtime<A> {
        &self.runtime
    }

    /// The runtime, to change for a test.
    #[cfg(test)]
    pub(crate) fn runtime_mut(&mut self) -> &mut Runtime<A> {
        &mut self.runtime
    }

    /// The app.
    pub fn app(&self) -> &A {
        self.runtime.app()
    }

    /// The driver, to read.
    pub fn driver(&self) -> &Headless {
        &self.driver
    }

    /// The driver, to give it answers.
    pub fn driver_mut(&mut self) -> &mut Headless {
        &mut self.driver
    }
}

#[cfg(test)]
mod tests;
