//! A screen reader's actions on an overlay another overlay covers do
//! nothing (ui-layer.md, section 7, rules 24 and 27): the covered one is
//! in a layer that takes input, but the app names the top one as the owner
//! of the input. Every action takes one path, so one test sends each kind:
//! a select's Expand, a slider's SetValue and Increment, a field's text
//! actions, a scroll, a Click, and Focus.

use super::{Message, Shown, container, showing, step, stop};
use crate::access::{Access, Action, Role, Value};
use crate::element::Element;
use crate::event::{AccessEvent, DriverEvent};
use crate::headless::Harness;
use crate::layout::tests::{Mono, STYLE};
use crate::select::Select;
use crate::select::tests::SELECT;
use crate::view::Layer;
use accesskit::{ActionData, ActionRequest};
use kudelma_ui_core::UiId;

/// The covered overlay's UI ID.
fn under() -> UiId {
    UiId::panel("under")
}

/// The covering overlay's UI ID.
fn over() -> UiId {
    UiId::panel("over")
}

/// An overlay with a select, a slider, a field, a button, and a list that
/// scrolls, and a second overlay with one stop, both in the Overlays layer.
fn two_overlays(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    let options = vec!["One".to_string(), "Two".to_string(), "Three".to_string()];
    let select = Element::select(Select::new("Choice", options, Some(0), SELECT)).key("choice");
    let slider = Element::slider(crate::Slider::new(
        0.5,
        crate::SliderLook {
            thumb: 14.0,
            target: 24.0,
            track: 4.0,
            ghost: 10.0,
            ghost_border: 1.5,
        },
    ))
    .key("level")
    .access(
        Access::new(Role::Slider, "Level")
            .value(Value::Number {
                value: 0.5,
                min: 0.0,
                max: 1.0,
                step: None,
            })
            .action(Action::Increment),
    );
    let field = Element::field("text", STYLE, 0.0)
        .key("name")
        .access(Access::new(Role::TextInput, "Name"));
    let rows = (0..10).map(|n| Element::text(format!("row {n}"), STYLE)).collect();
    let under = Element::column([select, slider, field, stop("button"), container("rows", 40.0, rows)]);
    vec![
        (self::under(), Layer::Overlays, under),
        (self::over(), Layer::Overlays, Element::column([stop("close")])),
    ]
}

/// A screen reader's `action` on the node of `id`, with `data`.
fn act(harness: &mut Harness<Shown>, id: &UiId, action: accesskit::Action, data: Option<ActionData>) {
    let target_node = harness.runtime().node_id(id);
    step(
        harness,
        DriverEvent::Accessibility(AccessEvent::Action(ActionRequest {
            action,
            target_tree: accesskit::TreeId::ROOT,
            target_node,
            data,
        })),
    );
}

/// What a test can see change: the app's slider, choice, click, and edit
/// logs, the focus, the list's offset, and whether the select is open.
fn seen(harness: &Harness<Shown>) -> String {
    let app = harness.app();
    let select = harness.runtime().node_id(&under().with("choice"));
    let open = harness
        .runtime()
        .access_nodes()
        .nodes
        .iter()
        .find(|(id, _)| *id == select)
        .and_then(|(_, node)| node.is_expanded());
    format!(
        "slid {:?} chose {:?} clicks {:?} edits {:?} focus {:?} offset {:?} open {open:?}",
        app.slid,
        app.chosen_options,
        app.clicks,
        app.edits,
        harness.runtime().focused(),
        harness.runtime().scroll_offset(&under().with("rows")),
    )
}

/// Sends each kind of action to the covered overlay's parts.
fn act_on_each(harness: &mut Harness<Shown>) {
    use accesskit::Action as Kit;
    act(harness, &under().with("choice"), Kit::Expand, None);
    act(
        harness,
        &under().with("level"),
        Kit::SetValue,
        Some(ActionData::NumericValue(0.9)),
    );
    act(harness, &under().with("level"), Kit::Increment, None);
    act(
        harness,
        &under().with("name"),
        Kit::SetValue,
        Some(ActionData::Value("new".into())),
    );
    act(
        harness,
        &under().with("name"),
        Kit::ReplaceSelectedText,
        Some(ActionData::Value("more".into())),
    );
    act(harness, &under().with("rows"), Kit::ScrollDown, None);
    act(harness, &under().with("button"), Kit::Click, None);
    act(harness, &under().with("button"), Kit::Focus, None);
}

/// With the top overlay the owner, every action on the covered one is used
/// up and changes nothing. With the covered one the owner, the same
/// actions act, so the test sends what would change something.
#[test]
fn actions_on_a_covered_overlay_do_nothing() {
    let mut harness = showing(two_overlays);
    harness.send(Message::Raise(Layer::Overlays));
    harness.send(Message::Own(Some(over())));
    harness.lay_out(&mut Mono::default());
    let before = seen(&harness);
    act_on_each(&mut harness);
    assert_eq!(seen(&harness), before, "nothing under the owner changes");

    let mut harness = showing(two_overlays);
    harness.send(Message::Raise(Layer::Overlays));
    harness.send(Message::Own(Some(under())));
    harness.lay_out(&mut Mono::default());
    let before = seen(&harness);
    act_on_each(&mut harness);
    let after = harness.app();
    assert!(!after.slid.is_empty(), "the slider moved: {}", seen(&harness));
    assert!(!after.edits.is_empty(), "the field took the text");
    assert_eq!(after.clicks, [under().with("button")], "the Click reached the app");
    assert_ne!(seen(&harness), before);
}

/// A panel with one button, and a menu over it in the Overlays layer.
fn panel_and_menu(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    let button = Element::text("Go", STYLE)
        .key("go")
        .focusable()
        .access(Access::new(Role::Button, "Go").action(Action::Click));
    vec![
        (UiId::panel("list"), Layer::Panels, Element::column([button])),
        (UiId::panel("menu"), Layer::Overlays, Element::column([stop("item")])),
    ]
}

/// The gate and the keys agree on a layer that takes input with no owner,
/// as an open menu's does: with the panel below it, Enter on the button
/// that had the focus clicks nothing, and nor does a reader's Click; with
/// nothing over the panel, both click it.
#[test]
fn the_gate_and_the_keys_agree_under_a_menu() {
    use kudelma_ui_core::Key;
    let go = UiId::panel("list").with("go");
    let mut harness = showing(panel_and_menu);
    harness.send(Message::Focus(go.clone()));
    harness.lay_out(&mut Mono::default());
    harness.send(Message::Raise(Layer::Overlays));
    harness.lay_out(&mut Mono::default());
    step(&mut harness, super::key(Key::Enter));
    assert!(harness.app().clicks.is_empty(), "the keys do not reach it");
    act(&mut harness, &go, accesskit::Action::Click, None);
    assert!(harness.app().clicks.is_empty(), "nor does a reader");

    harness.send(Message::Raise(Layer::Canvas));
    harness.lay_out(&mut Mono::default());
    harness.send(Message::Focus(go.clone()));
    harness.lay_out(&mut Mono::default());
    step(&mut harness, super::key(Key::Enter));
    assert_eq!(
        harness.app().clicks,
        std::slice::from_ref(&go),
        "with nothing over it, Enter clicks"
    );
    act(&mut harness, &go, accesskit::Action::Click, None);
    assert_eq!(harness.app().clicks, [go.clone(), go], "and so does a reader");
}
