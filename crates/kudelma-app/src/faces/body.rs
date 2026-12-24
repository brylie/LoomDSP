//! A body face's picture and words, from its module's display values
//! (module-faces.md, The body form).

use super::FaceReadings;
use kudelma_canvas::{BodyPicture, FacePicture, FaceValue};
use kudelma_core::{FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node};

/// What a body face reads now.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct BodyNow {
    /// How far it swings, from 0 to 1.
    pub swing: f32,
    /// How long its note rings, in seconds; 0 before the module has run.
    pub rings: f32,
    /// How far the wires under a skin are thrown, from 0 to 1.
    pub rattle: f32,
    /// Where the hand or the stick is, from 0 at the left to 1 at the right. `None`
    /// before the module has run, and on one that no hand moves.
    pub moves: Option<f32>,
}

/// What module `id`'s body face, its widget `widget`, reads now.
pub(crate) fn now(
    id: ModuleId,
    widget: usize,
    d: &ModuleDescriptor,
    face: &FaceSpec,
    readings: &FaceReadings,
) -> BodyNow {
    let FaceDraw::Body {
        swing,
        rings,
        rattle,
        moves,
        ..
    } = face.draws
    else {
        return BodyNow::default();
    };
    // What falls to rest is last sent somewhere under half a step, so that is rest.
    let moving = |value: f32| if crate::lights::level(value) == 0 { 0.0 } else { value };
    let read = |name: &str| {
        let index = face.reads.iter().position(|read| *read == name)?;
        d.display_index(name)?;
        let value = readings.reads.get(&(id.0, widget, index)).copied()?;
        value.is_finite().then_some(value)
    };
    BodyNow {
        swing: read(swing).map_or(0.0, moving),
        rings: read(rings).unwrap_or(0.0),
        rattle: rattle.and_then(read).map_or(0.0, moving),
        moves: moves.and_then(read),
    }
}

/// The shape the canvas draws for `shape`.
fn shape(shape: kudelma_core::BodyShape) -> kudelma_canvas::BodyShape {
    match shape {
        kudelma_core::BodyShape::Bar => kudelma_canvas::BodyShape::Bar,
        kudelma_core::BodyShape::Tube => kudelma_canvas::BodyShape::Tube,
        kudelma_core::BodyShape::Bowl => kudelma_canvas::BodyShape::Bowl,
        kudelma_core::BodyShape::Tine => kudelma_canvas::BodyShape::Tine,
        kudelma_core::BodyShape::String => kudelma_canvas::BodyShape::String,
        kudelma_core::BodyShape::Skin { wires } => kudelma_canvas::BodyShape::Skin { wires },
        kudelma_core::BodyShape::Shell { beads } => kudelma_canvas::BodyShape::Shell { beads },
        kudelma_core::BodyShape::Bowed { bows, weight, turns } => {
            kudelma_canvas::BodyShape::Bowed { bows, weight, turns }
        }
    }
}

/// The words at the face's corner for what it reads `now`, or none before the module
/// has run. They follow a note's pitch, so they are a live value and not in the
/// picture.
pub(crate) fn corner(face: &FaceSpec, node: &Node, now: BodyNow) -> String {
    let FaceDraw::Body { words, .. } = face.draws else {
        return String::new();
    };
    match words(&node.params) {
        kudelma_core::BodyWords::Time(word) if now.rings > 0.0 => {
            let time = kudelma_core::seconds_text(f64::from(now.rings), None);
            format!("{word} {time}")
        }
        kudelma_core::BodyWords::Time(_) => String::new(),
        kudelma_core::BodyWords::Says(word) => word.to_string(),
        kudelma_core::BodyWords::Counts(count, what) => format!("{count} {what}"),
    }
}

/// What the spoken line adds to the face's value: its `corner` words, and which voice
/// it is when the module runs `voices` voices.
pub(crate) fn live_words(corner: &str, voices: u32) -> Vec<String> {
    let mut words = Vec::new();
    if !corner.is_empty() {
        words.push(format!("{corner}."));
    }
    if voices > 1 {
        words.push(super::VOICE_ONE.to_string());
    }
    words
}

/// The face's value: its picture, its handle, its readout, and the still part of its
/// spoken line in sentences. The swing, the rattle, and the hand are neither spoken
/// nor in the picture: they never hold still, so the overlay draws them.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Body {
        shape: of, place, glow, ..
    } = face.draws
    else {
        return FaceValue::default();
    };
    let params = &node.params;
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let shape = shape(of(params));
    let mut handles = Vec::new();
    let mut readouts = Vec::new();
    for handle in face.handles {
        let Some(index) = d.param_index(handle.along) else {
            continue;
        };
        let spec = &d.params[index];
        let shown = d.is_shown(index, params);
        handles.push(kudelma_canvas::body_handle_place(shape, place(params), shown));
        let words = super::value_words(spec, params[index]);
        if shown {
            parts.push(format!("{} {words}.", spec.label));
        }
        readouts.push((spec.label.to_string(), words));
    }
    let picture = BodyPicture {
        shape,
        place: place(params),
        glow: glow
            .and_then(|name| d.param_index(name))
            .map_or(0.0, |index| d.params[index].normalize(params[index])),
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    format!("{picture:?}").hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        readouts,
        picture: FacePicture::Body(picture),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
