//! A step grid's keys layout: one octave of a piano, each key a cell of its
//! own (panel-widgets.md, Step grid, Layouts, Keys). Five upper keys stand
//! over seven taller lower keys, and no key lies over another, so every key
//! is a whole rectangle to see and to press.

use super::{GridLayout, GridPlace, GridView};
use crate::scene::GRID;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Size};

/// Keys in the octave, as kudelma-core's `KEYS`.
const KEYS: u8 = 12;

/// Width and height of the keys and the rows of marks over and under them,
/// in grid units, as kudelma-core's `KEYS_UNITS`.
pub(super) const KEYS_UNITS: (u8, u8) = (14, 7);

/// Most notes a row on a tile shows at once: as many as fit across the
/// keys' width.
pub const NOTES_ACROSS: u8 = KEYS_UNITS.0 / super::CELL_UNITS;

/// Most notes the larger view draws as a ring, as kudelma-core's
/// `MAX_RING_STEPS`: more are in blocks.
pub(super) const RING_NOTES: u8 = 32;

/// The rows of a row of notes, in grid units from its top: its cells, then
/// under them a row of marks, then its scrollbar at the bottom.
const ROW_CELLS: u8 = 2;
/// See [`ROW_CELLS`].
const ROW_BAR: u8 = KEYS_UNITS.1 - super::BAR_UNITS;

/// Each key's left edge, in grid units, and whether it is an upper key,
/// in pitch order from C.
const PLACES: [(u8, bool); KEYS as usize] = [
    (0, false),
    (1, true),
    (2, false),
    (3, true),
    (4, false),
    (6, false),
    (7, true),
    (8, false),
    (9, true),
    (10, false),
    (11, true),
    (12, false),
];

/// Whether a grid's cells are the notes of a tuning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NoteSet {
    /// They are steps, which count from 1.
    #[default]
    No,
    /// They are notes, and none is a root.
    Plain,
    /// They are notes, and one can be the root, whose bar needs room.
    Rooted,
}

/// The number a player meets for step `step`, counted from 0: from 1 on a
/// grid of steps, and from 0 on one of `notes`, as the Root control counts.
/// Every number drawn or said for a step comes from here (panel-widgets.md,
/// Step grid, Layouts, Cell names).
pub fn step_number(step: usize, notes: bool) -> usize {
    step + usize::from(!notes)
}

/// The set of notes a keys grid shows: what its cells are called, and which
/// one is the root.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridNotes {
    /// Each cell's name in words, such as "E flat", from the first.
    pub names: Vec<String>,
    /// True when the names are only numbers in words, so a list of notes
    /// gives the numbers alone.
    pub numbered: bool,
    /// The cell that is the root, which can be off, if the grid shows one.
    pub root: Option<usize>,
    /// Which of several sets this is, "Scale 2", in place of the lane's
    /// label. Empty on a grid with one set.
    pub name: String,
}

/// What a root cell adds to its words: "E flat, on, root".
pub const ROOT_WORD: &str = "root";

/// True for a key of the upper row: its outer side is its top, and a lower
/// key's is its bottom.
fn is_upper(key: usize) -> bool {
    PLACES.get(key).is_some_and(|(_, upper)| *upper)
}

/// A mark on the outer side of the note `key` of `view`, whose drawn
/// rectangle is `drawn`: `size`, centred on the note and `gap` away from it.
/// Above an upper key, and below every other note.
pub(crate) fn outside(view: &GridView, key: usize, drawn: Rect, size: Size, gap: f32) -> Rect {
    let y = if view.layout == GridLayout::Keys && is_upper(key) {
        drawn.y - gap - size.height
    } else {
        drawn.y + drawn.height + gap
    };
    Rect::new(Point::new(drawn.center_x() - size.width * 0.5, y), size)
}

/// The square or rectangle that takes a press of `key`, on keys whose top
/// left corner is at `origin`. A key past the octave is placed at the last.
pub(super) fn key_rect(origin: Point, key: usize) -> Rect {
    let (left, upper) = PLACES[key.min(PLACES.len() - 1)];
    // Row 0 is for marks, then two rows of upper keys and three of lower.
    let (top, height) = if upper { (1.0, 2.0) } else { (3.0, 3.0) };
    Rect::new(
        Point::new(origin.x + f32::from(left) * GRID, origin.y + top * GRID),
        Size::new(2.0 * GRID, height * GRID),
    )
}

/// Where the cells of a row of `across` notes start, on a grid whose top
/// left corner is at `origin`: in the middle of the keys' width, so a short
/// tuning stands over its caption.
pub(super) fn row_origin(origin: Point, across: u8) -> Point {
    let width = across.min(NOTES_ACROSS) * super::CELL_UNITS;
    Point::new(
        origin.x + f32::from(KEYS_UNITS.0 - width) * 0.5 * GRID,
        origin.y + f32::from(ROW_CELLS) * GRID,
    )
}

/// Where the scrollbar of a row of notes starts, on a grid at `origin`.
pub(super) fn row_bar(origin: Point) -> Point {
    Point::new(origin.x, origin.y + f32::from(ROW_BAR) * GRID)
}

/// The key whose rectangle holds `point`.
pub(super) fn key_at(origin: Point, point: Point) -> Option<usize> {
    (0..PLACES.len()).find(|&key| key_rect(origin, key).contains(point))
}

/// The keys a pointer passes over on its way from `from` to `to`, in the
/// order it meets them, once for each visit: a fast drag skips none.
pub(crate) fn passed(view: &GridView, place: GridPlace, from: Point, to: Point) -> Vec<usize> {
    let way = to - from;
    // Less than a third of a key's width between two looks.
    let looks = (way.x.hypot(way.y) / (GRID * 0.5)).ceil().clamp(1.0, 1000.0) as usize;
    let mut keys = Vec::new();
    for look in 0..=looks {
        let part = look as f32 / looks as f32;
        let at = Point::new(from.x + way.x * part, from.y + way.y * part);
        let key = key_at(place.origin, at).filter(|&key| key < usize::from(view.across));
        if let Some(key) = key
            && keys.last() != Some(&key)
        {
            keys.push(key);
        }
    }
    keys
}

/// The root's bar, on the outer side of the note `root`: a small bar in
/// `text_dim`, clear of the playing strip, so it never moves when the root
/// plays.
pub(super) fn root_bar(view: &GridView, place: GridPlace, root: usize, style: &Style) -> Shape {
    let controls = &style.canvas.controls;
    let drawn = view.cell_rect(place, 0, root).expand(-controls.cell_inset);
    let [width, height] = controls.root_bar;
    let bar = outside(view, root, drawn, Size::new(width, height), controls.root_bar_gap);
    let colour = style.surfaces.text_dim;
    Shape::new(bar, 0.0, colour, colour, 0.0)
}
