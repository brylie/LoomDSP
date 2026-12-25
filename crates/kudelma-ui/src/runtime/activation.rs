//! Which elements the keyboard can click, and with which keys.
//!
//! A focused button, switch, or link each takes its own keys (ui-layer.md,
//! section 3, rule 4, and section 6, rule 11). The runtime asks here for
//! the press and the release of Space, and the pressed look asks here too,
//! so a button looks pressed by Space exactly while its release would
//! click it.

use super::in_input_layer;
use crate::app::App;
use crate::focus::Focus;
use crate::pointer::Pointer;
use crate::window::Window;
use kudelma_ui_core::UiId;

/// Which keys click an element the keyboard can activate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Activation {
    /// A button: Enter when it goes down, Space when it comes up.
    Button,
    /// A switch or a check box: Space only, as the WAI-ARIA switch and
    /// checkbox patterns say (section 6, rule 11).
    Switch,
    /// A link: Enter only, as WAI-ARIA's link pattern has it. Space
    /// stays the page's, to scroll.
    Link,
}

impl Activation {
    /// True when Enter clicks it.
    pub(crate) fn on_enter(self) -> bool {
        matches!(self, Self::Button | Self::Link)
    }

    /// True when Space clicks it.
    pub(crate) fn on_space(self) -> bool {
        matches!(self, Self::Button | Self::Switch)
    }
}

/// What the keyboard can activate the element with UI ID `id` in `window`
/// as, now, with `app`'s input state: a button, a switch, or a link, or
/// `None` when it is none of them, offers no Click, is turned off, or is in
/// a layer below the one taking input. The press and the release of Space
/// both ask, so an element that stopped being clickable while Space was
/// held clicks nothing.
pub(crate) fn activatable<A: App>(window: &Window, app: &A, id: &UiId) -> Option<Activation> {
    if !in_input_layer(window, app, id) {
        return None;
    }
    let access = window.access_of(id)?;
    if !access.offers(crate::access::Action::Click) || access.is_disabled() {
        return None;
    }
    match access.role() {
        // A menu item is a button in a list (section 3, rule 4).
        crate::access::Role::Button
        | crate::access::Role::MenuItem
        | crate::access::Role::MenuItemRadio
        | crate::access::Role::MenuItemCheckBox => Some(Activation::Button),
        crate::access::Role::Switch | crate::access::Role::CheckBox => Some(Activation::Switch),
        crate::access::Role::Link => Some(Activation::Link),
        _ => None,
    }
}

/// The element a held Space would click now: the one it went down on,
/// when the focus never moved since and it can still be clicked
/// ([`activatable`]). The pressed look reads this too, so a button looks
/// pressed by Space exactly while releasing Space would click it.
pub(crate) fn live_arm<A: App>(window: &Window, app: &A, focus: &Focus, pointer: &Pointer) -> Option<UiId> {
    let (armed, moves) = pointer.space.as_ref()?;
    let unmoved = focus.moves == *moves && focus.id() == Some(armed);
    (unmoved && activatable(window, app, armed).is_some_and(Activation::on_space)).then(|| armed.clone())
}
