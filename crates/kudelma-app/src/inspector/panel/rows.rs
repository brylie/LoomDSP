//! A module's, an unknown module's, and a slot's inspector as `kudelma-ui`
//! elements, drawn from the same rows as the UI snapshot. Every part's UI
//! ID follows the nesting on screen: an ID under another is inside it
//! (ui-layer.md, section 4). So the mapping line is
//! `<row>/midi/line/…`, its settings `<row>/midi/settings/…`, Add
//! modulation and its sources `<row>/modulation/…`, a value control
//! `<row>/value`, and a slot's part-only rows
//! `<slot>/<part>/others/…`.

use super::super::{
    AssignmentRow, BufferRow, DisplayRow, DrivesGroup, ExposureRow, MappingRow, ModuleRows, ParamControl, ParamMode,
    ParamRow, RangeRow, SlotRows, TextRow, TuningRow, UnknownLink, UnknownRows, ValueField, encoding_name, encoding_of,
    mode_name,
};
use crate::style::SunkField;
use crate::style::{self, Role as ButtonRole};
use kudelma_core::{MidiEncoding, MidiMode};
use kudelma_ui::access::{Access, Action, Role, States, Value};
use kudelma_ui::paint::Relief;
use kudelma_ui::{Align, Element, Length, NumberBox, Padding, Select, SelectStyle, Slider};
use kudelma_ui_core::{Color, IdKey, UiId};

mod notes;

/// The colours and looks the rows are painted in, from the style tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Looks {
    pub(super) text: Color,
    pub(super) quiet: Color,
    pub(super) field: style::FieldLook,
    pub(super) select: SelectStyle,
    pub(super) small_select: SelectStyle,
    pub(super) danger: Color,
    pub(super) drop: Color,
    pub(super) card_fill: Color,
}

/// What the rows need beyond their own model: their looks, and the row a
/// dragged output is over, while one is dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shown {
    pub(super) looks: Looks,
    pub(super) drop_row: Option<(u32, usize)>,
    /// How many icon buttons the list's pin column holds, the most any
    /// of its rows has: every row keeps that room, so the value boxes keep
    /// one right edge (designer, 2026-12-19).
    pub(super) pins: usize,
}

/// The width of one pin or ×: the row icon in its padding, a target of
/// 24 px or more.
const PIN_WIDTH: f32 = style::ICON_ROW + style::ICON_BUTTON_PADDING.left + style::ICON_BUTTON_PADDING.right;

/// The width of a pin column `room` buttons wide.
fn pin_column(room: usize) -> f32 {
    room as f32 * PIN_WIDTH + room.saturating_sub(1) as f32 * style::SPACE_SMALL
}

/// How many icon buttons a row's pin column needs: the tile's own ×, and
/// the enclosing surface's pin.
fn pin_count(own: Option<&ExposureRow>, enclosing: Option<&ExposureRow>) -> usize {
    usize::from(own.is_some()) + usize::from(enclosing.is_some())
}

/// The key each button and field of the rows takes first: Escape gives
/// the keys back to the canvas, as from the toolbar.
const ESCAPE: [kudelma_ui_core::Key; 1] = [kudelma_ui_core::Key::Escape];

/// The width of a parameter's value field.
const VALUE_FIELD_WIDTH: f32 = style::PANELS.value_field;

/// The width of a MIDI range field.
const RANGE_FIELD_WIDTH: f32 = style::PANELS.range_field;

/// The width of the MIDI mode and encoding selects.
const MIDI_SELECT_WIDTH: f32 = style::PANELS.midi_select;

/// The width of the Range select.
const RANGE_SELECT_WIDTH: f32 = style::PANELS.range_select;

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
        Element::row(icon.into_iter().chain([name, help_button(&m.name, looks)]))
            .spacing(style::SPACE_SMALL)
            .align_y(Align::Center)
            .width(Length::FILL),
        body(m.description, looks.quiet)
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
        parts.push(section("Parameters", looks));
        let pins = m
            .params
            .iter()
            .map(|p| pin_count(None, p.exposure.as_ref()))
            .max()
            .unwrap_or(0);
        let shown = Shown { pins, ..shown };
        let rows = m.params.iter().map(|p| param_row(m.id, p.label, p, None, shown));
        parts.push(rows_column(rows, "param"));
    }
    parts.extend(displays(&m.displays, looks));
    if !m.buffers.is_empty() || !m.tunings.is_empty() || !m.text_slots.is_empty() {
        let rows = m.buffers.iter().map(|row| buffer_row(row, looks));
        let rows = rows.chain(m.tunings.iter().map(|row| tuning_row(row, looks)));
        let rows = rows.chain(m.text_slots.iter().map(|row| text_row(row, looks)));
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
    col(parts).spacing(style::SIDEBAR_ROW_GAP).width(Length::FILL)
}

/// The ? button at the right of a module's name, which opens its help:
/// an icon, plain until the pointer is over it, named "Help for" and the module's name,
/// and with "Help" as its hover text (visual-system.md, The inspector).
fn help_button(module: &str, looks: Looks) -> Element {
    let role = ButtonRole::Plain;
    let face = style::icon_look("help", looks.text)
        .map(|look| Element::icon(look, style::ICON_BUTTON))
        .unwrap_or_else(|| Element::text("?", style::CONTROL_TEXT));
    Element::row([face])
        .padding(style::ICON_BUTTON_PADDING)
        .radius(role.tokens().radius)
        .looks(role.looks())
        .hover_text("Help")
        .key("help")
        .focusable()
        .takes_first(ESCAPE)
        .access(Access::new(Role::Button, format!("Help for {module}")).action(Action::Click))
}

/// A section's heading, such as Parameters or Inputs: `HEADING` in the
/// quiet colour, set apart by the room above it, with no line
/// (visual-system.md, The inspector).
fn section(words: &'static str, looks: Looks) -> Element {
    Element::text(words, style::HEADING_TEXT)
        .colour(looks.quiet)
        .padding(Padding {
            top: style::SIDEBAR_SECTION_ABOVE - style::SIDEBAR_ROW_GAP,
            ..Padding::all(0.0)
        })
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
    col(rows).spacing(style::SIDEBAR_ROW_GAP).width(Length::FILL).key(key)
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
    let mut parts = vec![line];
    // A wavetable slot's Table list, then its Frame length list while a file
    // is loaded (wavetables.md, In the inspector).
    if let Some(table) = &row.table {
        let options = table.choices.iter().map(|choice| (*choice).to_string()).collect();
        parts.push(
            Element::select(Select::new("Table", options, Some(table.selected), looks.select))
                .width(Length::FILL)
                .hover_text("Table: the frames this slot plays. A built-in table replaces a loaded file.")
                .key("table"),
        );
        if let Some(lengths) = &table.lengths {
            parts.push(
                Element::select(Select::new(
                    "Frame length",
                    lengths.choices.clone(),
                    Some(lengths.selected),
                    looks.select,
                ))
                .width(Length::FILL)
                .hover_text(
                    "Frame length: the samples in one cycle of the file. A wrong length plays at the wrong pitch.",
                )
                .key("frame_length"),
            );
        }
    }
    parts.push(load);
    col(parts).spacing(style::SPACE_SMALL).width(Length::FILL).key(row.name)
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

/// One text slot (`<t>/data/<name>`): its label, the field (`…/field`)
/// and **Apply** (`…/apply`). The text is a label, so it has no error
/// (module-data.md, Text).
fn text_row(row: &TextRow, looks: Looks) -> Element {
    let field = Element::field(row.text.clone(), style::CONTROL_TEXT, style::CARET_MARGIN)
        .placeholder(row.label, looks.quiet)
        .padding(style::FIELD_PADDING)
        .sunk_field()
        .width(Length::FILL)
        .key("field")
        .takes_first(ESCAPE)
        .access(Access::new(Role::TextInput, row.label))
        .hover_text(row.description.to_string());
    let parts = [
        Element::text(row.label, style::CONTROL_TEXT).colour(looks.text),
        Element::row([
            field,
            button(
                "apply",
                "Apply",
                &format!("Apply {}", row.label.to_lowercase()),
                ButtonRole::Secondary,
            ),
        ])
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .width(Length::FILL),
    ];
    col(parts).spacing(style::SPACE_SMALL).width(Length::FILL).key(row.name)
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
                jack(&port.jack, style::SIDEBAR_FILL),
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
    // Each group under its section heading, 24 px above it, as the
    // module's other sections.
    let columns = groups.into_iter().flat_map(|(direction, lines)| {
        let heading = if direction == "Input" { "Inputs" } else { "Outputs" };
        [
            section(heading, looks),
            col(lines)
                .spacing(style::PORT_LINE_SPACING)
                .width(Length::FILL)
                .key(direction),
        ]
    });
    col(columns)
        .spacing(style::SIDEBAR_ROW_GAP)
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
        access = access.description(p.description.clone());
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
            reach,
        } => {
            // A number is one value box on the label line, with its Range
            // select before it (one control per value); a switch sits in
            // the same value column (visual-system.md, Switches); a select
            // goes on its own line under the label.
            let number = p.field.as_ref().map(|field| (field, *position, *step));
            let switch = matches!(control, ParamControl::Switch { .. }).then(|| value_control(label, control, looks));
            let inline = switch.is_some();
            parts.push(head(label, p, own, number, switch, *reach, shown));
            if number.is_none() && !inline {
                parts.push(value_control(label, control, looks));
            }
            if let Some(reason) = p.field.as_ref().and_then(|field| field.error.as_deref()) {
                parts.push(warning(reason, looks.danger).key("field_error"));
            }
            if p.mapping.is_some() {
                parts.push(midi(module, p, label, None, looks));
            }
            if !assignments.is_empty() {
                parts.push(modulation(assignments, shown.pins, looks));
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

/// **Displays**: one row per display, with its pins at the right, in groups by
/// the kind key in their IDs (`<t>/displays/<kind>/<name>`). Nothing with no
/// rows.
fn displays(rows: &[DisplayRow], looks: Looks) -> Option<Element> {
    if rows.is_empty() {
        return None;
    }
    let count = rows
        .iter()
        .map(|row| pin_count(row.own.as_ref(), row.exposure.as_ref()));
    let count = count.max().unwrap_or(0);
    let mut groups: Vec<(IdKey, Vec<Element>)> = Vec::new();
    for row in rows {
        let keys = row.ui.keys();
        let kind = keys[keys.len() - 2].clone();
        let drags = row.exposure.is_some();
        let mut line = vec![
            label(&row.label, row.description.clone(), drags, row.drag_tip, looks),
            Element::space(Length::FILL, Length::Shrink),
        ];
        line.extend(pins(&row.label, row.own.as_ref(), row.exposure.as_ref(), count, looks));
        let element = Element::row(line)
            .spacing(style::SPACE_GAP)
            .align_y(Align::Center)
            .width(Length::FILL)
            .key(last(&row.ui))
            .access(Access::new(Role::Group, row.label.clone()).description(row.description.clone()));
        match groups.iter_mut().find(|(key, _)| *key == kind) {
            Some((_, rows)) => rows.push(element),
            None => groups.push((kind, vec![element])),
        }
    }
    let heading = section("Displays", looks);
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

/// A row's pin column, keyed `expose`, for the end of its label line: the
/// tile's own surface's × (`own`), then the enclosing sub-patch's or the
/// front panel's pin. `item` is the row's label, which their names say.
/// It is `room` buttons wide, so a row with fewer, or none, keeps the
/// list's value boxes on one right edge (designer, 2026-12-19).
fn pins(
    item: &str,
    own: Option<&ExposureRow>,
    enclosing: Option<&ExposureRow>,
    room: usize,
    looks: Looks,
) -> Option<Element> {
    if room == 0 {
        return None;
    }
    let buttons: Vec<Element> = own
        .map(|exposure| remove_from_surface(item, exposure))
        .into_iter()
        .chain(enclosing.map(|exposure| pin(item, exposure, looks)))
        .collect();
    let (gap, width) = (style::SPACE_SMALL, pin_column(room));
    // The buttons sit at the column's right, so a pin keeps its place
    // whether the row has a × before it or not.
    let parts = std::iter::once(Element::space(Length::FILL, Length::Shrink)).chain(buttons);
    Some(
        Element::row(parts)
            .spacing(gap)
            .align_y(Align::Center)
            .width(Length::Fixed(width))
            .key("expose"),
    )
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
/// hover text, and at the right the value field, the switch, or the value
/// as text, then the pins; under it the "not used" note, wrapping.
fn head(
    label: &str,
    p: &ParamRow,
    own: Option<&ExposureRow>,
    number: Option<(&ValueField, f32, f32)>,
    switch: Option<Element>,
    reach: Option<(f32, f32)>,
    shown: Shown,
) -> Element {
    let (looks, pin_room) = (shown.looks, shown.pins);
    let hover = match &p.name {
        Some(name) => format!("{}\n{name}", p.description),
        None => p.description.to_string(),
    };
    let mut line = vec![self::label(label, hover, p.exposure.is_some(), p.drag_tip, looks)];
    line.push(Element::space(Length::FILL, Length::Shrink));
    if let (Some(range), Some(_)) = (&p.range, number) {
        line.push(range_select(range, looks));
    }
    let shown = match (number, switch) {
        (Some((field, _, _)), _) if field.editing => value_field(label, field, &p.value, looks),
        (Some((_, position, step)), _) => value_box(label, p, position, step, looks),
        (None, Some(switch)) => switch,
        (None, None) => Element::text(p.value.clone(), style::BODY_TEXT)
            .colour(looks.quiet)
            .key("shown")
            .access(Access::label(p.value.clone())),
    };
    // The modulation's range under the box or the field in its place, as
    // a tile's arc shows it.
    line.push(match (number, reach) {
        (Some(_), Some((low, high))) => crate::sidebar::under_bar(shown, crate::sidebar::reach_bar(low, high)),
        _ => shown,
    });
    // The pins end the line: the row's own surface's, then the one
    // around it (visual-system.md, The inspector, Pins). With a bar under
    // the box, the column has the bar's room under it too, so the pins sit
    // on the box's middle line.
    let column = pins(label, own, p.exposure.as_ref(), pin_room, looks);
    line.extend(column.map(|column| match (number, reach) {
        (Some(_), Some(_)) => crate::sidebar::under_bar(
            column,
            Element::space(
                Length::Fixed(pin_column(pin_room)),
                Length::Fixed(style::PANELS.depth_bar),
            ),
        ),
        _ => column,
    }));
    // The value sits at the right of the label line, as on every row
    // (#901), so the line never wraps it away.
    let line = Element::row(line)
        .spacing(style::SPACE_GAP)
        .align_y(Align::Center)
        .width(Length::FILL);
    // The "not used" note goes on its own line under it, wrapping to the
    // pane's width: a long reason, such as "Not used while a phase cable
    // is connected", never runs past the pane's edge.
    let note = p.unused.as_ref().map(|unused| {
        Element::text(unused.clone(), style::SMALL_TEXT)
            .colour(looks.quiet)
            .wrap()
            .width(Length::FILL)
    });
    let Some(note) = note else {
        return line;
    };
    Element::column([line, note])
        .spacing(style::SPACE_TIGHT)
        .width(Length::FILL)
}

/// The pin for one surface, keyed `own` or `enclosing` by that role: a
/// quiet icon button that shows the row's item on the surface, a push-pin
/// outline while it is not there, filled and pressed in while it is, never
/// orange (visual-system.md, The inspector, Pins; designer, 2026-12-19).
/// Named "Show Cutoff on the panel", or "on Voice", with the name it is
/// shown as when that differs. A press exposes or unexposes it.
fn pin(item: &str, exposure: &ExposureRow, looks: Looks) -> Element {
    let on = exposure.name.is_some();
    let name = exposure.pin_name(item);
    let shown_as = exposure.name.as_ref().filter(|name| name.as_str() != item);
    let colour = if on { looks.text } else { looks.quiet };
    // At the key-text icon size, 16 px, centred in the same 24 px target
    // as the ×, so the pin reads as a pin and its two states apart
    // (designer, 2026-12-19).
    let face = style::icon_look(if on { "pinned" } else { "pin" }, colour)
        .map(|look| Element::icon(look, style::ICON_HEADER))
        .unwrap_or_else(|| Element::text(if on { "●" } else { "○" }, style::CONTROL_TEXT).colour(colour));
    // Quiet at rest; pressed in, in the Secondary role's pressed look,
    // while the item is on the surface, as the Sidebar icon is while the
    // sidebar is open.
    let (plain, secondary) = (ButtonRole::Plain, ButtonRole::Secondary);
    let mut button_looks = plain.looks();
    if on {
        let pressed = secondary.looks().pressed;
        button_looks.normal = pressed;
        button_looks.hovered = pressed;
        button_looks.pressed = pressed;
    }
    let mut hover = name.clone();
    if let Some(shown) = shown_as {
        hover = format!("{hover}\nAs {shown}");
    }
    if let Some(reason) = exposure.off {
        hover = format!("{hover}\n{reason}");
    }
    let button = Element::row([face])
        .padding(Padding::all((PIN_WIDTH - style::ICON_HEADER) / 2.0))
        // Secondary's corners, so pressed in it is the Secondary pressed
        // button, as the Sidebar icon is, not a square tile.
        .radius(secondary.tokens().radius)
        .looks(button_looks)
        .hover_text(hover)
        .key("enclosing")
        .takes_first(ESCAPE);
    let mut access = Access::new(Role::Button, name).value(Value::On(on));
    if let Some(shown) = shown_as {
        access = access.description(format!("As {shown}"));
    }
    // An off pin says why, and stays a stop so the keys find it
    // (ui-layer.md, section 6, rule 2).
    match exposure.off {
        Some(reason) => {
            let access = Access::new(Role::Button, format!("{}. {reason}", exposure.pin_name(item)))
                .value(Value::On(on))
                .states(States {
                    disabled: true,
                    ..States::default()
                });
            button.focusable_while_off().access(access)
        }
        None => button.focusable().access(access.action(Action::Click)),
    }
}

/// The × on a sub-patch tile's own row, keyed `own`: it takes the item off
/// the tile's surface, so the row goes, as one step of Undo. A quiet icon
/// button named "Remove Cutoff from Voice", as a modulation card's × is,
/// not a pin: a toggle only changes its state, and never takes its own row
/// away (designer, 2026-12-19; APG Button pattern).
fn remove_from_surface(item: &str, exposure: &ExposureRow) -> Element {
    let name = format!("Remove {item} from {}", exposure.surface);
    let button = crate::sidebar::remove_button("own", name.clone());
    match exposure.off {
        Some(reason) => button
            .focusable_while_off()
            .hover_text(format!("{name}\n{reason}"))
            .access(Access::new(Role::Button, format!("{name}. {reason}")).states(States {
                disabled: true,
                ..States::default()
            })),
        None => button,
    }
}

/// The value field: the typed value, with a danger outline and its reason
/// in hover text while the text is not a value (panel-widgets.md, Typing
/// a value).
fn value_field(label: &str, field: &ValueField, value: &str, looks: Looks) -> Element {
    let mut access = Access::new(Role::TextInput, format!("{label} value"));
    if let Some(reason) = &field.error {
        access = access.description(reason.clone());
    }
    // Its one line sits on the well's middle, as the box's value does.
    let line = style::BODY_TEXT.size * style::BODY_TEXT.line_height;
    let above = ((style::SIDEBAR_ROW - line) / 2.0).max(0.0);
    let mut element = value_well(
        Element::field(field.text.clone(), style::BODY_TEXT, style::CARET_MARGIN)
            .placeholder(value.to_string(), looks.quiet),
        looks,
    )
    .padding(Padding::symmetric(above, style::SPACE_SMALL))
    .access(access);
    // Only text that is not a value draws an edge: the warning outline
    // (panel-widgets.md, Typing a value, Bad text).
    if field.error.is_some() {
        element = element.border(style::INVALID_BORDER, looks.danger);
    }
    if let Some(reason) = &field.error {
        element = element.hover_text(reason.clone());
    }
    element
}

/// The value box (`<row>/value`) of a number (panel-widgets.md, Number):
/// its value as text in a sunk box, which a drag up or down, the keys,
/// typing, and a screen reader change. A whole-number parameter steps one
/// value by key and by drag, and is a spin button to a screen reader; a
/// continuous one steps 1% of the travel by key, 0.1% with Shift, and is
/// a slider. A double-click resets it to the parameter's default, placed
/// on the travel this row shows: the knob's, or the exposed range on a
/// sub-patch row (ui-layer.md, section 5, rule 16).
fn value_box(label: &str, p: &ParamRow, position: f32, step: f32, looks: Looks) -> Element {
    // By the parameter's kind, as `param::slider_step` decides the step: a
    // seed spans 1 to 65535, so its step is far under 0.001 and still one
    // value (CodeRabbit on #900).
    let whole = p.spec.options.integer && p.spec.max > p.spec.min;
    let default = p.spec.normalize(p.spec.default).clamp(0.0, 1.0);
    // The whole travel takes at least the throw, and a whole number at
    // least a few pixels a value, as on a tile's number.
    let throw = if whole && step > 0.0 {
        (style::PANELS.value_step_drag / step).max(style::PANELS.value_throw)
    } else {
        style::PANELS.value_throw
    };
    let number = NumberBox::new(position, throw).default(default);
    let number = if whole { number.whole(step) } else { number };
    // The number a screen reader hears, as the item list gives it.
    let heard = crate::param::SliderNumber::parameter(&p.spec, position, Some(step));
    let role = if whole { Role::SpinButton } else { Role::Slider };
    // The value starts at the well's left, where a typed value starts, so
    // opening the field moves no text.
    value_well(
        Element::number_box(number, p.value.clone(), style::BODY_TEXT).align_x(Align::Start),
        looks,
    )
    .access(
        Access::new(role, label)
            .description(p.value.clone())
            .value(Value::Number {
                value: heard.value,
                min: heard.min,
                max: heard.max,
                step: heard.step,
            })
            .action(Action::Increment)
            .action(Action::Decrement)
            .action(Action::SetValue),
    )
}

/// A value box or the field in its place: a sunk well of one size, so the
/// two take turns with nothing on the line moving (visual-system.md,
/// raised to touch, sunk to read).
fn value_well(element: Element, looks: Looks) -> Element {
    element
        .padding(Padding::symmetric(0.0, style::SPACE_SMALL))
        .background(style::WELL)
        .relief(Relief::sunk(style::WELL_SHADE))
        .radius(looks.field.radius)
        .width(Length::Fixed(VALUE_FIELD_WIDTH))
        .min_height(style::SIDEBAR_ROW)
        .key("value")
        .takes_first(ESCAPE)
}

/// The value control (`<row>/value`) of a parameter with choice names: a
/// switch for off and on, or a select.
fn value_control(label: &str, control: &ParamControl, looks: Looks) -> Element {
    match control {
        // A number is a value box on the label line (`value_box`).
        ParamControl::Slider => Element::space(Length::Shrink, Length::Shrink),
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
            let options = choices.iter().map(|name| crate::param::shown_name(name)).collect();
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
        // The pointer target's floor, as a switch's (SC 2.5.8).
        .min_height(style::SLIDER.target)
        .align_y(Align::Center)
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
            let role = if armed { ButtonRole::Lit } else { ButtonRole::Secondary };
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
            .min_height(style::SLIDER.target)
            .align_y(Align::Center)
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
                .min_height(style::SLIDER.target)
                .align_y(Align::Center)
                .key("encoding"),
        ]));
    } else {
        let bad = row.range_error.is_some();
        let field = |text: &str, key: &'static str, name: &'static str| {
            let mut access = Access::new(Role::TextInput, name);
            if let Some(reason) = &row.range_error {
                access = access.description(reason.clone());
            }
            // Padded to the pointer target's floor (SC 2.5.8), its text
            // centred in it.
            let line = style::SMALL_TEXT.size * style::SMALL_TEXT.line_height;
            let above = ((style::SLIDER.target - line) / 2.0).max(style::SPACE_HAIR);
            let shown = Element::field(text.to_string(), style::SMALL_TEXT, style::CARET_MARGIN)
                .padding(Padding::symmetric(above, style::SPACE_HAIR))
                .sunk_field();
            // Only text that is not a value draws an edge.
            let shown = if bad {
                shown.border(style::INVALID_BORDER, looks.danger)
            } else {
                shown
            };
            shown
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
            parts.push(warning(reason, looks.danger).key("range_error"));
        }
        // One setting that takes effect at once: a switch, its label at
        // the left as Mode's and Range's, and the track in the value
        // column (visual-system.md, Switches).
        parts.push(crate::switch::in_form(
            "invert",
            "Invert",
            style::SMALL_TEXT,
            looks.quiet,
            options.invert,
        ));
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
fn modulation(assignments: &[AssignmentRow], pins: usize, looks: Looks) -> Element {
    let cards = assignments.iter().map(|a| card(a, pins, looks));
    col(cards)
        .spacing(style::SPACE_GAP)
        .width(Length::FILL)
        .key("assignment")
}

/// One assignment's card, as the matrix's without its target line: its
/// on switch, the source, ×, the polarity, and the depth in its value box,
/// which keeps the room of the rows' pin column, `pins` buttons wide, at
/// its right.
fn card(a: &AssignmentRow, pins: usize, looks: Looks) -> Element {
    let polarities = a.polarities.iter().map(ToString::to_string).collect();
    let at = a.polarities.iter().position(|choice| *choice == a.polarity);
    // The card has no inset at its right, so the depth box ends where the
    // parameters' value boxes end: one value column down the inspector
    // (designer, 2026-12-19). The lines above keep the inset themselves.
    let inset_right = Padding {
        right: style::SPACE_GAP,
        ..Padding::default()
    };
    col([
        Element::row([
            // The track alone: the source beside it says what it turns on
            // (designer, 2026-12-19).
            crate::switch::switch(style::SWITCH_LOOK, "Modulation on", "", a.enabled).key("on"),
            Element::text(a.source.clone(), style::BODY_TEXT)
                .colour(looks.text)
                .width(Length::FILL),
            crate::sidebar::remove_button("remove", format!("Remove modulation from {}", a.source)),
        ])
        .spacing(style::SPACE_SMALL)
        .align_y(Align::Center)
        .width(Length::FILL)
        .padding(inset_right),
        // A select as the Matrix's cell is, at the sidebar's row height, and
        // across to the value column's right edge, so the card's right side
        // is one line (designer, 2026-12-19).
        Element::row(
            std::iter::once(
                Element::select(Select::new("Polarity", polarities, at, looks.select))
                    .width(Length::FILL)
                    .min_height(style::SIDEBAR_ROW)
                    .align_y(Align::Center)
                    .key("polarity"),
            )
            .chain((pins > 0).then(|| Element::space(Length::Fixed(pin_column(pins)), Length::Shrink)))
            .collect::<Vec<_>>(),
        )
        .spacing(style::SPACE_GAP)
        .width(Length::FILL),
        // The depth's line, as a parameter's: its word, and its value box
        // at the right with its bar under it. The box's name says the word
        // to a screen reader.
        Element::row(
            [
                // On the box's middle line: the row aligns to the top, so the
                // bar under the box moves nothing.
                Element::text("Depth", style::BODY_TEXT)
                    .colour(looks.text)
                    .padding(Padding::symmetric(
                        ((style::SIDEBAR_ROW - style::BODY_TEXT.size * style::BODY_TEXT.line_height) / 2.0).max(0.0),
                        0.0,
                    )),
                Element::space(Length::FILL, Length::Shrink),
                crate::sidebar::under_bar(
                    depth_box(a, looks),
                    crate::sidebar::reach_bar(0.5, (a.depth + 1.0) / 2.0),
                ),
            ]
            .into_iter()
            // The rows' pin column, so the depth box ends where the value
            // boxes end.
            .chain((pins > 0).then(|| Element::space(Length::Fixed(pin_column(pins)), Length::Shrink)))
            .collect::<Vec<_>>(),
        )
        .spacing(style::SPACE_GAP)
        .align_y(Align::Start)
        .width(Length::FILL),
    ])
    .spacing(style::SPACE_TIGHT)
    .padding(Padding {
        top: style::SPACE_GAP,
        bottom: style::SPACE_GAP,
        left: style::SPACE_GAP,
        right: 0.0,
    })
    .width(Length::FILL)
    .background(looks.card_fill)
    .radius(style::CARD_RADIUS)
    .key(a.id.0)
    .access(Access::new(Role::Group, format!("Modulation from {}", a.source)))
}

/// A card's depth (`<card>/depth`): a signed percent in a value box, as a
/// parameter's (panel-widgets.md, Number), from -100% to 100% with 0 in
/// the middle. A drag up or down, the keys, typing, and a screen reader
/// change it; an arrow key steps 1%, 0.1% with Shift, and a double-click
/// sets 0. While it is typed in, the field takes its place.
fn depth_box(a: &AssignmentRow, looks: Looks) -> Element {
    let well = |element: Element| {
        element
            .padding(Padding::symmetric(0.0, style::SPACE_SMALL))
            .background(style::WELL)
            .relief(Relief::sunk(style::WELL_SHADE))
            .radius(looks.field.radius)
            .width(Length::Fixed(VALUE_FIELD_WIDTH))
            .min_height(style::SIDEBAR_ROW)
            .key("depth")
            .takes_first(ESCAPE)
    };
    if let Some(field) = &a.typing {
        let mut access = Access::new(Role::TextInput, "Depth");
        if let Some(reason) = &field.error {
            access = access.description(reason.clone());
        }
        let line = style::BODY_TEXT.size * style::BODY_TEXT.line_height;
        let above = ((style::SIDEBAR_ROW - line) / 2.0).max(0.0);
        let mut element = well(
            Element::field(field.text.clone(), style::BODY_TEXT, style::CARET_MARGIN)
                .placeholder(a.depth_text.clone(), looks.quiet),
        )
        .padding(Padding::symmetric(above, style::SPACE_SMALL))
        .access(access);
        if let Some(reason) = &field.error {
            element = element
                .border(style::INVALID_BORDER, looks.danger)
                .hover_text(reason.clone());
        }
        return element;
    }
    let number = NumberBox::new((a.depth + 1.0) / 2.0, style::PANELS.value_throw)
        .default(0.5)
        .key_step(0.005)
        .page_step(0.05)
        .fine_key_step(0.0005);
    well(Element::number_box(number, a.depth_text.clone(), style::BODY_TEXT).align_x(Align::Start)).access(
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
    )
}

/// An unknown module's inspector: its kind, what it is, its Label field
/// and Apply, its saved values, and each link with its ×.
pub(super) fn unknown(m: &UnknownRows, looks: Looks) -> Element {
    const ABOUT: &str =
        "This version of Kudelma does not have this module. It makes no sound. Its settings are kept and saved.";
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
                .sunk_field()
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
    let pins = rows
        .iter()
        .map(|(_, _, p)| pin_count(None, p.exposure.as_ref()))
        .max()
        .unwrap_or(0);
    let shown = Shown { pins, ..shown };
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
/// (`kudelma_canvas::jack_parts`: its size from `DARK`, its look from the
/// style), centred in a box as
/// wide as the widest jack reaches, on `ground`, the fill it sits on.
pub(in crate::inspector) fn jack(view: &crate::inspector::JackView, ground: Color) -> Element {
    let side = jack_box_side();
    Element::drawing(jack_quads(view, ground), side, side)
}

/// The boxes a port's jack paints, from the drawing's top left corner: in
/// the view's own colour, the one its snapshot reports, on `ground`.
pub(in crate::inspector) fn jack_quads(
    view: &crate::inspector::JackView,
    ground: Color,
) -> Vec<kudelma_ui::paint::Quad> {
    let style = crate::canvas::canvas_style();
    let side = jack_box_side();
    kudelma_canvas::jack_parts(
        view.kind,
        kudelma_ui_core::Point::new(side * 0.5, side * 0.5),
        view.paint,
        view.filled,
        ground,
        style,
    )
    .into_iter()
    .map(|part| kudelma_ui::paint::Quad {
        relief: Default::default(),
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
    kudelma_style::JackShape::ALL
        .into_iter()
        .map(|shape| 2.0 * kudelma_style::DARK.jack_reach(shape))
        .fold(0.0, f32::max)
        .ceil()
}

/// A warning's line under the field it is about: the word `Warning:` and
/// its reason, so it reads without colour, beside the field's 3 px border
/// (visual-system.md, The inspector). The words are in the warning red's
/// text tint (`roles.warning_text`), since the error colour is under 4.5:1
/// on the sidebar's tile surface and on a raised fill; never another hue.
/// An outline triangle comes before the word, in the error colour, `danger`
/// (3:1 is its floor), with no node of its own.
pub(in crate::inspector) fn warning(reason: &str, danger: Color) -> Element {
    let words = format!("Warning: {reason}");
    let colour = style::WARNING_TINT;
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
    line.access(Access::new(Role::Status, "").value(kudelma_ui::access::Value::Text(words)))
}

/// A line of small text in `colour`, wrapping to the column.
fn small(words: &str, colour: Color) -> Element {
    Element::text(words.to_string(), style::SMALL_TEXT)
        .colour(colour)
        .wrap()
        .width(Length::FILL)
}

/// A button in `role`, keyed `key`, showing `label`, named `name`.
pub(super) fn button(key: &'static str, label: &'static str, name: &str, role: ButtonRole) -> Element {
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
    crate::sidebar::remove_button(key, what.to_owned())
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
            .sunk_field()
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
    parts.extend(notes::surface_notes(s, looks));
    if !s.params.is_empty() {
        let pins = s
            .params
            .iter()
            .map(|exposed| usize::from(!exposed.member) + usize::from(exposed.row.exposure.is_some()));
        let shown = Shown {
            pins: pins.max().unwrap_or(0),
            ..shown
        };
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
            .sunk_field()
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
    let modes = kudelma_patch::Mode::ALL;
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
    if s.mode == kudelma_patch::Mode::Stack {
        let counts: Vec<String> = (1..=kudelma_patch::MOST_MEMBERS as u32)
            .map(|n| n.to_string())
            .collect();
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
        parts.push(crate::switch::in_form(
            "stereo_spread",
            "Stereo spread",
            style::BODY_TEXT,
            looks.text,
            s.stereo_spread,
        ));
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
