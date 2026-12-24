//! A waveform face's captured cycle (module-faces.md, Waveform, The
//! captured cycle). While a phase cable drives the LFO, or its shape reads
//! a wavetable, the face shows the cycle the module really played: a pair
//! probe reads the module's own Phase output across and its Out up, and the
//! telemetry thread cuts the pairs at each wrap of that phase into
//! [`COLUMNS`] columns. One cycle is one wrap of the module's own phase, so
//! with Cycles above 1 the picture is still one wave.

use crate::live::XySource;
use kudelma_core::{Controller, FaceDraw, InputRef, ModuleId, OutputRef, ProbeId, WaveformDraw};
use std::collections::BTreeSet;

/// Columns across one captured cycle.
pub(crate) const COLUMNS: usize = 256;

/// Cuts a stream of (phase, value) pairs into whole cycles at each wrap of
/// the phase. Each column keeps the last value whose phase fell in it; a
/// column no pair fell in, as at a fast rate, takes its neighbour's.
#[derive(Debug, Clone)]
pub(crate) struct CycleCutter {
    /// The cycle being cut, a value or NaN for each column.
    columns: Vec<f32>,
    /// The phase of the last pair, `None` before the first.
    last: Option<f32>,
    /// True once the cutter has seen a wrap, so the cycle it cuts started
    /// at its beginning.
    started: bool,
    /// The last whole cycle.
    done: Option<Vec<f32>>,
}

impl Default for CycleCutter {
    fn default() -> Self {
        Self {
            columns: vec![f32::NAN; COLUMNS],
            last: None,
            started: false,
            done: None,
        }
    }
}

impl CycleCutter {
    /// Takes one pair. A pair that is not finite is skipped. A phase that
    /// jumps by more than half a cycle is a wrap, the shorter way round: a
    /// rising phase falls back at its wrap, and a falling one, as a cable
    /// that runs backwards drives, jumps up. The cycle so far is then done,
    /// if it began at a wrap. A phase moves by much less than half a cycle
    /// between two pairs, so a jump that large is always a wrap.
    pub(crate) fn push(&mut self, phase: f32, value: f32) {
        if !phase.is_finite() || !value.is_finite() {
            return;
        }
        let phase = phase.rem_euclid(1.0);
        if self.last.is_some_and(|last| (phase - last).abs() > 0.5) {
            if self.started {
                self.finish();
            }
            self.started = true;
            self.columns.fill(f32::NAN);
        }
        self.last = Some(phase);
        let column = ((phase * COLUMNS as f32) as usize).min(COLUMNS - 1);
        self.columns[column] = value;
    }

    /// Ends the cycle being cut: fills each empty column from the one before
    /// it, the first ones from the first value, and keeps it as done.
    fn finish(&mut self) {
        let Some(first) = self.columns.iter().copied().find(|v| v.is_finite()) else {
            return;
        };
        let mut held = first;
        let filled = self
            .columns
            .iter()
            .map(|&v| {
                if v.is_finite() {
                    held = v;
                }
                held
            })
            .collect();
        self.done = Some(filled);
    }

    /// The last whole cycle, `None` before the first. The monitor sends it
    /// when it differs from the last one it sent.
    pub(crate) fn latest(&self) -> Option<&[f32]> {
        self.done.as_deref()
    }
}

/// True when two cycles draw the same: no column moves by more than a
/// thousandth of the value. A steady LFO then sends nothing after its first
/// cycle.
pub(crate) fn same_cycle(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-3)
}

/// One waveform face that captures its cycle now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WaveSource {
    /// Module ID and widget index.
    pub widget: (u32, usize),
    /// The pair probe: the module's phase output across, its out up.
    pub source: XySource,
    /// The face's axis, low to high.
    pub range: [f32; 2],
}

/// The waveform faces among `modules` that capture their cycle now: those
/// whose phase input has a cable, or whose module asks for it always, as
/// the LFO does on its Wavetable shape.
pub(crate) fn wave_sources(controller: &Controller, modules: &[u32]) -> Vec<WaveSource> {
    let graph = controller.graph();
    let mut sources = Vec::new();
    for &id in modules {
        let Some(node) = graph.node(ModuleId(id)) else { continue };
        let d = node.descriptor;
        let Some((index, face)) = d.face() else { continue };
        let FaceDraw::Waveform(draw) = face.draws else { continue };
        let Some(capture) = draw.capture else { continue };
        let module = ModuleId(id);
        if !phase_cabled(controller, (module, d)) && !(capture.always)(&node.params) {
            continue;
        }
        let port = |name: &str| d.outputs.iter().position(|p| p.name == name);
        let (Some(x), Some(y)) = (port(capture.phase), port(capture.out)) else {
            continue;
        };
        sources.push(WaveSource {
            widget: (id, index),
            source: XySource::Ports {
                x: OutputRef { module, port: x },
                y: OutputRef { module, port: y },
                y_input: None,
            },
            range: draw.range,
        });
    }
    sources
}

/// True when a cable drives the phase input a waveform face's capture
/// names: the face then follows that input.
pub(crate) fn phase_cabled(controller: &Controller, (module, d): (ModuleId, &kudelma_core::ModuleDescriptor)) -> bool {
    let Some((_, face)) = d.face() else { return false };
    let FaceDraw::Waveform(WaveformDraw {
        capture: Some(capture), ..
    }) = face.draws
    else {
        return false;
    };
    let input = d.inputs.iter().position(|p| p.name == capture.input);
    input.is_some_and(|port| controller.graph().source_of(InputRef { module, port }).is_some())
}

/// A captured cycle as the face draws it: each column's place across and
/// its height on the axis `range`.
pub(crate) fn face_points(values: &[f32], range: [f32; 2]) -> Vec<[f32; 2]> {
    let [low, high] = range;
    let last = values.len().saturating_sub(1).max(1) as f32;
    values
        .iter()
        .enumerate()
        .map(|(i, &v)| [i as f32 / last, (v - low) / (high - low)])
        .collect()
}

impl crate::App {
    /// Takes new captured cycles from the telemetry thread, for the faces
    /// that capture now, and redraws the faces that changed.
    pub(crate) fn take_waves(&mut self, waves: Vec<(ProbeId, Vec<f32>)>) {
        if waves.is_empty() {
            return;
        }
        let sources = wave_sources(&self.session.controller, &self.visible_owners());
        let mut changed = false;
        for (probe, values) in waves {
            for source in &sources {
                if self.session.engine.live.xy_probe(source.source) == Some(probe) {
                    self.session
                        .wave_captures
                        .insert(source.widget, face_points(&values, source.range));
                    changed = true;
                }
            }
        }
        if changed {
            self.refresh_values();
        }
    }

    /// Forgets the captured cycles of faces that no longer capture, so a
    /// face whose cable was removed draws from its parameters again.
    pub(crate) fn keep_wave_captures(&mut self, sources: &[WaveSource]) {
        let kept: BTreeSet<(u32, usize)> = sources.iter().map(|s| s.widget).collect();
        self.session.wave_captures.retain(|widget, _| kept.contains(widget));
    }
}

#[cfg(test)]
mod tests;
