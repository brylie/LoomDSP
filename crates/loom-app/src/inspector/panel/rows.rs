//! A module's, an unknown module's, and a slot's inspector as `loom-ui`
//! elements, drawn from the same rows as the UI snapshot. Every part's UI
//! ID follows the nesting on screen: an ID under another is inside it
//! (ui-layer.md, section 4). So the mapping line is
//! `<row>/midi/line/…`, its settings `<row>/midi/settings/…`, Add
//! modulation and its sources `<row>/modulation/…`, a value control
//! `<row>/value`, and a slot's part-only rows
//! `<slot>/<part>/others/…`.

use super::super::{
    AssignmentRow, BufferRow, DisplayRow, DrivesGroup, ExposureRow, MappingRow, ModuleRows, ParamControl, ParamMode,
    ParamRow, RangeRow, SlotRows, TuningRow, UnknownLink, UnknownRows, ValueField, encoding_name, encoding_of,
    mode_name,
};
use crate::style::{self, Role as ButtonRole};
use loom_core::{MidiEncoding, MidiMode};
use loom_ui::access::{Access, Action, Role, States, Value};
use loom_ui::{Align, Drag, Element, Length, Padding, Select, SelectStyle, Slider};
use loom_ui_core::{Color, IdKey, UiId};

/// The colours and looks the rows are painted in, from the style tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Looks {
    pub(super) text: Color,
    pub(super) quiet: Color,
    pub(super) field: style::FieldLook,
    pub(super) select: SelectStyle,
    pub(super) small_select: SelectStyle,
    pub(super) quiet_select: SelectStyle,
    pub(super) danger: Color,
    pub(super) drop: Color,
    pub(super) card_fill: Color,
    pub(super) card_border: Color,
}

/// What the rows need beyond their own model: their looks, and the row a
/// dragged output is over, while one is dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shown {
    pub(super) looks: Looks,
    pub(super) drop_row: Option<(u32, usize)>,
}

/// The key each button and field of the rows takes first: Escape gives
/// the keys back to the canvas, as from the toolbar.
const ESCAPE: [loom_ui_core::Key; 1] = [loom_ui_core::Key::Escape];

/// The width of a parameter's value field.
const VALUE_FIELD_WIDTH: f32 = style::PANELS.value_field;

/// The width of a MIDI range field.
const RANGE_FIELD_WIDTH: f32 = style::PANELS.range_field;

/// The width of the MIDI mode and encoding selects.
const MIDI_SELECT_WIDTH: f32 = style::PANELS.midi_select;

/// The width of the Range select.
const RANGE_SELECT_WIDTH: f32 = style::PANELS.range_select;

/// The width of a modulation card's depth text.
const DEPTH_TEXT_WIDTH: f32 = style::PANELS.depth_text;

/// A column whose children start at its left edge: a part
/// that fills the width still fills it, and a button or a select that
/// takes its own width keeps it, not stretched across the column.
fn col(children: impl IntoIterator<Item = Element>) -> Element {
    Element::column(children).align_x(Align::Start)
}

/// The last key of `id`: what an element is keyed by under its parent.
fn last(id: &UiId) -> IdKey {
    id.keys().last().cloned().expect("an inspector part's UI ID has keys")
}

/// A module's inspector: its name and Help, its description, Reset clip,
/// each parameter's row, Drives, and its ports.
pub(super) fn module(m: &ModuleRows, shown: Shown) -> Element {
    let looks = shown.looks;
    let name = Element::text(m.name.clone(), style::HEADING_TEXT)
        .colour(looks.text)
        .width(Length::FILL);
    // The family icon before the name, decorative: the name says the
    // module, and its description the family (round G, G27).
    let icon = style::icon_look(m.icon, style::ICON_COLOUR).map(|look| Element::icon(look, style::ICON_HEADER));
    let mut parts = vec![
        Element::row(icon.into_iter().chain([
            name,
            button("help", "Help", &format!("Help for {}", m.name), ButtonRole::Secondary),
        ]))
        .spacing(style::SPACE_SMALL)
        .align_y(Align::Center)
        .width(Length::FILL),
        body(m.description, looks.text)
            .key("description")
            .access(Access::label(m.description)),
    ];
    if m.resets_clip {
        parts.push(button("reset_clip", "Reset clip", "Reset clip", ButtonRole::Secondary));
    }
    if m.resets_counts {
        parts.push(button(
            "reset_counts",
            "Reset counts",
            "Reset counts",
            ButtonRole::Secondary,
        ));
    }
    if m.params.is_empty() {
        parts.push(
            body("No parameters.", looks.quiet)
                .key("no_params")
                .access(Access::label("No parameters.")),
        );
    }
    if !m.params.is_empty() {
        let rows = m.params.iter().map(|p| param_row(m.id, p.label, p, None, shown));
        parts.push(rows_column(rows, "param"));
    }
    parts.extend(displays(&m.displays, looks));
    if !m.buffers.is_empty() || !m.tunings.is_empty() {
        let rows = m.buffers.iter().map(|row| buffer_row(row, looks));
        let rows = rows.chain(m.tunings.iter().map(|row| tuning_row(row, looks)));
        parts.push(rows_column(rows, "data"));
    }
    if let Some(words) = &m.patch_audio {
        parts.push(audio_amount(words, looks.quiet));
    }
    if let Some(add) = &m.add {
        parts.push(super::chooser::view(add, looks));
    }
    if !m.drives.is_empty() {
        parts.push(drives(&m.drives, looks));
    }
    if !m.ports.is_empty() {
        parts.push(ports(m, looks));
    }
    col(parts).spacing(style::SPACE_GAP).width(Length::FILL)
}

/// The patch's audio files against their limit (`audio_amount`), as
/// `Audio: 3 MB of 10 MB` in patch info and `Patch audio: 3 MB of 10 MB` under
/// a module's audio slots: quiet small text, read where a screen reader
/// reaches it (module-data.md, Limits). `quiet` is the quiet text colour.
pub(super) fn audio_amount(words: &str, quiet: Color) -> Element {
    const WHAT: &str = "The patch's audio, as its limit counts it, and the most a patch can hold.";
    small(words, quiet)
        .hover_text(WHAT)
        .key("audio_amount")
        .access(Access::label(words.to_string()).description(WHAT))
}

/// A column of rows keyed `key`, so each row's ID is `…/<key>/<name>`.
fn rows_column(rows: impl IntoIterator<Item = Element>, key: &'static str) -> Element {
    col(rows).spacing(style::SPACE_GAP).width(Length::FILL).key(key)
}

/// One audio slot (`<t>/data/<name>`): its label and what it holds, then
/// **Load audio file** (`…/load`). While a file the player picked loads, the
/// button keeps its place in the Tab order, its description says what loads,
/// and a press says that again.
fn buffer_row(row: &BufferRow, looks: Looks) -> Element {
    let load = button(
        "load",
        "Load audio file",
        &format!("Load audio file into {}", row.label),
        ButtonRole::Secondary,
    );
    let load = match row.loading {
        true => load.access(
            Access::new(Role::Button, format!("Load audio file into {}", row.label))
                .description(row.text.clone())
                .action(Action::Click),
        ),
        false => load,
    };
    let words = format!("{}: {}", row.label, row.text);
    let line = Element::row([
        Element::text(row.label, style::CONTROL_TEXT)
            .colour(looks.text)
            .width(Length::FILL),
        small(&row.text, looks.quiet),
    ])
    .spacing(style::SPACE_SMALL)
    .align_y(Align::Center)
    .width(Length::FILL)
    .hover_text(row.description)
    .key("holds")
    .access(Access::label(words).description(row.description));
    col([line, load])
        .spacing(style::SPACE_SMALL)
        .width(Length::FILL)
        .key(row.name)
}

/// One tuning slot (`<t>/data/<name>`): its label and what it holds, then
/// **Import Scala file** (`…/import`) and, while it holds a tuning, **Clear**
/// (`…/clear`). The row cuts a long name; its hover text and a screen reader
/// have the whole (scale-and-tuning.md, Import).
fn tuning_row(row: &TuningRow, looks: Looks) -> Element {
    let words = format!("{}: {}", row.label, row.whole);
    let hover = format!("{}. {}", row.whole, row.description);
    let line = Element::row([
        Element::text(row.label, style::CONTROL_TEXT)
            .colour(looks.text)
            .width(Length::FILL),
        small(&row.text, looks.quiet),
    ])
    .spacing(style::SPACE_SMALL)
    .align_y(Align::Center)
    .width(Length::FILL)
    .hover_text(hover)
    .key("holds")
    .access(Access::label(words).description(row.description));
    let mut buttons = vec![button(
        "import",
        "Import Scala file",
        &format!("Import Scala file into {}", row.label),
        ButtonRole::Secondary,
    )];
    if row.holds {
        buttons.push(button(
            "clear",
            "Clear",
            "Clear the imported tuning",
            ButtonRole::Secondary,
        ));
    }
    let buttons = Element::row(buttons).spacing(style::SPACE_SMALL);
    col([line, buttons])
        .spacing(style::SPACE_SMALL)
        .width(Length::FILL)
        .key(row.name)
}

/// **Drives**: one group per output, each line a button that selects its
/// target (`<t>/drives/<output>/<assignment>`).
fn drives(groups: &[DrivesGroup], looks: Looks) -> Element {
    let mut parts = vec![Element::text("Drives", style::CONTROL_TEXT).colour(looks.text)];
    for group in groups {
        let mut lines = vec![Element::text(group.output, style::SMALL_TEXT).colour(looks.quiet)];
        for line in &group.lines {
            let name = format!("{}: {}", group.output, line.text);
            let colour = if line.enabled { looks.text } else { looks.quiet };
            lines.push(
                Element::text(line.text.clone(), style::SMALL_TEXT)
                    .colour(colour)
                    .padding(Padding::symmetric(style::SPACE_TIGHT, style::SPACE_ROW))
                    .width(Length::FILL)
                    .looks(ButtonRole::Plain.looks())
                    .key(line.id.0)
                    .focusable()
                    .takes_first(ESCAPE)
                    .access(Access::new(Role::Button, name).action(Action::Click)),
            );
        }
        parts.push(
            col(lines)
                .spacing(style::SPACE_SMALL)
                .width(Length::FILL)
                .key(group.output),
        );
    }
    col(parts)
        .spacing(style::SPACE_SMALL)
        .width(Length::FILL)
        .key("drives")
        .access(Access::new(Role::Group, "Drives"))
}

/// One line per port under Inputs and Outputs, its description in hover
/// text (`<t>/port/<direction>/<label>`).
fn ports(m: &ModuleRows, looks: Looks) -> Element {
    let mut groups: Vec<(&'static str, Vec<Element>)> = Vec::new();
    for port in &m.ports {
        if groups.last().is_none_or(|(direction, _)| *direction != port.direction) {
            groups.push((port.direction, Vec::new()));
        }
        let words = format!("{} {}: {}. {}", port.direction, port.label, port.details, port.connects);
        let line = col([
            Element::row([
                // The jack first, as on the tile, with no node: the label
                // and the details say its type.
                jack(&port.jack, style::PANEL_FILL),
                Element::text(port.label, style::SMALL_TEXT)
                    .colour(looks.text)
                    .width(Length::FILL),
                Element::text(port.details.clone(), style::SMALL_TEXT).colour(looks.quiet),
            ])
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .width(Length::FILL),
            // Where it connects, as the canvas hover says it.
            small(&port.connects, looks.quiet),
        ])
        .width(Length::FILL)
        .hover_text(port.description.clone())
        .key(port.label)
        .access(Access::label(words).description(port.description.clone()));
        groups.last_mut().expect("pushed above").1.push(line);
    }
    // About 18 px from one port to the next, and 8 px above a group's
    // heading after the first, so the groups read apart (#901).
    let columns = groups.into_iter().enumerate().flat_map(|(at, (direction, lines))| {
        let heading = if direction == "Input" { "Inputs" } else { "Outputs" };
        let above = if at == 0 {
            0.0
        } else {
            style::PORT_GROUP_GAP - style::PORT_SPACING
        };
        [
            Element::text(heading, style::SMALL_TEXT)
                .colour(looks.quiet)
                .padding(Padding {
                    top: above,
                    ..Padding::all(0.0)
                }),
            col(lines)
                .spacing(style::PORT_LINE_SPACING)
                .width(Length::FILL)
                .key(direction),
        ]
    });
    col(columns)
        .spacing(style::PORT_SPACING)
        .width(Length::FILL)
        .key("port")
}

/// One parameter's row (`<row>` is its UI ID): its label line, with the
/// Expose buttons inside a sub-patch and the value field at the right, its
/// value control and Range, its MIDI mapping, and its modulation. `label`
/// is the parameter's label, or the surface name on a sub-patch tile.
pub(super) fn param_row(module: u32, label: &str, p: &ParamRow, own: Option<&ExposureRow>, shown: Shown) -> Element {
    let looks = shown.looks;
    let name = match &p.unused {
        Some(unused) => format!("{label}, {unused}"),
        None => label.to_string(),
    };
    let mut access = Access::new(Role::Group, name);
    if !p.description.is_empty() {
        access = access.description(p.description);
    }
    let mut parts = Vec::new();
    match &p.mode {
        ParamMode::MidiClock => {
            let words = format!("{label}   {}   ·   MIDI clock", p.value);
            let heard = format!("{label} {}, controlled by MIDI clock", p.value);
            parts.push(body(&words, looks.text).key("clock").access(Access::label(heard)));
        }
        ParamMode::Learn { armed, detail } => {
            parts.push(midi(module, p, label, Some((*armed, detail.as_str())), looks));
        }
        ParamMode::Edit {
            position,
            step,
            control,
            assignments,
        } => {
            parts.push(head(label, p, own, looks));
            let ghost = p.mapping_options.as_ref().and_then(|row| row.ghost);
            let value = value_control(label, p, *position, *step, control, ghost, looks);
            parts.push(match &p.range {
                Some(range) => Element::row([value, range_select(range, looks)])
                    .spacing(style::SPACE_GAP)
                    .align_y(Align::Center)
                    .width(Length::FILL),
                None => value,
            });
            if let Some(reason) = p.field.as_ref().and_then(|field| field.error.as_deref()) {
                parts.push(warning(reason, false, looks.danger).key("field_error"));
            }
            if p.mapping.is_some() {
                parts.push(midi(module, p, label, None, looks));
            }
            if !assignments.is_empty() {
                parts.push(modulation(assignments, looks));
            }
        }
    }
    let mut row = col(parts).spacing(style::SPACE_GAP).width(Length::FILL);
    // A dragged output over a row that takes it lights the row
    // (modulation.md); the row hears the pointer come and go.
    if p.accepts_drop {
        row = row.reports_hover();
        if shown.drop_row == Some((module, p.index)) {
            row = row.background(looks.drop).radius(style::DROP_ROW_RADIUS);
        }
    }
    row.key(last(&p.ui)).access(access)
}

/// **Displays**: one row per display, with its Expose buttons, in groups by
/// the kind key in their IDs (`<t>/displays/<kind>/<name>`). Nothing with no
/// rows.
fn displays(rows: &[DisplayRow], looks: Looks) -> Option<Element> {
    if rows.is_empty() {
        return None;
    }
    let mut groups: Vec<(IdKey, Vec<Element>)> = Vec::new();
    for row in rows {
        let keys = row.ui.keys();
        let kind = keys[keys.len() - 2].clone();
        let drags = row.exposure.is_some();
        let mut parts = vec![label(&row.label, row.description.clone(), drags, row.drag_tip, looks)];
        parts.extend(expose_line(row.own.as_ref(), row.exposure.as_ref(), looks));
        let element = col(parts)
            .spacing(style::SPACE_TIGHT)
            .width(Length::FILL)
            .key(last(&row.ui))
            .access(Access::new(Role::Group, row.label.clone()).description(row.description.clone()));
        match groups.iter_mut().find(|(key, _)| *key == kind) {
            Some((_, rows)) => rows.push(element),
            None => groups.push((kind, vec![element])),
        }
    }
    let heading = Element::text("Displays", style::CONTROL_TEXT).colour(looks.text);
    let groups = groups
        .into_iter()
        .map(|(kind, rows)| col(rows).spacing(style::SPACE_GAP).width(Length::FILL).key(kind));
    Some(
        col(std::iter::once(heading).chain(groups))
            .spacing(style::SPACE_GAP)
            .width(Length::FILL)
            .key(super::super::ids::DISPLAYS)
            .access(Access::new(Role::Group, "Displays")),
    )
}

/// The line of a row's Expose or Unexpose buttons: `own` for the tile's own
/// surface, then the enclosing sub-patch's. It wraps: two surfaces, each with
/// the name it is exposed as, can be wider than the column on their own.
fn expose_line(own: Option<&ExposureRow>, enclosing: Option<&ExposureRow>, looks: Looks) -> Option<Element> {
    let buttons: Vec<Element> = own
        .map(|exposure| expose(exposure, true, looks))
        .into_iter()
        .chain(enclosing.map(|exposure| expose(exposure, false, looks)))
        .collect();
    (!buttons.is_empty()).then(|| {
        Element::row(buttons)
            .spacing(style::SPACE_GAP)
            .align_y(Align::Center)
            .wrap()
            .key("expose")
    })
}

/// A row's label with its hover text, keyed, as hover text needs. With
/// an Expose button for the enclosing surface (`drags`) it is a drag
/// source, whose drag exposes the row's item (panels.md, Expose by drag,
/// From the inspector), and with `tip` its hover text ends with the drag's
/// tip.
fn label(text: &str, hover: String, drags: bool, tip: bool, looks: Looks) -> Element {
    let hover = if tip {
        format!("{hover}\n{}", crate::pane::edit::expose::ROW_TIP)
    } else {
        hover
    };
    let label = Element::text(text.to_string(), style::BODY_TEXT)
        .colour(looks.text)
        .key(super::super::ids::LABEL)
        .hover_text(hover);
    if drags { label.drag_source() } else { label }
}

/// The label line: the label, with the description and the patch name in
/// hover text, the Expose buttons, the "not used" note, and the value
/// field or the value as text.
fn head(label: &str, p: &ParamRow, own: Option<&ExposureRow>, looks: Looks) -> Element {
    let hover = match &p.name {
        Some(name) => format!("{}\n{name}", p.description),
        None => p.description.to_string(),
    };
    let mut line = vec![self::label(label, hover, p.exposure.is_some(), p.drag_tip, looks)];
    line.push(Element::space(Length::FILL, Length::Shrink));
    if let Some(unused) = &p.unused {
        line.push(Element::text(unused.clone(), style::SMALL_TEXT).colour(looks.quiet));
    }
    line.push(match &p.field {
        Some(field) => value_field(label, field, &p.value, looks),
        None => Element::text(p.value.clone(), style::BODY_TEXT)
            .colour(looks.quiet)
            .key("shown")
            .access(Access::label(p.value.clone())),
    });
    // The value sits at the right of the label line, as on every row
    // (#901), so the line never wraps it away.
    let line = Element::row(line)
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .width(Length::FILL);
    // A sub-patch's Expose or Unexpose buttons go on their own line under it.
    let Some(buttons) = expose_line(own, p.exposure.as_ref(), looks) else {
        return line;
    };
    Element::column([line, buttons])
        .spacing(style::SPACE_TIGHT)
        .width(Length::FILL)
}

/// The Expose or Unexpose button for its surface, keyed by that role, with
/// the name it is exposed as before it.
fn expose(exposure: &ExposureRow, own: bool, looks: Looks) -> Element {
    let label = exposure.button_label();
    let key = if own { "own" } else { "enclosing" };
    let (name, shown_name) = match &exposure.name {
        Some(name) => (format!("{label}, exposed as {name}"), Some(format!("as {name}"))),
        None => (label.clone(), None),
    };
    let button = Element::text(label, style::SMALL_TEXT)
        .padding(Padding::all(style::SPACE_HAIR))
        .looks(ButtonRole::Plain.looks())
        .key(key)
        .takes_first(ESCAPE);
    // An off button says why, and stays a stop so the keys find it
    // (ui-layer.md, section 6, rule 2).
    let button = match exposure.off {
        Some(reason) => button.focusable_while_off().hover_text(reason).access(
            Access::new(Role::Button, format!("{name}. {reason}")).states(States {
                disabled: true,
                ..States::default()
            }),
        ),
        None => button
            .focusable()
            .access(Access::new(Role::Button, name).action(Action::Click)),
    };
    match shown_name {
        Some(words) => Element::row([Element::text(words, style::SMALL_TEXT).colour(looks.quiet), button])
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center),
        None => button,
    }
}

/// The value field: the typed value, with a danger outline and its reason
/// in hover text while the text is not a value (panel-widgets.md, Typing
/// a value).
fn value_field(label: &str, field: &ValueField, value: &str, looks: Looks) -> Element {
    let (border, width) = match &field.error {
        Some(_) => (looks.danger, style::INVALID_BORDER),
        None => (looks.field.border, style::FIELD_BORDER),
    };
    let mut access = Access::new(Role::TextInput, format!("{label} value"));
    if let Some(reason) = &field.error {
        access = access.description(reason.clone());
    }
    let mut element = Element::field(field.text.clone(), style::BODY_TEXT, style::CARET_MARGIN)
        .placeholder(value.to_string(), looks.quiet)
        .padding(Padding::all(style::SPACE_HAIR))
        .background(looks.field.fill)
        .border(width, border)
        .radius(looks.field.radius)
        .width(Length::Fixed(VALUE_FIELD_WIDTH))
        .key("field")
        .takes_first(ESCAPE)
        .access(access);
    if let Some(reason) = &field.error {
        element = element.hover_text(reason.clone());
    }
    element
}

/// The value control (`<row>/value`): a slider, a switch, or a select.
fn value_control(
    label: &str,
    p: &ParamRow,
    position: f32,
    step: f32,
    control: &ParamControl,
    ghost: Option<f32>,
    looks: Looks,
) -> Element {
    match control {
        ParamControl::Slider => {
            // A whole-number parameter steps one value by key and by drag;
            // a continuous one 1% of the travel by key, 0.1% with Shift, and
            // drags freely (the decisions row of 2026-11-11).
            // By the parameter's kind, as `param::slider_step` decides
            // the step: a seed spans 1 to 65535, so its step is far under
            // 0.001 and still one value (CodeRabbit on #900).
            let whole = p.spec.options.integer && p.spec.max > p.spec.min;
            // A double-click resets it to the parameter's default, placed
            // on the travel this row shows: the knob's, or the exposed
            // range on a sub-patch row (ui-layer.md, section 5, rule 16).
            let default = p.spec.normalize(p.spec.default).clamp(0.0, 1.0);
            let slider = Slider::new(position, style::SLIDER).ghost(ghost).default(default);
            let slider = if whole {
                slider.key_step(step).fine_key_step(step).drag(Drag::Step(step))
            } else {
                slider
            };
            // The number a screen reader hears, as the item list gives it.
            let number = crate::param::SliderNumber::parameter(&p.spec, position, Some(step));
            Element::slider(slider).key("value").access(
                Access::new(Role::Slider, label)
                    .description(p.value.clone())
                    .value(Value::Number {
                        value: number.value,
                        min: number.min,
                        max: number.max,
                        step: number.step,
                    })
                    .action(Action::Increment)
                    .action(Action::Decrement)
                    .action(Action::SetValue),
            )
        }
        // The state in the parameter's own words beside the track, and the
        // name that does not change with it (the WAI-ARIA switch pattern).
        ParamControl::Switch { on } => {
            let shown = if *on { "On" } else { "Off" };
            crate::switch::switch(style::SWITCH_LOOK, label, shown, *on)
                // The pointer target's floor, as the slider's.
                .height(Length::Fixed(style::SLIDER.target))
                .key("value")
        }
        ParamControl::PickList { choices, selected } => {
            let options = choices.iter().map(ToString::to_string).collect();
            Element::select(Select::new(label, options, Some(*selected), looks.select))
                .key("value")
                .width(Length::FILL)
        }
    }
}

/// The **Range** select: Full first, then each range (Brylie's decision,
/// 2026-11-25). Full is chosen while no listed range holds the value, and
/// choosing it sets the parameter's full range.
fn range_select(range: &RangeRow, looks: Looks) -> Element {
    let mut options = vec![FULL.to_string()];
    options.extend(range.choices.iter().cloned());
    let chosen = range.selected.map_or(0, |at| at + 1);
    Element::select(Select::new("Range", options, Some(chosen), looks.small_select))
        .width(Length::Fixed(RANGE_SELECT_WIDTH))
        .hover_text("Range: what a full turn of the control covers.")
        .key("range")
}

/// The Range select's first option: the parameter's full range.
pub(crate) const FULL: &str = "Full";

/// A row's MIDI part (`<row>/midi`): the mapping line, with Learn in learn
/// mode, the control it is mapped to otherwise, and Options and × while it
/// has a mapping; then the settings, while they are open. `learn` is
/// learn mode's armed state and detail.
fn midi(module: u32, p: &ParamRow, label: &str, learn: Option<(bool, &str)>, looks: Looks) -> Element {
    let _ = module;
    let mut line = Vec::new();
    let heard = match learn {
        Some((armed, detail)) => {
            let role = if armed {
                ButtonRole::Primary
            } else {
                ButtonRole::Secondary
            };
            let name = format!("Learn {label} {detail}").trim_end().to_string();
            line.push(
                Element::row([
                    Element::text(label.to_string(), style::BODY_TEXT).width(Length::FILL),
                    Element::text(detail.to_string(), style::BODY_TEXT),
                ])
                .padding(style::BUTTON_PADDING)
                .radius(role.tokens().radius)
                .looks(role.looks())
                .width(Length::FILL)
                .key("learn")
                .focusable()
                .takes_first(ESCAPE)
                .access(
                    Access::new(Role::Button, name)
                        .value(Value::On(armed))
                        .action(Action::Click),
                ),
            );
            "MIDI mapping".to_string()
        }
        None => {
            let control = p.mapping.clone().unwrap_or_default();
            line.push(
                Element::text(control.clone(), style::SMALL_TEXT)
                    .colour(looks.quiet)
                    .width(Length::FILL),
            );
            format!("MIDI: {control}")
        }
    };
    if p.mapping.is_some() {
        line.push(
            Element::text("Options", style::SMALL_TEXT)
                .padding(Padding::all(style::SPACE_HAIR))
                .looks(ButtonRole::Plain.looks())
                .key("options")
                .focusable()
                .takes_first(ESCAPE)
                .access(Access::new(Role::Button, "MIDI mapping options").action(Action::Click)),
        );
        line.push(remove("remove", "Remove MIDI mapping"));
    }
    let mut parts = vec![
        Element::row(line)
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .width(Length::FILL)
            .key("line")
            .access(Access::new(Role::Group, heard)),
    ];
    if let Some(row) = p.mapping_options.as_ref().filter(|row| row.open) {
        parts.push(settings(row, looks));
    }
    col(parts).spacing(style::SPACE_TIGHT).width(Length::FILL).key("midi")
}

/// A mapping's settings (`<row>/midi/settings`): mode, then range and
/// invert, or the encoding for Relative (midi-learn.md, Mapping modes).
fn settings(row: &MappingRow, looks: Looks) -> Element {
    let options = row.options;
    let label = |words: &'static str| Element::text(words, style::SMALL_TEXT).colour(looks.quiet);
    let line = |parts: Vec<Element>| {
        Element::row(parts)
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .width(Length::FILL)
    };
    let modes = [
        MidiMode::Absolute,
        MidiMode::Pickup,
        MidiMode::Relative(encoding_of(options.mode).unwrap_or_default()),
    ];
    let at = modes
        .iter()
        .position(|mode| std::mem::discriminant(mode) == std::mem::discriminant(&options.mode));
    let names = modes.iter().map(|mode| mode_name(*mode).to_string()).collect();
    let mut parts = vec![line(vec![
        label("Mode"),
        Element::space(Length::FILL, Length::Shrink),
        Element::select(Select::new("MIDI mode", names, at, looks.small_select))
            .width(Length::Fixed(MIDI_SELECT_WIDTH))
            .key("mode"),
    ])];
    if let Some(encoding) = encoding_of(options.mode) {
        let names = ENCODINGS.iter().map(|e| encoding_name(*e).to_string()).collect();
        let at = ENCODINGS.iter().position(|e| *e == encoding);
        parts.push(line(vec![
            label("Encoding"),
            Element::space(Length::FILL, Length::Shrink),
            Element::select(Select::new("Encoding", names, at, looks.small_select))
                .width(Length::Fixed(MIDI_SELECT_WIDTH))
                .key("encoding"),
        ]));
    } else {
        let bad = row.range_error.is_some();
        let field = |text: &str, key: &'static str, name: &'static str| {
            let (border, width) = if bad {
                (looks.danger, style::INVALID_BORDER)
            } else {
                (looks.field.border, style::FIELD_BORDER)
            };
            let mut access = Access::new(Role::TextInput, name);
            if let Some(reason) = &row.range_error {
                access = access.description(reason.clone());
            }
            Element::field(text.to_string(), style::SMALL_TEXT, style::CARET_MARGIN)
                .padding(Padding::all(style::SPACE_HAIR))
                .background(looks.field.fill)
                .border(width, border)
                .radius(looks.field.radius)
                .width(Length::Fixed(RANGE_FIELD_WIDTH))
                .key(key)
                .takes_first(ESCAPE)
                .access(access)
        };
        parts.push(line(vec![
            label("Range"),
            Element::space(Length::FILL, Length::Shrink),
            field(&row.low, "low", "MIDI range low"),
            label("to"),
            field(&row.high, "high", "MIDI range high"),
        ]));
        if let Some(reason) = &row.range_error {
            parts.push(warning(reason, false, looks.danger).key("range_error"));
        }
        parts.push(Element::checkbox("Invert", style::SMALL_TEXT, options.invert, style::CHECK_MARK).key("invert"));
    }
    if let Some(note) = &row.range_note {
        parts.push(
            small(note, looks.quiet)
                .key("range_note")
                .access(Access::label(note.clone())),
        );
    }
    col(parts)
        .spacing(style::SPACE_TIGHT)
        .width(Length::FILL)
        .key("settings")
}

/// A Relative mapping's encodings, in the order the select lists them.
pub(crate) const ENCODINGS: [MidiEncoding; 3] = [
    MidiEncoding::Offset64,
    MidiEncoding::TwosComplement,
    MidiEncoding::SignBit,
];

/// A row's assignments' cards (`<row>/assignment/<id>`). New ones come
/// from the tile's one **Add modulation…** chooser, at the end of its
/// rows (`chooser.rs`).
fn modulation(assignments: &[AssignmentRow], looks: Looks) -> Element {
    let cards = assignments.iter().map(|a| card(a, looks));
    col(cards)
        .spacing(style::SPACE_GAP)
        .width(Length::FILL)
        .key("assignment")
}

/// One assignment's card, as the matrix's without its target line: On,
/// the source, ×, the polarity, and the depth with its text.
fn card(a: &AssignmentRow, looks: Looks) -> Element {
    let polarities = a.polarities.iter().map(ToString::to_string).collect();
    let at = a.polarities.iter().position(|choice| *choice == a.polarity);
    col([
        Element::row([
            Element::checkbox("On", style::SMALL_TEXT, a.enabled, style::CHECK_MARK).key("on"),
            Element::text(a.source.clone(), style::SMALL_TEXT)
                .colour(looks.text)
                .width(Length::FILL),
            remove("remove", "Remove modulation"),
        ])
        .spacing(style::SPACE_SMALL)
        .align_y(Align::Center)
        .width(Length::FILL),
        Element::select(Select::new("Polarity", polarities, at, looks.quiet_select))
            .width(Length::Shrink)
            .key("polarity"),
        Element::row([
            Element::slider(
                Slider::new((a.depth + 1.0) / 2.0, style::SLIDER)
                    .centred()
                    .key_step(0.005)
                    .fine_key_step(0.0005),
            )
            .key("depth")
            .access(
                Access::new(Role::Slider, "Depth")
                    .description(a.depth_text.clone())
                    .value(Value::Number {
                        value: crate::modulation::percent_value(a.depth),
                        min: -100.0,
                        max: 100.0,
                        step: Some(1.0),
                    })
                    .action(Action::Increment)
                    .action(Action::Decrement)
                    .action(Action::SetValue),
            ),
            Element::text(a.depth_text.clone(), style::SMALL_TEXT)
                .colour(looks.text)
                .width(Length::Fixed(DEPTH_TEXT_WIDTH)),
        ])
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .width(Length::FILL),
    ])
    .spacing(style::SPACE_TIGHT)
    .padding(style::SPACE_GAP)
    .width(Length::FILL)
    .background(looks.card_fill)
    .border(style::RULE, looks.card_border)
    .radius(style::CARD_RADIUS)
    .key(a.id.0)
    .access(Access::new(Role::Group, format!("Modulation from {}", a.source)))
}

/// An unknown module's inspector: its kind, what it is, its Label field
/// and Apply, its saved values, and each link with its ×.
pub(super) fn unknown(m: &UnknownRows, looks: Looks) -> Element {
    const ABOUT: &str =
        "This version of LoomDSP does not have this module. It makes no sound. Its settings are kept and saved.";
    let mut parts = vec![
        Element::text(m.kind.clone(), style::HEADING_TEXT)
            .colour(looks.text)
            .key("kind")
            .access(Access::label(m.kind.clone())),
        body(ABOUT, looks.text).key("about").access(Access::label(ABOUT)),
        Element::text("Label", style::BODY_TEXT).colour(looks.text),
        Element::row([
            Element::field(m.label.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
                .placeholder("Label", looks.quiet)
                .padding(style::FIELD_PADDING)
                .background(looks.field.fill)
                .border(style::FIELD_BORDER, looks.field.border)
                .radius(looks.field.radius)
                .width(Length::FILL)
                .key("label")
                .takes_first(ESCAPE)
                .access(Access::new(Role::TextInput, "Label")),
            button("apply", "Apply", "Apply label", ButtonRole::Secondary),
        ])
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .width(Length::FILL),
    ];
    if !m.params.is_empty() {
        let saved = m.params.iter().map(|(name, value)| {
            let words = format!("{name}: {value}");
            body(&words, looks.text).key(name.as_str()).access(Access::label(words))
        });
        parts.push(col(saved).spacing(style::SPACE_GAP).width(Length::FILL).key("saved"));
    }
    let (mut assignments, mut midi) = (Vec::new(), Vec::new());
    for link in &m.links {
        let (list, key, words) = match link {
            UnknownLink::Assignment { id, text } => (&mut assignments, IdKey::from(*id), text),
            UnknownLink::Midi { index, text } => (&mut midi, IdKey::from(*index as u32), text),
        };
        list.push(
            Element::row([
                Element::text(words.clone(), style::SMALL_TEXT)
                    .colour(looks.text)
                    .width(Length::FILL),
                remove("remove", "Remove link"),
            ])
            .align_y(Align::Center)
            .width(Length::FILL)
            .key(key)
            .access(Access::new(Role::Group, words.clone())),
        );
    }
    let mut links = Vec::new();
    if !assignments.is_empty() {
        links.push(
            col(assignments)
                .spacing(style::SPACE_GAP)
                .width(Length::FILL)
                .key("assignment"),
        );
    }
    if !midi.is_empty() {
        links.push(col(midi).spacing(style::SPACE_GAP).width(Length::FILL).key("midi"));
    }
    if !links.is_empty() {
        parts.push(col(links).spacing(style::SPACE_GAP).width(Length::FILL).key("link"));
    }
    col(parts).spacing(style::SPACE_GAP).width(Length::FILL)
}

/// A slot's inspector: its name, its role, the Part select, a note, the
/// part's role rows, a group of the part's other rows under its heading,
/// and Dissolve slot.
pub(super) fn slot(s: &SlotRows, shown: Shown) -> Element {
    let looks = shown.looks;
    let role = format!("Slot for {}", s.role);
    let mut parts = vec![
        Element::text(s.name.clone(), style::HEADING_TEXT)
            .colour(looks.text)
            .key("name")
            .access(Access::label(s.name.clone())),
        body(&role, looks.quiet).key("role").access(Access::label(role.clone())),
    ];
    let names = s.choices.iter().map(|choice| choice.label.clone()).collect();
    let current = s.choices.iter().position(|choice| choice.current);
    parts.push(
        Element::row([
            Element::text("Part", style::BODY_TEXT).colour(looks.text),
            Element::select(Select::new("Part", names, current, looks.select))
                .width(Length::Shrink)
                .key("part"),
        ])
        .spacing(style::SPACE_ROW)
        .align_y(Align::Center),
    );
    if let Some(note) = &s.note {
        parts.push(body(note, looks.quiet).key("note").access(Access::label(note.clone())));
    }
    if let Some(under) = &s.rows_id {
        let mut inside = slot_rows(&s.role_params, shown);
        if !s.other_params.is_empty() {
            let heading = format!("{} only", s.part.clone().unwrap_or_default());
            let mut others = vec![body(&heading, looks.quiet)];
            others.extend(slot_rows(&s.other_params, shown));
            inside.push(
                col(others)
                    .spacing(style::SPACE_GAP)
                    .width(Length::FILL)
                    .key("others")
                    .access(Access::new(Role::Group, heading)),
            );
        }
        inside.extend(displays(&s.displays, looks));
        // The part's keys after the slot's: its descriptor ID, or
        // `subpatch` and its key, one column each.
        let depth = super::super::ids::panel(s.id).keys().len();
        let mut element = col(inside).spacing(style::SPACE_GAP).width(Length::FILL);
        for key in under.keys()[depth..].iter().rev() {
            element = col([element.key(key.clone())]).width(Length::FILL);
        }
        parts.push(element);
    }
    if let Some(add) = &s.add {
        parts.push(super::chooser::view(add, looks));
    }
    if s.resets_clip {
        parts.push(button("reset_clip", "Reset clip", "Reset clip", ButtonRole::Secondary));
    }
    if s.part.is_some() {
        parts.push(button(
            "dissolve",
            "Dissolve slot",
            "Dissolve slot",
            ButtonRole::Secondary,
        ));
    }
    col(parts).spacing(style::SPACE_GAP).width(Length::FILL)
}

/// A slot's rows, grouped by their kind key (`param`, `exposed`), each
/// group in order.
fn slot_rows(rows: &[(String, u32, ParamRow)], shown: Shown) -> Vec<Element> {
    let mut out: Vec<(IdKey, Vec<Element>)> = Vec::new();
    for (label, module, row) in rows {
        let keys = row.ui.keys();
        let kind = keys[keys.len() - 2].clone();
        if out.last().is_none_or(|(last, _)| *last != kind) {
            out.push((kind.clone(), Vec::new()));
        }
        out.last_mut()
            .expect("pushed above")
            .1
            .push(param_row(*module, label, row, None, shown));
    }
    out.into_iter()
        .map(|(kind, rows)| col(rows).spacing(style::SPACE_GAP).width(Length::FILL).key(kind))
        .collect()
}

/// A line of body text in `colour`, wrapping to the column.
fn body(words: &str, colour: Color) -> Element {
    Element::text(words.to_string(), style::BODY_TEXT)
        .colour(colour)
        .wrap()
        .width(Length::FILL)
}

/// A port's jack, drawn from the same boxes the tile draws
/// (`loom_canvas::jack_parts`: its size from `DARK`, its look from the
/// style), centred in a box as
/// wide as the widest jack reaches, on `ground`, the fill it sits on.
pub(in crate::inspector) fn jack(view: &crate::inspector::JackView, ground: Color) -> Element {
    let side = jack_box_side();
    Element::drawing(jack_quads(view, ground), side, side)
}

/// The boxes a port's jack paints, from the drawing's top left corner: in
/// the view's own colour, the one its snapshot reports, on `ground`.
pub(in crate::inspector) fn jack_quads(view: &crate::inspector::JackView, ground: Color) -> Vec<loom_ui::paint::Quad> {
    let style = crate::canvas::canvas_style();
    let side = jack_box_side();
    loom_canvas::jack_parts(
        view.kind,
        loom_ui_core::Point::new(side * 0.5, side * 0.5),
        view.paint,
        view.filled,
        ground,
        style,
    )
    .into_iter()
    .map(|part| loom_ui::paint::Quad {
        rect: part.rect,
        fill: part.fill,
        border: part.border,
        border_width: part.border_width,
        radius: part.radius,
        angle: part.angle,
    })
    .collect()
}

/// The side of the box a jack is drawn in: twice the farthest any jack
/// reaches from its centre, so every jack's line lines up.
pub(in crate::inspector) fn jack_box_side() -> f32 {
    loom_style::JackShape::ALL
        .into_iter()
        .map(|shape| 2.0 * loom_style::DARK.jack_reach(shape))
        .fold(0.0, f32::max)
        .ceil()
}

/// A warning's line under the field it is about: the word `Warning:` and
/// its reason, so it reads without colour, beside the field's 3 px border
/// (visual-system.md, The inspector). In the error colour on the panel; on
/// a raised fill, where the error colour is under 4.5:1, in the warning
/// red's text tint (`roles.warning_text`), never another hue. An outline
/// triangle comes before the word, in the error colour on either fill
/// (3:1 is its floor), with no node of its own.
pub(in crate::inspector) fn warning(reason: &str, raised: bool, danger: Color) -> Element {
    let words = format!("Warning: {reason}");
    let colour = if raised { style::WARNING_TINT } else { danger };
    let text = small(&words, colour);
    let line = match style::icon_look("warning", danger) {
        Some(look) => Element::row([Element::icon(look, style::ICON_ROW), text])
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .width(Length::FILL),
        None => text,
    };
    // A status, so a screen reader says the reason as it appears, as it
    // does the status bar's (ui-layer.md, section 7).
    line.access(Access::new(Role::Status, "").value(loom_ui::access::Value::Text(words)))
}

/// A line of small text in `colour`, wrapping to the column.
fn small(words: &str, colour: Color) -> Element {
    Element::text(words.to_string(), style::SMALL_TEXT)
        .colour(colour)
        .wrap()
        .width(Length::FILL)
}

/// A button in `role`, keyed `key`, showing `label`, named `name`.
fn button(key: &'static str, label: &'static str, name: &str, role: ButtonRole) -> Element {
    Element::text(label, style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key(key)
        .focusable()
        .takes_first(ESCAPE)
        .access(Access::new(Role::Button, name).action(Action::Click))
}

/// The small × that removes a row's item, named and with hover text for
/// what it removes (panels.md, The inspector).
fn remove(key: &'static str, what: &'static str) -> Element {
    Element::text("×", style::CONTROL_TEXT)
        .padding(Padding::symmetric(0.0, style::SPACE_GAP))
        .looks(ButtonRole::Plain.looks())
        .hover_text(what)
        .key(key)
        .focusable()
        .takes_first(ESCAPE)
        .access(Access::new(Role::Button, what).action(Action::Click))
}

/// A sub-patch tile's inspector (sub-patches.md, Editor model): its name
/// field, what it is, its ports, Open, its mode rows, each exposed item's
/// row, and its Authors box, `authors` as typed while it has focus.
pub(super) fn sub_patch(s: &super::super::SubPatchRows, authors: &str, shown: Shown) -> Element {
    let looks = shown.looks;
    let mut parts = vec![
        Element::field(s.name.clone(), style::HEADING_TEXT, style::CARET_MARGIN)
            .placeholder("Sub-patch name", looks.quiet)
            .padding(style::FIELD_PADDING)
            .background(looks.field.fill)
            .border(style::FIELD_BORDER, looks.field.border)
            .radius(looks.field.radius)
            .width(Length::FILL)
            .key("name")
            .takes_first(ESCAPE)
            .access(Access::new(Role::TextInput, "Sub-patch name")),
        body("Sub-patch", looks.quiet)
            .key("kind")
            .access(Access::label("Sub-patch")),
    ];
    let ports: Vec<Element> = [("Inputs", &s.inputs), ("Outputs", &s.outputs)]
        .into_iter()
        .filter(|(_, ports)| !ports.is_empty())
        .map(|(label, ports)| {
            let words = format!("{label}: {}", ports.join(", "));
            body(&words, looks.text).key(label).access(Access::label(words))
        })
        .collect();
    if !ports.is_empty() {
        parts.push(col(ports).spacing(style::SPACE_GAP).width(Length::FILL).key("ports"));
    }
    parts.push(button_named(
        "open",
        "Open",
        format!("Open {}", s.name),
        ButtonRole::Secondary,
        true,
    ));
    if s.resets_clip {
        parts.push(button("reset_clip", "Reset clip", "Reset clip", ButtonRole::Secondary));
    }
    parts.extend(mode_rows(s, looks));
    if s.params.is_empty() && s.displays.is_empty() {
        const NOTHING: &str = "Nothing exposed. Open it and press Expose on a parameter or a display.";
        parts.push(
            body(NOTHING, looks.quiet)
                .key("nothing_exposed")
                .access(Access::label(NOTHING)),
        );
    }
    if !s.params.is_empty() {
        let rows = s.params.iter().map(|exposed| {
            // The Member control is the select's own: no Unexpose.
            let own = (!exposed.member).then_some(&exposed.own);
            param_row(exposed.module, &exposed.label, &exposed.row, own, shown)
        });
        parts.push(rows_column(rows, "exposed"));
        if let Some(add) = &s.add {
            parts.push(super::chooser::view(add, looks));
        }
    }
    parts.extend(displays(&s.displays, looks));
    parts.push(Element::text("Authors, one per line", style::BODY_TEXT).colour(looks.quiet));
    parts.push(
        Element::text_area(authors, style::CONTROL_TEXT, style::CARET_MARGIN)
            .placeholder("Author name", looks.quiet)
            .padding(style::FIELD_PADDING)
            .background(looks.field.fill)
            .border(style::FIELD_BORDER, looks.field.border)
            .radius(looks.field.radius)
            .width(Length::FILL)
            .key("authors")
            .takes_first(ESCAPE)
            .access(Access::new(Role::TextInput, "Authors, one per line")),
    );
    col(parts).spacing(style::SPACE_GAP).width(Length::FILL)
}

/// The mode rows (sub-patches.md, The editor for modes): the Mode select;
/// for a layer or a select, its members, each with Open, Up, Down, and
/// Remove (`<t>/members/<member>/…`), and Add member; for a stack, Copies,
/// Stereo spread, and each spread's slider (`<t>/spread/<name>`).
fn mode_rows(s: &super::super::SubPatchRows, looks: Looks) -> Vec<Element> {
    let mut parts = Vec::new();
    let modes = loom_patch::Mode::ALL;
    let names = modes.iter().map(|mode| mode.label().to_string()).collect();
    let at = modes.iter().position(|mode| *mode == s.mode);
    parts.push(
        Element::row([
            Element::text("Mode", style::BODY_TEXT).colour(looks.text),
            Element::select(Select::new("Mode", names, at, looks.select))
                .width(Length::Shrink)
                .key("mode"),
        ])
        .spacing(style::SPACE_ROW)
        .align_y(Align::Center),
    );
    if s.mode.has_members() {
        let last = s.members.len().saturating_sub(1);
        let mut members = vec![Element::text("Members", style::BODY_TEXT).colour(looks.quiet)];
        for (n, member) in s.members.iter().enumerate() {
            let name = format!("{}. {}", n + 1, member.name);
            let line = Element::row([
                Element::text(name.clone(), style::BODY_TEXT)
                    .colour(looks.text)
                    .width(Length::FILL),
                button_named(
                    "open",
                    "Open",
                    format!("Open {}", member.name),
                    ButtonRole::Secondary,
                    true,
                ),
                button_named(
                    "up",
                    "Up",
                    format!("Move {} up", member.name),
                    ButtonRole::Secondary,
                    n > 0,
                ),
                button_named(
                    "down",
                    "Down",
                    format!("Move {} down", member.name),
                    ButtonRole::Secondary,
                    n < last,
                ),
                button_named(
                    "remove",
                    "Remove",
                    format!("Remove {}", member.name),
                    ButtonRole::Secondary,
                    true,
                ),
            ])
            .spacing(style::SPACE_GAP)
            .align_y(Align::Center)
            .width(Length::FILL)
            .key(member.id)
            .access(Access::new(Role::Group, name));
            members.push(line);
        }
        parts.push(
            col(members)
                .spacing(style::SPACE_GAP)
                .width(Length::FILL)
                .key("members")
                .access(Access::new(Role::Group, "Members")),
        );
        parts.push(button_named(
            "add_member",
            "Add member",
            "Add member".to_string(),
            ButtonRole::Secondary,
            true,
        ));
    }
    if s.mode == loom_patch::Mode::Stack {
        let counts: Vec<String> = (1..=loom_patch::MOST_MEMBERS as u32).map(|n| n.to_string()).collect();
        let at = s.copies.checked_sub(1).map(|at| at as usize);
        parts.push(
            Element::row([
                Element::text("Copies", style::BODY_TEXT).colour(looks.text),
                Element::select(Select::new("Copies", counts, at, looks.select))
                    .width(Length::Shrink)
                    .key("copies"),
            ])
            .spacing(style::SPACE_ROW)
            .align_y(Align::Center),
        );
        parts.push(
            Element::checkbox("Stereo spread", style::BODY_TEXT, s.stereo_spread, style::CHECK_MARK)
                .key("stereo_spread"),
        );
        if !s.spread.is_empty() {
            let mut spreads = vec![Element::text("Spread", style::BODY_TEXT).colour(looks.quiet)];
            for spread in &s.spread {
                // To a tenth of a percent, the step Shift and an arrow key
                // move it.
                let percent = crate::modulation::percent_text(spread.amount);
                spreads.push(
                    Element::row([
                        Element::text(spread.name.clone(), style::BODY_TEXT).colour(looks.text),
                        Element::slider(
                            Slider::new(spread.amount, style::SLIDER)
                                .key_step(0.01)
                                .fine_key_step(0.001),
                        )
                        .key(spread.name.as_str())
                        .access(
                            Access::new(Role::Slider, format!("Spread of {}", spread.name))
                                .description(percent.clone())
                                .value(Value::Number {
                                    value: crate::modulation::percent_value(spread.amount),
                                    min: 0.0,
                                    max: 100.0,
                                    step: Some(1.0),
                                })
                                .action(Action::Increment)
                                .action(Action::Decrement)
                                .action(Action::SetValue),
                        ),
                        Element::text(percent, style::BODY_TEXT).colour(looks.text),
                    ])
                    .spacing(style::SPACE_ROW)
                    .align_y(Align::Center)
                    .width(Length::FILL),
                );
            }
            // The heading has no node of its own; each slider says what it
            // spreads.
            let column = col(spreads).spacing(style::SPACE_GAP).width(Length::FILL).key("spread");
            parts.push(column);
        }
    }
    parts
}

/// A button in `role`, keyed `key`, showing `label`, named `name`, turned
/// off unless `on`: no stop, and its node disabled (section 6, rule 2).
fn button_named(key: &'static str, label: &'static str, name: String, role: ButtonRole, on: bool) -> Element {
    let access = Access::new(Role::Button, name);
    let access = if on {
        access.action(Action::Click)
    } else {
        access.states(States {
            disabled: true,
            ..States::default()
        })
    };
    // A turned-off element is no stop, by its node (`is_stop`), as in
    // Preferences.
    Element::text(label, style::CONTROL_TEXT)
        .padding(style::BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .key(key)
        .focusable()
        .takes_first(ESCAPE)
        .access(access)
}
