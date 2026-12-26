//! The voice cells: a cell for each voice a module sees, with its number
//! (module-faces.md, The voice cells). The empty cells are the still
//! picture; which are held, the ring on a new note, the bars, and the words
//! are live, drawn by the overlay and the paint list, so a note builds no
//! tile again.

use super::FaceLayout;
use crate::controls::slot;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The most voices a face shows: as many as a bundle carries.
pub const MAX_VOICE_CELLS: usize = 16;

/// The voices in one row while they fit in two rows of these, and the
/// voices in one row past that.
const WIDE_ROW: usize = 4;
const TIGHT_ROW: usize = 8;

/// The still picture: how many voices there are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct VoicesPicture {
    /// The voices, each with a cell, at most [`MAX_VOICE_CELLS`].
    pub count: usize,
}

impl VoicesPicture {
    /// How many cells one row holds. A lone voice has the whole row.
    fn row(&self) -> usize {
        if self.count == 1 {
            1
        } else if self.count <= 2 * WIDE_ROW {
            WIDE_ROW
        } else {
            TIGHT_ROW
        }
    }

    /// True where a cell has room for its number alone, in its middle.
    fn tight(&self) -> bool {
        self.row() == TIGHT_ROW
    }
}

/// What one voice does now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VoiceState {
    /// It has had no note yet.
    #[default]
    Unused,
    /// Its note was let go, and may still ring.
    Released,
    /// Its note is held.
    Held,
}

/// One voice's live marks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VoiceMark {
    /// What it does.
    pub state: VoiceState,
    /// True for a moment after a note starts.
    pub new: bool,
    /// Whether it goes to the module's output.
    pub carried: bool,
}

/// What the cells show now, which the overlay and the paint list draw.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoicesLive {
    /// Each voice's marks, first to last.
    pub voices: [VoiceMark; MAX_VOICE_CELLS],
    /// The words at the bottom right, such as "Out: voice 4".
    pub words: String,
}

/// Each voice's cell in `layout`'s plot, in reading order: a lone voice's
/// over the whole width, four across for up to eight voices, and eight
/// across past that. Two rows fit at every
/// count, so a wider cable never resizes the tile.
pub fn cells(layout: &FaceLayout, picture: &VoicesPicture, style: &Style) -> Vec<Rect> {
    let look = &style.faces.voices;
    let row = picture.row();
    let plot = layout.plot;
    let width = ((plot.width - (row - 1) as f32 * look.gap) / row as f32).max(0.0);
    (0..picture.count.min(MAX_VOICE_CELLS))
        .map(|voice| {
            let x = plot.x + (voice % row) as f32 * (width + look.gap);
            let y = plot.y + (voice / row) as f32 * (look.cell + look.row_gap);
            Rect::new(Point::new(x, y), Size::new(width, look.cell))
        })
        .collect()
}

/// The corner radius of a cell: a slot's.
fn radius(style: &Style) -> f32 {
    style.canvas.controls.track_radius
}

/// The still picture: every voice's cell as a sunk, unused slot.
pub(crate) fn build(layout: &FaceLayout, picture: &VoicesPicture, style: &Style, shapes: &mut Vec<Shape>) {
    let r = radius(style);
    shapes.extend(
        cells(layout, picture, style)
            .into_iter()
            .map(|cell| slot(cell, r, style)),
    );
}

/// The live marks: a held voice's cell filled, a released one's outlined on
/// the well, the bar under each voice that goes to the output, and the ring
/// round a new note, on top.
pub(crate) fn marks(layout: &FaceLayout, picture: &VoicesPicture, live: &VoicesLive, style: &Style) -> Vec<Shape> {
    let look = &style.faces.voices;
    let r = radius(style);
    let gate = style.roles.gate;
    let mut shapes = Vec::new();
    let mut rings = Vec::new();
    for (cell, voice) in cells(layout, picture, style).into_iter().zip(live.voices) {
        match voice.state {
            VoiceState::Unused => {}
            VoiceState::Released => shapes.push(Shape::new(cell, r, style.surfaces.face_well, gate, look.edge)),
            VoiceState::Held => shapes.push(Shape::new(cell, r, gate, Color::TRANSPARENT, 0.0)),
        }
        if voice.carried {
            let bar = Rect::new(
                Point::new(cell.x, cell.y + cell.height + look.bar_gap),
                Size::new(cell.width, look.bar),
            );
            shapes.push(Shape::new(
                bar,
                look.bar * 0.5,
                style.surfaces.text,
                Color::TRANSPARENT,
                0.0,
            ));
        }
        if voice.new {
            let out = look.ring;
            let round = Rect::new(
                Point::new(cell.x - out, cell.y - out),
                Size::new(cell.width + 2.0 * out, cell.height + 2.0 * out),
            );
            rings.push(Shape::new(
                round,
                r + out,
                Color::TRANSPARENT,
                style.faces.now,
                look.ring,
            ));
        }
    }
    shapes.append(&mut rings);
    shapes
}

/// Each voice's number, with its place, whether it is centred there, and
/// its colour by what the voice does, so a held cell has a cue besides its
/// colour.
pub fn numbers(
    layout: &FaceLayout,
    picture: &VoicesPicture,
    live: Option<&VoicesLive>,
    style: &Style,
) -> Vec<(String, Point, bool, Color)> {
    let centred = picture.tight();
    cells(layout, picture, style)
        .into_iter()
        .enumerate()
        .map(|(voice, cell)| {
            let state = live.map_or(VoiceState::Unused, |live| live.voices[voice].state);
            let colour = match state {
                VoiceState::Unused => style.surfaces.text_dim,
                VoiceState::Released => style.surfaces.text,
                VoiceState::Held => style.faces.voices.text,
            };
            let at = if centred {
                cell.center()
            } else {
                Point::new(cell.x + style.faces.voices.pad, cell.center_y())
            };
            ((voice + 1).to_string(), at, centred, colour)
        })
        .collect()
}

#[cfg(test)]
mod tests;
