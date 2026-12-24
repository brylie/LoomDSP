//! What a bar face draws, from the Transport's parameters and its `place`
//! and `running` display values (module-faces.md, The bar form), or from a
//! count's `steps` parameter and its `step` display (Counting steps).

use super::FaceReadings;
use kudelma_canvas::{BarLive, BarPicture, FacePicture, FaceValue};
use kudelma_core::{BarDraw, FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node};

/// The time signature a bar face's module plays: the Transport's own
/// settings, as the engine takes them.
fn signature(node: &Node) -> kudelma_core::TimeSignature {
    kudelma_modules::transport::settings_of(&node.params).1
}

/// The count of a bar face that counts steps: its count parameter, from 1.
fn steps_of(node: &Node, steps: &str) -> usize {
    let value = node
        .descriptor
        .param_index(steps)
        .and_then(|i| node.params.get(i))
        .copied()
        .unwrap_or(1.0);
    // `max` first, so NaN gives 1.
    value.round().max(1.0) as usize
}

/// How many cells the face draws: the beats of the bar, or the steps.
pub(crate) fn beats(face: &FaceSpec, node: &Node) -> usize {
    match face.draws {
        FaceDraw::Bar(BarDraw::Steps { steps, .. }) => steps_of(node, steps),
        _ => signature(node).numerator.max(1) as usize,
    }
}

/// The still picture and its words: one cell for each beat, grouped as the
/// time signature counts them, or each step, in rows of 16 grouped by 4,
/// and the face's name, with the count for steps.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let mut parts = vec![format!("{}.", super::name(d, face, &node.params))];
    let picture = match face.draws {
        FaceDraw::Bar(BarDraw::Steps { steps, .. }) => {
            let n = steps_of(node, steps);
            parts.push(if n == 1 {
                "1 step.".to_string()
            } else {
                format!("{n} steps.")
            });
            BarPicture::steps(n)
        }
        _ => {
            let signature = signature(node);
            BarPicture {
                starts: (0..signature.numerator)
                    .map(|beat| signature.starts_group(beat))
                    .collect(),
                ..BarPicture::default()
            }
        }
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    picture.starts.hash(&mut hasher);
    picture.row.hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        picture: FacePicture::Bar(picture),
        ..FaceValue::default()
    }
}

/// Display value `name`, as the face read it, if it read it.
fn read(id: ModuleId, widget: usize, face: &FaceSpec, name: &str, readings: &FaceReadings) -> Option<f32> {
    let index = face.reads.iter().position(|read| *read == name)?;
    let value = readings.reads.get(&(id.0, widget, index)).copied()?;
    value.is_finite().then_some(value)
}

/// Where the transport is, for the overlay: the bar from 1, the beat from
/// 0 at most the last cell, and how far through it. With motion reduced
/// the beat is filled whole. Before any reading it stands at bar 1, beat 1.
pub(crate) fn live(id: ModuleId, widget: usize, face: &FaceSpec, node: &Node, readings: &FaceReadings) -> BarLive {
    let (place, running) = match face.draws {
        FaceDraw::Bar(BarDraw::Transport { place, running, .. }) => (place, running),
        FaceDraw::Bar(BarDraw::Steps { step, steps }) => {
            return steps_live(read(id, widget, face, step, readings), steps_of(node, steps));
        }
        _ => return BarLive::default(),
    };
    let beats = signature(node).numerator.max(1) as usize;
    let place = read(id, widget, face, place, readings).unwrap_or(0.0).max(0.0);
    let running = read(id, widget, face, running, readings).is_some_and(|value| value >= 0.5);
    let bar = place.floor();
    let into_bar = f64::from(place - bar) * beats as f64;
    let beat = (into_bar.floor() as usize).min(beats - 1);
    // With motion reduced the beat is drawn whole, so only a new beat, at
    // the first 250 ms step after it starts, changes what the row shows.
    let fill = if readings.reduced {
        1.0
    } else {
        (into_bar - beat as f64).clamp(0.0, 1.0) as f32
    };
    BarLive {
        bar: bar as u32 + 1,
        beat,
        fill,
        running,
        whole: readings.reduced,
        step: 0,
    }
}

/// Where a count is, for the overlay: the step now, counted from 1 in
/// `step`, as a cell from 0, a step past the count on the last cell while
/// the words keep the exact step. A
/// count has no movement inside a step, so the step is filled whole with
/// its white edge, at every motion setting (module-faces.md, Counting
/// steps). Before any reading it stands on the first step.
fn steps_live(step: Option<f32>, steps: usize) -> BarLive {
    // `max` first, so a reading under 1 gives the first step.
    let step = step.map_or(1.0, |step| step.round().max(1.0)) as usize;
    BarLive {
        bar: 1,
        beat: (step - 1).min(steps.max(1) - 1),
        fill: 1.0,
        running: true,
        whole: true,
        step,
    }
}

/// The spoken line's live part: "Bar 12, beat 3 of 4." or, stopped,
/// "Stopped at bar 12, beat 3 of 4." (module-faces.md, The bar form); for a
/// count, "Step 3." (Counting steps).
pub(crate) fn live_words(face: &FaceSpec, live: &BarLive, beats: usize) -> String {
    let beat = live.beat + 1;
    if matches!(face.draws, FaceDraw::Bar(BarDraw::Steps { .. })) {
        return format!("Step {}.", live.step.max(beat));
    }
    if live.running {
        format!("Bar {}, beat {beat} of {beats}.", live.bar)
    } else {
        format!("Stopped at bar {}, beat {beat} of {beats}.", live.bar)
    }
}

#[cfg(test)]
mod tests;
