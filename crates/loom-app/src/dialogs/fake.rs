//! The test driver for direct calls: [`App::send`] runs one message
//! through `update` as the runtime would, with dialogs answered from the
//! fakes and background work run inline (ui-layer.md, section 2, rules 3
//! and 4).

use super::*;
use crate::files::fake as files_fake;
use loom_ui::effect::FileAction;
use loom_ui::{Context, Effect, Waker, WindowState};
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::{Arc, mpsc};

thread_local! {
    static QUESTION_ANSWER: Cell<Choice> = const { Cell::new(None) };
}

/// Native questions other than the credit question are answered with
/// `choice` from now on, on this thread. Without a call they are closed
/// with no button.
pub(crate) fn answer_question(choice: Choice) {
    QUESTION_ANSWER.with(|answer| answer.set(choice));
}

/// The fake answer to a file dialog: from `files::fake`.
pub(crate) fn file_answer(request: &loom_ui::effect::FileRequest) -> Option<std::path::PathBuf> {
    match request.action {
        FileAction::Open => files_fake::open_answer(),
        FileAction::Save => files_fake::save_answer(),
    }
}

/// The fake answer to a native question: the credit question, known by its
/// first button, from `files::fake`, and any other from [`answer_question`].
pub(crate) fn question_answer(question: &loom_ui::effect::Question) -> Choice {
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
    /// - Work runs inline, to its end, and its messages follow in order.
    /// - Every other effect is returned, unrun, for the test to read.
    /// - Each message is one update, and the messages its effects post
    ///   follow, as the runtime runs them.
    /// - There is no window: an update reads no canvas and no focused
    ///   field from it (`window_now.rs`). The `Ui` harness has both.
    pub(crate) fn send(&mut self, message: Message) -> Effects<Message> {
        self.send_scaled(message, 1.0)
    }

    /// Sends lights' readings as the light watcher of the engine open now
    /// sends them: stamped with its generation.
    pub(crate) fn send_lights(&mut self, readings: Vec<(crate::lights::Light, f32)>) -> Effects<Message> {
        self.send(Message::Lights(self.generation, readings))
    }

    /// Sends a telemetry update as the engine open now's watcher does.
    pub(crate) fn send_telemetry(&mut self, update: crate::monitor::Update) -> Effects<Message> {
        self.send(Message::Telemetry(self.generation, update))
    }

    /// Sends an audio watcher event as the engine open now's watcher does.
    pub(crate) fn send_audio(&mut self, event: crate::audio_watch::Event) -> Effects<Message> {
        self.send(Message::Audio(self.generation, event))
    }

    /// Sends an audio input watcher event as the engine open now's watcher
    /// does.
    pub(crate) fn send_input_audio(&mut self, event: crate::input_watch::Event) -> Effects<Message> {
        self.send(Message::InputAudio(self.generation, event))
    }

    /// As [`App::send`], in a window at the scale factor `scale`.
    pub(crate) fn send_scaled(&mut self, message: Message, scale: f32) -> Effects<Message> {
        let (sender, queue) = mpsc::channel();
        let waker = Waker::new(sender, Arc::new(|| {}));
        let window = WindowState {
            scale,
            ..WindowState::new(loom_ui_core::Size::new(crate::WINDOW.width, crate::WINDOW.height))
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
                    Some(Effect::Work(job)) => job.run(&waker),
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
