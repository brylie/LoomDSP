//! Tests for `select.rs`: what each key does to a closed select and an
//! open list, type-ahead, the highlight's moves, option IDs, and where the
//! list goes, without a runtime. The runtime's own tests are in
//! `tests/runtime.rs`.

use super::*;
use crate::layout::tests::STYLE;
use kudelma_ui_core::{Platform, Size, Vector};

mod runtime;

/// The style the tests draw selects in.
pub(crate) const SELECT: SelectStyle = SelectStyle {
    text: STYLE,
    colour: Color::rgb(0.9, 0.9, 0.9),
    background: Color::rgb(0.2, 0.2, 0.2),
    hovered: None,
    relief: crate::paint::Relief::FLAT,
    border: Color::rgb(0.5, 0.5, 0.5),
    border_width: 1.0,
    radius: 4.0,
    padding_x: 8.0,
    padding_y: 4.0,
    mark: Color::rgb(0.9, 0.9, 0.9),
    list_background: Color::rgb(0.15, 0.15, 0.15),
    list_border: Color::rgb(0.5, 0.5, 0.5),
    highlight: Color::rgb(0.3, 0.3, 0.4),
    shadow: Some(ShadowStyle {
        colour: Color::rgb(0.0, 0.0, 0.0),
        offset: Vector::new(0.0, 2.0),
        blur: 6.0,
    }),
    scroll: crate::window::scroll::tests::SCROLL,
    mark_size: 10.0,
    mark_gap: 6.0,
    row_padding_x: 8.0,
    row_padding_y: 3.0,
};

/// No modifiers.
const NONE: Modifiers = Modifiers::NONE;

/// Alt alone.
const ALT: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::NONE
};

/// Shift alone.
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::NONE
};

/// Ctrl alone.
const CTRL: Modifiers = Modifiers {
    control: true,
    ..Modifiers::NONE
};

/// Section 6, rule 12, in a grid: a closed select in a cell opens only on
/// Enter, F2, and Alt with Down, and leaves the arrows, Home, End, Page Up,
/// Page Down, Space, and type-ahead to the grid.
#[test]
fn the_keys_of_a_closed_select_in_a_cell() {
    assert_eq!(cell_key(Key::Enter, NONE), Some(Closed::OpenOnChosen));
    assert_eq!(cell_key(Key::F2, NONE), Some(Closed::OpenOnChosen));
    assert_eq!(cell_key(Key::Down, ALT), Some(Closed::OpenOnChosen));
    for key in [
        Key::Down,
        Key::Up,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Space,
        Key::Escape,
        Key::Delete,
        Key::Character('s'),
    ] {
        assert_eq!(cell_key(key, NONE), None, "{key:?} is the grid's");
    }
    assert_eq!(cell_key(Key::Enter, CTRL), None, "a shortcut");
}

/// Section 6, rule 12, closed: Down, Alt with Down, Enter, and Space open
/// on the chosen option; Up and Home on the first; End on the last; a
/// printable character types; anything else goes on.
#[test]
fn the_keys_of_a_closed_select() {
    assert_eq!(closed_key(Key::Down, NONE, None), Some(Closed::OpenOnChosen));
    assert_eq!(closed_key(Key::Down, ALT, None), Some(Closed::OpenOnChosen));
    assert_eq!(closed_key(Key::Enter, NONE, None), Some(Closed::OpenOnChosen));
    assert_eq!(closed_key(Key::Space, NONE, Some(" ")), Some(Closed::OpenOnChosen));
    assert_eq!(closed_key(Key::Up, NONE, None), Some(Closed::OpenOnFirst));
    assert_eq!(closed_key(Key::Home, NONE, None), Some(Closed::OpenOnFirst));
    assert_eq!(closed_key(Key::End, NONE, None), Some(Closed::OpenOnLast));
    assert_eq!(closed_key(Key::Character('s'), NONE, Some("s")), Some(Closed::Type));
    assert_eq!(closed_key(Key::Character('s'), SHIFT, Some("S")), Some(Closed::Type));
    assert_eq!(closed_key(Key::Character('s'), CTRL, Some("s")), None, "a shortcut");
    assert_eq!(closed_key(Key::Escape, NONE, None), None);
    assert_eq!(closed_key(Key::Tab, NONE, None), None);
    assert_eq!(closed_key(Key::PageDown, NONE, None), None);
}

/// Section 6, rule 12, open: the arrows, Home, End, and the page keys move
/// the highlight; Enter, Space, and Alt with Up choose; Tab chooses and
/// moves on; Escape closes; a printable character types.
#[test]
fn the_keys_of_an_open_list() {
    assert_eq!(open_key(Key::Down, NONE, None), Some(OpenKey::Move(1)));
    assert_eq!(open_key(Key::Up, NONE, None), Some(OpenKey::Move(-1)));
    assert_eq!(open_key(Key::PageDown, NONE, None), Some(OpenKey::Move(10)));
    assert_eq!(open_key(Key::PageUp, NONE, None), Some(OpenKey::Move(-10)));
    assert_eq!(open_key(Key::Home, NONE, None), Some(OpenKey::First));
    assert_eq!(open_key(Key::End, NONE, None), Some(OpenKey::Last));
    assert_eq!(open_key(Key::Enter, NONE, None), Some(OpenKey::Choose));
    assert_eq!(open_key(Key::Space, NONE, Some(" ")), Some(OpenKey::Choose));
    assert_eq!(open_key(Key::Up, ALT, None), Some(OpenKey::Choose));
    assert_eq!(open_key(Key::Tab, NONE, None), Some(OpenKey::ChooseAndTab));
    assert_eq!(open_key(Key::Tab, SHIFT, None), Some(OpenKey::ChooseAndTab));
    assert_eq!(open_key(Key::Escape, NONE, None), Some(OpenKey::Close));
    assert_eq!(open_key(Key::Character('b'), NONE, Some("b")), Some(OpenKey::Type));
    assert_eq!(open_key(Key::Character('b'), CTRL, Some("b")), None);
}

/// On a compact keyboard, the shortcut key (Cmd on a Mac, Ctrl elsewhere)
/// with Up and Down stands for Home and End in an open list (ui-layer.md,
/// section 6, rule 13; panel-widgets.md, Select list).
#[test]
fn the_shortcut_arrows_go_to_the_first_and_last() {
    let command = Modifiers {
        meta: Platform::current() == Platform::Mac,
        control: Platform::current() == Platform::Other,
        ..Modifiers::default()
    };
    assert_eq!(open_key(Key::Up, command, None), Some(OpenKey::First));
    assert_eq!(open_key(Key::Down, command, None), Some(OpenKey::Last));
    let with_shift = Modifiers { shift: true, ..command };
    assert_eq!(open_key(Key::Down, with_shift, None), None);
}

/// The highlight stops at the ends, as the pattern says: it never wraps.
#[test]
fn the_highlight_stops_at_the_ends() {
    assert_eq!(moved(0, -1, 5), 0);
    assert_eq!(moved(4, 1, 5), 4);
    assert_eq!(moved(2, 10, 5), 4);
    assert_eq!(moved(8, -10, 12), 0);
    assert_eq!(moved(1, 10, 30), 11);
}

/// The options' labels the tests choose among.
fn rates() -> Vec<String> {
    ["44.1 kHz", "48 kHz", "88.2 kHz", "96 kHz", "Sine", "Saw", "Square"]
        .map(String::from)
        .into()
}

/// Type-ahead: one character finds the next option that starts with it,
/// ignoring case; the same character again steps on to the next one; a
/// string typed quickly is matched whole; a pause starts a new string.
#[test]
fn type_ahead_finds_steps_and_resets() {
    let id = UiId::panel("list").with("rate");
    let start = Instant::now();
    let soon = |ms| start + Duration::from_millis(ms);
    let options = rates();
    let mut typed = Typed::default();
    assert_eq!(typed.find(&id, "s", start, &options, 0), Some(4), "Sine");
    assert_eq!(typed.find(&id, "s", soon(100), &options, 4), Some(5), "Saw, after it");
    assert_eq!(typed.find(&id, "s", soon(200), &options, 5), Some(6), "Square");
    assert_eq!(typed.find(&id, "s", soon(300), &options, 6), Some(4), "wraps to Sine");

    let mut typed = Typed::default();
    assert_eq!(typed.find(&id, "s", start, &options, 0), Some(4));
    assert_eq!(
        typed.find(&id, "q", soon(100), &options, 4),
        Some(6),
        "\"sq\" is Square"
    );

    let mut typed = Typed::default();
    assert_eq!(typed.find(&id, "s", start, &options, 0), Some(4), "Sine");
    assert_eq!(
        typed.find(&id, "S", soon(100), &options, 4),
        Some(5),
        "\"sS\" steps as \"ss\" does"
    );

    let mut typed = Typed::default();
    assert_eq!(typed.find(&id, "9", start, &options, 0), Some(3), "96 kHz");
    assert_eq!(
        typed.find(&id, "4", soon(600), &options, 3),
        Some(0),
        "a pause: \"4\" again"
    );
    assert_eq!(
        typed.find(&id, "z", soon(700), &options, 0),
        None,
        "\"4z\" finds nothing"
    );
}

/// An option's UI ID names its index, and nothing else is an option.
#[test]
fn option_ids_name_their_index() {
    assert_eq!(option_index(&option_id(3)), Some(3));
    assert_eq!(option_index(&list_id()), None);
    assert_eq!(option_index(&UiId::panel("list").with("o3")), None);
    assert_eq!(option_index(&option_id(3).with("inside")), None);
}

/// Section 7, rule 32: a closed select is a combo box with its chosen
/// option as its value, offering Increment, Decrement, and Expand, and is
/// turned off with no options.
#[test]
fn its_node_is_a_combo_box_turned_off_with_no_options() {
    let select = Select::new("Rate", rates(), Some(1), SELECT);
    let access = select.access();
    assert_eq!(access.role(), Role::ComboBox);
    assert!(access.offers(Action::Expand) && access.offers(Action::Increment));
    assert!(!access.is_disabled());
    let node = access.node(true);
    assert_eq!(node.value(), Some("48 kHz"));
    assert_eq!(node.is_expanded(), Some(false));
    assert!(Select::new("Rate", Vec::new(), None, SELECT).access().is_disabled());
    assert_eq!(
        Select::new("Rate", rates(), Some(9), SELECT).chosen,
        None,
        "past the end"
    );
}

/// An open select's node is expanded, offers Collapse in place of Expand,
/// and names its highlight and its list.
#[test]
fn an_open_select_says_so() {
    let access = Select::new("Rate", rates(), Some(1), SELECT)
        .access()
        .opened(option_id(2), list_id());
    assert!(access.offers(Action::Collapse) && !access.offers(Action::Expand));
    assert_eq!(access.active(), Some(&option_id(2)));
    assert_eq!(access.controls(), [list_id()]);
    assert_eq!(access.node(true).is_expanded(), Some(true));
}

/// The open list for `count` options under a select at `bounds` in a
/// window 200 tall: where it is placed and how tall its scroll area is.
fn placed(count: usize, bounds: Rect) -> (Placement, f32) {
    let options = (0..count).map(|n| format!("Option {n}")).collect();
    let open = Open {
        id: UiId::panel("list").with("rate"),
        select: Select::new("Rate", options, Some(0), SELECT),
        highlight: 0,
        anchor: None,
    };
    let list = list_panel(&open, bounds, 200.0);
    let scroll = match list.children[0].height {
        Length::Fixed(height) => height,
        other => panic!("a fixed height, not {other:?}"),
    };
    (list.placement.expect("placed"), scroll)
}

/// Section 5, rule 18: the list goes under the select when it fits; when
/// it does not and there is more room above, above; otherwise under, with
/// what does not fit scrolled. Each row is 22 px (16 and 3 above and
/// below), and the list keeps 5 px of border and ring room at each end.
#[test]
fn the_list_goes_under_or_above_and_scrolls() {
    let near_top = Rect::new(Point::new(10.0, 16.0), Size::new(120.0, 24.0));
    let (at, scroll) = placed(5, near_top);
    assert_eq!(at, Placement::At(Point::new(10.0, 40.0)), "under");
    assert_eq!(scroll, 118.0, "five rows, and the ring room");

    let (at, scroll) = placed(12, near_top);
    assert_eq!(
        at,
        Placement::At(Point::new(10.0, 40.0)),
        "still under: more room there"
    );
    assert_eq!(scroll, 158.0, "the 160 px below, less its border");

    let near_bottom = Rect::new(Point::new(10.0, 150.0), Size::new(120.0, 24.0));
    let (at, _) = placed(5, near_bottom);
    assert_eq!(at, Placement::At(Point::new(10.0, 30.0)), "above, 120 tall");
}

/// The step's start is where steps begin, when it is an option; past the
/// end it is none, and the chosen option is the start again.
#[test]
fn the_steps_start_is_kept_only_inside_the_options() {
    let style = SELECT;
    let select = Select::new("Rate", rates(), Some(1), style).steps_from(Some(3));
    assert_eq!(select.start(), Some(3));
    assert_eq!(select.label(), "48 kHz", "it still shows the chosen one");
    let past = Select::new("Rate", rates(), Some(1), style).steps_from(Some(9));
    assert_eq!(past.start(), Some(1));
    assert_eq!(Select::new("Rate", rates(), None, style).start(), None);
}

/// A select whose options have words of their own is heard by them, as its
/// value and as each option, while its labels stay as they are. An option
/// without words is heard by its label.
#[test]
fn a_select_is_heard_by_its_spoken_words() {
    let labels = vec!["Scale 1, root C".to_string(), "Scale 2, root Eb".to_string()];
    let select = Select::new("Scale", labels, Some(1), SELECT);
    assert_eq!(select.words(1), "Scale 2, root Eb");
    let select = select.spoken(vec!["Scale 1, root C".into(), "Scale 2, root E flat".into()]);
    assert_eq!(select.label(), "Scale 2, root Eb");
    assert_eq!(select.words(1), "Scale 2, root E flat");
    assert_eq!(select.words(2), "", "past the end");
}

/// A select with notes shows each option's line under its label in the
/// open list, as a menu item's second line, so each row is a line taller;
/// a screen reader hears the line as the option's description, and the
/// chosen option's as the select's.
#[test]
fn an_option_note_is_a_second_line_and_its_description() {
    let mut notes = vec![String::new(); rates().len()];
    notes[0] = "Smallest".to_string();
    notes[1] = "The usual".to_string();
    let note_style = SELECT.text;
    let select = Select::new("Rate", rates(), Some(1), SELECT).notes(notes, note_style, SELECT.colour);
    assert_eq!(select.access().node(true).description(), Some("The usual"));
    let plain = Select::new("Rate", rates(), Some(1), SELECT);
    let line = note_style.size * note_style.line_height;
    assert_eq!(select.row_height(), plain.row_height() + line, "one line more");
    assert_eq!(select.note(2), None, "an empty line is none");

    let open = Open {
        id: UiId::panel("list").with("rate"),
        select,
        highlight: 0,
        anchor: None,
    };
    let first = row(&open, 0, "44.1 kHz");
    let access = first.access.as_ref().expect("the option's node");
    assert_eq!(access.node(false).description(), Some("Smallest"));
}

/// A select with a prompt shows it, in its own colour, while nothing is
/// chosen, and a screen reader hears no value then; once an option is
/// chosen, the select shows its label in the labels' colour.
#[test]
fn a_prompt_shows_until_an_option_is_chosen() {
    let quiet = Color::rgb(0.5, 0.5, 0.5);
    let shown = |select: &Select| match &select_children(select)[0].kind {
        crate::element::Kind::Text(block) => (block.text.clone(), block.colour),
        other => panic!("the label is text: {other:?}"),
    };
    let open = Select::new("Rate", rates(), None, SELECT).prompt("Choose a rate", quiet);
    assert_eq!(shown(&open), ("Choose a rate".to_string(), Some(quiet)));
    assert_eq!(open.access().node(true).value(), Some(""), "the prompt is no value");
    let chosen = Select::new("Rate", rates(), Some(1), SELECT).prompt("Choose a rate", quiet);
    assert_eq!(shown(&chosen), (rates()[1].clone(), Some(SELECT.colour)));
}

/// A separator draws a rule above its option in the open list, in the
/// list's border colour, inside the row's top padding, so the row keeps
/// its height and its key; the other rows have none. One before the first
/// option, or past the last, is none.
#[test]
fn a_separator_is_a_rule_above_its_option() {
    let select = Select::new("Rate", rates(), Some(1), SELECT).separator_before(2);
    let open = Open {
        id: UiId::panel("list").with("rate"),
        select,
        highlight: 0,
        anchor: None,
    };
    let ruled = row(&open, 2, &rates()[2]);
    assert_eq!(ruled.children.len(), 2, "the rule, then the row");
    let rule = &ruled.children[0];
    let line = SELECT.border_width.max(1.0);
    assert_eq!(rule.height, Length::Fixed(line));
    assert_eq!(rule.look.background, Some(SELECT.list_border));
    let inner = &ruled.children[1];
    assert_eq!(inner.key.as_ref().map(ToString::to_string).as_deref(), Some("o2"));
    assert_eq!(inner.padding.top + line, SELECT.row_padding_y, "the same height");
    let plain = row(&open, 1, &rates()[1]);
    assert_eq!(plain.key.as_ref().map(ToString::to_string).as_deref(), Some("o1"));
    assert_eq!(
        Select::new("Rate", rates(), None, SELECT).separator_before(0).separator,
        None
    );
    assert_eq!(
        Select::new("Rate", rates(), None, SELECT)
            .separator_before(rates().len())
            .separator,
        None
    );
}
