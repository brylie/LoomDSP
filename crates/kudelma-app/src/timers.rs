//! The app's timers and frames as deadlines (ui-layer.md, section 2,
//! rule 8).
//!
//! Each [`Timer`] runs while a condition on the app's state holds.
//! [`Timers`] keeps the time each one is next due. After every update,
//! [`App::sync_timers`] starts the timers whose condition now holds, a
//! period from now, and stops the rest; the message a timer sends moves it
//! on by one period from when it was due (a fixed rate, so a late tick
//! does not shift the ones after it). `App::next_deadline` gives the runtime the earliest,
//! and the shell wakes the loop then.
//!
//! The frames that run work in `update` (`Frame` while measuring,
//! `LiveFrame` while modulation plays) are deadlines at display rate,
//! decided on 2026-11-14. Their period is the display's frame, as the
//! runtime gives it in `Context::window` (`WindowState::frame`): the
//! `winit` shell reads it from the monitor, and a driver that cannot keeps
//! 16 ms. [`App::update`] hands it to [`Timers`] before anything reads it.

use crate::{App, Message, devices, learn, recovery};
use std::time::{Duration, Instant};

/// Each check the app runs on a clock, and the message it sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Timer {
    /// A frame while `--measure` runs: the frame meter, live values,
    /// garbage, and dropouts.
    Frame,
    /// A frame while modulation plays, so live values follow it.
    LiveFrame,
    /// While recording: notices a write error, collects garbage, and ends
    /// finished crossfades.
    Tick,
    /// While a crash recovery copy may be due.
    Autosave,
    /// The MIDI input list, for a test host, which no thread reads.
    MidiPoll,
    /// While no device plays, or while audio input is wanted and missing.
    AudioPoll,
    /// While MIDI learn shows a ghost mark.
    MidiGhosts,
    /// While dropped files are being collected.
    DropsDone,
    /// While modulation moves a choice whose icon shows in icons view, so
    /// the icon's words follow it.
    ChoiceWords,
}

impl Timer {
    /// Every timer, in the order [`Timers`] keeps them.
    pub(crate) const ALL: [Self; 9] = [
        Self::Frame,
        Self::LiveFrame,
        Self::Tick,
        Self::Autosave,
        Self::MidiPoll,
        Self::AudioPoll,
        Self::MidiGhosts,
        Self::DropsDone,
        Self::ChoiceWords,
    ];

    /// How long from one message to the next, on a display whose frame
    /// lasts `frame`.
    pub(crate) fn period(self, frame: Duration) -> Duration {
        match self {
            Self::Frame | Self::LiveFrame => frame,
            Self::Tick => Duration::from_millis(500),
            Self::Autosave => recovery::TICK,
            Self::MidiPoll => devices::MIDI_POLL,
            Self::AudioPoll => Duration::from_millis(250),
            Self::MidiGhosts => learn::GHOST_CHECK,
            Self::DropsDone => Duration::from_millis(100),
            Self::ChoiceWords => crate::motion::STEP,
        }
    }

    /// The message it sends, due at `at`. A frame carries that time, the
    /// moment the frame was due, for the frame meter.
    pub(crate) fn message(self, at: Instant) -> Message {
        match self {
            Self::Frame => Message::Frame(at),
            Self::LiveFrame => Message::LiveFrame,
            Self::Tick => Message::Tick,
            Self::Autosave => Message::Autosave,
            Self::MidiPoll => Message::MidiPoll,
            Self::AudioPoll => Message::AudioPoll,
            Self::MidiGhosts => Message::MidiGhosts,
            Self::DropsDone => Message::DropsDone,
            Self::ChoiceWords => Message::ChoiceWords,
        }
    }

    /// The timer that sends `message`, if one does.
    pub(crate) fn of(message: &Message) -> Option<Self> {
        Some(match message {
            Message::Frame(_) => Self::Frame,
            Message::LiveFrame => Self::LiveFrame,
            Message::Tick => Self::Tick,
            Message::Autosave => Self::Autosave,
            Message::MidiPoll => Self::MidiPoll,
            Message::AudioPoll => Self::AudioPoll,
            Message::MidiGhosts => Self::MidiGhosts,
            Message::DropsDone => Self::DropsDone,
            Message::ChoiceWords => Self::ChoiceWords,
            // No wildcard, on purpose: a new message says it has no timer
            // (#1097).
            Message::A11y(_)
            | Message::AddProbe { .. }
            | Message::Animate(_)
            | Message::AskRecovery
            | Message::Audio(_)
            | Message::AudioCheckLimit(_)
            | Message::AudioChecked(_)
            | Message::AudioData(_)
            | Message::AudioLooked(..)
            | Message::AudioMade(..)
            | Message::BenchDone
            | Message::Browser(_)
            | Message::CablePort { .. }
            | Message::Canvas(_)
            | Message::CanvasKey(_)
            | Message::Captured { .. }
            | Message::ClipboardWritten { .. }
            | Message::CloseHelp
            | Message::CloseTileMenu
            | Message::Control(_)
            | Message::ControlFrame(_)
            | Message::ControlReply
            | Message::Dialog(_)
            | Message::DismissError(_)
            | Message::DismissJump
            | Message::DissolveSlot(_)
            | Message::DissolveSubPatch(_)
            | Message::EnterFields { .. }
            | Message::EnterPane { .. }
            | Message::FieldCopyRefused
            | Message::FieldPasteRefused
            | Message::File(_)
            | Message::FileDropped(_)
            | Message::FocusCanvasPart(_)
            | Message::FocusMoved(_)
            | Message::FocusStep { .. }
            | Message::Graphics(_)
            | Message::GridReset { .. }
            | Message::GridRemoveStep { .. }
            | Message::GridSetValue { .. }
            | Message::CrossingMenu { .. }
            | Message::HelpExample
            | Message::HelpLink(_)
            | Message::HoldNote
            | Message::InputAudio(_)
            | Message::InputKind { .. }
            | Message::Inspector(_)
            | Message::JumpChoice(_)
            | Message::Key(_)
            | Message::Learn(_)
            | Message::LeavePane
            | Message::Licence(_)
            | Message::Lights(_)
            | Message::Located { .. }
            | Message::MakeSlot { .. }
            | Message::MakeSubPatch(_)
            | Message::Matrix(_)
            | Message::Measure(_)
            | Message::MenuMove { .. }
            | Message::MenuTab { .. }
            | Message::Meters(_)
            | Message::Midi
            | Message::Mode(_)
            | Message::Modulation(_)
            | Message::OpenBrowser
            | Message::OpenLevel(_)
            | Message::OpenRecent
            | Message::BarMenu(_)
            | Message::OpenTile(_)
            | Message::OutlineKey { .. }
            | Message::OutlineRow(_)
            | Message::Pane(_)
            | Message::Larger(_)
            | Message::CloseLarger
            | Message::OpenLarger { .. }
            | Message::LargerWidget
            | Message::LargerLane(_)
            | Message::PaneMenu(_)
            | Message::PanelEdit(_)
            | Message::Panic
            | Message::Pasted { .. }
            | Message::PatchInfo(_)
            | Message::Patches(_)
            | Message::IconMap { .. }
            | Message::Preferences(_)
            | Message::PressedOutside { .. }
            | Message::ProbeMenu(_)
            | Message::Question(_)
            | Message::QuitLimit
            | Message::ReadingDone
            | Message::Recent(_)
            | Message::Redo
            | Message::ResetClip(_)
            | Message::ResetCounts(_)
            | Message::RetryCommit(_)
            | Message::RowDrag(..)
            | Message::SaveSelectionToLibrary(_)
            | Message::SaveToLibrary(_)
            | Message::SendGrid
            | Message::ShowHelp
            | Message::ShowModuleHelp(_)
            | Message::ShowShortcuts
            | Message::SliderReleased
            | Message::StartWatching
            | Message::SwapSlot { .. }
            | Message::SystemMotion
            | Message::SystemContrast
            | Message::Telemetry(_)
            | Message::TogglePane
            | Message::ToggleSidebar
            | Message::ToolbarFocus(_)
            | Message::ToolbarMeasured(_)
            | Message::Tuning(_)
            | Message::Undo
            | Message::Unlink(_)
            | Message::WindowRescaled
            | Message::WindowUnfocused => return None,
        })
    }

    /// Its place in [`Timers`].
    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|timer| *timer == self)
            .expect("every timer is listed")
    }
}

/// When each timer is next due, or `None` while it does not run, and how
/// long the display's frame lasts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Timers {
    /// When each timer is due, in the order of [`Timer::ALL`].
    due: [Option<Instant>; Timer::ALL.len()],
    /// The display's frame period, for the frames.
    frame: Duration,
}

impl Default for Timers {
    /// No timer runs, on a display whose rate is not known.
    fn default() -> Self {
        Self {
            due: [None; Timer::ALL.len()],
            frame: kudelma_ui::WindowState::FRAME,
        }
    }
}

impl Timers {
    /// Frames from now on last `frame`. A frame already due keeps its time,
    /// and the next one follows the new period.
    pub(crate) fn set_frame(&mut self, frame: Duration) {
        self.frame = frame;
    }

    /// Runs `timer` while `wanted`: a timer that starts is due a period
    /// after `now`, one that runs keeps its time, and one not wanted stops.
    pub(crate) fn keep(&mut self, timer: Timer, wanted: bool, now: Instant) {
        let period = timer.period(self.frame);
        let due = &mut self.due[timer.index()];
        *due = match (wanted, *due) {
            (false, _) => None,
            (true, Some(at)) => Some(at),
            (true, None) => Some(now + period),
        };
    }

    /// `timer`'s message was taken at `now`: it is due again a period
    /// after the time it was due, so the time a turn takes does not add up
    /// from one to the next, or at once when that has passed already. So
    /// frames run at display rate while they draw faster than that, and
    /// one after another while they draw slower, as the display's own
    /// frames did. The next `keep` stops it if it is no longer wanted.
    ///
    /// The live choices' words are held for a whole period, so theirs counts
    /// from `now`: after a late turn, the next would otherwise change a word
    /// that has just been set (zoom-to-icons.md, rule 20).
    pub(crate) fn taken(&mut self, timer: Timer, now: Instant) {
        let period = timer.period(self.frame);
        let due = &mut self.due[timer.index()];
        *due = due.map(|at| match timer {
            Timer::ChoiceWords => now + period,
            _ => (at + period).max(now),
        });
    }

    /// Starts `timer`'s period over: the turn's own `keep` makes it due a
    /// whole period after the turn, if it is still wanted.
    pub(crate) fn start_over(&mut self, timer: Timer) {
        self.due[timer.index()] = None;
    }

    /// When `timer` is next due.
    pub(crate) fn due(&self, timer: Timer) -> Option<Instant> {
        self.due[timer.index()]
    }

    /// The timer due first, and when. Two due at once go in the order of
    /// [`Timer::ALL`], and the second is due at once on the next turn.
    pub(crate) fn next(&self) -> Option<(Instant, Timer)> {
        Timer::ALL
            .iter()
            .filter_map(|&timer| Some((self.due(timer)?, timer)))
            .min_by_key(|(at, _)| *at)
    }
}

impl App {
    /// Starts and stops each timer by what the app's state says now.
    /// Nothing runs before
    /// the window opens ([`Message::StartWatching`]), so no timer sends a
    /// test a message it did not ask for.
    pub(crate) fn sync_timers(&mut self, now: Instant) {
        if !self.watching {
            self.timers = Timers {
                frame: self.timers.frame,
                ..Timers::default()
            };
            return;
        }
        let stream = &self.session.engine.stream;
        // A live dot moves only on a tile on screen (ui-layer.md, section 3,
        // rule 8); the audio input check rides on the same frame while a
        // port is open and its feedback warning is not shown yet.
        let input_check = !self.rig.input.feedback_warned() && self.rig.input.port().is_some();
        let shown = self.session.seen.controls();
        let modulating = (stream.is_playing()
            && self.session.controller.graph().assignments().any(|(_, a)| a.enabled)
            && (input_check
                || crate::scene::live_dots_in(
                    &self.session.controller,
                    &self.session.hierarchy,
                    crate::scene::LiveScope::of(shown.as_deref()),
                )
                || crate::scene::tempo_ramps_a_face(
                    &self.session.controller,
                    &self.session.hierarchy,
                    crate::scene::LiveScope::of(shown.as_deref()),
                )))
            // A live curve that settled and waits to go.
            || self.session.held_curves.waiting()
            // A tempo change the faces' cap held back, such as the MIDI
            // clock's last, with no ramp after it to draw it.
            || crate::scene::face_tempo_behind(
                &self.session.controller,
                &self.session.hierarchy,
                crate::scene::LiveScope::of(shown.as_deref()),
                self.session.face_tempo.now(),
            )
            // Sound or a slice that moves in a slice face, and tones that
            // ring in a stems face.
            || (stream.is_playing() && (self.a_slice_moves() || self.a_stem_moves()));
        // While audio plays, the audio watcher reports stalled callbacks.
        // Once a device is lost, reconnection is tried by polling four
        // times a second (device-changes.md, Audio device loss).
        let waiting_for_input = self.rig.input.port().is_none() && stream.is_playing() && self.input_wanted();
        let audio_poll = !stream.without_device() && (!stream.is_playing() || waiting_for_input);
        // MIDI inputs plugged in and out are found by polling four times a
        // second: the systems offer no portable callback (device-changes.md).
        // A real host's list is read by a watcher thread (`watching.rs`).
        let midi_poll = self.rig.midi.tracking_pending()
            || self.rig.midi.following_clock.is_some()
            || !self.rig.store.saved().midi.send_clock.is_empty()
            || (self.rig.midi.input.is_some() && !self.rig.flags.no_midi && self.rig.host.midi_lister().is_none());
        let wanted = [
            // Redraw every frame, so the counter measures real render cost.
            (Timer::Frame, self.measuring),
            // Live modulated values move every block. Without audio the
            // engine does not run, so nothing moves.
            (Timer::LiveFrame, !self.measuring && modulating),
            // Otherwise the window redraws only when something changes
            // (#90). A recording ticks to notice a write error, and while
            // audio plays a slot swap ticks until its fade is done, so the
            // leaving part is removed (sub-patches.md, How a swap
            // crossfades). With no stream the engine is idle and the fade
            // cannot end, so nothing ticks: the next edit finishes it, and
            // a stream that starts brings the tick back.
            (
                Timer::Tick,
                !self.measuring
                    && (self.rig.output.recorder.is_some()
                        || (stream.is_playing() && self.session.hierarchy.is_fading())),
            ),
            // Only while a copy may be due: once it matches the patch, an
            // idle app ticks no more (#90).
            (Timer::Autosave, self.run_files.autosave_due(&self.session.document)),
            (Timer::MidiPoll, midi_poll),
            (Timer::AudioPoll, audio_poll),
            // The rest run only while there is something to finish, so an
            // idle app stays idle.
            (Timer::MidiGhosts, !self.session.learn.ghosts().shown().is_empty()),
            (Timer::DropsDone, !self.drops.is_empty()),
            (Timer::ChoiceWords, stream.is_playing() && self.icon_choices_move()),
        ];
        for (timer, wanted) in wanted {
            self.timers.keep(timer, wanted, now);
        }
    }

    /// The next moment the app needs to wake: the crash recovery question
    /// (`dialogs.rs`), the first timer due, or another deadline from state,
    /// whichever comes first. A tie goes to the question, which is due at once.
    pub(crate) fn next_deadline(&self) -> Option<kudelma_ui::Deadline<Message>> {
        let timer = self.timers.next().map(|(at, timer)| kudelma_ui::Deadline {
            at,
            message: timer.message(at),
        });
        // A face's reading goes after its time (module-faces.md, Reading a
        // face's whole state): a deadline from state, not a timer.
        let reading = self.alerts.reading_deadline().map(|at| kudelma_ui::Deadline {
            at,
            message: Message::ReadingDone,
        });
        // A build is said once it has run a while (wavetables.md, Words).
        let build = self.build_deadline().map(|at| kudelma_ui::Deadline {
            at,
            message: Message::AudioData(crate::audio_data::Message::BuildDue),
        });
        // The first of those due at once wins.
        let due = [
            self.recovery_deadline(),
            timer,
            reading,
            build,
            self.check_deadline(),
            self.quit_deadline(),
            self.submenu_deadline(),
        ];
        due.into_iter().flatten().min_by_key(|deadline| deadline.at)
    }
}

#[cfg(test)]
mod tests;
