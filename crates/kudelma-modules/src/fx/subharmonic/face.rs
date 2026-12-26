//! The Subharmonic's face (module-faces.md, The Waveform face): one cycle of
//! the sub tone, with the input's cycles that fit in it thin under it.

use super::{SUBHARMONIC, Subharmonic, division_from};
use core::f32::consts::TAU;
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, WaveCycle, WaveformDraw};

/// How high the input is drawn against the sub tone's 1: lower, so the two
/// lines part where they would otherwise meet.
const INPUT_HEIGHT: f32 = 0.6;

/// The face: the long wave, the input under it, and Division as a handle where
/// the input's first cycle ends.
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Waveform,
    handles: &[Handle::along("division")],
    reads: &["sub_frequency"],
    mode: None,
    draws: FaceDraw::Waveform(WaveformDraw {
        wave: WaveCycle::Params(|params, _, t| sub_wave(params, t)),
        handle: first_cycle,
        start: from_zero,
        range: [-1.15, 1.15],
        phase: None,
        out: None,
        notes: None,
        row: |_| true,
        words: Some(words),
        words_left: true,
        under: Some(input_wave),
        note: None,
        place: None,
        said: &["mix"],
        capture: None,
        stack: None,
    }),
};

/// The division at `params`, or the default.
fn division(params: &[f32]) -> u32 {
    division_from(
        params
            .get(Subharmonic::DIVISION)
            .copied()
            .unwrap_or(SUBHARMONIC.params[Subharmonic::DIVISION].default),
    )
}

/// The sub tone at `t` across the face: one cycle, from edge to edge at every
/// division.
fn sub_wave(_: &[f32], t: f32) -> f32 {
    (TAU * t).sin()
}

/// The input at `t` across the face: as many cycles as the division, over
/// the same width.
fn input_wave(params: &[f32], t: f32) -> f32 {
    INPUT_HEIGHT * (TAU * t * division(params) as f32).sin()
}

/// Division's handle: where the input's first cycle ends, on the centre line.
/// The sub tone's own end is at the edge at every division, so a handle there
/// would not move.
fn first_cycle(params: &[f32], _handle: usize) -> [f32; 2] {
    [1.0 / division(params) as f32, 0.0]
}

/// The picture starts where the sub tone's cycle does.
fn from_zero(_: &[f32]) -> f32 {
    0.0
}

/// The row under the picture: "Division 2", and with a period found
/// "Division 2, sub 55 Hz", in whole hertz, so a wavering pitch does not
/// flicker in its decimals.
fn words(read: &PanelRead<'_>) -> String {
    let division = division(read.params);
    match read.displays.first() {
        Some(&hz) if hz > 0.0 => format!("Division {division}, sub {} Hz", hz.round()),
        _ => format!("Division {division}"),
    }
}

#[cfg(test)]
mod tests;
