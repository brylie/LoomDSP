//! The Resonant Body's face: the tones it rings with, on the response
//! curve's stems form (`docs/design/module-faces.md`, The response curve's
//! stems form).

use super::Modal;
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, MAX_TONES, StemsDraw, Tone};
use kudelma_dsp::modal::{Bank, MOST_MODES, ring_seconds};

/// The display value of the pitch the tones stand at.
pub(super) const PITCH: &str = "pitch_now";

/// The display value that is 1 while a tone rings.
pub(super) const MOVING: &str = "picture_moves";

// The picture has a place for every mode.
const _: () = assert!(MOST_MODES == MAX_TONES);

/// The modes that ring at these parameter values and this pitch, from the
/// bank that makes the sound.
pub(super) fn tones(params: &[f32], pitch: f32, sample_rate: f32) -> Vec<Tone> {
    let settings = Modal::settings(Modal::INDICES.map(|index| params[index]), pitch);
    let mut bank = Bank::new();
    bank.set(settings, f64::from(sample_rate));
    let mut levels = [0.0; MOST_MODES];
    bank.strike_levels(&mut levels);
    levels
        .into_iter()
        .take(bank.live())
        .enumerate()
        .map(|(mode, level)| {
            let ratio = settings.body.ratio(mode);
            Tone {
                hz: (settings.hz * ratio) as f32,
                level,
                seconds: ring_seconds(settings.decay, settings.damping, ratio) as f32,
            }
        })
        .collect()
}

/// The face. Its handle is Decay, at the end of the first tone's bar.
pub(super) static RESONANT_BODY_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::ResponseCurve,
    handles: &[Handle::level("decay")],
    reads: &[PITCH, MOVING],
    mode: Some("body"),
    draws: FaceDraw::Stems(StemsDraw {
        tones,
        floor_db: -48.0,
        beside: &["tune", "octave"],
        pitch: PITCH,
        moving: MOVING,
    }),
};
