//! The Additive's panel: one cycle of the drawn wave above the bars that make
//! it, over Slope, Balance, Stretch, and Drift, with Tune, Octave, and
//! Partials beside the inputs (sound-sources.md, Additive oscillator, rules
//! 15 and 16).

use super::{ADDITIVE, Additive};
use kudelma_core::{
    DisplayKind, DisplayRange, DisplaySpec, DrawnCycle, FaceDraw, FaceKind, FaceSpec, GridLane, GridSpec, PanelRead,
    Pattern, WaveCycle, WaveformDraw, Widget, display_index,
};
use kudelma_dsp::additive::{MOST_PARTIALS, Settings, gains, sine, tilt};

/// The steps the cycle is drawn in: eight for each cycle of the 64th partial.
const STEPS: usize = 8 * MOST_PARTIALS;

/// Whether the partials are out of line, for the face's words.
pub(super) const APART: DisplaySpec = DisplaySpec {
    name: "apart",
    label: "Partials apart",
    description: "1 while Stretch, Drift, or the way back from them keeps the partials out of line, else 0.",
    kind: DisplayKind::Level,
    range: DisplayRange::UNIT,
    text: None,
};

/// One cycle of the drawn partials in line.
static WAVE: FaceSpec = FaceSpec {
    kind: FaceKind::Waveform,
    handles: &[],
    reads: &["apart"],
    mode: None,
    draws: FaceDraw::Waveform(WaveformDraw {
        wave: WaveCycle::Drawn(DrawnCycle {
            slot: "levels",
            steps: STEPS,
            cycle,
        }),
        handle: no_handle,
        start: from_zero,
        // The default drawing peaks near 1.2. A louder one is drawn to fit.
        range: [-1.25, 1.25],
        phase: None,
        out: None,
        notes: None,
        // Its words stand in the band over the bars.
        row: |_| false,
        words: Some(words),
        words_left: false,
        under: None,
        tick: None,
        note: None,
        place: None,
        said: &[],
        capture: None,
        stack: None,
    }),
};

/// The bars of `levels`, as many as Partials.
static BARS: GridSpec = GridSpec::bars(
    &[GridLane::new("Level").length("partials")],
    MOST_PARTIALS as u8,
    (22, 6),
)
.partials()
.sounding(sounding);

/// The panel's widgets, 24 units wide and 16 high.
pub(super) static WIDGETS: [Widget; 9] = [
    Widget::number(0, 0, "tune").beside("phase"),
    Widget::number(0, 0, "octave").beside("phase_mod"),
    Widget::number(0, 0, "partials").beside("sync"),
    Widget::face(1, 0, 22, 5, &WAVE),
    Widget::grid(1, 5, "levels", &BARS),
    Widget::knob(2, 13, "slope"),
    Widget::knob(8, 13, "balance"),
    Widget::knob(14, 13, "stretch"),
    Widget::knob(20, 13, "drift"),
];

/// The settings the still picture shows, from the module's parameters.
fn settings(params: &[f32]) -> Settings {
    let param = |index: usize| {
        let spec = &ADDITIVE.params[index];
        Additive::bounded(index, params.get(index).copied().unwrap_or(spec.default), spec.default)
    };
    Settings {
        partials: param(Additive::PARTIALS).round() as usize,
        slope: f64::from(param(Additive::SLOPE)),
        balance: f64::from(param(Additive::BALANCE)),
        ..Settings::DEFAULT
    }
}

/// One cycle of the pattern's levels at `params`, from the gains the sound
/// uses, at `steps` even steps and the end.
fn cycle(params: &[f32], drawn: &Pattern, steps: usize) -> Vec<f32> {
    let drawn = core::array::from_fn(|k| f64::from(drawn.step(0, k).value));
    let gains = gains(&drawn, &settings(params));
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let partials = gains.iter().zip(1_u32..).filter(|(gain, _)| **gain > 0.0);
            // Taken away from 0, as the sound's are, so a saw drawing rises.
            partials.fold(0.0, |sum, (gain, k)| sum - gain * sine(f64::from(k) * t)) as f32
        })
        .collect()
}

/// The level the bar of partial `step + 1` sounds at when it is drawn at
/// `gain`: after Slope and Balance, before the ceiling on the power.
fn sounding(params: &[f32], step: usize, gain: f32) -> f32 {
    let settings = settings(params);
    gain * tilt(step + 1, settings.slope, settings.balance) as f32
}

/// "Partials in line" while the output's partials are not, so the picture and
/// the output differ (rule 16).
fn words(read: &PanelRead<'_>) -> String {
    let up = |index: usize| read.params.get(index).is_some_and(|value| *value > 0.0);
    let apart = read
        .displays
        .get(display_index!(ADDITIVE, "apart"))
        .is_some_and(|value| *value >= 0.5);
    if up(Additive::STRETCH) || up(Additive::DRIFT) || apart {
        "Partials in line".to_string()
    } else {
        String::new()
    }
}

/// The picture starts at phase 0.
fn from_zero(_: &[f32]) -> f32 {
    0.0
}

/// No handle: the bars set the wave, so this is never asked.
fn no_handle(_params: &[f32], _n: usize) -> [f32; 2] {
    [0.0, 0.0]
}

#[cfg(test)]
mod tests;
