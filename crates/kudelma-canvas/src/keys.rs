//! Where the keys of a Keys widget lie, and which key a point is on
//! (panel-widgets.md, Keys). One octave, C to B: 7 white keys across the
//! widget, and 5 black keys over the joins between them. The keys take the
//! whole widget; the focus bar is on the tile just under it.

use kudelma_style::Style;
use kudelma_ui_core::{Point, Rect, Size};

/// How many keys a Keys widget has: one octave.
pub const KEYS: usize = 12;

/// A rectangle from its left, top, width, and height.
fn rect_at(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// How many white keys there are.
const WHITE_KEYS: usize = 7;

/// For each key in pitch order, where it is: `White(n)` is the n-th white
/// key from the left, and `Black(n)` the black key on the join to the left
/// of white key n.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The n-th white key from the left.
    White(usize),
    /// The black key on the join to the left of white key n.
    Black(usize),
}

/// Each key's place, C first.
const PLACES: [Place; KEYS] = [
    Place::White(0),
    Place::Black(1),
    Place::White(1),
    Place::Black(2),
    Place::White(2),
    Place::White(3),
    Place::Black(4),
    Place::White(4),
    Place::Black(5),
    Place::White(5),
    Place::Black(6),
    Place::White(6),
];

/// Where key `key` is, counted from C. Keys past B are B.
pub fn place(key: usize) -> Place {
    PLACES[key.min(KEYS - 1)]
}

/// True for a black key.
pub fn is_black(key: usize) -> bool {
    matches!(place(key), Place::Black(_))
}

/// One white key's share of the width, gap included.
fn white_pitch(rect: Rect) -> f32 {
    rect.width / WHITE_KEYS as f32
}

/// The rectangle key `key` is drawn in. A white key has the gap taken off
/// each side; a black key stands centred on its join, over the white keys.
pub fn key_rect(rect: Rect, key: usize, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let pitch = white_pitch(rect);
    let height = rect.height;
    match place(key) {
        Place::White(n) => rect_at(
            rect.x + n as f32 * pitch + controls.key_gap * 0.5,
            rect.y,
            pitch - controls.key_gap,
            height,
        ),
        Place::Black(n) => {
            let [width, tall] = controls.key_black;
            rect_at(rect.x + n as f32 * pitch - width * 0.5, rect.y, width, tall.min(height))
        }
    }
}

/// The key under `at`, or `None` off the keys. A black key is over the
/// white keys, so it is asked first.
pub fn key_at(rect: Rect, at: Point, style: &Style) -> Option<usize> {
    let inside = |r: Rect| at.x >= r.x && at.x < r.x + r.width && at.y >= r.y && at.y < r.y + r.height;
    let black = (0..KEYS).filter(|&key| is_black(key));
    let white = (0..KEYS).filter(|&key| !is_black(key));
    black.chain(white).find(|&key| {
        let r = key_rect(rect, key, style);
        // A white key's press reaches across its gaps, so no press between
        // two keys is lost.
        let r = if is_black(key) {
            r
        } else {
            rect_at(
                r.x - style.canvas.controls.key_gap * 0.5,
                r.y,
                white_pitch(rect),
                r.height,
            )
        };
        inside(r)
    })
}

/// The focus bar under key `key`, in the row under the keys.
pub fn bar_rect(rect: Rect, key: usize, style: &Style) -> Rect {
    let controls = &style.canvas.controls;
    let over = key_rect(rect, key, style);
    rect_at(
        over.x,
        rect.y + rect.height + controls.key_bar_gap,
        over.width,
        controls.key_bar,
    )
}

/// The next key from `key` in pitch order, one step `forward` or back,
/// stopping at the ends (panel-widgets.md, Keys: they do not wrap).
pub fn step(key: usize, forward: bool) -> usize {
    if forward {
        (key + 1).min(KEYS - 1)
    } else {
        key.saturating_sub(1)
    }
}

#[cfg(test)]
mod tests;
