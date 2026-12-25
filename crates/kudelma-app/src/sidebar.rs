//! The sidebar: the right column, with its tabs Inspector, Matrix, and
//! Outline, which the player opens and closes (visual-system.md, The
//! sidebar).
//!
//! While it is closed the column is not laid out, none of its parts is a
//! focus stop, and Ctrl+Tab passes it by. A command aimed at one of its
//! parts, such as O for the Outline, opens it first.

use crate::App;
use crate::style;
use kudelma_ui::{Effects, Element, Length};
use kudelma_ui_core::{Color, UiId};

/// The Sidebar button at the right end of the toolbar.
pub(crate) fn button_id() -> UiId {
    crate::toolbar::toolbar_id().with("sidebar")
}

/// The panel that draws the sidebar's shadow over the part beside it. It
/// sits in a slot over that part's right edge and is drawn after it, so
/// the shadow is not covered; it has no key, so it takes no pointer.
pub(crate) fn edge_id() -> UiId {
    UiId::panel("sidebar_edge")
}

/// `part` after a line at its left, as wide as the open tab's underline:
/// in `colour` while `on`, clear otherwise, so nothing moves when it
/// changes. It marks the Outline's current row and the Matrix's chosen
/// card. The caller passes the text colour: never orange, which is the
/// player's hand, nor the focus colour, which can be on another row at the
/// same time (designer, 2026-12-19).
pub(crate) fn chosen_line(part: Element, on: bool, colour: Color) -> Element {
    let line = Element::space(Length::Fixed(crate::style::TAB_UNDERLINE), Length::FILL).background(if on {
        colour
    } else {
        Color::TRANSPARENT
    });
    // The part grows from nothing and may narrow below its words, so a
    // long name never widens the row past its column: a fill grows from its
    // content in a row and would keep that width.
    Element::row([line, part.min_width(0.0).even()]).width(Length::FILL)
}

/// True when `id` is a part of the sidebar: its tabs, its tab panel, or a
/// panel in it.
pub(crate) fn holds(id: &UiId) -> bool {
    [
        crate::tabs::tabs_id(),
        crate::tabs::content_id(),
        crate::inspector::panel::inspector_id(),
        crate::matrix::panel::matrix_id(),
        crate::outline::tree_id(),
        crate::outline::jump_id(),
    ]
    .iter()
    .any(|panel| id.is_under(panel))
}

impl App {
    /// Adds the panel of the sidebar's shadow, while the sidebar is open: a
    /// box the size of the sidebar just past the slot's right edge, with
    /// the sidebar's shadow, of which the slot shows the part over its
    /// neighbour.
    pub(crate) fn sidebar_edge_panel(&self, view: &mut kudelma_ui::View) {
        if !self.sidebar_open {
            return;
        }
        view.panel_with(edge_id(), kudelma_ui::Layer::Panels, (), |()| {
            use kudelma_ui::{Element, Length};
            Element::row([
                Element::space(Length::Fixed(crate::style::SIDEBAR_SHADOW_REACH), Length::FILL),
                Element::space(Length::Fixed(crate::style::RIGHT_COLUMN_WIDTH), Length::FILL)
                    .shadow(crate::style::SIDEBAR_SHADOW),
            ])
            .height(Length::FILL)
        });
    }

    /// Opens the sidebar, or closes it: the Sidebar button, View › Sidebar,
    /// and Cmd+I or Ctrl+I. Closing it while the focus is in it puts the
    /// focus on the Sidebar button, as closing the Panel pane puts it on
    /// View, so the keys never stay on a part that is gone.
    pub(crate) fn toggle_sidebar(&mut self) {
        if self.sidebar_open {
            self.close_sidebar();
        } else {
            self.sidebar_open = true;
        }
    }

    /// Opens the sidebar, for a command aimed at one of its parts.
    pub(crate) fn open_sidebar(&mut self) {
        self.sidebar_open = true;
    }

    /// Closes the sidebar. What it held lets go: the jump list closes, and
    /// the focus leaves it.
    fn close_sidebar(&mut self) {
        self.sidebar_open = false;
        self.session.outline.close_jump();
        self.session.outline.active = false;
        self.session.outline.inspector_action = None;
        if self.focus.as_ref().is_some_and(holds) {
            self.effect(Effects::focus_as_input(button_id()));
        }
    }
}

#[cfg(test)]
mod tests;

/// The sidebar's × that takes an item out, keyed `key` and named `name`
/// in full, such as "Remove LFO: Out to Multimode Filter: Cutoff": a quiet icon button
/// at the row icon's size, padded to a target of 24 px or more, in the
/// Plain role, as the header's Help is (visual-system.md, The sidebar;
/// designer, 2026-12-19). Escape on it goes back to the canvas.
pub(crate) fn remove_button(key: &'static str, name: String) -> Element {
    use crate::style;
    use kudelma_ui::access::{Access, Action, Role};
    use kudelma_ui_core::Key;
    let role = style::Role::Plain;
    let face = style::icon_look("remove", style::QUIET)
        .map(|look| Element::icon(look, style::ICON_ROW))
        .unwrap_or_else(|| Element::text("×", style::CONTROL_TEXT));
    Element::row([face])
        .padding(style::ICON_BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .hover_text(name.clone())
        .key(key)
        .focusable()
        .takes_first([Key::Escape])
        .access(Access::new(Role::Button, name).action(Action::Click))
}

/// The bar under a value box that pictures modulation, `depth_bar` high in
/// the assignment colour, across the box's width from position `from` to
/// `to`, each from 0 to 1 (visual-system.md, The inspector, Modulation). A
/// picture only: the box's text and the cards say the numbers.
pub(crate) fn reach_bar(from: f32, to: f32) -> Element {
    let (start, end) = (from.min(to).clamp(0.0, 1.0), from.max(to).clamp(0.0, 1.0));
    let high = Length::Fixed(style::PANELS.depth_bar);
    Element::row([
        Element::space(Length::Fixed(start * style::PANELS.value_field), high),
        Element::space(Length::Fixed((end - start) * style::PANELS.value_field), high)
            .background(style::ASSIGNMENT)
            .key("fill"),
    ])
    .width(Length::Fixed(style::PANELS.value_field))
    .key("reach")
}

/// `box_` with `bar` under it, clear of the focus ring that goes round the
/// box (modulation.md: the ring goes outside the range, never over it).
pub(crate) fn under_bar(box_: Element, bar: Element) -> Element {
    Element::column([box_, bar])
        .spacing(style::FOCUS_RING_CLEAR)
        .width(Length::Shrink)
}
