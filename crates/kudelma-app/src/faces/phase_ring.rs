//! The phase ring face in the app (module-faces.md, Which phase ring is
//! which; G18 to G21): its picture from the descriptor and the node, on
//! change; and its phases, step, lamp, and words from the readings, live.
//!
//! **Where each phase comes from.** An output's phase from the probe on
//! that output. A phase input with a cable from the probe on the output it
//! comes from; with none, from the probe on the transport's bar phase,
//! which every unpatched phase input of these modules reads (ADR-0043).
//! Euclidean Rhythm's step in Clock mode with no cable in its phase input,
//! and Phase Trigger's lamp, from their display values.

#![expect(
    clippy::disallowed_methods,
    reason = "edge: reads names from a descriptor's own panel, face, and data specs (ADR-0080)"
)]

use super::number_line::{said, said_phase};
use kudelma_canvas::{FaceValue, HandlePlace, RingLive, RingPicture, phase_ring};
use kudelma_core::{
    Controller, FaceSpec, InputKey, ModuleDescriptor, ModuleId, Node, PortDefault, RingForm, input, param,
};
use kudelma_modules::{clock, gate, phase};

/// What a phase ring reads now.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RingInputs {
    /// The phase input's value, and whether it is the transport's bar
    /// phase, read because nothing is patched into it.
    pub input: Option<(f32, bool)>,
    /// The output phase.
    pub output: Option<f32>,
    /// Euclidean Rhythm's step in Clock mode, counted from 1; 0 before the
    /// first.
    pub step: Option<f32>,
    /// Phase Trigger's lamp, from 0 to 1, as the light thread holds it.
    pub lamp: Option<f32>,
    /// Whether the phase it makes runs, from Clock to Phase's `running`
    /// output.
    pub running: Option<bool>,
    /// True when the phase input has no cable, so it reads the bar phase,
    /// whether or not a reading has come: Phase Scale counts its meeting
    /// point in bars then.
    pub from_bar: bool,
    /// True when the phase input has a cable, which drives the module in
    /// any mode (ADR-0066).
    pub cabled: bool,
}

/// A phase wrapped into 0 to 1.
pub(super) fn wrap(phase: f32) -> f32 {
    if phase.is_finite() { phase - phase.floor() } else { 0.0 }
}

/// What a ring of module `id` reads now: its input from the probe on the
/// output its cable comes from, or from the bar phase's probe; its output
/// from its own probe; its step and lamp from its display values.
pub(crate) fn inputs_now(
    controller: &Controller,
    id: ModuleId,
    widget: usize,
    form: &RingForm,
    readings: &super::FaceReadings,
) -> RingInputs {
    let graph = controller.graph();
    let Some(node) = graph.node(id) else {
        return RingInputs::default();
    };
    let d = node.descriptor;
    let cabled = phase_cabled(graph, id, form);
    let from_bar = form.input().and_then(|name| d.input_index(name)).is_some_and(|port| {
        graph.source_of(kudelma_core::InputRef { module: id, port }).is_none()
            && d.inputs[port].default == PortDefault::BarPhase
    });
    let input = form.input().and_then(|name| {
        let port = d.input_index(name)?;
        match graph.source_of(kudelma_core::InputRef { module: id, port }) {
            Some(from) => readings.lasts.get(&from).map(|&v| (v, false)),
            None => match d.inputs[port].default {
                PortDefault::BarPhase => readings.bar.map(|v| (v, true)),
                PortDefault::Value(value) => Some((value, false)),
                _ => None,
            },
        }
    });
    let own = |name: &str| {
        let port = d.outputs.iter().position(|p| p.name == name)?;
        readings
            .lasts
            .get(&kudelma_core::OutputRef { module: id, port })
            .copied()
    };
    let output = form.output().and_then(own);
    // The running output is the module's own 0 or 1, not a cable to read
    // with the gate thresholds, so it is a plain flag like the other lights.
    let running = form.running().and_then(own).map(|v| v >= 0.5);
    let face = d.panel.widgets.get(widget).and_then(|w| w.face_spec());
    let read = |name: &str| {
        let index = face?.reads.iter().position(|r| *r == name)?;
        readings.reads.get(&(id.0, widget, index)).copied()
    };
    let (step, lamp) = match *form {
        RingForm::Euclid { step, .. } => (read(step), None),
        RingForm::Trigger { fired, .. } => (None, read(fired)),
        _ => (None, None),
    };
    RingInputs {
        input,
        output,
        step,
        lamp,
        running,
        from_bar,
        cabled,
    }
}

/// Phase Scale's meeting point: both rings are at 0 together every
/// `divide / gcd(multiply, divide)` cycles of the input, counted in bars
/// when the input is the bar phase (module-faces.md, the phase ring's row:
/// "Ratio and meeting point always").
fn meeting(node: &Node, from_bar: bool) -> Option<String> {
    let (multiply, divide) = scale_ratio(node)?;
    let (multiply, divide) = (multiply.round(), divide.round());
    if !(multiply >= 1.0 && divide >= 1.0) {
        return None;
    }
    let (multiply, divide) = (multiply as u64, divide as u64);
    let cycles = divide / gcd(multiply, divide);
    let unit = match (from_bar, cycles) {
        (true, 1) => "every bar".to_string(),
        (true, n) => format!("every {n} bars"),
        (false, 1) => "every input cycle".to_string(),
        (false, n) => format!("every {n} input cycles"),
    };
    Some(format!("Both meet at 0 {unit}."))
}

/// The greatest common divisor of `a` and `b`, by Euclid's algorithm.
fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

/// True for Euclidean Rhythm in Clock mode with no cable in its phase
/// input, `cabled`: it counts a clock and reads no phase. A cable drives it
/// in either mode (ADR-0066).
pub(crate) fn clocked(form: &RingForm, node: &Node, cabled: bool) -> bool {
    match *form {
        RingForm::Euclid { source, .. } => {
            !cabled
                && node
                    .descriptor
                    .param_index(source)
                    .is_some_and(|i| node.params[i] >= 0.5)
        }
        _ => false,
    }
}

/// True when the ring's phase input of module `id` has a cable.
pub(crate) fn phase_cabled(graph: &kudelma_core::Graph, id: ModuleId, form: &RingForm) -> bool {
    let Some(node) = graph.node(id) else {
        return false;
    };
    form.input()
        .and_then(|name| node.descriptor.input_index(name))
        .is_some_and(|port| graph.source_of(kudelma_core::InputRef { module: id, port }).is_some())
}

/// The still picture of a phase ring and its handles' places: built when a
/// parameter changes, never per frame.
pub(crate) fn picture(form: &RingForm, node: &Node) -> (RingPicture, Vec<HandlePlace>) {
    let steps = match *form {
        RingForm::Euclid { pattern, .. } => {
            let (count, bits) = pattern(&node.params);
            (0..count).map(|step| bits >> step & 1 == 1).collect()
        }
        _ => Vec::new(),
    };
    let picture = RingPicture {
        two: matches!(form, RingForm::Two { .. }),
        reads: matches!(form, RingForm::Trigger { .. } | RingForm::Euclid { .. }),
        steps,
        trigger: matches!(form, RingForm::Trigger { .. }),
    };
    (picture, shift_handles(node, None))
}

/// Phase Scale's multiply and divide, when `node` is a Phase Scale.
fn scale_ratio(node: &Node) -> Option<(f32, f32)> {
    let (multiply, divide) = (param!(phase::SCALE, "multiply"), param!(phase::SCALE, "divide"));
    multiply
        .is_of(node.descriptor)
        .then(|| (node.params[multiply.index()], node.params[divide.index()]))
}

/// Phase Shift's offset, if the module has one.
fn offset(node: &Node) -> Option<f32> {
    let offset = param!(phase::SHIFT, "offset");
    offset.is_of(node.descriptor).then(|| node.params[offset.index()])
}

/// The handles' places: Phase Shift's at the far end of its arc, the
/// input's phase turned by the Offset knob, or at the offset itself
/// before the first reading.
fn shift_handles(node: &Node, input: Option<f32>) -> Vec<HandlePlace> {
    offset(node)
        .map(|offset| vec![phase_ring::shift_place(wrap(input.unwrap_or(0.0) + offset))])
        .unwrap_or_default()
}

/// What a ring shows live, and its handles' places, from what it reads.
pub(crate) fn live(form: &RingForm, node: &Node, now: &RingInputs) -> (RingLive, Vec<HandlePlace>) {
    let input = now.input.map(|(v, _)| wrap(v));
    let mut live = RingLive {
        lamp: now.lamp.unwrap_or(0.0),
        ..RingLive::default()
    };
    match *form {
        RingForm::One { .. } => live.outer = now.output.map(wrap),
        RingForm::Two { .. } => {
            live.outer = input;
            live.inner = now.output.map(wrap);
            if let (Some(from), Some(offset)) = (input, offset(node)) {
                // The arc runs from the input's hand through the knob's turn.
                live.shift = Some([from, from + offset]);
            }
        }
        RingForm::Trigger { .. } => live.outer = input,
        RingForm::Euclid { pattern, .. } => {
            let (count, _) = pattern(&node.params);
            let count = count.max(1) as usize;
            if clocked(form, node, now.cabled) {
                // The hand at the step the module counts. A step past a
                // smaller Steps setting, before the module counts again, is
                // not shown, and the hand stays on the ring's last step.
                let step = now.step.map(|s| s.round() as usize).filter(|&s| s > 0).map(|s| s - 1);
                live.step = step.filter(|&s| s < count);
                live.outer = step.map(|s| s.min(count - 1) as f32 / count as f32);
            } else {
                live.outer = input;
                live.step = input.map(|p| ((p * count as f32) as usize).min(count - 1));
            }
        }
    }
    (live, shift_handles(node, input))
}

/// The settings a ring says on focus: Phase Scale's ratio, Phase Shift's
/// offset, and Euclidean Rhythm's rotation when it is not 0.
fn settings(d: &ModuleDescriptor, node: &Node) -> Vec<String> {
    let rotation = param!(gate::EUCLID, "rotation");
    let rotation = rotation.is_of(d).then(|| node.params[rotation.index()]);
    if let Some(rotation) = rotation.map(f32::round).filter(|&r| r != 0.0) {
        return vec![format!("Rotation {rotation}.")];
    }
    if let Some((multiply, divide)) = scale_ratio(node) {
        return vec![format!("{} over {}.", multiply.round(), divide.round())];
    }
    match offset(node) {
        Some(offset) => vec![format!("Offset {}.", said(offset, 2))],
        None => Vec::new(),
    }
}

/// The live sentences of a ring: each phase it shows, named by what it is
/// and where it comes from (module-faces.md, Which phase ring is which).
pub(crate) fn live_words(form: &RingForm, node: &Node, now: &RingInputs) -> Vec<String> {
    let input = |now: &RingInputs| {
        now.input.map(|(v, bar)| {
            if bar {
                format!("Input: bar phase {}", said_phase(wrap(v)))
            } else {
                format!("Input {}", said_phase(wrap(v)))
            }
        })
    };
    match *form {
        RingForm::One {
            words, from_transport, ..
        } => now
            .output
            .map(|v| {
                let from = if from_transport { ", from the transport" } else { "" };
                let stopped = (now.running == Some(false)).then(|| "Stopped.".to_string());
                let phase = format!("{words} {}{from}.", said_phase(wrap(v)));
                stopped.into_iter().chain([phase]).collect()
            })
            .unwrap_or_default(),
        RingForm::Two { .. } => {
            let mut words = match (input(now), now.output) {
                (Some(input), Some(out)) => vec![format!("{input}, output {}.", said_phase(wrap(out)))],
                _ => Vec::new(),
            };
            words.extend(meeting(node, now.from_bar));
            words
        }
        RingForm::Trigger { .. } => input(now)
            .map(|input| vec![format!("{input}, fires at the wrap.")])
            .unwrap_or_default(),
        RingForm::Euclid { pattern, .. } => {
            let (count, bits) = pattern(&node.params);
            let hits = bits.count_ones();
            let (live, _) = live(form, node, now);
            let step = live
                .step
                .map(|s| {
                    let kind = if bits >> s & 1 == 1 { "a hit" } else { "a rest" };
                    format!(", step {} of {count}, {kind}", s + 1)
                })
                .unwrap_or_default();
            vec![format!("{hits} hits in {count} steps{step}.")]
        }
    }
}

/// True when the transport drives the ring at `widget` of module `id`:
/// Clock's ring, a phase input that reads the bar phase
/// with no cable, and one cabled from Transport's or Clock's phase,
/// directly or through a chain of Phase Reset, Reverse, Scale, and Shift,
/// each of which keeps the transport's timing and the wrap that shows it.
/// Phase Mirror and Phase Warp are not in the chain: Mirror's phase never
/// wraps, and a bent phase can be near 1 too briefly to be read there, so a
/// ring after them could not tell how long its cycle is (module-faces.md,
/// Reduced motion). Euclidean Rhythm in Clock mode with no phase cable
/// counts a clock, not a phase, so it is never driven. Phase's own ring runs at its own frequency.
pub(crate) fn is_driven(controller: &Controller, id: ModuleId, form: &RingForm) -> bool {
    let graph = controller.graph();
    let Some(node) = graph.node(id) else {
        return false;
    };
    if clocked(form, node, phase_cabled(graph, id, form)) {
        return false;
    }
    match *form {
        RingForm::One { from_transport, .. } => from_transport,
        _ => form
            .input()
            .is_some_and(|name| input_is_driven(controller, id, name, 0)),
    }
}

/// True when phase input `name` of module `id` carries the transport's
/// timing; `depth` stops a chain that loops.
fn input_is_driven(controller: &Controller, id: ModuleId, name: &str, depth: usize) -> bool {
    // The phase modules a ring follows back to the transport, by their
    // phase input.
    const CHAIN: [InputKey; 4] = [
        input!(phase::RESET, "phase"),
        input!(phase::REVERSE, "phase"),
        input!(phase::SCALE, "phase"),
        input!(phase::SHIFT, "phase"),
    ];
    let graph = controller.graph();
    let Some(node) = graph.node(id) else {
        return false;
    };
    let Some(port) = node.descriptor.input_index(name) else {
        return false;
    };
    let Some(from) = graph.source_of(kudelma_core::InputRef { module: id, port }) else {
        return node.descriptor.inputs[port].default == PortDefault::BarPhase;
    };
    let Some(source) = graph.node(from.module) else {
        return false;
    };
    let d = source.descriptor;
    if d.id == kudelma_core::TRANSPORT_MODULE || d.id == clock::CLOCK.id {
        return d
            .outputs
            .get(from.port)
            .is_some_and(|p| p.signal == kudelma_core::SignalType::Phase);
    }
    depth < 16
        && CHAIN
            .iter()
            .find(|key| key.is_of(d))
            .is_some_and(|key| input_is_driven(controller, from.module, key.name(), depth + 1))
}

/// How a ring steps while motion is reduced (module-faces.md, Reduced
/// motion): what it shows, held between its steps, and when its own phase
/// last wrapped and how long its cycle was.
#[derive(Debug, Clone, Default)]
struct Held {
    shown: RingInputs,
    last: Option<f32>,
    wrapped: Option<std::time::Instant>,
    cycle: Option<std::time::Duration>,
}

/// The rings' steps while motion is reduced: the transport's beat phase as
/// last read, the beat's length, and each ring's held state. Kept by the
/// session; a refresh steps it.
#[derive(Debug, Clone, Default)]
pub(crate) struct RingSteps {
    beat: Option<f32>,
    beat_changed: Option<std::time::Instant>,
    /// The length of a beat, from the tempo and the time signature
    /// ([`beat_duration`]). Not measured from the beat phase's wraps: a
    /// beat shorter than a reading shows no wrap at all.
    beat_length: Option<std::time::Duration>,
    rings: std::collections::HashMap<(u32, usize), Held>,
}

/// How long one beat lasts: `60 / tempo` seconds per quarter note, times
/// the beat's length in quarter notes, from the bottom number (an eighth
/// in 6/8, a sixteenth in 4/16). The app gives it to [`RingSteps`] on each
/// refresh, so a ring steps on the beat the Transport plays. `None` for a
/// tempo that gives no length, such as 0.
pub(crate) fn beat_duration(tempo: f64, signature: kudelma_core::TimeSignature) -> Option<std::time::Duration> {
    std::time::Duration::try_from_secs_f64(60.0 / tempo * signature.beat_length()).ok()
}

/// The longest one reading takes to arrive: a cycle within this of a beat
/// is "one beat or shorter" (module-faces.md, Reduced motion).
const ONE_READING: std::time::Duration = std::time::Duration::from_millis(40);

/// How long the transport counts as running after its beat phase last
/// changed: a few readings, so a refresh that brings no new reading, such
/// as one for lights or meters, does not count as a stop.
const RUNNING_FOR: std::time::Duration = std::time::Duration::from_millis(4 * 40);

impl RingSteps {
    /// Notes the beat phase read now, at `now`, and gives whether it wrapped
    /// and whether the transport runs. A wrap is judged only on a new value.
    /// The transport runs while its beat phase last changed within
    /// [`RUNNING_FOR`], so a refresh with no new reading, which lights and
    /// meters also cause, keeps it running; a beat phase that holds still
    /// longer says it stopped.
    pub(crate) fn beat(&mut self, beat: Option<f32>, now: std::time::Instant) -> (bool, bool) {
        let Some(beat) = beat else {
            self.beat = None;
            self.beat_changed = None;
            return (false, false);
        };
        let before = self.beat.replace(beat);
        let new = before.is_some_and(|before| before != beat);
        if new {
            self.beat_changed = Some(now);
        }
        let wrapped = new && before.is_some_and(|before| beat < before - 0.5);
        let running = self.beat_changed.is_some_and(|changed| now - changed <= RUNNING_FOR);
        (wrapped, running)
    }

    /// Sets the length of a beat, from [`beat_duration`]; `None` when the
    /// patch has no transport to read.
    pub(crate) fn set_beat_length(&mut self, length: Option<std::time::Duration>) {
        self.beat_length = length;
    }

    /// What ring `key` shows now, with motion reduced: on a ring the
    /// transport drives whose cycle is longer than a beat, the reading at
    /// the first refresh after each beat starts, held until the next, when
    /// a beat lasts at least the 250 ms step; on every other ring, every
    /// ring while the transport is stopped, and every ring when beats are
    /// faster than the step, the reading at each 250 ms boundary
    /// (`boundary`). The ring's cycle is judged again at each of its wraps. Phase Trigger's lamp is never
    /// held with the phases: it is the light thread's, which already holds
    /// a firing 250 ms, so a firing mid-beat shows at once.
    /// Whether the phase runs is never held either: a stop is said at once.
    pub(crate) fn step(
        &mut self,
        key: (u32, usize),
        now_inputs: RingInputs,
        driven: bool,
        (beat_wrapped, running): (bool, bool),
        boundary: bool,
        now: std::time::Instant,
    ) -> RingInputs {
        let beat_length = self.beat_length;
        let (lamp, phase_runs) = (now_inputs.lamp, now_inputs.running);
        let held = self.rings.entry(key).or_insert_with(|| Held {
            shown: now_inputs.clone(),
            ..Held::default()
        });
        // The ring's own phase: its input's, or the one ring's. A reversed
        // phase wraps upward, so a wrap is a jump either way.
        let phase = now_inputs.input.map(|(v, _)| wrap(v)).or(now_inputs.output.map(wrap));
        if let (Some(last), Some(phase)) = (held.last, phase)
            && (phase - last).abs() > 0.5
        {
            if let Some(wrapped) = held.wrapped {
                held.cycle = Some(now - wrapped);
            }
            held.wrapped = Some(now);
        }
        held.last = phase;
        let short = held
            .cycle
            .zip(beat_length)
            .is_some_and(|(cycle, beat)| cycle <= beat + ONE_READING);
        // A beat faster than the step would move the ring more often than
        // reduced motion allows: the step is the floor.
        let slow_beats = beat_length.is_some_and(|beat| beat >= crate::motion::STEP);
        let per_beat = driven && running && !short && slow_beats;
        let take = if per_beat { beat_wrapped } else { boundary };
        if take {
            held.shown = now_inputs;
        }
        RingInputs {
            lamp,
            running: phase_runs,
            ..held.shown.clone()
        }
    }

    /// Forgets the rings not in `keep`, as when they leave the screen.
    pub(crate) fn retain(&mut self, keep: &std::collections::BTreeSet<(u32, usize)>) {
        self.rings.retain(|key, _| keep.contains(key));
    }
}

/// A phase ring's value for the canvas: its picture, its handles, and its
/// spoken line's still sentences, the name and the settings.
pub(crate) fn value(d: &ModuleDescriptor, face: &FaceSpec, form: &RingForm, node: &Node, key: u64) -> FaceValue {
    let (picture, handles) = picture(form, node);
    let mut parts = vec![format!("{}.", super::name(d, face, &node.params))];
    parts.extend(settings(d, node));
    FaceValue {
        handles,
        line: parts.join(" "),
        parts,
        key,
        picture: kudelma_canvas::FacePicture::PhaseRing(picture),
        ..FaceValue::default()
    }
}

#[cfg(test)]
mod tests;
