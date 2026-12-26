//! What the app needs to know about each [`Message`] before it runs it:
//! whether it can change the patch, whether a player asked for it, and what
//! the frame meter counts it as (#1097).
//!
//! One `match` with no wildcard gives all three, so a new variant does not
//! build until someone classifies it, and the three answers cannot drift
//! apart. *Why:* a list with a wildcard lets a new message through with no
//! answer, as when a device poll kept autosave awake four times a second
//! while audio was lost. Whether a message runs while a
//! question is open is [`Message::allowed_during_question`], which has no
//! wildcard either.

use crate::{FileAction, Message, audio_watch, inspector};
use kudelma_canvas::stats::FrameCause;

/// The answers for one message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Class {
    /// True for a message that never changes the patch: live readings,
    /// timers, frames, and news that only reaches the status line. Every
    /// other message may, so autosave looks again after it. Telling them
    /// apart lets the autosave timer stop in an idle app (#90).
    pub(crate) keeps_patch: bool,
    /// True for what no player asked for: a check on a clock, or news from
    /// the engine, a device, or another thread. A problem it finds again is
    /// no new message (ui-layer.md, section 7, rule 33).
    pub(crate) background: bool,
    /// What the frame meter counts a frame this message asks for as
    /// (frame-meter.md, Causes).
    pub(crate) frame: FrameCause,
}

/// A message that may change the patch, from the player or for them.
const EDIT: Class = Class {
    keeps_patch: false,
    background: false,
    frame: FrameCause::Other,
};
/// A player's input on the canvas, a tile, or the keys: it may change the
/// patch.
const INPUT: Class = Class {
    frame: FrameCause::Input,
    ..EDIT
};
/// The control channel's call or its frame: it may change the patch.
const CONTROL: Class = Class {
    frame: FrameCause::Control,
    ..EDIT
};
/// A message from the player's side that changes no patch: a status line,
/// the window, or work the player already decided on.
const QUIET: Class = Class {
    keeps_patch: true,
    ..EDIT
};
/// News no player asked for that changes no patch.
const NEWS: Class = Class {
    keeps_patch: true,
    background: true,
    frame: FrameCause::Other,
};
/// A timer's check, or a reading from the engine or a device, of `frame`.
const fn reading(frame: FrameCause) -> Class {
    Class { frame, ..NEWS }
}

impl Message {
    /// What the app needs to know about this message (module docs).
    ///
    /// No wildcard arm, on purpose: it is the compile-time guard of #1097.
    /// A new variant does not build until it is placed here, so no answer
    /// can be forgotten in one place and given in another.
    pub(crate) fn class(&self) -> Class {
        match self {
            // Open recent's submenu changes no patch; only a row chosen
            // opens one, an edit below.
            Self::Recent(message) if message.keeps_patch() => QUIET,
            // Timers (`timers.rs`). Each is a check on a clock. A poll for
            // a lost device or a pickup mark's check changes no patch, so
            // an app with no device still goes idle (#1097).
            Self::Tick => reading(FrameCause::Tick),
            Self::LiveFrame | Self::ChoiceWords => reading(FrameCause::Live),
            Self::Frame(_) => reading(FrameCause::Forced),
            Self::AudioPoll => reading(FrameCause::Audio),
            Self::Autosave | Self::MidiPoll | Self::MidiGhosts => NEWS,
            // Icons view's map, worked out on another thread.
            Self::IconMap { .. } => NEWS,
            // The player dropped the files it collects, and opening them
            // may change the patch.
            Self::DropsDone => EDIT,

            // Readings from the engine and the devices.
            Self::Meters(_) | Self::Telemetry(_) => reading(FrameCause::Meters),
            Self::Lights(_) => reading(FrameCause::Lights),
            Self::InputAudio(_) | Self::Audio(audio_watch::Event::Stats { .. }) => reading(FrameCause::Audio),
            // Other news from the audio watcher, such as a device lost,
            // is counted as able to change the patch, as before #1097.
            Self::Audio(_) => Class {
                keeps_patch: false,
                ..reading(FrameCause::Audio)
            },
            // MIDI that arrived can move a mapped parameter.
            Self::Midi => Class {
                keeps_patch: false,
                ..NEWS
            },
            Self::RetryCommit(_) | Self::Graphics(_) => NEWS,

            // The control channel.
            Self::ControlReply => Class {
                keeps_patch: true,
                ..CONTROL
            },
            Self::Control(_) | Self::ControlFrame(_) | Self::Located { .. } | Self::Captured { .. } => CONTROL,

            // The player's input.
            Self::Canvas(_)
            | Self::Pane(_)
            | Self::Larger(_)
            | Self::CloseLarger
            | Self::OpenLarger { .. }
            | Self::LargerWidget
            | Self::LargerLane(_)
            | Self::RowDrag(..)
            | Self::Key(_)
            | Self::File(FileAction::Close) => INPUT,
            Self::WindowRescaled => Class {
                keeps_patch: true,
                ..INPUT
            },

            // The window starts its watchers, or a measurement ends.
            Self::StartWatching | Self::BenchDone => Class {
                frame: FrameCause::Lifecycle,
                ..QUIET
            },

            // The player's side, with no change to the patch: a label
            // still being typed, the status line, the
            // window's look, and work already decided on (a recovery
            // offer, an audio check, a save, a Quit).
            Self::Inspector(inspector::Message::UnknownLabelDraft { .. })
            | Self::Inspector(inspector::Message::TextDraft { .. })
            | Self::AskRecovery
            | Self::AudioChecked(_)
            | Self::AudioLooked(..)
            | Self::AudioCheckLimit(_)
            | Self::AudioMade(..)
            | Self::QuitLimit
            | Self::SystemMotion
            | Self::SystemContrast
            | Self::ToolbarMeasured(_)
            | Self::FieldPasteRefused
            | Self::FieldCopyRefused => QUIET,

            // Focus leaving a field commits its draft (a value, the MIDI
            // range, a tag, the authors), so a focus move may change the
            // patch (#900), and autosave looks again by this class alone.
            Self::FocusMoved(_) => EDIT,

            // Everything else may change the patch.
            Self::File(_)
            | Self::Inspector(_)
            | Self::DismissError(_)
            | Self::TogglePane
            | Self::ToggleSidebar
            | Self::EnterPane { .. }
            | Self::LeavePane
            | Self::PaneMenu(_)
            | Self::PanelEdit(_)
            | Self::OpenBrowser
            | Self::CablePort { .. }
            | Self::ShowHelp
            | Self::ShowShortcuts
            | Self::ShowModuleHelp(_)
            | Self::ResetClip(_)
            | Self::GridReset { .. }
            | Self::GridRemoveStep { .. }
            | Self::GridSetValue { .. }
            | Self::CrossingMenu { .. }
            | Self::ResetCounts(_)
            | Self::CloseHelp
            | Self::HelpExample
            | Self::HelpLink(_)
            | Self::CloseTileMenu
            | Self::OpenLevel(_)
            | Self::OpenTile(_)
            | Self::MakeSubPatch(_)
            | Self::DissolveSubPatch(_)
            | Self::SaveToLibrary(_)
            | Self::SaveSelectionToLibrary(_)
            | Self::Unlink(_)
            | Self::MakeSlot { .. }
            | Self::SwapSlot { .. }
            | Self::DissolveSlot(_)
            | Self::Mode(_)
            | Self::Browser(_)
            | Self::ProbeMenu(_)
            | Self::AddProbe { .. }
            | Self::HoldNote
            | Self::Panic
            | Self::Measure(_)
            | Self::SendGrid
            | Self::Animate(_)
            | Self::Learn(_)
            | Self::Modulation(_)
            | Self::Undo
            | Self::Redo
            | Self::ClipboardWritten { .. }
            | Self::ToolbarFocus(_)
            | Self::MenuTab { .. }
            | Self::FocusCanvasPart(_)
            | Self::InputKind { .. }
            | Self::MenuMove { .. }
            | Self::FocusStep { .. }
            | Self::WindowUnfocused
            | Self::PressedOutside { .. }
            | Self::CanvasKey(_)
            | Self::EnterFields { .. }
            | Self::SliderReleased
            | Self::Matrix(_)
            | Self::Preferences(_)
            | Self::OutlineRow(_)
            | Self::JumpChoice(_)
            | Self::OutlineKey { .. }
            | Self::DismissJump
            | Self::PatchInfo(_)
            | Self::Licence(_)
            | Self::Patches(_)
            | Self::Question(_)
            | Self::OpenRecent
            | Self::BarMenu(_)
            | Self::Recent(_)
            | Self::FileDropped(_)
            | Self::ReadingDone
            | Self::Pasted { .. }
            | Self::A11y(_)
            | Self::Dialog(_)
            | Self::AudioData(_)
            | Self::Tuning(_) => EDIT,
        }
    }

    /// True for the messages that never change the patch ([`Class::keeps_patch`]).
    pub(crate) fn keeps_patch(&self) -> bool {
        self.class().keeps_patch
    }

    /// True for what no player asked for ([`Class::background`]).
    pub(crate) fn is_background(&self) -> bool {
        self.class().background
    }
}

#[cfg(test)]
mod tests;
