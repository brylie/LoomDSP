//! A step grid's bars layout (panel-widgets.md, Step grid, The bars
//! layout): one lane of levels as bars that rise from the floor of one sunk
//! well, each in a place of its own that never moves.
//!
//! A bar's height is its level in decibels, on a scale of [`BARS_DB`]. The
//! cells of such a grid hold that height, from 0 to 1, as their value, so a
//! drag, a drawn line, and a key work on what the player sees. The app turns
//! the slot's plain gain into a height and back with [`bar_height`] and
//! [`bar_gain`].

use super::{BLOCK_STEPS, GridData, GridPlace, GridView};
use crate::scene::GRID;
use kudelma_style::{DARK, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The decibels from the floor of the well, which is silence, to its top,
/// which is full level.
pub const BARS_DB: f32 = 60.0;

/// The height one decibel has on the scale: what an arrow moves a grabbed
/// bar by.
pub const BAR_STEP: f32 = 1.0 / BARS_DB;

/// Half of the least step a player can make, a tenth of a decibel. A height
/// nearer the floor than this is silence, so a rounded step down to the
/// floor never leaves a level nobody can see.
const NEAR_FLOOR: f32 = BAR_STEP / 20.0;

/// The height of a level that is over silence but under the scale, as only a
/// file holds: over 0, so it draws and never reads as silent.
const UNDER_SCALE: f32 = NEAR_FLOOR / 2.0;

/// The room between the well's edge and the bars, in canvas units.
const PAD: f32 = DARK.faces.levels.pad;

/// The height, from 0 to 1, of a bar whose level is the plain gain `gain`:
/// 0 for silence, and 1 for a gain of 1 or more.
pub fn bar_height(gain: f32) -> f32 {
    if gain.is_nan() || gain <= 0.0 {
        return 0.0;
    }
    (1.0 + 20.0 * gain.log10() / BARS_DB).clamp(UNDER_SCALE, 1.0)
}

/// The plain gain a bar of height `height` sets: silence at the floor, and
/// exactly 1 at the top.
pub fn bar_gain(height: f32) -> f32 {
    if height.is_nan() || height < NEAR_FLOOR {
        0.0
    } else if height >= 1.0 {
        1.0
    } else {
        10.0_f32.powf((height - 1.0) * BARS_DB / 20.0)
    }
}

/// A plain gain in words, "−14.0 dB", or "silent" for none, as the hover
/// text and a screen reader say it. A gain over full, which only a sounding
/// level has, says its plus sign.
pub fn bar_words(gain: f32) -> String {
    if gain.is_nan() || gain <= 0.0 {
        return "silent".to_owned();
    }
    let words = decibels(gain).replace('-', "\u{2212}");
    // Full is "0.0 dB", so a level that rounds to it has no sign.
    let plus = if gain > 1.0 && words != "0.0" { "+" } else { "" };
    format!("{plus}{words} dB")
}

/// The decibels of a plain gain on the bars' scale, for a slider: the
/// floor's for silence, and no more than full.
pub fn bar_decibels(gain: f32) -> f32 {
    if gain > 0.0 {
        ((200.0 * gain.log10()).round() / 10.0).clamp(-BARS_DB, 0.0)
    } else {
        -BARS_DB
    }
}

/// The height that `decibels` set: silence at the floor or under it, and
/// full over 0.
pub fn bar_height_at(decibels: f32) -> f32 {
    (1.0 + decibels / BARS_DB).clamp(0.0, 1.0)
}

/// What bar `step` of `data` says after its place: its level, and the level
/// it sounds at now where that differs, "−14.0 dB, sounds at −20.0 dB".
/// `sounding` is [`crate::PanelValues::grid_sounding`].
pub fn bar_says(data: &GridData, sounding: Option<&[f32]>, step: usize) -> String {
    let words = bar_words(data.gains.get(step).copied().unwrap_or(0.0));
    match sounding
        .and_then(|levels| levels.get(step))
        .map(|&level| bar_words(level))
    {
        Some(sounds) if sounds != words && sounds == bar_words(0.0) => format!("{words}, sounds silent"),
        Some(sounds) if sounds != words => format!("{words}, sounds at {sounds}"),
        _ => words,
    }
}

/// The decibels of a plain gain over silence with one decimal, and never
/// "-0.0".
fn decibels(gain: f32) -> String {
    let tenths = (200.0 * gain.log10()).round();
    format!("{:.1}", if tenths == 0.0 { 0.0 } else { tenths / 10.0 })
}

/// The text a bar's field opens with: its decibels, and the floor's for
/// silence.
pub fn bar_field_text(gain: f32) -> String {
    if gain <= 0.0 {
        format!("{:.1}", -BARS_DB)
    } else {
        decibels(gain)
    }
}

/// Why text typed on a bar is not a level.
pub const BAR_NOT_A_NUMBER: &str = "Type decibels from \u{2212}60 to 0.";

/// The height that decibels typed on a bar set: silence at the floor or
/// under it, and full over 0. A comma reads as a decimal point, either minus
/// sign as one, and "dB" after the number is allowed.
pub fn bar_field_value(text: &str) -> Result<f32, &'static str> {
    let text = text.trim().to_ascii_lowercase();
    let number = text.strip_suffix("db").unwrap_or(&text).trim_end();
    let typed: f32 = number
        .replace(',', ".")
        .replace('\u{2212}', "-")
        .parse()
        .map_err(|_| BAR_NOT_A_NUMBER)?;
    if !typed.is_finite() {
        return Err(BAR_NOT_A_NUMBER);
    }
    let tenths = (typed * 10.0).round() / 10.0;
    Ok(bar_height_at(tenths))
}

/// The height of the well of a bars grid of `height` grid units, in canvas
/// units.
fn well_height(height: u8) -> f32 {
    f32::from(height) * GRID
}

/// From the top of one block of the larger view to the top of the next: the
/// step numbers, the well, and the gap.
fn block_pitch(height: u8) -> f32 {
    GRID + well_height(height) + super::BLOCK_GAP
}

/// The size of the larger view of `blocks` blocks: each place as wide as a
/// step of the rows, so it is a target of 24 px or more at the view's least
/// zoom (WCAG 2.2, SC 2.5.8).
pub(super) fn larger_size(view: &GridView, height: u8) -> Size {
    Size::new(
        view.columns() as f32 * place_width(view, 0) + 2.0 * PAD,
        view.blocks() as f32 * block_pitch(height) - super::BLOCK_GAP,
    )
}

/// The width of one bar's place, on a tile whose well is `width` grid units
/// wide: an even share for each step the slot holds.
fn place_width(view: &GridView, width: u8) -> f32 {
    if view.larger {
        f32::from(super::CELL_UNITS) * GRID
    } else {
        (f32::from(width) * GRID - 2.0 * PAD) / f32::from(view.across.max(1))
    }
}

/// The well of block `block` of `view`, a grid whose top left corner is at
/// `origin` and whose well is `size` grid units.
pub(crate) fn well(view: &GridView, origin: Point, size: (u8, u8), block: usize) -> Rect {
    if !view.larger {
        return Rect::new(origin, Size::new(f32::from(size.0) * GRID, well_height(size.1)));
    }
    let last = view.columns() * block;
    let bars = usize::from(view.across).saturating_sub(last).min(view.columns());
    Rect::new(
        Point::new(origin.x, origin.y + block as f32 * block_pitch(size.1) + GRID),
        Size::new(bars as f32 * place_width(view, size.0) + 2.0 * PAD, well_height(size.1)),
    )
}

/// The place of bar `step`: its share of the well across, and all of the
/// well's height, so a press needs no aim up or down.
pub(super) fn place(view: &GridView, origin: Point, size: (u8, u8), step: usize) -> Rect {
    let (block, column) = view.in_block(step);
    let well = well(view, origin, size, block);
    let width = place_width(view, size.0);
    Rect::new(
        Point::new(well.x + PAD + column as f32 * width, well.y),
        Size::new(width, well.height),
    )
}

/// The bar whose place holds `point`, drawn or not.
pub(super) fn bar_at(view: &GridView, origin: Point, size: (u8, u8), point: Point) -> Option<usize> {
    (0..usize::from(view.across)).find(|&step| place(view, origin, size, step).contains(point))
}

/// The height the pointer's `y` stands for in a bar's place `place`: 1 at the
/// top of the bars' room and 0 at the floor, and clamped there.
pub(super) fn height_at(place: Rect, y: f32) -> f32 {
    let room = (place.height - 2.0 * PAD).max(f32::EPSILON);
    (1.0 - (y - place.y - PAD) / room).clamp(0.0, 1.0)
}

/// Where the top of a bar of height `height` is in its place `place`.
pub(crate) fn top_of(place: Rect, height: f32) -> f32 {
    place.y + PAD + (place.height - 2.0 * PAD) * (1.0 - height.clamp(0.0, 1.0))
}

/// The room of a bar in its place `place`: from the top of the scale to the
/// floor, with the gap beside it taken off both sides.
pub(crate) fn room(place: Rect, style: &Style) -> Rect {
    let width = place.width * (1.0 - style.faces.levels.gap);
    Rect::new(
        Point::new(place.x + (place.width - width) * 0.5, place.y + PAD),
        Size::new(width, place.height - 2.0 * PAD),
    )
}

/// Where the ring of the focused bar in `place` is: as high as the place, the
/// whole target of a press, and across inside it, clear of the bars beside
/// it, so it reads as round one bar.
pub(crate) fn focus_ring(place: Rect, style: &Style) -> Rect {
    let levels = &style.faces.levels;
    let inset = (levels.ring_clear - place.width * levels.gap * 0.5).max(0.0);
    Rect::new(
        Point::new(place.x + inset, place.y),
        Size::new((place.width - 2.0 * inset).max(0.0), place.height),
    )
}

/// The wells and the bars of `data`: each bar a dim body under a bright top
/// edge, which is its value, and a silent one the step grid's faint dot on
/// the floor. A place past the length draws nothing.
pub(super) fn shapes(view: &GridView, data: &GridData, at: GridPlace, size: (u8, u8), style: &Style) -> Vec<Shape> {
    let (levels, value) = (&style.faces.levels, style.roles.value);
    let plain = |rect: Rect, colour: Color| Shape::new(rect, 0.0, colour, colour, 0.0);
    let wells = if view.under_face { 0 } else { view.blocks() };
    let mut shapes: Vec<Shape> = (0..wells)
        .map(|block| {
            let well = well(view, at.origin, size, block);
            Shape::new(
                well,
                style.faces.well.radius,
                style.surfaces.face_well,
                Color::TRANSPARENT,
                0.0,
            )
            .sunk(style.canvas.controls.well_shade)
        })
        .collect();
    for (step, cell) in data.lanes.first().into_iter().flatten().enumerate() {
        let place = place(view, at.origin, size, step);
        let room = room(place, style);
        let floor = room.y + room.height;
        if cell.value <= 0.0 {
            let dot = style.canvas.controls.cell_dot;
            shapes.push(super::empty_dot(Point::new(room.center_x(), floor - dot * 0.5), style));
            continue;
        }
        // The top edge is always whole, so the quietest bar is a line.
        let top = top_of(place, cell.value).min(floor - levels.top);
        let edge = Rect::new(Point::new(room.x, top), Size::new(room.width, levels.top));
        let under = top + levels.top;
        if floor > under {
            let body = Rect::new(Point::new(room.x, under), Size::new(room.width, floor - under));
            shapes.push(plain(body, levels.body));
        }
        shapes.push(plain(edge, value));
    }
    shapes
}

// The larger view keeps the rows' blocks, so its numbers and its keys do too.
const _: () = assert!(BLOCK_STEPS == 16, "a block of bars is as wide as a block of steps");

#[cfg(test)]
mod tests;
