//! The words some faces write over their pictures: a waveform's notes,
//! a ring's ratio, a bar's place, and a key column's names (module-faces.md, The Waveform
//! face, The bar form, The lamp column).

use super::{CanvasModel, one_line};
use kudelma_ui::paint::{Align, TextPainter};
use kudelma_ui_core::{Point, Rect};

impl CanvasModel<'_> {
    /// A waveform face's words, dim, in the row under the picture: where a
    /// slow cycle is now or the module's own readout at the left, and its
    /// voices' notes or its table at the right (module-faces.md, The Waveform face, The row of words).
    /// Over bars its own words stand at the left of the band between the
    /// two, where neither runs (The Additive's picture).
    pub(super) fn paint_wave_words(
        &self,
        (picture, over_bars): (&crate::face::wave::WavePicture, bool),
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        if let Some(stack) = &picture.stack {
            self.paint_stack_words(stack, layout, (label_px, zoom, clip), to_screen, painter);
            return;
        }
        let band = || {
            let plot = layout.plot;
            let size = kudelma_ui_core::Size::new(plot.width, self.style.faces.levels.words);
            Rect::new(Point::new(plot.x, plot.y + plot.height), size)
        };
        let Some(row) = layout.readouts.or_else(|| over_bars.then(band)) else {
            return;
        };
        let mut run = |text: &str, align: Align| {
            let x = if align == Align::Right {
                row.x + row.width
            } else {
                row.x
            };
            painter.text(&one_line(
                text,
                label_px,
                row.width * zoom,
                align,
                to_screen(Point::new(x, row.center_y())),
                self.style.surfaces.text_dim,
                clip,
            ));
        };
        if !picture.place.is_empty() {
            run(&picture.place, Align::Left);
        }
        if !picture.notes.is_empty() {
            let left = picture.words_left || layout.readouts.is_none();
            let align = if left { Align::Left } else { Align::Right };
            run(&picture.notes, align);
        }
    }

    /// The words of a table's waves, in the row under them: which wave plays
    /// at the left, and the table's name at the right (module-faces.md, A
    /// table's waves).
    fn paint_stack_words(
        &self,
        stack: &crate::face::wave::stack::StackPicture,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let Some([left, right]) = crate::face::wave::stack::words_at(layout) else {
            return;
        };
        let width = right.x - left.x;
        let lines = [(&stack.words, Align::Left, left), (&stack.name, Align::Right, right)];
        for (text, align, at) in lines.into_iter().filter(|(text, ..)| !text.is_empty()) {
            painter.text(&one_line(
                text,
                label_px,
                width * zoom,
                align,
                to_screen(at),
                self.style.surfaces.text_dim,
                clip,
            ));
        }
    }

    /// A note picture's words: what it shows at the left of the row under
    /// it and how long it is at the right, and "in" after the key where the
    /// key has a row of its own (module-faces.md, The note picture).
    pub(super) fn paint_note_words(
        &self,
        picture: &crate::face::notes::NotesPicture,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        for (text, anchor, side) in crate::face::notes::labels(layout, picture, self.style) {
            let align = match side {
                crate::face::taps::Side::Start => Align::Left,
                crate::face::taps::Side::Centre => Align::Center,
                crate::face::taps::Side::End => Align::Right,
            };
            painter.text(&one_line(
                text,
                label_px,
                layout.area.width * zoom,
                align,
                to_screen(anchor),
                self.style.surfaces.text_dim,
                clip,
            ));
        }
    }

    /// A voice fan's words: each voice's number under its dot, and the readout
    /// (module-faces.md, The voice fan).
    pub(super) fn paint_fan_words(
        &self,
        picture: &crate::face::fan::FanPicture,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        for (text, anchor, side) in crate::face::fan::labels(layout, picture) {
            let align = match side {
                crate::face::taps::Side::Start => Align::Left,
                crate::face::taps::Side::Centre => Align::Center,
                crate::face::taps::Side::End => Align::Right,
            };
            painter.text(&one_line(
                &text,
                label_px,
                layout.area.width * zoom,
                align,
                to_screen(anchor),
                self.style.surfaces.text_dim,
                clip,
            ));
        }
    }

    /// A phase ring's words: in its middle at the readout's size, and the
    /// rest dim (module-faces.md, The phase ring as built).
    pub(super) fn paint_ring_words(
        &self,
        picture: &crate::phase_ring::RingPicture,
        live: &crate::phase_ring::RingLive,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        for words in crate::phase_ring::words(layout, picture, live) {
            let (size, colour) = if words.main {
                // Quantised as the label's is.
                let size = (crate::tile_text::READOUT_SIZE * zoom * 2.0).round() / 2.0;
                (size, self.style.surfaces.text)
            } else {
                (label_px, self.style.surfaces.text_dim)
            };
            painter.text(&one_line(
                &words.text,
                size,
                layout.area.width * zoom,
                Align::Center,
                to_screen(words.at),
                colour,
                clip,
            ));
        }
    }

    /// Words at the right end of the readout row, so they keep their place
    /// while the readout at its left changes: what a slice face does, and
    /// what sets a stems face's pitch (module-faces.md, The slice form, The
    /// response curve's stems form).
    pub(super) fn paint_beside_readout(
        &self,
        words: &str,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let Some(row) = layout.readouts else { return };
        painter.text(&one_line(
            words,
            label_px,
            row.width * zoom,
            Align::Right,
            to_screen(Point::new(row.x + row.width, row.center_y())),
            self.style.canvas.port_label,
            clip,
        ));
    }

    /// A bar face's words: the bar at the left, and the beat at the right
    /// at the badge's size (module-faces.md, The bar form).
    pub(super) fn paint_bar_words(
        &self,
        picture: &crate::face::bar::BarPicture,
        live: &crate::face::bar::BarLive,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let [(bar, left), (beat, right)] = crate::face::bar::words(layout, picture, live, self.style);
        let room = layout.plot.width * 0.5 * zoom;
        painter.text(&one_line(
            &bar,
            label_px,
            room,
            Align::Left,
            to_screen(left),
            self.style.surfaces.text,
            clip,
        ));
        if beat.is_empty() {
            return;
        }
        painter.text(&one_line(
            &beat,
            // At the badge's size, as the label's is quantised.
            (crate::tile_text::BADGE_SIZE * zoom * 2.0).round() / 2.0,
            room,
            Align::Right,
            to_screen(right),
            self.style.surfaces.text_dim,
            clip,
        ));
    }

    /// A key column's note names, each centred in its key, light on an
    /// unlit key and dark on a lit one (module-faces.md, The lamp column,
    /// Keys).
    pub(super) fn paint_key_names(
        &self,
        picture: &crate::face::lamps::LampPicture,
        live: Option<&crate::face::lamps::LampsLive>,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let room = self.style.faces.keys.width * zoom;
        for (name, middle, colour) in crate::face::lamps::key_names(layout, picture, live, self.style) {
            painter.text(&one_line(
                name,
                label_px,
                room,
                Align::Center,
                to_screen(middle),
                colour,
                clip,
            ));
        }
    }

    /// Each held note's name, centred in its part's cell, dark on the
    /// pitch colour (module-faces.md, The part cells).
    pub(super) fn paint_part_names(
        &self,
        live: &crate::face::parts::PartsLive,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let room = self.style.faces.parts.width * zoom;
        for (name, middle, colour) in crate::face::parts::names(layout, live, self.style) {
            painter.text(&one_line(
                name,
                label_px,
                room,
                Align::Center,
                to_screen(middle),
                colour,
                clip,
            ));
        }
    }

    /// The number of the voice in each lamp that carries one
    /// (module-faces.md, Voice numbers in the lamps).
    pub(super) fn paint_lamp_voices(
        &self,
        picture: &crate::face::lamps::LampPicture,
        live: Option<&crate::face::lamps::LampsLive>,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let room = self.style.faces.lamp.cell * zoom;
        for (number, middle, colour) in crate::face::lamps::voice_numbers(layout, picture, live, self.style) {
            painter.text(&one_line(
                &number,
                label_px,
                room,
                Align::Center,
                to_screen(middle),
                colour,
                clip,
            ));
        }
    }

    /// The voice cells' words: each voice's number in its cell, and what
    /// goes to the output at the bottom right (module-faces.md, The voice
    /// cells).
    pub(super) fn paint_voice_words(
        &self,
        picture: &crate::face::voices::VoicesPicture,
        live: Option<&crate::face::voices::VoicesLive>,
        layout: &crate::face::FaceLayout,
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let room = layout.plot.width * zoom;
        for (number, at, centred, colour) in crate::face::voices::numbers(layout, picture, live, self.style) {
            let align = if centred { Align::Center } else { Align::Left };
            painter.text(&one_line(&number, label_px, room, align, to_screen(at), colour, clip));
        }
        if let (Some(live), Some(row)) = (live, layout.readouts) {
            let right = Point::new(layout.plot.x + layout.plot.width, row.center_y());
            painter.text(&one_line(
                &live.words,
                label_px,
                room,
                Align::Right,
                to_screen(right),
                self.style.surfaces.text_dim,
                clip,
            ));
        }
    }
}
