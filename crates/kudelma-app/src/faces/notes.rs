//! A note picture's bars and words, from its module's own functions
//! (module-faces.md, The note picture).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use kudelma_canvas::{FacePicture, FaceValue, HandlePlace, LEVELS, NoteMark, NotesPicture, StepMarks};
use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::{
    Controller, FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node, NoteBar, NotesDraw, NotesInput, Tempo,
};

/// An octave, in the units of a pitch.
const OCTAVE: f32 = 0.1;

/// How far a pitch may lie from a C and still be on it: a hundredth of a
/// cent.
const ON_C: f32 = 1e-6;

/// What a note picture reads of the patch around its module.
#[derive(Debug, Clone)]
pub(crate) struct Around {
    /// The tempo and the bar.
    pub(crate) tempo: Tempo,
    /// The patch's tuning.
    pub(crate) tuning: Tuning,
    /// The patch's active scale.
    pub(crate) scale: Scale,
    /// Frames a second.
    pub(crate) sample_rate: f32,
    /// What the module reports of itself, for a picture that draws it. Empty
    /// draws the example.
    pub(crate) playing: Playing,
}

/// What a module holds and plays now, as its picture draws it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Playing {
    /// The module's read-out (telemetry.md, Module read-outs).
    pub(crate) words: Vec<u32>,
    /// True where the steps before the one that plays fade: not with reduced
    /// motion.
    pub(crate) fades: bool,
}

impl Playing {
    /// What module `id`, whose face is `face`, reports now. Empty for a
    /// picture that reads no read-out.
    pub(crate) fn now(controller: &Controller, id: ModuleId, face: &FaceSpec, fades: bool) -> Self {
        let mut words = vec![0; readout_len(face)];
        // It answers whether the words are new, not whether there are any: a
        // module that has not reported leaves the zeros, which hold no note.
        controller.readout(id, &mut words);
        Self { words, fades }
    }

    /// True while the module holds notes. Its picture then moves because the
    /// module plays, so it is a live value.
    pub(crate) fn holds(&self) -> bool {
        self.words.first().is_some_and(|&held| held > 0)
    }
}

/// How many words of read-out the picture `face` draws.
pub(crate) fn readout_len(face: &FaceSpec) -> usize {
    match face.draws {
        FaceDraw::Notes(draw) => draw.readout,
        _ => 0,
    }
}

impl Around {
    /// What `controller`'s patch is now, at `tempo`.
    pub(crate) fn now(controller: &Controller, tempo: Tempo) -> Self {
        let (tuning, scale) = crate::chord_lists::patch_scale(controller);
        Self {
            tempo,
            tuning,
            scale,
            sample_rate: controller.config().sample_rate,
            playing: Playing::default(),
        }
    }

    /// The same patch, with what the module itself reports.
    pub(crate) fn with(self, playing: Playing) -> Self {
        Self { playing, ..self }
    }

    /// A patch with no Scale and Tuning module, at `tempo` and
    /// `sample_rate`.
    pub(crate) fn plain(tempo: Tempo, sample_rate: f32) -> Self {
        let tables = kudelma_core::ScaleTables::DEFAULT;
        Self {
            tempo,
            tuning: tables.tuning,
            scale: *tables.view(0).scale,
            sample_rate,
            playing: Playing::default(),
        }
    }

    /// What the picture of `node` at the settings `params` is worked out
    /// from.
    fn input<'a>(&'a self, draw: &NotesDraw, node: &Node, params: &'a [f32]) -> NotesInput<'a> {
        NotesInput {
            params,
            tempo: self.tempo,
            tuning: &self.tuning,
            patch_scale: self.scale,
            own_scale: own_scale(draw, node),
            sample_rate: self.sample_rate,
            held: None,
            readout: &self.playing.words,
        }
    }
}

/// The module's own scale, with every note in until its slot is edited.
fn own_scale(draw: &NotesDraw, node: &Node) -> Scale {
    let slot = draw
        .own_scale
        .and_then(|name| node.descriptor.data.iter().position(|data| data.name == name));
    let bits = match slot.and_then(|slot| node.data(slot)) {
        Some(kudelma_core::SlotData::Pattern(pattern)) => crate::chord_lists::own_bits(pattern),
        _ => u64::MAX,
    };
    Scale::new(0, bits)
}

/// How long the time axis of `node`'s picture is, in seconds: what a drag
/// holds it at.
pub(crate) fn seconds(draw: &NotesDraw, node: &Node, around: &Around) -> f32 {
    let input = around.input(draw, node, &node.params);
    input.seconds((draw.picture)(&input).span)
}

/// Where the handle of `node`'s picture stands at the settings `live`, as
/// one point in seconds. Empty when it is where it is set.
pub(crate) fn live_points(draw: &NotesDraw, node: &Node, live: &[f32], around: &Around) -> Vec<[f32; 2]> {
    let place = |params: &[f32]| {
        let input = around.input(draw, node, params);
        (draw.picture)(&input).handle.map(|place| input.seconds(place.at))
    };
    match (place(&node.params), place(live)) {
        (Some(set), Some(now)) if set != now => vec![[now, 0.0]],
        _ => Vec::new(),
    }
}

/// What the spoken line adds while an assignment moves the handle's
/// parameter: what it is now, "Time is 45 ms now.", where that differs from
/// what is set.
pub(crate) fn live_words(face: &FaceSpec, node: &Node, live: &[f32]) -> Option<String> {
    let d = node.descriptor;
    let index = face
        .handles
        .iter()
        .filter_map(|handle| d.param_index(handle.along))
        .find(|&index| d.is_shown(index, &node.params))?;
    let spec = node.spec(index)?;
    let words = |value: f32| super::value_words(&spec, value);
    let (set, now) = (words(node.params[index]), words(live[index]));
    (set != now).then(|| format!("{} is {now} now.", spec.label))
}

/// True when the picture of `node` follows the tempo: when the handle on a
/// note length shows.
pub(crate) fn follows_tempo(face: &FaceSpec, node: &Node) -> bool {
    let d = node.descriptor;
    matches!(face.draws, FaceDraw::Notes(_))
        && face
            .handles
            .iter()
            .filter_map(|handle| d.param_index(handle.along))
            .any(|index| !d.params[index].options.choices.is_empty() && d.is_shown(index, &node.params))
}

/// The pitches at the two ends of the axis: the whole octaves, from C to C,
/// that hold every one of `pitches`. A lone C takes an octave on each side,
/// so it stands in the middle.
fn octaves(pitches: impl Iterator<Item = f32>) -> [f32; 2] {
    let (low, high) = pitches.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), pitch| {
        (low.min(pitch), high.max(pitch))
    });
    if low > high {
        return [-OCTAVE, OCTAVE];
    }
    let bottom = ((low + ON_C) / OCTAVE).floor();
    let top = ((high - ON_C) / OCTAVE).ceil();
    if top > bottom {
        [bottom * OCTAVE, top * OCTAVE]
    } else {
        [(bottom - 1.0) * OCTAVE, (bottom + 1.0) * OCTAVE]
    }
}

/// The face's value: its bars on their axes, its handles, and its words.
/// `held` is the time axis's length in seconds while a drag holds it, so the
/// axis does not move under the pointer.
pub(crate) fn value(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    around: &Around,
    held: Option<f32>,
) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let FaceDraw::Notes(draw) = face.draws else {
        return FaceValue::default();
    };
    let params = &node.params;
    let mut input = around.input(&draw, node, params);
    input.held = held.map(|seconds| input.frames(f64::from(seconds)));
    let picture = (draw.picture)(&input);
    let seconds = held.unwrap_or_else(|| input.seconds(picture.span));
    let along = |frames: u64| input.seconds(frames) / seconds;
    let run = picture.run.as_ref();
    // A run shows moves away from one pitch, so it brings its own axis. A
    // scale with nowhere to move to has none.
    let [low, high] = run
        .map(|run| [run.lowest, run.highest])
        .filter(|[low, high]| low < high)
        .unwrap_or_else(|| octaves(picture.notes_in.iter().chain(&picture.notes_out).map(|note| note.pitch)));
    // Its columns take the bottom of the plot.
    let floor = if run.is_some() { LEVELS } else { 0.0 };
    let height = |pitch: f32| floor + (1.0 - floor) * (pitch - low) / (high - low);
    let mark = |note: &NoteBar, row: f32| NoteMark {
        from: along(note.start),
        to: note.end.map(along),
        y: if draw.rows { row } else { height(note.pitch) },
        // The columns of a run say its velocities.
        velocity: if run.is_some() { 1.0 } else { note.velocity },
    };
    let handles: Vec<HandlePlace> = face
        .handles
        .iter()
        .map(|handle| {
            let shown = d.param_index(handle.along).is_some_and(|i| d.is_shown(i, params));
            picture.handle.map_or_else(HandlePlace::default, |place| HandlePlace {
                x: along(place.at),
                y: if draw.rows { 0.0 } else { height(place.pitch) },
                shown,
            })
        })
        .collect();
    let choices = face
        .handles
        .iter()
        .map(|handle| {
            let spec = d.param_index(handle.along).and_then(|i| d.params.get(i));
            match (draw.choice_place, spec) {
                (Some(place), Some(spec)) => (0..spec.options.choices.len())
                    .map(|index| (place(params, around.tempo, index) / f64::from(seconds)) as f32)
                    .collect(),
                _ => Vec::new(),
            }
        })
        .collect();
    let words = (draw.words)(&input, &picture);
    let parts = super::taps::sentences(&words.line);
    let shown = NotesPicture {
        notes_in: picture.notes_in.iter().map(|note| mark(note, 1.0)).collect(),
        notes_out: picture.notes_out.iter().map(|note| mark(note, 0.0)).collect(),
        levels: run.map(|run| run.levels.clone()).unwrap_or_default(),
        steps: picture.steps.map(|steps| StepMarks {
            divide: along(steps.divide),
            now: steps.now,
            fades: around.playing.fades,
        }),
        rows: draw.rows,
        goes_on: picture.goes_on,
        seconds,
        live: Vec::new(),
        readout: words.readout,
        // An axis of steps has no length in time: its readout counts them.
        span: if picture.steps.is_some() {
            String::new()
        } else {
            super::taps::end_label(seconds)
        },
    };
    // Working the bars out is cheap, so the key is the picture itself: it
    // changes when what is drawn or said does, and at no other time.
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    format!("{shown:?}{handles:?}{choices:?}{parts:?}").hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        choices,
        picture: FacePicture::Notes(shown),
        ..FaceValue::default()
    }
}

/// Pairs of handles that take each other's place, by index in the face's
/// handles: each hidden handle and the one shown at `values`, which takes
/// its focus. A module with a handle for each mode shows one at a time.
/// Empty for any other face.
pub(crate) fn alternates(d: &ModuleDescriptor, face: &FaceSpec, values: &[f32]) -> Vec<(usize, usize)> {
    if !matches!(face.draws, FaceDraw::Notes(_)) {
        return Vec::new();
    }
    let shown = |handle: &kudelma_core::Handle| {
        d.param_index(handle.along)
            .is_some_and(|index| d.is_shown(index, values))
    };
    let Some(to) = face.handles.iter().position(shown) else {
        return Vec::new();
    };
    (0..face.handles.len())
        .filter(|&from| from != to)
        .map(|from| (from, to))
        .collect()
}

/// The parameters of `node` at the values the module plays now, or `None`
/// when no assignment moves one.
pub(crate) fn live_params(controller: &Controller, id: ModuleId, node: &Node) -> Option<Vec<f32>> {
    let mut live = None;
    for index in 0..node.params.len() {
        let moved = controller
            .modulated(id, index)
            .and_then(|position| Some(node.spec(index)?.denormalize(position)));
        if let Some(value) = moved {
            live.get_or_insert_with(|| node.params.clone())[index] = value;
        }
    }
    live
}

#[cfg(test)]
mod tests;
