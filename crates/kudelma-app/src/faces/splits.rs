//! A split picture's value: the module's dots, its handle at the control's
//! setting, and the line where modulation holds the control now
//! (module-faces.md, The split picture).

use kudelma_canvas::{FacePicture, FaceValue, HandlePlace, SplitsPicture};
use kudelma_core::{FaceSpec, ModuleDescriptor, Node, SplitsDraw};

/// Two places nearer than this along the picture are one: a tenth of a px
/// at 100% zoom.
const SAME: f32 = 1e-3;

/// Where the control the picture runs along stands at `params`, from 0 to 1.
fn place(d: &ModuleDescriptor, face: &FaceSpec, params: &[f32]) -> Option<f32> {
    let index = d.param_index(face.handles.first()?.along)?;
    Some(d.params[index].normalize(*params.get(index)?).clamp(0.0, 1.0))
}

/// The face at these parameters: its dots, its handle at the foot, and its
/// words, the name and mode, then the control's value.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, draw: &SplitsDraw, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let params = &node.params;
    let dots = (draw.dots)(params);
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let along = face.handles.first().and_then(|handle| d.param_index(handle.along));
    if let Some(index) = along {
        let spec = &d.params[index];
        parts.push(format!("{} {}.", spec.label, super::value_words(spec, params[index])));
    }
    let x = place(d, face, params);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    x.map(f32::to_bits).hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles: vec![HandlePlace {
            x: x.unwrap_or_default(),
            y: 0.0,
            shown: x.is_some() && !dots.is_empty(),
            lifted: None,
        }],
        picture: FacePicture::Splits(SplitsPicture {
            signal: crate::scene::declared_signal(d, draw.output),
            dots,
            live: Vec::new(),
        }),
        ..FaceValue::default()
    }
}

/// The upright line at the `live` parameter values, from its foot to its
/// top: what the face draws dashed while its control is modulated. Empty
/// when it stands at the set value.
pub(crate) fn live_points(d: &ModuleDescriptor, face: &FaceSpec, set: &[f32], live: &[f32]) -> Vec<[f32; 2]> {
    match (place(d, face, set), place(d, face, live)) {
        (Some(set), Some(live)) if (set - live).abs() >= SAME => vec![[live, 0.0], [live, 1.0]],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
