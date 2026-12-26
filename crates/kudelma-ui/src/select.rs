//! The runtime's select and its open list (ui-layer.md, section 5, rule
//! 18; section 6, rule 12; section 7, rule 32; the WAI-ARIA select-only
//! combobox pattern).
//!
//! A select shows its chosen option. The app gives the options' labels and
//! which is chosen, and keeps the choice; a choice reaches it as
//! [`App::chose`](crate::App::chose). Everything else is the runtime's:
//!
//! - **The open list** is a panel of the runtime's, in the Overlays layer,
//!   added to the view while the select is open ([`list_panel`]), placed
//!   under the select, or above it when there is more room there, and
//!   scrolling when its options do not fit.
//! - **Focus stays on the select.** The highlight is the list's own
//!   ([`Open`]), and the select's node names it as its active descendant.
//! - **The keys** are the pattern's ([`closed_key`], [`open_key`]), with
//!   type-ahead ([`Typed`]).
//! - **It closes on its own, with no choice,** when the select leaves the
//!   layout, scrolls out of view, loses focus, has an overlay opened over
//!   it, or its options change.

use crate::access::{Access, Action, Role, States, Value};
use crate::element::{Element, IconLook, Length, Padding, Placement, ScrollStyle, ShadowStyle};
use crate::glyph::Glyph;
use crate::widget::{Cx, Effect, KeyPress};
use kudelma_ui_core::{Color, Key, Modifiers, Point, Rect, TextStyle, UiId};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How a select and its list look: the app fills it from its tokens, as it
/// fills [`ScrollStyle`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectStyle {
    /// The labels' size and weight, in the select and in the list.
    pub text: TextStyle,
    /// The labels' colour.
    pub colour: Color,
    /// The select's fill.
    pub background: Color,
    /// The select's fill under the pointer, or `None` to keep
    /// [`background`](Self::background).
    pub hovered: Option<Color>,
    /// How the select's box stands: sunk, as a value box's well is, or
    /// flat (visual-system.md, Selects).
    pub relief: crate::paint::Relief,
    /// The select's border colour.
    pub border: Color,
    /// The width of the select's and the list's borders.
    pub border_width: f32,
    /// The radius of the select's and the list's corners.
    pub radius: f32,
    /// The room between the select's border and its label, across.
    pub padding_x: f32,
    /// The room between the select's border and its label, up and down.
    pub padding_y: f32,
    /// The colour of the mark that says it opens, and of the chosen
    /// option's check mark. It needs 3:1 against its fill (SC 1.4.11).
    pub mark: Color,
    /// The list's fill: the menu's.
    pub list_background: Color,
    /// The list's border colour.
    pub list_border: Color,
    /// The highlighted option's fill: the hovered row's.
    pub highlight: Color,
    /// The list's shadow: the menu's.
    pub shadow: Option<ShadowStyle>,
    /// The list's scroll bar, when its options do not fit.
    pub scroll: ScrollStyle,
    /// The size of the mark that says it opens, and of the chosen
    /// option's check mark, in logical pixels.
    pub mark_size: f32,
    /// The room between a label and the mark beside it.
    pub mark_gap: f32,
    /// The room before and after an option's row content in the list.
    pub row_padding_x: f32,
    /// The room above and below an option's label in the list.
    pub row_padding_y: f32,
}

/// What a select shows, for [`Element::select`](crate::Element::select):
/// its name, its options' labels, and which one is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Select {
    pub(crate) name: String,
    /// The options' labels, shared: a select is cloned into the layout, and
    /// a panel of many selects can hand each the same list, so a clone
    /// copies no label.
    pub(crate) options: Arc<[String]>,
    /// The options' words for a screen reader, or empty when they are the
    /// labels.
    pub(crate) spoken: Arc<[String]>,
    pub(crate) chosen: Option<usize>,
    pub(crate) from: Option<usize>,
    pub(crate) style: SelectStyle,
    pub(crate) in_cell: bool,
    /// A line under each option's label in the open list, with its style
    /// and colour, or none.
    pub(crate) notes: Option<Notes>,
    /// What the select shows while nothing is chosen, and its colour, or
    /// none ([`Select::prompt`]).
    pub(crate) prompt: Option<(String, Color)>,
    /// The option with a rule above it in the open list, or none
    /// ([`Select::separator_before`]).
    pub(crate) separator: Option<usize>,
    /// What each option stands for, told to the app in place of its row, or
    /// empty for the row itself ([`Select::standing_for`]).
    pub(crate) places: Arc<[usize]>,
    /// An icon before each option's label, or none ([`Select::icons`]).
    pub(crate) icons: Option<OptionIcons>,
}

/// The icons before the options' labels ([`Select::icons`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OptionIcons {
    /// One icon for each option.
    looks: Arc<[IconLook]>,
    /// The side of each, in logical pixels.
    size: f32,
    /// The room between an icon and its label.
    gap: f32,
}

/// The lines under the options' labels in an open list ([`Select::notes`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Notes {
    /// One line for each option.
    lines: Arc<[String]>,
    /// Their text style.
    text: TextStyle,
    /// Their colour.
    colour: Color,
}

impl Select {
    /// A select named `name` for a screen reader, offering `options`, with
    /// `chosen` chosen, or none, drawn in `style`. A chosen index past the
    /// end is none.
    pub fn new(name: impl Into<String>, options: Vec<String>, chosen: Option<usize>, style: SelectStyle) -> Self {
        Self::shared(name, options.into(), chosen, style)
    }

    /// [`Select::new`] with a list of options that other selects can share,
    /// such as every card's Source select in a long list: building them
    /// copies no label.
    pub fn shared(name: impl Into<String>, options: Arc<[String]>, chosen: Option<usize>, style: SelectStyle) -> Self {
        let chosen = chosen.filter(|index| *index < options.len());
        Self {
            name: name.into(),
            options,
            spoken: Arc::new([]),
            chosen,
            from: None,
            style,
            in_cell: false,
            notes: None,
            prompt: None,
            separator: None,
            places: Arc::new([]),
            icons: None,
        }
    }

    /// Draws an icon before each option's label, one for each, `size` across
    /// and `gap` from the label, in the select and in its open list. The
    /// highlighted option's takes its label's colour. The label says what an
    /// icon shows, so an icon is no node and has no words.
    #[must_use]
    pub fn icons(mut self, looks: Vec<IconLook>, size: f32, gap: f32) -> Self {
        debug_assert_eq!(looks.len(), self.options.len(), "each option has its icon");
        self.icons = Some(OptionIcons {
            looks: looks.into(),
            size,
            gap,
        });
        self
    }

    /// `label` with the icon of the option at `index` before it, if the
    /// options have icons. A `lit` one has the label's colour.
    fn with_icon(&self, index: Option<usize>, label: Element, lit: bool) -> Element {
        let icon = self
            .icons
            .as_ref()
            .and_then(|icons| Some((icons, *icons.looks.get(index?)?)));
        let Some((icons, mut look)) = icon else {
            return label;
        };
        if lit {
            look.colour = self.style.colour;
        }
        let line = self.style.text.size * self.style.text.line_height;
        let icon = Element::column([Element::icon(look, icons.size)]).padding(Padding {
            top: ((line - icons.size) / 2.0).max(0.0),
            ..Padding::default()
        });
        Element::row([icon, label]).spacing(icons.gap)
    }

    /// Tells the app `places[row]` when row `row` is chosen, in place of the
    /// row. For a list that leaves some choices out: a pick means what its row
    /// says, even when the app's value has moved since the list was laid out.
    #[must_use]
    pub fn standing_for(mut self, places: &[usize]) -> Self {
        self.places = places.into();
        self
    }

    /// Makes it a cell of a grid (ui-layer.md, section 6, rule 12, In a
    /// grid; the WAI-ARIA data grid pattern's "widget in a cell"): while
    /// closed, it leaves the arrows, Home, End, Page Up, Page Down, Space,
    /// and type-ahead to the grid around it, and only Enter, F2, and Alt
    /// with Down open its list on the chosen option. Open, its keys are a
    /// select's as always, and Escape closes it back to the cell.
    #[must_use]
    pub fn in_cell(mut self) -> Self {
        self.in_cell = true;
        self
    }

    /// Starts its steps at `from` in place of the chosen option, when it is
    /// one of the options (ui-layer.md, section 5, rule 18, the step's
    /// start): the list opens with it highlighted, and a screen reader's
    /// Increment and Decrement step from it. The select still shows the
    /// chosen option. Preferences gives a device that failed to open, so a
    /// step never lands on it again.
    #[must_use]
    pub fn steps_from(mut self, from: Option<usize>) -> Self {
        self.from = from.filter(|index| *index < self.options.len());
        self
    }

    /// Says each option as `words` says it, one for each option, where its
    /// label has a short form that is not read well: "root E flat" for
    /// "root Eb".
    #[must_use]
    pub fn spoken(mut self, words: Vec<String>) -> Self {
        debug_assert_eq!(words.len(), self.options.len(), "each option has its words");
        self.spoken = words.into();
        self
    }

    /// Shows `lines` under the options' labels in the open list, one for
    /// each option, in `text` and `colour`, as a menu item's second line
    /// does: what each choice does, where the label alone does not say it.
    /// A screen reader hears each line as its option's description.
    #[must_use]
    pub fn notes(mut self, lines: Vec<String>, text: TextStyle, colour: Color) -> Self {
        debug_assert_eq!(lines.len(), self.options.len(), "each option has its line");
        self.notes = Some(Notes {
            lines: lines.into(),
            text,
            colour,
        });
        self
    }

    /// Shows `text` in `colour`, a quiet one, while no option is chosen, as
    /// a field's placeholder does, so a question not yet answered reads as
    /// one and not as an empty box. A screen reader hears no value then,
    /// as for any select with nothing chosen: the prompt is a picture of
    /// that, not a choice.
    #[must_use]
    pub fn prompt(mut self, text: impl Into<String>, colour: Color) -> Self {
        self.prompt = Some((text.into(), colour));
        self
    }

    /// Draws a rule above the option at `index` in the open list, in the
    /// list's border colour, as a menu's separator does: the options after
    /// it leave the usual path. The rule sits in the row's top padding, so
    /// every row keeps its height, and it is no node: a screen reader meets
    /// the options as before.
    #[must_use]
    pub fn separator_before(mut self, index: usize) -> Self {
        self.separator = Some(index).filter(|index| *index > 0 && *index < self.options.len());
        self
    }

    /// The line under the option at `index`, if it has one.
    fn note(&self, index: usize) -> Option<&str> {
        let notes = self.notes.as_ref()?;
        notes
            .lines
            .get(index)
            .map(String::as_str)
            .filter(|line| !line.is_empty())
    }

    /// What a screen reader hears for the option at `index`.
    pub(crate) fn words(&self, index: usize) -> &str {
        (self.spoken.get(index).or_else(|| self.options.get(index))).map_or("", String::as_str)
    }

    /// Where its steps start, and where its list opens: the step's start
    /// when the app gave one, otherwise the chosen option.
    pub(crate) fn start(&self) -> Option<usize> {
        self.from.or(self.chosen)
    }

    /// The chosen option's label, or nothing.
    pub(crate) fn label(&self) -> &str {
        self.chosen.map_or("", |index| self.options[index].as_str())
    }

    /// The select's node (section 7, rule 32): a combo box with the chosen
    /// option as its value, and its line as the description when the
    /// options have lines, offering Increment, Decrement, and Expand, and
    /// turned off when it has no options (section 5, rule 18).
    pub(crate) fn access(&self) -> Access {
        let states = States {
            disabled: self.options.is_empty(),
            expanded: Some(false),
            ..States::default()
        };
        let access = Access::new(Role::ComboBox, self.name.clone())
            .value(Value::Text(
                self.chosen
                    .map_or_else(String::new, |index| self.words(index).to_owned()),
            ))
            .action(Action::Increment)
            .action(Action::Decrement)
            .action(Action::Expand)
            .states(states);
        // The chosen option's line, when the options have them, as the
        // description: what the choice does.
        match self.chosen.and_then(|index| self.note(index)) {
            Some(line) => access.description(line),
            None => access,
        }
    }

    /// The height of one option's row in the list.
    fn row_height(&self) -> f32 {
        let note = self
            .notes
            .as_ref()
            .map_or(0.0, |notes| notes.text.size * notes.text.line_height);
        self.style.text.size * self.style.text.line_height + note + 2.0 * self.style.row_padding_y
    }
}

/// How far Page Up and Page Down move the highlight (the pattern's ten).
const PAGE: usize = 10;

/// How soon a character must follow the last to join its type-ahead
/// string.
const TYPE_AHEAD: Duration = Duration::from_millis(500);

/// The key of the panel that holds a select's open list.
pub(crate) const LIST_PANEL: &str = "kudelma-ui.select-list";

/// The UI ID of the open list's root, the list box.
pub(crate) fn list_id() -> UiId {
    UiId::panel(LIST_PANEL).with("list")
}

/// The UI ID of the option at `index` in the open list. The list closes
/// when its options change, so an option keeps its index for as long as
/// the list is open, and the index names it (section 4, rule 3's reason
/// does not reach a list that never changes while it shows).
pub(crate) fn option_id(index: usize) -> UiId {
    list_id().with("options").with(format!("o{index}"))
}

/// The index of the option `id` names in the open list, if it is one.
pub(crate) fn option_index(id: &UiId) -> Option<usize> {
    let parent = list_id().with("options");
    if !id.is_under(&parent) || id.keys().len() != parent.keys().len() + 1 {
        return None;
    }
    match id.keys().last()? {
        kudelma_ui_core::IdKey::Name(name) => name.strip_prefix('o')?.parse().ok(),
        _ => None,
    }
}

/// A select's open list: which select, what it offered when it opened, and
/// the highlight.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Open {
    /// The select.
    pub(crate) id: UiId,
    /// What it showed when it opened. The list closes when the options
    /// change.
    pub(crate) select: Select,
    /// The highlighted option.
    pub(crate) highlight: usize,
    /// Where the select was, and the window's height, when the list was
    /// last built: the list is built again when either changes.
    pub(crate) anchor: Option<(Rect, f32)>,
}

/// What a key does to a closed select (section 6, rule 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closed {
    /// Open the list with the chosen option highlighted.
    OpenOnChosen,
    /// Open the list on the first option.
    OpenOnFirst,
    /// Open the list on the last option.
    OpenOnLast,
    /// Open the list on the option the typed text finds.
    Type,
}

/// What a key does to an open list (section 6, rule 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenKey {
    /// Move the highlight by this many options, stopping at the ends.
    Move(isize),
    /// Highlight the first option.
    First,
    /// Highlight the last option.
    Last,
    /// Choose the highlighted option and close the list.
    Choose,
    /// Choose the highlighted option, close the list, and let Tab move the
    /// focus on.
    ChooseAndTab,
    /// Close the list with no choice.
    Close,
    /// Move the highlight to the option the typed text finds.
    Type,
}

/// True when `text` is something a key types: one or more characters, none
/// of them a control character.
fn typed(text: Option<&str>) -> bool {
    text.is_some_and(|text| !text.is_empty() && !text.chars().any(char::is_control))
}

/// What `key` with `modifiers`, typing `text`, does to a closed select, by
/// the pattern: Down, Alt with Down, Enter, and Space open it on the chosen
/// option; Up and Home on the first; End on the last; a printable character
/// opens it on what it types. `None` for any other key.
pub(crate) fn closed_key(key: Key, modifiers: Modifiers, text: Option<&str>) -> Option<Closed> {
    let alt_only = modifiers.alt && !(modifiers.control || modifiers.meta || modifiers.shift);
    Some(match key {
        Key::Down | Key::Enter | Key::Space if modifiers.none() => Closed::OpenOnChosen,
        Key::Down if alt_only => Closed::OpenOnChosen,
        Key::Up | Key::Home if modifiers.none() => Closed::OpenOnFirst,
        Key::End if modifiers.none() => Closed::OpenOnLast,
        _ if !(modifiers.control || modifiers.alt || modifiers.meta) && typed(text) => Closed::Type,
        _ => return None,
    })
}

/// What `key` with `modifiers` does to a closed select in a grid's cell
/// ([`Select::in_cell`]): Enter and F2, the grid pattern's keys to edit a
/// cell, and Alt with Down, the select's own, open it on the chosen option.
/// `None` for any other key, which the grid around it takes.
pub(crate) fn cell_key(key: Key, modifiers: Modifiers) -> Option<Closed> {
    let alt_only = modifiers.alt && !(modifiers.control || modifiers.meta || modifiers.shift);
    match key {
        Key::Enter | Key::F2 if modifiers.none() => Some(Closed::OpenOnChosen),
        Key::Down if alt_only => Some(Closed::OpenOnChosen),
        _ => None,
    }
}

/// What `key` with `modifiers`, typing `text`, does to an open list, by the
/// pattern, and the shortcut key (Cmd on a Mac, Ctrl elsewhere) with Up or
/// Down for Home and End, which a compact keyboard lacks. `None` for any
/// other key, which goes on.
pub(crate) fn open_key(key: Key, modifiers: Modifiers, text: Option<&str>) -> Option<OpenKey> {
    let alt_only = modifiers.alt && !(modifiers.control || modifiers.meta || modifiers.shift);
    let shift_only = modifiers.shift && !(modifiers.control || modifiers.alt || modifiers.meta);
    let command = modifiers.shortcut() && !(modifiers.alt || modifiers.shift);
    Some(match key {
        Key::Up if command => OpenKey::First,
        Key::Down if command => OpenKey::Last,
        Key::Down if modifiers.none() => OpenKey::Move(1),
        Key::Up if modifiers.none() => OpenKey::Move(-1),
        Key::PageDown if modifiers.none() => OpenKey::Move(PAGE as isize),
        Key::PageUp if modifiers.none() => OpenKey::Move(-(PAGE as isize)),
        Key::Home if modifiers.none() => OpenKey::First,
        Key::End if modifiers.none() => OpenKey::Last,
        Key::Enter | Key::Space if modifiers.none() => OpenKey::Choose,
        Key::Up if alt_only => OpenKey::Choose,
        Key::Tab if modifiers.none() || shift_only => OpenKey::ChooseAndTab,
        Key::Escape if modifiers.none() => OpenKey::Close,
        _ if !(modifiers.control || modifiers.alt || modifiers.meta) && typed(text) => OpenKey::Type,
        _ => return None,
    })
}

/// `from` moved by `by` among `count` options, stopping at the ends.
pub(crate) fn moved(from: usize, by: isize, count: usize) -> usize {
    let last = count.saturating_sub(1);
    from.saturating_add_signed(by).min(last)
}

/// The text typed into a select's type-ahead, and when its last character
/// came.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Typed {
    at: Option<(UiId, String, Instant)>,
}

impl Typed {
    /// Adds `text`, typed on the select `id` at `now`, and returns the
    /// option it finds among `options` from the one at `from`, if any.
    /// Characters within 500 ms of each other build one string, which is
    /// matched from `from` on; a new string, and one character typed again
    /// and again, look from the option after `from`, so a repeated
    /// character steps through the options that start with it. The match
    /// ignores case and wraps past the end.
    pub(crate) fn find(
        &mut self,
        id: &UiId,
        text: &str,
        now: Instant,
        options: &[String],
        from: usize,
    ) -> Option<usize> {
        let joins = self
            .at
            .as_ref()
            .is_some_and(|(on, _, last)| on == id && now.saturating_duration_since(*last) < TYPE_AHEAD);
        let string = match self.at.take() {
            Some((_, mut string, _)) if joins => {
                string.push_str(text);
                string
            }
            _ => text.to_owned(),
        };
        // Case is ignored here too, so "b" then "B" steps as "bb" does.
        let folded = string.to_lowercase();
        let mut chars = folded.chars();
        let first = chars.next();
        let repeated = folded.chars().count() > 1 && chars.all(|c| Some(c) == first);
        let (needle, start) = if string.chars().count() == 1 || repeated {
            (first.map(String::from).unwrap_or_default(), from + 1)
        } else {
            (string.clone(), from)
        };
        self.at = Some((id.clone(), string, now));
        let needle = needle.to_lowercase();
        let count = options.len();
        (0..count)
            .map(|step| (start + step) % count.max(1))
            .find(|index| options[*index].to_lowercase().starts_with(&needle))
    }
}

/// The open list's panel: the list box, placed under the select at
/// `bounds`, or above it when the room below is short and there is more
/// above, in a window of height `window`. It is as wide as the select or
/// its widest option, as tall as its options up to the room it has, and
/// scrolls beyond that.
pub(crate) fn list_panel(open: &Open, bounds: Rect, window: f32) -> Element {
    let style = &open.select.style;
    let rows: Vec<Element> = open
        .select
        .options
        .iter()
        .enumerate()
        .map(|(index, label)| row(open, index, label))
        .collect();
    let count = rows.len();
    let frame = 2.0 * (style.border_width + style.scroll.ring);
    let content = count as f32 * open.select.row_height() + frame;
    let below = (window - (bounds.y + bounds.height)).max(0.0);
    let above = bounds.y.max(0.0);
    let (height, at) = if content <= below || below >= above {
        let height = content.min(below.max(open.select.row_height() + frame));
        (height, Point::new(bounds.x, bounds.y + bounds.height))
    } else {
        let height = content.min(above);
        (height, Point::new(bounds.x, bounds.y - height))
    };
    let scroll = Element::scroll(Element::column(rows).width(Length::FILL), style.scroll)
        .key("options")
        .width(Length::FILL)
        .height(Length::Fixed((height - 2.0 * style.border_width).max(0.0)))
        .access(Access::new(Role::ScrollView, open.select.name.clone()))
        .passive();
    let mut list = Element::column([scroll])
        .key("list")
        .min_width(bounds.width)
        .background(style.list_background)
        .border(style.border_width, style.list_border)
        .radius(style.radius)
        .clip()
        .access(Access::new(Role::ListBox, open.select.name.clone()).size_of_set(count))
        .placed(Placement::At(at));
    if let Some(shadow) = style.shadow {
        list = list.shadow(shadow);
    }
    list
}

/// The row of the option at `index`, labelled `label`: its tick when it is
/// the chosen one, its label, and the highlight's fill when highlighted.
fn row(open: &Open, index: usize, label: &str) -> Element {
    let style = &open.select.style;
    let mark = style.mark_size;
    let tick = if open.select.chosen == Some(index) {
        Element::glyph(Glyph::Tick(style.mark), mark)
    } else {
        Element::space(Length::Fixed(mark), Length::Fixed(mark))
    };
    let lift = ((style.text.size * style.text.line_height - mark) / 2.0).max(0.0);
    let tick = Element::column([tick]).padding(Padding {
        top: lift,
        ..Padding::default()
    });
    let highlighted = index == open.highlight;
    let label = Element::text(label, style.text).colour(style.colour);
    let mut words = vec![open.select.with_icon(Some(index), label, highlighted)];
    let note = open.select.note(index);
    if let (Some(line), Some(notes)) = (note, open.select.notes.as_ref()) {
        words.push(Element::text(line, notes.text).colour(notes.colour));
    }
    let mut access = Access::new(Role::ListBoxOption, open.select.words(index))
        .states(States {
            selected: highlighted,
            ..States::default()
        })
        .position_in_set(index)
        .action(Action::Click);
    if let Some(line) = note {
        access = access.description(line);
    }
    let rule = (open.select.separator == Some(index)).then_some(style.border_width.max(1.0));
    let mut row = Element::row([tick, Element::column(words)])
        .key(format!("o{index}"))
        .width(Length::FILL)
        .spacing(style.mark_gap)
        .padding(Padding {
            top: style.row_padding_y - rule.unwrap_or(0.0),
            bottom: style.row_padding_y,
            left: style.row_padding_x,
            right: style.row_padding_x,
        })
        .access(access);
    if highlighted {
        row = row.background(style.highlight);
    }
    match rule {
        // The rule takes its height from the row's top padding.
        Some(height) => Element::column([
            Element::space(Length::FILL, Length::Fixed(height)).background(style.list_border),
            row,
        ])
        .width(Length::FILL),
        None => row,
    }
}

/// The select element itself: its chosen label filling the box, and the
/// mark that says it opens at its right, in the select's border and fill.
pub(crate) fn select_children(select: &Select) -> Vec<Element> {
    let style = &select.style;
    let label = match (&select.prompt, select.chosen) {
        (Some((prompt, colour)), None) => Element::text(prompt.clone(), style.text).colour(*colour),
        _ => {
            let label = Element::text(select.label(), style.text).colour(style.colour);
            select.with_icon(select.chosen, label, false)
        }
    }
    .width(Length::FILL);
    let lift = ((style.text.size * style.text.line_height - style.mark_size) / 2.0).max(0.0);
    let mark = Element::column([Element::glyph(Glyph::Opens(style.mark), style.mark_size)]).padding(Padding {
        top: lift,
        ..Padding::default()
    });
    vec![label, mark]
}

/// What the open list's panel is built from: the list, the select's place,
/// and the window's height, so the panel is built again when any changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListModel {
    /// The open list.
    pub(crate) open: Open,
    /// Where the select is in the window.
    pub(crate) bounds: Rect,
    /// The window's height.
    pub(crate) window: f32,
}

/// Builds the open list's panel from its model.
pub(crate) fn build_list(model: &ListModel) -> Element {
    list_panel(&model.open, model.bounds, model.window)
}

impl<A: crate::App> crate::Panels<'_, A> {
    /// Opens the list of the select `id`, showing `select`, with the option
    /// at `highlight` highlighted and brought into view.
    pub(crate) fn open_select(&mut self, id: &UiId, select: Select, highlight: usize) {
        let highlight = highlight.min(select.options.len().saturating_sub(1));
        self.window.select = Some(Open {
            id: id.clone(),
            select,
            highlight,
            anchor: None,
        });
        self.window.reveal = Some(option_id(highlight));
        self.window.select_changed = true;
        self.window.select_reported = true;
    }

    /// Closes the open list, if any, with no choice.
    pub(crate) fn close_select(&mut self) {
        if self.window.select.take().is_some() {
            self.window.select_changed = true;
            self.window.select_reported = true;
        }
    }

    /// Moves the open list's highlight to `index`, brought into view.
    pub(crate) fn highlight_option(&mut self, index: usize) {
        if let Some(open) = self.window.select.as_mut() {
            let index = index.min(open.select.options.len().saturating_sub(1));
            if open.highlight != index {
                open.highlight = index;
                self.window.select_changed = true;
                self.window.select_reported = true;
            }
            self.window.reveal = Some(option_id(index));
        }
    }

    /// Chooses the option at `index` of `select`, whose UI ID is `id`,
    /// telling the app on the next turn when it differs from the chosen
    /// one, or always while a step's start is set: then a choice of the
    /// chosen option means going back to it, as to the device that plays
    /// after another failed (section 5, rule 18, the step's start).
    pub(crate) fn choose_option(&self, id: &UiId, select: &Select, index: usize) {
        if (select.chosen != Some(index) || select.from.is_some())
            && let Some(message) = self.app.chose(id, select.places.get(index).copied().unwrap_or(index))
        {
            self.waker.send(message);
        }
    }

    /// Chooses the open list's highlighted option and closes the list.
    pub(crate) fn choose_highlighted(&mut self) {
        if let Some(open) = self.window.select.clone() {
            self.choose_option(&open.id, &open.select, open.highlight);
            self.close_select();
        }
    }
}

// The select's parts in the runtime's widget list (`crate::widget`).

/// Paints nothing: a select is a row, so its box is its look, and its
/// label and its V are elements inside it, each drawn as its own kind.
pub(crate) fn paint(
    _select: &Select,
    _bounds: Rect,
    _clip: Rect,
    _painter: &mut dyn crate::paint::TextPainter,
    _style: &crate::paint::PanelStyle,
) {
}

/// The WAI-ARIA select-only combobox pattern's keys on a focused select
/// (section 6, rule 12), at the key route's early step: a focused select's
/// own keys come before hover text, Tab, and the keys an element around it
/// takes first. Closed, the keys that open it open its list on the chosen,
/// the first, or the last option, or on what type-ahead finds. Open, they
/// move the highlight, choose, or close; Tab chooses and is not taken, so
/// it moves the focus on after. Asks only that the select is in the layer
/// that takes input, and has options.
pub(crate) fn key_first(select: &Select, cx: &mut Cx<'_>, press: &KeyPress<'_>) -> bool {
    let (key, modifiers, text) = (press.key, press.modifiers, press.text);
    let (Some(now), true) = (cx.now, cx.gate.in_layer) else {
        return false;
    };
    if select.options.is_empty() {
        return false;
    }
    let id = cx.id;
    let count = select.options.len();
    let open = cx.lasting.open.filter(|open| &open.id == id);
    match open {
        None => {
            let action = if select.in_cell {
                cell_key(key, modifiers)
            } else {
                closed_key(key, modifiers, text)
            };
            let Some(action) = action else {
                return false;
            };
            let at = match action {
                Closed::OpenOnChosen => select.start().unwrap_or(0),
                Closed::OpenOnFirst => 0,
                Closed::OpenOnLast => count - 1,
                Closed::Type => {
                    let from = select.start().unwrap_or(count - 1);
                    cx.lasting
                        .typed
                        .find(id, text.unwrap_or_default(), now, &select.options, from)
                        .unwrap_or(from.min(count - 1))
                }
            };
            cx.effects.push(Effect::Open {
                id: id.clone(),
                select: Box::new(select.clone()),
                at,
            });
        }
        Some(open) => {
            let Some(action) = open_key(key, modifiers, text) else {
                return false;
            };
            let effect = match action {
                OpenKey::Move(by) => Effect::Highlight(moved(open.highlight, by, count)),
                OpenKey::First => Effect::Highlight(0),
                OpenKey::Last => Effect::Highlight(count - 1),
                OpenKey::Choose => Effect::Choose,
                OpenKey::ChooseAndTab => {
                    cx.effects.push(Effect::Choose);
                    return false;
                }
                OpenKey::Close => Effect::Close,
                OpenKey::Type => {
                    let found =
                        cx.lasting
                            .typed
                            .find(id, text.unwrap_or_default(), now, &open.select.options, open.highlight);
                    match found {
                        Some(found) => Effect::Highlight(found),
                        None => return true,
                    }
                }
            };
            cx.effects.push(effect);
        }
    }
    true
}

/// Its label and its V side by side, at the top.
pub(crate) fn arrange(_select: &Select) -> crate::layout::Arrange {
    crate::layout::Arrange::Labelled
}

/// Takes no key at the later step: its keys come at the early one.
pub(crate) fn key(_select: &Select, _cx: &mut Cx<'_>, _press: &KeyPress<'_>) -> bool {
    false
}

/// Takes no step here: a select's Increment and Decrement go with its
/// Expand and Collapse in the runtime's `select_action`, which also takes
/// a Click on an option of its open list.
pub(crate) fn step(_select: &Select, _cx: &mut Cx<'_>, _up: bool) -> bool {
    false
}

/// Opens the list for a left press on the select, on its chosen option,
/// unless it is turned off or has no options, when the press goes on. It
/// does not ask its layer, as the pointer's hit test already chose it. A
/// press on an open select never comes here: it is outside the list,
/// which closes.
pub(crate) fn press(select: &Select, cx: &mut Cx<'_>, _bounds: Rect, _point: Point) -> bool {
    if cx.gate.off || select.options.is_empty() {
        return false;
    }
    cx.effects.push(Effect::Open {
        id: cx.id.clone(),
        select: Box::new(select.clone()),
        at: select.start().unwrap_or(0),
    });
    true
}

/// True: a press on a select opens its list, never a drag source's drag.
pub(crate) fn grabs(_select: &Select) -> bool {
    true
}

/// A select of three options with the second chosen, for the tests that
/// check every widget kind.
#[cfg(test)]
pub(crate) fn sample() -> Box<Select> {
    Box::new(Select::new(
        "Wave",
        vec!["Sine".to_owned(), "Saw".to_owned(), "Square".to_owned()],
        Some(1),
        tests::SELECT,
    ))
}

#[cfg(test)]
pub(crate) mod tests;
