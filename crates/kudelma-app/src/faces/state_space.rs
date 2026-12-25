//! A state space face in its shape form: the still shape, from the
//! module's own arithmetic, and the words for what it is and where its
//! point is now (module-faces.md, The shape form). The path comes from the
//! module's paired probe, as an XY scope's trace does (`xy.rs`).

use super::number_line::said;
use kudelma_canvas::{FacePicture, FaceValue, StatePicture, Trace};
use kudelma_core::{FaceSpec, ModuleDescriptor, Node, StateDraw};

/// The face at these parameters: its name and mode, and its shape, moved
/// from the outputs' -1 to 1 onto the plot's 0 to 1.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, draw: &StateDraw, node: &Node, key: u64) -> FaceValue {
    let view = draw.view_at(&node.params);
    let place = |v: f32| (v.clamp(-1.0, 1.0) + 1.0) * 0.5;
    let runs = (draw.shape)(&node.params)
        .into_iter()
        .map(|run| run.into_iter().map(|[x, y]| [place(x), place(y)]).collect())
        .collect();
    let parts = vec![format!("{}.", super::name(d, face, &node.params))];
    FaceValue {
        line: parts.join(" "),
        key,
        parts,
        picture: FacePicture::StateSpace(StatePicture {
            signal: crate::scene::declared_signal(d, view.x),
            runs,
            dots: view.dots,
        }),
        ..FaceValue::default()
    }
}

/// Where the point is, in words: the place's name, then both coordinates,
/// "Left wing. X minus 0.40, Z 0.53." Nothing before the module has run.
pub(crate) fn live_words(d: &ModuleDescriptor, draw: &StateDraw, params: &[f32], trace: Option<&Trace>) -> Vec<String> {
    let Some(&[across, up]) = trace.and_then(|trace| trace.points.last()) else {
        return Vec::new();
    };
    let now = [across * 2.0 - 1.0, up];
    let view = draw.view_at(params);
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
