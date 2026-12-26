//! What a bar face draws, from the Transport's parameters and its `place`
//! and `running` display values (module-faces.md, The bar form), or from a
//! count's `steps` parameter and its `step` display (Counting steps), with
//! the pulse that goes through (Counting pulses).

use super::FaceReadings;
use kudelma_canvas::{BarLive, BarPicture, FacePicture, FaceValue, HandlePlace, HandleStop, bar};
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

/// The step, from 0, that a count of pulses lets through: its parameter, or
/// the last step where it is past it, as the module reads it.
fn fires_of(node: &Node, fires: &str, steps: usize) -> usize {
    let value = node
        .descriptor
        .param_index(fires)
        .and_then(|i| node.params.get(i))
        .copied()
        .unwrap_or(0.0);
    (value.round().max(0.0) as usize).min(steps.max(1) - 1)
}

/// Each handle's place and its stops, in handle order: the count's at the
/// row's end, which moves by its number's throw, since the row always fills
/// the face; and the pulse that goes through at the foot of its cell, with
/// a stop on each cell, while the cells stand in one row.
fn handles(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    picture: &BarPicture,
) -> (Vec<HandlePlace>, Vec<Vec<HandleStop>>) {
    let FaceDraw::Bar(BarDraw::Steps { fires, .. }) = face.draws else {
        return Default::default();
    };
    let Some(layout) = super::own_layout(d, face, &node.params) else {
        return Default::default();
    };
    let style = &kudelma_style::DARK;
    face.handles
        .iter()
        .map(|handle| {
            if fires != Some(handle.along) {
                return (bar::end_place(&layout, picture, style), Vec::new());
            }
            let cells = bar::cell_places(&layout, picture, style);
            let wide = layout.plot.width / picture.beats().max(1) as f32 >= style.faces.bar.handle_cell;
            match picture.fires.and_then(|fires| cells.get(fires)).filter(|_| wide) {
                Some(&place) => (place, super::stops(node, handle.along, cells)),
                None => (HandlePlace::default(), Vec::new()),
            }
        })
        .unzip()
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
        FaceDraw::Bar(BarDraw::Steps {
            steps,
            fires: Some(fires),
            ..
        }) => {
            let n = steps_of(node, steps);
            let fires = fires_of(node, fires, n);
            parts.push(if n == 1 {
                "Every pulse goes through.".to_string()
            } else {
                format!("{n} pulses, and pulse {} goes through.", fires + 1)
            });
            BarPicture::pulses(n, fires)
        }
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
    let (handles, stops) = handles(d, face, node, &picture);
    FaceValue {
        handles,
        stops,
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
        FaceDraw::Bar(BarDraw::Steps { step, steps, fires }) => {
            let read = read(id, widget, face, step, readings);
            let mut live = steps_live(read, steps_of(node, steps));
            // A count of pulses reads 0 until its first one.
            if fires.is_some() && read.is_none_or(|step| step < 0.5) {
                live.step = 0;
            }
            return live;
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
/// count, "Step 3." (Counting steps), and for pulses "Pulse 3 of 4.",
/// "Pulse 7." past the set count, or "Waiting for a clock." The still words say which one goes through.
pub(crate) fn live_words(face: &FaceSpec, live: &BarLive, beats: usize) -> String {
    let beat = live.beat + 1;
    if matches!(face.draws, FaceDraw::Bar(BarDraw::Steps { fires: Some(_), .. })) {
        return match live.step {
            0 => "Waiting for a clock.".to_string(),
            // Past the set count, as when modulation raises it, "of 4" is not
            // true, so the pulse stands alone.
            step if step > beats => format!("Pulse {step}."),
            step => format!("Pulse {step} of {beats}."),
        };
    }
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
