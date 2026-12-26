//! A rows face's picture and words, from its module's read-out and the step
//! it is on (module-faces.md, The rows form; telemetry.md, Module
//! read-outs). Growing Pattern draws it.

use super::FaceReadings;
use kudelma_canvas::{BarLive, FacePicture, FaceValue, RowsPicture};
use kudelma_core::{
    Controller, FaceDraw, FaceSpec, MAX_READOUT, ModuleDescriptor, ModuleId, Node, RowsDraw, RowsState,
};

/// The rows module `id` has grown, or none before it has run. Its own count
/// of steps is kept only while an assignment moves it: a setting is known at
/// once, and the read-out still has the count from before the edit then.
pub(crate) fn state_now(controller: &Controller, id: ModuleId, draw: &RowsDraw) -> RowsState {
    let mut read = vec![0; draw.words.min(MAX_READOUT)];
    controller.readout(id, &mut read);
    let state = (draw.rows)(&read);
    let graph = controller.graph();
    let param = graph.node(id).and_then(|node| node.descriptor.param_index(draw.steps));
    let moved = graph
        .assignments()
        .any(|(_, a)| a.enabled && a.target == id && Some(a.param) == param);
    RowsState {
        steps: if moved { state.steps } else { 0 },
        ..state
    }
}

/// How many steps a row has: those the module plays where it says so, else
/// its setting ([`state_now`]).
fn steps(node: &Node, draw: &RowsDraw, state: &RowsState) -> usize {
    if state.steps > 0 {
        return state.steps as usize;
    }
    let set = node.descriptor.param_index(draw.steps).and_then(|i| node.params.get(i));
    // `max` first, so NaN gives 1.
    set.map_or(1, |steps| steps.round().max(1.0) as usize)
        .min(kudelma_core::ROW_STEPS)
}

/// "Live steps: 1, 4, 5.", or "No live steps.": the row that plays.
fn live_steps(picture: &RowsPicture) -> String {
    let live: Vec<String> = (0..picture.steps)
        .filter(|step| picture.plays(*step))
        .map(|step| (step + 1).to_string())
        .collect();
    match live.len() {
        0 => "No live steps.".to_string(),
        _ => format!("Live steps: {}.", live.join(", ")),
    }
}

/// The face's still picture and its words: its name, how many steps a row
/// has, and which of them are live in the row that plays.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, state: &RowsState) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Rows(draw) = face.draws else {
        return FaceValue::default();
    };
    let picture = RowsPicture {
        steps: steps(node, &draw, state),
        rows: state.rows[..state.count.min(kudelma_core::FACE_ROWS)].to_vec(),
    };
    let parts = vec![
        format!("{}.", super::name(d, face, &node.params)),
        if picture.steps == 1 {
            "1 step.".to_string()
        } else {
            format!("{} steps.", picture.steps)
        },
        live_steps(&picture),
    ];
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    picture.rows.hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        picture: FacePicture::Rows(picture),
        ..FaceValue::default()
    }
}

/// The step that plays, for the overlay: 0 before the first.
pub(crate) fn live(id: ModuleId, widget: usize, face: &FaceSpec, readings: &FaceReadings) -> BarLive {
    let read = readings.reads.get(&(id.0, widget, 0)).copied();
    let step = match face.draws {
        FaceDraw::Rows(_) => read.filter(|step| step.is_finite()).unwrap_or(0.0),
        _ => 0.0,
    };
    BarLive {
        step: step.round().max(0.0) as usize,
        ..BarLive::default()
    }
}

/// The spoken line's live part: "On step 7.", or "Waiting for the first
/// step.".
pub(crate) fn live_words(live: &BarLive) -> String {
    match live.step {
        0 => "Waiting for the first step.".to_string(),
        step => format!("On step {step}."),
    }
}

/// A rows face's whole line: its rows' words, the step it is on, and that
/// it shows voice 1 where the module has more (module-faces.md, Reading a
/// face's whole state).
pub(crate) fn whole_line(
    controller: &Controller,
    (id, node, widget, face): (ModuleId, &Node, usize, &FaceSpec),
    draw: &RowsDraw,
    readings: &FaceReadings,
) -> String {
    let state = state_now(controller, id, draw);
    let mut line = vec![
        value(node.descriptor, face, node, &state).line,
        live_words(&live(id, widget, face, readings)),
    ];
    if super::voices(controller, id) > 1 {
        line.push(super::VOICE_ONE.to_string());
    }
    line.join(" ")
}

#[cfg(test)]
mod tests;
