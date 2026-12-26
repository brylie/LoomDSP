//! A slice face's picture and words, from its module's read-out
//! (module-faces.md, The slice form; telemetry.md, Module read-outs).
//! Stutter draws it.

use crate::motion::{Gate, STEP};
use kudelma_canvas::{FacePicture, FaceValue, HandlePlace, SliceLive, SliceStage, slice_place};
use kudelma_core::{
    Controller, FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node, SLICE_AFTER, SLICE_BEFORE, SliceDraw, SliceMode,
    SliceState, Tempo, slice_scale,
};
use std::collections::BTreeMap;
use std::time::Instant;

/// The shortest axis, in seconds, whose recent sound scrolls. On a shorter
/// one all of it would be new every few frames, which flickers, so it steps
/// every 250 ms at every motion setting (module-faces.md, The slice form).
const SCROLLS: f32 = 1.0;

/// What `face` draws, if it is a slice face.
fn draw_of(face: &FaceSpec) -> Option<SliceDraw> {
    match face.draws {
        FaceDraw::Slice(draw) => Some(draw),
        _ => None,
    }
}

/// What module `id` publishes now, or a face at rest before its first
/// read-out.
pub(crate) fn state_now(controller: &Controller, id: ModuleId) -> SliceState {
    let mut words = [0; SliceState::WORDS];
    controller.readout(id, &mut words);
    SliceState::read(&words)
}

/// The axis after the slice's start, in seconds: the module's while it
/// holds a slice, and else the first that holds the next slice.
pub(crate) fn axis(draw: &SliceDraw, state: &SliceState, params: &[f32], tempo: Tempo) -> f32 {
    if state.mode == SliceMode::Listening {
        slice_scale((draw.seconds)(params, tempo))
    } else {
        state.scale
    }
}

/// The still part of the face on an axis of `axis` seconds: its handles,
/// its readouts, and its words in sentences.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node, tempo: Tempo, axis: f32) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let Some(draw) = draw_of(face) else {
        return FaceValue::default();
    };
    let params = &node.params;
    let at = |params: &[f32]| slice_place((draw.seconds)(params, tempo) / axis);
    let x = at(params);
    // Both handles are the slice's length, so both read "Length".
    let label = face
        .handles
        .first()
        .and_then(|handle| d.param_index(handle.along))
        .map_or("", |index| d.params[index].label);
    let mut parts = vec![format!("{}.", super::name(d, face, params))];
    let mut handles = Vec::new();
    let mut readouts = Vec::new();
    let mut choices = Vec::new();
    for handle in face.handles {
        let Some(index) = d.param_index(handle.along) else {
            continue;
        };
        let spec = &d.params[index];
        let shown = d.is_shown(index, params);
        handles.push(HandlePlace {
            x,
            y: 0.0,
            shown,
            lifted: None,
        });
        let mut words = super::value_words(spec, params[index]);
        // A note says its time too, as on the taps faces.
        if !spec.options.choices.is_empty() {
            let time = kudelma_core::seconds_text(f64::from((draw.seconds)(params, tempo)), None);
            words = format!("{words}, {time}");
        }
        if shown {
            parts.push(format!("{label} {words}."));
        }
        readouts.push((label.to_string(), words));
        // Where each note's own length falls, so a drag snaps to the
        // nearest (module-faces.md, A choice as a handle's twin).
        let mut with = params.to_vec();
        choices.push(
            (0..spec.options.choices.len())
                .map(|choice| {
                    with[index] = choice as f32;
                    at(&with)
                })
                .collect(),
        );
    }
    parts.push((draw.spoken)(params).to_string());
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    x.to_bits().hash(&mut hasher);
    axis.to_bits().hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles,
        readouts,
        choices,
        picture: FacePicture::Slice,
        ..FaceValue::default()
    }
}

/// What the module does now, for the bracket and the words.
fn stage(mode: SliceMode) -> SliceStage {
    match mode {
        SliceMode::Listening => SliceStage::Listening,
        SliceMode::Catching => SliceStage::Catching,
        SliceMode::Repeating => SliceStage::Repeating,
    }
}

/// What the spoken line adds of the module's state: "Repeating."
pub(crate) fn live_words(state: &SliceState) -> String {
    format!("{}.", stage(state.mode).word())
}

/// The moving part of the face: `state` on an axis of `axis` seconds. The
/// next slice lasts `seconds`, which the bracket shows until one is caught.
/// With reduced motion there is no playhead.
pub(crate) fn live(state: &SliceState, seconds: f32, axis: f32, reduced: bool) -> SliceLive {
    let listening = state.mode == SliceMode::Listening;
    let columns = if listening {
        &state.columns[..SLICE_BEFORE]
    } else {
        &state.columns[..]
    };
    SliceLive {
        stage: stage(state.mode),
        columns: columns.to_vec(),
        before: SLICE_BEFORE,
        step: state.scale / axis / SLICE_AFTER as f32,
        end: if listening { seconds } else { state.length } / axis,
        head: (!listening && !reduced).then_some(state.head / axis),
        backward: state.backward,
        speed: state.speed,
    }
}

/// The picture one slice face shows, held between its steps.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SliceStep {
    gate: Gate,
    shown: Option<SliceState>,
}

impl SliceStep {
    /// The state to show at `at`, after a read of `now`. The sound's columns
    /// step every 250 ms with reduced motion, and while the module listens
    /// on an axis under [`SCROLLS`]; a new mode or axis shows at once, and
    /// so does the last picture of a face that no longer moves.
    fn take(&mut self, now: SliceState, (reduced, moving): (bool, bool), at: Instant) -> SliceState {
        let steps = reduced || (now.mode == SliceMode::Listening && now.scale < SCROLLS);
        let boundary = self.gate.open(at, STEP);
        let shown = match self.shown {
            Some(shown) if steps && moving && !boundary && (shown.mode, shown.scale) == (now.mode, now.scale) => {
                SliceState {
                    columns: shown.columns,
                    ..now
                }
            }
            _ => now,
        };
        self.shown = Some(shown);
        shown
    }
}

/// Every slice face's step, by (module, widget).
pub(crate) type SliceSteps = BTreeMap<(u32, usize), SliceStep>;

/// Each slice face of the patch: its module and widget.
fn faces(controller: &Controller) -> impl Iterator<Item = (ModuleId, usize, SliceDraw, &'static FaceSpec)> + '_ {
    controller.graph().nodes().filter_map(|(id, node)| {
        let (widget, face) = node.descriptor.face()?;
        Some((id, widget, draw_of(face)?, face))
    })
}

impl crate::App {
    /// True while the picture of the slice face at `widget` of module `id`
    /// moves, as its display value says.
    fn slice_moves(&self, id: ModuleId, widget: usize, draw: &SliceDraw, face: &FaceSpec) -> bool {
        face.reads
            .iter()
            .position(|read| *read == draw.moving)
            .and_then(|read| self.session.lights.get(&(id.0, widget, read)))
            .is_some_and(|moving| *moving > 0.0)
    }

    /// True while a slice face on screen moves, so the app asks for frames.
    pub(crate) fn a_slice_moves(&self) -> bool {
        let shown = self.session.seen.controls();
        let scope = crate::scene::LiveScope::of(shown.as_deref());
        faces(&self.session.controller).any(|(id, widget, draw, face)| {
            scope.takes(id, &self.session.hierarchy) && self.slice_moves(id, widget, &draw, face)
        })
    }

    /// Reads every slice face's state, and gives what each shows at `now`.
    pub(crate) fn step_slices(&mut self, now: Instant) -> BTreeMap<(u32, usize), SliceState> {
        let reduced = self.motion_reduced();
        let read: Vec<_> = faces(&self.session.controller)
            .map(|(id, widget, draw, face)| {
                let state = state_now(&self.session.controller, id);
                ((id.0, widget), state, self.slice_moves(id, widget, &draw, face))
            })
            .collect();
        let steps = &mut self.session.slice_steps;
        steps.retain(|key, _| read.iter().any(|(face, ..)| face == key));
        read.into_iter()
            .map(|(key, state, moving)| {
                let shown = steps.entry(key).or_default().take(state, (reduced, moving), now);
                (key, shown)
            })
            .collect()
    }

    /// Moves the slice faces on a live frame, with nothing else filled.
    pub(crate) fn update_slices(&mut self, now: Instant) {
        let states = self.step_slices(now);
        if states.is_empty() {
            return;
        }
        let reduced = self.motion_reduced();
        let session = &mut self.session;
        for ((module, widget), state) in &states {
            let id = ModuleId(*module);
            let Some(node) = session.controller.graph().node(id) else {
                continue;
            };
            let Some(face) = node.descriptor.panel.widgets.get(*widget).and_then(|w| w.face_spec()) else {
                continue;
            };
            let held = session.gestures.held_axes().get(&(*module, *widget)).copied();
            crate::scene::fill_slice(
                &mut session.values,
                (&session.controller, &session.hierarchy),
                (id, node, *widget, face),
                state,
                held,
                reduced,
            );
        }
    }
}

#[cfg(test)]
mod tests;
