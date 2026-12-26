//! Phase Split (MT-PHASE-06): divides one cycle into equal parts, with a
//! phase for each part (`docs/design/clock.md`, Phase Split details).

use super::cycle::{CycleStart, FIRED, fired_light, trigger_port};
use super::ring_face;
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, FaceSpec, Handle, Module, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortSpec, ProcessContext, RingForm, SignalType,
    Widget, input_index, output_index, param_index,
};
use kudelma_dsp::phase::{fraction, wrap};

/// The most parts: one output each.
const PARTS_MAX: usize = 8;

/// A phase output of Phase Split.
const fn phase_output(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Phase,
        description,
        default: PortDefault::Value(0.0),
        range: kudelma_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// `core.phase.split`: one phase for each equal part of a cycle.
pub static SPLIT: ModuleDescriptor = ModuleDescriptor {
    id: "core.phase.split",
    version: 1,
    name: "Phase Split",
    category: "Phase",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Divides each cycle of a phase into equal parts, and gives each part a phase of its own that runs from 0 to 1 across it. With no cable it splits the bar.",
    inputs: &[PortSpec {
        name: "phase",
        label: "Phase",
        signal: SignalType::Phase,
        description: "The cycle to split. With no cable it follows the bar.",
        default: PortDefault::BarPhase,
        range: kudelma_core::PortRange::Signal,
        channels: Channels::Downmix,
    }],
    outputs: &[
        phase_output(
            "part_phase",
            "Part phase",
            "From 0 to 1 across whichever part plays now.",
        ),
        phase_output(
            "part_number",
            "Part number",
            "The part as a count: 0 in the first, then up by 1 / Parts for each.",
        ),
        phase_output(
            "phase1",
            "Phase 1",
            "From 0 to 1 across the first part of the cycle, and 0 outside it. Always in use.",
        ),
        phase_output(
            "phase2",
            "Phase 2",
            "From 0 to 1 across the second part of the cycle, and 0 outside it. Always in use.",
        ),
        phase_output(
            "phase3",
            "Phase 3",
            "From 0 to 1 across the third part of the cycle, and 0 outside it. In use while Parts is 3 or more; 0 otherwise.",
        ),
        phase_output(
            "phase4",
            "Phase 4",
            "From 0 to 1 across the fourth part of the cycle, and 0 outside it. In use while Parts is 4 or more; 0 otherwise.",
        ),
        phase_output(
            "phase5",
            "Phase 5",
            "From 0 to 1 across the fifth part of the cycle, and 0 outside it. In use while Parts is 5 or more; 0 otherwise.",
        ),
        phase_output(
            "phase6",
            "Phase 6",
            "From 0 to 1 across the sixth part of the cycle, and 0 outside it. In use while Parts is 6 or more; 0 otherwise.",
        ),
        phase_output(
            "phase7",
            "Phase 7",
            "From 0 to 1 across the seventh part of the cycle, and 0 outside it. In use while Parts is 7 or more; 0 otherwise.",
        ),
        phase_output(
            "phase8",
            "Phase 8",
            "From 0 to 1 across the eighth part of the cycle, and 0 outside it. In use while Parts is 8 or more; 0 otherwise.",
        ),
        trigger_port("Fires at the start of each part."),
    ],
    params: &[ParamSpec {
        name: "parts",
        label: "Parts",
        description: "How many equal parts each cycle has. Outputs past this number stay at 0.",
        min: 2.0,
        max: PARTS_MAX as f32,
        default: 4.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| {
        Box::new(PhaseSplit {
            parts: 4,
            parts_now: 4,
            start: CycleStart::default(),
        })
    }),
    panel: Panel::new(
        11,
        14,
        &[
            // The well takes the height the outputs leave free beside them.
            Widget::face(0, 0, 11, 11, &SPLIT_FACE),
            Widget::number(4, 11, "parts").wide(3),
            fired_light(),
        ],
    )
    .beside_ports(),
    displays: &[
        DisplaySpec {
            name: "parts_now",
            label: "Parts now",
            description: "How many parts the cycle has now, with modulation counted.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 2.0,
                max: PARTS_MAX as f32,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        FIRED,
    ],
    data: &[],
    roles: &[],
};

/// Phase Split's face: the phase input round one ring of parts, with a
/// handle for Parts at the end of the first.
static SPLIT_FACE: FaceSpec = FaceSpec {
    reads: &["parts_now"],
    ..ring_face(
        &[Handle::along("parts")],
        RingForm::Split {
            input: "phase",
            parts_now: "parts_now",
            part: part_at,
        },
    )
};

/// The parts at the module's parameters, and the part `phase` is in: what
/// the face lights, by the function the outputs use.
pub(crate) fn part_at(params: &[f32], phase: f32) -> (usize, usize) {
    let index = PhaseSplit::PARTS;
    let parts = parts(params.get(index).copied().unwrap_or(SPLIT.params[index].default));
    (parts, split(phase, parts).0)
}

/// The part `phase` is in and the phase within it, with `parts` parts. A
/// phase that is not finite reads as 0. The sum is in `f64` and rounded to
/// `f32` last; a phase that rounds to 1 is 0.
pub(crate) fn split(phase: f32, parts: usize) -> (usize, f32) {
    let phase = if phase.is_finite() { wrap(phase) } else { 0.0 };
    let place = f64::from(phase) * parts as f64;
    let part = (place.floor() as usize).min(parts - 1);
    let within = (place - part as f64) as f32;
    (part, if within >= 1.0 { 0.0 } else { within })
}

/// A whole-number parameter's value as a number of parts.
fn parts(value: f32) -> usize {
    (value.round().max(2.0) as usize).min(PARTS_MAX)
}

/// State for `core.phase.split`: its setting, and what its trigger watches.
/// The other outputs come from the input frame by frame.
#[derive(Clone)]
struct PhaseSplit {
    parts: usize,
    /// The parts at the last frame, with modulation counted, for the face.
    parts_now: usize,
    start: CycleStart,
}

impl PhaseSplit {
    const PHASE_IN: usize = input_index!(SPLIT, "phase");
    const PARTS: usize = param_index!(SPLIT, "parts");
    const PART_PHASE_OUT: usize = output_index!(SPLIT, "part_phase");
    const PART_NUMBER_OUT: usize = output_index!(SPLIT, "part_number");
    const PHASE1_OUT: usize = output_index!(SPLIT, "phase1");
}

/// The part outputs are in order after Phase 1, so part `k` is
/// `PHASE1_OUT + k`.
const _: () = {
    assert!(output_index!(SPLIT, "phase8") == PhaseSplit::PHASE1_OUT + PARTS_MAX - 1);
};

impl Module for PhaseSplit {
    /// Takes the setting of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        self.start.begin(ctx, io.uses_default(Self::PHASE_IN));
        let parts_mod = io.param(Self::PARTS);
        let ([phase], outputs) = io.split::<1, 11>();
        let [part_phase, part, mut rest @ .., trigger_out] = outputs;
        for i in 0..phase.len() {
            let parts = parts_mod.map_or(i, self.parts, parts);
            self.parts_now = parts;
            let (k, within) = split(phase[i], parts);
            part_phase[i] = within;
            part[i] = fraction(k as u64, parts as u64);
            for (n, out) in rest.iter_mut().enumerate() {
                out[i] = if n == k { within } else { 0.0 };
            }
            trigger_out[i] = self.start.tick(phase[i], within, |before| split(before, parts).1);
        }
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.parts_now as f32;
        values[1] = self.start.shown();
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::PARTS {
            self.parts = parts(value);
        }
    }

    fn reset(&mut self) {
        self.start.reset();
    }
}

/// The two leading outputs come before the parts and the trigger after them,
/// as `process` splits them.
const _: () = {
    assert!(PhaseSplit::PART_PHASE_OUT == 0 && PhaseSplit::PART_NUMBER_OUT == 1 && PhaseSplit::PHASE1_OUT == 2);
    assert!(output_index!(SPLIT, "trigger") == PhaseSplit::PHASE1_OUT + PARTS_MAX);
};

#[cfg(test)]
mod tests;
