//! The pointer and the keys on a Keys widget (panel-widgets.md, Keys).
//!
//! A press holds one key and a drag moves the hold from key to key. The
//! widget is one Tab stop after the WAI-ARIA APG toolbar pattern: Left and
//! Right move a roving key, Up and Down change the octave, Space held plays
//! the roving key, Enter latches it, and Backspace or Delete release every
//! latched key. Escape is left free. The app owns what is held and latched;
//! the canvas only reports the gestures.

use super::panel_input::KeyPress;
use super::*;
use crate::scene::WidgetViewKind;

impl CanvasModel<'_> {
    /// The Keys widget and its key under a world point on tile `module`.
    pub(super) fn key_at(&self, module: u32, world: Point) -> Option<(usize, u8)> {
        let tile = self.scene.module(module)?;
        tile.panel.widgets.iter().enumerate().find_map(|(index, widget)| {
            if !matches!(widget.kind, WidgetViewKind::Keys) || widget.hidden || widget.inert {
                return None;
            }
            let rect = tile.widget_bounds(index)?;
            if !rect.contains(world) {
                return None;
            }
            let key = crate::keys::key_at(rect, world, self.style)?;
            Some((index, key as u8))
        })
    }

    /// A press on a key: it takes the focus there, and holds the key until
    /// the pointer is let go. Shift latches it instead. In learn mode a
    /// press does nothing: the keys cannot be learned.
    pub(super) fn press_key(
        &self,
        state: &mut CanvasInput,
        (module, widget, key): (u32, usize, u8),
        out: &mut Reaction,
    ) {
        self.select_for_edit(module, out);
        state.focus.set(module, widget, false);
        state.focus.set_piano_key(key);
        state.keys_last.insert((module, widget), key);
        if self.learn.is_some() {
            return;
        }
        if state.modifiers.shift {
            self.emit(out, CanvasEvent::KeyLatch { module, widget, key });
            return;
        }
        self.emit(out, CanvasEvent::KeyDown { module, widget, key });
        state.interaction = Interaction::Playing { module, widget, key };
        out.redraw();
    }

    /// The pointer moved while it holds a key: onto another key, the hold
    /// moves there. Off the keys, the last key stays held.
    pub(super) fn drag_key(&self, state: &mut CanvasInput, world: Point, out: &mut Reaction) {
        let Interaction::Playing { module, widget, key } = state.interaction else {
            return;
        };
        let next = self
            .key_at(module, world)
            .filter(|&(index, _)| index == widget)
            .map(|(_, next)| next);
        let Some(next) = next.filter(|&next| next != key) else {
            return;
        };
        self.emit(out, CanvasEvent::KeyUp { module, widget, key });
        self.emit(
            out,
            CanvasEvent::KeyDown {
                module,
                widget,
                key: next,
            },
        );
        state.interaction = Interaction::Playing {
            module,
            widget,
            key: next,
        };
        state.focus.set_piano_key(next);
        state.keys_last.insert((module, widget), next);
        out.redraw();
    }

    /// The roving key of the focused Keys widget: the one a press or an
    /// arrow set, or the key last used, or C.
    pub(super) fn roving_key(&self, state: &CanvasInput, module: u32, widget: usize) -> u8 {
        state
            .focus
            .piano_key()
            .or_else(|| state.keys_last.get(&(module, widget)).copied())
            .unwrap_or(0)
    }

    /// A key on a focused Keys widget. True if the widget used it.
    pub(super) fn keys_keys(&self, state: &mut CanvasInput, press: KeyPress<'_>, out: &mut Reaction) -> bool {
        let KeyPress {
            key, modifiers, repeat, ..
        } = press;
        let Some((module, widget)) = state.focus.control() else {
            return false;
        };
        let keys = self
            .scene
            .module(module)
            .and_then(|tile| tile.panel.widgets.get(widget))
            .is_some_and(|view| matches!(view.kind, WidgetViewKind::Keys) && !view.hidden && !view.inert);
        if !keys || modifiers.alt || modifiers.shortcut() {
            return false;
        }
        let at = self.roving_key(state, module, widget);
        let move_to = |state: &mut CanvasInput, next: u8| {
            state.focus.set_piano_key(next);
            state.keys_last.insert((module, widget), next);
        };
        match *key {
            Key::Left | Key::Right => {
                let forward = *key == Key::Right;
                move_to(state, crate::keys::step(usize::from(at), forward) as u8);
            }
            Key::Up | Key::Down if self.learn.is_none() => {
                let up = *key == Key::Up;
                move_to(state, at);
                self.emit(out, CanvasEvent::KeysOctave { module, widget, up });
            }
            // Space held plays the key; its repeats are taken and do
            // nothing.
            Key::Space => {
                move_to(state, at);
                if !repeat && self.learn.is_none() {
                    self.press_piano_key(state, (module, widget, at), out);
                }
            }
            Key::Enter => {
                move_to(state, at);
                if !repeat && self.learn.is_none() {
                    self.emit(
                        out,
                        CanvasEvent::KeyLatch {
                            module,
                            widget,
                            key: at,
                        },
                    );
                }
            }
            Key::Backspace | Key::Delete if self.learn.is_none() => {
                if !repeat {
                    self.emit(out, CanvasEvent::KeysUnlatch { module, widget });
                }
            }
            _ => return false,
        }
        true
    }

    /// Space goes down on key `key`: it is held until Space comes up, or
    /// the window loses the keys. A Space that was holding another key lets
    /// go of it first.
    fn press_piano_key(&self, state: &mut CanvasInput, (module, widget, key): (u32, usize, u8), out: &mut Reaction) {
        self.release_button_key(state, Key::Space, out);
        self.emit(out, CanvasEvent::KeyDown { module, widget, key });
        if let Some(slot) = state.key_holds.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(KeyHold {
                key: Key::Space,
                module,
                widget,
                piano: Some(key),
            });
        }
    }
}
