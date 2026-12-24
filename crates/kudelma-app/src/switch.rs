//! The app's switch: a track with its knob at the end it is turned to
//! (visual-system.md, Switches).

use crate::style;
use kudelma_ui::access::{Access, Action, Role, Value};
use kudelma_ui::{Align, Element, Length};

/// A switch named `name` to a screen reader, showing `shown` beside it: a
/// track with its knob at the end it is turned to. The stats bar's developer
/// switches, the inspector's Off and On, and a modulation card's on use it
/// (visual-system.md, Switches). With `shown` empty it is the track alone,
/// where the row around it already says what it turns on.
pub(crate) fn switch(look: style::SwitchLook, name: &str, shown: &str, on: bool) -> Element {
    let mut parts = vec![track(look, on)];
    if !shown.is_empty() {
        parts.push(Element::text(shown, style::BODY_TEXT));
    }
    Element::row(parts)
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .focusable()
        .access(
            Access::new(Role::Switch, name)
                .value(Value::On(on))
                .action(Action::Click),
        )
}

/// The track: its knob at the end it is turned to, the track's colour
/// saying it too.
fn track(look: style::SwitchLook, on: bool) -> Element {
    let inset = style::SPACE_TIGHT;
    let knob = style::SWITCH - inset - inset;
    Element::row([Element::space(Length::Fixed(knob), Length::Fixed(knob))
        .background(look.knob)
        .radius(knob / 2.0)])
    .width(Length::Fixed(style::SWITCH * 2.0))
    .height(Length::Fixed(style::SWITCH))
    .padding(inset)
    .align_x(if on { Align::End } else { Align::Start })
    .align_y(Align::Center)
    .background(if on { look.on } else { look.off })
    .radius(style::SWITCH / 2.0)
}

/// A switch in a form (visual-system.md, Switches): its label at the
/// row's left in `text` and `colour`, and the track at the right, in the
/// value column with the selects and value boxes, so one reading line runs
/// down the form. The whole row is the one control, keyed `key` and named
/// by the label, as a labelled check box is: a press on the label toggles
/// it too, and the row is a larger target (WCAG 2.2, SC 2.5.8).
pub(crate) fn in_form(
    key: impl Into<kudelma_ui_core::IdKey>,
    label: &str,
    text: kudelma_ui_core::TextStyle,
    colour: kudelma_ui_core::Color,
    on: bool,
) -> Element {
    Element::row([
        Element::text(label, text).colour(colour),
        Element::space(Length::FILL, Length::Shrink),
        track(style::SWITCH_LOOK, on),
    ])
    .spacing(style::SPACE_GAP)
    .align_y(Align::Center)
    .width(Length::FILL)
    .focusable()
    .access(
        Access::new(Role::Switch, label)
            .value(Value::On(on))
            .action(Action::Click),
    )
    .key(key)
}
