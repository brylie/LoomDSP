//! The test driver for direct calls: [`App::send`] runs one message
//! through `update` as the runtime would, with dialogs answered from the
//! fakes and background work run inline (ui-layer.md, section 2, rules 3
//! and 4), or held until a test runs it ([`hold_work`]).

use super::*;
use crate::files::fake as files_fake;
use kudelma_ui::effect::{FileAction, Job};
use kudelma_ui::{Context, Effect, Waker, WindowState};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, mpsc};

thread_local! {
    /// The work that waits, while a test holds work. `None`: it runs inline.
    static HELD_WORK: RefCell<Option<VecDeque<Job<Message>>>> = const { RefCell::new(None) };
    static QUESTION_ANSWER: Cell<Choice> = const { Cell::new(None) };
}

/// Native questions other than the credit question are answered with
/// `choice` from now on, on this thread. Without a call they are closed
/// with no button.
pub(crate) fn answer_question(choice: Choice) {
    QUESTION_ANSWER.with(|answer| answer.set(choice));
}

/// Work is held while this lives ([`hold_work`]). Work that still waits when
/// it goes is dropped, as it is when the app quits.
#[must_use = "work is held only while this lives"]
pub(crate) struct HeldWork(());

impl HeldWork {
    /// How many pieces of work wait.
    pub(crate) fn len(&self) -> usize {
        held_work()
    }
}

/// How many pieces of work wait ([`hold_work`]).
pub(crate) fn held_work() -> usize {
    HELD_WORK.with(|held| held.borrow().as_ref().map_or(0, VecDeque::len))
}

impl Drop for HeldWork {
    fn drop(&mut self) {
        // Out of the cell first: what a job owns may start more work.
        let held = HELD_WORK.with(RefCell::take);
        drop(held);
    }
}

/// Work that starts on this thread waits while the answer lives, until
/// [`App::run_held_work`] or `Ui::run_held_work` runs it. So a test can edit
/// while a load, a save, or a check is under way. Each kind of driver here
/// holds it: [`App::send`], and the `Ui` harness.
pub(crate) fn hold_work() -> HeldWork {
    HELD_WORK.with(|held| *held.borrow_mut() = Some(VecDeque::new()));
    HeldWork(())
}

/// Keeps `job` for later when work is held, and gives it back when not.
pub(crate) fn hold(job: Job<Message>) -> Option<Job<Message>> {
    HELD_WORK.with(|held| match held.borrow_mut().as_mut() {
        Some(held) => {
            held.push_back(job);
            None
        }
        None => Some(job),
    })
}

/// Takes the work at `index` of what waits, the oldest first. A later index
/// is work that ends before an earlier one.
pub(crate) fn take_held(index: usize) -> Option<Job<Message>> {
    HELD_WORK.with(|held| held.borrow_mut().as_mut()?.remove(index))
}

/// The fake answer to a file dialog: from `files::fake`.
pub(crate) fn file_answer(request: &kudelma_ui::effect::FileRequest) -> Option<std::path::PathBuf> {
    match request.action {
        FileAction::Open => files_fake::open_answer(),
        FileAction::Save => files_fake::save_answer(),
    }
}

/// The fake answer to a native question: the credit question, known by its
/// first button, from `files::fake`, and any other from [`answer_question`].
pub(crate) fn question_answer(question: &kudelma_ui::effect::Question) -> Choice {
    if question.buttons.first().map(String::as_str) == Some(crate::files::ADD_MY_NAME) {
        files_fake::add_author_choice()
    } else {
        QUESTION_ANSWER.with(Cell::get)
    }
}

/// Answers a dialog `effect` from the fakes, sending its reply's message
/// through `waker` ([`file_answer`], [`question_answer`]). Gives back any
/// effect that is not a dialog.
pub(crate) fn answer(effect: Effect<Message>, waker: &Waker<Message>) -> Option<Effect<Message>> {
    match effect {
        Effect::FileDialog { request, reply } => {
            waker.send(reply.give(file_answer(&request)));
            None
        }
        Effect::Ask { question, reply } => {
            waker.send(reply.give(question_answer(&question)));
            None
        }
        other => Some(other),
    }
}

impl App {
    /// Applies `message` as one turn of the runtime would, then the turns
    /// its answers make, until none is left.
    ///
    /// - A file dialog is answered from `files::fake`, and the credit
    ///   question too; any other question from [`answer_question`].
    /// - Work runs inline, to its end, and its messages follow in order,
    ///   unless it is held ([`hold_work`]).
    /// - Every other effect is returned, unrun, for the test to read.
    /// - Each message is one update, and the messages its effects post
    ///   follow, as the runtime runs them.
    /// - There is no window: an update reads no canvas and no focused
    ///   field from it (`window_now.rs`). The `Ui` harness has both.
    pub(crate) fn send(&mut self, message: Message) -> Effects<Message> {
        self.send_scaled(message, 1.0)
    }

    /// As [`App::send`], in a window at the scale factor `scale`.
    pub(crate) fn send_scaled(&mut self, message: Message, scale: f32) -> Effects<Message> {
        let (sender, queue) = mpsc::channel();
        let waker = Waker::new(sender, Arc::new(|| {}));
        let window = WindowState {
            scale,
            ..WindowState::new(kudelma_ui_core::Size::new(crate::WINDOW.width, crate::WINDOW.height))
        };
        let mut unrun = Effects::none();
        let mut pending = VecDeque::from([message]);
        while let Some(message) = pending.pop_front() {
            // No window here: the app's own copy stands in for the
            // runtime's record of focus, as `FocusMoved` keeps it.
            let cx = Context::new(Instant::now(), &waker, self.focus.clone(), window);
            let effects = self.update(message, &cx);
            for effect in effects {
                match answer(effect, &waker) {
                    Some(Effect::Work(job)) => {
                        if let Some(job) = hold(job) {
                            job.run(&waker);
                        }
                    }
                    // As the runtime does: after what was sent so far.
                    Some(Effect::NextTurn(messages)) => {
                        pending.extend(queue.try_iter());
                        pending.extend(messages);
                    }
                    Some(other) => unrun.push(other),
                    None => {}
                }
            }
            pending.extend(queue.try_iter());
        }
        unrun
    }

    /// Runs the held work at `index` to its end, and applies what it sends
    /// ([`hold_work`]). False when none waits there.
    pub(crate) fn run_held_work(&mut self, index: usize) -> bool {
        let Some(job) = take_held(index) else {
            return false;
        };
        let (sender, queue) = mpsc::channel();
        job.run(&Waker::new(sender, Arc::new(|| {})));
        for message in queue.try_iter() {
            let _ = self.send(message);
        }
        true
    }

    /// Answers the latest clipboard write with `written`, as a driver's
    /// clipboard would on a later turn (`clipboard_write.rs`).
    pub(crate) fn answer_write(&mut self, written: kudelma_ui::ClipboardWritten) {
        let request = self.latest_write();
        let _ = self.send(Message::ClipboardWritten { request, written });
    }

    /// The messages posted outside an update, for the `Ui` harness to
    /// deliver as the next turn would.
    pub(crate) fn take_posted(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.posted)
    }

    /// Answers the crash recovery question with `prompt`, through the turns
    /// the app takes: the question as an effect, then its answer.
    pub(crate) fn answer_recovery_with(&mut self, prompt: &mut dyn recovery::Prompt) {
        let Some(offer) = &self.recovery_offer else {
            return;
        };
        let button = match prompt.ask(&offer.orphan) {
            recovery::Choice::Restore => Some(0),
            recovery::Choice::Discard => Some(1),
            recovery::Choice::NotNow => Some(2),
        };
        answer_question(button);
        self.send(Message::AskRecovery);
    }
}
