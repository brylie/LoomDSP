//! Input events: what the pointer, the keys, and the window tell an element.
//!
//! These are our own types, shaped by what an element needs to know and not
//! by any toolkit's event list. A driver, such as a window shell or a test
//! harness, turns what it receives into these and hands them over.
//!
//! # The pointer travels beside the event
//!
//! A [`PointerEvent`] does not carry a position. The driver passes the
//! pointer's place beside every event, pointer or not, as an
//! `Option<Point>`. `None` means the element may not see the pointer: it is
//! outside the window, or under something drawn above the element. There are
//! two reasons for this shape:
//!
//! - A key press can depend on where the pointer is, so the position must
//!   reach key events too.
//! - Only the driver knows that something above the element covers the
//!   pointer. The element cannot work that out from positions.
//!
//! # Only what something asks for
//!
//! The types hold what today's elements match on and no more. [`Key`] has
//! one variant for every modifier key and one for every key nothing uses.
//! Text composition came with the first text field ([`ImeEvent`]); touch
//! is not here yet, and arrives when an element needs it. Dropped files, resizing, and other events
//! about the window as a whole are not element events: a driver sends them
//! to the runtime as `kudelma_ui::DriverEvent`.

/// One thing that happened, as an element receives it.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The pointer moved, or one of its buttons or its wheel was used.
    Pointer(PointerEvent),
    /// A key went down or up, or the held modifiers changed.
    Key(KeyEvent),
    /// Time has passed and the element may have work to do: advance an
    /// animation, act on a deadline that has passed, or get ready to be
    /// drawn. One variant stands for all three for now. A later runtime may
    /// tell them apart.
    Redraw,
    /// The window stopped being the one that takes the keys.
    WindowUnfocused,
    /// The system's input method composed text, for a text field.
    Ime(ImeEvent),
}

/// What the system's input method did, as a text field hears it. An input
/// method builds text the keyboard cannot type in one key, as Japanese or
/// Chinese are typed: while the user composes, the text so far (the
/// preedit) shows in the field, and the finished text is committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// The input method is on for the window.
    Enabled,
    /// The text being composed changed. An empty `text` ends the
    /// composition with nothing kept. `cursor` is the caret or the selected
    /// range inside `text`, as byte offsets, or `None` to hide the caret.
    Preedit {
        /// The text composed so far.
        text: String,
        /// The caret or selected range inside `text`.
        cursor: Option<(usize, usize)>,
    },
    /// The finished text, to put in the field.
    Commit(String),
    /// The input method is off for the window.
    Disabled,
}

/// What the pointer did. Where it is travels beside the event (see the
/// module text).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    /// The pointer moved.
    Moved,
    /// A button went down.
    Pressed(PointerButton),
    /// A button came up.
    Released(PointerButton),
    /// The wheel turned, or two fingers slid on a touch pad.
    Scrolled(ScrollDelta),
    /// The pointer left the window. This is not the same as the pointer
    /// being hidden under something: an element may keep a drag alive while
    /// the pointer is hidden, and end it when the pointer leaves.
    LeftWindow,
    /// The pointer came back into the window.
    EnteredWindow,
    /// The system ended the pointer's buttons with no release the driver
    /// could report: a held drag is over, and nothing finished it. A web
    /// driver sends it on `lostpointercapture`, or when the pointer comes
    /// back into the page with no button down (`buttons == 0`); a plugin
    /// driver when its platform says the same. The runtime cannot see the
    /// buttons itself, which is why the driver reports it, and a held
    /// capture ends with a cancel (ui-layer.md, section 9, rule 1).
    ///
    /// The `winit` shell never sends it, because each desktop system it
    /// runs on delivers the release of a drag that left the window: macOS
    /// keeps sending moves and the release to the window the press went
    /// down in, Windows captures the mouse on a press (`SetCapture`), and
    /// on X11 and Wayland the press gives the window an implicit grab, so
    /// the release comes to it wherever the pointer is.
    Lost,
}

/// A button on the pointing device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    /// The main button: the left one for a right-handed mouse.
    Left,
    /// The button that opens menus.
    Right,
    /// The middle button, often the wheel pressed down.
    Middle,
    /// Any other button, such as the back and forward buttons on the side
    /// of a mouse. One variant covers them because an element only asks
    /// whether some button went down, for example to give up the keys when
    /// a press lands elsewhere.
    Other,
}

/// How far a scroll went, in the unit the device reports.
///
/// A wheel reports whole steps as lines. A touch pad reports pixels. The
/// element decides how far one line is.
///
/// A positive `y` is a scroll up: the wheel turned away from the user.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrollDelta {
    /// Steps of a wheel.
    Lines {
        /// Steps sideways.
        x: f32,
        /// Steps up, or down when negative.
        y: f32,
    },
    /// A distance in logical pixels.
    Pixels {
        /// Pixels sideways.
        x: f32,
        /// Pixels up, or down when negative.
        y: f32,
    },
}

/// What a key did.
#[derive(Debug, Clone, PartialEq)]
pub enum KeyEvent {
    /// A key went down, or repeats while held.
    Pressed {
        /// Which key.
        key: Key,
        /// Where the key sits on the keyboard (see [`Code`]).
        code: Code,
        /// The modifier keys held at that moment.
        modifiers: Modifiers,
        /// True when the key was already down and the system repeats it.
        repeat: bool,
        /// The text the press types, if it types any, with every modifier
        /// applied: Shift and `a` give `A` here. This is separate from
        /// `key`, which names the key with no modifier applied. A key that
        /// types more than one character is [`Key::Other`], and its text
        /// still arrives here.
        text: Option<String>,
    },
    /// A key came up.
    Released {
        /// Which key.
        key: Key,
        /// Where the key sits on the keyboard (see [`Code`]).
        code: Code,
    },
    /// The set of held modifier keys changed.
    ModifiersChanged(Modifiers),
}

/// A key, by what it means and not by where it sits on the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// Enter or Return.
    Enter,
    /// Escape.
    Escape,
    /// The space bar.
    Space,
    /// Tab.
    Tab,
    /// Backspace: deletes to the left.
    Backspace,
    /// Delete: deletes to the right.
    Delete,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up: one page up.
    PageUp,
    /// Page Down: one page down.
    PageDown,
    /// The menu key, which opens the menu of what has focus.
    ContextMenu,
    /// F1: opens help.
    F1,
    /// F2: in a grid, edits the cell that has focus (the WAI-ARIA data
    /// grid pattern).
    F2,
    /// F6: moves the focus to the next region of the window, and with
    /// Shift to the one before, as Ctrl+Tab does (the usual pane key on
    /// Windows and in browsers).
    F6,
    /// F10. With Shift, it opens a menu as the menu key does.
    F10,
    /// Shift, Control, Alt, or the system key, on either side. One variant
    /// covers them all because nothing yet asks which one it was. Which
    /// ones are held is in [`Modifiers`].
    Modifier,
    /// A key that types exactly one character, such as `a` or `5`. The
    /// character is the one the keyboard layout gives the key with no
    /// modifier applied: Shift, Caps Lock, and Control do not change it, so
    /// the `a` key is `Character('a')` whatever is held. A shortcut can
    /// then match one character. What the press types, such as `A`, is in
    /// the `text` of [`KeyEvent::Pressed`].
    Character(char),
    /// Any other key. It exists because nothing yet uses those keys, not
    /// because they will never have names.
    Other,
}

impl Key {
    /// Whether this key, with exactly `modifiers` held, opens the menu of
    /// what has focus: the menu key, Shift+F10, or Alt+Enter (Option+Return
    /// on a Mac). Alt+Enter is there because a laptop often has no menu key
    /// and needs fn for F10 (ui-layer.md, section 6, rules 8 and 13).
    #[must_use]
    pub fn opens_menu(self, modifiers: Modifiers) -> bool {
        match self {
            Self::ContextMenu => modifiers == Modifiers::NONE,
            Self::F10 => modifiers == Modifiers::SHIFT,
            Self::Enter => modifiers == Modifiers::ALT,
            _ => false,
        }
    }
}

/// Where a key sits on the keyboard, named by its place on a US layout,
/// whatever the layout in use types with it. The names are the W3C UI
/// Events `KeyboardEvent.code` values, so a web driver passes a browser's
/// codes on with no table.
///
/// A handler matches [`Key`], by meaning, except for a pair of keys whose
/// meaning is their place: `[` and `]` follow a cable back and forward,
/// and sit side by side on every layout even where they type other
/// characters (ui-layer.md, section 1, Keys in `kudelma-ui-core`, rule 3).
/// A code is added when a handler needs one, as a [`Key`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// The key right of P on a US layout, which types `[` there.
    BracketLeft,
    /// The key right of [`Code::BracketLeft`], which types `]` on a US
    /// layout.
    BracketRight,
    /// Any other key. It exists because nothing yet reads where those keys
    /// sit, not because they will never have names.
    Other,
}

/// Which modifier keys are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub control: bool,
    /// Alt, which a Mac keyboard labels Option.
    pub alt: bool,
    /// The system key: Command on a Mac, the Windows key on a PC keyboard.
    pub meta: bool,
}

impl Modifiers {
    /// No modifier held.
    pub const NONE: Self = Self {
        shift: false,
        control: false,
        alt: false,
        meta: false,
    };

    /// Shift alone.
    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };

    /// Control alone.
    pub const CONTROL: Self = Self {
        control: true,
        ..Self::NONE
    };

    /// Alt (Option on a Mac) alone.
    pub const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };

    /// The system key alone: Command on a Mac, the Windows key on a PC.
    pub const META: Self = Self {
        meta: true,
        ..Self::NONE
    };

    /// The key for shortcuts alone, on the given platform: Command on a
    /// Mac and Control everywhere else. Holding it makes
    /// [`shortcut_on`](Self::shortcut_on) true for that platform.
    #[must_use]
    pub const fn platform_shortcut_on(platform: Platform) -> Self {
        match platform {
            Platform::Mac => Self::META,
            Platform::Other => Self::CONTROL,
        }
    }

    /// The key for shortcuts alone, on the platform this program was built
    /// for: Command on macOS and Control elsewhere. A test or a script
    /// builds Cmd+Shift+S with `Modifiers::platform_shortcut() |
    /// Modifiers::SHIFT` and the S key, and gets Ctrl+Shift+S off a Mac.
    #[must_use]
    pub const fn platform_shortcut() -> Self {
        Self::platform_shortcut_on(Platform::current())
    }

    /// Both sets held: every modifier either one holds.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            shift: self.shift || other.shift,
            control: self.control || other.control,
            alt: self.alt || other.alt,
            meta: self.meta || other.meta,
        }
    }

    /// True when no modifier is held.
    #[must_use]
    pub const fn none(self) -> bool {
        !(self.shift || self.control || self.alt || self.meta)
    }

    /// Whether the key for shortcuts is held, on the given platform:
    /// Command on a Mac and Control everywhere else. This is each
    /// platform's own convention, so Save is Cmd+S on a Mac and Ctrl+S on
    /// Windows and Linux.
    ///
    /// Control stays its own field, so a caller can still tell Control from
    /// Command on a Mac.
    #[must_use]
    pub const fn shortcut_on(self, platform: Platform) -> bool {
        match platform {
            Platform::Mac => self.meta,
            Platform::Other => self.control,
        }
    }

    /// Whether the key that moves and deletes by word in a text field is
    /// held, on the given platform: Option (Alt) on a Mac and Control
    /// everywhere else, each platform's own convention for its text fields.
    #[must_use]
    pub const fn word_on(self, platform: Platform) -> bool {
        match platform {
            Platform::Mac => self.alt,
            Platform::Other => self.control,
        }
    }

    /// Whether the key for shortcuts is held, on the platform this program
    /// was built for.
    #[must_use]
    pub const fn shortcut(self) -> bool {
        self.shortcut_on(Platform::current())
    }
}

impl std::ops::BitOr for Modifiers {
    type Output = Self;

    /// Both sets held, as [`Modifiers::union`].
    fn bitor(self, other: Self) -> Self {
        self.union(other)
    }
}

/// The platforms that differ in which key makes a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS, where shortcuts use Command.
    Mac,
    /// Every other platform, where shortcuts use Control.
    Other,
}

impl Platform {
    /// The platform this program was built for.
    #[must_use]
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Other
        }
    }
}

#[cfg(test)]
mod tests;
