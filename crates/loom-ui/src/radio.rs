//! The runtime's radios and radio groups (ui-layer.md, section 6, rule 9).
//!
//! A radio is a row with the `RadioButton` role: its mark (`radio_mark.rs`)
//! and its label. A group is a column with the `RadioGroup` role around its
//! radios. A click, and a screen reader's Click, reach a radio by its role,
//! as for any button. Its own parts are its place in its group and its
//! keys: the arrows move the focus to the next radio of the group and
//! choose it, wrapping at the ends, and Space chooses the focused one.
//!
//! Which radio is next is the focus order's to say (`window/order.rs`),
//! since a turned-off radio is no stop and is passed over. The runtime
//! hands it to the keys as `Cx::group`.

use crate::layout::Record;
use crate::paint::{PanelStyle, TextPainter};
use crate::widget::{Cx, Effect, KeyPress};
use loom_ui_core::{Key, Point, Rect};

/// The part of a radio group an element is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RadioPart {
    /// The group.
    Group,
    /// One radio, and whether it is the chosen one. Its group is the
    /// nearest group around it ([`group_around`]).
    Radio {
        /// It is chosen.
        selected: bool,
    },
}

/// The record of the radio group around the record `parent`, or `parent`
/// itself: the nearest one. The focus order asks it for each radio that
/// is a stop.
pub(crate) fn group_around(records: &[Record], parent: Option<usize>) -> Option<usize> {
    let mut at = parent;
    while let Some(index) = at {
        if records[index].widget == Some(crate::widget::Widget::Radio(RadioPart::Group)) {
            return Some(index);
        }
        at = records[index].parent;
    }
    None
}

/// Paints nothing: a radio's mark and label are its children, and a group
/// is its radios.
pub(crate) fn paint(
    _part: &RadioPart,
    _bounds: Rect,
    _clip: Rect,
    _painter: &mut dyn TextPainter,
    _style: &PanelStyle,
) {
}

/// Takes no key at the early step: a radio's keys come after activation.
pub(crate) fn key_first(_part: &RadioPart, _cx: &mut Cx<'_>, _press: &KeyPress<'_>) -> bool {
    false
}

/// A key on a focused radio in a group, with no Control, Alt, or Meta, in
/// the layer that takes input. An arrow moves the focus to the next radio
/// (Down and Right) or the one before (Up and Left) and chooses it; with no
/// other radio to move to, the arrows are not the radio's and go on, as to
/// a scroll container around it, so they never choose it. Space chooses
/// the focused radio once, not again while held, and Enter only shows the
/// ring. It takes keys only as a stop of the focus order in its group,
/// with its neighbours in `Cx::group`: a turned-off radio is no stop, so
/// its keys go on.
pub(crate) fn key(part: &RadioPart, cx: &mut Cx<'_>, press: &KeyPress<'_>) -> bool {
    let (RadioPart::Radio { selected }, Some(steps)) = (*part, &cx.group) else {
        return false;
    };
    let modifiers = press.modifiers;
    if !cx.gate.in_layer || modifiers.control || modifiers.alt || modifiers.meta {
        return false;
    }
    match press.key {
        Key::Down | Key::Right | Key::Up | Key::Left => {
            let next = if matches!(press.key, Key::Up | Key::Left) {
                steps.back.clone()
            } else {
                steps.next.clone()
            };
            if next == *cx.id {
                return false;
            }
            cx.effects.push(Effect::Focus(next.clone()));
            cx.effects.push(Effect::Click(next));
            true
        }
        Key::Space => {
            if !selected && !press.repeat {
                cx.effects.push(Effect::Click(cx.id.clone()));
            }
            true
        }
        Key::Enter => true,
        _ => false,
    }
}

/// A group is a column of its radios; a radio sits its mark beside its
/// label, at the top.
pub(crate) fn arrange(part: &RadioPart) -> crate::layout::Arrange {
    match part {
        RadioPart::Group => crate::layout::Arrange::Choices,
        RadioPart::Radio { .. } => crate::layout::Arrange::Labelled,
    }
}

/// Takes no Increment or Decrement: a radio is chosen, not stepped.
pub(crate) fn step(_part: &RadioPart, _cx: &mut Cx<'_>, _up: bool) -> bool {
    false
}

/// Takes no press: a press on a radio is a click on a button.
pub(crate) fn press(_part: &RadioPart, _cx: &mut Cx<'_>, _bounds: Rect, _point: Point) -> bool {
    false
}

/// False: a radio is pressed and released as a button is.
pub(crate) fn grabs(_part: &RadioPart) -> bool {
    false
}

/// A radio that is not chosen, for the tests that check every widget
/// kind.
#[cfg(test)]
pub(crate) fn sample() -> RadioPart {
    RadioPart::Radio { selected: false }
}
