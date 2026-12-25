//! A state space face in its shape form: the still shape, from the
//! module's own arithmetic, and the words for what it is and where its
//! point is now (module-faces.md, The shape form). The path comes from the
//! module's paired probe, as an XY scope's trace does (`xy.rs`).

use super::number_line::said;
use kudelma_canvas::{FacePicture, FaceValue, HandlePlace, PathForm, ShapeLook, ShapeRun, StatePicture, Trace};
use kudelma_core::{FaceSpec, ModuleDescriptor, Node, StateDraw, StateLook, StatePath};

/// The canvas's form of a path.
pub(crate) fn form(path: StatePath) -> PathForm {
    match path {
        StatePath::Line => PathForm::Line,
        StatePath::Dots => PathForm::Dots,
        StatePath::Stairs => PathForm::Stairs,
    }
}

/// The canvas's look of a part of the shape.
fn look(look: StateLook) -> ShapeLook {
    match look {
        StateLook::Faint => ShapeLook::Faint,
        StateLook::Dots => ShapeLook::Dots,
        StateLook::Bright => ShapeLook::Bright,
        StateLook::Guide => ShapeLook::Guide,
    }
}

/// The face at these parameters: its name and mode, its handles, and its
/// shape, moved from the view's frame onto the plot's 0 to 1.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, draw: &StateDraw, node: &Node, key: u64) -> FaceValue {
    let view = draw.view_at(&node.params);
    let [low, high] = view.frame;
    let place = |v: f32| ((v - low) / (high - low)).clamp(0.0, 1.0);
    let runs = (draw.shape)(&node.params)
        .into_iter()
        .map(|run| ShapeRun {
            look: look(run.look),
            points: run.points.into_iter().map(|p| p.map(place)).collect(),
        })
        .collect();
    let handles = face.handles.iter().enumerate().filter_map(|(index, handle)| {
        let [x, y] = (draw.handle?)(&node.params, index).map(place);
        let shown = handle
            .params()
            .filter_map(|param| d.param_index(param))
            .any(|param| d.is_shown(param, &node.params));
        Some(HandlePlace {
            x,
            y,
            shown,
            lifted: None,
        })
    });
    let mut parts = vec![format!("{}.", super::name(d, face, &node.params))];
    let settings = super::settings(d, face, node);
    if !settings.is_empty() {
        parts.push(format!("{}.", settings.join(", ")));
    }
    FaceValue {
        line: parts.join(" "),
        key,
        parts,
        handles: handles.collect(),
        picture: FacePicture::StateSpace(StatePicture {
            signal: crate::scene::declared_signal(d, view.x),
            runs,
            // A handle that lifts a body moves round its pivot, so no bar.
            bars: (face.handles.iter())
                .map(|handle| handle.level && draw.tether.is_none())
                .collect(),
            tether: draw.tether.map(|start| start.map(place)),
            live: Vec::new(),
        }),
        ..FaceValue::default()
    }
}

/// The bright rule at the values the module plays, `live`, to draw dashed
/// over the one at the knobs', `set`; empty where the two are too close to
/// tell apart, under a thousandth of the face. `None` for a face whose shape
/// has no such rule (module-faces.md, The shape form).
pub(crate) fn live_points(draw: StateDraw, set: &[f32], live: &[f32]) -> Option<Vec<[f32; 2]>> {
    let rule = draw.rule?;
    let [low, high] = draw.view_at(set).frame;
    let place = |v: f32| ((v - low) / (high - low)).clamp(0.0, 1.0);
    let [solid, moved] = [set, live].map(|params| {
        let points = rule(params).into_iter().map(|p| p.map(place));
        points.collect::<Vec<_>>()
    });
    let same = solid.iter().zip(&moved).all(|(p, q)| (p[1] - q[1]).abs() < 1e-3);
    Some(if same { Vec::new() } else { moved })
}

/// Where the point is, in words: the place's name, then both coordinates,
/// "Left wing. X minus 0.40, Z 0.53.", or the coordinates alone where
/// the place has no name. Nothing before the module has run.
pub(crate) fn live_words(d: &ModuleDescriptor, draw: &StateDraw, params: &[f32], trace: Option<&Trace>) -> Vec<String> {
    let Some(&[across, up]) = trace.and_then(|trace| trace.points.last()) else {
        return Vec::new();
    };
    let view = draw.view_at(params);
    let [low, high] = view.frame;
    // A trace runs from 0 to 1 across and from -1 to 1 up.
    let now = [across, (up + 1.0) * 0.5].map(|v| low + v * (high - low));
    let label = |name: &'static str| d.outputs.iter().find(|p| p.name == name).map_or(name, |p| p.label);
    let mut words = Vec::new();
    let place = (draw.place)(params, now);
    if !place.is_empty() {
        words.push(format!("{place}."));
    }
    words.push(format!(
        "{} {}, {} {}.",
        label(view.x),
        said(now[0], 2),
        label(view.y),
        said(now[1], 2)
    ));
    words
}

#[cfg(test)]
mod tests;
