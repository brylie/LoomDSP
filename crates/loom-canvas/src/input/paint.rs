//! What the canvas paints above its GPU shapes: tile text, the choice list,
//! the typed field, and hover text. Each piece goes to a [`TextPainter`],
//! which also sizes text, so nothing here names a text renderer.
//!
//! This is drawing, in a folder named for input. It is here because it
//! reads [`CanvasInput`]'s private state: the focus, the open list or
//! field, and the hover timer. `CanvasInput` now holds all of the canvas's
//! lasting state and also paints, so its name and this folder's no longer
//! fit. They are settled when the canvas becomes a custom element
//! (docs/design/ui-layer.md, section 9), not here.

use super::*;
use crate::controls::PanelValues;
use loom_ui::paint::{Align, Painter, Quad, TextPainter, TextRun, TextStyle, Vertical, Weight};

/// The style of one line of plain interface text.
fn plain(size: f32, line_height: f32) -> TextStyle {
    TextStyle {
        size,
        line_height,
        weight: Weight::Regular,
        tabular: false,
    }
}

/// One line of tile text, centred top to bottom on its anchor.
fn one_line(text: &str, size: f32, width: f32, align: Align, anchor: Point, colour: Color, clip: Rect) -> TextRun<'_> {
    TextRun {
        text,
        anchor,
        bounds: Size::new(width, size * 1.4),
        align,
        vertical: Vertical::Center,
        style: plain(size, 1.2),
        wrap: false,
        colour,
        clip,
    }
}

/// [`one_line`] at `weight`.
fn weighted(run: TextRun<'_>, weight: Weight) -> TextRun<'_> {
    TextRun {
        style: TextStyle { weight, ..run.style },
        ..run
    }
}

/// [`one_line`] in tabular figures, every digit one width, for a number
/// that changes (module-faces.md, rule 8).
fn tabular(run: TextRun<'_>) -> TextRun<'_> {
    TextRun {
        style: TextStyle {
            tabular: true,
            ..run.style
        },
        ..run
    }
}

/// One readout of a face, with the measured widths of its words, in world
/// units.
struct Readout<'a> {
    /// Its name.
    label: &'a str,
    /// How wide the name is.
    label_width: f32,
    /// Its value.
    number: &'a str,
    /// How wide its widest value is, or this one if it is wider.
    box_width: f32,
}

/// `text` cut from the end, with "…", to at most `width` logical pixels as
/// `measure` measures it in `style`.
fn cut_to_width<'a>(text: &'a str, width: f32, style: TextStyle, measure: &mut dyn TextPainter) -> Cow<'a, str> {
    let mut fits = |text: &str| measure.measure(text, style, None).width <= width;
    if fits(text) {
        return Cow::Borrowed(text);
    }
    let ends = text.char_indices().rev().map(|(end, _)| end);
    let mut cuts = ends.map(|end| format!("{}…", text[..end].trim_end()));
    Cow::Owned(cuts.find(|cut| fits(cut)).unwrap_or_default())
}

impl CanvasInput {
    /// Paints everything above the GPU shapes, back to front: tile text,
    /// then the open choice list, the open typed field, and hover text,
    /// each in its own layer. `bounds` is the canvas's place in the host's
    /// logical pixels. Call it after the renderer has drawn the frame.
    pub fn paint(&self, model: &CanvasModel<'_>, bounds: Rect, painter: &mut dyn TextPainter) {
        let empty = PanelValues::default();
        let values = model.values.unwrap_or(&empty);
        model.paint_tile_text(self, values, bounds, painter);
        model.paint_bars(self, bounds, painter);
        model.paint_map(self, bounds, painter);
        // A panel's floating parts are placed as its events find them: in
        // the part beside its scrollbars.
        let view = model.panel_view(bounds);
        model.paint_select_popup(self, view, painter);
        model.paint_typed_field(self, view, painter);
        model.paint_hover_text(self, view, painter);
    }
}

impl CanvasModel<'_> {
    /// What the grid `widget` on `module` asks for while it is a grid with
    /// chord lists whose one lane draws no entry: "Pick a root for step N",
    /// N its selected cell's, and where it says it, the empty row under its
    /// cells. The row is `None` while the scrollbar uses it, and the
    /// caption row says it then. `None` for any other grid.
    fn chord_prompt(&self, module: u32, widget: usize) -> Option<(String, Option<Rect>)> {
        let (view, place, data) = self.grid_parts(module, widget)?;
        if !(view.picker && view.lanes.len() == 1 && data.chords_empty(0)) {
            return None;
        }
        let (_, step) = self.selected_cell(module, widget, data).unwrap_or((0, 0));
        let row = view.bar_row(place.origin).filter(|_| !view.can_scroll(data));
        Some((crate::data_view::chord_prompt(step), row))
    }

    /// Paints the prompt of each grid with chord lists whose lane is empty
    /// in the empty row under its cells, centred, in the caption's colour
    /// (p2-modules.md, The chord picker).
    fn paint_chord_prompt(
        &self,
        module: &crate::scene::ModuleView,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            if !matches!(&widget.kind, WidgetViewKind::Grid(view) if view.picker) {
                continue;
            }
            let Some((prompt, Some(row))) = self.chord_prompt(module.id, index) else {
                continue;
            };
            painter.text(&one_line(
                &prompt,
                label_px,
                row.width * zoom,
                Align::Center,
                to_screen(row.center()),
                self.style.surfaces.text_dim,
                clip,
            ));
        }
    }

    /// Paints each chord cell's text in view, centred on the cell in tile
    /// colour, dark on the filled cell: the chord's symbol where it fits
    /// the room every cell shares, else its root alone where it fits,
    /// else nothing, never cut (panel-widgets.md, Step grid, Cells). At Full only: at the Reduced
    /// step the hover text and a screen reader still give it.
    fn paint_chord_text(
        &self,
        module: &crate::scene::ModuleView,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        // The mark keeps its width on screen, so the room follows the zoom.
        let room = crate::data_view::chord_text_room(self.style, 1.0 / zoom);
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            if !matches!(widget.kind, WidgetViewKind::Grid(_)) {
                continue;
            }
            let Some((view, place, data)) = self.grid_parts(module.id, index) else {
                continue;
            };
            for (lane, marks) in data.chord_marks.iter().enumerate() {
                if view.lanes.get(lane).map(|lane| lane.form) != Some(crate::LaneForm::Chords) {
                    continue;
                }
                for step in view.in_view(place, data, lane) {
                    let Some(text) = marks.get(step).and_then(|mark| mark.text(room)) else {
                        continue;
                    };
                    let centre = view.cell_rect(place, lane, step).center();
                    painter.text(&one_line(
                        text,
                        label_px,
                        room * zoom,
                        Align::Center,
                        to_screen(centre),
                        self.style.surfaces.tile,
                        clip,
                    ));
                }
            }
        }
    }

    /// Paints a tile's faces' words (module-faces.md): the legend's
    /// names under the curve (H3); the readouts under that (G8); and, for a face
    /// under its minimum size, its spoken line as text, cut from the end.
    #[allow(clippy::too_many_arguments)]
    fn paint_face_text(
        &self,
        state: &CanvasInput,
        module: &crate::scene::ModuleView,
        values: &PanelValues,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let colour = self.style.canvas.port_label;
        for (widget, view) in module.panel.widgets.iter().enumerate() {
            let (Some(face), Some(rect)) = (view.face(), module.widget_bounds(widget)) else {
                continue;
            };
            let Some(value) = values.get(module.id, widget).and_then(|v| v.face.as_ref()) else {
                continue;
            };
            let layout = crate::face::FaceLayout::new(rect, face);
            // A face's words are painted at Full only, where a snapshot
            // keeps its age row.
            let plot = crate::trace::trace_draw_area(rect, &view.kind, self.reduced_motion);
            let inner = rect.expand(-crate::face::WELL_PADDING);
            // A face that measures with nothing to show says so, rather than
            // drawing an empty grid (module-faces.md, Spectrum's face). It
            // asks for the picture its line draws, so the two never show
            // together.
            let silent = self
                .traces
                .and_then(|traces| crate::trace::drawn_trace(module.id, widget, traces, &state.faces, self.newest))
                .is_none_or(|trace| trace.points.is_empty());
            if face.measured && layout.fits && silent {
                painter.text(&one_line(
                    crate::face::NO_SIGNAL,
                    label_px,
                    plot.width * zoom,
                    Align::Center,
                    to_screen(plot.center()),
                    self.style.surfaces.text_dim,
                    clip,
                ));
            }
            if !layout.fits {
                // The live words follow the name and the settings, and go
                // first when room runs short (#947 fixes, item 16).
                let live = values
                    .line_live(module.id, widget)
                    .map(|live| &live.words)
                    .or_else(|| values.ring_live(module.id, widget).map(|live| &live.words));
                let parts: Vec<String> = value.parts.iter().chain(live.into_iter().flatten()).cloned().collect();
                let lines = crate::face::fit_line(&parts, inner.width, inner.height, LABEL_SIZE);
                for (row, line) in lines.iter().enumerate() {
                    let y = inner.y + (row as f32 + 0.5) * LABEL_SIZE * crate::face::LINE_HEIGHT;
                    painter.text(&one_line(
                        line,
                        label_px,
                        inner.width * zoom,
                        Align::Left,
                        to_screen(Point::new(inner.x, y)),
                        colour,
                        clip,
                    ));
                }
                continue;
            }
            // A number line's tick labels under its rulers, and its notes,
            // such as Divide's counts, in tabular figures, so a count that
            // grows keeps its place (module-faces.md, rule 8).
            // A ring has no text of its own but "voice 1", beside its
            // output's hand (One voice).
            match &value.picture {
                crate::face::FacePicture::PhaseRing(picture) => {
                    let live = state
                        .faces
                        .ring((module.id, widget))
                        .or_else(|| values.ring_live(module.id, widget));
                    if module.voices > 1
                        && let Some(live) = live
                        && let Some((anchor, left)) = crate::face::phase_ring::voice_label(&layout, picture, live)
                    {
                        painter.text(&one_line(
                            crate::face::number_line::VOICE_ONE,
                            label_px,
                            inner.width * zoom,
                            if left { Align::Right } else { Align::Left },
                            to_screen(anchor),
                            self.style.surfaces.text_dim,
                            clip,
                        ));
                    }
                    continue;
                }
                crate::face::FacePicture::NumberLine(picture) => {
                    // One dot for the chord would read as the whole chord: it
                    // says which voice it is, beside it (module-faces.md, One
                    // voice).
                    let marks = state
                        .faces
                        .line((module.id, widget))
                        .or_else(|| values.line_live(module.id, widget))
                        .map_or(&[][..], |live| &live.marks);
                    let voice = (module.voices > 1)
                        .then(|| crate::face::number_line::voice_label(&layout, picture, marks))
                        .flatten();
                    if let Some(anchor) = voice {
                        painter.text(&one_line(
                            crate::face::number_line::VOICE_ONE,
                            label_px,
                            inner.width * zoom,
                            Align::Center,
                            to_screen(anchor),
                            self.style.surfaces.text_dim,
                            clip,
                        ));
                    }
                    for (text, anchor) in crate::face::number_line::shown_tick_labels(&layout, picture, voice, marks) {
                        painter.text(&one_line(
                            text,
                            label_px,
                            inner.width * zoom,
                            Align::Center,
                            to_screen(anchor),
                            self.style.surfaces.text_dim,
                            clip,
                        ));
                    }
                    let notes = values.line_live(module.id, widget).map_or(&[][..], |live| &live.notes);
                    if let Some(row) = layout.readouts {
                        let height = crate::face::READOUT_ROW;
                        for (n, note) in notes.iter().enumerate() {
                            let y = row.y + (n as f32 + 0.5) * height;
                            painter.text(&tabular(one_line(
                                note,
                                label_px,
                                row.width * zoom,
                                Align::Left,
                                to_screen(Point::new(row.x, y)),
                                colour,
                                clip,
                            )));
                        }
                    }
                    continue;
                }
                // A taps face's end and decade labels under its axis, then
                // its readouts, as a response curve's (module-faces.md, The
                // taps face).
                crate::face::FacePicture::Taps(picture) => {
                    for (text, anchor, side) in crate::face::taps::labels(&layout, picture) {
                        let align = match side {
                            crate::face::taps::Side::Start => Align::Left,
                            crate::face::taps::Side::Centre => Align::Center,
                            crate::face::taps::Side::End => Align::Right,
                        };
                        painter.text(&one_line(
                            text,
                            label_px,
                            inner.width * zoom,
                            align,
                            to_screen(anchor),
                            self.style.surfaces.text_dim,
                            clip,
                        ));
                    }
                }
                crate::face::FacePicture::Response => {}
            }
            // The legend's names, each after its line sample, in its output's
            // own place (module-faces.md, SVF's responses, H3).
            for (index, slot) in crate::face::shown_slots(face, value) {
                let Some(at) = layout.legend_slot(index) else { continue };
                let indent = crate::face::LEGEND_SAMPLE + crate::face::LEGEND_GAP;
                let width = (at.width - indent).max(0.0);
                painter.text(&one_line(
                    &crate::scene::fit_label(&slot.name, width, LABEL_SIZE),
                    label_px,
                    width * zoom,
                    Align::Left,
                    to_screen(Point::new(at.x + indent, at.center_y())),
                    self.style.surfaces.text,
                    clip,
                ));
            }
            if let Some(row) = layout.readouts {
                let picked = state
                    .focus
                    .face_handle()
                    .filter(|_| state.focus.control() == Some((module.id, widget)))
                    .map(|face| face.handle)
                    .or(match state.hover {
                        Some(Hit::Handle {
                            module: m,
                            widget: w,
                            handle,
                        }) if (m, w) == (module.id, widget) => Some(handle),
                        _ => None,
                    });
                let lines = crate::face::readouts(face, value, picked, layout.readout_rows);
                let height = crate::face::READOUT_ROW;
                // Placed by what the painter measures, at the size it draws:
                // the estimate that sizes the tile is not the font's own
                // width, so by it a number can sit on its label (G8).
                let style = plain(label_px, 1.2);
                let figures = TextStyle { tabular: true, ..style };
                let space = painter.measure(" ", style, None).width / zoom;
                // The row each line starts on: a line too wide for its row
                // takes the next as well, while the layout has one to spare
                // (module-faces.md, The taps face, Readouts).
                let mut at = 0_usize;
                for (n, axes) in lines.iter().enumerate() {
                    let y = row.y + (at as f32 + 0.5) * height;
                    at += 1;
                    // Each readout is its label, then its number in tabular
                    // figures, right-aligned in a box as wide as its widest
                    // value, so a number that changes keeps its place
                    // (module-faces.md, rule 8).
                    // A row too narrow first drops what follows each
                    // value's first comma, as "1/8 dotted, 375 ms" gives
                    // "1/8 dotted", but keeps the warning that a time is
                    // held: "1 bar, held at 8.0 s" gives "1 bar, held"
                    // (module-faces.md, The taps face, The readouts).
                    let shorts: Vec<String> = axes
                        .iter()
                        .map(|&a| {
                            value
                                .readouts
                                .get(a)
                                .map_or_else(String::new, |(_, number)| short_readout(number))
                        })
                        .collect();
                    let mut pieces_of = |short: bool| -> Vec<Readout<'_>> {
                        axes.iter()
                            .zip(&shorts)
                            .filter_map(|(&a, shortened)| {
                                let (label, number) = value.readouts.get(a)?;
                                let number = if short { shortened.as_str() } else { number.as_str() };
                                let widest = crate::face::axis(face, value, a).map_or(number, |axis| &axis.widest);
                                let mut width = |text: &str, style| painter.measure(text, style, None).width / zoom;
                                Some(Readout {
                                    label,
                                    label_width: width(label, style),
                                    number,
                                    box_width: width(widest, figures).max(width(number, figures)),
                                })
                            })
                            .collect()
                    };
                    let gap = space * 3.0;
                    let total_of = |pieces: &[Readout<'_>]| {
                        pieces
                            .iter()
                            .map(|piece| piece.label_width + space + piece.box_width)
                            .sum::<f32>()
                            + gap * pieces.len().saturating_sub(1) as f32
                    };
                    let mut pieces = pieces_of(false);
                    if total_of(&pieces) > row.width {
                        pieces = pieces_of(true);
                    }
                    let spare = usize::from(layout.readout_rows).saturating_sub(at) > lines.len() - n - 1;
                    if total_of(&pieces) > row.width && pieces.len() == 1 && spare {
                        // Wraps between its label and its value: the label
                        // on this row, the value on the next, each in full.
                        let piece = &pieces[0];
                        painter.text(&one_line(
                            piece.label,
                            label_px,
                            row.width * zoom,
                            Align::Left,
                            to_screen(Point::new(row.x, y)),
                            colour,
                            clip,
                        ));
                        painter.text(&tabular(one_line(
                            piece.number,
                            label_px,
                            row.width * zoom,
                            Align::Left,
                            to_screen(Point::new(row.x, y + height)),
                            colour,
                            clip,
                        )));
                        at += 1;
                        continue;
                    }
                    if total_of(&pieces) > row.width {
                        // "…" only as a last resort: a built-in face has
                        // room for every readout (module-faces.md, G8).
                        let words: Vec<String> = pieces.iter().map(|p| format!("{} {}", p.label, p.number)).collect();
                        let words = words.join("   ");
                        let words = cut_to_width(&words, row.width * zoom, style, painter);
                        painter.text(&one_line(
                            &words,
                            label_px,
                            row.width * zoom,
                            Align::Left,
                            to_screen(Point::new(row.x, y)),
                            colour,
                            clip,
                        ));
                        continue;
                    }
                    let mut x = row.x;
                    for piece in pieces {
                        painter.text(&one_line(
                            piece.label,
                            label_px,
                            piece.label_width * zoom,
                            Align::Left,
                            to_screen(Point::new(x, y)),
                            colour,
                            clip,
                        ));
                        x += piece.label_width + space + piece.box_width;
                        painter.text(&tabular(one_line(
                            piece.number,
                            label_px,
                            piece.box_width * zoom,
                            Align::Right,
                            to_screen(Point::new(x, y)),
                            colour,
                            clip,
                        )));
                        x += gap;
                    }
                }
            }
        }
    }

    /// The marks in a display's bottom right corner, in the dim text: while
    /// motion is reduced, each still snapshot's age, "1 s ago", in its own
    /// row under the picture (module-faces.md, Reduced motion, The age
    /// label), and else "Simplified" on a face the frame budget stepped down
    /// (rule 5). A mark that lies over a trace has a backing of its area's
    /// own fill, so it keeps its contrast.
    #[allow(clippy::too_many_arguments)]
    fn paint_corner_marks(
        &self,
        state: &CanvasInput,
        module: &crate::scene::ModuleView,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn Painter,
    ) {
        let height = LABEL_SIZE * crate::face::LINE_HEIGHT;
        let pad = crate::face::CORNER_PAD;
        for (widget, view) in module.panel.widgets.iter().enumerate() {
            let aged = self.reduced_motion && view.is_snapshot();
            let text = if aged {
                crate::Trace::SNAPSHOT_AGE
            } else if view.face().is_some() && state.is_simplified(module.id, widget) {
                crate::SIMPLIFIED
            } else {
                continue;
            };
            let Some(rect) = module.widget_bounds(widget).filter(|_| !view.hidden) else {
                continue;
            };
            let width = crate::scene::text_width(text, LABEL_SIZE);
            let (area, fill) = match view.face() {
                Some(face) => (
                    crate::face::FaceLayout::new(rect, face).plot,
                    self.style.surfaces.face_well,
                ),
                None => (crate::trace::trace_area(rect), self.style.surfaces.canvas),
            };
            let right = area.x + area.width - pad;
            let middle = area.y + area.height - pad - height * 0.5;
            // In its own row the age lies over no trace.
            if !(aged && crate::trace::has_age_row(area)) {
                let backing = Rect::new(
                    Point::new(right - width, middle - height * 0.5),
                    Size::new(width, height),
                )
                .expand(pad);
                painter.quad(Quad::filled(
                    Rect::new(to_screen(backing.position()), backing.size() * zoom),
                    fill,
                    self.style.faces.well.radius * zoom * 0.5,
                ));
            }
            painter.text(&one_line(
                text,
                label_px,
                width * zoom,
                Align::Right,
                to_screen(Point::new(right, middle)),
                self.style.surfaces.text_dim,
                clip,
            ));
        }
    }

    /// [`Self::paint_tile_text`], for a test that reads the paint list.
    #[cfg(test)]
    pub(crate) fn paint_tile_text_for_tests(
        &self,
        state: &CanvasInput,
        values: &PanelValues,
        bounds: Rect,
        painter: &mut dyn TextPainter,
    ) {
        self.paint_tile_text(state, values, bounds, painter);
    }

    /// Paints each tile's header icon before its name, in `icons.colour`,
    /// while the icon is at least `canvas.detail.icon` across on screen,
    /// whatever the title does: zoomed out, its shape is the last cue to a
    /// module's family that stays readable (visual-system.md, Family
    /// icons, How an icon is drawn).
    fn paint_header_icons(&self, state: &CanvasInput, bounds: Rect, painter: &mut dyn Painter) {
        let zoom = state.camera.zoom;
        if zoom < DARK.detail_zooms().icon {
            return;
        }
        let visible = state.camera.visible(bounds.size());
        for module in self.scene.modules() {
            let tile = module.bounds();
            if !tile.intersects(visible) {
                continue;
            }
            let (Some(name), Some(rect)) = (module.icon, tile_text::header_icon(module, self.style)) else {
                continue;
            };
            let Some((stroke, fill)) = self.style.icon(name) else {
                continue;
            };
            let at = state.camera.to_screen(rect.position());
            let screen_tile = Rect::new(state.camera.to_screen(tile.position()), tile.size() * zoom);
            let Some(clip) = Rect::new(
                Point::new(bounds.x + screen_tile.x, bounds.y + screen_tile.y),
                screen_tile.size(),
            )
            .intersection(bounds) else {
                continue;
            };
            painter.icon(&loom_ui::paint::IconRun {
                icon: loom_ui::paint::VectorIcon { stroke, fill },
                grid: loom_style::Icons::GRID,
                rect: Rect::new(Point::new(bounds.x + at.x, bounds.y + at.y), rect.size() * zoom),
                stroke: self.style.icons.stroke,
                colour: self.style.icons.colour,
                clip,
            });
        }
    }

    /// Paints the text on the tiles and in the badges, at the size the
    /// zoom gives it, each tile at its own step: the focused tile at Full,
    /// and at the header-and-jacks step only the title, as text while it is
    /// at least `canvas.detail.title` on screen (visual-system.md, Level of
    /// detail).
    fn paint_tile_text(&self, state: &CanvasInput, values: &PanelValues, bounds: Rect, painter: &mut dyn TextPainter) {
        let zoom = state.camera.zoom;
        // Quantise sizes so zooming does not create a new text layout every
        // frame for every label.
        let quantise = |size: f32| (size * 2.0).round() / 2.0;
        if !self.is_panel() {
            self.paint_header_icons(state, bounds, painter);
        }
        let title_px = quantise(TITLE_SIZE * zoom);
        let titles = zoom >= DARK.detail_zooms().title;
        let label_px = quantise(LABEL_SIZE * zoom);
        let badge_px = quantise(crate::tile_text::BADGE_SIZE * zoom);
        let steps = self.steps(state);
        let visible = state.camera.visible(bounds.size());
        let to_screen = |world: Point| {
            let s = state.camera.to_screen(world);
            Point::new(bounds.x + s.x, bounds.y + s.y)
        };
        // The control whose value shows instead of its label.
        let active = state.value_shown();
        // A port label brightens on its row's hover and focus
        // (visual-system.md, Jacks).
        let bright = |port: PortRef| Self::hovered_port(state) == Some(port) || self.focused_port == Some(port);
        let text = &self.style.canvas.text;

        for module in self.scene.modules() {
            let tile = module.bounds();
            if !tile.intersects(visible) {
                continue;
            }
            let step = steps.of(module.id);
            if step == Detail::HeaderAndJacks && !titles {
                continue;
            }
            let screen_tile = Rect::new(to_screen(tile.position()), tile.size() * zoom);
            let Some(clip) = screen_tile.intersection(bounds) else {
                continue;
            };
            let active = active
                .filter(|(id, _)| *id == module.id)
                .and_then(|(id, index)| values.get(id, index).map(|value| (index, value.text.as_str())));
            tile_text::for_each(module, self.style, |item| {
                let (size, colour, weight) = match item.kind {
                    // A panel alone has no header.
                    TextKind::Title | TextKind::Badge if self.is_panel() => return,
                    TextKind::Title => (title_px, self.style.surfaces.text, Weight::Regular),
                    _ if step == Detail::HeaderAndJacks => return,
                    TextKind::Badge => (badge_px, self.style.surfaces.text_dim, text.badge_weight),
                    TextKind::Port(port) => (
                        label_px,
                        if bright(port) {
                            self.style.surfaces.text
                        } else {
                            self.style.canvas.port_label
                        },
                        text.label_weight,
                    ),
                    // A box's live text, cut with "…" and never wrapped.
                    TextKind::Value(widget) => {
                        let shown = self.box_text(values, module, widget);
                        let shown = crate::scene::fit_label(shown, item.width, crate::tile_text::LABEL_SIZE);
                        painter.text(&one_line(
                            &shown,
                            label_px,
                            item.width * zoom,
                            item.align,
                            to_screen(item.anchor),
                            self.style.surfaces.text,
                            clip,
                        ));
                        return;
                    }
                    // The chosen segment is filled with the value colour,
                    // so its name is dark (visual-system.md, contrast).
                    TextKind::Option(widget, option)
                        if matches!(
                            module.panel.widgets.get(widget).map(|w| &w.kind),
                            Some(WidgetViewKind::Segmented { .. })
                        ) && self.position(module.id, widget).round() as usize == option =>
                    {
                        (label_px, self.style.surfaces.canvas, Weight::Regular)
                    }
                    TextKind::Option(..) => (label_px, self.style.surfaces.text, Weight::Regular),
                    // A grid with chord lists and nothing in its lane asks
                    // for a root in its caption row while the scrollbar
                    // uses the row under its cells.
                    TextKind::Caption(widget)
                        if self
                            .chord_prompt(module.id, widget)
                            .is_some_and(|(_, row)| row.is_none()) =>
                    {
                        let prompt = self.chord_prompt(module.id, widget).map(|(prompt, _)| prompt);
                        painter.text(&one_line(
                            prompt.as_deref().unwrap_or_default(),
                            label_px,
                            item.width * zoom,
                            item.align,
                            to_screen(item.anchor),
                            self.style.surfaces.text_dim,
                            clip,
                        ));
                        return;
                    }
                    // A button's label is on its face: light on the off
                    // face, dark on the orange face while on.
                    TextKind::Caption(widget)
                        if matches!(
                            module.panel.widgets.get(widget).map(|w| &w.kind),
                            Some(WidgetViewKind::Button)
                        ) =>
                    {
                        let on = self.position(module.id, widget) >= 0.5;
                        (
                            label_px,
                            if on {
                                self.style.surfaces.canvas
                            } else {
                                self.style.surfaces.text
                            },
                            Weight::Regular,
                        )
                    }
                    _ => (label_px, self.style.surfaces.text_dim, Weight::Regular),
                };
                let substitute = item.caption_replacement(module, self.style, active, self.learn);
                painter.text(&weighted(
                    one_line(
                        substitute.as_deref().unwrap_or(&item.content),
                        size,
                        item.width * zoom,
                        item.align,
                        to_screen(
                            substitute
                                .as_deref()
                                .map_or(item.anchor, |text| item.replacement_anchor(module, self.style, text)),
                        ),
                        if substitute.is_some() {
                            self.style.surfaces.text
                        } else {
                            colour
                        },
                        clip,
                    ),
                    weight,
                ));
            });
            if step != Detail::HeaderAndJacks {
                self.paint_chord_prompt(module, zoom, label_px, clip, &to_screen, painter);
            }
            // A face's words are part of its Full picture; at Reduced it
            // draws its main mark only (panel-widgets.md, rule 9).
            if step == Detail::Full {
                self.paint_chord_text(module, zoom, label_px, clip, &to_screen, painter);
                self.paint_face_text(state, module, values, zoom, label_px, clip, &to_screen, painter);
                self.paint_corner_marks(state, module, zoom, label_px, clip, &to_screen, painter);
            }
        }

        // Badge numbers usually sit outside their tile, so they are checked
        // against their own bounds, not the tile's, and clip to the canvas.
        // They show exactly when their tile's port labels do (#249): with
        // its own threshold, a badge could show as an empty pill beside
        // labels. Zoomed out further, the pill alone shows.
        for module in self.scene.modules() {
            if steps.of(module.id) == Detail::HeaderAndJacks {
                continue;
            }
            // A badge reaches past its tile's right edge by at most this
            // much: the gap after the port and a pill with several digits.
            // A culling margin, on the behaviour list.
            const BADGE_REACH: f32 = 60.0;
            if !module.bounds().expand(BADGE_REACH).intersects(visible) {
                continue;
            }
            for (index, port) in module.outputs.iter().enumerate() {
                if let Some(rect) = self
                    .scene
                    .badge_bounds(module.id, index)
                    .filter(|r| r.intersects(visible))
                {
                    let label = port.badge.to_string();
                    painter.text(&weighted(
                        one_line(
                            &label,
                            badge_px,
                            rect.width * zoom,
                            Align::Center,
                            to_screen(rect.center()),
                            self.style.surfaces.canvas,
                            bounds,
                        ),
                        text.badge_weight,
                    ));
                }
            }
        }
    }

    /// The text in a widget's box: a select list's choice, or the value text.
    fn box_text<'t>(&self, values: &'t PanelValues, module: &'t crate::scene::ModuleView, widget: usize) -> &'t str {
        match module.panel.widgets.get(widget).map(|w| &w.kind) {
            // An app list shows the text the app gives it: a read-only
            // list's reason, or a spelling its choices do not hold ("A#"),
            // which no choice's name gives (panel-widgets.md, App list).
            Some(WidgetViewKind::Select { app: Some(_), options }) => values
                .get(module.id, widget)
                .map(|v| v.text.as_str())
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| {
                    let chosen = values.position(module.id, widget).round().max(0.0) as usize;
                    options.get(chosen).map_or("", String::as_str)
                }),
            Some(WidgetViewKind::Select { options, .. }) => {
                let chosen = values.position(module.id, widget).round().max(0.0) as usize;
                options.get(chosen).map_or("", String::as_str)
            }
            Some(WidgetViewKind::Meter { .. }) => values.get(module.id, widget).map_or("", |v| v.hold.as_str()),
            _ => values.get(module.id, widget).map_or("", |v| v.text.as_str()),
        }
    }

    /// Paints the open choice list above all tile text, at a fixed screen size.
    fn paint_select_popup(&self, state: &CanvasInput, bounds: Rect, painter: &mut dyn Painter) {
        let (Some(popup), Some((module, widget))) = (state.focus.popup().copied(), state.focus.control()) else {
            return;
        };
        let Some(rect) = self.select_popup_bounds(state, Rect::new(Point::ORIGIN, bounds.size())) else {
            return;
        };
        let Some(WidgetViewKind::Select { options, .. }) = self.widget_kind(module, widget) else {
            return;
        };
        let at = Point::new(bounds.x + rect.x, bounds.y + rect.y);
        let area = Rect::new(at, rect.size());
        painter.begin_layer(bounds);
        {
            painter.quad(Quad {
                angle: 0.0,
                rect: area,
                fill: self.style.surfaces.control_body,
                border: self.style.surfaces.tile_edge,
                border_width: self.style.canvas.select.border,
                radius: self.style.canvas.select.radius,
            });
            let rows = (rect.height / SELECT_ROW_PX).round() as usize;
            for (index, option) in options.iter().enumerate().skip(popup.scroll).take(rows) {
                let row = (index - popup.scroll) as f32;
                if index == popup.highlight {
                    painter.quad(Quad::filled(
                        Rect::new(
                            Point::new(at.x + 2.0, at.y + SELECT_ROW_PX * row + 1.0),
                            Size::new(rect.width - 4.0, SELECT_ROW_PX - 2.0),
                        ),
                        self.style.surfaces.control_track,
                        self.style.canvas.select.highlight_radius,
                    ));
                }
                let chosen = self.position(module, widget).round().max(0.0) as usize == index;
                let label = if chosen {
                    format!("✓  {option}")
                } else {
                    format!("    {option}")
                };
                painter.text(&TextRun {
                    text: &label,
                    anchor: Point::new(at.x + 7.0, at.y + SELECT_ROW_PX * (row + 0.5)),
                    bounds: Size::new(rect.width - 12.0, 17.0),
                    align: Align::Left,
                    vertical: Vertical::Center,
                    // The check mark is not in every interface font; full
                    // shaping falls back to a font that has it.
                    style: plain(12.0, 1.2),
                    wrap: false,
                    colour: self.style.surfaces.text,
                    clip: bounds,
                });
            }
            // A longer list has a bar at its right edge. Its length and place
            // show how much is out of view (rule 8: a shape, not a colour).
            if rows < options.len() {
                let share = rows as f32 / options.len() as f32;
                let start = popup.scroll as f32 / options.len() as f32;
                painter.quad(Quad::filled(
                    Rect::new(
                        Point::new(at.x + rect.width - 5.0, at.y + 2.0 + (rect.height - 4.0) * start),
                        Size::new(3.0, (rect.height - 4.0) * share),
                    ),
                    self.style.surfaces.text_dim,
                    self.style.canvas.select.bar_radius,
                ));
            }
        }
        painter.end_layer();
    }

    /// Paints the open field above all tile text. Bad text gets a warning
    /// outline, and its reason on a line below (rule 8: not colour alone).
    fn paint_typed_field(&self, state: &CanvasInput, bounds: Rect, painter: &mut dyn TextPainter) {
        let Some(field) = state.focus.typed() else {
            return;
        };
        let Some(rect) = self.typed_field_bounds(state, Rect::new(Point::ORIGIN, bounds.size())) else {
            return;
        };
        let area = Rect::new(Point::new(bounds.x + rect.x, bounds.y + rect.y), rect.size());
        let error = field.draft.error();
        let style = plain(FIELD_TEXT_PX, 1.2);
        // One line of field text, centred top to bottom on its anchor.
        let line = |text, width: f32, anchor: Point, clip: Rect| TextRun {
            text,
            anchor,
            bounds: Size::new(width, FIELD_HEIGHT_PX),
            align: Align::Left,
            vertical: Vertical::Center,
            style,
            wrap: false,
            colour: self.style.surfaces.text,
            clip,
        };
        let inner = FIELD_WIDTH_PX - 2.0 * FIELD_PADDING_PX;
        // Measured before painting starts, since one object does both.
        let mut width_of = |content: &str| painter.measure(content, style, None).width;
        let text_width = width_of(&field.draft.text);
        let caret_width = width_of(&field.draft.text[..field.caret]);
        let scroll = (caret_width - inner + 1.0).max(0.0);
        let selection = field.selection();
        let selection_start = (width_of(&field.draft.text[..selection.start]) - scroll).clamp(0.0, inner);
        let selection_end = (width_of(&field.draft.text[..selection.end]) - scroll).clamp(0.0, inner);
        let reason_width = error.map(&mut width_of);
        let left = area.x + FIELD_PADDING_PX;
        let text_at = Point::new(left - scroll, area.center_y());
        let text_clip = Rect::new(Point::new(left, area.y), Size::new(inner, area.height));
        painter.begin_layer(bounds);
        {
            let look = &self.style.canvas.typed_field;
            let outline = if error.is_some() {
                (self.style.roles.warning, look.warning_border)
            } else {
                (self.style.roles.value, look.border)
            };
            painter.quad(Quad {
                angle: 0.0,
                rect: area,
                fill: self.style.surfaces.control_body,
                border: outline.0,
                border_width: outline.1,
                radius: look.radius,
            });
            if selection_end > selection_start {
                painter.quad(Quad::filled(
                    Rect::new(
                        Point::new(left + selection_start - 1.0, area.y + 3.0),
                        Size::new(selection_end - selection_start + 2.0, FIELD_HEIGHT_PX - 6.0),
                    ),
                    self.style.surfaces.control_track,
                    0.0,
                ));
            }
            painter.text(&line(
                &field.draft.text,
                text_width.max(inner) + 1.0,
                text_at,
                text_clip,
            ));
            if selection.is_empty() {
                let x = text_at.x + caret_width;
                painter.quad(Quad::filled(
                    Rect::new(Point::new(x, area.y + 4.0), Size::new(1.0, FIELD_HEIGHT_PX - 8.0)),
                    self.style.surfaces.text,
                    0.0,
                ));
            }
            if let (Some(reason), Some(reason_width)) = (error, reason_width) {
                let place = typed_reason_bounds(area, reason_width + 2.0 * FIELD_PADDING_PX, bounds);
                painter.quad(Quad {
                    angle: 0.0,
                    rect: place,
                    fill: self.style.surfaces.control_body,
                    border: self.style.surfaces.tile_edge,
                    border_width: self.style.canvas.typed_field.border,
                    radius: self.style.canvas.typed_field.radius,
                });
                painter.text(&line(
                    reason,
                    place.width,
                    Point::new(place.x + FIELD_PADDING_PX, place.center_y()),
                    bounds,
                ));
            }
        }
        painter.end_layer();
    }

    /// Hover text (panels.md, Labels and hover text): the label, the
    /// description, and the name when it differs, at a fixed screen size in
    /// a layer above the tiles. Drawn at any zoom, because hover text is
    /// what the user needs where tile text is too small to read.
    fn paint_hover_text(&self, state: &CanvasInput, bounds: Rect, painter: &mut dyn TextPainter) {
        if state.focus.has_overlay() {
            return;
        }
        let Some(target) = state.hover_text.shown() else {
            return;
        };
        let Some((label, hover, value, world)) = self.hover_content(state, target) else {
            return;
        };
        // A port with a clock mark says which transport signal it follows
        // (panels.md, Clock mark on transport inputs).
        let follows = match target {
            HoverTarget::Port(port) => self.scene.port(port).and_then(|p| p.follows_transport),
            HoverTarget::Control(..)
            | HoverTarget::Second(..)
            | HoverTarget::Title(_)
            | HoverTarget::Handle(..)
            | HoverTarget::Grip(_)
            | HoverTarget::Lane(..)
            | HoverTarget::Cell(..)
            | HoverTarget::Mark(..)
            | HoverTarget::Thumb(..) => None,
        };
        let inner = crate::hover::text_width(bounds.width, self.style);
        // Each line is measured wrapped at word boundaries, then painted
        // in that size. The text, its style, its room, and its colour.
        let mut line = |content, size: f32, colour: Color, weight: Weight| {
            let style = TextStyle {
                weight,
                ..plain(size, 1.3)
            };
            let measured = painter.measure(content, style, Some(inner));
            (
                content,
                style,
                Size::new(measured.width.ceil() + 1.0, measured.height.ceil()),
                colour,
            )
        };
        // A light's or meter's label is bold, so it stands apart from its
        // value line (port-and-parameter-text.md, Display values).
        let regular = Weight::Regular;
        let title = if value.is_some() { Weight::Bold } else { regular };
        let mut lines = vec![line(
            label,
            self.style.canvas.hover.text,
            self.style.surfaces.text,
            title,
        )];
        if !hover.description.is_empty() {
            lines.push(line(
                &hover.description,
                self.style.canvas.hover.text,
                self.style.surfaces.text_dim,
                regular,
            ));
        }
        if let HoverTarget::Control(module, index) = target
            && self.learn.is_none()
            && self
                .scene
                .module(module)
                .and_then(|m| m.panel.widgets.get(index))
                .is_some_and(|w| w.accepts_typed_value())
        {
            lines.push(line(
                "Enter to type a value",
                self.style.canvas.hover.text,
                self.style.surfaces.text_dim,
                regular,
            ));
        }
        // What a port carries and whether it is connected.
        if let Some(connection) = &hover.connection {
            lines.push(line(
                connection,
                self.style.canvas.hover.text,
                self.style.surfaces.text,
                regular,
            ));
        }
        // What a control stands for across a sub-patch boundary
        // (sub-patches.md, Exposing).
        if let Some(note) = &hover.note {
            lines.push(line(
                note,
                self.style.canvas.hover.text,
                self.style.surfaces.text_dim,
                regular,
            ));
        }
        if let Some(signal) = follows {
            lines.push(line(
                signal.hover_line(),
                self.style.canvas.hover.text,
                self.style.surfaces.text,
                regular,
            ));
        }
        if let Some(value) = &value {
            lines.push(line(
                value,
                self.style.canvas.hover.text,
                self.style.surfaces.text,
                regular,
            ));
        }
        if let Some(name) = &hover.name {
            lines.push(line(
                name,
                self.style.canvas.hover.text - 1.0,
                self.style.surfaces.text_dim,
                regular,
            ));
        }
        // The hover text ends with how to expose it, while the pane is
        // open (panels.md, Expose by drag, How a player finds it).
        if let Some(tip) = self.expose_tip_for(target) {
            lines.push(line(
                tip,
                self.style.canvas.hover.text,
                self.style.surfaces.text_dim,
                regular,
            ));
        }
        let line_gap = self.style.canvas.hover.line_gap;
        let width = lines.iter().map(|line| line.2.width).fold(0.0, f32::max);
        let height = lines.iter().map(|line| line.2.height).sum::<f32>() + line_gap * (lines.len() - 1) as f32;
        let size = Size::new(
            width + 2.0 * self.style.canvas.hover.padding,
            height + 2.0 * self.style.canvas.hover.padding,
        );

        let anchor = super::hover_text::anchor_on_screen(state, world, bounds);
        let at = crate::hover::place(size, anchor, bounds, self.style);
        // The pointer keeps the text by where it is drawn.
        state.hover_text.painted(crate::hover::Painted {
            target,
            text_box: Rect::new(at, size),
            anchor,
        });
        painter.begin_layer(bounds);
        painter.quad(Quad {
            angle: 0.0,
            rect: Rect::new(at, size),
            fill: self.style.surfaces.tile,
            border: self.style.surfaces.tile_edge,
            border_width: self.style.canvas.hover.border,
            radius: self.style.canvas.hover.radius,
        });
        let mut y = at.y + self.style.canvas.hover.padding;
        for (text, style, room, colour) in lines {
            painter.text(&TextRun {
                text,
                anchor: Point::new(at.x + self.style.canvas.hover.padding, y),
                bounds: room,
                align: Align::Left,
                vertical: Vertical::Top,
                style,
                wrap: true,
                colour,
                clip: bounds,
            });
            y += room.height + line_gap;
        }
        painter.end_layer();
    }
}

/// A readout's short form, for a row too narrow for the whole: what comes
/// before its first comma, and ", held" when what follows says the time is
/// held (module-faces.md, The taps face, The readouts).
fn short_readout(number: &str) -> String {
    match number.split_once(", ") {
        Some((head, rest)) if rest.starts_with("held") => format!("{head}, held"),
        Some((head, _)) => head.to_string(),
        None => number.to_string(),
    }
}

#[cfg(test)]
mod tests;
