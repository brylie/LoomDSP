//! The Subharmonic's face (module-faces.md, The Waveform face): one cycle of
//! the sub tone, with the input's cycles that fit in it thin under it.

use super::{SUBHARMONIC, Subharmonic, division_from};
use core::f32::consts::TAU;
use kudelma_core::{FaceDraw, FaceKind, FaceSpec, Handle, PanelRead, WaveCycle, WaveformDraw};
use kudelma_dsp::subharmonic::DIVISIONS;

/// How high the input is drawn against the sub tone's 1: lower, so the two
/// lines part where they would otherwise meet.
const INPUT_HEIGHT: f32 = 0.6;

/// Where the long wave ends at the lowest division, across the face.
const SHORTEST: f32 = 0.5;

/// Where it ends at the highest division: short of the right edge, so the
/// handle there stands whole inside the plot and on the wave's end.
const LONGEST: f32 = 0.93;

/// The face: the long wave, the input under it, a tick where the input's
/// first cycle ends, and Division as a handle on the long wave's end.
pub(super) static FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Waveform,
    handles: &[Handle::along("division")],
    reads: &["sub_frequency"],
    mode: None,
    draws: FaceDraw::Waveform(WaveformDraw {
        wave: WaveCycle::Params(|params, _, t| sub_wave(params, t)),
        handle: end_handle,
        start: from_zero,
        range: [-1.15, 1.15],
        phase: None,
        out: None,
        notes: None,
        row: |_| true,
        words: Some(words),
        words_left: true,
        under: Some(input_wave),
        tick: Some(first_cycle),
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

/// Where the long wave ends across the face: at the middle for the lowest
/// division and near the right edge for the highest. So a larger division
/// draws a longer wave, and its handle moves right.
fn end(params: &[f32]) -> f32 {
    let (low, high) = (*DIVISIONS.start() as f32, *DIVISIONS.end() as f32);
    SHORTEST + (LONGEST - SHORTEST) * (division(params) as f32 - low) / (high - low)
}

/// The sub tone at `t` across the face: one cycle up to [`end`], and then
/// not a number, which ends the line.
fn sub_wave(params: &[f32], t: f32) -> f32 {
    let end = end(params);
    if t <= end { (TAU * t / end).sin() } else { f32::NAN }
}

/// The input at `t` across the face: as many cycles as the division, over
/// the same length.
fn input_wave(params: &[f32], t: f32) -> f32 {
    let end = end(params);
    if t <= end {
        INPUT_HEIGHT * (TAU * t / end * division(params) as f32).sin()
    } else {
        f32::NAN
    }
}

/// Where the input's first cycle ends across the face.
fn first_cycle(params: &[f32]) -> f32 {
    end(params) / division(params) as f32
}

/// Division's handle: the long wave's end, on the centre line.
fn end_handle(params: &[f32], _handle: usize) -> [f32; 2] {
    [end(params), 0.0]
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
