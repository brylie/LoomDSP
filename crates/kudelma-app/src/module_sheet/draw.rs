//! Draws a module's sheet: each cell offscreen with the canvas's renderer,
//! each label with the window's text, joined into one PNG file.

use super::{Sheet, place};
use crate::offscreen::Offscreen;
use crate::screenshot::{NO_GPU, NO_READ_BACK, Physical, physical_size, write_png};
use crate::style;
use kudelma_ui::paint::{Align, ListPainter, PaintList, Painter, TextRun, Typesetter, Vertical};
use kudelma_ui_core::{Point, Rect, Size, TextStyle};
use std::cell::{RefCell, RefMut};
use std::path::Path;

/// The environment variable that holds the commit the header names.
const COMMIT: &str = "KUDELMA_SHEET_COMMIT";

/// The most pixels a sheet has, 1 GiB of them. Sheets are about 30 million
/// at the default scale. A cell or a label has the limit of any picture.
const MOST_PIXELS: u64 = 1 << 28;

/// What every sheet of a run is drawn with.
pub(super) struct Pen {
    /// The GPU.
    offscreen: Offscreen,
    /// The text.
    text: RefCell<Typesetter>,
    /// Physical pixels per logical pixel.
    scale: f32,
    /// The commit the header names, if the caller gave one.
    commit: Option<String>,
}

/// A picture in RGBA bytes.
#[derive(Debug, Clone)]
pub(super) struct Picture {
    /// Its width in physical pixels.
    pub(super) width: usize,
    /// Its height in physical pixels.
    pub(super) height: usize,
    /// Its pixels, row by row.
    pub(super) pixels: Vec<u8>,
}

impl Picture {
    /// Puts `other` on this picture, its top-left corner at `x`, `y`.
    fn put(&mut self, other: &Self, x: usize, y: usize) {
        for (row, line) in other.pixels.chunks_exact(other.width * 4).enumerate() {
            let start = ((y + row) * self.width + x) * 4;
            self.pixels[start..start + line.len()].copy_from_slice(line);
        }
    }
}

impl Pen {
    /// A pen for pictures at `scale`.
    pub(super) fn new(scale: f32) -> Result<Self, String> {
        Ok(Self {
            offscreen: Offscreen::new().ok_or(NO_GPU)?,
            text: RefCell::new(Typesetter::new()),
            scale,
            commit: std::env::var(COMMIT).ok().filter(|commit| !commit.is_empty()),
        })
    }

    /// The text, for what else a run measures.
    pub(super) fn text(&self) -> RefMut<'_, Typesetter> {
        self.text.borrow_mut()
    }

    /// Draws a sheet into a PNG file.
    pub(super) fn draw(&mut self, sheet: &mut Sheet, path: &Path) -> Result<(), String> {
        let layout = Layout::new(sheet, self.scale, self.commit.as_deref(), &mut self.text.borrow_mut())?;
        let Physical { width, height } = layout.whole;
        let background = crate::canvas::canvas_style().surfaces.canvas;
        let byte = |part: f32| (part * f32::from(u8::MAX)).round() as u8;
        let colour = [byte(background.r), byte(background.g), byte(background.b), u8::MAX];
        let mut picture = Picture {
            width: width as usize,
            height: height as usize,
            pixels: colour.repeat(width as usize * height as usize),
        };
        // Rounded down, so a cell's far edge stays inside.
        let scale = self.scale;
        let at = |length: f32| (length * scale) as usize;
        let gap = style::SPACE_SECTION;
        picture.put(&self.words(&layout.header)?, at(gap), at(gap));
        for (index, (label, place)) in layout.labels.iter().zip(&layout.places).enumerate() {
            let label = self.words(label)?;
            picture.put(&label, at(place.x), at(place.y));
            let cell = self.cell(sheet, index)?;
            picture.put(&cell, at(place.x), at(place.y + style::SPACE_SMALL) + label.height);
        }
        write_png(path, layout.whole, &picture.pixels)
    }

    /// One cell's picture, as its viewer sees it.
    pub(super) fn cell(&mut self, sheet: &mut Sheet, index: usize) -> Result<Picture, String> {
        let cell = sheet.cells[index].clone();
        let drawing = sheet.drawing(&cell, self.scale);
        let Physical { width, height } = physical_size(drawing.bounds.size(), self.scale)?;
        let background = crate::canvas::canvas_style().surfaces.canvas;
        let pixels = self
            .offscreen
            .canvas((width, height), self.scale, background, &drawing)
            .ok_or(NO_READ_BACK)?;
        Ok(Picture {
            width: width as usize,
            height: height as usize,
            pixels: cell.vision.simulate_rgba(&pixels),
        })
    }

    /// A picture of lines of text.
    fn words(&mut self, words: &Words) -> Result<Picture, String> {
        let bounds = Rect::new(Point::ORIGIN, words.size);
        let mut list = PaintList::new(bounds);
        let mut painter = ListPainter::new(&self.text, &mut list);
        for (text, style, y) in &words.lines {
            painter.text(&TextRun {
                text,
                anchor: Point::new(0.0, *y),
                bounds: words.size,
                align: Align::Left,
                vertical: Vertical::Top,
                style: *style,
                wrap: false,
                colour: style::TEXT,
                clip: bounds,
            });
        }
        let Physical { width, height } = words.physical;
        let background = crate::canvas::canvas_style().surfaces.canvas;
        let pixels = self
            .offscreen
            .list((width, height), self.scale, background, &list)
            .ok_or(NO_READ_BACK)?;
        Ok(Picture {
            width: width as usize,
            height: height as usize,
            pixels,
        })
    }
}

/// Lines of text, measured.
struct Words {
    /// Each line, its style, and how far down it starts.
    lines: Vec<(String, TextStyle, f32)>,
    /// Their size in logical pixels.
    size: Size,
    /// The size of their picture.
    physical: Physical,
}

impl Words {
    /// Measures lines of text, the first in one style and the others in
    /// another.
    fn new(
        lines: Vec<String>,
        first: TextStyle,
        others: TextStyle,
        scale: f32,
        text: &mut Typesetter,
    ) -> Result<Self, String> {
        let mut placed = Vec::with_capacity(lines.len());
        let mut whole = Size::ZERO;
        for (index, line) in lines.into_iter().enumerate() {
            let style = if index == 0 { first } else { others };
            let size = text.measure(&line, style, None);
            placed.push((line, style, whole.height));
            whole = Size::new(whole.width.max(size.width.ceil()), whole.height + size.height.ceil());
        }
        Ok(Self {
            lines: placed,
            size: whole,
            physical: physical_size(whole, scale)?,
        })
    }
}

/// Where everything on a sheet goes. It needs no GPU, so a scale that is too
/// large is refused before anything is drawn.
pub(super) struct Layout {
    /// The header's lines.
    header: Words,
    /// Each cell's label.
    labels: Vec<Words>,
    /// Where each label goes, with its cell under it, in logical pixels.
    places: Vec<Point>,
    /// The size of the sheet's picture.
    whole: Physical,
}

impl Layout {
    /// Lays a sheet out at `scale`, for this commit. The error says why it
    /// cannot be drawn.
    pub(super) fn new(sheet: &Sheet, scale: f32, commit: Option<&str>, text: &mut Typesetter) -> Result<Self, String> {
        let header = Words::new(
            sheet.header(scale, commit),
            style::TITLE_TEXT,
            style::CONTROL_TEXT,
            scale,
            text,
        )?;
        let bold = style::BODY_BOLD_TEXT;
        // Whole physical pixels, so nothing covers its neighbour.
        let logical = |size: Physical| Size::new(size.width as f32 / scale, size.height as f32 / scale);
        let mut labels = Vec::with_capacity(sheet.cells.len());
        let mut sizes = Vec::with_capacity(sheet.cells.len());
        for cell in &sheet.cells {
            let label = Words::new(vec![cell.label.clone()], bold, bold, scale, text)?;
            let (above, below) = (
                logical(label.physical),
                logical(physical_size(sheet.size(cell), scale)?),
            );
            sizes.push(Size::new(
                above.width.max(below.width),
                above.height + style::SPACE_SMALL + below.height,
            ));
            labels.push(label);
        }
        let (places, whole) = place(logical(header.physical), &sizes, style::SPACE_SECTION);
        // No part is larger than any picture, so each side fits in a `u32`.
        let side = |length: f32| (length * scale).round() as u32;
        let (width, height) = (side(whole.width), side(whole.height));
        if u64::from(width) * u64::from(height) > MOST_PIXELS {
            return Err(format!(
                "at scale {scale}, the sheet has {width} x {height} pixels, more than {MOST_PIXELS} in all"
            ));
        }
        Ok(Self {
            header,
            labels,
            places,
            whole: Physical { width, height },
        })
    }
}
