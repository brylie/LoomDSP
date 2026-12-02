//! Module faces in the app (module-faces.md): what the canvas draws for a
//! face, worked out from the descriptor's [`FaceSpec`], the node's
//! parameters, and the patch.
//!
//! Everything here runs on the control thread when a parameter, a cable, or
//! a reading changes, never on the audio thread and never per frame: the
//! curves are sampled from the module's own magnitude function, as a shape
//! preview's sampler is.

use loom_canvas::{AxisView, FaceCurve, FaceValue, FaceView, HandlePlace, HandleView, axis_hz, axis_position};
use loom_core::{FaceDraw, FaceSpec, Graph, ModuleDescriptor, ModuleId, Node, WidgetKind};

/// Points sampled across a response curve's axis: smooth at the largest
/// face's width on screen, and few enough to sample on every change.
pub(crate) const CURVE_POINTS: usize = 97;

/// The sentence a face's description ends with (module-faces.md, rule 2).
pub(crate) const PRESS_S: &str = "Press S to hear the whole state.";

/// The face's view for the scene: its size, its handles with their knob
/// twins, whether it has a row of readouts, and its stable name.
pub(crate) fn view(d: &ModuleDescriptor, face: &FaceSpec, width: u8, height: u8, values: &[f32]) -> FaceView {
    let handles = face
        .handles
        .iter()
        .map(|handle| HandleView {
            axes: handle
                .params()
                .filter_map(|param| {
                    let spec = d.params.iter().find(|p| p.name == param)?;
                    let twin = d.panel.widgets.iter().position(|w| is_twin(w, param))?;
                    Some(AxisView {
                        label: spec.label.to_string(),
                        param: param.to_string(),
                        twin,
                    })
                })
                .collect(),
        })
        .collect();
    FaceView {
        width,
        height,
        handles,
        readouts: !face.handles.is_empty(),
        measured: face.measured_output().is_some(),
        name: name(d, face, values),
    }
}

/// A face's knob twin for `param`, as the registry finds it: a knob, fader,
/// or number bound to it, or a range piece.
fn is_twin(widget: &loom_core::Widget, param: &str) -> bool {
    match widget.kind {
        WidgetKind::Knob | WidgetKind::Fader { .. } | WidgetKind::Number | WidgetKind::Range { .. } => {
            widget.binds(param)
        }
        _ => false,
    }
}

/// A face's stable name: its module, its kind of face, and its mode, such
/// as "Ladder response curve, 24 dB slope" (module-faces.md, rule 2). Its
/// values never enter it, so a value that moves never renames the node.
pub(crate) fn name(d: &ModuleDescriptor, face: &FaceSpec, values: &[f32]) -> String {
    let base = format!("{} {}", d.name, face.kind.words());
    let mode = face.mode.and_then(|mode| {
        let index = d.param_index(mode)?;
        let spec = &d.params[index];
        let choice = spec.choice_name(values.get(index).copied().unwrap_or(spec.default))?;
        Some(format!("{choice} {}", spec.label.to_lowercase()))
    });
    match mode {
        Some(mode) => format!("{base}, {mode}"),
        None => base,
    }
}

/// The responses a face draws, by index in its responses: each patched
/// output's, or the first when none is patched; or every response the mode
/// has, for a face that draws them all (module-faces.md, SVF's responses).
fn drawn(face: &FaceSpec, params: &[f32], sample_rate: f32, patched: &dyn Fn(&str) -> bool) -> Vec<usize> {
    let FaceDraw::ResponseCurve {
        responses,
        magnitude,
        every_response,
        ..
    } = face.draws
    else {
        return Vec::new();
    };
    let there = |index: &usize| !magnitude(params, *index, 1_000.0, sample_rate).is_nan();
    if every_response {
        return (0..responses.len()).filter(there).collect();
    }
    let chosen: Vec<usize> = (0..responses.len())
        .filter(|&i| patched(responses[i]))
        .filter(there)
        .collect();
    if chosen.is_empty() { vec![0] } else { chosen }
}

/// What a face shows now: its curves, its handles' places, and its spoken
/// line in sentences. `patched` says whether an output has a cable.
pub(crate) fn value(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    sample_rate: f32,
    patched: &dyn Fn(&str) -> bool,
) -> FaceValue {
    let params = &node.params;
    let mut curves = Vec::new();
    if let FaceDraw::ResponseCurve {
        responses,
        magnitude,
        range_db,
        ..
    } = face.draws
    {
        let height = |db: f32| ((db - range_db[0]) / (range_db[1] - range_db[0])).clamp(0.0, 1.0);
        for index in drawn(face, params, sample_rate, patched) {
            let last = (CURVE_POINTS - 1) as f32;
            let points: Vec<f32> = (0..CURVE_POINTS)
                .map(|i| {
                    let db = magnitude(params, index, axis_hz(i as f32 / last), sample_rate);
                    if db.is_finite() { height(db) } else { 0.0 }
                })
                .collect();
            // A module with one output needs no name on its one curve.
            let name = if d.outputs.len() > 1 {
                d.outputs
                    .iter()
                    .find(|p| p.name == responses[index])
                    .map_or(responses[index], |p| p.label)
                    .to_string()
            } else {
                String::new()
            };
            let label = feature(&points);
            let output = d.outputs.iter().position(|p| p.name == responses[index]).unwrap_or(0);
            curves.push(FaceCurve {
                name,
                output,
                points,
                label,
            });
        }
    }
    let handles = face
        .handles
        .iter()
        .map(|handle| {
            let shown = handle
                .params()
                .filter_map(|p| d.param_index(p))
                .any(|i| d.is_shown(i, params));
            let x = d.param_index(handle.along).map_or(0.0, |i| axis_position(params[i]));
            let y = match handle.across.and_then(|p| d.param_index(p)) {
                // The across parameter through its twin's own mapping.
                Some(i) => node.control_spec(i).map_or(0.0, |spec| {
                    crate::scene::control_position(WidgetKind::Knob, &spec, params[i])
                }),
                // On the curves drawn, at the handle's frequency: where a
                // crossover's two bands cross at its split, the higher.
                None => curves
                    .iter()
                    .map(|curve| height_at(&curve.points, x))
                    .reduce(f32::max)
                    .unwrap_or(0.5),
            };
            HandlePlace { x, y, shown }
        })
        .collect();
    let parts = spoken(d, face, node, &curves);
    FaceValue {
        curves,
        handles,
        line: parts.join(" "),
        parts,
    }
}

/// A curve's height at `x` on the axis, between its samples.
fn height_at(points: &[f32], x: f32) -> f32 {
    let Some(last) = points.len().checked_sub(1).filter(|&last| last > 0) else {
        return points.first().copied().unwrap_or(0.5);
    };
    let at = x.clamp(0.0, 1.0) * last as f32;
    let i = (at.floor() as usize).min(last - 1);
    let t = at - i as f32;
    points[i] + (points[i + 1] - points[i]) * t
}

/// Where a response's name sits: just above its pass band or its peak, at
/// its highest point, or, for a notch, over its dip (module-faces.md, SVF's
/// responses, F7). A notch is a curve whose two ends are near its top and
/// whose lowest point lies between them.
fn feature(points: &[f32]) -> [f32; 2] {
    let last = points.len().saturating_sub(1).max(1) as f32;
    let (high, top) = points.iter().enumerate().fold(
        (0, f32::MIN),
        |(at, best), (i, &y)| if y > best { (i, y) } else { (at, best) },
    );
    let (low, bottom) = points.iter().enumerate().fold(
        (0, f32::MAX),
        |(at, best), (i, &y)| if y < best { (i, y) } else { (at, best) },
    );
    let ends_high = points
        .first()
        .zip(points.last())
        .is_some_and(|(a, b)| top - a < 0.05 && top - b < 0.05);
    let dip = ends_high && low > 0 && low + 1 < points.len() && top - bottom > 0.2;
    let (at, y) = if dip { (low, top) } else { (high, top) };
    // A pass band's highest point can sit at the axis's end, where the name
    // would not fit, so it moves in a little.
    let x = (at as f32 / last).clamp(0.15, 0.85);
    [x, (y + 0.12).min(0.9)]
}

/// The spoken line in sentences: the name, then the responses drawn, then
/// the settings in the knobs' words (module-faces.md, rule 2; G8).
fn spoken(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, curves: &[FaceCurve]) -> Vec<String> {
    let mut parts = vec![format!("{}.", name(d, face, &node.params))];
    if d.outputs.len() > 1 && !curves.is_empty() {
        let names: Vec<String> = curves.iter().map(|c| c.name.to_lowercase()).collect();
        parts.push(format!("{}.", sentence_case(&join_and(&names))));
    }
    let settings = settings(d, face, node);
    if !settings.is_empty() {
        parts.push(format!("{}.", settings.join(", ")));
    }
    parts
}

/// Each shown handle parameter in its knob's words: "Cutoff 1.2 kHz",
/// "resonance 0.40" (G8: a face uses the same words as the knob).
pub(crate) fn settings(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> Vec<String> {
    face.handle_params()
        .filter_map(|param| d.param_index(param))
        .filter(|&i| d.is_shown(i, &node.params))
        .enumerate()
        .filter_map(|(n, i)| {
            let spec = node.spec(i)?;
            let label = if n == 0 {
                spec.label.to_string()
            } else {
                spec.label.to_lowercase()
            };
            Some(format!("{label} {}", crate::param::format(&spec, node.params[i])))
        })
        .collect()
}

/// "a", "a and b", "a, b, and c".
fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// `text` with its first letter capital.
fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

/// True when an output of module `id` named `output` has a cable.
pub(crate) fn is_patched(graph: &Graph, id: ModuleId, d: &ModuleDescriptor, output: &str) -> bool {
    let Some(port) = d.outputs.iter().position(|p| p.name == output) else {
        return false;
    };
    graph.cables().any(|(from, _)| from.module == id && from.port == port)
}

/// The band of one handle: from the knob's frequency to the one the module
/// uses, as places on the axis, or `None` when they are the same. `used`
/// is the module's reading in Hz: its `cutoff` display value, or the
/// modulated value of the parameter (module-faces.md, The band).
pub(crate) fn band(knob_hz: f32, used: Option<f32>) -> Option<[f32; 2]> {
    let used = used.filter(|hz| hz.is_finite() && *hz > 0.0)?;
    let (from, to) = (axis_position(knob_hz), axis_position(used));
    ((to - from).abs() > 1e-4).then_some([from, to])
}

/// The sentence that says what moves a handle's frequency now, and how
/// far: "Cutoff input and 1 assignment move the cutoff 1.2 to 1.8 kHz."
/// (module-faces.md, The band). `None` while nothing moves it.
pub(crate) fn band_sentence(
    graph: &Graph,
    id: ModuleId,
    node: &Node,
    along: usize,
    used: Option<f32>,
) -> Option<String> {
    let d = node.descriptor;
    let spec = node.spec(along)?;
    let knob = node.params[along];
    let used = used.filter(|hz| hz.is_finite() && (hz - knob).abs() > knob * 1e-3)?;
    let input = d
        .inputs
        .iter()
        .position(|p| p.name == spec.name)
        .is_some_and(|port| graph.cables().any(|(_, to)| to.module == id && to.port == port));
    let assignments = graph
        .assignments()
        .filter(|(_, a)| a.target == id && a.param == along && a.enabled)
        .count();
    let mut sources = Vec::new();
    if input {
        sources.push(format!("{} input", spec.label));
    }
    match assignments {
        0 => {}
        1 => sources.push("1 assignment".to_string()),
        n => sources.push(format!("{n} assignments")),
    }
    if sources.is_empty() {
        return None;
    }
    let verb = if sources.len() == 1 && !input && assignments == 1 || sources.len() == 1 && input {
        "moves"
    } else {
        "move"
    };
    let (low, high) = (knob.min(used), knob.max(used));
    Some(format!(
        "{} {verb} the {} {} to {}.",
        sentence_case(&sources.join(" and ")),
        spec.label.to_lowercase(),
        crate::param::format(&spec, low),
        crate::param::format(&spec, high),
    ))
}

impl crate::App {
    /// The face's whole line, with every live value as it is now: what S
    /// reads, and what the face's description holds before its closing
    /// sentence (module-faces.md, Reading a face's whole state).
    pub(crate) fn face_line(&self, module: u32, widget: usize) -> Option<String> {
        let controller = &self.session.controller;
        let graph = controller.graph();
        // A slot's tile draws its part's face under the slot's id.
        let id = self
            .session
            .hierarchy
            .slot(ModuleId(module))
            .and_then(|slot| slot.part)
            .map_or(ModuleId(module), ModuleId);
        let node = graph.node(id)?;
        let d = node.descriptor;
        let face = d.panel.widgets.get(widget)?.face_spec()?;
        let patched = |output: &str| is_patched(graph, id, d, output);
        let value = value(d, face, node, controller.config().sample_rate, &patched);
        let mut line = value.parts;
        let reading = self.session.lights.get(&(id.0, widget)).copied();
        for handle in face.handles {
            let Some(along) = d.param_index(handle.along) else {
                continue;
            };
            let used = if face.reads.is_empty() {
                controller.modulated(id, along)
            } else {
                reading
            };
            line.extend(band_sentence(graph, id, node, along, used));
        }
        Some(line.join(" "))
    }

    /// S on a focused face: its whole line, once, as a status a screen
    /// reader speaks (module-faces.md, Reading a face's whole state).
    pub(crate) fn read_face(&mut self, module: u32, widget: usize) {
        if let Some(line) = self.face_line(module, widget) {
            let now = self.clock.now();
            self.alerts.read_out(line, now);
        }
    }
}

#[cfg(test)]
mod tests;
