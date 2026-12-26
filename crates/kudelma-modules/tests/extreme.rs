//! Every built-in DSP module survives huge finite inputs (#552).
//!
//! Cables carry any `f32` and are never clipped (ADR-0007), so a feedback patch
//! can send very large values into a module. See
//! `Harness::check_extreme_recovery`.

use crate::common;

use common::transport_readers::follows_transport;
use common::{assert_parts_hold_each_case_once, dsp_modules, failure, in_part, in_parts, settings};
use kudelma_core::{InputKey, ModuleDescriptor, ParamKey, TransportSettings, input, output, param, param_index};
use kudelma_modules::{ALL, acoustic, distort, fx, level, math, mix, note, osc, phase, time};
use kudelma_test::{EXTREME_FLIP, EXTREME_FRAMES, EXTREME_RENDER, EXTREME_START, Harness, Signal};

mod lists;
use lists::{
    ALL_INPUT_EXCEPTIONS, EXCEPTIONS, FINITE_INPUTS, FINITE_ONLY, HOLDS_UNTIL_NEXT_TRIGGER, NOTE_SOURCES_HOLD,
};

/// Inputs where a huge value rightly leaves a module different from a clean
/// render, and why: `(module, input, reason)`. The module must still stay finite
/// and return to a normal size. Every other input of the module gets the full
/// check, so a reason only excuses the input it is about.
/// Why an oscillator's `pitch` input cannot match a clean render (ADR-0042).
const OWN_PHASE_PITCH: &str = "A huge pitch runs the own phase at its fastest for a while, so the wave comes back at another point in its cycle, as a Phase Generator's output does.";

/// Why Clock Quantise cannot match a clean render on its event and reset
/// inputs, on busy inputs and on port defaults alike.
const QUANTISE_ORDER: &str = "A huge value is a real rising edge, and an event waits for the next grid point, up to a bar, which is longer than the settling time. With busy inputs it also moves the event before or after the reset, so the reset rightly drops a held event, or lets one through.";

/// Why a living system with a reset input differs after a huge one: a reset
/// puts its state back at the start, so it runs from another point in time.
const RESTARTS: &str = "A huge reset is a real rising edge, so the system really restarts, and runs on from its start at another moment than the clean render.";

/// Why Bounce differs after a huge drop: its drop gate is normalled to the
/// transport playing, so a huge value, or the gate's return after a huge
/// negative one, is a real rising edge.
const BOUNCE_DROPS: &str = "A huge drop, or the return of the playing gate after a huge negative one, is a real rising edge, so the ball really falls again and bounces until it rests.";

/// Why Pendulum differs after a huge release: its release gate is
/// normalled to the transport playing, so a huge value, or the gate's
/// return after a huge negative one, is a real rising edge, and a chaotic
/// swing started at another moment never meets the clean one again.
const PENDULUM_RELEASES: &str = "A huge release, or the return of the playing gate after a huge negative one, is a real rising edge, so the arms are let go again, and a chaotic swing started at another moment never meets the clean render again.";

/// Why a note source keeps a huge note: a huge gate is a real rising edge, so
/// a note really plays, with the values its source read at the rise (note
/// effects, rules for sources, rule 3), and its voice holds them after it ends
/// until its next note (polyphony spec, rule 24).
const NOTE_HOLDS: &str = "A huge gate is a real rising edge, so a note really plays, with the values read at its rise, and its released voice holds them until its next note (polyphony spec, rule 24).";

/// Note sources that only have to stay bounded with every input huge at
/// once, in the shared check's runs on busy inputs: the busy gate falls, the
/// last release ends the Arpeggiator's note, and the released voice holds the
/// huge values (polyphony spec, rule 24) until the next note, after the
/// check's window. [`every_note_source_recovers_after_clean_notes`] sees them
/// recover.
const NOTE_SOURCES_BOUNDED_ON_BUSY: &[&str] = &[note::ARPEGGIATOR.id];

/// Why Note Repeat keeps a huge value read at a rise.
const REPEAT_COPIES: &str = "Each copy takes the value its note had at its rise, and at the defaults the copies go on for a second, past the next edge.";

/// Why the Comb Filter keeps a huge peak: in Peaks its loop rings a guarded
/// peak down at the default 90% feedback (filters.md, rule 19).
const COMB_RINGS: &str = "A 300 dB peak recirculates in the comb's loop. The loop's soft limit writes it below 8, and at the default 90% feedback and 220 Hz it falls about 0.9 dB per period, so it still rings when the settling time ends. In Notches the line has no feedback, and the run recovers.";

/// Why the Quarter-Cycle Pair keeps a huge peak: its lowest all-pass poles lie near
/// 1, so its band reaches down to `1.04e-4 f_s` (filters.md, rule 42).
const HILBERT_RINGS: &str = "A huge peak, held at +60 dB as it enters, rings down through the all-pass chains. Their lowest poles, at about 0.9997 so that the 90 degrees reach 5 Hz at 48 kHz, lose about 0.0023 dB a sample, so the peak needs about 1.1 s to fall away, past the settling time. The chains are linear, and the tail falls at that rate to exact zeros.";

/// Why the Delay keeps a huge peak: at its turned-up feedback of 100% the loop
/// holds what it is given (delay-effect.md, rule 14).
const DELAY_HOLDS: &str = "A huge input is a real peak. The soft limit writes it below 2, and the loop rightly keeps its echoes past the end of the check: they fall slowly at the default 40% feedback and 375 ms, and hold at 100%.";

/// Why the Simple Delay keeps a huge peak in Notes: its default note is longer
/// than the check's settling time (delay.md, rule 13).
const LINE_NOTE_HOLDS: &str = "A huge input is a real peak, and a delay line rightly plays it back one delay time later. In Notes the default 1/8 dotted is 375 ms at 120 BPM, past the end of the settling time. In Seconds the default 200 ms is not, and the run recovers.";

/// Why the Reverb keeps a huge peak: its network rings for the decay time, so
/// a guarded peak is still sounding when the check ends (reverb.md, rule 16).
const REVERB_HOLDS: &str = "A huge input is a real peak. The guard holds it to a finite level, the soft limit writes it below 2, and the tail rightly rings past the end of the check at the default 2.8 s decay.";

/// The rate in Hz the check runs Coupled Phases at. The check compares a phase
/// output by its speed, so a restart shows only where a phase wraps, or the
/// pull moves it, inside the compared span of about 0.24 s. At the default
/// 1 Hz that happens for some seeds and not others, so whether its RESTARTS
/// exception is needed would depend on the seed. At 8 Hz every phase wraps
/// about twice in the span, and a restart shows at every seed.
const COUPLED_RATE: f32 = 8.0;

/// [`harness`] for the run of one huge input, `port`. String Section's
/// velocity run has Wander at 0. A huge velocity draws the bow at full speed,
/// so the bow stands elsewhere after it, as the BOW_MOVES_ON exception says.
/// With the players' slow drift on, how far the output is from the clean run
/// after it is down to chance: it measured half the limit, so the case passed
/// by luck, and any later change could tip it over. Every other input, and the
/// all-input runs, still meet the huge values with the drift on.
///
/// The Additive's `phase` run has Drift at 0. The partials drift by a share of
/// each step of the phase, so other steps during a huge value rightly leave
/// them elsewhere, as DRIFT_MOVES_ON in the osc list says. At 0 the wave
/// after it must be the clean one again.
fn harness_on(descriptor: &'static ModuleDescriptor, port: InputKey, running: bool, busy: bool) -> Harness {
    let harness = harness(descriptor, running, busy);
    if port == input!(acoustic::STRING_SECTION, "velocity") {
        harness.param(param!(acoustic::STRING_SECTION, "wander"), 0.0)
    } else if port == input!(osc::ADDITIVE, "phase") {
        harness.param(param!(osc::ADDITIVE, "drift"), 0.0)
    } else {
        harness
    }
}

/// True for an input that swings a delay time up to nearly a second, which
/// rightly keeps the huge value in the line past the end of the check.
fn sets_delay_time(port: InputKey) -> bool {
    port == input!(time::DELAY, "time") || port == input!(time::ALLPASS, "time")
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
    /// Port defaults with the transport playing only: a module whose own
    /// steps run only while it plays.
    DefaultPlaying,
}

/// One run of [`check_all_at_once`]: a module, its inputs, and the one choice
/// parameter moved off its default, if any.
#[derive(Clone, Copy)]
struct Run {
    descriptor: &'static ModuleDescriptor,
    running: bool,
    busy: bool,
    option: Option<(ParamKey, f32)>,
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
        settings(descriptor, |spec| spec.default).map(run).collect()
    }

    /// The harness this run checks.
    fn harness(&self) -> Harness {
        let harness = harness(self.descriptor, self.running, self.busy);
        match self.option {
            Some((name, value)) => harness.param(name, value),
            None => harness,
        }
    }

    /// The value the choice parameter `key` has in this run. A run that moves
    /// another parameter has `key` at its default.
    fn value_of(&self, key: ParamKey) -> f32 {
        match self.option {
            Some((moved, value)) if moved == key => value,
            _ => key.spec().default,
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
    fn held_by(&self, (id, setting): &(&str, Option<(ParamKey, f32)>)) -> bool {
        *id == self.descriptor.id && setting.is_none_or(|(name, value)| self.value_of(name) == value)
    }

    /// The run, for a failure message.
    fn what(&self) -> String {
        let inputs = if self.busy { "busy inputs" } else { "default inputs" };
        match self.option {
            Some((key, value)) => format!("{inputs}, {} = {value}", key.name()),
            None => format!("{inputs}, defaults"),
        }
    }
}

/// Runs where every input being huge at once rightly leaves a module different
/// from a clean render.
#[derive(Clone, Copy)]
struct AllInputException {
    /// The module's ID.
    module: &'static str,
    /// The inputs of the runs it excuses.
    inputs: Inputs,
    /// The settings a run must have to be excused, each a `(choice parameter,
    /// value)`. A run moves one parameter, and the others have their defaults.
    /// Empty is any setting.
    settings: &'static [(ParamKey, f32)],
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
                Inputs::DefaultPlaying => !run.busy && run.running,
            }
            && self.settings.iter().all(|(name, value)| run.value_of(*name) == *value)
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
const DYNAMICS_RELEASE: &str = "A huge input is a real peak, read at the detector's +24 dB ceiling. Its release from there takes longer than the settling time.";

/// True if [`ALL_INPUT_EXCEPTIONS`] excuses `run`.
fn all_input_excused(run: &Run) -> bool {
    ALL_INPUT_EXCEPTIONS.iter().any(|entry| entry.excuses(run))
}

/// A harness for `descriptor`, on a transport that plays if `running`, with the
/// check's slow signal on every input if `busy`.
fn harness(descriptor: &'static ModuleDescriptor, running: bool, busy: bool) -> Harness {
    let harness = Harness::new(descriptor)
        .frames(EXTREME_RENDER)
        .transport(TransportSettings {
            running,
            ..TransportSettings::default()
        });
    let harness = if descriptor.id == phase::COUPLED.id {
        harness.param(param!(phase::COUPLED, "rate"), COUPLED_RATE)
    } else {
        harness
    };
    descriptor
        .input_keys()
        .filter(|port| busy && !sets_delay_time(*port))
        .fold(harness, |h, port| h.input(port, Signal::extreme_busy()))
}

/// `harness` with its continuous parameters at their maximum. Whole-number and
/// choice parameters keep their defaults: a mute at its maximum would silence the
/// input under test, and modes have their own run.
fn turned_up(descriptor: &'static ModuleDescriptor, harness: Harness) -> Harness {
    descriptor
        .param_keys()
        .filter(|key| !key.spec().options.integer)
        .fold(harness, |h, key| h.param(key, key.spec().max))
}

/// True when `descriptor` is in [`FINITE_ONLY`].
fn finite_only(descriptor: &ModuleDescriptor) -> bool {
    FINITE_ONLY.iter().any(|(input, _)| input.is_of(descriptor))
}

/// The DSP modules of part `part` ([`in_part`]). On a playing transport,
/// only those that follow it: any other renders as it does stopped, which
/// the stopped sweep checks (module-test-harness.md, "Playing runs").
fn playing_part(part: usize, running: bool) -> impl Iterator<Item = &'static ModuleDescriptor> {
    in_part(dsp_modules(), part).filter(move |descriptor| !running || follows_transport(descriptor))
}

/// Every input of every DSP module in part `part` ([`in_part`]), on
/// `running` and `busy`, where a playing run takes only the modules that
/// follow the transport ([`playing_part`]): one in [`FINITE_INPUTS`] stays finite, one with an
/// exception stays bounded, and any other recovers. Panics with all that fail, not only the first.
fn check_all(part: usize, running: bool, busy: bool) {
    let mut failed = Vec::new();
    for descriptor in playing_part(part, running) {
        let harness = harness(descriptor, running, busy);
        if finite_only(descriptor) {
            failed.extend(failure(descriptor.id, || harness.check_extreme_finite()));
            continue;
        }
        let finite = |port: InputKey| busy && FINITE_INPUTS.iter().any(|(input, _)| *input == port);
        if descriptor.input_keys().any(finite) {
            // The harness has no finite check for one input, so every input
            // takes it, which those that recover pass too.
            failed.extend(failure(descriptor.id, || harness.check_extreme_finite()));
        }
        for port in descriptor.input_keys().filter(|port| !finite(*port)) {
            let excused = EXCEPTIONS.iter().any(|(input, _)| *input == port);
            let harness = harness_on(descriptor, port, running, busy);
            failed.extend(if excused {
                failure(descriptor.id, || harness.check_extreme_stays_bounded_on(port))
            } else {
                failure(descriptor.id, || harness.check_extreme_recovery_on(port))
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

/// Every input of every DSP module in part `part` ([`playing_part`]) takes
/// the huge value together, on `running` and `busy`, at the defaults and in each
/// option of each choice parameter. An excused run stays bounded, and any
/// other recovers. Panics with all that fail.
fn check_all_at_once(part: usize, running: bool, busy: bool) {
    let mut failed = Vec::new();
    for descriptor in playing_part(part, running) {
        for run in Run::each(descriptor, running, busy) {
            let message = failure(descriptor.id, || {
                if run.holds() || finite_only(descriptor) {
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
    for (input, _) in EXCEPTIONS {
        let (descriptor, input) = (input.descriptor(), *input);
        let id = descriptor.id;
        let needed = [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .any(|(running, busy)| {
                failure(id, || {
                    harness_on(descriptor, input, running, busy).check_extreme_recovery_on(input)
                })
                .is_some()
            });
        assert!(
            needed,
            "{id} `{}` passes the full check, so it needs no exception",
            input.name()
        );
    }
}

/// The last frame of output `out` of `harness`, past any start-up.
fn last(harness: Harness, out: kudelma_core::OutputKey) -> f32 {
    *harness.render().output(out).last().expect("the render has frames")
}

/// Multiply holds a product that overflows at the largest finite value,
/// keeping its sign (ADR-0037).
#[test]
fn multiply_holds_a_product_that_overflows() {
    let product = |b: f32| {
        Harness::new(&math::MUL)
            .frames(8)
            .input(input!(math::MUL, "a"), Signal::constant(f32::MAX))
            .input(input!(math::MUL, "b"), Signal::constant(b))
    };
    assert_eq!(last(product(f32::MAX), output!(math::MUL, "out")), f32::MAX);
    assert_eq!(last(product(-f32::MAX), output!(math::MUL, "out")), -f32::MAX);
    assert_eq!(last(product(0.0), output!(math::MUL, "out")), 0.0);
}

/// Depth and Offset holds a result that overflows at its widest depth, keeping its
/// sign, and a depth of 0 with an offset gives the offset, not NaN
/// (ADR-0037, ADR-0072).
#[test]
fn scale_holds_a_result_that_overflows() {
    let huge = |depth: f32, offset: f32| {
        Harness::new(&level::SCALE)
            .frames(8)
            .param(param!(level::SCALE, "depth"), depth)
            .param(param!(level::SCALE, "offset"), offset)
            .input(input!(level::SCALE, "in"), Signal::constant(f32::MAX))
    };
    assert_eq!(last(huge(10.0, 0.0), output!(level::SCALE, "out")), f32::MAX);
    assert_eq!(last(huge(-10.0, 0.0), output!(level::SCALE, "out")), -f32::MAX);
    assert_eq!(last(huge(0.0, 0.5), output!(level::SCALE, "out")), 0.5);
}

/// The overflow rule keeps the sign.
#[test]
fn a_held_overflow_keeps_its_sign() {
    let huge = Signal::constant;
    let mul = Harness::new(&math::MUL)
        .frames(8)
        .input(input!(math::MUL, "a"), huge(f32::MAX))
        .input(input!(math::MUL, "b"), huge(-f32::MAX));
    assert_eq!(last(mul, output!(math::MUL, "out")), -f32::MAX);
    let add = Harness::new(&math::ADD)
        .frames(8)
        .input(input!(math::ADD, "a"), huge(-f32::MAX))
        .input(input!(math::ADD, "b"), huge(-f32::MAX));
    assert_eq!(last(add, output!(math::ADD, "out")), -f32::MAX);
    let sub = Harness::new(&math::SUB)
        .frames(8)
        .input(input!(math::SUB, "a"), huge(f32::MAX))
        .input(input!(math::SUB, "b"), huge(-f32::MAX));
    assert_eq!(last(sub, output!(math::SUB, "out")), f32::MAX);
    let fade = Harness::new(&mix::CROSSFADE)
        .frames(8)
        .input(input!(mix::CROSSFADE, "a"), huge(-f32::MAX))
        .input(input!(mix::CROSSFADE, "b"), huge(-f32::MAX));
    assert_eq!(last(fade, output!(mix::CROSSFADE, "out")), -f32::MAX);
}

/// A muted Mixer input with its level turned up gives 0, not NaN: the level
/// overflows it first, and infinity times a mute of 0 is NaN.
#[test]
fn a_muted_mixer_input_stays_silent_at_a_huge_level() {
    let mixer = Harness::new(&mix::MIXER)
        .frames(8)
        .param(param!(mix::MIXER, "level1"), 2.0)
        .param(param!(mix::MIXER, "mute1"), 1.0)
        .input(input!(mix::MIXER, "in1"), Signal::constant(f32::MAX));
    assert_eq!(last(mixer, output!(mix::MIXER, "out")), 0.0);
}

/// Amplifier holds a huge input at its top gain, above 1, and its gain of 0
/// is silence.
#[test]
fn the_amplifier_holds_an_overflow() {
    let amp = |gain: f32| {
        Harness::new(&level::AMP)
            .frames(8)
            .param(param!(level::AMP, "gain"), gain)
            .input(input!(level::AMP, "in"), Signal::constant(f32::MAX))
    };
    assert_eq!(last(amp(2.0), output!(level::AMP, "out")), f32::MAX);
    assert_eq!(last(amp(0.0), output!(level::AMP, "out")), 0.0);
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
                .input(input!(math::MUL, "a"), infinity())
                .input(input!(math::MUL, "b"), Signal::constant(2.0)),
            output!(math::MUL, "out")
        ),
        f32::INFINITY
    );
    assert_eq!(
        last(
            Harness::new(&math::ADD)
                .frames(8)
                .input(input!(math::ADD, "a"), infinity()),
            output!(math::ADD, "out")
        ),
        f32::INFINITY
    );
    assert_eq!(
        last(
            Harness::new(&math::SUB)
                .frames(8)
                .input(input!(math::SUB, "a"), infinity()),
            output!(math::SUB, "out")
        ),
        f32::INFINITY
    );
    assert_eq!(
        last(
            Harness::new(&mix::MIXER)
                .frames(8)
                .input(input!(mix::MIXER, "in1"), infinity()),
            output!(mix::MIXER, "out")
        ),
        f32::INFINITY
    );
    assert_eq!(
        last(
            Harness::new(&level::SCALE)
                .frames(8)
                .input(input!(level::SCALE, "in"), infinity()),
            output!(level::SCALE, "out")
        ),
        f32::INFINITY,
        "Depth and Offset at depth 1"
    );
}

/// The proof behind Spring's all-input exception: at its shortest decay,
/// 0.1 s, Spring's tail dies within the check, so a huge value on every
/// input at once leaves it as a clean render does, on a stopped and on a
/// playing transport. If Spring ever held a value for good, this fails.
#[test]
fn spring_recovers_at_its_shortest_decay() {
    let reverb = &fx::reverb::REVERB;
    let decay = reverb.params[param_index!(fx::reverb::REVERB, "decay")].min;
    assert_eq!(decay, 0.1);
    for running in [false, true] {
        harness(reverb, running, false)
            .param(param!(fx::reverb::REVERB, "mode"), 4.0)
            .param(param!(fx::reverb::REVERB, "decay"), decay)
            .check_extreme_recovery_all();
    }
}

/// With Low cut at its top, 1 kHz, its tail dies within the check, so a
/// huge value on Drive's input leaves it as a clean render does, in every
/// mode, on busy and default inputs. This backs the Low cut reason of its
/// exception: if Drive held a value for good, this fails.
#[test]
fn drive_recovers_with_low_cut_at_its_top() {
    let drive = &distort::drive::DRIVE;
    let lowcut = drive.params[param_index!(distort::drive::DRIVE, "low_cut")].max;
    assert_eq!(lowcut, 1_000.0);
    for mode in 0..6 {
        for busy in [false, true] {
            harness(drive, true, busy)
                .param(param!(distort::drive::DRIVE, "mode"), mode as f32)
                .param(param!(distort::drive::DRIVE, "low_cut"), lowcut)
                .check_extreme_recovery_all();
        }
    }
}

/// The modules of [`NOTE_SOURCES_HOLD`], each with the inputs its entry
/// excuses.
fn held_note_sources() -> impl Iterator<Item = (&'static ModuleDescriptor, Option<bool>)> {
    NOTE_SOURCES_HOLD.iter().map(|(id, busy)| {
        let descriptor = ALL
            .iter()
            .find(|descriptor| descriptor.id == *id)
            .unwrap_or_else(|| panic!("{id} is not a module"));
        (*descriptor, *busy)
    })
}

/// Every run an entry of [`NOTE_SOURCES_HOLD`] excuses.
fn held_runs() -> impl Iterator<Item = Run> {
    held_note_sources().flat_map(|(descriptor, busy)| {
        RUNS.into_iter()
            .filter(move |(_, run_busy)| busy.is_none_or(|busy| busy == *run_busy))
            .flat_map(move |(running, run_busy)| Run::each(descriptor, running, run_busy))
    })
}

/// The runs of [`held_runs`] in part `part` ([`in_part`]) each fail the
/// bounded check with every input huge.
fn check_holds_needed(part: usize) {
    let mut unneeded = Vec::new();
    for run in in_part(held_runs(), part) {
        let id = run.descriptor.id;
        if failure(id, || run.harness().check_extreme_stays_bounded_all()).is_none() {
            let running = if run.running { "playing" } else { "stopped" };
            unneeded.push(format!("{id}, {}, {running}", run.what()));
        }
    }
    assert!(
        unneeded.is_empty(),
        "these runs return to a normal size with every input huge, so their entry is too wide:\n{}",
        unneeded.join("\n")
    );
}

in_parts!(
    /// Each note source in [`NOTE_SOURCES_HOLD`] still fails the bounded check
    /// with every input huge in every run its entry excuses, so the list cannot
    /// go stale or excuse more than it needs.
    every_note_source_hold_is_needed,
    check_holds_needed
);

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
    for (input, _) in FINITE_INPUTS {
        let (descriptor, input) = (input.descriptor(), *input);
        let id = &descriptor.id;
        assert!(
            NOTE_SOURCES_HOLD.iter().any(|(held, _)| held == id),
            "{id} is in FINITE_INPUTS but not NOTE_SOURCES_HOLD, so no check sees it recover"
        );
        for running in [false, true] {
            if failure(id, || {
                harness(descriptor, running, true).check_extreme_stays_bounded_on(input)
            })
            .is_none()
            {
                unneeded.push(format!("{id} `{}`, running {running}", input.name()));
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
fn note_source_render(run: &Run, huge: &[InputKey], (value, flipped): (f32, f32)) -> kudelma_test::Render {
    let huge_window = move |frame: usize| match frame {
        f if (EXTREME_START..EXTREME_FLIP).contains(&f) => Some(value),
        f if (EXTREME_FLIP..EXTREME_START + EXTREME_FRAMES).contains(&f) => Some(flipped),
        _ => None,
    };
    let voices = run
        .descriptor
        .param_keys()
        .find(|key| key.name() == "voices")
        .expect("a note source has a voice count");
    let harness = run
        .descriptor
        .input_keys()
        .fold(Harness::new(run.descriptor), |h, port| {
            let signal = if huge.contains(&port) {
                Signal::from_fn(move |f| huge_window(f).unwrap_or(busy(f)))
            } else {
                Signal::extreme_busy()
            };
            h.input(port, signal)
        })
        .frames(NOTE_PERIODS * BUSY_PERIOD)
        .transport(TransportSettings {
            running: run.running,
            ..TransportSettings::default()
        })
        .param(voices, 1.0);
    match run.option {
        // A run of the voice count is the same run at one voice.
        Some((key, _)) if key == voices => harness,
        None => harness,
        Some((key, value)) => harness.param(key, value),
    }
    .render()
}

/// Panics unless `run` of a note source, at one voice with huge values on
/// the inputs `huge`, plays its last period of busy notes as a clean render
/// does: the huge note is gone once clean notes have taken its voice.
fn note_source_recovers(run: &Run, huge: &[InputKey]) {
    let names: Vec<&str> = huge.iter().map(|key| key.name()).collect();
    let clean = note_source_render(run, &[], (0.0, 0.0));
    let from = (NOTE_PERIODS - 1) * BUSY_PERIOD;
    let mut touched = false;
    for pair in [(f32::MAX, f32::MAX), (-f32::MAX, -f32::MAX), (f32::MAX, -f32::MAX)] {
        let render = note_source_render(run, huge, pair);
        for output in run.descriptor.output_keys() {
            let (a, b) = (render.voice_output(output, 0, 0), clean.voice_output(output, 0, 0));
            let peak = b.iter().fold(1.0f32, |peak, v| peak.max(v.abs()));
            touched |= (0..from).any(|f| (a[f] - b[f]).abs() > peak * 1e-3);
            if let Some(frame) = (from..a.len()).find(|&f| (a[f] - b[f]).abs() > peak * 1e-3) {
                panic!(
                    "{}, {}: after {:e} then {:e} on {names:?}, output `{}` is {} at frame {frame}, but {} on a clean render",
                    run.descriptor.id,
                    run.what(),
                    pair.0,
                    pair.1,
                    output.name(),
                    a[frame],
                    b[frame]
                );
            }
        }
    }
    // The huge values changed the notes, so the match at the end is a recovery.
    assert!(
        touched,
        "{}, {}: huge values on {names:?} change nothing",
        run.descriptor.id,
        run.what()
    );
}

/// The inputs of `descriptor` listed in [`FINITE_INPUTS`].
fn listed_inputs(descriptor: &'static ModuleDescriptor) -> impl Iterator<Item = InputKey> {
    (FINITE_INPUTS.iter())
        .map(|(input, _)| *input)
        .filter(move |input| input.is_of(descriptor))
}

/// Every case of [`every_note_source_recovers_after_clean_notes`]: each held
/// note source in each run on busy inputs, with every input huge at once, and
/// with each of its [`listed_inputs`] alone.
fn recovery_cases() -> impl Iterator<Item = (Run, Vec<InputKey>)> {
    held_note_sources().flat_map(|(descriptor, _)| {
        [false, true]
            .into_iter()
            .flat_map(move |running| Run::each(descriptor, running, true))
            .flat_map(move |run| {
                std::iter::once(descriptor.input_keys().collect())
                    .chain(listed_inputs(descriptor).map(|input| vec![input]))
                    .map(move |huge| (run, huge))
            })
    })
}

in_parts!(
    /// Each note source the shared check lets off with finite outputs
    /// ([`NOTE_SOURCES_HOLD`], [`FINITE_INPUTS`]) still recovers: at one voice
    /// on busy inputs, once clean notes have followed the huge one, in every run
    /// of its choices, with every input huge at once and with each listed input
    /// alone. So the lists cannot hide a module that sticks. *Why split by case
    /// and not only by module:* Note Repeat alone took two thirds of the time.
    every_note_source_recovers_after_clean_notes,
    |part| {
        for (run, huge) in in_part(recovery_cases(), part) {
            note_source_recovers(&run, &huge);
        }
    }
);

/// The note source sweeps' parts together run every entry of
/// [`NOTE_SOURCES_HOLD`] in every run it is checked in, and every entry of
/// [`FINITE_INPUTS`] alone, each once.
#[test]
fn the_parts_hold_every_note_source_case() {
    let name = |run: &Run| format!("{}, {}, playing {}", run.descriptor.id, run.what(), run.running);
    assert_parts_hold_each_case_once(|| held_runs().map(|run| name(&run)));
    assert_parts_hold_each_case_once(|| {
        recovery_cases().map(|(run, huge)| {
            let huge: Vec<&str> = huge.iter().map(|key| key.name()).collect();
            format!("{}, {huge:?}", name(&run))
        })
    });
    for (id, busy) in NOTE_SOURCES_HOLD {
        let of = |run: &Run| run.descriptor.id == *id;
        let descriptor = held_note_sources().find(|(d, _)| d.id == *id).unwrap().0;
        let choices = settings(descriptor, |spec| spec.default).count();
        // Stopped and playing, on the inputs the entry names.
        let kinds = if busy.is_some() { 2 } else { 4 };
        assert_eq!(held_runs().filter(of).count(), kinds * choices, "{id}");
        // Stopped and playing, with every input huge and each listed one.
        let huge = 1 + listed_inputs(descriptor).count();
        let cases = recovery_cases().filter(|(run, _)| of(run)).count();
        assert_eq!(cases, 2 * choices * huge, "{id}");
    }
    for (input, _) in FINITE_INPUTS {
        assert!(
            recovery_cases().any(|(_, huge)| huge == [*input]),
            "{} `{}` is never checked alone",
            input.descriptor().id,
            input.name()
        );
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
    use kudelma_core::{input, output, param};
    use kudelma_modules::note::{HOLD, STRUM};
    let sources = [
        (
            &STRUM,
            param!(STRUM, "voices"),
            input!(STRUM, "pitch"),
            input!(STRUM, "gate"),
            output!(STRUM, "pitch"),
            output!(STRUM, "gate"),
        ),
        (
            &HOLD,
            param!(HOLD, "voices"),
            input!(HOLD, "pitch"),
            input!(HOLD, "gate"),
            output!(HOLD, "pitch"),
            output!(HOLD, "gate"),
        ),
    ];
    for (descriptor, voices, pitch_in, gate_in, pitch_out, gate_out) in sources {
        let id = descriptor.id;
        for huge in [f32::MAX, -f32::MAX] {
            let render = Harness::new(descriptor)
                .frames(800)
                .param(voices, 2.0)
                .input(
                    pitch_in,
                    Signal::from_fn(move |f| if (200..300).contains(&f) { huge } else { clean }),
                )
                .input(gate_in, Signal::from_fn(|f| if f % 200 < 100 { 1.0 } else { 0.0 }))
                .render();
            let pitch = render.voice_output(pitch_out, 1, 0);
            assert_eq!(pitch[250], huge, "{id}: the huge note is on voice 1");
            assert_eq!(pitch[650], clean, "{id}: voice 1, taken again, plays the clean note");
            assert_eq!(
                render.voice_output(gate_out, 1, 0)[650],
                1.0,
                "{id}: voice 1 plays at 650"
            );
        }
    }
}

/// Each [`FINITE_ONLY`] entry names a module with that one input, and the
/// module still fails to come back to a normal size within the window, so
/// the entry is needed.
#[test]
fn every_finite_only_entry_is_needed() {
    for &(input, _) in FINITE_ONLY {
        let descriptor = input.descriptor();
        let inputs: Vec<InputKey> = descriptor.input_keys().collect();
        assert_eq!(
            inputs,
            [input],
            "{}: an entry names a module with that one input",
            descriptor.id
        );
        let harness = harness(descriptor, false, false);
        assert!(
            failure(descriptor.id, || harness.check_extreme_stays_bounded_on(input)).is_some(),
            "{}: comes back within the window, so it needs no entry",
            descriptor.id
        );
    }
}

/// The Additive's all-input exception on busy inputs is for its Drift alone:
/// with Drift at 0 it comes back to the clean render after every input was
/// huge at once.
#[test]
fn the_additive_recovers_on_busy_inputs_with_no_drift() {
    harness(&osc::ADDITIVE, false, true)
        .param(param!(osc::ADDITIVE, "drift"), 0.0)
        .check_extreme_recovery_all();
}
