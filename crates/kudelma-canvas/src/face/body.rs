//! The body form of the State space face: what rings, how far it swings now,
//! and where it is struck (module-faces.md, The body form). The app turns the
//! module's display values into a [`BodyPicture`]; this file only places and
//! draws it.

use super::{FaceLayout, FacePicture, FaceValue, HandlePlace};
use kudelma_style::{SignalRole, Style};
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size, Vector};

/// Pieces along a body: enough to look smooth at the largest face.
const PIECES: usize = 48;

/// Where a free bar's first mode stands still, as a share of its length from
/// each end: where its cords hold it.
const CORD: f32 = 0.2242;

/// `β L` of the first mode of a bar free at both ends, and its `σ`: the roots
/// in P. M. Morse, *Vibration and Sound*, 2nd ed., 1948.
const FREE: [f32; 2] = [4.730_041, 0.982_502_2];

/// `β L` of the first mode of a bar held at one end, and its `σ`, from the
/// same source.
const HELD: [f32; 2] = [1.875_104, 0.734_095_5];

/// What rings: its outline, and how it swings. Mirrors `kudelma_core::BodyShape`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BodyShape {
    /// A bar free at both ends, over two cords.
    #[default]
    Bar,
    /// A tube hung by its top.
    Tube,
    /// A bowl on its foot.
    Bowl,
    /// A tine held at one end.
    Tine,
    /// A string from its bridge, on the left, to its nut, over a body.
    String,
    /// A drum's round skin, seen from above.
    Skin {
        /// Whether wires lie under it.
        wires: bool,
    },
    /// A closed shell that a hand shakes, with beads in it.
    Shell {
        /// How many beads are drawn.
        beads: u8,
        /// How large it is, in percent of the largest: 55 to 100.
        size: u8,
    },
    /// The part of a string next to its bridge, with the bows that cross it.
    Bowed {
        /// How many bows cross it. None is a string that the hand plucks.
        bows: u8,
        /// How hard a bow presses, in percent of what the string bears.
        weight: u8,
        /// Whether a bow has ends, and turns there.
        turns: bool,
    },
    /// A string section's six strings, one above another, the chosen one
    /// drawn whole with the bows that cross it (bowed-string.md, Face).
    Section {
        /// The instruments' names, one a row, from the top.
        rows: &'static [&'static str],
        /// The row of the instrument in use.
        chosen: u8,
        /// How many bows cross it. None is a string that the hand plucks.
        bows: u8,
        /// How hard a bow presses, in percent of what the string bears.
        weight: u8,
        /// Whether a bow has ends, and turns there.
        turns: bool,
    },
    /// Two plates on a rod, seen from the side, which a foot opens and
    /// closes.
    Plates {
        /// The gap between them, in percent of the widest: 0 is closed.
        gap: u8,
    },
}

impl BodyShape {
    /// Whether a hand moves it, so that the overlay draws what moves even at
    /// rest.
    const fn is_moved(self) -> bool {
        matches!(self, Self::Shell { .. } | Self::Plates { .. })
    }
}

/// What a body face draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyPicture {
    /// What rings.
    pub shape: BodyShape,
    /// Where it is struck or bowed, as a share of it from its left end.
    pub place: f32,
    /// How much of the sound comes from the body behind a string, from 0 to 1.
    pub glow: f32,
    /// A bell's tones and its beat, which it draws in place of the body form's
    /// swing band (module-faces.md, The bells form); `None` for every other body.
    pub bells: Option<super::bells::BellsPicture>,
    /// The mallet's hardness, from 0, the softest, to 1, the hardest, which the
    /// ring round the handle shows; `None` on a module with no mallet.
    pub hardness: Option<f32>,
}

/// How a body moves now, and the words that move with it. The overlay draws the one
/// and the paint list has the other, so that neither builds the tile's picture again
/// (module-faces.md, The body form, Drawing).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BodyLive {
    /// How far it swings, from 0 at rest to 1 for the widest swing.
    pub swing: f32,
    /// How far the wires under a skin are thrown, from 0 at rest to 1.
    pub rattle: f32,
    /// Where the hand or the stick is, from 0 at the left to 1 at the right, or how
    /// much of a bow is used. `None` is the middle.
    pub moves: Option<f32>,
    /// The words at the top right: "Rings 0.7 s". Empty before the module has run.
    pub corner: String,
    /// On a bell whose Beats is modulated, how many times a second its slowest
    /// pair beats at the value it plays now, which the overlay draws dashed
    /// over the set beat line; `None` with nothing modulated, or where the two
    /// are one (module-faces.md, The bells form, The beat).
    pub played: Option<f32>,
    /// On a shaken shell whose Size is modulated, the size it plays now, in
    /// percent of the largest, which the overlay draws in place of the set
    /// one; `None` with nothing modulated. The handle stays at the set size.
    pub size: Option<u8>,
}

/// A shaken shell: half its width and height, its middle's height, and how far the
/// hand takes it to each side, as shares of the plot's. It stays below the corner
/// words.
const SHELL: [f32; 4] = [0.22, 0.34, 0.56, 0.22];

/// Where the hand's way lies under a shell, as a share of the plot's height.
const WAY: f32 = 0.98;

/// How high the beads heap up at rest, and how high the highest flies, as shares of
/// the shell's height.
const HEAP: [f32; 2] = [0.16, 0.84];

/// The share of a bowed string that the face draws, from its bridge, where the bow
/// goes; and how long a bow is, as a share of the plot's height. It stays below the
/// corner words at both its ends.
const BOWING: [f32; 2] = [0.34, 0.36];

/// How wide a bow is when it presses lightest and at 150%, as shares of the plot's
/// width.
const BOW_WIDE: [f32; 2] = [0.013, 0.031];

/// The bows of a section: how wide each is, how far apart they stand, and how near
/// the bridge the first may come, as shares of the plot's width.
const BOWS: [f32; 3] = [0.005, 0.01, 0.025];

/// Where the teeth of a bow that presses too hard stand, as shares of its length.
const TEETH: [f32; 5] = [0.1, 0.3, 0.5, 0.7, 0.9];

/// The mark that breaks off a string which goes on: where its two strokes stand
/// before the right end, how far they lean, and how far they reach up and down, as
/// shares of the plot's width and height.
const BREAK: [f32; 4] = [0.012, 0.03, 0.006, 0.07];

/// Steps across and up that spread the beads without a pattern: the parts after the
/// point of the golden ratio and of the root of 3.
const SCATTER: [f32; 2] = [0.618_034, 0.732_050_8];

/// One point along a body: where it rests, which way it swings, and its share
/// of the swing.
struct Station {
    at: Point,
    out: Vector,
    share: f32,
}

/// How far a free bar's first mode moves at `x` from 0 to 1, compared with its end.
fn free_bar(x: f32) -> f32 {
    let [root, sigma] = FREE;
    let at = root * x;
    0.5 * (at.cosh() + at.cos() - sigma * (at.sinh() + at.sin()))
}

/// How far the first mode of a bar held at 0 moves at `x`, compared with its free
/// end.
fn held_bar(x: f32) -> f32 {
    let [root, sigma] = HELD;
    let at = root * x;
    0.5 * (at.cosh() - at.cos() - sigma * (at.sinh() - at.sin()))
}

/// How far a string moves at `x` from its bridge. Under a bow, a corner runs round
/// it, and the line that the corner follows is a parabola. A pluck at `place` gives
/// it a corner there, which the string never passes.
fn drawn_string(x: f32, place: f32, bowed: bool) -> f32 {
    if bowed {
        4.0 * x * (1.0 - x)
    } else if x < place {
        x / place
    } else {
        (1.0 - x) / (1.0 - place)
    }
}

/// The points along `shape` in `plot`, left to right, for one struck at `place`.
fn stations(plot: Rect, shape: BodyShape, place: f32) -> Vec<Station> {
    (0..=PIECES)
        .map(|n| {
            let t = n as f32 / PIECES as f32;
            match shape {
                BodyShape::Bar | BodyShape::Tube | BodyShape::Tine | BodyShape::String | BodyShape::Bowed { .. } => {
                    Station {
                        at: Point::new(plot.x + t * plot.width, plot.y + plot.height * 0.5),
                        out: Vector::new(0.0, -1.0),
                        share: match shape {
                            BodyShape::Tine => held_bar(t).abs(),
                            // Still at both ends, and widest in the middle.
                            BodyShape::String => (std::f32::consts::PI * t).sin().abs(),
                            BodyShape::Bowed { bows, .. } => drawn_string(t * BOWING[0], place, bows > 0),
                            _ => free_bar(t).abs(),
                        },
                    }
                }
                // Half an ellipse, open at the top. Its rim swings the most,
                // and its foot stands still.
                BodyShape::Bowl => {
                    let angle = std::f32::consts::PI * (1.0 - t);
                    let (across, down) = (plot.width * 0.18, plot.height * 0.8);
                    let out = Vector::new(angle.cos() / across, angle.sin() / down);
                    let length = out.x.hypot(out.y).max(f32::EPSILON);
                    Station {
                        at: Point::new(
                            plot.x + plot.width * 0.5 + across * angle.cos(),
                            plot.y + plot.height * 0.1 + down * angle.sin(),
                        ),
                        out: Vector::new(out.x / length, out.y / length),
                        share: angle.cos().powi(2),
                    }
                }
                // Placed by its own file, as a circle.
                BodyShape::Skin { .. } => skin::station(plot, t),
                // It does not swing, and is one round box, drawn by itself;
                // the plates and a section are drawn by their own files.
                BodyShape::Shell { .. } | BodyShape::Plates { .. } | BodyShape::Section { .. } => Station {
                    at: Point::new(plot.x + t * plot.width, plot.y + plot.height * 0.5),
                    out: Vector::new(0.0, 0.0),
                    share: 0.0,
                },
            }
        })
        .collect()
}

/// The shell `size` percent of the largest, when the hand is at `place`, from 0
/// at the left to 1 at the right. It grows about its middle.
fn shell(plot: Rect, place: f32, size: u8) -> Rect {
    let [across, down, y, way] = SHELL;
    let scale = f32::from(size.clamp(1, 100)) / 100.0;
    let (across, down) = (across * scale, down * scale);
    let x = 0.5 + way * (2.0 * place.clamp(0.0, 1.0) - 1.0);
    Rect::new(
        Point::new(plot.x + plot.width * (x - across), plot.y + plot.height * (y - down)),
        Size::new(plot.width * 2.0 * across, plot.height * 2.0 * down),
    )
}

/// `station`'s place when it swings out by `by` px.
fn moved(station: &Station, by: f32) -> Point {
    Point::new(station.at.x + station.out.x * by, station.at.y + station.out.y * by)
}

/// The widest swing in px: up to the plot's edge for a straight body, and
/// less for a bowl, whose sides swing towards each other.
fn widest(plot: Rect, shape: BodyShape) -> f32 {
    match shape {
        BodyShape::Bar | BodyShape::Tube | BodyShape::Tine | BodyShape::String => plot.height * 0.45,
        // It is widest at the right, so it stays below the corner words.
        BodyShape::Bowed { .. } => plot.height * 0.36,
        BodyShape::Bowl => plot.height * 0.3,
        // The ring reaches the rim, which the skin's own drawing scales.
        BodyShape::Skin { .. } => skin::circle(plot).1,
        // The beads' own drawing scales them.
        BodyShape::Shell { .. } => 0.0,
        BodyShape::Plates { .. } => plot.height * plates::REACH,
        // A section's own drawing scales its swing to its row.
        BodyShape::Section { .. } => 0.0,
    }
}

/// The body behind a string, in `plot`: round, from the bridge to a little past
/// the middle of the string, as a guitar's is.
fn sounding_body(plot: Rect) -> Rect {
    Rect::new(
        Point::new(plot.x, plot.y + plot.height * 0.1),
        Size::new(plot.width * 0.55, plot.height * 0.8),
    )
}

/// The body behind a string, which glows with its share of the sound.
fn behind(plot: Rect, picture: &BodyPicture, style: &Style) -> Shape {
    let rect = sounding_body(plot);
    Shape::new(
        rect,
        rect.height * 0.5,
        style.body_glow(picture.glow),
        style.surfaces.text_dim,
        style.faces.body.edge,
    )
}

/// The shapes of a body at rest, and where it is held. `full` is false at the
/// reduced zoom step, where the holds are left out (module-faces.md, The body
/// form, Reduced zoom).
pub(crate) fn build(layout: &FaceLayout, picture: &BodyPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    if let Some(bells) = &picture.bells {
        super::bells::build(layout, bells, full, style, shapes);
        return;
    }
    if let BodyShape::Section { .. } = picture.shape {
        section::build(layout, picture, full, style, shapes);
        return;
    }
    if picture.shape == BodyShape::String {
        shapes.push(behind(layout.plot, picture, style));
    }
    rings(layout, picture, full, style, shapes);
}

/// What rings, and where it is held: the part that the overlay draws again over
/// a swing.
fn rings(layout: &FaceLayout, picture: &BodyPicture, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let plot = layout.plot;
    let body = &style.faces.body;
    let dim = style.surfaces.text_dim;
    // The plates move with the foot, so the overlay draws them. Here is
    // their rod.
    if let BodyShape::Plates { .. } = picture.shape {
        shapes.push(plates::rod(plot, style));
        return;
    }
    // The shell itself moves, so the overlay draws it. Here is its way.
    if let BodyShape::Shell { .. } = picture.shape {
        let [across, .., way] = SHELL;
        let end = way + across;
        let at = |x: f32| Point::new(plot.x + plot.width * x, plot.y + plot.height * WAY);
        if full {
            shapes.push(super::chain::segment(at(0.5 - end), at(0.5 + end), body.edge, dim));
        }
        return;
    }
    // A plucked string bends, so the overlay draws its line, at rest too.
    if picture.shape != BodyShape::String {
        for pair in stations(plot, picture.shape, picture.place).windows(2) {
            shapes.push(super::chain::segment(
                pair[0].at,
                pair[1].at,
                body.line,
                style.surfaces.text,
            ));
        }
    }
    if !full {
        return;
    }
    let y = plot.y + plot.height * 0.5;
    let at = |x: f32| Point::new(plot.x + x * plot.width, y);
    let dot = |at: Point| {
        super::chain::dot(
            at,
            body.hold,
            style.surfaces.face_well,
            style.surfaces.text_dim,
            body.edge,
        )
    };
    let block = |x: f32| {
        Shape::new(
            Rect::new(
                Point::new(at(x).x - body.hold, y - body.hold * 2.0),
                Size::new(body.hold * 2.0, body.hold * 4.0),
            ),
            body.edge,
            style.surfaces.text_dim,
            Color::TRANSPARENT,
            0.0,
        )
    };
    match picture.shape {
        // Over its two cords.
        BodyShape::Bar => shapes.extend([CORD, 1.0 - CORD].map(|x| dot(at(x)))),
        // Hung by a cord near its top.
        BodyShape::Tube => shapes.push(dot(at(CORD * 0.5))),
        // Held in its bridge at one end.
        BodyShape::Tine => shapes.push(block(0.0)),
        // Tied to its bridge and its nut.
        BodyShape::String => shapes.extend([0.0, 1.0].map(block)),
        // Tied to its bridge, and broken off before its nut.
        BodyShape::Bowed { .. } => {
            let [near, far, lean, reach] = BREAK;
            shapes.push(block(0.0));
            shapes.extend([near, far].map(|from_end| {
                let end = |side: f32| Point::new(at(1.0 - from_end + side * lean).x, y - side * reach * plot.height);
                super::chain::segment(end(-1.0), end(1.0), body.edge, dim)
            }));
        }
        // It stands on its foot.
        BodyShape::Bowl => {}
        BodyShape::Skin { wires } => {
            if wires {
                shapes.extend(skin::wire_lines(plot, body.edge, style.surfaces.text_dim));
            }
        }
        // Drawn above, or by their own files.
        BodyShape::Shell { .. } | BodyShape::Plates { .. } | BodyShape::Section { .. } => {}
    }
    // Over the holds and the wires.
    shapes.extend(mallet(layout, picture, style));
}

/// The beads of a shell at `shell`: heaped on its floor at rest, and each as high as
/// its own share of the swing when they fly.
fn beads(shell: Rect, count: u8, swing: f32, radius: f32) -> impl Iterator<Item = Point> {
    let inside = shell.height * 0.5 - radius * 2.0;
    let half = shell.width * 0.5 - radius * 2.0;
    let middle = Point::new(shell.x + shell.width * 0.5, shell.y + shell.height * 0.5);
    (0..count).map(move |n| {
        let [x, y] = SCATTER.map(|step| (f32::from(n + 1) * step).fract());
        let [heap, flies] = HEAP;
        let across = (2.0 * x - 1.0) * half;
        // The floor and the roof bend up and down to meet at the round ends.
        let past = (across.abs() - (half - inside).max(0.0)).max(0.0);
        let room = (inside * inside - past * past).max(0.0).sqrt();
        let height = y * (heap + flies * swing);
        Point::new(middle.x + across, middle.y + room * (1.0 - 2.0 * height))
    })
}

/// The overlay's shapes of what a hand moves: the shell with its beads.
fn moved_marks(plot: Rect, shape: BodyShape, live: &BodyLive, style: &Style) -> Vec<Shape> {
    let BodyShape::Shell { beads: count, size } = shape else {
        return Vec::new();
    };
    let body = &style.faces.body;
    let swing = if live.swing.is_finite() {
        live.swing.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let at = shell(plot, live.moves.unwrap_or(0.5), live.size.unwrap_or(size));
    let mut shapes = vec![Shape::new(
        at,
        at.height * 0.5,
        style.surfaces.face_well,
        style.surfaces.text,
        body.line,
    )];
    // Still beads make no sound, so they are not in its colour.
    let color = if swing > 0.0 {
        style.signal(SignalRole::Audio)
    } else {
        style.surfaces.text_dim
    };
    shapes.extend(
        beads(at, count, swing, body.bead)
            .map(|bead| super::chain::dot(bead, body.bead, color, Color::TRANSPARENT, 0.0)),
    );
    shapes
}

/// The bows over a bowed string, `used` of their length used, and filled while it
/// `sounds`. One bow is as wide as it presses, and grows teeth past what the string
/// bears. A section's are thin, side by side round the place.
fn bow_marks(plot: Rect, picture: &BodyPicture, used: f32, sounds: bool, style: &Style) -> Vec<Shape> {
    // A section's chosen string is drawn whole, in its own row.
    let (bows, weight, turns, shown) = match picture.shape {
        BodyShape::Bowed { bows, weight, turns } => (bows, weight, turns, BOWING[0]),
        BodyShape::Section {
            bows, weight, turns, ..
        } => (bows, weight, turns, 1.0),
        _ => return Vec::new(),
    };
    let body = &style.faces.body;
    let text = style.surfaces.text;
    let long = BOWING[1];
    let x = picture.place / shown;
    let y = plot.y + plot.height * 0.5;
    // The string touches the bow at its start when none of it is used, so it slides
    // up as it is drawn, and back down on the way back. An endless one fills the face.
    let (top, height) = if turns {
        let height = long * plot.height;
        (y - used.clamp(0.0, 1.0) * height, height)
    } else {
        (plot.y, plot.height)
    };
    let bar = |x: f32, width: f32, fill: Color, edge: f32| {
        let width = width * plot.width;
        Shape::new(
            Rect::new(
                Point::new(plot.x + x * plot.width - width * 0.5, top),
                Size::new(width, height),
            ),
            width * 0.5,
            fill,
            text,
            edge,
        )
    };
    if bows == 1 {
        let [light, heavy] = BOW_WIDE;
        let width = light + (heavy - light) * f32::from(weight) / 150.0;
        let fill = if sounds { text } else { style.surfaces.face_well };
        let mut shapes = vec![bar(x, width, fill, body.edge)];
        if weight > 100 {
            let half = width * plot.width * 0.5;
            let middle = plot.x + x * plot.width;
            shapes.extend(TEETH.iter().flat_map(|share| {
                let y = top + share * height;
                [-1.0, 1.0].map(|side: f32| {
                    let at = |out: f32| Point::new(middle + side * (half + out), y);
                    super::chain::segment(at(0.0), at(body.hold), body.edge, text)
                })
            }));
        }
        return shapes;
    }
    let [width, apart, nearest] = BOWS;
    let color = if sounds { text } else { style.surfaces.text_dim };
    let first = (x - apart * 0.5 * f32::from(bows.saturating_sub(1))).max(nearest);
    (0..bows)
        .map(|n| bar(first + apart * f32::from(n), width, color, 0.0))
        .collect()
}

/// The overlay's shapes while the body swings, bottom to top: the band with its
/// edges, and then the body, its holds, and its handle again, so that the band
/// lies behind them. Nothing at rest, but for what a hand moves. The edges are left out at the reduced
/// zoom step.
pub(crate) fn marks(layout: &FaceLayout, value: &FaceValue, live: &BodyLive, full: bool, style: &Style) -> Vec<Shape> {
    let FacePicture::Body(picture) = &value.picture else {
        return Vec::new();
    };
    if let Some(bells) = &picture.bells {
        let mut shapes = super::bells::stems(layout, bells, live.swing, style);
        if let Some(played) = live.played {
            shapes.extend(super::bells::played_line(layout, played, style));
        }
        return shapes;
    }
    if picture.shape.is_moved() {
        let mut shapes = match picture.shape {
            BodyShape::Plates { gap } => plates::marks(layout.plot, gap, live, full, style),
            _ => moved_marks(layout.plot, picture.shape, live, style),
        };
        // The shell is filled, so its handle is drawn again over it, and a
        // player can take hold of Size while it plays.
        if full {
            shapes.extend(super::handle_marks(layout, value, style));
        }
        return shapes;
    }
    if let BodyShape::Section { .. } = picture.shape {
        return section::marks(layout, value, picture, live, full, style);
    }
    let reach = widest(layout.plot, picture.shape) * live.swing.clamp(0.0, 1.0);
    // A swing thinner than the body's line is hidden by it.
    let hidden = reach.is_nan() || reach < style.faces.body.line * 0.5;
    if let BodyShape::Bowed { bows: 1.., .. } = picture.shape {
        // The bow shows at rest too, as there is always one in the hand.
        let mut shapes = if hidden {
            Vec::new()
        } else {
            swung(layout, picture, reach, full, style)
        };
        let used = live.moves.unwrap_or(0.5);
        shapes.extend(bow_marks(layout.plot, picture, used, !hidden, style));
        if full {
            shapes.extend(super::handle_marks(layout, value, style));
        }
        return shapes;
    }
    if picture.shape == BodyShape::String {
        let mut shapes = plucked_line(layout.plot, picture.place, if hidden { 0.0 } else { reach }, style);
        if full {
            shapes.extend(super::handle_marks(layout, value, style));
        }
        return shapes;
    }
    if hidden {
        return Vec::new();
    }
    if let BodyShape::Skin { .. } = picture.shape {
        let body = &style.faces.body;
        let stations = stations(layout.plot, picture.shape, picture.place);
        // With no handle, the rings spread from the middle.
        let middle = handle_place(picture.shape, 0.5, true);
        let struck = layout.handle_centre(value.handles.first().copied().unwrap_or(middle));
        let mut shapes = skin::marks(layout.plot, &stations, struck, live, full, style);
        for pair in stations.windows(2) {
            shapes.push(super::chain::segment(
                pair[0].at,
                pair[1].at,
                body.line,
                style.surfaces.text,
            ));
        }
        if full {
            shapes.extend(super::handle_marks(layout, value, style));
        }
        return shapes;
    }
    let mut shapes = swung(layout, picture, reach, full, style);
    if full {
        shapes.extend(super::handle_marks(layout, value, style));
    }
    shapes
}

/// The band that a body swings in, `reach` px at its widest, with the body over it.
fn swung(layout: &FaceLayout, picture: &BodyPicture, reach: f32, full: bool, style: &Style) -> Vec<Shape> {
    let mut shapes = Vec::new();
    band(
        &stations(layout.plot, picture.shape, picture.place),
        reach,
        full,
        style,
        &mut shapes,
    );
    rings(layout, picture, full, style, &mut shapes);
    shapes
}

/// The band round `stations`, `reach` px at its widest, and with `full` its
/// edges in the audio role.
fn band(stations: &[Station], reach: f32, full: bool, style: &Style, shapes: &mut Vec<Shape>) {
    let body = &style.faces.body;
    for pair in stations.windows(2) {
        // A rib across the band, as wide as the step to the next one, so the
        // ribs make one area.
        let step = pair[1].at - pair[0].at;
        let by = reach * (pair[0].share + pair[1].share) * 0.5;
        if step.y == 0.0 {
            // A straight body's ribs stand upright, so they can be square.
            let corner = moved(&pair[0], by);
            shapes.push(Shape::new(
                Rect::new(corner, Size::new(step.x, 2.0 * by)),
                0.0,
                body.band,
                Color::TRANSPARENT,
                0.0,
            ));
            continue;
        }
        // A slanted rib has round ends, which reach half its width past it.
        let width = step.x.hypot(step.y) + body.edge;
        let by = by - width * 0.5;
        if by > 0.0 {
            shapes.push(super::chain::segment(
                moved(&pair[0], -by),
                moved(&pair[0], by),
                width,
                body.band,
            ));
        }
    }
    if full {
        for side in [-1.0, 1.0] {
            for pair in stations.windows(2) {
                let [from, to] = [&pair[0], &pair[1]].map(|at| moved(at, side * reach * at.share));
                shapes.push(super::chain::segment(
                    from,
                    to,
                    body.edge,
                    style.signal(SignalRole::Audio),
                ));
            }
        }
    }
}

/// A plucked string's line, from its bridge to its nut, bent `depth` px up
/// at `place`, where it is plucked: straight at rest, deepest just after the
/// pluck (module-faces.md, The body form, A plucked string).
fn plucked_line(plot: Rect, place: f32, depth: f32, style: &Style) -> Vec<Shape> {
    let y = plot.y + plot.height * 0.5;
    let at = |x: f32, lift: f32| Point::new(plot.x + plot.width * x, y - depth * lift);
    // Two straight pieces, which meet at the corner, as `drawn_string` says.
    let corner = at(place.clamp(0.0, 1.0), 1.0);
    [at(0.0, 0.0), at(1.0, 0.0)]
        .into_iter()
        .map(|end| super::chain::segment(end, corner, style.faces.body.line, style.surfaces.text))
        .collect()
}

/// The mallet's ring round the handle, for the picture's Hardness; none on
/// a module with no mallet (module-faces.md, The body form, The mallet).
fn mallet(layout: &FaceLayout, picture: &BodyPicture, style: &Style) -> Option<Shape> {
    let hardness = picture.hardness?;
    let struck = layout.handle_centre(handle_place(picture.shape, picture.place, true));
    // It keeps clear of the handle and its gap, so it never hides under it.
    let clear = style.faces.handle.size * 0.5 + style.faces.handle.gap;
    let radius = super::mallet::radius(layout.plot.height, hardness, clear);
    Some(super::mallet::ring(struck, radius, hardness, style))
}

/// The handle at `share` of `shape`, from its left end at 0 to its right end at
/// 1.
pub fn handle_place(shape: BodyShape, share: f32, shown: bool) -> HandlePlace {
    let share = share.clamp(0.0, 1.0);
    let (x, y) = match shape {
        BodyShape::Bar | BodyShape::Tube | BodyShape::Bowl | BodyShape::Tine | BodyShape::String => (share, 0.5),
        // The shell's right edge with the hand in the middle, at the shell's
        // middle height: `share` is its size, as a share of the largest.
        BodyShape::Shell { .. } => (0.5 + SHELL[0] * share, 1.0 - SHELL[2]),
        // The top plate's right rim: `share` is the foot, 0 up and open.
        BodyShape::Plates { .. } => (plates::RIM, plates::rim_height(share)),
        BodyShape::Section { chosen, .. } => section::handle_place(chosen, share),
        BodyShape::Bowed { .. } => ((share / BOWING[0]).min(1.0), 0.5),
        // Across its width from the left rim: the layout places it on the
        // circle.
        BodyShape::Skin { .. } => (share, 0.5),
    };
    HandlePlace {
        x,
        y,
        shown,
        lifted: None,
    }
}

/// Where the corner words go: they end at the plot's top right.
pub fn corner(layout: &FaceLayout) -> Point {
    Point::new(layout.plot.x + layout.plot.width, layout.plot.y)
}

mod plates;
pub(crate) mod section;
mod skin;

pub(crate) use skin::{handle_centre, handle_span};

#[cfg(test)]
mod tests;
