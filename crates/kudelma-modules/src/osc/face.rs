//! The Waveform faces of the Sine, Saw, Triangle, and Pulse oscillators
//! (module-faces.md, Waveform): one still cycle of the wave at its settings,
//! with each voice's note as text, above the Tune and Octave controls.

use kudelma_core::{
    DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceDraw, FaceKind, FaceSpec, Handle, WaveformDraw, Widget,
    param_index,
};
use kudelma_dsp::oscillator;

/// The `note` display: the pitch each voice plays, with the knobs counted.
/// Not a number while a phase cable drives the wave (oscillators.md, Face).
pub(super) const NOTE: DisplaySpec = DisplaySpec {
    name: "note",
    label: "Note",
    description: "The note each voice plays, with Tune and Octave counted. Empty while a Phase cable drives the wave.",
    // Each voice publishes its note, for one note a voice on the face
    // (telemetry.md, Voice values).
    kind: DisplayKind::Voices,
    range: DisplayRange {
        min: -1.0,
        max: 1.0,
        unit: "",
        format: DisplayFormat::Note,
    },
    text: None,
};

/// The displays of an oscillator with a face: its voices' notes.
pub(super) const NOTE_DISPLAYS: &[DisplaySpec] = &[NOTE];

/// A face that shows one still cycle of `wave`, with the notes and no handle.
const fn still(wave: fn(&[f32], f32) -> f32) -> FaceSpec {
    FaceSpec {
        kind: FaceKind::Waveform,
        handles: &[],
        reads: &[],
        mode: None,
        draws: FaceDraw::Waveform(WaveformDraw {
            wave,
            handle: no_handle,
            start: from_zero,
            range: [-1.0, 1.0],
            phase: None,
            notes: Some("note"),
            words: None,
            words_row: false,
            under: None,
            tick: None,
            said: &[],
            capture: None,
        }),
    }
}

/// The Sine's face.
pub(super) static SINE_FACE: FaceSpec = still(sine_cycle);
/// The Saw's face.
pub(super) static SAW_FACE: FaceSpec = still(saw_cycle);
/// The Triangle's face.
pub(super) static TRIANGLE_FACE: FaceSpec = still(triangle_cycle);
/// The Pulse's face, with Width as a handle on its falling edge.
pub(super) static PULSE_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Waveform,
    handles: &[Handle::along("width")],
    reads: &[],
    mode: None,
    draws: FaceDraw::Waveform(WaveformDraw {
        wave: pulse_cycle,
        handle: pulse_handle,
        start: from_zero,
        range: [-1.0, 1.0],
        phase: None,
        notes: Some("note"),
        words: None,
        words_row: false,
        under: None,
        tick: None,
        said: &["width"],
        capture: None,
    }),
};

/// The panel of a still oscillator: its face across the tile's whole
/// width, 11 units, and 4 high with the notes row, above the Tune knob and
/// the Octave box, centred (panels.md, Panel layout: the view first, then
/// the controls; module-faces.md, Waveform).
const fn picture_panel(face: &'static FaceSpec) -> [Widget; 3] {
    [
        Widget::face(0, 0, 11, 4, face),
        Widget::knob(2, 4, "tune"),
        Widget::number(5, 4, "octave").wide(4),
    ]
}

/// The Sine's panel.
pub(super) static SINE_WIDGETS: [Widget; 3] = picture_panel(&SINE_FACE);
/// The Saw's panel.
pub(super) static SAW_WIDGETS: [Widget; 3] = picture_panel(&SAW_FACE);
/// The Triangle's panel.
pub(super) static TRIANGLE_WIDGETS: [Widget; 3] = picture_panel(&TRIANGLE_FACE);

/// The Pulse's panel: its face as the others', above Tune, Octave and
/// Width. The row is 10 units on an 11-unit panel, so it stands half a unit
/// right to centre (osc.rs sets `half_right`).
pub(super) static PULSE_WIDGETS: [Widget; 4] = [
    Widget::face(0, 0, 11, 4, &PULSE_FACE),
    Widget::knob(0, 4, "tune"),
    Widget::number(3, 4, "octave").wide(4),
    Widget::knob(7, 4, "width"),
];

/// An oscillator's face starts at phase 0: the saw's jump is there already.
fn from_zero(_: &[f32]) -> f32 {
    0.0
}

/// No handle: the still faces have none, so this is never asked.
fn no_handle(_params: &[f32], _n: usize) -> [f32; 2] {
    [0.0, 0.0]
}

/// The sine at `t`, as the Sine plays it.
fn sine_cycle(_params: &[f32], t: f32) -> f32 {
    oscillator::sine(t.clamp(0.0, 1.0))
}

/// The saw at `t`, rising from -1 to 1 with its jump at 0, as the Saw plays
/// it at a low note, without the ripple beside the jump.
fn saw_cycle(_params: &[f32], t: f32) -> f32 {
    2.0 * t.clamp(0.0, 1.0) - 1.0
}

/// The triangle at `t`, as the Triangle plays it at a low note.
fn triangle_cycle(_params: &[f32], t: f32) -> f32 {
    oscillator::triangle(t.clamp(0.0, 1.0), 0.0)
}

/// The Pulse's `width` at `params`, limited as the engine limits it.
fn width_at(params: &[f32]) -> f32 {
    const WIDTH: usize = param_index!(super::PULSE, "width");
    params
        .get(WIDTH)
        .copied()
        .unwrap_or(super::PULSE.params[WIDTH].default)
        .clamp(0.01, 0.99)
}

/// The pulse at `t`: high up to the width, then low.
fn pulse_cycle(params: &[f32], t: f32) -> f32 {
    if t < width_at(params) { 1.0 } else { -1.0 }
}

/// Where the Width handle stands: on the falling edge, at the centre line.
fn pulse_handle(params: &[f32], _n: usize) -> [f32; 2] {
    [width_at(params), 0.0]
}

#[cfg(test)]
mod tests;
