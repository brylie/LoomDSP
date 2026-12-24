//! Panic in the app (`docs/design/panic.md`): the key, the toolbar button,
//! and the MIDI trigger in Preferences. The engine does the work
//! ([`kudelma_core::Controller::panic`]). Panic is not an edit: it makes no
//! undo step and does not mark the patch changed.

use crate::preferences::PanicPref;
use crate::{App, Message};
use kudelma_ui_core::{Event, Key, KeyEvent, Modifiers};

/// Cmd+. on macOS and Ctrl+. elsewhere runs panic. It is read from every
/// key event, taken by a widget or not, so it works with a text field
/// focused, with a window open, and during a drag (panic.md, How to run
/// it). A held key does not repeat it.
pub fn key(event: &Event, _used: bool) -> Option<Message> {
    let Event::Key(KeyEvent::Pressed {
        key, modifiers, repeat, ..
    }) = event
    else {
        return None;
    };
    (is_panic_key(key, *modifiers) && !repeat).then_some(Message::Panic)
}

/// True for the panic shortcut: `.` with the platform's shortcut key. The
/// `.` is the character the layout gives the key with no modifier, so on a
/// layout that types `.` only with Shift (French AZERTY), the key is not
/// reachable; the toolbar's Panic button and the MIDI trigger still are.
pub fn is_panic_key(key: &Key, modifiers: Modifiers) -> bool {
    *key == Key::Character('.') && modifiers.shortcut()
}

impl App {
    /// Runs panic: the engine fades out, releases every note, resets every
    /// module, and fades back in. The Hold note button lets go too, since
    /// its note is released, and so does every latched key.
    pub(crate) fn panic(&mut self) {
        // A latched key lets go, so its note does not start again after
        // the reset (panel-widgets.md, Keys).
        self.unlatch_every_key();
        self.session.controller.panic();
        self.session.engine.holding = false;
        // A panic resets every module, Divide's counts with them, so a kept
        // reset no longer says where the counting starts (#947 fixes, item
        // 10).
        self.session.count_resets.clear();
        self.alerts
            .say("Panic: every note released and every module reset.".to_string());
    }

    /// Sends the saved panic trigger to the engine. Called for every new
    /// engine, because the trigger belongs to the rig, not to one engine.
    pub(crate) fn send_panic_trigger(&mut self) {
        let trigger = self.rig.store.saved().panic.map(PanicPref::trigger);
        if let Err(e) = self.session.controller.set_panic_trigger(trigger) {
            self.alerts.warn(format!("Panic: {e}"));
        }
    }

    /// Starts or stops learning the panic trigger: the next control change
    /// or note on after this becomes the trigger.
    pub(crate) fn learn_panic(&mut self) {
        if self.rig.midi.panic_learn.is_some() {
            self.rig.midi.panic_learn = None;
            self.alerts.say("Panic: learn cancelled.".to_string());
            return;
        }
        let cc = self.session.controller.last_control_change().map(|seen| seen.serial);
        let note = self.session.controller.last_note_on().map(|seen| seen.serial);
        self.rig.midi.panic_learn = Some(cc.max(note).unwrap_or(0));
        self.alerts
            .say("Panic: move a control or press a pad to set the trigger.".to_string());
    }

    /// Takes the first control change or note on that arrived since learn
    /// started as the panic trigger. Returns true if it set one.
    pub(crate) fn panic_midi_arrived(&mut self) -> bool {
        let Some(since) = self.rig.midi.panic_learn else {
            return false;
        };
        let cc = self
            .session
            .controller
            .last_control_change()
            .filter(|seen| seen.serial > since)
            .map(|seen| {
                (
                    seen.serial,
                    PanicPref::Cc(seen.control.channel, seen.control.controller),
                )
            });
        let note = self
            .session
            .controller
            .last_note_on()
            .filter(|seen| seen.serial > since)
            .map(|seen| (seen.serial, PanicPref::Note(seen.channel, seen.note)));
        // Between two checks both can arrive: the later one is the one the
        // player meant last, but either is a fair pick. Take the later.
        let Some((_, learned)) = cc.into_iter().chain(note).max_by_key(|(serial, _)| *serial) else {
            return false;
        };
        self.rig.midi.panic_learn = None;
        self.set_panic_pref(Some(learned));
        self.alerts.say(format!("Panic: {}.", learned.trigger()));
        true
    }

    /// Saves the panic trigger and sends it to the engine. `None` clears it.
    pub(crate) fn set_panic_pref(&mut self, panic: Option<PanicPref>) {
        if panic.is_none() {
            self.rig.midi.panic_learn = None;
        }
        let mut preferences = self.rig.store.saved().clone();
        preferences.panic = panic;
        if let Some(error) = self.rig.store.save(preferences).err() {
            self.alerts.warn(error);
        }
        self.send_panic_trigger();
    }

    /// What the Preferences window shows for the trigger.
    pub(crate) fn panic_line(&self) -> String {
        if self.rig.midi.panic_learn.is_some() {
            return "Waiting for MIDI...".to_string();
        }
        match self.rig.store.saved().panic {
            Some(panic) => panic.trigger().to_string(),
            None => "None".to_string(),
        }
    }
}

#[cfg(test)]
mod tests;
