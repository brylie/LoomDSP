//! The sweep face in the app (module-faces.md, The sweep face): the path of
//! a module's frequency, and where it is now, read from its pitch output.

use super::words::hz_words;
use super::{FaceReadings, VOICE_ONE, voices};
use kudelma_canvas::{ContourLive, FaceCurve, FacePicture, FaceValue, HandlePlace, SweepPicture};
use kudelma_core::signal::pitch;
use kudelma_core::{
    Controller, FaceDraw, FaceSpec, Graph, InputRef, ModuleDescriptor, ModuleId, Node, OutputRef, SweepDraw,
};

/// Pieces of a path: enough that Linear's bend is smooth at the largest
/// face's width.
const PIECES: u8 = 96;

/// Steps of the search for a frequency's place on the path: each halves
/// what is left, so the last is far under a pixel.
const STEPS: u8 = 16;

/// How far apart the path's two ends must be, as a share of the lower one,
/// for a frequency to say where the sweep is.
const APART: f32 = 1e-4;

/// The axis's lines, in Hz, and what each says.
const LINES: [(f32, &str); 4] = [(10.0, "10"), (100.0, "100"), (1_000.0, "1k"), (10_000.0, "10k")];

/// How high `hz` stands on the axis, from 0 to 1.
fn height(draw: SweepDraw, hz: f32) -> f32 {
    let [low, high] = draw.axis;
    ((hz / low).ln() / (high / low).ln()).clamp(0.0, 1.0)
}

/// A path as points on the face's axes.
fn points(draw: SweepDraw, path: fn(&[f32], f32) -> f32, params: &[f32]) -> Vec<[f32; 2]> {
    let at = |n: u8| f32::from(n) / f32::from(PIECES);
    (0..=PIECES)
        .map(|n| [at(n), height(draw, path(params, at(n)))])
        .collect()
}

/// The path at the parameters `live`, to draw dashed; empty where it lies on
/// the one at `set`.
pub(crate) fn live_points(draw: SweepDraw, set: &[f32], live: &[f32]) -> Vec<[f32; 2]> {
    let (a, b) = (points(draw, draw.path, set), points(draw, draw.path, live));
    let same = a.iter().zip(&b).all(|(p, q)| (p[1] - q[1]).abs() < 1e-3);
    if same { Vec::new() } else { b }
}

/// Where on the path at `params` the frequency `hz` is, from 0 to 1. `None`
/// while the path's ends are the same, as every place then has the same
/// frequency.
fn place(draw: SweepDraw, params: &[f32], hz: f32) -> Option<f32> {
    let (first, last) = ((draw.path)(params, 0.0), (draw.path)(params, 1.0));
    if (last - first).abs() <= first.min(last) * APART {
        return None;
    }
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..STEPS {
        let middle = (low + high) * 0.5;
        if ((draw.path)(params, middle) < hz) == (first < last) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Some((low + high) * 0.5)
}

/// The frequency the module plays now, in Hz, from the probe on its pitch
/// output; `None` before the first reading.
pub(crate) fn now(id: ModuleId, d: &ModuleDescriptor, draw: SweepDraw, readings: &FaceReadings) -> Option<f32> {
    let port = d.outputs.iter().position(|p| p.name == draw.now)?;
    let value = readings.lasts.get(&OutputRef { module: id, port }).copied()?;
    value.is_finite().then(|| pitch::to_hz(value))
}

/// The white dot: on the path the module plays, where it is at `hz`.
pub(crate) fn live(
    controller: &Controller,
    (id, node): (ModuleId, &Node),
    draw: SweepDraw,
    hz: Option<f32>,
) -> ContourLive {
    let mut params = node.params.clone();
    for (index, value) in params.iter_mut().enumerate() {
        let position = controller.modulated(id, index);
        if let Some((position, spec)) = position.zip(node.spec(index)) {
            *value = spec.denormalize(position);
        }
    }
    let mut live = ContourLive {
        every_voice: true,
        ..ContourLive::default()
    };
    live.dots[0] = hz.and_then(|hz| Some([place(draw, &params, hz)?, height(draw, hz)]));
    live
}

/// True while a cable sets the place through the sweep.
pub(crate) fn follows(graph: &Graph, id: ModuleId, d: &ModuleDescriptor, draw: SweepDraw) -> bool {
    d.input_index(draw.follows)
        .is_some_and(|port| graph.source_of(InputRef { module: id, port }).is_some())
}

/// The face's whole line: its words, "Now 440 Hz.", and whose voice that is
/// in a polyphonic patch.
pub(super) fn whole_line(
    controller: &Controller,
    (id, node): (ModuleId, &Node),
    face: &FaceSpec,
    draw: SweepDraw,
    readings: &FaceReadings,
) -> String {
    let d = node.descriptor;
    let mut words = vec![value(d, face, node, follows(controller.graph(), id, d, draw)).line];
    if let Some(hz) = now(id, d, draw, readings) {
        words.push(format!("Now {}.", hz_words(hz)));
    }
    if voices(controller, id) > 1 {
        words.push(VOICE_ONE.to_string());
    }
    words.join(" ")
}

/// The still picture and its words: both ends, the time or the cable that
/// takes its place, and the curve.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, follows: bool) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Sweep(draw) = face.draws else {
        return FaceValue::default();
    };
    let params = &node.params;
    let mut settings = super::settings(d, face, node);
    for name in [(!follows).then_some(draw.time), Some(draw.curve)]
        .into_iter()
        .flatten()
    {
        if let Some((spec, &value)) = d.param_index(name).and_then(|i| Some((node.spec(i)?, params.get(i)?))) {
            settings.push(format!(
                "{} {}",
                spec.label.to_lowercase(),
                super::value_words(&spec, value)
            ));
        }
    }
    let mut parts = vec![
        format!("{}.", super::name(d, face, params)),
        format!("{}.", settings.join(", ")),
    ];
    if follows {
        parts.push(super::wave::FOLLOWING.to_string());
    }
    let ends = [0.0, 1.0].map(|x| HandlePlace {
        x,
        y: height(draw, (draw.path)(params, x)),
        shown: true,
        lifted: None,
    });
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    for param in params {
        param.to_bits().hash(&mut hasher);
    }
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles: ends.to_vec(),
        readouts: super::handle_readouts(d, face, node),
        curves: vec![FaceCurve {
            name: String::new(),
            output: 0,
            points: points(draw, draw.path, params),
            columns: Vec::new(),
        }],
        picture: FacePicture::Sweep(SweepPicture {
            other: points(draw, draw.other, params),
            lines: LINES.map(|(hz, text)| (text.to_string(), height(draw, hz))).to_vec(),
            live: Vec::new(),
        }),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
