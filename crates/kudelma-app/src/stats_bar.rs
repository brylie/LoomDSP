//! The stats bar and the status line, drawn by `kudelma-ui` (ui-layer.md,
//! section 5, rule 10).
//!
//! The bar is the `stats` panel in the Panels layer, in a slot of
//! [`style::STATS_BAR_HEIGHT`] at the foot of the window's root panel
//! (`chrome.rs`), so the bar and each of its items keep their own place
//! and UI ID (`stats`, `stats/load`, `stats/status/dismiss`, ...).
//!
//! The bar and the snapshot draw from [`bars::Model`], which the snapshot reads too, and each
//! item says what it is to a screen reader from the same element (section
//! 7, rule 1). The app puts those nodes in its "Status bar" group
//! (`a11y/tree.rs`).

use crate::bars::{self, Field, Item, Kind, Model};
use crate::{App, Message, alerts, style};
use kudelma_ui::access::{Access, Action, Role, Value};
use kudelma_ui::{Align, Element, Layer, Length, Padding, View};
use kudelma_ui_core::{Color, UiId};

/// The bar's panel. Every item's UI ID is inside it.
pub(crate) fn stats_id() -> UiId {
    UiId::panel("stats")
}

/// What the bar is drawn from: the model, and the colours of its parts that
/// come from the palette tokens in `style.rs`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Bar {
    /// The items, the status line, and the developer switches.
    pub model: Model,
    /// The switches' colours.
    pub switch: style::SwitchLook,
}

/// The node of what the status line says: its own for each message that is
/// spoken, numbered as `spoken` has it (`Alerts::spoken`).
#[cfg(test)]
pub(crate) fn status_node(spoken: Option<u64>) -> UiId {
    let line = stats_id().with("status");
    match spoken {
        Some(number) => line.with("reading").with(number.to_string()),
        None => line,
    }
}

impl App {
    /// Adds the bar's panel to the runtime's view, for its slot in the
    /// window's root panel.
    pub(crate) fn bar_panel(&self, view: &mut View) {
        view.panel_with(stats_id(), Layer::Panels, self.bar_panel_model(), stats);
    }

    /// The bar's panel model. The live readings are out of it (ui-layer.md,
    /// section 3, rule 7): each live item holds the sample of its widest
    /// text, and its words come from the live value table, which
    /// `live_readings` fills, so a new reading rebuilds nothing.
    pub(crate) fn bar_panel_model(&self) -> Bar {
        let mut model = self.bars_model();
        for item in &mut model.items {
            if item.kind == Kind::Live {
                item.text = live_sample(item.name).to_string();
            }
        }
        Bar {
            model,
            switch: style::SWITCH_LOOK,
        }
    }

    /// The bar's focus stops in the order Tab meets them: the developer
    /// switches, then the kept error's ×, then the status line's. A test
    /// checks this against the runtime's own order.
    pub(crate) fn bar_stops(&self) -> Vec<UiId> {
        let model = self.bars_model();
        let mut stops = Vec::new();
        if model.dev.is_some() {
            stops.push(stats_id().with("measure"));
            stops.push(stats_id().with("move_camera"));
        }
        if model.kept.as_ref().is_some_and(|kept| kept.dismiss.is_some()) {
            stops.push(stats_id().with("kept").with("dismiss"));
        }
        if model.status.dismiss.is_some() {
            stops.push(stats_id().with("status").with("dismiss"));
        }
        stops
    }

    /// The message for a click, from the pointer, Enter or Space, or a
    /// screen reader, on one of the bar's elements: a developer switch
    /// turns over, and a × dismisses its message.
    pub(crate) fn bar_click(&self, id: &UiId) -> Option<Message> {
        let model = self.bars_model();
        let fixed = |text: &str| text.parse::<UiId>().ok();
        // The switches act only while they show.
        if Some(id) == fixed(bars::MEASURE_ID).as_ref() {
            return model.dev.map(|dev| Message::Measure(!dev.measuring));
        }
        if Some(id) == fixed(bars::MOVE_CAMERA_ID).as_ref() {
            return model.dev.map(|dev| Message::Animate(!dev.animating));
        }
        if Some(id) == fixed(bars::STATUS_DISMISS_ID).as_ref() {
            return model.status.dismiss.map(Message::DismissError);
        }
        if Some(id) == fixed(bars::KEPT_DISMISS_ID).as_ref() {
            return model.kept.and_then(|kept| kept.dismiss).map(Message::DismissError);
        }
        None
    }
}

/// The bar, left to right: the developer switches, the fixed items, then
/// the kept error and the status, which share what width is left and are
/// cut off rather than wrapped, with all of it in hover text.
fn stats(bar: &Bar) -> Element {
    let model = &bar.model;
    let mut parts = Vec::new();
    if let Some(dev) = &model.dev {
        parts.push(switch(bar, "measure", "Measure", dev.measuring));
        parts.push(switch(bar, "move_camera", "Move camera", dev.animating));
        parts.push(Element::text(dev.frames.clone(), style::SMALL_TEXT).colour(crate::style::QUIET));
    }
    // The audio items sit closer together than the rest of the bar.
    const AUDIO: [&str; 7] = ["audio", "load", "dropouts", "input", "silenced", "clipped", "telemetry"];
    let named = |names: &[&str]| -> Vec<Element> {
        model
            .items
            .iter()
            .filter(|item| names.contains(&item.name))
            .map(item)
            .collect()
    };
    parts.extend(named(&["patch"]));
    parts.push(
        Element::row(named(&AUDIO))
            .spacing(style::STATS_AUDIO_GAP)
            .align_y(Align::Center),
    );
    parts.extend(named(&["midi", "learning"]));
    if let Some(kept) = &model.kept {
        parts.push(field(kept, "kept"));
    }
    parts.push(field(&model.status, "status"));
    Element::row(parts)
        .spacing(style::STATS_SPACING)
        .padding(style::STATS_PADDING)
        .align_y(Align::Center)
        .width(Length::FILL)
        .height(Length::FILL)
        .panel_node(Access::new(Role::Group, "Status bar"))
}

/// One fixed item: its text in its tone, with its hover text. A warning is
/// a status, so a screen reader announces it; the rest are labels.
fn item(item: &Item) -> Element {
    // Its severity in a word, after its value, so a reading at Warning and
    // one at Alarm differ by more than colour (visual-system.md, Status
    // bar).
    let suffix = item.severity_word().map(|word| format!(", {word}"));
    let heard = format!("{}{}", item.text, suffix.as_deref().unwrap_or_default());
    let access = match item.kind {
        // Where its text holds counts that move, the words it is announced
        // by are its name, so a count says nothing as it moves.
        Kind::Alert => {
            let name = item
                .announced
                .map(|words| format!("{words}{}", suffix.as_deref().unwrap_or_default()));
            let text = if name.is_some() { item.text.clone() } else { heard };
            Access::new(Role::Status, name.unwrap_or_default()).value(Value::Text(text))
        }
        Kind::Text => Access::label(heard),
        // The load and the dropouts move while audio plays: a screen reader
        // hears them at most every 250 ms (ui-layer.md, section 7, rule 7).
        // Their words are the live value table's, and the severity follows
        // them.
        Kind::Live => {
            let access = Access::label(item.text.clone()).live();
            match suffix {
                Some(words) => access.value_suffix(words),
                None => access,
            }
        }
    };
    let set = if item.bold() {
        style::SMALL_BOLD_TEXT
    } else {
        style::SMALL_TEXT
    };
    // A live item's text is its sample, and its words the live value
    // table's. An item with a short form shows it, and its words are its
    // accessible text and its hover text, with any more it says after
    // them.
    let text = if item.kind == Kind::Live {
        Element::live_text(item.text.clone(), set)
    } else {
        Element::text(item.short.clone().unwrap_or_else(|| item.text.clone()), set)
    };
    // Quiet, as the whole bar is, until something is wrong.
    let text = text.colour(item.tone.map_or(crate::style::QUIET, tone_colour));
    let text = text.key(item.name).access(access);
    let hover = match (&item.short, &item.hover) {
        (Some(_), Some(more)) => Some(format!("{}\n{more}", item.text)),
        (Some(_), None) => Some(item.text.clone()),
        (None, hover) => hover.clone(),
    };
    let text = match hover {
        Some(hover) => text.hover_text(hover),
        None => text,
    };
    // At Warning or Alarm, its triangle before it, in its colour, with no
    // node: its words say its severity.
    match item.icon().zip(item.tone) {
        Some((icon, tone)) => with_icon(icon, tone_colour(tone), text),
        None => text,
    }
}

/// `icon` in `colour`, 12 px, before `text`, centred on its line. The icon
/// has no node: the words beside it are read (visual-system.md, The
/// warning and error triangles).
fn with_icon(icon: &str, colour: Color, text: Element) -> Element {
    match style::icon_look(icon, colour) {
        Some(look) => Element::row([Element::icon(look, style::ICON_ROW), text])
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center),
        None => text,
    }
}

/// The status or the kept error, keyed `key`: its text cut to its share of
/// the width, aligned to the end, with all of it in hover text, and a × if
/// the player may dismiss it. Ordinary status text is a label; what is
/// spoken is a status, which names its message, so no message is said twice.
/// Empty, it has no node and no hover text.
fn field(field: &Field, key: &str) -> Element {
    // A width of 0 at least, so a long message shrinks and is cut, rather
    // than pushing the fixed items out of the bar
    // (a flex item never shrinks below its content by default).
    let words = match crate::bars::severity_icon(field.severity) {
        // The triangle before `Warning:` or `Error:`.
        Some(icon) => with_icon(icon, tone_colour(field.severity), status_words(field)),
        None => status_words(field),
    };
    let words = Element::row([words])
        .width(Length::FILL)
        .min_width(0.0)
        .align_x(Align::End)
        .clip();
    let row = |parts: Vec<Element>| {
        Element::row(parts)
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .width(Length::FILL)
            .min_width(0.0)
    };
    // The kept error keeps its floor, so the latest message gives way
    // first, down to nothing (visual-system.md, Status bar).
    let least = if field.floor { style::STATS_KEPT_FLOOR } else { 0.0 };
    let text = Value::Text(field.words.clone().unwrap_or_else(|| field.shown.clone()));
    let (words, access) = match field.spoken.filter(|_| !field.shown.is_empty()) {
        // What the line says aloud is a status of its own, keyed by its
        // number under `reading`, so each one is a new node a screen reader
        // speaks, even with the same words (module-faces.md, Reading a
        // face's whole state; visual-system.md, Status messages).
        Some(number) if key == "status" => {
            let words = row(vec![words])
                .key(number.to_string())
                .access(Access::new(Role::Status, "").value(text).message(number))
                .hover_text(field.hover.clone());
            let reading = Element::row([words]).width(Length::FILL).min_width(0.0);
            (reading.key("reading"), None)
        }
        Some(number) => (words, Some(Access::new(Role::Status, "").value(text).message(number))),
        None => (words, Some(Access::label(field.shown.clone()))),
    };
    let mut parts = vec![words];
    if field.dismiss.is_some() {
        let hover = field.dismiss_hover();
        parts.push(
            Element::text("×", style::CONTROL_TEXT)
                .padding(Padding::symmetric(0.0, style::SPACE_GAP))
                .key("dismiss")
                .focusable()
                .access(Access::new(Role::Button, hover).action(Action::Click))
                .hover_text(hover),
        );
    }
    // The kept error takes its own width, down to its floor, and the
    // status line grows from nothing into what is left, so the latest
    // message is the one that gives way.
    let row = row(parts).min_width(least).key(key.to_string());
    let row = if key == "kept" {
        row.width(Length::Shrink)
    } else {
        row.even()
    };
    match access {
        // An empty status line has nothing to read or to point at.
        Some(access) if !field.shown.is_empty() => row.access(access).hover_text(field.hover.clone()),
        _ => row,
    }
}

/// A developer switch keyed `key`.
fn switch(bar: &Bar, key: &str, label: &str, on: bool) -> Element {
    crate::switch::switch(bar.switch, label, label, on).key(key.to_string())
}

/// The bar's colour for a warning level: the quiet text below it, and one
/// colour for a warning and an alarm, which their words, an alarm's bold,
/// and from #944 a triangle tell apart (visual-system.md, Status
/// messages).
pub(crate) fn tone_colour(severity: alerts::Severity) -> Color {
    match severity {
        alerts::Severity::Normal | alerts::Severity::Reading => crate::style::QUIET,
        alerts::Severity::Warning | alerts::Severity::Alarm => crate::style::ERROR_TEXT,
    }
}

/// The word an error's line starts with, which it shows in bold.
const ERROR_WORD: &str = "Error:";

/// The word a status line of `severity` showing `shown` draws in bold:
/// an error's `Error:`, and none for a warning or info.
pub(crate) fn bold_word(severity: alerts::Severity, shown: &str) -> Option<&'static str> {
    (severity == alerts::Severity::Alarm && shown.starts_with(ERROR_WORD)).then_some(ERROR_WORD)
}

/// A status line's words, in its tone, on one line: an error's `Error:` in
/// bold and the rest regular, a warning's `Warning:` and the rest regular.
fn status_words(field: &Field) -> Element {
    let colour = tone_colour(field.severity);
    match field.shown.strip_prefix(ERROR_WORD) {
        Some(rest) if bold_word(field.severity, &field.shown).is_some() => Element::rich(
            [
                kudelma_ui::Inline::new(ERROR_WORD).bold(),
                kudelma_ui::Inline::new(rest.to_string()),
            ],
            style::SMALL_TEXT,
        )
        .rich_line()
        .colour(colour),
        _ => Element::text(field.shown.clone(), style::SMALL_TEXT).colour(colour),
    }
}

/// The widest text of the live item `name`, which the bar keeps room for.
fn live_sample(name: &str) -> &'static str {
    match name {
        "dropouts" => crate::snapshot::DROPOUTS_SAMPLE,
        _ => crate::snapshot::LOAD_SAMPLE,
    }
}

impl App {
    /// The stats bar's live readings, by the UI ID of the item that shows
    /// each, for the live value table: the load and the dropouts while
    /// audio plays, as the snapshot shows them (`bars_model`).
    pub(crate) fn live_readings(&self) -> kudelma_ui::Effects<crate::Message> {
        let mut effects = kudelma_ui::Effects::none();
        for item in self.bars_model().items {
            if item.kind == Kind::Live
                && let Ok(id) = item.id.parse::<UiId>()
            {
                effects.push(kudelma_ui::Effect::LiveText(id, item.text));
            }
        }
        effects
    }
}

#[cfg(test)]
mod tests;
