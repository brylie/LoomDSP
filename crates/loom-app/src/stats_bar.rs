//! The stats bar and the status line, drawn by `loom-ui` (ui-layer.md,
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
use loom_ui::access::{Access, Action, Role, Value};
use loom_ui::{Align, Element, Layer, Length, Padding, View};
use loom_ui_core::{Color, UiId};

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
    /// A switch's track when it is on.
    pub on: Color,
    /// A switch's track when it is off.
    pub off: Color,
    /// A switch's knob.
    pub knob: Color,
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
            on: crate::style::ACCENT,
            // The off track's edge and the knob on either track stand out at
            // 3:1 or more (WCAG 2.2, SC 1.4.11; #463): the quiet colour on
            // the panel, and a dark knob, as a check box marks itself.
            off: crate::style::CONTROL_EDGE,
            knob: crate::style::PANEL_FILL,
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
        parts.push(Element::text(dev.frames.clone(), style::BODY_TEXT));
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
        Kind::Alert => Access::new(Role::Status, "").value(Value::Text(heard)),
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
        style::BODY_BOLD_TEXT
    } else {
        style::BODY_TEXT
    };
    // A live item's text is its sample, and its words the live value
    // table's.
    let text = if item.kind == Kind::Live {
        Element::live_text(item.text.clone(), set)
    } else {
        Element::text(item.text.clone(), set)
    };
    let text = match item.tone {
        Some(severity) => text.colour(tone_colour(severity)),
        None => text,
    };
    let text = text.key(item.name).access(access);
    let text = match &item.hover {
        Some(hover) => text.hover_text(hover.clone()),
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
/// the player may dismiss it. Ordinary status text is a label; a warning
/// or an error is a status. Empty, it has no node and no hover text.
fn field(field: &Field, key: &str) -> Element {
    let plain = field.severity == alerts::Severity::Normal;
    let access = if plain {
        Access::label(field.shown.clone())
    } else {
        Access::new(Role::Status, "").value(Value::Text(field.shown.clone()))
    };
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
    // A face's reading, and info that is spoken, are a status of their own,
    // keyed by a number under `reading`, so each one is a new node a screen
    // reader speaks, even with the same words (module-faces.md, Reading a
    // face's whole state; visual-system.md, Status messages).
    if let Some(number) = field.spoken.filter(|_| !field.shown.is_empty()) {
        let words = Element::row(parts)
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .width(Length::FILL)
            .min_width(0.0)
            .key(number.to_string())
            .access(Access::new(Role::Status, "").value(Value::Text(field.shown.clone())))
            .hover_text(field.hover.clone());
        let reading = Element::row([words]).width(Length::FILL).min_width(0.0).key("reading");
        return Element::row([reading])
            .width(Length::FILL)
            .min_width(0.0)
            .key(key.to_string());
    }
    let row = Element::row(parts)
        .spacing(style::SPACE_SMALL)
        .align_y(Align::Center)
        .width(Length::FILL)
        .min_width(0.0)
        .key(key.to_string());
    // An empty status line has nothing to read or to point at.
    if field.shown.is_empty() {
        row
    } else {
        row.access(access).hover_text(field.hover.clone())
    }
}

/// A developer switch keyed `key`: a track with its knob at the end it is
/// turned to, and its label.
fn switch(bar: &Bar, key: &str, label: &str, on: bool) -> Element {
    let size = style::SWITCH;
    let inset = style::SPACE_TIGHT;
    let knob = size - inset - inset;
    let track = Element::row([Element::space(Length::Fixed(knob), Length::Fixed(knob))
        .background(bar.knob)
        .radius(knob / 2.0)])
    .width(Length::Fixed(size * 2.0))
    .height(Length::Fixed(size))
    .padding(inset)
    .align_x(if on { Align::End } else { Align::Start })
    .align_y(Align::Center)
    .background(if on { bar.on } else { bar.off })
    .radius(size / 2.0);
    Element::row([track, Element::text(label, style::BODY_TEXT)])
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .key(key.to_string())
        .focusable()
        .access(
            Access::new(Role::Switch, label)
                .value(Value::On(on))
                .action(Action::Click),
        )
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
                loom_ui::Inline::new(ERROR_WORD).bold(),
                loom_ui::Inline::new(rest.to_string()),
            ],
            style::BODY_TEXT,
        )
        .rich_line()
        .colour(colour),
        _ => Element::text(field.shown.clone(), style::BODY_TEXT).colour(colour),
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
    pub(crate) fn live_readings(&self) -> loom_ui::Effects<crate::Message> {
        let mut effects = loom_ui::Effects::none();
        for item in self.bars_model().items {
            if item.kind == Kind::Live
                && let Ok(id) = item.id.parse::<UiId>()
            {
                effects.push(loom_ui::Effect::LiveText(id, item.text));
            }
        }
        effects
    }
}

#[cfg(test)]
mod tests;
