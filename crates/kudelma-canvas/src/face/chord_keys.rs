//! A chord keyboard: whole octaves of keys with a chord's notes lit and R
//! above the root (module-faces.md, The chord keyboard). Chord draws it.
//! The app works out the width and the first octave; this file only places
//! and colours the keys.

use super::FaceLayout;
use super::chain::Side;
use crate::keys::{self, KEYS, Place};
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The mark above the root's key.
pub(crate) const ROOT_MARK: &str = "R";

/// Where R stands: over the root's key, or at an end of the keyboard with
/// an arrow pointing out, when the root is past that end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootMark {
    /// Over this key, counted from the first C.
    On(usize),
    /// Under the first key: R at the left end, its arrow pointing left.
    Below,
    /// Past the last key: R at the right end, its arrow pointing right.
    Above,
}

/// What a chord keyboard draws. Keys are counted from the face's first C,
/// 12 to an octave, and the keyboard ends on a C: an `octaves`-wide
/// keyboard has 12 × `octaves` + 1 keys.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ChordKeysPicture {
    /// How many octaves wide it is, 2 to 6.
    pub octaves: u8,
    /// Its first C, in semitones from middle C: for the C labels, and for
    /// the app, which keeps the keyboard where it is until a note leaves.
    pub first: i32,
    /// The keys that hold a note of the chord.
    pub lit: Vec<usize>,
    /// Where R stands, or `None` with no chord.
    pub root: Option<RootMark>,
    /// The name of each C, "C3" first and the closing C last, for the row
    /// under the keys.
    pub c_names: Vec<String>,
}

/// The keys a keyboard `octaves` wide has: whole octaves and the closing C.
pub const fn key_count(octaves: u8) -> usize {
    octaves as usize * KEYS + 1
}

/// The names of the Cs of a keyboard `octaves` wide whose first C is
/// `first` semitones from middle C, the closing C included: "C3", "C4",
/// with the octave. The octave under C0 is written with a true minus,
/// U+2212: "C\u{2212}1".
pub fn c_names(first: i32, octaves: u8) -> Vec<String> {
    (0..=i32::from(octaves))
        .map(|octave| {
            // Wide enough for any `first`, so no octave overflows.
            let number = (i64::from(first) + i64::from(octave) * 12).div_euclid(12) + 4;
            if number < 0 {
                format!("C\u{2212}{}", -number)
            } else {
                format!("C{number}")
            }
        })
        .collect()
}

/// The face's three rows from the top of its well, inside the well's
/// padding: R's row, the keys, and the C names' row, as (top of R's row,
/// a text row's height, foot of the names' row). The face has no handles,
/// so it needs no room for them above and under.
fn rows(layout: &FaceLayout, style: &Style) -> (f32, f32, f32) {
    let padding = style.faces.well.padding;
    let top = layout.area.y + padding;
    let foot = (layout.area.y + layout.area.height - padding).max(top);
    let row = style.faces.readout_row.min((foot - top) * 0.5);
    (top, row, foot)
}

/// The keys' area: the well less R's row at its top and the C names' row
/// at its foot, since text on the grey keys would be under 4.5:1. It is
/// as wide as the plot.
pub fn keys_area(layout: &FaceLayout, style: &Style) -> Rect {
    let plot = layout.plot;
    let (top, row, foot) = rows(layout, style);
    Rect::new(
        Point::new(plot.x, top + row),
        Size::new(plot.width, (foot - top - 2.0 * row).max(0.0)),
    )
}

/// The rectangle key `key` is drawn in, in `area`, on a keyboard
/// `octaves` wide with its closing C. The white keys share the width
/// evenly, with the Keys widget's gap between them; a black key stands on
/// its join and scales with the white keys' pitch, since six octaves leave
/// no room for the widget's fixed black key.
pub fn key_rect(area: Rect, octaves: u8, key: usize, style: &Style) -> Rect {
    let whites = usize::from(octaves.max(1)) * 7 + 1;
    let pitch = area.width / whites as f32;
    let key = key.min(key_count(octaves.max(1)) - 1);
    let base = key / KEYS * 7;
    match keys::place(key % KEYS) {
        Place::White(n) => {
            let gap = style.canvas.controls.key_gap;
            Rect::new(
                Point::new(area.x + (base + n) as f32 * pitch + gap * 0.5, area.y),
                Size::new((pitch - gap).max(0.0), area.height),
            )
        }
        Place::Black(n) => {
            let shares = &style.faces.keys;
            let wide = pitch * shares.chord_black_width;
            Rect::new(
                Point::new(area.x + (base + n) as f32 * pitch - wide * 0.5, area.y),
                Size::new(wide, area.height * shares.chord_black_height),
            )
        }
    }
}

/// Where R's arrow points from, at an end of the keys, and which way: the
/// arrow's tip at the keys' end, in the middle of R's row.
fn arrow(layout: &FaceLayout, style: &Style, mark: RootMark) -> Option<(Point, f32)> {
    let area = keys_area(layout, style);
    let (top, row, _) = rows(layout, style);
    let middle = top + row * 0.5;
    match mark {
        RootMark::On(_) => None,
        RootMark::Below => Some((Point::new(area.x, middle), -1.0)),
        RootMark::Above => Some((Point::new(area.x + area.width, middle), 1.0)),
    }
}

/// The keys, white first so the black keys stand over them, each lit in
/// pitch orange when it holds a note, and R's arrow when R is past an end.
pub(crate) fn build(layout: &FaceLayout, picture: &ChordKeysPicture, style: &Style, shapes: &mut Vec<Shape>) {
    let area = keys_area(layout, style);
    let count = key_count(picture.octaves.max(1));
    let lit = style.signal(SignalRole::Pitch);
    let (white, black): (Vec<usize>, Vec<usize>) = (0..count).partition(|&key| !keys::is_black(key % KEYS));
    for key in white.into_iter().chain(black) {
        let colour = if picture.lit.contains(&key) {
            lit
        } else if keys::is_black(key % KEYS) {
            style.surfaces.slot
        } else {
            style.faces.keys.chord_white
        };
        let rect = key_rect(area, picture.octaves, key, style);
        shapes.push(Shape::new(rect, 0.0, colour, Color::TRANSPARENT, 0.0));
    }
    if let Some((tip, direction)) = picture.root.and_then(|mark| arrow(layout, style, mark)) {
        super::number_line::head(tip, direction, style.surfaces.text, shapes);
    }
}

/// Where a chord keyboard's words go: R centred over the root's key, in the
/// row above the keys, or beside its arrow at an end; and each C's name
/// centred under its key, in the row under them. The first C's name
/// starts at the keys' left end and the closing C's ends at their right
/// end, so neither leaves the well.
pub fn labels<'a>(layout: &FaceLayout, style: &Style, picture: &'a ChordKeysPicture) -> Vec<(&'a str, Point, Side)> {
    let area = keys_area(layout, style);
    let (top, row, foot) = rows(layout, style);
    // A word is drawn centred on its point's height, so each sits in the
    // middle of its row.
    let (above, under) = (top + row * 0.5, foot - row * 0.5);
    // R stands clear of its arrow: the arrow's length and as much again.
    let clear = style.faces.line.arrow_head * 2.0;
    let mut out = Vec::new();
    match picture.root {
        Some(RootMark::On(key)) => {
            let rect = key_rect(area, picture.octaves, key, style);
            out.push((ROOT_MARK, Point::new(rect.x + rect.width * 0.5, above), Side::Centre));
        }
        Some(RootMark::Below) => out.push((ROOT_MARK, Point::new(area.x + clear, above), Side::Start)),
        Some(RootMark::Above) => out.push((ROOT_MARK, Point::new(area.x + area.width - clear, above), Side::End)),
        None => {}
    }
    let last = picture.c_names.len().saturating_sub(1);
    for (octave, name) in picture.c_names.iter().enumerate() {
        let rect = key_rect(area, picture.octaves, octave * KEYS, style);
        let (x, side) = if octave == 0 {
            (area.x, Side::Start)
        } else if octave == last {
            (area.x + area.width, Side::End)
        } else {
            (rect.x + rect.width * 0.5, Side::Centre)
        };
        out.push((name.as_str(), Point::new(x, under), side));
    }
    out
}

#[cfg(test)]
mod tests;
