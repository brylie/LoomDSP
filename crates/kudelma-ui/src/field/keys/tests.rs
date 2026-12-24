//! Tests for the field kind's key parts, on a window with no runtime: the
//! gate decides whether a field takes input and whether it composes.

use crate::access::{Access, Role};
use crate::element::{Element, Length};
use crate::layout::tests::{Mono, STYLE};
use crate::view::Layer;
use crate::widget::Gate;
use crate::window::Window;
use kudelma_ui_core::{Event, ImeEvent, Size, UiId};
use std::time::Instant;

/// A window with one laid-out field, `form/name`, and its UI ID.
fn field_window() -> (Window, UiId) {
    let mut window = Window::default();
    let field = Element::field("ab", STYLE, 0.0)
        .key("name")
        .width(Length::Fixed(120.0))
        .access(Access::new(Role::TextInput, "Name"));
    window.sync(vec![(
        UiId::panel("form"),
        Layer::Panels,
        Some(Element::column([field])),
    )]);
    window.lay_out(Size::new(300.0, 200.0), &mut Mono::default());
    (window, UiId::panel("form").with("name"))
}

/// The gates to try: live, turned off, and below the layer taking input.
const LIVE: Gate = Gate {
    off: false,
    in_layer: true,
};
const OFF: Gate = Gate {
    off: true,
    in_layer: true,
};
const COVERED: Gate = Gate {
    off: false,
    in_layer: false,
};

/// A composition shows only while its field takes input: a field turned
/// off or covered is not composing, so Tab and Space go on their way, and
/// it takes no input method's event.
#[test]
fn a_field_composes_and_takes_input_only_while_live() {
    let (mut window, name) = field_window();
    let preedit = Event::Ime(ImeEvent::Preedit {
        text: "ka".into(),
        cursor: Some((2, 2)),
    });
    assert!(window.field_key(&name, &preedit, Instant::now(), COVERED).is_none());
    assert!(window.field_key(&name, &preedit, Instant::now(), OFF).is_none());
    assert!(!window.field_composing(&name, LIVE), "nothing reached it");
    assert!(window.field_key(&name, &preedit, Instant::now(), LIVE).is_some());
    assert!(window.field_composing(&name, LIVE));
    assert!(!window.field_composing(&name, OFF));
    assert!(!window.field_composing(&name, COVERED));
}
