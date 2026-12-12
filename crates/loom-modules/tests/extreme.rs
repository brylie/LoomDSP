//! Every built-in DSP module survives huge finite inputs (#552).
//!
//! Cables carry any `f32` and are never clipped (ADR-0007), so a feedback patch
//! can send very large values into a module. See
//! `Harness::check_extreme_recovery`.

use crate::common;

use common::{choice_options, dsp_modules, failure, in_part, in_parts};
use loom_core::{ModuleDescriptor, TransportSettings};
use loom_modules::{ALL, level, math, mix};
use loom_test::{EXTREME_FLIP, EXTREME_FRAMES, EXTREME_RENDER, EXTREME_START, Harness, Signal};

/// Inputs where a huge value rightly leaves a module different from a clean
/// render, and why: `(module, input, reason)`. The module must still stay finite
/// and return to a normal size. Every other input of the module gets the full
/// check, so a reason only excuses the input it is about.
/// Why an oscillator's `pitch` input cannot match a clean render (ADR-0042).
const OWN_PHASE_PITCH: &str = "A huge pitch runs the own phase at its fastest for a while, so the wave comes back at another point in its cycle, as a Phase module's output does.";

const EXCEPTIONS: &[(&str, &str, &str)] = &[
    ("loom.mod.envelope-follower", "in", FOLLOWER_RELEASE),
    ("loom.mod.function-generator", "in", FUNCTION_SLEW),
    (
        "loom.fx.dynamics",
        "in",
        "A huge input is a real 300 dB peak. Its release takes longer than the settling time.",
    ),
    (
        "loom.fx.dynamics",
        "sidechain",
        "A huge key is a real 300 dB peak. Its release takes longer than the settling time.",
    ),
    (
        "loom.mod.envelope",
        "gate",
        "A huge gate is a real rising edge, so the envelope really plays.",
    ),
    ("loom.fx.delay", "in", DELAY_HOLDS),
    ("loom.distort.drive", "in", DRIVE_LOW_CUT),
    ("loom.fx.reverb", "in", REVERB_HOLDS),
    (
        "loom.voice.assign",
        "gate",
        "A huge gate is a real rising edge, so a note really plays, and its released voice holds the note's values until its next note (polyphony spec, rule 24).",
    ),
    ("loom.note.arpeggiator", "gate", NOTE_HOLDS),
    ("loom.note.arpeggiator", "pitch", NOTE_HOLDS),
    ("loom.note.arpeggiator", "velocity", NOTE_HOLDS),
    ("loom.note.hold", "gate", NOTE_HOLDS),
    ("loom.note.repeat", "gate", NOTE_HOLDS),
    ("loom.note.strum", "gate", NOTE_HOLDS),
    ("loom.osc.pulse", "pitch", OWN_PHASE_PITCH),
    ("loom.osc.saw", "pitch", OWN_PHASE_PITCH),
    ("loom.osc.sine", "pitch", OWN_PHASE_PITCH),
    ("loom.osc.triangle", "pitch", OWN_PHASE_PITCH),
    (
        "loom.logic.memory",
        "a",
        "A huge input is a real gate, and the module's job is to remember it.",
    ),
    (
        "loom.logic.memory",
        "b",
        "A huge input is a real gate, and the module's job is to remember it.",
    ),
    (
        "loom.mod.lfo",
        "reset",
        "A huge gate is a real rising edge, so the free wave really restarts from phase 0.",
    ),
    (
        "loom.mod.random",
        "trigger",
        "A huge trigger is a real rising edge, so it takes a value from the stream early.",
    ),
    ("loom.mod.fractal-noise", "reset", RESTARTS),
    ("loom.phase.coupled", "reset", RESTARTS),
    ("loom.phys.brownian", "reset", RESTARTS),
    ("loom.phys.bounce", "drop", BOUNCE_DROPS),
    (
        "loom.mod.sample-hold",
        "in",
        "A trigger during the huge value captures it, and holds it until the next trigger.",
    ),
    (
        "loom.mod.sample-hold",
        "trigger",
        "A huge trigger is a real rising edge, so it takes a value at another moment.",
    ),
    ("loom.clock.quantise", "trigger", QUANTISE_ORDER),
    ("loom.clock.quantise", "reset", QUANTISE_ORDER),
    ("loom.filter.comb", "in", COMB_RINGS),
    ("loom.filter.hilbert", "in", HILBERT_RINGS),
    (
        "loom.logic.shift-register",
        "clock",
        "A huge clock is a real gate, so it adds or drops a rising edge of the busy clock, and the stages keep that extra or missing step.",
    ),
    (
        "loom.logic.shift-register",
        "reset",
        "A huge negative reset is low, so it drops the reset the busy wave gives during the hold, and the stages keep the steps since.",
    ),
    (
        "loom.logic.state-machine",
        "event1",
        "A huge event is a real gate, so it adds or drops a rising edge of the busy event, and the machine keeps that extra or missing move.",
    ),
    (
        "loom.logic.state-machine",
        "reset",
        "A huge negative reset is low, so it drops the reset the busy wave gives during the hold, and the machine keeps the moves since.",
    ),
    (
        "loom.filter.all-pass",
        "in",
        "A 300 dB peak recirculates in the line, and takes longer than the settling time to ring down.",
    ),
];

/// Why Quantise to Clock cannot match a clean render on its event and reset
/// inputs, on busy inputs and on port defaults alike.
const QUANTISE_ORDER: &str = "A huge value is a real rising edge, and an event waits for the next grid point, up to a bar, which is longer than the settling time. With busy inputs it also moves the event before or after the reset, so the reset rightly drops a held event, or lets one through.";

/// Why a living system with a reset input differs after a huge one: a reset
/// puts its state back at the start, so it runs from another point in time.
const RESTARTS: &str = "A huge reset is a real rising edge, so the system really restarts, and runs on from its start at another moment than the clean render.";

/// Why Bounce differs after a huge drop: its drop gate is normalled to the
/// transport playing, so a huge value, or the gate's return after a huge
/// negative one, is a real rising edge.
const BOUNCE_DROPS: &str = "A huge drop, or the return of the playing gate after a huge negative one, is a real rising edge, so the ball really falls again and bounces until it rests.";

/// Why a note source keeps a huge note: a huge gate is a real rising edge, so
/// a note really plays, with the values its source read at the rise (note
/// effects, rules for sources, rule 3), and its voice holds them after it ends
/// until its next note (polyphony spec, rule 24).
const NOTE_HOLDS: &str = "A huge gate is a real rising edge, so a note really plays, with the values read at its rise, and its released voice holds them until its next note (polyphony spec, rule 24).";

/// Note sources that only have to stay finite with every input huge at once,
/// in the runs of the shared check each entry names (`None`: every run;
/// `Some(busy)`: only runs on busy or on default inputs), and recover in a
/// longer one ([`every_note_source_recovers_after_clean_notes`]). Each reads a note's values at its rise (note effects, rules
/// for sources, rule 3), and a released voice holds them until its next note
/// (polyphony spec, rule 24). With up to 8 voices taken in turn, the voice of
/// the huge note may not be taken again before the check ends; the
/// Arpeggiator keeps a key's values while it is down, and the busy gate holds
/// it past the check on default inputs, whose gate stays high; Note Repeat's
/// copies of the huge note go on for a second at the defaults. So neither
/// recovery nor the next edge bounds them.
const NOTE_SOURCES_HOLD: &[(&str, Option<bool>)] = &[
    ("loom.note.arpeggiator", Some(false)),
    ("loom.note.hold", None),
    ("loom.note.repeat", None),
    ("loom.note.strum", None),
];

/// Note sources that only have to stay bounded with every input huge at
/// once, in the shared check's runs on busy inputs: the busy gate falls, the
/// last release ends the Arpeggiator's note, and the released voice holds the
/// huge values (polyphony spec, rule 24) until the next note, after the
/// check's window. [`every_note_source_recovers_after_clean_notes`] sees them
/// recover.
const NOTE_SOURCES_BOUNDED_ON_BUSY: &[&str] = &["loom.note.arpeggiator"];

/// Inputs that only have to stay finite, one at a time, in the shared check's
/// runs on busy inputs, and recover in a longer one
/// ([`every_note_source_recovers_after_clean_notes`]), each with its reason:
/// Note Repeat reads them at a note's rise, and the copies of a note that took
/// the huge value go on past the next edge (a second at the defaults).
const FINITE_INPUTS: &[(&str, &str, &str)] = &[
    ("loom.note.repeat", "pitch", REPEAT_COPIES),
    ("loom.note.repeat", "pressure", REPEAT_COPIES),
    ("loom.note.repeat", "timbre", REPEAT_COPIES),
    ("loom.note.repeat", "velocity", REPEAT_COPIES),
];

/// Why Note Repeat keeps a huge value read at a rise.
const REPEAT_COPIES: &str = "Each copy takes the value its note had at its rise, and at the defaults the copies go on for a second, past the next edge.";

/// Why the Comb Filter keeps a huge peak: in Peaks its loop rings a guarded
/// peak down at the default 90% feedback (filters.md, rule 19).
const COMB_RINGS: &str = "A 300 dB peak recirculates in the comb's loop. The loop's soft limit writes it below 8, and at the default 90% feedback and 220 Hz it falls about 0.9 dB per period, so it still rings when the settling time ends. In Notches the line has no feedback, and the run recovers.";

/// Why the Hilbert Pair keeps a huge peak: its lowest all-pass poles lie near
/// 1, so its band reaches down to `1.04e-4 f_s` (filters.md, rule 42).
const HILBERT_RINGS: &str = "A huge peak, held at +60 dB as it enters, rings down through the all-pass chains. Their lowest poles, at about 0.9997 so that the 90 degrees reach 5 Hz at 48 kHz, lose about 0.0023 dB a sample, so the peak needs about 1.1 s to fall away, past the settling time. The chains are linear, and the tail falls at that rate to exact zeros.";

/// Why the Delay keeps a huge peak: at its turned-up feedback of 100% the loop
/// holds what it is given (delay-effect.md, rule 14).
const DELAY_HOLDS: &str = "A huge input is a real peak. The soft limit writes it below 2, and the loop rightly keeps its echoes past the end of the check: they fall slowly at the default 40% feedback and 375 ms, and hold at 100%.";

/// Why the Reverb keeps a huge peak: its network rings for the decay time, so
/// a guarded peak is still sounding when the check ends (reverb.md, rule 16).
const REVERB_HOLDS: &str = "A huge input is a real peak. The guard holds it to a finite level, the soft limit writes it below 2, and the tail rightly rings past the end of the check at the default 2.8 s decay.";

/// True for an input that swings a delay time up to nearly a second, which
/// rightly keeps the huge value in the line past the end of the check.
fn sets_delay_time(descriptor: &ModuleDescriptor, port: &str) -> bool {
    port == "time" && matches!(descriptor.id, "loom.fx.delay-line" | "loom.filter.all-pass")
}

/// The inputs a run uses, as [`AllInputException`] names them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Inputs {
    /// Port defaults and a busy signal.
    Any,
    /// Port defaults only.
    Default,
    /// A busy signal on every input only.
    Busy,
}

/// One run of [`check_all_at_once`]: a module, its inputs, and the one choice
/// parameter moved off its default, if any.
#[derive(Clone, Copy)]
struct Run {
    descriptor: &'static ModuleDescriptor,
    running: bool,
    busy: bool,
    option: Option<(&'static str, f32)>,
}

impl Run {
    /// Every all-input run of `descriptor` on `running` and `busy`.
    fn each(descriptor: &'static ModuleDescriptor, running: bool, busy: bool) -> Vec<Self> {
        let run = |option| Self {
            descriptor,
            running,
            busy,
            option,
        };
        std::iter::once(None)
            .chain(choice_options(descriptor, |spec| spec.default).into_iter().map(Some))
            .map(run)
            .collect()
    }

    /// The harness this run checks.
    fn harness(&self) -> Harness {
        let harness = harness(self.descriptor, self.running, self.busy);
        match self.option {
            Some((name, value)) => harness.param(name, value),
            None => harness,
        }
    }

    /// The value the choice parameter `name` has in this run. A run that moves
    /// another parameter has `name` at its default.
    fn value_of(&self, name: &str) -> f32 {
        match self.option {
            Some((moved, value)) if moved == name => value,
            _ => {
                let index = self.descriptor.param_index(name);
                let index = index.unwrap_or_else(|| panic!("{} has no parameter `{name}`", self.descriptor.id));
                self.descriptor.params[index].default
            }
        }
    }

    /// True when this run only has to stay finite ([`NOTE_SOURCES_HOLD`],
    /// [`HOLDS_UNTIL_NEXT_TRIGGER`]).
    fn holds(&self) -> bool {
        NOTE_SOURCES_HOLD
            .iter()
            .any(|(id, busy)| *id == self.descriptor.id && busy.is_none_or(|busy| busy == self.busy))
            || !self.busy && HOLDS_UNTIL_NEXT_TRIGGER.iter().any(|entry| self.held_by(entry))
    }

    /// True when `entry` of [`HOLDS_UNTIL_NEXT_TRIGGER`] names this run's
    /// module and setting.
    fn held_by(&self, (id, setting): &(&str, Option<(&str, f32)>)) -> bool {
        *id == self.descriptor.id && setting.is_none_or(|(name, value)| self.value_of(name) == value)
    }

    /// The run, for a failure message.
    fn what(&self) -> String {
        let inputs = if self.busy { "busy inputs" } else { "default inputs" };
        match self.option {
            Some((name, value)) => format!("{inputs}, {name} = {value}"),
            None => format!("{inputs}, defaults"),
        }
    }
}

/// Runs where every input being huge at once rightly leaves a module different
/// from a clean render.
struct AllInputException {
    /// The module's ID.
    module: &'static str,
    /// The inputs of the runs it excuses.
    inputs: Inputs,
    /// The setting a run must have to be excused, as `(choice parameter, value)`.
    /// A run that moves another parameter has the default. `None` is any setting.
    setting: Option<(&'static str, f32)>,
    /// Why the module rightly differs there.
    reason: &'static str,
}

impl AllInputException {
    /// True if this entry excuses `run`.
    fn excuses(&self, run: &Run) -> bool {
        self.module == run.descriptor.id
            && match self.inputs {
                Inputs::Any => true,
                Inputs::Default => !run.busy,
                Inputs::Busy => run.busy,
            }
            && self.setting.is_none_or(|(name, value)| run.value_of(name) == value)
    }
}

/// Why Drive still differs after a huge peak: its Low cut rings the peak down,
/// and the drive gain lifts the tail into the curve.
const DRIVE_LOW_CUT: &str = "A 300 dB peak rings down through Low cut, a 12 dB/octave high-pass at the 30 Hz default, whose tail decays as e^(-133 t): about 0.06 is left 0.28 s later, and the drive gain lifts that tail into the curve, too slow for the settling time. A linear filter's tail of that size passes; a curve after it makes the tail audible.";

/// Why the State Machine differs after a huge event: the move is real.
const STATE_MACHINE_MOVES: &str = "A huge event is a real rising edge, after the reset on its frame, so the machine really moves to another state and stays there with no later event. A move to Stay, to State 1, or to a state above the four in use leaves it in State 1. Busy inputs recover only because the events and the reset get the same wave.";

/// Why Dynamics still turns down after a huge peak, in its modes that do so.
const FOLLOWER_RELEASE: &str = "A huge input is a real peak, held at +24 dB. The level falls from it at the release, 0.15 s by default, which takes longer than the settling time.";
const FUNCTION_SLEW: &str = "A huge input is a real target. While nothing runs the output slews toward it at 1 per fall time, 0.2 s by default, so it climbs during the hold and comes back down more slowly than the settling time.";
const DYNAMICS_RELEASE: &str = "A huge input is a real 300 dB peak. Its release takes longer than the settling time.";

/// Where every input being huge at once rightly leaves a module different from a
/// clean render, and why. The module must still stay finite and return to a
/// normal size. An entry names the inputs and the setting it is about, so a bug
/// in another mode, or with other inputs, still fails. Every run it excuses must
/// fail the full check ([`every_all_input_exception_is_needed`]).
const ALL_INPUT_EXCEPTIONS: &[AllInputException] = &[
    AllInputException {
        module: "loom.mod.envelope-follower",
        inputs: Inputs::Any,
        setting: None,
        reason: FOLLOWER_RELEASE,
    },
    AllInputException {
        module: "loom.mod.function-generator",
        inputs: Inputs::Default,
        setting: Some(("after", 1.0)),
        reason: "In Hold, the huge trigger's rise rightly holds at 1 until the next trigger, which default inputs never send.",
    },
    AllInputException {
        module: "loom.mod.function-generator",
        inputs: Inputs::Default,
        setting: Some(("loop", 1.0)),
        reason: "With Loop on, a huge trigger starts a rise at another time than the clean render's loop, so the cycle comes back at another point. Each cycle still runs between the input and 1.",
    },
    AllInputException {
        module: "loom.mod.function-generator",
        inputs: Inputs::Default,
        setting: Some(("time_mode", 1.0)),
        reason: "In Notes the fall takes a 1/4 note, 0.5 s at 120 BPM, longer than the settling time, after the huge trigger's rise.",
    },
    AllInputException {
        module: "loom.fx.dynamics",
        inputs: Inputs::Default,
        setting: None,
        reason: DYNAMICS_RELEASE,
    },
    // Expand, Gate, and Duck recover in time on busy inputs.
    AllInputException {
        module: "loom.fx.dynamics",
        inputs: Inputs::Busy,
        setting: Some(("mode", 0.0)),
        reason: DYNAMICS_RELEASE,
    },
    AllInputException {
        module: "loom.fx.dynamics",
        inputs: Inputs::Busy,
        setting: Some(("mode", 1.0)),
        reason: DYNAMICS_RELEASE,
    },
    AllInputException {
        module: "loom.fx.delay",
        inputs: Inputs::Any,
        setting: None,
        reason: DELAY_HOLDS,
    },
    AllInputException {
        module: "loom.fx.reverb",
        inputs: Inputs::Busy,
        setting: None,
        reason: REVERB_HOLDS,
    },
    AllInputException {
        module: "loom.fx.reverb",
        inputs: Inputs::Default,
        setting: Some(("mode", 4.0)),
        reason: "In Spring, the huge input writes each loop's soft limit, and the loops rightly ring with it for the default 2.8 s decay, past the end of the check. Each side has one output, with no lines whose signs could cancel. At the shortest decay, 0.1 s, the run recovers: `spring_recovers_at_its_shortest_decay`.",
    },
    AllInputException {
        module: "loom.fx.reverb",
        inputs: Inputs::Default,
        setting: Some(("mode", 3.0)),
        reason: "In Cloud, the long input all-passes ring with the held value, so for about 0.3 s after the hold the lines hold the limit with differing signs, and the late output does not cancel. With those all-passes at gain 0, the run recovers. In Room, Hall, and Plate the lines reach the same value within the settling time, and the late output's signs cancel it.",
    },
    AllInputException {
        module: "loom.mod.envelope",
        inputs: Inputs::Any,
        setting: Some(("mode", 0.0)),
        reason: "In ADSR mode, a huge gate is a real rising edge, so the envelope really plays.",
    },
    AllInputException {
        module: "loom.mod.envelope",
        inputs: Inputs::Default,
        setting: Some(("mode", 2.0)),
        reason: "In AR mode, as in ADSR, a huge gate is a real rising edge, so the envelope really plays; a busy gate releases it again.",
    },
    AllInputException {
        module: "loom.distort.drive",
        inputs: Inputs::Any,
        setting: None,
        reason: DRIVE_LOW_CUT,
    },
    AllInputException {
        module: "loom.filter.comb",
        inputs: Inputs::Default,
        setting: Some(("form", 0.0)),
        reason: COMB_RINGS,
    },
    AllInputException {
        module: "loom.filter.hilbert",
        inputs: Inputs::Any,
        setting: None,
        reason: HILBERT_RINGS,
    },
    AllInputException {
        module: "loom.filter.low-pass-gate",
        inputs: Inputs::Any,
        setting: Some(("mode", 1.0)),
        reason: "In Filter only the level stays at 1. A huge positive Open opens the filter; when every input flips to a huge negative value, and then back to the default Open 0, the filter closes to 20 Hz, where the 300 dB peak in its state rings down as about e^(-126 t), too slow for the settling time. In Both and Amplifier only the closed amplifier silences that tail.",
    },
    AllInputException {
        module: "loom.filter.eq",
        inputs: Inputs::Any,
        setting: Some(("low_slope", 2.0)),
        reason: "A 300 dB peak rings down through the 24 dB low cut. At the 40 Hz default its slowest pole falls 96 per second, too slow for the settling time.",
    },
    AllInputException {
        module: "loom.logic.memory",
        inputs: Inputs::Default,
        setting: Some(("mode", 2.0)),
        reason: "In Data mode, a huge clock remembers a huge input, and the module's job is to keep it. Busy inputs recover only because A and the clock get the same wave.",
    },
    AllInputException {
        module: "loom.mod.random",
        inputs: Inputs::Default,
        setting: None,
        reason: "A huge trigger is a real rising edge, so it takes a value from the stream early. Busy inputs recover only because the trigger and the reset get the same wave.",
    },
    AllInputException {
        module: "loom.gate.repeater",
        inputs: Inputs::Any,
        setting: Some(("mode", 1.0)),
        reason: "In Burst mode, a huge gate is a real rising edge, and a burst fires its Count of repeats whatever the input does after it, so it plays on past the hold. On busy inputs the gate is high when the hold ends, so no new edge restarts the burst on the clean render's frame.",
    },
    // Event 1 from State 1 to a state in use: 2 (the default), 3, or 4.
    AllInputException {
        module: "loom.logic.state-machine",
        inputs: Inputs::Default,
        setting: Some(("state1_event1", 2.0)),
        reason: STATE_MACHINE_MOVES,
    },
    AllInputException {
        module: "loom.logic.state-machine",
        inputs: Inputs::Default,
        setting: Some(("state1_event1", 3.0)),
        reason: STATE_MACHINE_MOVES,
    },
    AllInputException {
        module: "loom.logic.state-machine",
        inputs: Inputs::Default,
        setting: Some(("state1_event1", 4.0)),
        reason: STATE_MACHINE_MOVES,
    },
    AllInputException {
        module: "loom.logic.shift-register",
        inputs: Inputs::Default,
        setting: None,
        reason: "A huge clock is a real rising edge, after the reset on its frame, so the stages really shift once and keep that step with no later clock. Busy inputs recover only because the clock and the reset get the same wave.",
    },
    // On default inputs it only has to stay finite (`HOLDS_UNTIL_NEXT_TRIGGER`).
    AllInputException {
        module: "loom.pitch.quantise",
        inputs: Inputs::Busy,
        setting: Some(("mode", 1.0)),
        reason: "In On trigger mode, a huge trigger captures the huge input as a note, and holds it until the next trigger (sample and hold).",
    },
    // On default inputs it only has to stay finite (`HOLDS_UNTIL_NEXT_TRIGGER`).
    AllInputException {
        module: "loom.mod.sample-hold",
        inputs: Inputs::Busy,
        setting: Some(("mode", 0.0)),
        reason: "In Sample mode, a huge trigger captures the huge input, and holds it until the next trigger.",
    },
    AllInputException {
        module: "loom.mod.fractal-noise",
        inputs: Inputs::Any,
        setting: None,
        reason: RESTARTS,
    },
    AllInputException {
        module: "loom.phase.coupled",
        inputs: Inputs::Any,
        setting: None,
        reason: RESTARTS,
    },
    AllInputException {
        module: "loom.phys.brownian",
        inputs: Inputs::Any,
        setting: None,
        reason: RESTARTS,
    },
    AllInputException {
        module: "loom.phys.bounce",
        inputs: Inputs::Any,
        setting: None,
        reason: BOUNCE_DROPS,
    },
    // Whole: it has no choice parameter, and all four of its runs fail.
    AllInputException {
        module: "loom.filter.all-pass",
        inputs: Inputs::Any,
        setting: None,
        reason: "A 300 dB peak recirculates in the line, and takes longer than the settling time to ring down.",
    },
];

/// True if [`ALL_INPUT_EXCEPTIONS`] excuses `run`.
fn all_input_excused(run: &Run) -> bool {
    ALL_INPUT_EXCEPTIONS.iter().any(|entry| entry.excuses(run))
}

/// Modules that keep the huge value with no later
/// input to replace it. On port defaults, a trigger rises once, as the hold
/// starts, and never again, so Sample and Hold rightly holds what it took, and
/// Voice assigner's released voice holds its note's pitch (polyphony spec, rule
/// 24). The Pitch quantiser in On trigger mode holds the note it snapped. On
/// busy inputs the next trigger or note replaces it, so it stays bounded there.
/// Each entry names the setting it is about, as in [`AllInputException`];
/// `None` is any setting.
const HOLDS_UNTIL_NEXT_TRIGGER: &[(&str, Option<(&str, f32)>)] = &[
    ("loom.mod.sample-hold", None),
    ("loom.voice.assign", None),
    ("loom.pitch.quantise", Some(("mode", 1.0))),
];

/// A harness for `descriptor`, on a transport that plays if `running`, with the
/// check's slow signal on every input if `busy`.
fn harness(descriptor: &'static ModuleDescriptor, running: bool, busy: bool) -> Harness {
    let harness = Harness::new(descriptor)
        .frames(EXTREME_RENDER)
        .transport(TransportSettings {
            running,
            ..TransportSettings::default()
        });
    descriptor
        .inputs
        .iter()
        .filter(|port| busy && !sets_delay_time(descriptor, port.name))
        .fold(harness, |h, port| h.input(port.name, Signal::extreme_busy()))
}

/// `harness` with its continuous parameters at their maximum. Whole-number and
/// choice parameters keep their defaults: a mute at its maximum would silence the
/// input under test, and modes have their own run.
fn turned_up(descriptor: &'static ModuleDescriptor, harness: Harness) -> Harness {
    descriptor
        .params
        .iter()
        .filter(|spec| !spec.options.integer)
        .fold(harness, |h, spec| h.param(spec.name, spec.max))
}

/// Every input of every DSP module in part `part` ([`in_part`]), on
/// `running` and `busy`: one in [`FINITE_INPUTS`] stays finite, one with an
/// exception stays bounded, and any other recovers. Panics with all that fail, not only the first.
fn check_all(part: usize, running: bool, busy: bool) {
    let mut failed = Vec::new();
    for descriptor in in_part(dsp_modules(), part) {
        let harness = harness(descriptor, running, busy);
        let finite = |name: &str| {
            busy && FINITE_INPUTS
                .iter()
                .any(|(id, input, _)| *id == descriptor.id && *input == name)
        };
        if descriptor.inputs.iter().any(|port| finite(port.name)) {
            // The harness has no finite check for one input, so every input
            // takes it, which those that recover pass too.
            failed.extend(failure(descriptor.id, || harness.check_extreme_finite()));
        }
        for port in descriptor.inputs.iter().filter(|port| !finite(port.name)) {
            let excused = EXCEPTIONS
                .iter()
                .any(|(id, input, _)| *id == descriptor.id && *input == port.name);
            failed.extend(if excused {
                failure(descriptor.id, || harness.check_extreme_stays_bounded_on(port.name))
            } else {
                failure(descriptor.id, || harness.check_extreme_recovery_on(port.name))
            });
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

in_parts!(
    /// Each input on its port default, on a stopped transport.
    every_module_survives_with_default_inputs_when_stopped,
    |part| check_all(part, false, false)
);

in_parts!(
    /// Each input on its port default, on a playing transport.
    every_module_survives_with_default_inputs_when_playing,
    |part| check_all(part, true, false)
);

in_parts!(
    /// Each input on a busy signal, on a stopped transport.
    every_module_survives_with_busy_inputs_when_stopped,
    |part| check_all(part, false, true)
);

in_parts!(
    /// Each input on a busy signal, on a playing transport.
    every_module_survives_with_busy_inputs_when_playing,
    |part| check_all(part, true, true)
);

/// Every input of every DSP module in part `part` ([`in_part`]) takes the
/// huge value together, on `running` and `busy`, at the defaults and in each
/// option of each choice parameter. An excused run stays bounded, and any
/// other recovers. Panics with all that fail.
fn check_all_at_once(part: usize, running: bool, busy: bool) {
    let mut failed = Vec::new();
    for descriptor in in_part(dsp_modules(), part) {
        for run in Run::each(descriptor, running, busy) {
            let message = failure(descriptor.id, || {
                if run.holds() {
                    run.harness().check_extreme_finite_all();
                } else if all_input_excused(&run) || run.busy && NOTE_SOURCES_BOUNDED_ON_BUSY.contains(&descriptor.id) {
                    run.harness().check_extreme_stays_bounded_all();
                } else {
                    run.harness().check_extreme_recovery_all();
                }
            });
            failed.extend(message.map(|message| format!("{}: {message}", run.what())));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

in_parts!(
    /// Every input at once on its port default's run, on a stopped transport.
    every_module_survives_every_input_huge_with_default_inputs_when_stopped,
    |part| check_all_at_once(part, false, false)
);

in_parts!(
    /// Every input at once on its port default's run, on a playing transport.
    every_module_survives_every_input_huge_with_default_inputs_when_playing,
    |part| check_all_at_once(part, true, false)
);

in_parts!(
    /// Every input at once on a busy signal, on a stopped transport.
    every_module_survives_every_input_huge_with_busy_inputs_when_stopped,
    |part| check_all_at_once(part, false, true)
);

in_parts!(
    /// Every input at once on a busy signal, on a playing transport.
    every_module_survives_every_input_huge_with_busy_inputs_when_playing,
    |part| check_all_at_once(part, true, true)
);

/// Each module in part `part` ([`in_part`]) on `busy` with its continuous
/// parameters at their maximum stays finite, each input in turn and every
/// input at once. A gain above 1 overflows on one huge input. Panics with all
/// that fail.
fn check_turned_up(part: usize, busy: bool) {
    let mut failed = Vec::new();
    for descriptor in in_part(dsp_modules(), part) {
        let harness = turned_up(descriptor, harness(descriptor, true, busy));
        failed.extend(failure(descriptor.id, || harness.check_extreme_finite()));
        failed.extend(failure(descriptor.id, || harness.check_extreme_finite_all()));
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

in_parts!(
    /// Parameters at their maximum, with inputs on their port defaults.
    every_module_stays_finite_turned_up_with_default_inputs,
    |part| check_turned_up(part, false)
);

in_parts!(
    /// Parameters at their maximum, with inputs on a busy signal.
    every_module_stays_finite_turned_up_with_busy_inputs,
    |part| check_turned_up(part, true)
);

/// The stopped and playing, default and busy runs of the check.
const RUNS: [(bool, bool); 4] = [(false, false), (false, true), (true, false), (true, true)];

/// The entries of [`ALL_INPUT_EXCEPTIONS`] in part `part` ([`in_part`]):
/// every run each excuses fails the full check.
fn check_exceptions_needed(part: usize) {
    let mut unneeded = Vec::new();
    for entry in in_part(ALL_INPUT_EXCEPTIONS.iter(), part) {
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == entry.module)
            .unwrap_or_else(|| panic!("{} is not a module", entry.module));
        let excused: Vec<Run> = RUNS
            .into_iter()
            .flat_map(|(running, busy)| Run::each(descriptor, running, busy))
            .filter(|run| !run.holds() && entry.excuses(run))
            .collect();
        assert!(!excused.is_empty(), "{} excuses no run: {}", entry.module, entry.reason);
        for run in excused {
            if failure(entry.module, || run.harness().check_extreme_recovery_all()).is_none() {
                unneeded.push(format!(
                    "{}: {} passes the full check with every input huge, so it needs no exception ({})",
                    entry.module,
                    run.what(),
                    entry.reason
                ));
            }
        }
    }
    assert!(unneeded.is_empty(), "{}", unneeded.join("\n"));
}

in_parts!(
    /// Every run an all-input exception excuses fails the full check, so the table
    /// cannot go stale, or cover a run that passes, and hide a later bug. Runs of a
    /// module in [`HOLDS_UNTIL_NEXT_TRIGGER`] on port defaults take another check, so
    /// they do not count.
    every_all_input_exception_is_needed,
    check_exceptions_needed
);

/// Each module that keeps the huge value on port defaults still does, in
/// every run its entry names, so [`HOLDS_UNTIL_NEXT_TRIGGER`] cannot go
/// stale.
#[test]
fn every_held_value_exception_is_needed() {
    for entry in HOLDS_UNTIL_NEXT_TRIGGER {
        let id = entry.0;
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        let held: Vec<Run> = [false, true]
            .into_iter()
            .flat_map(|running| Run::each(descriptor, running, false))
            .filter(|run| run.held_by(entry))
            .collect();
        assert!(!held.is_empty(), "{id} holds in no run");
        for run in held {
            assert!(
                failure(id, || run.harness().check_extreme_stays_bounded_all()).is_some(),
                "{id}, {}: returns to a normal size with every input huge, so it needs no exception",
                run.what()
            );
        }
    }
}

/// Each exception is still needed for its own input, so the table cannot go
/// stale and hide a later bug.
#[test]
fn every_exception_is_needed() {
    for (id, input, _) in EXCEPTIONS {
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == *id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        let needed = [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .any(|(running, busy)| {
                failure(id, || {
                    harness(descriptor, running, busy).check_extreme_recovery_on(input)
                })
                .is_some()
            });
        assert!(needed, "{id} `{input}` passes the full check, so it needs no exception");
    }
}

/// The last output of `harness`, past any start-up.
fn last(harness: Harness) -> f32 {
    *harness.render().output("out").last().expect("the render has frames")
}

/// Multiply holds a product that overflows at the largest finite value,
/// keeping its sign (ADR-0037).
#[test]
fn multiply_holds_a_product_that_overflows() {
    let product = |b: f32| {
        Harness::new(&math::MUL)
            .frames(8)
            .input("a", Signal::constant(f32::MAX))
            .input("b", Signal::constant(b))
    };
    assert_eq!(last(product(f32::MAX)), f32::MAX);
    assert_eq!(last(product(-f32::MAX)), -f32::MAX);
    assert_eq!(last(product(0.0)), 0.0);
}

/// Scale holds a result that overflows at its widest factor, keeping its
/// sign, and a factor of 0 with an offset gives the offset, not NaN
/// (ADR-0037, ADR-0072).
#[test]
fn scale_holds_a_result_that_overflows() {
    let huge = |factor: f32, offset: f32| {
        Harness::new(&level::SCALE)
            .frames(8)
            .param("factor", factor)
            .param("offset", offset)
            .input("in", Signal::constant(f32::MAX))
    };
    assert_eq!(last(huge(10.0, 0.0)), f32::MAX);
    assert_eq!(last(huge(-10.0, 0.0)), -f32::MAX);
    assert_eq!(last(huge(0.0, 0.5)), 0.5);
}

/// The overflow rule keeps the sign.
#[test]
fn a_held_overflow_keeps_its_sign() {
    let huge = Signal::constant;
    let mul = Harness::new(&math::MUL)
        .frames(8)
        .input("a", huge(f32::MAX))
        .input("b", huge(-f32::MAX));
    assert_eq!(last(mul), -f32::MAX);
    let add = Harness::new(&math::ADD)
        .frames(8)
        .input("a", huge(-f32::MAX))
        .input("b", huge(-f32::MAX));
    assert_eq!(last(add), -f32::MAX);
    let sub = Harness::new(&math::SUB)
        .frames(8)
        .input("a", huge(f32::MAX))
        .input("b", huge(-f32::MAX));
    assert_eq!(last(sub), f32::MAX);
    let fade = Harness::new(&mix::CROSSFADE)
        .frames(8)
        .input("a", huge(-f32::MAX))
        .input("b", huge(-f32::MAX));
    assert_eq!(last(fade), -f32::MAX);
}

/// A muted Mixer input with its level turned up gives 0, not NaN: the level
/// overflows it first, and infinity times a mute of 0 is NaN.
#[test]
fn a_muted_mixer_input_stays_silent_at_a_huge_level() {
    let mixer = Harness::new(&mix::MIXER)
        .frames(8)
        .param("level1", 2.0)
        .param("mute1", 1.0)
        .input("in1", Signal::constant(f32::MAX));
    assert_eq!(last(mixer), 0.0);
}

/// Amplifier holds a huge input at its top gain, above 1, and its gain of 0
/// is silence.
#[test]
fn the_amplifier_holds_an_overflow() {
    let amp = |gain: f32| {
        Harness::new(&level::AMP)
            .frames(8)
            .param("gain", gain)
            .input("in", Signal::constant(f32::MAX))
    };
    assert_eq!(last(amp(2.0)), f32::MAX);
    assert_eq!(last(amp(0.0)), 0.0);
}

/// The rule is about finite inputs only: an infinite input still passes through,
/// as a cable may carry it (ADR-0007).
#[test]
fn a_non_finite_input_still_passes_through() {
    let infinity = || Signal::constant(f32::INFINITY);
    assert_eq!(
        last(
            Harness::new(&math::MUL)
                .frames(8)
                .input("a", infinity())
                .input("b", Signal::constant(2.0))
        ),
        f32::INFINITY
    );
    assert_eq!(
        last(Harness::new(&math::ADD).frames(8).input("a", infinity())),
        f32::INFINITY
    );
    assert_eq!(
        last(Harness::new(&math::SUB).frames(8).input("a", infinity())),
        f32::INFINITY
    );
    assert_eq!(
        last(Harness::new(&mix::MIXER).frames(8).input("in1", infinity())),
        f32::INFINITY
    );
    assert_eq!(
        last(Harness::new(&level::SCALE).frames(8).input("in", infinity())),
        f32::INFINITY,
        "Scale at factor 1"
    );
}

/// The proof behind Spring's all-input exception: at its shortest decay,
/// 0.1 s, Spring's tail dies within the check, so a huge value on every
/// input at once leaves it as a clean render does, on a stopped and on a
/// playing transport. If Spring ever held a value for good, this fails.
#[test]
fn spring_recovers_at_its_shortest_decay() {
    let reverb = ALL
        .iter()
        .find(|descriptor| descriptor.id == "loom.fx.reverb")
        .expect("the Reverb is registered");
    let decay = reverb.params[reverb.param_index("decay").expect("a decay")].min;
    assert_eq!(decay, 0.1);
    for running in [false, true] {
        harness(reverb, running, false)
            .param("mode", 4.0)
            .param("decay", decay)
            .check_extreme_recovery_all();
    }
}

/// With Low cut at its top, 1 kHz, its tail dies within the check, so a
/// huge value on Drive's input leaves it as a clean render does, in every
/// mode, on busy and default inputs. This backs the Low cut reason of its
/// exception: if Drive held a value for good, this fails.
#[test]
fn drive_recovers_with_low_cut_at_its_top() {
    let drive = ALL
        .iter()
        .find(|descriptor| descriptor.id == "loom.distort.drive")
        .expect("Drive is registered");
    let lowcut = drive.params[drive.param_index("low_cut").expect("a low cut")].max;
    assert_eq!(lowcut, 1_000.0);
    for mode in 0..6 {
        for busy in [false, true] {
            harness(drive, true, busy)
                .param("mode", mode as f32)
                .param("low_cut", lowcut)
                .check_extreme_recovery_all();
        }
    }
}

/// Each note source in [`NOTE_SOURCES_HOLD`] still fails the bounded check
/// with every input huge in every run its entry excuses, so the list cannot
/// go stale or excuse more than it needs.
#[test]
fn every_note_source_hold_is_needed() {
    let mut unneeded = Vec::new();
    for (id, busy) in NOTE_SOURCES_HOLD {
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == *id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        let runs = RUNS
            .into_iter()
            .filter(|(_, run_busy)| busy.is_none_or(|busy| busy == *run_busy))
            .flat_map(|(running, run_busy)| Run::each(descriptor, running, run_busy));
        for run in runs {
            if failure(id, || run.harness().check_extreme_stays_bounded_all()).is_none() {
                let running = if run.running { "playing" } else { "stopped" };
                unneeded.push(format!("{id}, {}, {running}", run.what()));
            }
        }
    }
    assert!(
        unneeded.is_empty(),
        "these runs return to a normal size with every input huge, so their entry is too wide:\n{}",
        unneeded.join("\n")
    );
}

/// Each note source in [`NOTE_SOURCES_BOUNDED_ON_BUSY`] still fails the
/// recovery check with every input huge in every run on busy inputs, and is
/// in [`NOTE_SOURCES_HOLD`], so a longer check sees it recover.
#[test]
fn every_bounded_note_source_is_needed() {
    let mut unneeded = Vec::new();
    for id in NOTE_SOURCES_BOUNDED_ON_BUSY {
        assert!(
            NOTE_SOURCES_HOLD.iter().any(|(held, _)| held == id),
            "{id} is not in NOTE_SOURCES_HOLD, so no check sees it recover"
        );
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == *id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        for running in [false, true] {
            for run in Run::each(descriptor, running, true) {
                if failure(id, || run.harness().check_extreme_recovery_all()).is_none() {
                    unneeded.push(format!("{id}, {}, running {running}", run.what()));
                }
            }
        }
    }
    assert!(
        unneeded.is_empty(),
        "these runs recover with every input huge, so they need no entry:\n{}",
        unneeded.join("\n")
    );
}

/// Each input in [`FINITE_INPUTS`] still fails the bounded check in every
/// run on busy inputs, the runs it excuses, so the list cannot go stale; and
/// its module is in [`NOTE_SOURCES_HOLD`], so
/// [`every_note_source_recovers_after_clean_notes`] checks that it recovers.
#[test]
fn every_finite_input_is_needed() {
    let mut unneeded = Vec::new();
    for (id, input, _) in FINITE_INPUTS {
        assert!(
            NOTE_SOURCES_HOLD.iter().any(|(held, _)| held == id),
            "{id} is in FINITE_INPUTS but not NOTE_SOURCES_HOLD, so no check sees it recover"
        );
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == *id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        for running in [false, true] {
            if failure(id, || {
                harness(descriptor, running, true).check_extreme_stays_bounded_on(input)
            })
            .is_none()
            {
                unneeded.push(format!("{id} `{input}`, running {running}"));
            }
        }
    }
    assert!(
        unneeded.is_empty(),
        "these inputs return to a normal size on busy inputs, so they need no entry:\n{}",
        unneeded.join("\n")
    );
}

/// How many periods of the busy signal [`note_source_recovers`] renders.
/// The busy gate rises once a period, so the source plays a clean note in
/// each after the huge one.
const NOTE_PERIODS: usize = 6;

/// The busy signal's period: one rise of its gate, in frames.
const BUSY_PERIOD: usize = EXTREME_RENDER / 2;

/// The busy signal, as `Signal::extreme_busy` makes it, on frame `frame`,
/// for the inputs that also take a huge value. The others, and every input of
/// the clean render, take `Signal::extreme_busy` itself, so if this copy
/// drifted from it, no render would match the clean one.
fn busy(frame: usize) -> f32 {
    0.75 * (frame as f64 * std::f64::consts::TAU * 2.0 / 48_000.0).sin() as f32
}

/// `run` on busy inputs, at one voice, rendered for [`NOTE_PERIODS`] with
/// `value` then `flipped` on the inputs `huge` over the shared check's window.
fn note_source_render(run: &Run, huge: &[&'static str], (value, flipped): (f32, f32)) -> loom_test::Render {
    let huge_window = move |frame: usize| match frame {
        f if (EXTREME_START..EXTREME_FLIP).contains(&f) => Some(value),
        f if (EXTREME_FLIP..EXTREME_START + EXTREME_FRAMES).contains(&f) => Some(flipped),
        _ => None,
    };
    let harness = run
        .descriptor
        .inputs
        .iter()
        .fold(Harness::new(run.descriptor), |h, port| {
            let signal = if huge.contains(&port.name) {
                Signal::from_fn(move |f| huge_window(f).unwrap_or(busy(f)))
            } else {
                Signal::extreme_busy()
            };
            h.input(port.name, signal)
        })
        .frames(NOTE_PERIODS * BUSY_PERIOD)
        .transport(TransportSettings {
            running: run.running,
            ..TransportSettings::default()
        })
        .param("voices", 1.0);
    match run.option {
        // A run of the voice count is the same run at one voice.
        Some(("voices", _)) | None => harness,
        Some((name, value)) => harness.param(name, value),
    }
    .render()
}

/// Panics unless `run` of a note source, at one voice with huge values on
/// the inputs `huge`, plays its last period of busy notes as a clean render
/// does: the huge note is gone once clean notes have taken its voice.
fn note_source_recovers(run: &Run, huge: &[&'static str]) {
    let clean = note_source_render(run, &[], (0.0, 0.0));
    let from = (NOTE_PERIODS - 1) * BUSY_PERIOD;
    let mut touched = false;
    for pair in [(f32::MAX, f32::MAX), (-f32::MAX, -f32::MAX), (f32::MAX, -f32::MAX)] {
        let render = note_source_render(run, huge, pair);
        for output in run.descriptor.outputs {
            let (a, b) = (
                render.voice_output(output.name, 0, 0),
                clean.voice_output(output.name, 0, 0),
            );
            let peak = b.iter().fold(1.0f32, |peak, v| peak.max(v.abs()));
            touched |= (0..from).any(|f| (a[f] - b[f]).abs() > peak * 1e-3);
            if let Some(frame) = (from..a.len()).find(|&f| (a[f] - b[f]).abs() > peak * 1e-3) {
                panic!(
                    "{}, {}: after {:e} then {:e} on {huge:?}, output `{}` is {} at frame {frame}, but {} on a clean render",
                    run.descriptor.id,
                    run.what(),
                    pair.0,
                    pair.1,
                    output.name,
                    a[frame],
                    b[frame]
                );
            }
        }
    }
    // The huge values changed the notes, so the match at the end is a recovery.
    assert!(
        touched,
        "{}, {}: huge values on {huge:?} change nothing",
        run.descriptor.id,
        run.what()
    );
}

/// Each note source the shared check lets off with finite outputs
/// ([`NOTE_SOURCES_HOLD`], [`FINITE_INPUTS`]) still recovers: at one voice
/// on busy inputs, once clean notes have followed the huge one, in every run
/// of its choices, with every input huge at once and with each listed input
/// alone. So the lists cannot hide a module that sticks.
#[test]
fn every_note_source_recovers_after_clean_notes() {
    for (id, _) in NOTE_SOURCES_HOLD {
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == *id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        let every: Vec<&'static str> = descriptor.inputs.iter().map(|port| port.name).collect();
        for running in [false, true] {
            for run in Run::each(descriptor, running, true) {
                note_source_recovers(&run, &every);
                for (_, input, _) in FINITE_INPUTS.iter().filter(|(module, ..)| module == id) {
                    note_source_recovers(&run, &[input]);
                }
            }
        }
    }
}

/// A huge note on an output voice past the first is gone once a clean note
/// takes that voice again. With two output voices, each note takes the voice
/// free the longest (polyphony spec, rule 19): the clean note at frame 0
/// takes voice 0, the huge one at 200 voice 1, the clean one at 400 voice 0,
/// and the clean one at 600 voice 1 again. A voice not taken again may keep
/// its values (rule 24), so only the reused voice is checked.
#[test]
fn a_note_source_reusing_a_voice_drops_its_huge_note() {
    let clean = 0.1;
    for id in ["loom.note.strum", "loom.note.hold"] {
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        for huge in [f32::MAX, -f32::MAX] {
            let render = Harness::new(descriptor)
                .frames(800)
                .param("voices", 2.0)
                .input(
                    "pitch",
                    Signal::from_fn(move |f| if (200..300).contains(&f) { huge } else { clean }),
                )
                .input("gate", Signal::from_fn(|f| if f % 200 < 100 { 1.0 } else { 0.0 }))
                .render();
            let pitch = render.voice_output("pitch", 1, 0);
            assert_eq!(pitch[250], huge, "{id}: the huge note is on voice 1");
            assert_eq!(pitch[650], clean, "{id}: voice 1, taken again, plays the clean note");
            assert_eq!(
                render.voice_output("gate", 1, 0)[650],
                1.0,
                "{id}: voice 1 plays at 650"
            );
        }
    }
}
