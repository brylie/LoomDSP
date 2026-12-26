//! A face's readouts under its picture: each its label, then its number,
//! row by row, shortened or wrapped when a row is too narrow
//! (module-faces.md, rule 8, The taps face, The readouts).

use super::*;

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

impl CanvasModel<'_> {
    /// Paints the readouts of face `widget` of `module` in the layout's
    /// readout rows, the picked handle's first. A face with no readout rows
    /// paints none.
    pub(super) fn paint_face_readouts(
        &self,
        (state, module, widget): (&CanvasInput, &crate::scene::ModuleView, usize),
        (face, value, layout): (
            &crate::face::FaceView,
            &crate::face::FaceValue,
            &crate::face::FaceLayout,
        ),
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let Some(row) = layout.readouts else {
            return;
        };
        let colour = self.style.canvas.port_label;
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
            self.paint_readout_row(
                &pieces,
                (row.x, y),
                (space, gap),
                (label_px, zoom, clip),
                to_screen,
                painter,
            );
        }
    }

    /// Lays one row of readouts from `x` along `y`: each label, then its
    /// number one `space` after it in a box as wide as its widest value,
    /// and `gap` before the next readout (module-faces.md, rule 8).
    fn paint_readout_row(
        &self,
        pieces: &[Readout<'_>],
        (mut x, y): (f32, f32),
        (space, gap): (f32, f32),
        (label_px, zoom, clip): (f32, f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let colour = self.style.canvas.port_label;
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
