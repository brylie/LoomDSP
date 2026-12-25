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
use kudelma_ui::paint::{Align, Painter, Quad, TextPainter, TextRun, TextStyle, Vertical, Weight};

/// The style of one line of plain interface text.
fn plain(size: f32, line_height: f32) -> TextStyle {
    TextStyle {
        size,
        line_height,
        weight: Weight::Regular,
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
        if model.paint_icons(self, bounds, painter) {
            return;
        }
        model.paint_empty_hint(self, bounds, painter);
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
    /// caption row says it then. `None` for any other grid, and in the larger
    /// view, which holds no lists.
    fn chord_prompt(&self, module: u32, widget: usize) -> Option<(String, Option<Rect>)> {
        let (view, place, data) = self.grid_parts(module, widget)?;
        if !(view.picker && !view.larger && view.lanes.len() == 1 && data.chords_empty(0)) {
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

    /// Paints each curve marker's label beside its flag, in the text
    /// colour, on the side of the stem its flag is on, so two flags back to
    /// back keep their labels on their own sides (panel-widgets.md, Curve, Markers). At Full only: at
    /// the Reduced step the flags still show, and a screen reader says the
    /// marker.
    fn paint_flag_text(
        &self,
        module: &crate::scene::ModuleView,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let gap = crate::tile_text::GAP;
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            if widget.hidden || !matches!(widget.kind, WidgetViewKind::Curve(_)) {
                continue;
            }
            let Some((_, layout, data)) = self.curve_parts(module.id, index) else {
                continue;
            };
            let plot = layout.plot();
            let places = crate::curve_view::flag_places(data, &layout, self.style);
            for place in &places {
                let flag = &data.flags[place.index];
                let middle = place.flag.center_y();
                let (align, anchor, room) = if place.left {
                    let x = place.flag.x - gap;
                    (Align::Right, Point::new(x, middle), x - plot.x)
                } else {
                    let x = place.flag.x + place.flag.width + gap;
                    (Align::Left, Point::new(x, middle), plot.x + plot.width - x)
                };
                if room <= 0.0 {
                    continue;
                }
                painter.text(&one_line(
                    &flag.label,
                    label_px,
                    room * zoom,
                    align,
                    to_screen(anchor),
                    self.style.surfaces.text,
                    clip,
                ));
            }
        }
    }

    /// Paints a curve's quarter values and its axis words, on a curve that
    /// draws its quarter grid (the larger view): the values across in its
    /// caption row, the values up right-aligned left of its box, the word
    /// across centred under the values, and the word up over the box's left
    /// end, the words in sentence case, all in the dim text colour (panel-widgets.md, Larger view).
    fn paint_axis_text(
        &self,
        module: &crate::scene::ModuleView,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        use crate::curve_view::{AXIS_UNITS, QUARTER_WORDS, QUARTERS};
        let gap = crate::tile_text::GAP;
        let dim = self.style.surfaces.text_dim;
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            let WidgetViewKind::Curve(view) = &widget.kind else {
                continue;
            };
            if widget.hidden || !view.quarters {
                continue;
            }
            let (Some((_, layout, _)), Some(rect)) = (self.curve_parts(module.id, index), module.widget_bounds(index))
            else {
                continue;
            };
            let plot = layout.plot();
            let caption = rect.y + rect.height - GRID * 0.5;
            let room = GRID * f32::from(AXIS_UNITS) - gap;
            for (&q, word) in QUARTERS.iter().zip(QUARTER_WORDS) {
                let across = Point::new(layout.to_world([q, 0.0]).x, caption);
                painter.text(&one_line(
                    word,
                    label_px,
                    room * zoom,
                    Align::Center,
                    to_screen(across),
                    dim,
                    clip,
                ));
                // Clear of the widget's focus ring, which stands outside it.
                let up = Point::new(rect.x - GRID * 0.5, layout.to_world([0.0, q]).y);
                painter.text(&one_line(
                    word,
                    label_px,
                    room * zoom,
                    Align::Right,
                    to_screen(up),
                    dim,
                    clip,
                ));
            }
            let under = Point::new(plot.center_x(), rect.y + rect.height + GRID);
            let width = plot.width * zoom;
            // The words are labels here, so in sentence case ("Phase"); a
            // screen reader's sentences keep them lowercase.
            let label = |word: &str| {
                let mut chars = word.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(chars).collect::<String>()
                })
            };
            let (across, up) = (label(&view.x_word), label(&view.y_word));
            painter.text(&one_line(
                &across,
                label_px,
                width,
                Align::Center,
                to_screen(under),
                dim,
                clip,
            ));
            let over = Point::new(plot.x, rect.y - GRID);
            painter.text(&one_line(&up, label_px, width, Align::Left, to_screen(over), dim, clip));
        }
    }

    /// Paints the number of each step of the larger view's grid, from 1,
    /// over its column in every block, or round the outermost ring, in the
    /// dim text colour (panel-widgets.md, Step grid, In the larger view).
    fn paint_step_numbers(
        &self,
        module: &crate::scene::ModuleView,
        zoom: f32,
        label_px: f32,
        clip: Rect,
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let room = f32::from(crate::CELL_UNITS) * GRID * zoom;
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            let WidgetViewKind::Grid(view) = &widget.kind else {
                continue;
            };
            let Some(rect) = module.widget_bounds(index).filter(|_| view.larger && !widget.hidden) else {
                continue;
            };
            // A key's place says which note it is.
            if view.layout == crate::GridLayout::Keys {
                continue;
            }
            for step in 0..usize::from(view.across) {
                painter.text(&one_line(
                    &view.number(step).to_string(),
                    label_px,
                    room,
                    Align::Center,
                    to_screen(view.number_at(rect.position(), step)),
                    self.style.surfaces.text_dim,
                    clip,
                ));
            }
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
                    let cell = view.cell_rect(place, lane, step);
                    let (centre, colour) = (cell.center(), self.style.surfaces.tile);
                    painter.text(&one_line(
                        text,
                        label_px,
                        room * zoom,
                        Align::Center,
                        to_screen(centre),
                        colour,
                        clip,
                    ));
                }
            }
        }
    }

    /// Paints a tile's faces' words (module-faces.md): the legend's
    /// names under the curve (H3); the readouts under that (G8); and, for a face
    /// under its minimum size, its spoken line as text, cut from the end.
    #[expect(
        clippy::too_many_arguments,
        reason = "a paint pass needs the module, its values, the view transform, and the painter"
    )]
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
                .is_none_or(|trace| trace.is_empty());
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
            // At the face's bottom, under a snapshot's age row.
            if face.measured && layout.fits {
                for (text, anchor) in crate::face::frequency_labels(&layout) {
                    painter.text(&one_line(
                        text,
                        label_px,
                        plot.width * zoom,
                        Align::Center,
                        to_screen(anchor),
                        self.style.surfaces.text_dim,
                        clip,
                    ));
                }
            }
            if !layout.fits {
                // The live words follow the name and the settings, and go
                // first when room runs short (#947 fixes, item 16).
                let live = values
                    .line_live(module.id, widget)
                    .map(|live| &live.words)
                    .or_else(|| values.ring_live(module.id, widget).map(|live| &live.words));
                let corner = values
                    .body_live(module.id, widget)
                    .filter(|live| !live.corner.is_empty())
                    .map(|live| format!("{}.", live.corner));
                let parts: Vec<String> = value
                    .parts
                    .iter()
                    .chain(live.into_iter().flatten())
                    .cloned()
                    .chain(corner)
                    .collect();
                let inner = layout.text_area(inner);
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
            // such as Divide's counts. Every digit is one width, so a count
            // that grows keeps its place (module-faces.md, rule 8).
            match &value.picture {
                // A chain face's words: the note now's name, the chip, the
                // corner, and an empty face's two lines (module-faces.md,
                // The chain form).
                crate::face::FacePicture::Chain(picture) => {
                    for (text, anchor, side) in crate::face::chain::labels(&layout, self.style, picture) {
                        let align = match side {
                            crate::face::chain::Side::Start => Align::Left,
                            crate::face::chain::Side::Centre => Align::Center,
                            crate::face::chain::Side::End => Align::Right,
                        };
                        let colour = if picture.empty.is_some() {
                            self.style.surfaces.text_dim
                        } else {
                            self.style.surfaces.text
                        };
                        painter.text(&one_line(
                            text,
                            label_px,
                            inner.width * zoom,
                            align,
                            to_screen(anchor),
                            colour,
                            clip,
                        ));
                    }
                }
                // A body face's ring time, a live value, then its readout, as a
                // response curve's (module-faces.md, The body form).
                crate::face::FacePicture::Body(_) => {
                    let corner = values.body_live(module.id, widget).map_or("", |live| &live.corner);
                    painter.text(&one_line(
                        corner,
                        label_px,
                        inner.width * zoom,
                        Align::Right,
                        to_screen(crate::face::body::corner(&layout)),
                        self.style.surfaces.text_dim,
                        clip,
                    ));
                }
                crate::face::FacePicture::PhaseRing(picture) => {
                    let live = state
                        .faces
                        .ring((module.id, widget))
                        .or_else(|| values.ring_live(module.id, widget));
                    if let Some(live) = live {
                        self.paint_ring_words(picture, live, &layout, (label_px, zoom, clip), to_screen, painter);
                    }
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
                            painter.text(&one_line(
                                note,
                                label_px,
                                row.width * zoom,
                                Align::Left,
                                to_screen(Point::new(row.x, y)),
                                colour,
                                clip,
                            ));
                        }
                    }
                    continue;
                }
                // A taps face's end and decade labels under its axis, then
                // its readouts, as a response curve's, and a transfer face's
                // ends (module-faces.md, The taps face, The level form).
                crate::face::FacePicture::Taps(_) | crate::face::FacePicture::Transfer(_) => {
                    for (text, anchor, side) in crate::face::axis_labels(&layout, &value.picture) {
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
                    // A transfer face's words beside its plot: the first fact in
                    // the text colour, the rest dim (module-faces.md, G8).
                    if let crate::face::FacePicture::Transfer(picture) = &value.picture {
                        let room = layout.words.map_or(0.0, |column| column.width) * zoom;
                        let lines = crate::face::transfer::word_lines(&layout, picture);
                        for (n, (text, at)) in lines.into_iter().enumerate() {
                            let colour = [self.style.surfaces.text, self.style.surfaces.text_dim][usize::from(n > 0)];
                            let run = one_line(text, label_px, room, Align::Left, to_screen(at), colour, clip);
                            painter.text(&run);
                        }
                    }
                }
                // A contour's dots say "+N" past the most it draws, or,
                // for a module that publishes voice 1 only, "voice 1", in
                // the middle of its title band, between the controls that
                // stand at its ends (module-faces.md, The contour form,
                // The dots).
                crate::face::FacePicture::Wave(picture) => {
                    self.paint_wave_words(picture, &layout, (label_px, zoom, clip), to_screen, painter);
                }
                crate::face::FacePicture::Notes(picture) => {
                    self.paint_note_words(picture, &layout, (label_px, zoom, clip), to_screen, painter);
                }
                crate::face::FacePicture::Contour(_) => {
                    let words = state
                        .faces
                        .contour((module.id, widget))
                        .or_else(|| values.contour_live(module.id, widget))
                        .and_then(|live| crate::face::contour::corner_words(live, module.voices as usize));
                    if let Some(words) = words {
                        painter.text(&one_line(
                            &words,
                            label_px,
                            inner.width * zoom,
                            Align::Center,
                            to_screen(crate::face::contour::words_place(&layout)),
                            self.style.surfaces.text_dim,
                            clip,
                        ));
                    }
                }
                // A bar face's words under its row: the bar at the left,
                // the beat at the right (module-faces.md, The bar form).
                crate::face::FacePicture::Bar(picture) => {
                    let live = state.faces.bar((module.id, widget));
                    if let Some(live) = live.or_else(|| values.bar_live(module.id, widget)) {
                        self.paint_bar_words(picture, live, &layout, (label_px, zoom, clip), to_screen, painter);
                    }
                }
                // A key column's note names, each inside its key
                // (module-faces.md, The lamp column, Keys).
                crate::face::FacePicture::Lamps(picture) => {
                    let live = state
                        .faces
                        .lamps((module.id, widget))
                        .or_else(|| values.lamps_live(module.id, widget));
                    self.paint_key_names(picture, live, &layout, (label_px, zoom, clip), to_screen, painter);
                }
                crate::face::FacePicture::Response
                | crate::face::FacePicture::TimeTrace
                | crate::face::FacePicture::StateSpace(_) => {}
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
                let space = painter.measure(" ", style, None).width / zoom;
                // The row each line starts on: a line too wide for its row
                // takes the next as well, while the layout has one to spare
                // (module-faces.md, The taps face, Readouts).
                let mut at = 0_usize;
                for (n, axes) in lines.iter().enumerate() {
                    let y = row.y + (at as f32 + 0.5) * height;
                    at += 1;
                    // Each readout is its label, then its number one space
                    // after it, every digit one width, in a box as wide as
                    // its widest value, so a number that changes keeps its
                    // start and the readout after it keeps its place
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
                                    box_width: width(widest, style).max(width(number, style)),
                                })
                            })
                            .collect()
                    };
                    let gap = (space * 3.0).max(self.style.chrome.space.section);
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
                        painter.text(&one_line(
                            piece.number,
                            label_px,
                            row.width * zoom,
                            Align::Left,
                            to_screen(Point::new(row.x, y + height)),
                            colour,
                            clip,
                        ));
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
                        x += piece.label_width + space;
                        painter.text(&one_line(
                            piece.number,
                            label_px,
                            piece.box_width * zoom,
                            Align::Left,
                            to_screen(Point::new(x, y)),
                            colour,
                            clip,
                        ));
                        x += piece.box_width + gap;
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
    #[expect(
        clippy::too_many_arguments,
        reason = "a paint pass needs the module, its values, the view transform, and the painter"
    )]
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
            painter.icon(&kudelma_ui::paint::IconRun {
                icon: kudelma_ui::paint::VectorIcon { stroke, fill },
                grid: kudelma_style::Icons::GRID,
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
            // A focused value is drawn last, on its plate over the
            // captions beside it (designer, 2026-12-21).
            let mut plated: Option<(Rect, String, Point, Align, f32)> = None;
            let plate_area = self.plate_area(module, active);
            let forms = self.strip_forms(values, module);
            tile_text::for_each(module, self.style, |item| {
                if self.under_plate(&item, module, active, plate_area) {
                    return;
                }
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
                    // A box's live text, cut with "…" and never wrapped. A
                    // readout's words for no value yet are dim.
                    TextKind::Value(widget) => {
                        let shown = self.box_text(values, module, widget);
                        // The one format for each unit, "50.0 ms", under a
                        // symbol too (module-faces.md, rule 8).
                        let short = forms.get(&widget).map_or_else(
                            || crate::tile_text::short_value(shown, item.width, item.size),
                            |form| form.as_str().into(),
                        );
                        let shown = crate::scene::fit_label(&short, item.width, item.size);
                        let empty = values.get(module.id, widget).is_some_and(|value| value.empty);
                        painter.text(&one_line(
                            &shown,
                            item.size * zoom,
                            item.width * zoom,
                            item.align,
                            to_screen(item.anchor),
                            if empty {
                                self.style.surfaces.text_dim
                            } else {
                                self.style.surfaces.text
                            },
                            clip,
                        ));
                        return;
                    }
                    // A readout's status line: a problem in the warning
                    // text style, a confirmation in muted text.
                    TextKind::Status(widget) => {
                        let (status, warning) = values
                            .get(module.id, widget)
                            .map_or(("", false), |v| (v.status.as_str(), v.status_warning));
                        if !status.is_empty() {
                            let shown = crate::scene::fit_label(status, item.width, crate::tile_text::LABEL_SIZE);
                            painter.text(&one_line(
                                &shown,
                                label_px,
                                item.width * zoom,
                                item.align,
                                to_screen(item.anchor),
                                if warning {
                                    self.style.roles.warning_text
                                } else {
                                    self.style.surfaces.text_dim
                                },
                                clip,
                            ));
                        }
                        return;
                    }
                    // A two-state button that is on is filled with the value
                    // colour, so its letter is dark as well (WCAG 2.2,
                    // SC 1.4.3).
                    TextKind::Option(widget, _)
                        if matches!(
                            module.panel.widgets.get(widget).map(|w| &w.kind),
                            Some(WidgetViewKind::Toggle { letter: Some(_), .. })
                        ) && self.position(module.id, widget) >= 0.5 =>
                    {
                        (label_px, self.style.surfaces.canvas, Weight::Regular)
                    }
                    // A ring's lane names stand inside its cells, so they are
                    // dimmer than the cells round them.
                    TextKind::Option(widget, _)
                        if matches!(
                            module.panel.widgets.get(widget).map(|w| &w.kind),
                            Some(WidgetViewKind::Grid(view)) if view.layout == crate::GridLayout::Ring
                        ) =>
                    {
                        (label_px, self.style.surfaces.text_dim, Weight::Regular)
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
                    // A keys grid's caption says which set it shows and
                    // when it holds no notes, so it follows the cells. The
                    // larger view has no caption row: its list, its readout,
                    // and its title name the set.
                    TextKind::Caption(widget)
                        if self
                            .grid_parts(module.id, widget)
                            .is_some_and(|(view, _, data)| !view.larger && data.notes.is_some()) =>
                    {
                        let caption = self.grid_parts(module.id, widget).and_then(|(view, _, data)| {
                            data.notes_caption(view.lanes.first().map_or("", |lane| &lane.label))
                        });
                        painter.text(&one_line(
                            &crate::scene::fit_label(caption.as_deref().unwrap_or_default(), item.width, item.size),
                            label_px,
                            item.width * zoom,
                            item.align,
                            to_screen(item.anchor),
                            self.style.surfaces.text_dim,
                            clip,
                        ));
                        return;
                    }
                    // The keys have no caption: the C key carries its note
                    // name at its foot, dark on the white key and light
                    // while it is held. At the middle zoom step it is
                    // dropped (panel-widgets.md, Keys).
                    TextKind::Caption(widget)
                        if matches!(
                            module.panel.widgets.get(widget).map(|w| &w.kind),
                            Some(WidgetViewKind::Keys)
                        ) =>
                    {
                        let keys = values.get(module.id, widget).and_then(|v| v.keys.as_ref());
                        let (Some(keys), Some(rect), Detail::Full) = (keys, module.widget_bounds(widget), step) else {
                            return;
                        };
                        let c = crate::keys::key_rect(rect, 0, self.style);
                        let colour = if keys.is_held(0) {
                            self.style.surfaces.key_white
                        } else {
                            self.style.surfaces.key_black
                        };
                        let small = self.style.type_scale.small * zoom;
                        let foot = Point::new(c.center_x(), c.y + c.height - small);
                        painter.text(&one_line(
                            &keys.c_name,
                            small,
                            c.width * zoom,
                            Align::Center,
                            to_screen(foot),
                            colour,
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
                if let (Some(text), TextKind::Caption(index)) = (&substitute, item.kind)
                    && module.panel.widgets[index].value_replaces_caption()
                    && crate::input::learned_label(self.learn, module.id, item.kind).is_none()
                {
                    let plate = item.value_plate(module, self.style, text);
                    let anchor = item.replacement_anchor(module, self.style, text);
                    plated = Some((plate, text.to_string(), anchor, item.align, size));
                    return;
                }
                // A lit button's body is pressed in, so its label moves down
                // with it and stays centred in the box drawn. One a cable
                // decides over does not move.
                let pressed = match item.kind {
                    // A lettered toggle's letter is its one option; a
                    // momentary button's label is its caption.
                    TextKind::Caption(widget) | TextKind::Option(widget, _)
                        if matches!(
                            module.panel.widgets.get(widget).map(|w| &w.kind),
                            Some(WidgetViewKind::Button | WidgetViewKind::Toggle { letter: Some(_), .. })
                        ) && self.position(module.id, widget) >= 0.5
                            && !self.values.is_some_and(|values| values.is_driven(module.id, widget)) =>
                    {
                        crate::controls::button_label_drop(self.style)
                    }
                    _ => 0.0,
                };
                // A symbol's name covers the symbol in its well's colour.
                if let (Some(_), TextKind::Caption(index)) = (&substitute, item.kind)
                    && matches!(
                        module.panel.widgets[index].kind,
                        WidgetViewKind::Number { symbol: Some(_), .. }
                    )
                    && let Some(rect) = module.widget_bounds(index)
                {
                    let area = crate::controls::symbol_area(rect, self.style);
                    painter.quad(Quad::filled(
                        Rect::new(to_screen(area.position()), area.size() * zoom),
                        self.style.surfaces.well,
                        0.0,
                    ));
                }
                painter.text(&weighted(
                    one_line(
                        substitute.as_deref().unwrap_or(&item.content),
                        size,
                        item.width * zoom,
                        item.align,
                        to_screen(
                            substitute
                                .as_deref()
                                .map_or(item.anchor, |text| item.replacement_anchor(module, self.style, text))
                                + Vector::new(0.0, pressed),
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
            if let Some((plate, text, anchor, align, size)) = plated {
                painter.quad(Quad::filled(
                    Rect::new(to_screen(plate.position()), plate.size() * zoom),
                    self.style.surfaces.tile,
                    0.0,
                ));
                painter.text(&one_line(
                    &text,
                    size,
                    plate.width * zoom,
                    align,
                    to_screen(anchor),
                    self.style.surfaces.text,
                    clip,
                ));
            }
            if step != Detail::HeaderAndJacks {
                self.paint_chord_prompt(module, zoom, label_px, clip, &to_screen, painter);
            }
            // A face's words are part of its Full picture; at Reduced it
            // draws its main mark only (panel-widgets.md, rule 9).
            if step == Detail::Full {
                self.paint_full_words(state, (module, values), (zoom, label_px, clip), &to_screen, painter);
            }
        }

        self.paint_badge_numbers(&steps, visible, (badge_px, zoom, bounds), &to_screen, painter);
    }

    /// Paints the words a tile shows at Full only: its chord lists, flags,
    /// axes, step numbers, faces, corner marks, and crossing grids.
    fn paint_full_words(
        &self,
        state: &CanvasInput,
        (module, values): (&crate::scene::ModuleView, &PanelValues),
        (zoom, label_px, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        self.paint_chord_text(module, zoom, label_px, clip, to_screen, painter);
        self.paint_flag_text(module, zoom, label_px, clip, to_screen, painter);
        self.paint_axis_text(module, zoom, label_px, clip, to_screen, painter);
        self.paint_step_numbers(module, zoom, label_px, clip, to_screen, painter);
        self.paint_face_text(state, module, values, zoom, label_px, clip, to_screen, painter);
        self.paint_corner_marks(state, module, zoom, label_px, clip, to_screen, painter);
        self.paint_crossing_words((module, values), (zoom, clip), to_screen, painter);
    }

    /// The text in a widget's box: a select list's choice, or the value text.
    fn box_text<'t>(&self, values: &'t PanelValues, module: &'t crate::scene::ModuleView, widget: usize) -> &'t str {
        match module.panel.widgets.get(widget).map(|w| &w.kind) {
            // An app list shows the text the app gives it: a read-only
            // list's reason, or a spelling its choices do not hold ("A#"),
            // which no choice's name gives (panel-widgets.md, App list).
            Some(WidgetViewKind::Select {
                app: Some(_), options, ..
            }) => values
                .get(module.id, widget)
                .map(|v| v.text.as_str())
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| {
                    let chosen = values.position(module.id, widget).round().max(0.0) as usize;
                    options.get(chosen).map_or("", String::as_str)
                }),
            Some(WidgetViewKind::Select { options, .. } | WidgetViewKind::TwoWay { options, .. }) => {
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
                relief: Default::default(),
                angle: 0.0,
                rect: area,
                fill: self.style.surfaces.control_body,
                border: self.style.surfaces.tile_edge,
                border_width: self.style.canvas.select.border,
                radius: self.style.canvas.select.radius,
            });
            let rows = (rect.height / SELECT_ROW_PX).round() as usize;
            let listed = self.list_rows(module, widget, popup.kept);
            for (index, &place) in listed.iter().enumerate().skip(popup.scroll).take(rows) {
                let Some(option) = options.get(place) else {
                    continue;
                };
                let row = (index - popup.scroll) as f32;
                if index == popup.highlight {
                    // The fill alone is too close to the list's own to
                    // see, so an edge marks the row (SC 1.4.11).
                    painter.quad(Quad {
                        relief: Default::default(),
                        angle: 0.0,
                        rect: Rect::new(
                            Point::new(at.x + 2.0, at.y + SELECT_ROW_PX * row + 1.0),
                            Size::new(rect.width - 4.0, SELECT_ROW_PX - 2.0),
                        ),
                        fill: self.style.surfaces.control_track,
                        border: self.style.surfaces.control_edge,
                        border_width: self.style.canvas.select.highlight_edge,
                        radius: self.style.canvas.select.highlight_radius,
                    });
                }
                let chosen = self.position(module, widget).round().max(0.0) as usize == place;
                // The check mark has a column of its own, so every name
                // starts at the same place.
                let mark = self.style.canvas.select.mark_column;
                let middle = at.y + SELECT_ROW_PX * (row + 0.5);
                let words = |text, x: f32, width: f32| TextRun {
                    text,
                    anchor: Point::new(x, middle),
                    bounds: Size::new(width, 17.0),
                    align: Align::Left,
                    vertical: Vertical::Center,
                    // The check mark is not in every interface font; full
                    // shaping falls back to a font that has it.
                    style: plain(12.0, 1.2),
                    wrap: false,
                    colour: self.style.surfaces.text,
                    clip: bounds,
                };
                let left = at.x + 7.0;
                if chosen {
                    painter.text(&words("✓", left, mark));
                }
                painter.text(&words(option.as_str(), left + mark, rect.width - 12.0 - mark));
            }
            // A longer list has a bar at its right edge. Its length and place
            // show how much is out of view (rule 8: a shape, not a colour).
            if rows < listed.len() {
                let share = rows as f32 / listed.len() as f32;
                let start = popup.scroll as f32 / listed.len() as f32;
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
                relief: Default::default(),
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
                    relief: Default::default(),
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
        let at = match self.crossing_hover_place(state, target, bounds) {
            Some((anchor, true)) => crate::hover::place_below(size, anchor, bounds, self.style),
            Some((grid, false)) => crate::hover::place(size, grid, bounds, self.style),
            None => crate::hover::place(size, anchor, bounds, self.style),
        };
        // The pointer keeps the text by where it is drawn.
        state.hover_text.painted(crate::hover::Painted {
            target,
            text_box: Rect::new(at, size),
            anchor,
        });
        painter.begin_layer(bounds);
        painter.quad(Quad {
            relief: Default::default(),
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

mod badges;
mod crossing_words;
mod empty_hint;
mod face_words;
mod value_forms;

#[cfg(test)]
mod tests;
