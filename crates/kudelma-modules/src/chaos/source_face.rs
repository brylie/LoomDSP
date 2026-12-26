//! The Chaotic Source's face: a split picture of the values its map settles
//! on at every Chaos (oscillators.md, Chaotic source, rule 42). One tone
//! splits into two, then four, and then spreads into noise. The dots are the
//! steps the sound plays, by the same function
//! ([`kudelma_dsp::systems::chaotic_source::settled`]).

use super::ChaoticSource;
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, SplitsDraw};
use kudelma_dsp::systems::chaotic_source::{System, settled};
use std::sync::OnceLock;

/// How many settings of Chaos the picture shows, from 0 to 1: a little over
/// one for each px of its plot at 100% zoom, so a dot touches the next and
/// the branches read as lines at any zoom.
const COLUMNS: usize = 120;

/// The steps left out at each setting: the way in from the start.
const WARM_UP: usize = 200;

/// The steps shown at each setting after them: enough to fill a column in
/// chaos, and three rounds of a cycle of 8.
const DOTS: usize = 24;

/// Two dots of a column nearer than this, as a share of the picture's
/// height, are one: under a px at 100% zoom, so a cycle of 2 costs 2 dots
/// and not 24.
const SAME: f32 = 1.0 / 128.0;

/// The dots of the map that these parameters play, worked out the first
/// time a face asks for them and kept. Empty for a flow and for the wave.
fn dots(params: &[f32]) -> &'static [[f32; 2]] {
    /// One picture for each map: Logistic's, then Hénon's.
    static PICTURES: [OnceLock<Vec<[f32; 2]>>; 2] = [const { OnceLock::new() }; 2];
    let system = System::from_index(params[ChaoticSource::SYSTEM].round().max(0.0) as u32);
    let place = match system {
        System::Logistic => 0,
        System::Henon => 1,
        System::Lorenz | System::Stochastic => return &[],
    };
    PICTURES[place].get_or_init(|| picture(system))
}

/// Every dot of `system`'s picture, column by column: Chaos across, and the
/// value up, from -1 at the bottom to 1 at the top.
fn picture(system: System) -> Vec<[f32; 2]> {
    let mut all = Vec::new();
    let mut column = [0.0; DOTS];
    for i in 0..COLUMNS {
        let chaos = i as f64 / (COLUMNS - 1) as f64;
        if !settled(system, chaos, WARM_UP, &mut column) {
            return all;
        }
        column.sort_unstable_by(f32::total_cmp);
        let mut last = f32::NEG_INFINITY;
        for value in column {
            let up = (value.clamp(-1.0, 1.0) + 1.0) * 0.5;
            if up - last >= SAME {
                all.push([chaos as f32, up]);
                last = up;
            }
        }
    }
    all
}

/// The Chaotic Source's face (module-faces.md, The split picture).
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Splits,
    handles: &[Handle::along("chaos")],
    reads: &[],
    mode: Some("system"),
    draws: FaceDraw::Splits(SplitsDraw { dots, output: "out" }),
};

#[cfg(test)]
mod tests;
