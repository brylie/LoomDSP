//! A stems face's picture and words, from its module's tones and its
//! read-out (module-faces.md, The response curve's stems form;
//! telemetry.md, Module read-outs). The Resonant Body draws it.

use crate::motion::{Gate, STEP};
use kudelma_canvas::{
    FacePicture, FaceValue, HandlePlace, StemTone, StemsLive, StemsPicture, axis_position, ring_height,
};
use kudelma_core::{
    Controller, FaceDraw, FaceSpec, ModuleDescriptor, ModuleId, Node, ParamSpec, StemsDraw, StemsState, Tone,
};
use std::collections::BTreeMap;
use std::time::Instant;

/// What `face` draws, if it is a stems face.
fn draw_of(face: &FaceSpec) -> Option<StemsDraw> {
    match face.draws {
        FaceDraw::Stems(draw) => Some(draw),
        _ => None,
    }
}

/// What module `id` publishes now, or a body at rest before its first
/// read-out.
pub(crate) fn state_now(controller: &Controller, id: ModuleId) -> StemsState {
    let mut words = [0; StemsState::WORDS];
    controller.readout(id, &mut words);
    StemsState::read(&words)
}

/// The parameter of the face's one handle: how long the first tone rings.
fn ring_spec<'a>(d: &'a ModuleDescriptor, face: &FaceSpec) -> Option<(usize, &'a ParamSpec)> {
    let index = d.param_index(face.handles.first()?.along)?;
    Some((index, &d.params[index]))
}

/// The still part of the face: its handle, its readout, and its words in
/// sentences.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, node: &Node) -> FaceValue {
    use std::hash::{Hash, Hasher};
    let (Some(draw), Some((index, spec))) = (draw_of(face), ring_spec(d, face)) else {
        return FaceValue::default();
    };
    let params = &node.params;
    let words = super::value_words(spec, params[index]);
    let parts = vec![
        format!("{}.", super::name(d, face, params)),
        format!("{} {words}.", spec.label),
    ];
    let beside: Vec<String> = draw
        .beside
        .iter()
        .filter_map(|name| d.param_index(name))
        .map(|index| format!("{} {}", d.params[index].label, number(&d.params[index], params[index])))
        .collect();
    let picture = StemsPicture {
        beside: beside.join("  "),
    };
    let y = ring_height(spec.normalize(params[index]));
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut hasher);
    picture.beside.hash(&mut hasher);
    y.to_bits().hash(&mut hasher);
    FaceValue {
        line: parts.join(" "),
        key: hasher.finish(),
        parts,
        handles: vec![HandlePlace {
            x: 0.0,
            y,
            shown: d.is_shown(index, params),
            lifted: None,
        }],
        readouts: vec![(spec.label.to_string(), words)],
        // Longer is lower, so a drag down raises it. The keys stay the
        // knob's.
        falls: vec![true],
        picture: FacePicture::Stems(picture),
        ..FaceValue::default()
    }
}

/// `value` with no unit and no zeros at its end, as "Tune 0  Octave −2" has
/// them: both labels say what they count. A 0 has no sign.
fn number(spec: &ParamSpec, value: f32) -> String {
    let words = super::value_words(spec, value);
    let number = words.strip_suffix(spec.unit).unwrap_or(&words).trim_end();
    let short = match number.split_once('.') {
        Some(_) => number.trim_end_matches('0').trim_end_matches('.'),
        None => number,
    };
    match short {
        "+0" | "\u{2212}0" => "0",
        _ => short,
    }
    .to_string()
}

/// The tones of `node` at the pitch of `state`.
fn tones(draw: &StemsDraw, node: &Node, state: &StemsState, sample_rate: f32) -> Vec<Tone> {
    (draw.tones)(&node.params, state.pitch, sample_rate)
}

/// What the spoken line adds of the tones: "16 tones, the first at 262 Hz.
/// Ringing."
pub(crate) fn live_words(face: &FaceSpec, node: &Node, state: &StemsState, sample_rate: f32) -> String {
    let Some(draw) = draw_of(face) else {
        return String::new();
    };
    let tones = tones(&draw, node, state, sample_rate);
    let count = match &tones[..] {
        [] => return "No tone can ring.".to_string(),
        [only] => format!("1 tone, at {}.", super::words::hz_words(only.hz)),
        [first, ..] => format!(
            "{} tones, the first at {}.",
            tones.len(),
            super::words::hz_words(first.hz)
        ),
    };
    let rings = state.levels.iter().any(|&level| height(level, draw.floor_db) > 0.0);
    format!("{count} {}.", if rings { "Ringing" } else { "Silent" })
}

/// How high a level stands on an axis that ends at `floor_db`, from 0 at
/// the floor to 1 for the loudest tone of a strike, and 1 for a louder one.
fn height(level: f32, floor_db: f32) -> f32 {
    if level.is_nan() || level <= 0.0 {
        return 0.0;
    }
    (1.0 - 20.0 * level.log10() / floor_db).clamp(0.0, 1.0)
}

/// The moving part of the face: every tone inside the axis, 20 Hz to 20 kHz.
pub(crate) fn live(
    d: &ModuleDescriptor,
    face: &FaceSpec,
    node: &Node,
    state: &StemsState,
    sample_rate: f32,
) -> StemsLive {
    let (Some(draw), Some((_, spec))) = (draw_of(face), ring_spec(d, face)) else {
        return StemsLive::default();
    };
    let tones = tones(&draw, node, state, sample_rate)
        .into_iter()
        // A level goes with its tone before any is left out.
        .zip(state.levels)
        .filter(|(tone, _)| {
            let at = axis_position(tone.hz);
            0.0 < at && at < 1.0
        })
        .map(|(tone, now)| StemTone {
            at: axis_position(tone.hz),
            strike: height(tone.level, draw.floor_db),
            now: height(now, draw.floor_db),
            ring: spec.normalize(tone.seconds),
        })
        .collect();
    StemsLive { tones }
}

/// What one stems face shows, held between its steps.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct StemsShown {
    /// The picture.
    pub(crate) state: StemsState,
    /// What the description says, which changes at most every 250 ms at
    /// every motion setting (module-faces.md, rule 2).
    pub(crate) said: StemsState,
}

/// The step of one stems face.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct StemsStep {
    gate: Gate,
    shown: Option<StemsShown>,
    /// True while a held picture or description is behind the module, so
    /// the app asks for one more frame.
    behind: bool,
}

impl StemsStep {
    /// What to show at `at`, after a read of `now`. With reduced motion the
    /// whole picture steps every 250 ms, and its last step shows the rest.
    fn take(&mut self, now: StemsState, reduced: bool, at: Instant) -> StemsShown {
        let boundary = self.gate.open(at, STEP);
        let newest = StemsShown { state: now, said: now };
        let shown = match self.shown {
            Some(shown) if !boundary => StemsShown {
                state: if reduced { shown.state } else { now },
                said: shown.said,
            },
            _ => newest,
        };
        self.shown = Some(shown);
        self.behind = shown != newest;
        shown
    }
}

/// Every stems face's step, by (module, widget).
pub(crate) type StemsSteps = BTreeMap<(u32, usize), StemsStep>;

/// Each stems face of the patch: its module and widget.
fn faces(controller: &Controller) -> impl Iterator<Item = (ModuleId, usize, StemsDraw, &'static FaceSpec)> + '_ {
    controller.graph().nodes().filter_map(|(id, node)| {
        let (widget, face) = node.descriptor.face()?;
        Some((id, widget, draw_of(face)?, face))
    })
}

impl crate::App {
    /// True while a stems face on screen moves: a tone rings, or a held
    /// step is behind.
    pub(crate) fn a_stem_moves(&self) -> bool {
        let shown = self.session.seen.controls();
        let scope = crate::scene::LiveScope::of(shown.as_deref());
        faces(&self.session.controller).any(|(id, widget, draw, face)| {
            let rings = || {
                let read = face.reads.iter().position(|read| *read == draw.moving);
                read.and_then(|read| self.session.lights.get(&(id.0, widget, read)))
                    .is_some_and(|moving| *moving > 0.0)
            };
            let behind = || self.session.stems_steps.get(&(id.0, widget)).is_some_and(|s| s.behind);
            scope.takes(id, &self.session.hierarchy) && (rings() || behind())
        })
    }

    /// Reads every stems face's state, and gives what each shows at `now`.
    pub(crate) fn step_stems(&mut self, now: Instant) -> BTreeMap<(u32, usize), StemsShown> {
        let reduced = self.motion_reduced();
        let controller = &self.session.controller;
        let read: Vec<_> = faces(controller)
            .map(|(id, widget, ..)| ((id.0, widget), state_now(controller, id)))
            .collect();
        let steps = &mut self.session.stems_steps;
        steps.retain(|key, _| read.iter().any(|(face, _)| face == key));
        read.into_iter()
            .map(|(key, state)| (key, steps.entry(key).or_default().take(state, reduced, now)))
            .collect()
    }

    /// Moves the stems faces on a live frame, with nothing else filled.
    pub(crate) fn update_stems(&mut self, now: Instant) {
        for ((module, widget), shown) in self.step_stems(now) {
            let session = &mut self.session;
            let id = ModuleId(module);
            let Some(node) = session.controller.graph().node(id) else {
                continue;
            };
            let Some(face) = node.descriptor.panel.widgets.get(widget).and_then(|w| w.face_spec()) else {
                continue;
            };
            crate::scene::fill_stems(
                &mut session.values,
                (&session.controller, &session.hierarchy),
                (id, node, widget, face),
                &shown,
            );
        }
    }
}

#[cfg(test)]
mod tests;
