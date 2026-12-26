//! The hint of a held shortcut key (panels.md, Expose by drag, How a player
//! finds it). While the Panel pane is open and the key has been held for
//! half a second, the canvas reports what a drag with the key would take
//! from under the pointer. The app turns that into the grab pointer and the
//! status line. The canvas asks the same question as a press with the key,
//! so the hint never promises a drag that would not start.

use super::{CanvasEvent, CanvasInput, CanvasModel, Interaction, Reaction};
use crate::HoverTarget;
use kudelma_ui_core::Modifiers;
use std::time::{Duration, Instant};

/// How long the shortcut key is held before the hint shows. A key pressed
/// for a shortcut, such as Cmd+Z, is let go well before it.
pub const HINT_DELAY: Duration = Duration::from_millis(500);

/// The held shortcut key and the hint it shows.
#[derive(Debug, Default)]
pub(super) struct HintState {
    /// When the key, held now, has been held for [`HINT_DELAY`]. `None`
    /// while it is not held.
    held_until: Option<Instant>,
    /// True once that time has come.
    ready: bool,
    /// What was last reported, so a change is reported once.
    reported: Option<(u32, Vec<usize>)>,
}

impl HintState {
    /// When the canvas must wake to show the hint: the end of the wait,
    /// while the key is held and the wait has not ended.
    pub(super) fn due(&self) -> Option<Instant> {
        self.held_until.filter(|_| !self.ready)
    }

    /// Notes the keys held at `now`. A shortcut key that starts to be held
    /// starts the wait, and one that is let go ends it.
    fn keys(&mut self, modifiers: Modifiers, was: Modifiers, now: Instant) {
        match (was.shortcut(), modifiers.shortcut()) {
            (false, true) => {
                self.held_until = Some(now + HINT_DELAY);
                self.ready = false;
            }
            (_, false) => self.release(),
            (true, true) => {}
        }
    }

    /// Forgets the held key, as when it is let go or the window loses
    /// focus, after which no key-up comes.
    pub(super) fn release(&mut self) {
        self.held_until = None;
        self.ready = false;
    }
}

impl CanvasInput {
    /// Notes the keys held now, at `now`: the modifiers the canvas reads,
    /// and the wait for the hint.
    pub(super) fn set_modifiers(&mut self, modifiers: Modifiers, now: Instant) {
        let was = std::mem::replace(&mut self.modifiers, modifiers);
        self.expose_hint.keys(modifiers, was, now);
    }
}

impl CanvasModel<'_> {
    /// The hover text's last line for `target`: the expose tip, while the
    /// pane is open, on a control that a drag with the key takes and that
    /// [`CanvasModel::expose_check`] says it would expose. A face away from
    /// its handles, such as a spectrum, takes no such drag, so it has none.
    pub fn expose_tip_for(&self, target: HoverTarget) -> Option<&str> {
        let tip = self.expose_tip?;
        if self.is_panel() {
            return None;
        }
        let (module, widgets) = match target {
            HoverTarget::Handle(module, widget, handle) => (module, self.handle_twins(module, widget, handle)),
            HoverTarget::Control(module, widget) | HoverTarget::Second(module, widget) => (
                module,
                self.key_drags(module, widget).then_some(widget).into_iter().collect(),
            ),
            HoverTarget::Port(_)
            | HoverTarget::Title(_)
            | HoverTarget::Grip(_)
            | HoverTarget::Lane(..)
            | HoverTarget::Cell(..)
            | HoverTarget::Thumb(..)
            | HoverTarget::AddStep(..) => {
                return None;
            }
        };
        let exposes = (self.expose_check.as_ref()).is_none_or(|check| check(module, &widgets));
        (!widgets.is_empty() && exposes).then_some(tip)
    }

    /// Reports the hint when it changed: what a drag with the held key
    /// would take from under the pointer, once the key has been held for
    /// [`HINT_DELAY`] while the pane is open. Nothing while a gesture goes
    /// on, a pop-up has the keys, or the pointer is over nothing that such
    /// a drag takes.
    pub(super) fn sync_expose_hint(&self, state: &mut CanvasInput, now: Instant, out: &mut Reaction) {
        let hint = &mut state.expose_hint;
        if hint.held_until.is_some_and(|until| now >= until) {
            hint.ready = true;
        }
        let shows = hint.ready
            && self.expose_tip.is_some()
            && self.focus_policy.interactive
            && !state.focus.has_overlay()
            && matches!(state.interaction, Interaction::Idle);
        let target = shows
            .then(|| {
                let (hit, world) = (state.hover.as_ref()?, state.cursor?);
                self.expose_target(state, hit, world)
            })
            .flatten();
        if state.expose_hint.reported != target {
            state.expose_hint.reported.clone_from(&target);
            out.emit(CanvasEvent::ExposeHint(target));
        }
    }
}
