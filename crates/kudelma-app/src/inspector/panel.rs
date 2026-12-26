//! The inspector as a panel of `kudelma-ui`'s Panels layer (plan 3.2, row 4,
//! part 4d), in the right column's slot of the root panel, below the
//! column's tabs, while the Inspector tab is open and the Outline is not
//! jumping ([`App::inspector_ours`]). It draws every variant: patch info
//! when nothing is selected, the count of a selection of several, a
//! module's, a slot's, a sub-patch's, and an unknown module's rows, a
//! sub-patch's port tile, and nothing for a module that went. The tabs, the
//! modulation matrix, and the Outline are `kudelma-ui` panels too (row 4e).
//!
//! Each part keeps the UI ID it had: the scroll container is keyed by what
//! the inspector shows (`inspector/patch`, `inspector/several`,
//! `inspector/<tile>`), so the parts nest under it as before. Drawn from
//! the same plain-data model as the UI snapshot and its accessibility items
//! (ui-layer.md, section 7, rule 1).

use super::{Inspector, ids};
use crate::App;
use crate::matrix::Tab;
use crate::pane::edit::inspect::{FieldRow, ItemRow, ItemRows, Row};
use crate::patch_info::PatchRows;
use crate::style::SunkField;
use crate::style::{self, Role as ButtonRole};
use kudelma_ui::access::{Access, Action, Role, States};
use kudelma_ui::{Align, Element, Layer, Length, Select, SelectStyle, View};
use kudelma_ui_core::{Color, Key, KeyEvent, UiId};

/// The keys the tags take, as one toolbar stop, with Escape (the WAI-ARIA
/// toolbar pattern, as in Your patches).
const TAG_KEYS: [Key; 5] = [Key::Left, Key::Right, Key::Home, Key::End, Key::Escape];

/// The key each of patch info's stops takes first: Escape gives the keys
/// back to the canvas, as from the toolbar, and from a field.
const ESCAPE: [Key; 1] = [Key::Escape];

/// The UI ID of the inspector's panel.
pub(crate) fn inspector_id() -> UiId {
    UiId::panel("inspector")
}

/// Everything the panel shows, so the runtime builds it again only when
/// this changes.
#[derive(Debug, Clone, PartialEq)]
struct Panel {
    /// What the inspector shows: one of the variants this panel draws.
    model: Inspector,
    /// Patch info's Authors box as typed, while it has focus; the stored
    /// authors, one per line, otherwise (ui-layer.md, section 8, rule 7).
    authors: String,
    /// The look of the column's text, fields, and buttons.
    looks: Looks,
    /// The look of a module's rows.
    rows: rows::Looks,
    /// The row a dragged output is over, while one is dragged.
    drop_row: Option<(u32, usize)>,
    /// A selected sub-patch's Authors box as typed, while it has focus;
    /// its saved authors otherwise.
    part_authors: String,
}

/// The colours the inspector is painted in, from the style tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Looks {
    text: Color,
    quiet: Color,
    rule: Color,
    chip: style::DialogLook,
    field: style::FieldLook,
    /// The warning outline of a field whose text is refused.
    danger: Color,
}

impl App {
    /// Whether the runtime draws the inspector now: its tab is open, no
    /// jump list covers it. The one answer the view, the stops, Tab, and
    /// the tree read, so the column is drawn, focused, and reported only
    /// while it shows.
    pub(crate) fn inspector_ours(&self) -> bool {
        self.sidebar_open && self.right_tab == Tab::Inspector && !self.session.outline.has_jump()
    }

    /// Whether the inspector's panel owns the input: it is the runtime's,
    /// and nothing is open over the canvas. Under an overlay it is drawn
    /// but inert: its parts take no click and no focus (ui-layer.md,
    /// section 7, rule 24).
    pub(crate) fn inspector_owns(&self) -> bool {
        self.inspector_ours() && self.input_owner() == crate::input_owner::InputOwner::Canvas
    }

    /// Adds the inspector's panel to the runtime's view, while it is the
    /// runtime's.
    pub(crate) fn inspector_panel(&self, view: &mut View) {
        if !self.inspector_ours() {
            return;
        }
        let looks = Looks {
            text: crate::style::TEXT,
            quiet: crate::style::QUIET,
            rule: crate::style::EDGE,
            chip: crate::style::CHIP,
            field: crate::style::FIELD,
            danger: crate::style::ERROR_TEXT,
        };
        let mut small_select = crate::style::select();
        small_select.text = style::SMALL_TEXT;
        small_select.padding_y = style::SPACE_HAIR;
        small_select.padding_x = style::SPACE_SMALL;
        let rows = rows::Looks {
            text: looks.text,
            quiet: looks.quiet,
            field: looks.field,
            select: crate::style::select(),
            small_select,
            danger: crate::style::ERROR_TEXT,
            drop: crate::style::SELECTION,
            card_fill: crate::style::CARD_FILL,
        };
        let dragging = self.session.gestures.assign_drag().is_some() && !self.session.learn.is_on();
        let model = self.inspector_model();
        let part_authors = match &model {
            Inspector::SubPatch(sub) => self
                .session
                .patch_info
                .part_authors(sub.id)
                .map_or_else(|| sub.authors.join("\n"), ToString::to_string),
            _ => String::new(),
        };
        let panel = Panel {
            model,
            authors: self.session.patch_info.authors.clone(),
            looks,
            rows,
            drop_row: self.session.gestures.drop_row().filter(|_| dragging),
            part_authors,
        };
        view.panel_with(inspector_id(), Layer::Panels, panel, build);
    }

    /// The message for a click on a button of the inspector's, from the
    /// pointer, a key, or a screen reader.
    pub(crate) fn inspector_click(&self, id: &UiId) -> Option<crate::Message> {
        if !id.is_under(&inspector_id()) || !self.inspector_owns() {
            return None;
        }
        let patch = ids::patch();
        if *id == ids::part(&patch, "shortcuts") {
            return Some(crate::Message::ShowShortcuts);
        }
        if *id == ids::part(&patch, "choose_licence") {
            return Some(crate::Message::PatchInfo(crate::patch_info::Message::ChooseLicence));
        }
        let Inspector::Patch(rows) = self.inspector_model() else {
            return self.inspector_rows_click(id);
        };
        use crate::patch_info::{Message as Info, credits};
        if *id == credits::add_id() {
            return Some(crate::Message::PatchInfo(Info::AddCredit));
        }
        if let Some(credit) = rows.credits.iter().find(|credit| *id == credits::remove_id(credit.key)) {
            return Some(crate::Message::PatchInfo(Info::RemoveCredit(credit.key)));
        }
        rows.tags
            .iter()
            .position(|name| *id == crate::patch_info::tag_remove_id(name))
            .map(|index| crate::Message::PatchInfo(crate::patch_info::Message::RemoveTag(index)))
    }

    /// The message for a key one of the column's parts takes first: the
    /// tags' toolbar keys, and Escape on any stop, which gives the keys
    /// back to the canvas.
    pub(crate) fn inspector_panel_key(&self, id: &UiId, key: &KeyEvent) -> Option<crate::Message> {
        use crate::patch_info::{Message as Info, tag_remove_id, tags_toolbar_id};
        if !self.inspector_owns() {
            return None;
        }
        let KeyEvent::Pressed { key, .. } = key else {
            return None;
        };
        // The chooser's keys come first, so Escape there closes it rather
        // than giving the keys back to the canvas.
        if let Some(message) = self.chooser_key(id, key) {
            return Some(message);
        }
        // Escape in the field of a panel's item drops the text, and gives
        // the keys back to the item.
        if *key == Key::Escape
            && let Some(message) = self.item_field_escape(id)
        {
            return Some(message);
        }
        // Escape on any of the column's stops gives the keys back to the
        // canvas, as from the toolbar.
        if *key == Key::Escape && id.is_under(&inspector_id()) {
            return Some(crate::Message::PatchInfo(Info::Leave));
        }
        let Inspector::Patch(rows) = self.inspector_model() else {
            return None;
        };
        let message = if *key == Key::Escape {
            Info::Leave
        } else if *id == tags_toolbar_id() {
            let last = rows.tags.len().checked_sub(1)?;
            let at = self
                .focus
                .as_ref()
                .and_then(|focus| rows.tags.iter().position(|tag| tag_remove_id(tag) == *focus))
                .unwrap_or(0);
            // Left and Right stop at the ends, as the app's toolbar does.
            let to = match key {
                Key::Left => at.saturating_sub(1),
                Key::Right => (at + 1).min(last),
                Key::Home => 0,
                Key::End => last,
                _ => return None,
            };
            Info::FocusTag(rows.tags[to].clone())
        } else {
            return None;
        };
        Some(crate::Message::PatchInfo(message))
    }

    /// The inspector's focus stops, in reading order, while its panel owns
    /// the input: patch info's Authors box, each credit's Name, Work, Link,
    /// and Remove, Add credit, the tags as one stop, on the tag last focused
    /// or the first, the Tags field, Choose, and Keyboard shortcuts, top to bottom as they are laid out (Brylie's decision,
    /// 2026-11-25; the WAI-ARIA toolbar pattern for the tags). The other
    /// variants it draws have none.
    pub(crate) fn inspector_stops(&self) -> Vec<UiId> {
        // A closed sidebar has no stops (`sidebar.rs`).
        if !self.sidebar_open {
            return Vec::new();
        }
        let Some(rows) = self.inspector_patch_rows() else {
            return Vec::new();
        };
        let patch = ids::patch();
        let mut stops = vec![crate::patch_info::authors_part()];
        for credit in &rows.credits {
            use crate::patch_info::credits::{Field, field_id, remove_id};
            stops.extend(Field::ALL.map(|field| field_id(credit.key, field)));
            stops.push(remove_id(credit.key));
        }
        stops.push(crate::patch_info::credits::add_id());
        let last = self.session.patch_info.last_tag.as_ref();
        let entry = last.filter(|last| rows.tags.contains(last)).or(rows.tags.first());
        stops.extend(entry.map(|tag| crate::patch_info::tag_remove_id(tag)));
        stops.push(crate::patch_info::tags_part());
        stops.push(ids::part(&patch, "choose_licence"));
        stops.push(ids::part(&patch, "shortcuts"));
        stops
    }

    /// Every tag's remove button, while the inspector's panel owns the
    /// input: each stands for the tags' one stop, and a screen reader's
    /// Focus can reach any of them.
    pub(crate) fn inspector_tags(&self) -> Vec<UiId> {
        self.inspector_patch_rows().map_or_else(Vec::new, |rows| {
            rows.tags
                .iter()
                .map(|tag| crate::patch_info::tag_remove_id(tag))
                .collect()
        })
    }

    /// Where Tab goes from `from` in the column, or the one before when
    /// `back`: the next stop, or past either end the bar's first stop
    /// forward and the top run's last back, as from patch info's fields
    /// before (ui-layer.md, section 6, rule 3). Any tag stands for the
    /// tags' one stop. `None` when `from` is no stop of the column's.
    pub(crate) fn inspector_next_stop(&self, from: &UiId, back: bool) -> Option<kudelma_ui::TabStep<crate::Message>> {
        let stops = self.inspector_stops();
        let tags = self.inspector_tags();
        let from = if tags.contains(from) {
            stops.iter().find(|stop| tags.contains(stop))?
        } else {
            from
        };
        let at = stops.iter().position(|stop| stop == from)?;
        let to = if back { at.checked_sub(1) } else { Some(at + 1) };
        let past = || {
            let (top, bar) = (self.top_stops(), self.bar_stops());
            // Back past the first stop, the tab list, the one stop before
            // its panel (the WAI-ARIA Tabs pattern).
            if back {
                self.tabs_stops().first().or(top.last()).or(bar.last()).cloned()
            } else {
                bar.first().or(top.first()).cloned()
            }
        };
        let stop = to.and_then(|to| stops.get(to)).cloned().or_else(past);
        Some(stop.map_or(kudelma_ui::TabStep::Leave, kudelma_ui::TabStep::To))
    }

    /// Patch info's rows, while the inspector's panel owns the input and
    /// shows them.
    fn inspector_patch_rows(&self) -> Option<PatchRows> {
        if !self.inspector_owns() {
            return None;
        }
        match self.inspector_model() {
            Inspector::Patch(rows) => Some(rows),
            _ => None,
        }
    }
}

/// The column: the content, scrolling, under a key named for what it
/// shows, so its parts keep their UI IDs.
fn build(panel: &Panel) -> Element {
    let looks = panel.looks;
    let (key, label, content) = match &panel.model {
        Inspector::Patch(rows) => ("patch", "Patch".to_string(), patch(rows, &panel.authors, looks)),
        Inspector::Several(n) => {
            let words = format!("{n} modules selected");
            let line = Element::text(words.clone(), style::CONTROL_TEXT).colour(looks.text);
            ("several", words, line)
        }
        Inspector::PanelItems(words) => {
            let line = Element::text(words.clone(), style::CONTROL_TEXT).colour(looks.text);
            ("panel-items", words.clone(), line)
        }
        Inspector::PanelItem(rows) => {
            let key = Some(rows.key.as_str().into());
            return scroll(panel_item(rows, looks, panel.rows.select), key, &rows.heading);
        }
        Inspector::Port(port) => {
            let column = Element::column([
                Element::text(port.name.clone(), style::HEADING_TEXT).colour(looks.text),
                Element::text(port.direction.clone(), style::BODY_TEXT).colour(looks.quiet),
                Element::text(
                    "A port of this sub-patch. Its name is the port's label on the tile outside.",
                    style::BODY_TEXT,
                )
                .colour(looks.text)
                .wrap()
                .width(Length::FILL),
            ])
            .spacing(style::SPACE_GAP)
            .width(Length::FILL);
            return scroll(column, ids::panel(port.id).keys().last().cloned(), &port.name);
        }
        Inspector::Module(_) | Inspector::Unknown(_) | Inspector::Slot(_) | Inspector::SubPatch(_) => {
            let shown = rows::Shown {
                looks: panel.rows,
                drop_row: panel.drop_row,
                // Each list counts its own pin column.
                pins: 0,
            };
            let (id, label, content) = match &panel.model {
                Inspector::Module(m) => (m.id, m.name.clone(), rows::module(m, shown)),
                Inspector::Unknown(m) => (m.id, m.kind.clone(), rows::unknown(m, panel.rows)),
                Inspector::Slot(s) => (s.id, s.name.clone(), rows::slot(s, shown)),
                // A sub-patch may have no name yet; its column is named
                // for what it is then (section 7, rule 2).
                Inspector::SubPatch(s) => {
                    let label = if s.name.is_empty() {
                        "Sub-patch".to_string()
                    } else {
                        s.name.clone()
                    };
                    (s.id, label, rows::sub_patch(s, &panel.part_authors, shown))
                }
                _ => unreachable!("matched above"),
            };
            return scroll(content, ids::panel(id).keys().last().cloned(), &label);
        }
        // A module that went: nothing to show, and nothing to scroll.
        _ => return Element::column([]).width(Length::FILL).height(Length::FILL),
    };
    scroll(content, Some(key.into()), &label)
}

/// An item of the panel in Edit: its heading, and its rows (panels.md, The
/// inspector in Edit).
fn panel_item(rows: &ItemRows, looks: Looks, list_look: SelectStyle) -> Element {
    let heading = Element::text(rows.heading.clone(), style::HEADING_TEXT)
        .colour(looks.text)
        .wrap()
        .width(Length::FILL)
        .key("heading")
        .access(Access::label(rows.heading.clone()));
    let mut parts = vec![heading];
    let mut lows = None;
    for row in &rows.rows {
        let row = match row {
            ItemRow::Field(row) => row,
            ItemRow::Choice(list) => {
                parts.push(Element::text(list.label, style::BODY_TEXT).colour(looks.quiet));
                let select = Select::new(list.label, list.options.clone(), list.chosen, list_look);
                parts.push(
                    Element::select(select)
                        .key(list.row.key())
                        .takes_first(ESCAPE)
                        .width(Length::FILL),
                );
                continue;
            }
        };
        parts.push(Element::text(row.label, style::BODY_TEXT).colour(looks.quiet));
        parts.push(item_field(row, looks));
        // The reason that Low or High is refused, or both are, is said once,
        // under the pair.
        if row.row == Row::Low {
            lows = row.error.as_ref();
            continue;
        }
        let error = row.error.as_ref().or(lows.take().filter(|_| row.row == Row::High));
        if let Some(reason) = error {
            let key = format!("{}_error", row.row.key());
            parts.push(rows::warning(reason, looks.danger).key(key));
        }
    }
    Element::column(parts).spacing(style::SPACE_GAP).width(Length::FILL)
}

/// The field of a row of an item.
fn item_field(row: &FieldRow, looks: Looks) -> Element {
    let mut access = Access::new(Role::TextInput, row.label);
    if let Some(about) = row.error.as_ref().or(row.about.as_ref()) {
        access = access.description(about.clone());
    }
    if row.error.is_some() {
        access = access.states(States {
            invalid: true,
            ..States::default()
        });
    }
    let mut field = Element::field(row.text.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
        .padding(style::FIELD_PADDING)
        .sunk_field()
        .width(Length::FILL);
    // Only text that is not a value draws an edge.
    if row.error.is_some() {
        field = field.border(style::INVALID_BORDER, looks.danger);
    }
    if !row.hint.is_empty() {
        field = field.placeholder(row.hint.clone(), looks.quiet);
    }
    if let Some(hover) = row.hover {
        field = field.hover_text(hover);
    }
    field.key(row.row.key()).takes_first(ESCAPE).access(access)
}

/// The room around the column's content, in logical pixels: on the right,
/// the scrollbar's gutter takes most of it.
const CONTENT_PADDING: f32 = style::SIDEBAR_MARGIN;

/// `content` in the column's scroll container, keyed `key`, padded by
/// [`CONTENT_PADDING`], and filling the slot. The container keeps its scrollbar's
/// gutter whether it scrolls or not, so nothing moves when it starts to;
/// the right padding gives that room back, so the margins match.
fn scroll(content: Element, key: Option<kudelma_ui_core::IdKey>, label: &str) -> Element {
    let content = content
        .padding(style::scroll_padding(CONTENT_PADDING, CONTENT_PADDING))
        .width(Length::FILL);
    let scroll = Element::scroll(content, style::scroll())
        .height(Length::FILL)
        .min_height(0.0)
        .width(Length::FILL)
        // A scroll view named by what it shows, its offset and the cut
        // bounds of its parts the runtime's (section 7, rule 28).
        .access(Access::new(Role::ScrollView, label));
    match key {
        Some(key) => scroll.key(key),
        None => scroll,
    }
}

/// Patch info (patch-metadata.md, Patch info), then the hints and
/// Keyboard shortcuts.
fn patch(rows: &PatchRows, authors: &str, looks: Looks) -> Element {
    let quiet = |words: &'static str| Element::text(words, style::BODY_TEXT).colour(looks.quiet);
    let field = |element: Element| element.padding(style::FIELD_PADDING).sunk_field().width(Length::FILL);
    let mut parts = vec![
        Element::text(rows.name.clone(), style::HEADING_TEXT)
            .colour(looks.text)
            .key("name")
            .access(Access::label(rows.name.clone())),
        quiet("Authors, one per line"),
        field(
            Element::text_area(authors, style::CONTROL_TEXT, style::CARET_MARGIN).placeholder("Your name", looks.quiet),
        )
        .key("authors")
        .takes_first(ESCAPE)
        .access(Access::new(Role::TextInput, "Authors, one per line")),
        quiet("Credit to"),
    ];
    parts.extend(credits(&rows.credits, looks));
    parts.push(quiet("Tags"));
    // No row at all without tags, so the field sits under its label.
    if !rows.tags.is_empty() {
        let chips = rows.tags.iter().map(|tag| chip(tag, looks));
        parts.push(
            Element::row(chips)
                .spacing(style::SPACE_SMALL)
                .wrap()
                .width(Length::FILL)
                .key("tag")
                .takes_first(TAG_KEYS)
                .access(Access::new(Role::Toolbar, "Tags")),
        );
    }
    // A refused tag gives the field the warning outline and its reason as
    // the description, as a range that does not pass does (ui-layer.md,
    // section 7, rule 23).
    let mut tags_access = Access::new(Role::TextInput, "Tags");
    let mut tags_field = field(
        Element::field(rows.tag_draft.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
            .placeholder("Type a tag, then Enter or comma", looks.quiet),
    );
    if let Some(note) = &rows.tag_note {
        tags_access = tags_access.description(note.clone());
        tags_field = tags_field.border(style::INVALID_BORDER, looks.danger);
    }
    parts.push(tags_field.key("tags").takes_first(ESCAPE).access(tags_access));
    if let Some(note) = &rows.tag_note {
        parts.push(rows::warning(note, looks.danger).key("tag_note"));
    }
    parts.push(quiet("Licence"));
    parts.push(
        Element::row([
            Element::text(rows.licence.clone(), style::CONTROL_TEXT)
                .colour(looks.text)
                .width(Length::FILL)
                .key("licence")
                .access(Access::label(format!("Licence: {}", rows.licence))),
            button("choose_licence", "Choose", "Choose licence"),
        ])
        .spacing(style::SPACE_ROW)
        .align_y(Align::Center)
        .width(Length::FILL),
    );
    if let Some(summary) = &rows.licence_summary {
        parts.push(
            small(summary, looks.text)
                .key("licence_summary")
                .access(Access::label(summary.clone())),
        );
    }
    if let Some(url) = &rows.licence_url {
        parts.push(
            small(url, looks.quiet)
                .key("licence_url")
                .access(Access::label(url.clone())),
        );
    }
    if !rows.parts_by.is_empty() {
        let words = format!("Includes parts by {}", rows.parts_by.join(", "));
        parts.push(
            small(&words, looks.text)
                .key("parts_by")
                .access(Access::label(words.clone())),
        );
    }
    if !rows.parts_credit.is_empty() {
        let words = "Includes parts with credit to:";
        parts.push(
            small(words, looks.text)
                .key("parts_credit")
                .access(Access::label(words)),
        );
        for (index, sentence) in rows.parts_credit.iter().enumerate() {
            parts.push(
                small(sentence, looks.quiet)
                    .key(format!("parts_credit_{index}"))
                    .access(Access::label(sentence.clone())),
            );
        }
    }
    if let Some(words) = &rows.audio {
        parts.push(rows::audio_amount(words, looks.quiet));
    }
    let info = Element::column(parts)
        .spacing(style::SPACE_GAP)
        .width(Length::FILL)
        .align_x(Align::Start);
    let hint = "Select a module to edit it.";
    let add = "Press A over the canvas to add one.";
    Element::column([
        info,
        Element::space(Length::FILL, Length::Fixed(style::RULE)).background(looks.rule),
        Element::text(hint, style::BODY_TEXT)
            .colour(looks.quiet)
            .key("hint")
            .access(Access::label(hint)),
        Element::text(add, style::BODY_TEXT)
            .colour(looks.quiet)
            .key("add_hint")
            .access(Access::label(add)),
        button("shortcuts", "Keyboard shortcuts", "Keyboard shortcuts"),
    ])
    .spacing(style::SPACE_ROW)
    .width(Length::FILL)
    .align_x(Align::Start)
}

/// Under **Credit to**: a card for each credit, then Add credit, and what a
/// credit is for while there is none.
fn credits(rows: &[crate::patch_info::credits::Row], looks: Looks) -> Vec<Element> {
    const ABOUT: &str = "The person whose idea this patch follows, such as the teacher of a tutorial.";
    let add = || button("add_credit", "Add credit", "Add credit");
    if rows.is_empty() {
        let described = Access::new(Role::Button, "Add credit")
            .description(ABOUT)
            .action(Action::Click);
        return vec![small(ABOUT, looks.quiet), add().access(described)];
    }
    let cards = Element::column(rows.iter().map(|row| credit(row, looks)))
        .spacing(style::SPACE_GAP)
        .width(Length::FILL)
        .key("credit");
    vec![cards, add()]
}

/// One credit's card: its Name, Work, and Link, what it reads as, and
/// Remove.
fn credit(row: &crate::patch_info::credits::Row, looks: Looks) -> Element {
    use crate::patch_info::credits::Field;
    let mut parts = vec![Element::text(row.heading.clone(), style::CONTROL_TEXT).colour(looks.text)];
    for (field, (text, error)) in Field::ALL.into_iter().zip(row.fields.iter().zip(row.errors)) {
        let mut access = Access::new(Role::TextInput, field.label());
        if let Some(reason) = error {
            access = access.description(reason).states(States {
                invalid: true,
                ..States::default()
            });
        }
        let mut shown = Element::field(text.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
            .padding(style::FIELD_PADDING)
            .sunk_field();
        // Only text that is not a value draws an edge.
        if error.is_some() {
            shown = shown.border(style::INVALID_BORDER, looks.danger);
        }
        parts.push(Element::text(field.label(), style::BODY_TEXT).colour(looks.quiet));
        parts.push(
            shown
                .width(Length::FILL)
                .key(field.key())
                .takes_first(ESCAPE)
                .access(access),
        );
        if let Some(reason) = error {
            let key = format!("{}_error", field.key());
            parts.push(rows::warning(reason, looks.danger).key(key));
        }
    }
    if let Some(sentence) = &row.sentence {
        parts.push(
            small(sentence, looks.quiet)
                .key("sentence")
                .access(Access::label(sentence.clone())),
        );
    }
    parts.push(rows::button("remove", "Remove", &row.remove, ButtonRole::Plain));
    Element::column(parts)
        .spacing(style::SPACE_GAP)
        .padding(style::SPACE_ROW)
        .width(Length::FILL)
        .align_x(Align::Start)
        .background(style::CARD_FILL)
        .radius(style::CARD_RADIUS)
        .key(row.key)
        .access(Access::new(Role::Group, row.spoken.clone()))
}

/// One tag's chip: its name and a remove button, keyed by the tag, so the
/// button is `inspector/patch/tag/<tag>/remove`.
fn chip(tag: &str, looks: Looks) -> Element {
    let what = format!("Remove tag {tag}");
    Element::row([
        Element::text(tag, style::SMALL_TEXT).colour(looks.chip.text),
        Element::text("×", style::CONTROL_TEXT)
            .padding(kudelma_ui::Padding::symmetric(0.0, style::SPACE_GAP))
            .looks(ButtonRole::Plain.looks())
            .hover_text(what.clone())
            .key("remove")
            .focusable()
            .access(Access::new(Role::Button, what).action(Action::Click)),
    ])
    .spacing(style::SPACE_GAP)
    .align_y(Align::Center)
    .padding(kudelma_ui::Padding::symmetric(0.0, style::SPACE_GAP))
    .background(looks.chip.fill)
    .radius(looks.chip.radius)
    .key(tag)
    .access(Access::new(Role::Group, format!("Tag {tag}")))
}

/// A line of small text in `colour`, wrapping to the column.
fn small(words: &str, colour: Color) -> Element {
    Element::text(words, style::SMALL_TEXT)
        .colour(colour)
        .wrap()
        .width(Length::FILL)
}

/// A button in the secondary role, keyed `key`, showing `label`, named
/// `name` for a screen reader.
fn button(key: &'static str, label: &'static str, name: &'static str) -> Element {
    let role = ButtonRole::Secondary;
    Element::text(label, style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key(key)
        .focusable()
        .takes_first(ESCAPE)
        .access(Access::new(Role::Button, name).action(Action::Click))
}

mod chooser;
mod routes;
pub(crate) mod rows;

#[cfg(test)]
mod row_fit_tests;
#[cfg(test)]
mod switched_input_tests;
#[cfg(test)]
mod tests;
