//! The Dynamics' transfer face (module-faces.md, The level form;
//! dynamics-eq-crossover.md, Showing the effect): the static curve, input
//! level across and output level up, with handles on the knee for
//! Threshold and on the slope for Ratio, and a dot where the input lands.

use super::{Dynamics, Makeup, makeup_of, mode_of};
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, LevelForm, TransferDraw, TransferForm};
use kudelma_dsp::dynamics::{Curve, Mode};

/// Both axes, in dB: what the curve shows (rule 9).
pub(super) const RANGE_DB: [f32; 2] = [-60.0, 0.0];

/// The display value of the level the input reads now.
pub(super) const LEVEL: &str = "level";

/// The display value of the gain taken off now.
pub(super) const REDUCTION: &str = "reduction";

/// The static curve the parameters set, as the audio uses it.
fn curve_of(params: &[f32]) -> Curve {
    Curve {
        mode: mode_of(params[Dynamics::MODE]),
        threshold_db: params[Dynamics::THRESHOLD],
        ratio: params[Dynamics::RATIO],
        knee_db: params[Dynamics::KNEE],
        range_db: params[Dynamics::RANGE],
    }
}

/// The make-up the curve includes, in dB: Auto's, in Compress (rule 20).
pub(super) fn makeup_db(params: &[f32]) -> f32 {
    if makeup_of(params[Dynamics::MAKEUP]) == Makeup::Auto {
        curve_of(params).makeup_db()
    } else {
        0.0
    }
}

/// True in Duck, whose curve is the gain against the level it reads, most
/// often from the sidechain: the level that leaves depends on the input,
/// so a curve of it against the key would be no curve (module designer,
/// 2026-12-21).
pub(super) fn draws_gain(params: &[f32]) -> bool {
    mode_of(params[Dynamics::MODE]) == Mode::Duck
}

/// The output level in dB for an input level in dB: the static curve, with
/// the make-up it includes, or in Duck the gain it applies at that level.
/// The same functions as the audio.
pub(super) fn transfer_curve(params: &[f32], level_db: f32) -> f32 {
    let gain = curve_of(params).gain_db(level_db) + makeup_db(params);
    if draws_gain(params) { gain } else { level_db + gain }
}

/// Where each handle stands, `[input dB, output dB]`: Threshold on the
/// curve at the threshold, the knee's middle; Ratio on the slope it sets,
/// halfway between the threshold and 0 dB in Compress, and halfway between
/// the axis's start and the threshold in Expand. Not at the right end: with
/// Auto make-up the curve passes through 0 dB there at every ratio (rule
/// 17), so a handle there would not move (module designer, 2026-12-20).
/// Where Expand's Range floor flattens the curve, the handle sits on the
/// floor. In the other modes Ratio is hidden, and stands on the threshold.
/// In Duck, Threshold stands at the top of the drop, where the gain starts
/// to fall.
pub(super) fn handle_places(params: &[f32], handle: usize) -> [f32; 2] {
    let threshold = params[Dynamics::THRESHOLD];
    if draws_gain(params) {
        return [threshold, 0.0];
    }
    let at = match (handle, mode_of(params[Dynamics::MODE])) {
        (0, _) => threshold,
        (_, Mode::Compress) => (threshold + RANGE_DB[1]) * 0.5,
        (_, Mode::Expand) => (RANGE_DB[0] + threshold) * 0.5,
        _ => threshold,
    };
    [at, transfer_curve(params, at)]
}

/// The Dynamics' face: Threshold along the input axis, and Ratio up and
/// down; which way Ratio's handle moves as Ratio rises depends on the mode
/// and the make-up, so the app works it out at each press.
pub(super) static DYNAMICS_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Transfer,
    handles: &[Handle::along("threshold"), Handle::level("ratio")],
    reads: &[LEVEL, REDUCTION],
    mode: Some("mode"),
    draws: FaceDraw::Transfer(TransferDraw {
        curve: transfer_curve,
        places: handle_places,
        range: RANGE_DB,
        band: 0,
        form: TransferForm::Level(LevelForm {
            level: LEVEL,
            reduction: REDUCTION,
            makeup: makeup_db,
            gain: draws_gain,
        }),
    }),
};

#[cfg(test)]
mod tests;
