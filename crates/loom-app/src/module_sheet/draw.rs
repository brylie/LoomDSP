//! Draws a module's sheet: each cell offscreen with the canvas's renderer,
//! each label with the window's text, joined into one PNG file.

use super::{Sheet, place};
use crate::offscreen::{Offscreen, physical};
use crate::screenshot::{NO_GPU, NO_READ_BACK, Physical, write_png};
use crate::style;
use loom_ui::paint::{Align, ListPainter, PaintList, Painter, TextRun, Typesetter, Vertical};
use loom_ui_core::{Point, Rect, Size, TextStyle};
use std::cell::RefCell;
use std::path::Path;

/// The environment variable that holds the commit the header names.
const COMMIT: &str = "LOOM_SHEET_COMMIT";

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

    /// Draws a sheet into a PNG file.
    pub(super) fn draw(&mut self, sheet: &mut Sheet, path: &Path) -> Result<(), String> {
        let header = sheet.header(self.scale, self.commit.as_deref());
        let header = self.words(&header, style::TITLE_TEXT, style::CONTROL_TEXT)?;
        let mut cells = Vec::with_capacity(sheet.cells.len());
        for index in 0..sheet.cells.len() {
            let label = sheet.cells[index].label.clone();
            let label = self.words(&[label], style::BODY_BOLD_TEXT, style::BODY_BOLD_TEXT)?;
            cells.push((label, self.cell(sheet, index)?));
        }
        let logical =
            |picture: &Picture| Size::new(picture.width as f32 / self.scale, picture.height as f32 / self.scale);
        let sizes: Vec<Size> = cells
            .iter()
            .map(|(label, cell)| {
                let (label, cell) = (logical(label), logical(cell));
                Size::new(
                    label.width.max(cell.width),
                    label.height + style::SPACE_SMALL + cell.height,
                )
            })
            .collect();
        let gap = style::SPACE_SECTION;
        let (places, whole) = place(logical(&header), &sizes, gap);
        let (width, height) = physical(whole, self.scale);
        let background = crate::canvas::canvas_style().surfaces.canvas;
        let byte = |part: f32| (part * f32::from(u8::MAX)).round() as u8;
        let colour = [byte(background.r), byte(background.g), byte(background.b), u8::MAX];
        let mut picture = Picture {
            width: width as usize,
            height: height as usize,
            pixels: colour.repeat(width as usize * height as usize),
        };
        // Rounded down, so a cell's far edge stays inside.
        let at = |length: f32| (length * self.scale) as usize;
        picture.put(&header, at(gap), at(gap));
        for ((label, cell), place) in cells.iter().zip(places) {
            picture.put(label, at(place.x), at(place.y));
            picture.put(cell, at(place.x), at(place.y + style::SPACE_SMALL) + label.height);
        }
        write_png(path, Physical { width, height }, &picture.pixels)
    }

    /// One cell's picture, as its viewer sees it.
    pub(super) fn cell(&mut self, sheet: &mut Sheet, index: usize) -> Result<Picture, String> {
        let cell = sheet.cells[index].clone();
        let drawing = sheet.drawing(&cell, self.scale);
        let size = physical(drawing.bounds.size(), self.scale);
        let background = crate::canvas::canvas_style().surfaces.canvas;
        let pixels = self
            .offscreen
            .canvas(size, self.scale, background, &drawing)
            .ok_or(NO_READ_BACK)?;
        Ok(Picture {
            width: size.0 as usize,
            height: size.1 as usize,
            pixels: cell.vision.simulate_rgba(&pixels),
        })
    }

    /// Lines of text, the first in one style and the others in another.
    fn words(&mut self, lines: &[String], first: TextStyle, others: TextStyle) -> Result<Picture, String> {
        let mut placed = Vec::with_capacity(lines.len());
        let mut whole = Size::ZERO;
        for (index, line) in lines.iter().enumerate() {
            let style = if index == 0 { first } else { others };
            let size = self.text.borrow_mut().measure(line, style, None);
            placed.push((line, style, whole.height));
            whole = Size::new(whole.width.max(size.width.ceil()), whole.height + size.height.ceil());
        }
        let bounds = Rect::new(Point::ORIGIN, whole);
        let mut list = PaintList::new(bounds);
        let mut painter = ListPainter::new(&self.text, &mut list);
        for (text, style, y) in placed {
            painter.text(&TextRun {
                text,
                anchor: Point::new(0.0, y),
                bounds: whole,
                align: Align::Left,
                vertical: Vertical::Top,
                style,
                wrap: false,
                colour: style::TEXT,
                clip: bounds,
            });
        }
        let size = physical(whole, self.scale);
        let background = crate::canvas::canvas_style().surfaces.canvas;
        let pixels = self
            .offscreen
            .list(size, self.scale, background, &list)
            .ok_or(NO_READ_BACK)?;
        Ok(Picture {
            width: size.0 as usize,
            height: size.1 as usize,
            pixels,
        })
    }
}
