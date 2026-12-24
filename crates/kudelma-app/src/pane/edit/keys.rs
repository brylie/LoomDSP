//! The keys of Edit (panels.md, Keys in Edit).
//!
//! They are read here and not in the canvas: what a key does depends on what
//! is selected and focused, which the app knows.

use super::change::{Arrow, What};
use super::{Message, OFF, Stop, edit_id, menu::Command};
use crate::App;
use kudelma_patch::arrange::{PanelPart, Way};
use kudelma_ui::Effects;
use kudelma_ui_core::{Key, KeyEvent, Modifiers};

/// How many units Shift+arrow moves by.
const FAR: i64 = 10;

/// A key of Edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pressed {
    /// Tab, or Shift+Tab with `back`.
    Tab {
        /// Shift is held.
        back: bool,
    },
    /// Space.
    Space,
    /// Cmd+A, or Ctrl+A.
    All,
    /// An arrow.
    Arrow {
        /// Its way.
        way: Way,
        /// Shift is held.
        far: bool,
    },
    /// Alt with an arrow.
    Grow {
        /// The arrow's way.
        way: Way,
    },
    /// Delete or Backspace.
    Delete,
    /// Enter.
    Enter,
    /// Alt+Enter, Shift+F10, or the Menu key.
    Menu,
    /// Escape.
    Escape,
    /// A digit, which in Play types a value.
    Digit,
}

/// The way of an arrow key.
fn way(key: &Key) -> Option<Way> {
    match key {
        Key::Left => Some(Way::Left),
        Key::Right => Some(Way::Right),
        Key::Up => Some(Way::Up),
        Key::Down => Some(Way::Down),
        _ => None,
    }
}

/// The key of Edit that `event` is, if it is one.
fn pressed(event: &KeyEvent) -> Option<Pressed> {
    let KeyEvent::Pressed { key, modifiers, .. } = event else {
        return None;
    };
    let Modifiers { shift, alt, .. } = *modifiers;
    if key.opens_menu(*modifiers) {
        return Some(Pressed::Menu);
    }
    if modifiers.shortcut() || modifiers.control {
        let all = matches!(key, Key::Character('a' | 'A'));
        return (all && modifiers.shortcut() && !shift && !alt).then_some(Pressed::All);
    }
    if let Some(way) = way(key) {
        return match (shift, alt) {
            (far, false) => Some(Pressed::Arrow { way, far }),
            (false, true) => Some(Pressed::Grow { way }),
            (true, true) => None,
        };
    }
    match (key, shift, alt) {
        (Key::Tab, back, false) => Some(Pressed::Tab { back }),
        (Key::Space, _, _) => Some(Pressed::Space),
        (Key::Delete | Key::Backspace, false, false) => Some(Pressed::Delete),
        (Key::Enter, false, false) => Some(Pressed::Enter),
        (Key::Escape, false, false) => Some(Pressed::Escape),
        (Key::Character(c), false, false) if c.is_ascii_digit() => Some(Pressed::Digit),
        _ => None,
    }
}

impl App {
    /// The message for a key that the pane's element hears while Edit is on.
    /// `None` for one that is not Edit's: a plain arrow on the pane itself
    /// with nothing selected scrolls the panel.
    pub(crate) fn edit_key_message(&self, event: &KeyEvent) -> Option<Message> {
        if let KeyEvent::Released { key, .. } = event {
            let held = way(key).filter(|_| self.panel_change_open());
            return held.map(Message::ArrowUp);
        }
        let key = pressed(event)?;
        let edit = &self.session.pane.edit;
        let scrolls = edit.arrows_scroll();
        (!(scrolls && matches!(key, Pressed::Arrow { .. }))).then_some(Message::Key(key))
    }

    /// Carries out a key of Edit.
    pub(super) fn edit_key(&mut self, key: Pressed) {
        // Another key is another command.
        if !matches!(key, Pressed::Arrow { .. } | Pressed::Grow { .. }) {
            self.end_held_arrow();
        }
        let edit = &self.session.pane.edit;
        let focus = edit.focus.clone();
        let item = match &focus {
            Some(Stop::Item(part)) => Some(part.clone()),
            _ => None,
        };
        // A key that acts on an item that is not selected selects it first.
        let acts = matches!(
            key,
            Pressed::Arrow { .. } | Pressed::Grow { .. } | Pressed::Delete | Pressed::Enter
        );
        if acts
            && let Some(part) = &item
            && !edit.selected.contains(part)
        {
            self.end_held_arrow();
            self.select_alone(part.clone());
        }
        match key {
            Pressed::Tab { back } => self.tab_in_pane(back),
            Pressed::Space => match focus {
                Some(Stop::Item(part)) => self.toggle_selected(&part),
                Some(Stop::Size) => self.open_edit_menu(Stop::Size, None, true),
                None => {}
            },
            Pressed::All => self.edit_command(Command::SelectAll),
            Pressed::Arrow { way, far } => {
                let by = if far { FAR } else { 1 };
                self.arrow_change(Arrow {
                    way,
                    what: What::Place,
                    by,
                });
            }
            Pressed::Grow { way } => {
                let bare = focus.is_none() && self.session.pane.edit.selected.is_empty();
                let what = if bare || focus == Some(Stop::Size) {
                    What::Panel
                } else {
                    What::Size
                };
                self.arrow_change(Arrow { way, what, by: 1 });
            }
            Pressed::Delete => self.edit_command(Command::Delete),
            Pressed::Enter => match focus {
                Some(Stop::Item(part)) => self.edit_text_of(&part),
                Some(Stop::Size) => self.open_edit_menu(Stop::Size, None, true),
                None => {}
            },
            Pressed::Menu => {
                if let Some(stop) = focus {
                    self.open_edit_menu(stop, None, true);
                }
            }
            Pressed::Escape => self.edit_escape(),
            Pressed::Digit => {
                if matches!(item, Some(PanelPart::Widget(_))) {
                    self.say_no_values();
                }
            }
        }
    }

    /// Escape on an item or on the pane itself: the selection goes, and then
    /// Edit.
    fn edit_escape(&mut self) {
        if self.session.pane.edit.selected.is_empty() {
            let refused = self.leaving_edit();
            self.say_with(OFF, refused);
            self.effect(Effects::focus(edit_id()));
        } else {
            self.clear_selected();
        }
    }
}
