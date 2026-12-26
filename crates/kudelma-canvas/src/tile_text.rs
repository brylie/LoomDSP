//! Where text goes on a tile: the title, port labels, and panel captions
//! (`docs/design/panels.md`, Level of detail).
//!
//! One list serves three uses: the text drawn close up, the faint bars that
//! stand in for it further out, and hover on port labels. Keeping them in
//! one place means a bar always sits exactly where its text would be.
//!
//! Positions are anchors, as the text painter reads them: centred text is
//! centred on its anchor, and right-aligned text ends at it.

use crate::controls::{
    control_box, fader_drawn, knob_drawn, letter_button, range_cell, readout_box, symbol_value_centre,
};
use crate::scene::{GRID, HEADER, ModuleView, NameSide, PortRef, WidgetViewKind, fit_label, text_width};
use kudelma_style::text::{fit_label_in, text_width_in};
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Align;
use kudelma_ui_core::{Point, Rect, Size, Weight};
use std::borrow::Cow;

/// Title size in world units: `CONTROL` at 100% zoom.
pub const TITLE_SIZE: f32 = DARK.canvas.text.title;
/// Port label and caption size in world units: `SMALL` at 100% zoom.
pub const LABEL_SIZE: f32 = DARK.canvas.text.label;
/// A readout's text size in world units: what a module says, not a part of
/// its panel to press.
pub const READOUT_SIZE: f32 = DARK.canvas.text.readout;
/// A header badge's size in world units: `SMALL` at 100% zoom.
pub const BADGE_SIZE: f32 = DARK.canvas.text.badge;
/// The weight port labels are drawn in, which their widths are measured in.
pub const LABEL_WEIGHT: Weight = DARK.canvas.text.label_weight;
/// The weight a header badge is drawn in, which its width is measured in.
pub const BADGE_WEIGHT: Weight = DARK.canvas.text.badge_weight;
/// The header badge a module that runs as more than one voice shows.
pub const POLY: &str = "POLY";

/// What a piece of tile text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    /// The module title, in the header.
    Title,
    /// The header's POLY badge.
    Badge,
    /// A placeholder's text marker.
    Unknown,
    /// A port's label.
    Port(PortRef),
    /// The caption of a panel widget, by index.
    Caption(usize),
    /// The letter of the lettered toggle at widget index `.0` (`.1` is 0),
    /// or the name of lane `.1` of the step grid there.
    Option(usize, usize),
    /// The number of lane `.1` of the step grid at widget index `.0`, before
    /// what the lane is for.
    LaneNumber(usize, usize),
    /// The live text in the box of the widget at this index: a number, or a
    /// select list's choice. The content is only a stand-in for the bar drawn
    /// at the Reduced step, because the text lives in the panel values.
    Value(usize),
    /// The status line under the readout at this widget index. Its text
    /// lives in the panel values, as a box's does.
    Status(usize),
    /// A line, from 0, in the well of the readout at this widget index. Its
    /// text lives in the panel values, as a box's does (panel-widgets.md,
    /// Lines in a well).
    Line(usize, usize),
    /// The mark between the joined box at this widget index and the box
    /// to its right, such as "/" in "4 / 4" (panel-widgets.md, Joined
    /// boxes).
    Joiner(usize),
    /// A label of a designed panel, by index.
    Label(usize),
    /// The title of a designed panel's frame, by index.
    FrameTitle(usize),
}

/// One piece of text on a tile.
#[derive(Debug, Clone, PartialEq)]
pub struct TextItem<'a> {
    /// What it is.
    pub kind: TextKind,
    /// The text, already cut with "…" to fit where needed.
    pub content: Cow<'a, str>,
    /// World point the text is aligned to, at its vertical centre.
    pub anchor: Point,
    /// How the text sits on the anchor.
    pub align: Align,
    /// Font size in world units.
    pub size: f32,
    /// Room for the text in world units. Longer text is clipped.
    pub width: f32,
}

impl TextItem<'_> {
    /// The estimated box of the text, in world units.
    pub fn bounds(&self) -> Rect {
        self.bounds_of(&self.content, self.anchor)
    }

    /// The box `text` takes when drawn in this item's place, size, room and
    /// alignment, at `anchor`: [`Self::bounds`] for a text that stands in
    /// for this one, such as a learned label.
    pub fn bounds_of(&self, text: &str, anchor: Point) -> Rect {
        let weight = match self.kind {
            TextKind::Port(_) => LABEL_WEIGHT,
            TextKind::Badge => BADGE_WEIGHT,
            _ => Weight::Regular,
        };
        let width = text_width_in(text, self.size, weight).min(self.width);
        let x = match self.align {
            Align::Left => anchor.x,
            Align::Center => anchor.x - width * 0.5,
            Align::Right => anchor.x - width,
        };
        let height = self.size * 1.2;
        Rect::new(Point::new(x, anchor.y - height * 0.5), Size::new(width, height))
    }

    /// The faint bar that stands in for the text when it is too small to
    /// draw: as wide as the text, and half as tall as its font size, about
    /// the height of its lower-case letters.
    pub fn bar(&self) -> Rect {
        let text = self.bounds();
        let height = self.size * 0.5;
        Rect::new(
            Point::new(text.x, self.anchor.y - height * 0.5),
            Size::new(text.width, height),
        )
    }
}

/// Where a tile's header icon goes, in world units: before the module
/// name, centred on the header, `icons.header` across at 100% zoom. `None`
/// for a tile with no icon (visual-system.md, Family icons).
pub fn header_icon(module: &ModuleView, style: &Style) -> Option<Rect> {
    module.icon?;
    let tile = module.bounds();
    let side = style.icons.header;
    Some(Rect::new(
        Point::new(tile.x + style.canvas.header_pad, tile.y + (HEADER - side) * 0.5),
        Size::new(side, side),
    ))
}

/// Calls `f` with every piece of text on a module's tile, in drawing order:
/// title, the header's badge, port labels, then panel text.
///
/// The header is the icon, the name, and POLY at the right (round G, G3).
/// When room is short, POLY goes first: it shows only while the whole name,
/// the gap, and the badge fit. Then the name is cut with "…".
pub fn for_each<'a>(module: &'a ModuleView, style: &Style, mut f: impl FnMut(TextItem<'a>)) {
    let tile = module.bounds();
    let pad = style.canvas.header_pad;
    // The name follows the header's icon, when the tile has one.
    let before = header_icon(module, style).map_or(0.0, |icon| icon.width + style.canvas.header_icon_gap);
    let room = module.width() - 2.0 * pad - before;
    let badge = text_width_in(POLY, BADGE_SIZE, BADGE_WEIGHT);
    let poly = module.is_poly() && text_width(&module.title, TITLE_SIZE) + pad + badge <= room;
    let width = if poly { room - pad - badge } else { room };
    f(TextItem {
        kind: TextKind::Title,
        content: fit_label(&module.title, width, TITLE_SIZE),
        anchor: Point::new(tile.x + pad + before, tile.y + HEADER * 0.5),
        align: Align::Left,
        size: TITLE_SIZE,
        width,
    });
    if poly {
        f(TextItem {
            kind: TextKind::Badge,
            content: Cow::Borrowed(POLY),
            anchor: Point::new(tile.x + module.width() - pad, tile.y + HEADER * 0.5),
            align: Align::Right,
            size: BADGE_SIZE,
            width: badge,
        });
    }

    if module.unknown {
        f(TextItem {
            kind: TextKind::Unknown,
            content: Cow::Borrowed("? Unknown module"),
            anchor: Point::new(
                tile.x + tile.width * 0.5,
                tile.y + HEADER + (tile.height - HEADER) * 0.5,
            ),
            align: Align::Center,
            size: LABEL_SIZE,
            width: tile.width * 0.5,
        });
    }

    // What the panel draws, so labels can grow only into empty space on
    // their line (panels.md, Labels and hover text; #455).
    let panel = panel_boxes(module, style);

    let ports = module
        .inputs
        .iter()
        .enumerate()
        .map(|(i, p)| (false, i, p))
        .chain(module.outputs.iter().enumerate().map(|(i, p)| (true, i, p)));
    let mut port_boxes = Vec::new();
    for (output, index, port) in ports {
        // A symbol or a lamp stands in its place.
        if (output && module.port_symbol(index).is_some()) || module.lamp_hides_label(output, index) {
            continue;
        }
        // A label starts inside its row's focus ring, and runs inward to
        // the ring's inner edge, short of the tile's middle, where it is
        // cut (visual-system.md, Jacks). A clock mark moves it on.
        let start = module.label_start(output, index);
        let (x, y, align) = if output {
            let at = module.output_position(index);
            (at.x - start, at.y, Align::Right)
        } else {
            let at = module.input_position(index);
            (at.x + start, at.y, Align::Left)
        };
        // A label that does not fit may run a little into the column's
        // gap before it is cut (designer, 2026-12-21).
        let room = module.label_width(output, index);
        let width = if text_width_in(&port.label, LABEL_SIZE, LABEL_WEIGHT) > room {
            room + style.canvas.label_overrun
        } else {
            room
        };
        let item = TextItem {
            kind: TextKind::Port(PortRef {
                module: module.id,
                output,
                index,
            }),
            content: fit_label_in(&port.label, width, LABEL_SIZE, LABEL_WEIGHT),
            anchor: Point::new(x, y),
            align,
            size: LABEL_SIZE,
            width,
        };
        port_boxes.push(item.bounds());
        f(item);
    }

    for item in panel_text(module) {
        f(item);
    }

    // A caption keeps the clear gap from the tile's edge, as from other text.
    let (inner_left, inner_right) = (tile.x + TEXT_GAP, tile.x + tile.width - TEXT_GAP);
    for (index, widget) in module.panel.widgets.iter().enumerate() {
        if named_by_its_port(&widget.kind) {
            continue;
        }
        let Some(rect) = module.widget_bounds(index) else {
            continue;
        };
        let y = caption_y(&widget.kind, rect, style);
        // A switch on a face has its name to its left, on its line,
        // ending a small gap before the track.
        if let WidgetViewKind::Toggle {
            name: NameSide::OnFace, ..
        } = widget.kind
        {
            let end = crate::controls::toggle_track(rect, NameSide::OnFace, style).x - style.chrome.space.tight;
            let width = end - rect.x;
            f(TextItem {
                kind: TextKind::Caption(index),
                content: fit_label(&widget.label, width, LABEL_SIZE),
                anchor: Point::new(end, y),
                align: Align::Right,
                size: LABEL_SIZE,
                width,
            });
            continue;
        }
        if port_row_texts(index, widget, (rect, y), style, &mut f) {
            continue;
        }
        // A symbol draws no caption. Its place, over the symbol, holds the
        // name at the focus, so it is the cell's width and centred.
        if matches!(widget.kind, WidgetViewKind::Number { symbol: Some(_), .. }) {
            let area = crate::controls::symbol_area(rect, style);
            f(TextItem {
                kind: TextKind::Caption(index),
                content: Cow::Borrowed(""),
                anchor: Point::new(area.center_x(), y),
                align: Align::Center,
                size: LABEL_SIZE,
                width: rect.width - 2.0 * style.canvas.controls.symbol_inset,
            });
            if let Some((anchor, align, width)) = value_text_place(&widget.kind, rect, style) {
                f(TextItem {
                    kind: TextKind::Value(index),
                    content: Cow::Borrowed(VALUE_STAND_IN),
                    anchor,
                    align,
                    size: LABEL_SIZE,
                    width,
                });
            }
            continue;
        }
        let line = line_box(tile.x, tile.width, y);
        // A joined box's caption spans it and the box to its right.
        let span = caption_span(module, index, widget, rect);
        let centre = span.center_x();
        let label = if unnamed(widget, rect) {
            ""
        } else {
            widget.label.as_str()
        };
        let natural = text_width(label, LABEL_SIZE);
        let own = natural.min(span.width) * 0.5;
        // A caption that fits its span keeps its place, however near the
        // text beside it: the panel's grid sets that gap.
        let fits_span = natural <= span.width + 0.01;
        let room = caption_room::room(
            &panel,
            &port_boxes,
            (index, line),
            (centre, own),
            fits_span,
            (inner_left, inner_right),
        );
        let (anchor, width) = caption_room::place(natural, span, centre, &room);
        f(TextItem {
            kind: TextKind::Caption(index),
            content: fit_label(label, width, LABEL_SIZE),
            anchor: Point::new(anchor, y),
            align: Align::Center,
            size: LABEL_SIZE,
            width,
        });
        // The mark between joined boxes, in the gap, level with the boxes'
        // text (panel-widgets.md, Joined boxes).
        if let Some((mark, at)) = joiner_place(module, index, widget, rect, style) {
            f(TextItem {
                kind: TextKind::Joiner(index),
                content: Cow::Borrowed(mark),
                anchor: at,
                align: Align::Center,
                size: LABEL_SIZE,
                width: text_width(mark, LABEL_SIZE),
            });
        }
        if let Some((anchor, align, width)) = value_text_place(&widget.kind, rect, style) {
            f(TextItem {
                kind: TextKind::Value(index),
                content: Cow::Borrowed(VALUE_STAND_IN),
                anchor,
                align,
                size: match widget.kind {
                    WidgetViewKind::Readout { .. } => READOUT_SIZE,
                    _ => LABEL_SIZE,
                },
                width,
            });
        }
        readout_texts(index, widget, rect, style, &mut f);
        if let WidgetViewKind::Grid(view) = &widget.kind {
            // Each lane's name, in the column left of its cells or in the
            // middle of its rings, cut with "…" to fit: the app gives the
            // whole name as hover text.
            let width = view.name_width();
            if width > 0.0 {
                for (block, lane) in (0..view.blocks()).flat_map(|b| (0..view.lanes.len()).map(move |l| (b, l))) {
                    let room = view.name_rect(rect.position(), lane, block);
                    if view.says_kinds() {
                        // The number, dim, then what the lane is for.
                        let number = (lane + 1).to_string();
                        let after = crate::scene::text_width("0", LABEL_SIZE) + GAP;
                        let left = (width - after).max(0.0);
                        let kind = view.lanes[lane].kind.as_deref().unwrap_or_default();
                        for (kind, content, x, width) in [
                            (TextKind::LaneNumber(index, lane), Cow::from(number), room.x, after),
                            (
                                TextKind::Option(index, lane),
                                fit_label(kind, left, LABEL_SIZE),
                                room.x + after,
                                left,
                            ),
                        ] {
                            f(TextItem {
                                kind,
                                content,
                                anchor: Point::new(x, room.center_y()),
                                align: Align::Left,
                                size: LABEL_SIZE,
                                width,
                            });
                        }
                        continue;
                    }
                    let (align, x) = match view.layout {
                        crate::GridLayout::Rows
                        | crate::GridLayout::Keys
                        | crate::GridLayout::NoteRow
                        | crate::GridLayout::Bars { .. } => (Align::Left, room.x),
                        crate::GridLayout::Ring => (Align::Center, room.center_x()),
                    };
                    f(TextItem {
                        kind: TextKind::Option(index, lane),
                        content: view.lane_name(lane),
                        anchor: Point::new(x, room.center_y()),
                        align,
                        size: LABEL_SIZE,
                        width,
                    });
                }
            }
        }
        if let WidgetViewKind::Toggle {
            letter: Some(letter),
            name,
        } = widget.kind
        {
            f(TextItem {
                kind: TextKind::Option(index, 0),
                content: Cow::Borrowed(letter),
                anchor: letter_button(rect, name, style).center(),
                align: Align::Center,
                size: LABEL_SIZE,
                width: rect.width,
            });
        }
    }
}

impl TextItem<'_> {
    /// Fits the MIDI mapping or focused value that replaces this caption.
    /// A mapping shown in learn mode takes precedence over a value. While
    /// two values show, as a dragged handle's do, each keeps to its own
    /// control's width, so neither covers the other.
    pub fn caption_replacement<'text>(
        &self,
        module: &ModuleView,
        style: &Style,
        active: &[(usize, &'text str)],
        learn: Option<&'text crate::LearnView>,
    ) -> Option<Cow<'text, str>> {
        if let Some(label) = crate::input::learned_label(learn, module.id, self.kind) {
            return Some(fit_label(label, self.width, self.size));
        }
        let &(index, value) = active
            .iter()
            .find(|(index, _)| self.kind == TextKind::Caption(*index))?;
        let widget = &module.panel.widgets[index];
        if widget.value_replaces_caption() {
            if active.len() > 1 {
                let width = module.widget_bounds(index).map_or(self.width, |cell| cell.width);
                return Some(Cow::Owned(keep_words(
                    &short_value(value, width, self.size),
                    width,
                    self.size,
                )));
            }
            return Some(self.fit_value(module, style, value));
        }
        // A symbol's name shows over it while it has the focus or is held,
        // so a touch, which has no hover, finds it too (panel-widgets.md,
        // Number, A symbol).
        if matches!(widget.kind, WidgetViewKind::Number { symbol: Some(_), .. }) {
            return Some(Cow::Owned(
                fit_label(widget.hover_title(), self.width, self.size).into_owned(),
            ));
        }
        None
    }

    /// Where the text that replaces this caption is aligned to: the caption's
    /// own place, moved in from the tile's side where the text would meet the
    /// tile's edge, also the thicker edge of a selected tile.
    pub fn replacement_anchor(&self, module: &ModuleView, style: &Style, text: &str) -> Point {
        let tile = module.bounds();
        let room = style.canvas.tile.edge * 2.0 + text_width(text, self.size) * 0.5;
        let (least, most) = (tile.x + room, tile.x + tile.width - room);
        if self.align != Align::Center || least > most {
            return self.anchor;
        }
        Point::new(self.anchor.x.clamp(least, most), self.anchor.y)
    }

    /// Fits a value to the room it has while its control has the focus or
    /// is dragged. It is drawn on a plate that covers its neighbours'
    /// captions for that moment, so only the tile's edge, port labels, and
    /// other controls' bodies on its line limit it, each kept `TEXT_GAP`
    /// clear of its text (designer, 2026-12-21).
    pub fn fit_value(&self, module: &ModuleView, style: &Style, text: &str) -> Cow<'static, str> {
        let (left, right) = self.value_limits(module, style);
        let reach = (self.anchor.x - left).min(right - self.anchor.x);
        let cell = match self.kind {
            TextKind::Caption(index) => module.widget_bounds(index).map_or(0.0, |cell| cell.width),
            _ => 0.0,
        };
        let width = (2.0 * (reach - TEXT_GAP)).max(self.width.max(cell));
        Cow::Owned(keep_words(&short_value(text, width, self.size), width, self.size))
    }

    /// How far left and right a focused value's plate may reach.
    fn value_limits(&self, module: &ModuleView, style: &Style) -> (f32, f32) {
        let line = self.bounds();
        let own = match self.kind {
            TextKind::Caption(index) => index,
            _ => NO_WIDGET,
        };
        // The plate stays inside the tile's edge.
        let tile = module.bounds().expand(-style.canvas.tile.edge);
        let (mut left, mut right) = (tile.x, tile.x + tile.width);
        // Anything that reaches into the plate's band, which is the line
        // less `TOUCH` above and below, as a caption counts it.
        let mut limit = |b: Rect| {
            if overlaps_line(b, line) {
                // Something across its middle leaves it the text alone.
                if b.x < self.anchor.x && self.anchor.x < b.x + b.width {
                    (left, right) = (left.max(self.anchor.x), right.min(self.anchor.x));
                } else if b.center_x() < self.anchor.x {
                    left = left.max(b.x + b.width + GAP);
                } else {
                    right = right.min(b.x - GAP);
                }
            }
        };
        for o in panel_boxes(module, style).iter().filter(|o| !o.text && o.owner != own) {
            limit(o.bounds);
        }
        for_each(module, style, |other| {
            if matches!(other.kind, TextKind::Port(_)) {
                limit(other.bounds());
            }
        });
        // Nor another control's focus ring.
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            if index == own || widget.hidden || !widget.is_control() {
                continue;
            }
            if let Some(cell) = module.widget_bounds(index) {
                limit(crate::controls::focus_ring(&widget.kind, cell, style).0);
            }
        }
        (left, right)
    }

    /// The plate a focused value is drawn on, in the tile's colour, over
    /// the captions beside it: its text's width and `TEXT_GAP` past it on
    /// each side, less where that would meet what it must not cover, and
    /// the height of its line.
    pub fn value_plate(&self, module: &ModuleView, style: &Style, text: &str) -> Rect {
        let anchor = self.replacement_anchor(module, style, text);
        let own = text_width(text, self.size) * 0.5;
        let (left, right) = self.value_limits(module, style);
        let start = (anchor.x - own - TEXT_GAP).max(left).min(anchor.x - own);
        let end = (anchor.x + own + TEXT_GAP).min(right).max(anchor.x + own);
        let line = self.bounds();
        Rect::new(
            Point::new(start, line.y + TOUCH),
            Size::new(end - start, line.height - 2.0 * TOUCH),
        )
    }
}

/// `text` cut to `width` at a word's end, never inside a word or a number:
/// the words after the last number go first, marked "…" ("4 bars…"), then
/// the words before it, which leaves the number with its unit ("100%"), so
/// no value reads as another (designer, 2026-12-21).
pub(crate) fn keep_words(text: &str, width: f32, size: f32) -> String {
    let fits = |text: &str| text_width(text, size) <= width;
    if fits(text) {
        return text.to_owned();
    }
    let words: Vec<&str> = text.split(' ').collect();
    let last_number = words.iter().rposition(|w| w.contains(|c: char| c.is_ascii_digit()));
    let keep = last_number.map_or(1, |at| at + 1);
    for end in (keep..words.len()).rev() {
        let shorter = format!("{}\u{2026}", words[..end].join(" "));
        if fits(&shorter) {
            return shorter;
        }
    }
    if let Some(at) = last_number {
        for start in 1..=at {
            let shorter = words[start..=at].join(" ");
            if fits(&shorter) {
                return shorter;
            }
        }
    }
    // Nothing whole fits: the last resort, as for any label.
    fit_label(text, width, size).into_owned()
}

/// What the bar for a [`TextKind::Value`] measures, at the Reduced step.
const VALUE_STAND_IN: &str = "00000";

/// Where a widget's live text goes, if it has any: the anchor, the alignment,
/// and the room.
/// The width a line of letters from `top` to `bottom` has inside `inner`, a
/// rounded rectangle with corners of `radius`: less where the line reaches
/// into a corner's curve.
fn room_in_ring(inner: Rect, radius: f32, (top, bottom): (f32, f32)) -> f32 {
    let into = |depth: f32| {
        let depth = depth.clamp(0.0, radius);
        radius - (radius * radius - depth * depth).sqrt()
    };
    let corner = into(inner.y + radius - top).max(into(bottom - (inner.y + inner.height - radius)));
    inner.width - 2.0 * corner
}

/// The texts of a number in a port row: its name to its left, ending at
/// its box, and its value. False, with nothing drawn, for any other widget.
fn port_row_texts<'a>(
    index: usize,
    widget: &'a crate::WidgetView,
    (rect, y): (Rect, f32),
    style: &Style,
    f: &mut impl FnMut(TextItem<'a>),
) -> bool {
    let NameSide::InPortRow(_) = widget.kind.name_side() else {
        return false;
    };
    let (end, width) = row_caption(&widget.kind, rect, style);
    f(TextItem {
        kind: TextKind::Caption(index),
        content: fit_label(&widget.label, width, LABEL_SIZE),
        anchor: Point::new(end, y),
        align: Align::Right,
        size: LABEL_SIZE,
        width,
    });
    if let Some((anchor, align, width)) = value_text_place(&widget.kind, rect, style) {
        f(TextItem {
            kind: TextKind::Value(index),
            content: Cow::Borrowed(VALUE_STAND_IN),
            anchor,
            align,
            size: LABEL_SIZE,
            width,
        });
    }
    true
}

/// The texts of a readout besides its value: its lines, a row each, in the
/// middle of their well, and its status line, centred in the row under its box
/// (panel-widgets.md, Readout). No other widget has any.
fn readout_texts<'a>(
    index: usize,
    widget: &crate::WidgetView,
    rect: Rect,
    style: &Style,
    f: &mut impl FnMut(TextItem<'a>),
) {
    let WidgetViewKind::Readout { lines, status, .. } = widget.kind else {
        return;
    };
    let pad = style.faces.well.padding;
    let top = rect.center_y() - f32::from(lines) * 0.5 * GRID;
    for line in 0..usize::from(lines) {
        f(TextItem {
            kind: TextKind::Line(index, line),
            content: Cow::Borrowed(VALUE_STAND_IN),
            anchor: Point::new(rect.x + pad, top + (line as f32 + 0.5) * GRID),
            align: Align::Left,
            size: READOUT_SIZE,
            width: rect.width - 2.0 * pad,
        });
    }
    if status {
        f(TextItem {
            kind: TextKind::Status(index),
            content: Cow::Borrowed(VALUE_STAND_IN),
            anchor: Point::new(rect.center_x(), rect.y + rect.height - GRID * 0.5),
            align: Align::Center,
            size: LABEL_SIZE,
            width: rect.width,
        });
    }
}

/// The room a choice's icon takes before its word in a select list or a
/// two-way box: the icon,
/// `icons.row` across, and the header's gap.
pub(crate) fn list_icon_room(style: &Style) -> f32 {
    style.icons.row + style.canvas.header_icon_gap
}

/// Where the icon before a choice's word goes, for a word whose line starts
/// at `word` and is centred there: in the middle of its small letters, which
/// lies a little under the line's (`box_text_lift`).
pub(crate) fn list_icon(word: Point, style: &Style) -> Rect {
    let side = style.icons.row;
    Rect::new(
        Point::new(
            word.x - list_icon_room(style),
            word.y + style.canvas.controls.box_text_lift - side * 0.5,
        ),
        Size::new(side, side),
    )
}

fn value_text_place(kind: &WidgetViewKind, rect: Rect, style: &Style) -> Option<(Point, Align, f32)> {
    match kind {
        // Room before the text, and after it for the mark. A two-way box's
        // pips reach further left than a list's arrow, centred where it is,
        // so the text keeps the same gap before them (panel-widgets.md,
        // Two-way box).
        WidgetViewKind::Select { .. } | WidgetViewKind::TwoWay { .. } => {
            let box_rect = control_box(rect, kind.name_side(), style);
            let controls = &style.canvas.controls;
            let pips = 2.0 * controls.two_way_pip + controls.two_way_pip_gap;
            let wider = match kind {
                WidgetViewKind::TwoWay { .. } => (pips - controls.arrow[0]).max(0.0),
                _ => 0.0,
            };
            // A choice's icon stands before its word.
            let icon = match kind {
                WidgetViewKind::Select { icons, .. } | WidgetViewKind::TwoWay { icons, .. } if !icons.is_empty() => {
                    list_icon_room(style)
                }
                _ => 0.0,
            };
            Some((
                Point::new(
                    box_rect.x + controls.box_text[0] + icon,
                    box_rect.center_y() - controls.box_text_lift,
                ),
                Align::Left,
                box_rect.width - controls.box_text.iter().sum::<f32>() - wider - icon,
            ))
        }
        // Its lines have places of their own.
        WidgetViewKind::Readout { lines: 1.., .. } => None,
        WidgetViewKind::Readout { status, .. } => {
            let box_rect = readout_box(rect, *status, style);
            let at = box_rect.center();
            Some((
                Point::new(at.x, at.y - style.canvas.controls.box_text_lift),
                Align::Center,
                box_rect.width - 4.0,
            ))
        }
        WidgetViewKind::Number { symbol: Some(_), .. } => {
            // Inside the focus ring's stroke, which runs inside the cell,
            // and clear of it by a little (designer, 2026-12-21).
            let clear = style.chrome.focus.width + style.canvas.controls.symbol_clear;
            let at = symbol_value_centre(rect, style);
            let (ring, radius) = crate::controls::focus_ring(kind, rect, style);
            let letters = (
                at.y - kudelma_style::text::ABOVE_MIDDLE * LABEL_SIZE,
                at.y + kudelma_style::text::DIGITS_BELOW_MIDDLE * LABEL_SIZE,
            );
            // Clear of the stroke's straight sides by a little, and off its
            // curve where the line reaches into a corner.
            let stroke = style.chrome.focus.width;
            let room = room_in_ring(ring.expand(-stroke), (radius - stroke).max(0.0), letters);
            Some((at, Align::Center, room.min(ring.width - 2.0 * clear)))
        }
        WidgetViewKind::Number { .. } => {
            let controls = &style.canvas.controls;
            let box_rect = control_box(rect, kind.name_side(), style);
            // A box as narrow as a knob, or as low as a port row, starts its
            // text nearer its side.
            let in_row = matches!(kind.name_side(), NameSide::InPortRow(_));
            let before = if in_row || rect.width <= 3.0 * GRID {
                controls.box_text_narrow
            } else {
                controls.box_text[0]
            };
            Some((
                Point::new(box_rect.x + before, box_rect.center_y() - controls.box_text_lift),
                Align::Left,
                box_rect.width - before - 2.0 * controls.number_arrow_place[0] + controls.number_arrow[0] * 0.5,
            ))
        }
        WidgetViewKind::Meter { clips: true, .. } => {
            Some((crate::controls::meter_hold_centre(rect), Align::Center, rect.width))
        }
        _ => None,
    }
}

/// The owner of a panel's own text, which no widget has.
const NO_WIDGET: usize = usize::MAX;

/// Something a panel draws, as text beside it sees it.
struct PanelBox {
    /// The widget it belongs to, by index, or [`NO_WIDGET`].
    owner: usize,
    /// Its box in world units.
    bounds: Rect,
    /// True for text: a caption, at the width it has
    /// before any label grows. Drawn parts keep [`GAP`] clear, and text
    /// [`TEXT_GAP`].
    text: bool,
    /// True for a caption wider than its span, which grows too: two such
    /// captions share the gap between them.
    grows: bool,
}

/// The text a designed panel places itself: its labels, and the titles of
/// its frames, each cut to its room. A title sits in its frame's top row.
fn panel_text(module: &ModuleView) -> impl Iterator<Item = TextItem<'_>> {
    let line = |kind, text, row: Rect, inset: f32| {
        let width = row.width - 2.0 * inset;
        TextItem {
            kind,
            content: fit_label(text, width, LABEL_SIZE),
            anchor: Point::new(row.x + inset, row.y + GRID * 0.5),
            align: Align::Left,
            size: LABEL_SIZE,
            width,
        }
    };
    let labels = module.panel.labels.iter().enumerate().filter_map(move |(i, label)| {
        let room = module.label_bounds(i)?;
        // Inset as a frame title is, so a label at the panel's edge never
        // touches the tile's border.
        let mut item = line(TextKind::Label(i), label.text.as_str(), room, GAP);
        if label.centred {
            (item.anchor.x, item.align) = (room.center_x(), Align::Center);
        }
        Some(item)
    });
    let titles = module.panel.frames.iter().enumerate().filter_map(move |(i, frame)| {
        let room = module.frame_bounds(i).filter(|_| !frame.title.is_empty())?;
        Some(line(TextKind::FrameTitle(i), frame.title.as_str(), room, GAP))
    });
    labels.chain(titles)
}

/// What every widget on a module's panel draws: its control or display,
/// and its caption. Then the panel's own text.
fn panel_boxes(module: &ModuleView, style: &Style) -> Vec<PanelBox> {
    let mut boxes: Vec<PanelBox> = panel_text(module)
        .map(|item| PanelBox {
            owner: NO_WIDGET,
            bounds: item.bounds(),
            text: true,
            grows: false,
        })
        .collect();
    for (owner, widget) in module.panel.widgets.iter().enumerate() {
        let Some(rect) = module.widget_bounds(owner) else {
            continue;
        };
        let drawn = match &widget.kind {
            // A dial is round, so beside the names above and below it there
            // is room: only its middle half keeps text away.
            WidgetViewKind::Knob { .. } => {
                let dial = knob_drawn(rect, style);
                Rect::new(
                    Point::new(dial.x, dial.y + dial.height * 0.25),
                    Size::new(dial.width, dial.height * 0.5),
                )
            }
            WidgetViewKind::Fader { vertical, .. } => fader_drawn(rect, *vertical, style),
            WidgetViewKind::XyPad { .. } => fader_drawn(rect, true, style),
            WidgetViewKind::Range { vertical, .. } => {
                fader_drawn(range_cell(&widget.kind, rect, style), *vertical, style)
            }
            // The box, in the row below the caption.
            WidgetViewKind::Number { symbol: Some(_), .. } => rect,
            WidgetViewKind::Select { .. } | WidgetViewKind::TwoWay { .. } | WidgetViewKind::Number { .. } => {
                control_box(rect, widget.kind.name_side(), style)
            }
            WidgetViewKind::Readout { lines: 1.., .. } => rect,
            WidgetViewKind::Readout { status, .. } => readout_box(rect, *status, style),
            _ => rect,
        };
        boxes.push(PanelBox {
            owner,
            bounds: drawn,
            text: false,
            grows: false,
        });
        let mut span = caption_span(module, owner, widget, rect);
        let caption = if unnamed(widget, rect) {
            0.0
        } else {
            text_width(&widget.label, LABEL_SIZE)
        };
        if let NameSide::InPortRow(_) = widget.kind.name_side() {
            let (end, width) = row_caption(&widget.kind, rect, style);
            let width = caption.min(width);
            span = Rect::new(Point::new(end - width, rect.y), Size::new(width, rect.height));
        }
        boxes.push(PanelBox {
            owner,
            bounds: line_box(
                span.center_x() - caption.min(span.width) * 0.5,
                caption.min(span.width),
                caption_y(&widget.kind, rect, style),
            ),
            text: true,
            grows: caption > span.width + 0.01,
        });
    }
    boxes
}

/// Space kept between a label that grew and what is beside it.
pub(crate) const GAP: f32 = DARK.chrome.space.small;

/// The least clear space between a caption or a focused value and the text
/// beside it, or the tile's edge: about half an em (designer, 2026-12-21).
pub(crate) const TEXT_GAP: f32 = DARK.chrome.space.gap;

/// The least gap a long caption between captions may keep, where 6 px on
/// both sides does not fit: 5 px, which reads the same (designer,
/// 2026-12-21).
const TEXT_GAP_FLOOR: f32 = DARK.chrome.space.gap - DARK.chrome.space.hair;

/// How far off centre a long caption may move to even its two gaps.
const EVEN_SHIFT: f32 = DARK.chrome.space.tight;

/// True for a widget that draws no name: a shape, whose picture fills its
/// cell, and a box in a cell that holds the box alone.
fn unnamed(widget: &crate::WidgetView, rect: Rect) -> bool {
    match widget.kind {
        _ if matches!(widget.kind.name_side(), NameSide::InPortRow(_)) => false,
        WidgetViewKind::Shape { .. } | WidgetViewKind::Curve(_) | WidgetViewKind::XyPad { .. } => true,
        // Its own lines of text say what it is.
        WidgetViewKind::Readout { lines: 1.., .. } => true,
        WidgetViewKind::Number { .. }
        | WidgetViewKind::Select { .. }
        | WidgetViewKind::TwoWay { .. }
        | WidgetViewKind::Readout { .. } => rect.height < 2.5 * GRID,
        _ => false,
    }
}

/// The room a widget's caption is centred over: its own rect, or for a
/// joined box, its rect and the box to its right together
/// (panel-widgets.md, Joined boxes).
fn caption_span(module: &ModuleView, index: usize, widget: &crate::WidgetView, rect: Rect) -> Rect {
    match (&widget.joined, module.widget_bounds(index + 1)) {
        (Some(_), Some(next)) => Rect::new(rect.position(), Size::new(next.x + next.width - rect.x, rect.height)),
        _ => rect,
    }
}

/// A joined box's mark and where it stands: centred in the gap between
/// the two boxes, level with the middle of their boxes.
fn joiner_place<'a>(
    module: &ModuleView,
    index: usize,
    widget: &'a crate::WidgetView,
    rect: Rect,
    style: &Style,
) -> Option<(&'a str, Point)> {
    let mark = widget.joined.as_deref()?;
    let next = module.widget_bounds(index + 1)?;
    let left = control_box(rect, widget.kind.name_side(), style);
    let right = control_box(next, widget.kind.name_side(), style);
    let x = (left.x + left.width + right.x) * 0.5;
    Some((mark, Point::new(x, left.center_y())))
}

/// Whether a widget has no caption because its port's label names it: a lamp
/// beside a jack or a meter in a port row (module-faces.md, A lamp beside one
/// jack; The meter in a port row).
fn named_by_its_port(kind: &WidgetViewKind) -> bool {
    matches!(
        kind,
        WidgetViewKind::Light { beside: Some(_), .. } | WidgetViewKind::PortMeter { .. }
    )
}

/// Where the name of a number in a port row ends, a word gap before its
/// box, and the room it has from the tile's middle.
fn row_caption(kind: &WidgetViewKind, rect: Rect, style: &Style) -> (f32, f32) {
    let end = control_box(rect, kind.name_side(), style).x - style.chrome.space.gap;
    (end, (end - rect.x).max(0.0))
}

/// Where a widget's caption sits, as the vertical centre of its text.
fn caption_y(kind: &WidgetViewKind, rect: Rect, style: &Style) -> f32 {
    match kind {
        // On one line with the switch, at its left.
        _ if kind.name_side() == NameSide::OnFace => {
            rect.y + style.chrome.space.row + style.canvas.controls.button_height / 2.0
        }
        // Level with the names of the ports.
        _ if matches!(kind.name_side(), NameSide::InPortRow(_)) => rect.center_y(),
        WidgetViewKind::Knob { .. } => rect.y + style.canvas.knob.caption,
        // A symbol has no caption: its name, at the focus, stands where it is.
        WidgetViewKind::Number { symbol: Some(_), .. } => crate::controls::symbol_area(rect, style).center_y(),
        // Below it, level with the names of the knobs in its row.
        WidgetViewKind::Toggle { .. }
        | WidgetViewKind::Light { .. }
        | WidgetViewKind::Number { .. }
        | WidgetViewKind::Select { .. }
        | WidgetViewKind::TwoWay { .. }
        | WidgetViewKind::Range { vertical: false, .. }
            if kind.name_side() == NameSide::Below =>
        {
            rect.y + style.canvas.knob.caption
        }
        WidgetViewKind::Fader { vertical: true, .. } | WidgetViewKind::Range { vertical: true, .. } => {
            rect.y + rect.height - GRID * 0.5
        }
        WidgetViewKind::Fader { vertical: false, .. } | WidgetViewKind::Range { vertical: false, .. } => {
            rect.y + GRID * 0.5
        }
        WidgetViewKind::Meter { .. }
        | WidgetViewKind::Scope { .. }
        | WidgetViewKind::LevelHistory
        | WidgetViewKind::Spectrum
        | WidgetViewKind::XyScope { .. }
        | WidgetViewKind::XyPad { .. } => rect.y + rect.height - GRID * 0.5,
        WidgetViewKind::Shape { .. } => rect.y + rect.height - GRID * 0.5,
        // A ring has no caption of its own: the row beside it names it.
        WidgetViewKind::Ring { .. } => rect.y + rect.height - GRID * 0.5,
        // On the face of the button.
        WidgetViewKind::Button => crate::controls::button_body(rect, style).center_y(),
        WidgetViewKind::Toggle { .. }
        | WidgetViewKind::Light { .. }
        | WidgetViewKind::Number { .. }
        | WidgetViewKind::Readout { .. }
        | WidgetViewKind::Select { .. }
        | WidgetViewKind::TwoWay { .. } => rect.y + GRID * 0.5 - style.canvas.controls.box_caption_lift,
        // A step grid of one lane has its lane's name as its caption, in its
        // last row; one of more lanes names them in a column and has none.
        WidgetViewKind::Grid(_) | WidgetViewKind::Curve(_) => rect.y + rect.height - GRID * 0.5,
        // A crossing grid has no caption: its headings name its rows and
        // columns (panel-widgets.md, Crossing grid).
        WidgetViewKind::Crossings(_) => rect.center_y(),
        // A note's text is its caption, in its one row. A face has no
        // caption: its words are its own (module-faces.md).
        // A meter in a port row has no caption either.
        WidgetViewKind::Note { .. } | WidgetViewKind::Face(_) | WidgetViewKind::PortMeter { .. } => rect.center_y(),
        // No caption: the name on the C key says where the keys are
        // (panel-widgets.md, Keys).
        // Nor on rule squares: the Rule number under them has the name.
        WidgetViewKind::Keys | WidgetViewKind::Cases => rect.y + rect.height - GRID * 0.5,
    }
}

/// The box of one line of label text from `x`, `width` wide, centred on
/// `y`. As tall as [`TextItem::bounds`] makes it.
fn line_box(x: f32, width: f32, y: f32) -> Rect {
    let height = LABEL_SIZE * 1.2;
    Rect::new(Point::new(x, y - height * 0.5), Size::new(width, height))
}

/// True when `b` reaches more than [`TOUCH`] into the line of text
/// `line`. The line's box is 1.2 times the font size, taller than its
/// letters, so a shape that only touches its edge does not meet the text.
fn overlaps_line(b: Rect, line: Rect) -> bool {
    b.y < line.y + line.height - TOUCH && b.y + b.height > line.y + TOUCH
}

/// How far a shape may reach into a line of text's box without meeting its
/// letters, in world units.
const TOUCH: f32 = 1.0;

/// The port whose label is under a world point. Text is drawn above every
/// tile, so a label can show over a tile that overlaps its own. Every tile
/// under the point is searched, topmost first.
pub fn port_label_at(scene: &crate::scene::Scene, style: &Style, point: Point) -> Option<PortRef> {
    scene
        .modules()
        .iter()
        .rev()
        .filter(|module| module.bounds().contains(point))
        .find_map(|module| {
            let mut found = None;
            for_each(module, style, |item| {
                if let TextKind::Port(port) = item.kind
                    && item.bounds().contains(point)
                {
                    found = Some(port);
                }
            });
            found
        })
}

/// The shorter forms of `number`, each with fewer decimals, from one
/// decimal less down to none, that keep at least `least` significant figures,
/// or that are the whole number of a value of 1 or more: "50.0" gives "50",
/// "1.00" gives "1.0" and "1", "−6.0" gives "−6", and "0.05" gives none, so
/// no number reads as another ("0" for 0.05). A sign stays as it is.
fn fewer_decimals(number: &str, least: usize) -> impl Iterator<Item = String> + '_ {
    let digits = number.trim_start_matches(['+', '-', '\u{2212}']);
    let sign = &number[..number.len() - digits.len()];
    let value: Option<f64> = digits.parse().ok();
    let decimals = digits.split_once('.').map_or(0, |(_, after)| after.len());
    (0..decimals).rev().filter_map(move |decimals| {
        let shorter = format!("{:.decimals$}", value?);
        let figures = shorter
            .trim_start_matches(['0', '.'])
            .chars()
            .filter(char::is_ascii_digit)
            .count();
        // A zero has no figures to lose, so it may be whole too.
        let whole = decimals == 0 && (value? >= 1.0 || value? == 0.0);
        (figures >= least || whole).then(|| format!("{sign}{shorter}"))
    })
}

/// `text` as short as it must be for `width`, in this order
/// (panel-widgets.md, Number, Size): whole, with the space before its unit
/// ("50.0 ms"); with fewer decimals and the space, down to two significant
/// figures ("50 ms"); closed up ("0.05Hz"), then closed up with fewer
/// decimals ("10ms"), a time down to one figure that is not 0 ("0.5ms");
/// a frequency in kHz keeping only its "k" ("1.0k", as a
/// player may type it); and last the number alone. A dotted or a triplet
/// note length becomes "4 bars D" or "4 bars T". A number a player can
/// read beats a unit cut to "…", and a "k" is never lost, since 1.0 would
/// then read as 1 Hz. The accessible value keeps the unit whole.
pub fn short_value(text: &str, width: f32, size: f32) -> Cow<'_, str> {
    shortened(text, width, size, false)
}

/// Whether `text` must close up to fit `width`: its number and unit are
/// drawn with no space between them.
fn closes_up(text: &str, width: f32, size: f32) -> bool {
    match text.split_once(' ') {
        Some((number, unit)) if number.ends_with(|c: char| c.is_ascii_digit()) && !unit.contains(' ') => {
            !short_value(text, width, size).contains(' ')
        }
        _ => false,
    }
}

/// The values of a row of like values, each as short as it must be for its
/// width, where values with the same unit on one line share the closed-up
/// form if any of them needs it: "0ms" beside "200ms", never "0 ms"
/// (designer, 2026-12-21). Hz and kHz count as one unit, so a row of
/// frequencies reads "120Hz 1kHz", never "120Hz 1 kHz". Only the closed-up form is shared; a value that
/// must shorten further does so alone. Each entry is the line's top, the
/// text, its width, and its size.
pub fn strip_values(values: &[(f32, &str, f32, f32)]) -> Vec<String> {
    let unit = |text: &str| {
        text.split_once(' ')
            .map(|(_, unit)| if unit == "kHz" { "Hz" } else { unit }.to_string())
    };
    values
        .iter()
        .map(|&(line, text, width, size)| {
            let closed = unit(text).is_some_and(|own| {
                values.iter().any(|&(other_line, other, other_width, other_size)| {
                    (other_line - line).abs() < 0.5
                        && unit(other).as_ref() == Some(&own)
                        && closes_up(other, other_width, other_size)
                })
            });
            shortened(text, width, size, closed).into_owned()
        })
        .collect()
}

/// [`short_value`], from the closed-up forms on when `closed`.
fn shortened(text: &str, width: f32, size: f32, closed: bool) -> Cow<'_, str> {
    let fits = |text: &str| text_width(text, size) <= width;
    if fits(text) && !closed {
        return text.into();
    }
    match text.split_once(' ') {
        Some((number, unit)) if number.ends_with(|c: char| c.is_ascii_digit()) && !unit.contains(' ') => {
            let spaced = std::iter::once(text.to_string()).filter(|_| !closed).chain(
                fewer_decimals(number, 2)
                    .filter(|_| !closed)
                    .map(|number| format!("{number} {unit}")),
            );
            let closed = std::iter::once(number.to_string())
                .chain(fewer_decimals(number, 2))
                .map(|number| format!("{number}{unit}"));
            // A time never loses its "ms": as a last resort it keeps one
            // figure that is not 0, "0.5ms" (`no_number_loses_its_scale`).
            let time = fewer_decimals(number, 1)
                .filter(|_| unit == "ms")
                .map(|number| format!("{number}{unit}"));
            if let Some(short) = spaced.chain(closed).chain(time).find(|text| fits(text)) {
                short.into()
            } else if unit == "kHz" {
                format!("{number}k").into()
            } else {
                number.into()
            }
        }
        // A number with no unit takes fewer decimals by the same floor,
        // "−10.0", before a digit is cut.
        _ if fits(text) => text.into(),
        None if text.parse::<f64>().is_ok() || text.starts_with('\u{2212}') => fewer_decimals(text, 2)
            .find(|short| fits(short))
            .map_or(text.into(), Cow::Owned),
        // A dotted or a triplet note length takes the short form musicians
        // know from tempo-synced controls, "4 bars D" and "4 bars T", as its
        // last word sets the value and must stay (designer, 2026-12-21).
        _ if text.ends_with(" dotted") => format!("{} D", &text[..text.len() - " dotted".len()]).into(),
        _ if text.ends_with(" triplet") => format!("{} T", &text[..text.len() - " triplet".len()]).into(),
        // "Dark 100" reads as well as "Dark 100%".
        _ => text.strip_suffix('%').unwrap_or(text).into(),
    }
}

mod caption_room;

#[cfg(test)]
mod tests;
