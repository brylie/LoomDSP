//! A hi-hat's two plates, seen from the side, on the rod that holds them
//! (module-faces.md, The body form, Two plates).
//!
//! The bottom plate stays. The top one hangs over it by the gap the foot
//! leaves: a third of the plot's height fully open, and none when closed, where
//! their rims touch. Each is one line from rim to rim, rising to the cup at its
//! middle, the top one up and the bottom one down, so closed they make a lens.

use super::{BodyLive, Station, band};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Point, Rect, Vector};

/// Half a plate's width, as a share of the plot's: its rims stand this far to
/// each side of the rod.
const HALF: f32 = 0.3;

/// Where the right rim stands across the plot, as a share of its width: the
/// handle is there.
pub(super) const RIM: f32 = 0.5 + HALF;

/// The bottom plate's rims, down from the plot's top, as a share of its
/// height.
const LOW: f32 = 0.86;

/// The widest gap, fully open, as a share of the plot's height: a third, which
/// is the handle's whole travel.
const OPEN: f32 = 1.0 / 3.0;

/// How far a plate rises from its rims to the edge of its cup, and the cup's
/// height, as shares of the plot's height; and the cup's half width, as a share
/// of the plate's half width.
const CUP: [f32; 3] = [0.05, 0.06, 0.22];

/// How far the plates' swing reaches past a plate's line at the rims at the
/// widest, as a share of the plot's height: 6 px on a plot 80 px tall, which
/// a hard open stroke nearly fills.
pub(super) const REACH: f32 = 0.075;

/// How many pieces a plate's line has.
const PIECES: usize = 24;

/// The height of the top plate's rims when the foot is at `pedal`, from 0 up
/// to 1 down, as a handle's height from the plot's bottom.
pub(super) fn rim_height(pedal: f32) -> f32 {
    1.0 - (LOW - OPEN * (1.0 - pedal.clamp(0.0, 1.0)))
}

/// The rod through both cups, in `surfaces.text_dim`, from the plot's top to
/// its bottom.
pub(super) fn rod(plot: Rect, style: &Style) -> Shape {
    let x = plot.x + plot.width * 0.5;
    super::super::chain::segment(
        Point::new(x, plot.y),
        Point::new(x, plot.y + plot.height),
        style.faces.body.edge,
        style.surfaces.text_dim,
    )
}

/// The places along a plate with its rims at height `rims` px, rising `up`
/// (−1 for the top plate, which rises up the screen, 1 for the bottom one):
/// each swings across the plate, most at the rims and not at the rod.
fn plate(plot: Rect, rims: f32, up: f32) -> Vec<Station> {
    let [rise, cup] = [CUP[0], CUP[1]].map(|share| share * plot.height);
    let half = HALF * plot.width;
    let cup_half = CUP[2] * half;
    let middle = plot.x + plot.width * 0.5;
    (0..=PIECES)
        .map(|n| {
            let t = n as f32 / PIECES as f32;
            let across = (2.0 * t - 1.0) * half;
            let from_rod = across.abs();
            // A shallow cone from the rim to the cup, and the cup round.
            let height = if from_rod >= cup_half {
                rise * (half - from_rod) / (half - cup_half)
            } else {
                let x = from_rod / cup_half;
                rise + cup * (1.0 - x * x).sqrt()
            };
            Station {
                at: Point::new(middle + across, rims + up * height),
                out: Vector::new(0.0, 1.0),
                share: (from_rod / half).powi(2),
            }
        })
        .collect()
}

/// Both plates when the foot is at `pedal`: the bottom one, then the top one
/// over it by the gap. Closed, their rims touch.
pub(super) fn both(plot: Rect, pedal: f32) -> [Vec<Station>; 2] {
    let low = plot.y + plot.height * LOW;
    let top = plot.y + plot.height * (1.0 - rim_height(pedal));
    [plate(plot, low, 1.0), plate(plot, top, -1.0)]
}

/// How far a band at `swing` reaches at the rims from the middle of a plate's
/// line `line` px wide, or `None` when it is hidden. It counts from the line's
/// edge, as its first half line lies under the line, and under half a pixel
/// past that edge (an eighth of the 4 px line) it is hidden.
pub(super) fn band_reach(plot: Rect, swing: f32, line: f32) -> Option<f32> {
    let past = plot.height * REACH * swing;
    (past >= line * 0.125).then_some(line * 0.5 + past)
}

/// The overlay's plates: each with its swing band while it sounds, and its
/// line in `surfaces.text` over it. The gap is the foot in use, `live.moves`,
/// or the knob's `gap` (in percent of the widest) before the module has run.
pub(super) fn marks(plot: Rect, gap: u8, live: &BodyLive, full: bool, style: &Style) -> Vec<Shape> {
    let pedal = live.moves.unwrap_or(1.0 - f32::from(gap.min(100)) / 100.0);
    let swing = if live.swing.is_finite() {
        live.swing.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let body = &style.faces.body;
    let plates = both(plot, pedal);
    let mut shapes = Vec::new();
    // Both bands before both lines, so where the plates meet the top band
    // does not cover the bottom line.
    if let Some(reach) = band_reach(plot, swing, body.line) {
        for stations in &plates {
            band(stations, reach, full, style, &mut shapes);
        }
    }
    for stations in &plates {
        for pair in stations.windows(2) {
            shapes.push(super::super::chain::segment(
                pair[0].at,
                pair[1].at,
                body.line,
                style.surfaces.text,
            ));
        }
    }
    shapes
}
