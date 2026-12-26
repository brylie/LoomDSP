//! Chord Sequencer (MT-SEQ-07): plays a row of chords from a lane of its own,
//! as notes on its own voices, and moves each note of a chord to a near note
//! of the next (`docs/design/p2-modules.md`, Chord Sequencer;
//! `docs/learn/chords-and-voicings.md`; ADR-0082).
//!
//! It is a note source, as Note input and Voice assigner are
//! (`docs/design/polyphony.md`, rules 18 to 28), so it runs as one instance
//! and gives its notes to its own voices through the shared allocator. Each
//! frame runs in this order:
//!
//! 1. The `level` of each voice, then the allocator's frame begins, so
//!    Quietest steals by this frame's levels.
//! 2. The step entry, from the shared step reader (`crate::steps`). An entered
//!    step picks its entry, the last chord or Rest at or before it, and
//!    resolves it with the scale of this frame (`kudelma_theory::chord`). With
//!    voice leading on, the lane is voiced again from its first chord up to
//!    the entry (`kudelma_theory::chord::lead`), so the voicing depends only
//!    on the lane, never on what played before.
//! 3. The events. A `gate` rise strikes the whole entry, and a fall releases
//!    every held pitch. With no edge, while `gate` is high, an entered step
//!    sends the difference against the held pitches: note-offs first, then
//!    note-ons, each from the highest pitch.
//! 4. The five outputs of each voice.
//!
//! A held pitch is its own note: its `NoteId` is the pitch's bits, so the
//! same pitch on the next chord is kept, and a stolen pitch stays silent until
//! the next rise.

use crate::pitch::{own_bits, own_scale_slot, scale_param};
use crate::steps::{Enter, Input, LaneEntry, Source, StepReader};
use crate::voice::{
    OLDEST, UNUSED_PITCH, VOICE_OUTPUTS, allocator_mode, assign_port, mode_param, stereo_mean, voices_param,
};
use kudelma_core::scale::{Scale, Tuning};
use kudelma_core::signal::GateReader;
use kudelma_core::{
    Channels, ChordEntry, ChordField, DataDefault, DataKind, DataSlotSpec, DisplayFormat, DisplayKind, DisplayRange,
    DisplaySpec, GridLane, GridSpec, LaneKind, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec,
    PatternSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget, data_index, input_index,
    output_index, param_index,
};
use kudelma_dsp::voice::{Allocator, MAX_VOICES, Note, NoteId};
use kudelma_theory::chord::lead::Leading;
use kudelma_theory::chord::{self, MAX_NOTES, Pitches, Voicing};
use rows::Rows;

/// The most steps a chord lane holds.
const MAX_STEPS: usize = 64;

/// A `Downmix` input of Chord.
const fn input(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    signal: SignalType,
    default: PortDefault,
    range: PortRange,
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default,
        range,
        channels: Channels::Downmix,
    }
}

/// A whole-number parameter of Chord.
const fn whole(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    min: f32,
    max: f32,
    default: f32,
) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min,
        max,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
}

/// The Chord Sequencer's outputs: Voice assigner's pitch, gate, and velocity, and its
/// pressure and timbre with words of their own, because Chord always sends 0
/// on both.
const CHORD_OUTPUTS: [PortSpec; 5] = [
    VOICE_OUTPUTS[0],
    VOICE_OUTPUTS[1],
    VOICE_OUTPUTS[2],
    assign_port(
        "pressure",
        "Pressure",
        "Always 0. Chord Sequencer does not send pressure.",
        SignalType::Modulation,
        0.0,
        PortRange::Span(0.0, 1.0),
    ),
    assign_port(
        "timbre",
        "Timbre",
        "Always 0. Chord Sequencer does not send timbre.",
        SignalType::Modulation,
        0.0,
        PortRange::Span(0.0, 1.0),
    ),
];

/// `core.seq.chords` (MT-SEQ-07): plays a row of chords from its own lane,
/// as notes on several voices, with voice leading.
pub static CHORD_SEQUENCER: ModuleDescriptor = ModuleDescriptor {
    id: "core.seq.chords",
    version: 1,
    name: "Chord Sequencer",
    category: "Sequencer",
    family: kudelma_core::Family::TimeAndRhythm,
    description: "Plays a row of chords from its own lane, as notes on several voices, and moves each note to a near note of the next chord.",
    inputs: &[
        input(
            "phase",
            "Phase",
            "One cycle plays Division steps, and with no cable Phase mode follows the bar.",
            SignalType::Phase,
            PortDefault::BarPhase,
            PortRange::Signal,
        ),
        input(
            "clock",
            "Clock",
            "Each rising edge moves one step, in Clock mode while the phase input has no cable.",
            SignalType::Gate,
            PortDefault::Value(0.0),
            PortRange::Signal,
        ),
        input(
            "reset",
            "Reset",
            "A rising edge goes back to the first step, and in Clock mode the lane then waits for the next clock. With no cable, the transport's return to bar 1 resets it.",
            SignalType::Gate,
            PortDefault::TransportReset,
            PortRange::Signal,
        ),
        input(
            "select",
            "Select",
            "0 to 1 picks a step from the first to the last, in Select mode while the phase input has no cable.",
            SignalType::Modulation,
            PortDefault::Value(0.0),
            PortRange::Span(0.0, 1.0),
        ),
        input(
            "gate",
            "Gate",
            "A rise strikes the chord of the step and a fall releases it, so send a new gate to strike it again, and with no cable it follows play.",
            SignalType::Gate,
            PortDefault::Playing,
            PortRange::Signal,
        ),
        input(
            "velocity",
            "Velocity",
            "The velocity of each new note, read when it starts.",
            SignalType::Modulation,
            PortDefault::Value(1.0),
            PortRange::Span(0.0, 1.0),
        ),
        assign_port(
            "level",
            "Level",
            "How loud each voice is, which Quietest mode uses to steal the quietest voice first.",
            SignalType::Modulation,
            0.0,
            PortRange::Signal,
        ),
    ],
    outputs: &CHORD_OUTPUTS,
    params: &[
        whole(
            "read",
            "Source",
            "Where the step comes from: the phase, each clock, or the Select input, with a phase cable overriding all three.",
            0.0,
            2.0,
            0.0,
        )
        .choices(&["Phase", "Clock", "Select"])
        .unplugged(
            "phase",
            &["", "steps on each clock", "plays the step the select input picks"],
            &["clock", "select"],
        ),
        whole("division", "Division", "Steps per phase cycle, used in Phase mode or with a phase cable.", 1.0, 64.0, 1.0),
        whole("steps", "Steps", "How many steps the lane plays.", 1.0, 64.0, 4.0),
        // An amount in octaves, not a count, so a knob with a unit, as the
        // oscillators' Octave is (module audit A-30).
        ParamSpec {
            unit: "oct",
            ..whole(
                "octave",
                "Octave",
                "Moves every chord up or down by this many octaves.",
                -4.0,
                4.0,
                0.0,
            )
        }
        .signed(),
        whole(
            "inversion",
            "Invert",
            "Moves the lowest notes up an octave, for every chord on Auto. With Voice leading on, only the first chord: the others follow it.",
            0.0,
            3.0,
            0.0,
        ),
        whole(
            "spread",
            "Spread",
            "How far the notes open up over the octaves, for steps with no spread of their own.",
            0.0,
            3.0,
            0.0,
        ),
        whole(
            "voice_leading",
            "Voice leading",
            "On: each chord after the first takes the inversion and octave that move its notes least from the chord before it in the lane.",
            0.0,
            1.0,
            1.0,
        )
        .choices(&["Off", "On"]),
        ParamSpec {
            description: "With fewer voices than notes, the oldest note is stolen first, often the 7th.",
            ..voices_param(8.0)
        },
        mode_param(OLDEST),
        scale_param("Patch: scale steps and scale chords follow the patch's scale; Own: this module's own scale."),
        whole(
            "root",
            "Scale root",
            "The note the own scale starts on, where Scale step 1 sits.",
            0.0,
            63.0,
            0.0,
        )
        .shown_when("scale", &[1]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(ChordPlayer::new())),
    // Counts are Numbers (module audit A-30), in the three columns of the
    // row above; Octave, an amount, is a knob. The chords grid is below.
    panel: Panel::new(18, 18, &[

            // A unit of room above it keeps the grid's focus ring off the
            // knob row (panel-widgets.md, Step grid, Size).
            Widget::grid(0, 0, "chords", &CHORDS_GRID),

            // The chord lists edit the grid's current cell, after it in Tab
            // order (p2-modules.md, The chord picker).
            Widget::chord_field(0, 6, "chords", ChordField::Root).wide(9),
            Widget::chord_field(9, 6, "chords", ChordField::Shape).wide(9),
            Widget::chord_field(0, 9, "chords", ChordField::Inversion).wide(15),
            Widget::light(15, 9, "gate"),
            Widget::select(0, 12, "read"),
            Widget::number(6, 12, "division").wide(4),
            Widget::number(10, 12, "steps").wide(4),
            Widget::number(14, 12, "voices").wide(4),
            Widget::number(0, 15, "octave").wide(4),
            Widget::number(4, 15, "inversion").wide(4),
            // Spread is in the inspector (p2-modules.md, Chord Sequencer).
            Widget::toggle(8, 15, "voice_leading").wide(4),
            Widget::select(12, 15, "mode"),
        ]),
    displays: &[
        DisplaySpec {
            name: "step",
            label: "Step",
            description: "The step it is on, counted from 1; 0 before the first.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: MAX_STEPS as f32,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        DisplaySpec {
            name: "gate",
            label: "Gate",
            description: "Lit while a note is held.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: GATE_EMPTY,
                max: 1.0,
                unit: "",
                format: DisplayFormat::Choices(&["Lane is empty", "Waiting for play", "Off", "On"]),
            },
            text: None,
        },
    ],
    data: &[
        DataSlotSpec {
            name: "chords",
            label: "Chords",
            description: "One chord or Rest per step, where a step with no entry goes on with the one before and a lane with no entry is silent.",
            kind: DataKind::Pattern(PatternSpec {
                lanes: &[LaneKind::Chords],
                steps: MAX_STEPS,
                attributes: false,
            }),
            saved: true,
            default: DataDefault::Empty,
            shown_when: None,
        },
        own_scale_slot(
            "The module's own scale, used when Scale is Own, with one cell per step of the tuning and every note on to start.",
        ),
    ],
    roles: &[],
};

/// The step grid of the `chords` slot: its one lane, as long as `steps`
/// says, 8 steps across, so the default 4 steps and the library item's 8
/// show whole on a tile as wide as the others, and the 64 steps the slot
/// holds scroll.
static CHORDS_GRID: GridSpec = GridSpec::new(&[GridLane::new("Chords").length("steps").playing("step")], 8).adding();

/// The `gate` display's value when the lane has no entry.
const GATE_EMPTY: f32 = -2.0;
/// The `gate` display's value while `gate` reads the play gate and the
/// transport is stopped.
const GATE_WAITING: f32 = -1.0;

/// The Chord Sequencer's state, all fixed-size (hard rule 1).
#[derive(Clone)]
struct ChordPlayer {
    /// Gives the notes to the voices.
    allocator: Allocator,
    /// Where the source is.
    reader: StepReader,
    /// The step the lane plays.
    lane: LaneEntry,
    /// The `gate` input, read with the gate thresholds (ADR-0068).
    gate: GateReader,
    /// The resolved entry of the step playing, which a `gate` rise strikes:
    /// empty for a Rest, for a lane with no entry, and before the first step.
    entry: Pitches,
    /// The pitches Chord sent a note-on for and no note-off since, stolen
    /// ones included.
    held: [Option<f32>; MAX_NOTES],
    /// `read`: where the step comes from while `phase` has no cable.
    read: Source,
    /// `division`: steps per phase cycle.
    division: u32,
    /// `steps`: how many steps the lane plays.
    steps: u32,
    /// `octave`: whole periods every chord moves.
    octave: i8,
    /// `inversion`: the module's inversion, for steps with none of their own.
    inversion: u8,
    /// `spread`: the module's spread, for steps with none of their own.
    spread: u8,
    /// `voice_leading`: true to voice each chord from the one before it.
    voice_leading: bool,
    /// `mode`: how notes steal voices (polyphony, rule 20).
    mode: usize,
    /// `scale`: true for the module's own scale, false for the patch's.
    own: bool,
    /// `root`: the class the own scale starts on.
    root: u8,
    /// The `gate` display's value.
    light: f32,
    /// The lane's voice-leading rows, kept between step entries.
    rows: Rows,
}

impl ChordPlayer {
    const PHASE_IN: usize = input_index!(CHORD_SEQUENCER, "phase");
    const CLOCK_IN: usize = input_index!(CHORD_SEQUENCER, "clock");
    const RESET_IN: usize = input_index!(CHORD_SEQUENCER, "reset");
    const SELECT_IN: usize = input_index!(CHORD_SEQUENCER, "select");
    const GATE_IN: usize = input_index!(CHORD_SEQUENCER, "gate");
    const VELOCITY_IN: usize = input_index!(CHORD_SEQUENCER, "velocity");
    const LEVEL_IN: usize = input_index!(CHORD_SEQUENCER, "level");
    const PITCH_OUT: usize = output_index!(CHORD_SEQUENCER, "pitch");
    const GATE_OUT: usize = output_index!(CHORD_SEQUENCER, "gate");
    const VELOCITY_OUT: usize = output_index!(CHORD_SEQUENCER, "velocity");
    const PRESSURE_OUT: usize = output_index!(CHORD_SEQUENCER, "pressure");
    const TIMBRE_OUT: usize = output_index!(CHORD_SEQUENCER, "timbre");
    const READ: usize = param_index!(CHORD_SEQUENCER, "read");
    const DIVISION: usize = param_index!(CHORD_SEQUENCER, "division");
    const STEPS: usize = param_index!(CHORD_SEQUENCER, "steps");
    const OCTAVE: usize = param_index!(CHORD_SEQUENCER, "octave");
    const INVERSION: usize = param_index!(CHORD_SEQUENCER, "inversion");
    const SPREAD: usize = param_index!(CHORD_SEQUENCER, "spread");
    const VOICE_LEADING: usize = param_index!(CHORD_SEQUENCER, "voice_leading");
    const MODE: usize = param_index!(CHORD_SEQUENCER, "mode");
    const SCALE: usize = param_index!(CHORD_SEQUENCER, "scale");
    const ROOT: usize = param_index!(CHORD_SEQUENCER, "root");
    const CHORDS_DATA: usize = data_index!(CHORD_SEQUENCER, "chords");
    const SCALE_DATA: usize = data_index!(CHORD_SEQUENCER, "scale");
    /// What a non-finite `select` or `velocity` reads: the port default
    /// (ADR-0043), never a literal.
    const SELECT_DEFAULT: f32 = Self::port_default(Self::SELECT_IN);
    const VELOCITY_DEFAULT: f32 = Self::port_default(Self::VELOCITY_IN);

    /// A Chord before its first frame, with every parameter at its default.
    fn new() -> Self {
        let at = |index: usize| Self::whole(index, CHORD_SEQUENCER.params[index].default);
        Self {
            allocator: Allocator::default(),
            reader: StepReader::new(),
            lane: LaneEntry::new(Enter::OnCount),
            gate: GateReader::new(),
            rows: Rows::new(),
            entry: Pitches::default(),
            held: [None; MAX_NOTES],
            read: Source::from_value(CHORD_SEQUENCER.params[Self::READ].default),
            division: at(Self::DIVISION) as u32,
            steps: at(Self::STEPS) as u32,
            octave: at(Self::OCTAVE) as i8,
            inversion: at(Self::INVERSION) as u8,
            spread: at(Self::SPREAD) as u8,
            voice_leading: at(Self::VOICE_LEADING) == 1,
            mode: at(Self::MODE) as usize,
            own: at(Self::SCALE) == 1,
            root: at(Self::ROOT) as u8,
            light: 0.0,
        }
    }

    /// An input's fixed-value default.
    #[expect(
        clippy::panic,
        reason = "every caller is a constant, so a default that is not a fixed value stops the build"
    )]
    const fn port_default(port: usize) -> f32 {
        match CHORD_SEQUENCER.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("this input has a fixed-value default"),
        }
    }

    /// Parameter `index`'s `value` as a whole number in its range. NaN reads
    /// the parameter's default.
    fn whole(index: usize, value: f32) -> i32 {
        let spec = &CHORD_SEQUENCER.params[index];
        let value = if value.is_nan() { spec.default } else { value };
        value.round().clamp(spec.min, spec.max) as i32
    }

    /// The pitches of `entry`: none for a Rest or no entry.
    fn resolve(entry: Option<ChordEntry>, voicing: Voicing, tuning: &Tuning, scale: Scale) -> Pitches {
        let Some(chord) = entry.and_then(ChordEntry::chord) else {
            return Pitches::default();
        };
        let (Some(root), Some(shape)) = (chord.root.theory(), chord.shape.theory()) else {
            return Pitches::default();
        };
        let voicing = Voicing {
            inversion: chord.inversion.unwrap_or(voicing.inversion),
            spread: chord.octave_spread.unwrap_or(voicing.spread),
            ..voicing
        };
        chord::resolve(root, shape, voicing, tuning, scale)
    }

    /// The pitches step `step` plays with voice leading, as
    /// [`Self::led_from_anchor`] gives them, from the rows kept in `rows`:
    /// only the steps no entry has voiced yet are voiced (p2-modules.md,
    /// Chord Sequencer, Voice leading, the cost). Never allocates.
    fn resolve_led(
        rows: &mut Rows,
        pattern: &kudelma_core::Pattern,
        step: usize,
        steps: usize,
        voicing: Voicing,
        tuning: &Tuning,
        scale: Scale,
    ) -> Pitches {
        let steps = steps.clamp(1, MAX_STEPS);
        let step = step.min(steps - 1);
        let Some(own) = Self::own_step(pattern, step, steps) else {
            return Pitches::default();
        };
        let entry = pattern.chord(0, own);
        let Some(chord) = entry.and_then(ChordEntry::chord) else {
            // A Rest plays nothing.
            return Pitches::default();
        };
        let (Some(root), Some(shape)) = (chord.root.theory(), chord.shape.theory()) else {
            // A chord the row passes over plays the chord before it: rare,
            // so it is voiced from the anchor.
            return Self::led_from_anchor(pattern, step, steps, voicing, tuning, scale);
        };
        let voicing_here = Voicing {
            spread: chord.octave_spread.unwrap_or(voicing.spread),
            ..voicing
        };
        let mut row = rows.before(pattern, own, voicing, tuning, scale);
        row.next(root, shape, voicing_here, chord.inversion, tuning, scale)
    }

    /// The step whose own entry plays at `step`: the step itself, or the last
    /// entry at or before it, wrapping round the lane.
    fn own_step(pattern: &kudelma_core::Pattern, step: usize, steps: usize) -> Option<usize> {
        (0..steps)
            .map(|back| (step + steps - back) % steps)
            .find(|&at| pattern.chord(0, at).is_some_and(|entry| !entry.is_unknown()))
    }

    /// The pitches step `step` plays with voice leading: its entry, voiced
    /// from the lane's first chord up through every chord before it, in lane
    /// order (p2-modules.md, Chord Sequencer, Voice leading). Rests, empty
    /// steps, and chords this build does not know are passed over. Searches
    /// at most the lane's 64 steps, with no allocation. [`Self::resolve_led`]
    /// gives the same pitches from the kept rows.
    fn led_from_anchor(
        pattern: &kudelma_core::Pattern,
        step: usize,
        steps: usize,
        voicing: Voicing,
        tuning: &Tuning,
        scale: Scale,
    ) -> Pitches {
        let steps = steps.clamp(1, MAX_STEPS);
        let step = step.min(steps - 1);
        let Some(own) = Self::own_step(pattern, step, steps) else {
            return Pitches::default();
        };
        let mut row = Leading::new();
        let mut pitches = Pitches::default();
        for at in 0..=own {
            let Some(chord) = pattern
                .chord(0, at)
                .filter(|entry| !entry.is_unknown())
                .and_then(ChordEntry::chord)
            else {
                continue;
            };
            let (Some(root), Some(shape)) = (chord.root.theory(), chord.shape.theory()) else {
                continue;
            };
            let voicing = Voicing {
                spread: chord.octave_spread.unwrap_or(voicing.spread),
                ..voicing
            };
            pitches = row.next(root, shape, voicing, chord.inversion, tuning, scale);
        }
        // A Rest plays nothing.
        if pattern.chord(0, own).is_some_and(|entry| entry.chord().is_none()) {
            return Pitches::default();
        }
        pitches
    }

    /// The held pitches, from the highest.
    fn held_from_highest(&self) -> ([f32; MAX_NOTES], usize) {
        let mut pitches = [0.0; MAX_NOTES];
        let mut len = 0;
        for pitch in self.held.iter().flatten() {
            pitches[len] = *pitch;
            len += 1;
        }
        pitches[..len].sort_unstable_by(|a, b| b.total_cmp(a));
        (pitches, len)
    }

    /// The note ID of `pitch`: its bits, the key the merge uses too.
    fn id(pitch: f32) -> NoteId {
        NoteId(u64::from(pitch.to_bits()))
    }

    /// Sends a note-off for every held pitch that `keep` leaves out, from the
    /// highest. A note-off for a stolen pitch matches no voice and changes
    /// nothing.
    fn release(&mut self, keep: &Pitches) {
        let (pitches, len) = self.held_from_highest();
        for &pitch in &pitches[..len] {
            if !keep.contains(pitch) {
                self.allocator.note_off(Self::id(pitch));
                if let Some(slot) = self
                    .held
                    .iter_mut()
                    .find(|held| held.is_some_and(|h| h.to_bits() == pitch.to_bits()))
                {
                    *slot = None;
                }
            }
        }
    }

    /// Sends a note-on for every pitch of the entry that is not held, from
    /// the highest, at `velocity`.
    fn strike(&mut self, velocity: f32) {
        let entry = self.entry;
        for &pitch in entry.as_slice() {
            if self.held.iter().flatten().any(|held| held.to_bits() == pitch.to_bits()) {
                continue;
            }
            self.allocator.note_on(Note {
                id: Self::id(pitch),
                pitch,
                velocity,
                pressure: 0.0,
                timbre: 0.0,
            });
            if let Some(slot) = self.held.iter_mut().find(|held| held.is_none()) {
                *slot = Some(pitch);
            }
        }
    }
}

impl Module for ChordPlayer {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // Capped so a broken width rule loses a voice instead of panicking.
        let capacity = io.output_width(Self::PITCH_OUT).voices.clamp(1, MAX_VOICES);
        let tuning = *ctx.tuning();
        let count = tuning.count();
        let transport = *ctx.transport();
        let pattern = io.pattern(Self::CHORDS_DATA);
        let own_bits = self.own.then(|| own_bits(io, Self::SCALE_DATA));
        let level_patched = !io.uses_default(Self::LEVEL_IN);
        let cabled = !io.uses_default(Self::PHASE_IN);
        let [
            read,
            division,
            steps,
            octave,
            inversion,
            spread,
            voice_leading,
            mode,
            root,
        ] = [
            Self::READ,
            Self::DIVISION,
            Self::STEPS,
            Self::OCTAVE,
            Self::INVERSION,
            Self::SPREAD,
            Self::VOICE_LEADING,
            Self::MODE,
            Self::ROOT,
        ]
        .map(|index| io.param(index));
        let mut steps_now = self.steps;
        for i in 0..io.frames() {
            let at = |param: kudelma_core::Param<'_>, index: usize, base: i32| {
                param.map_or(i, base, |value| Self::whole(index, value))
            };
            let mode = at(mode, Self::MODE, self.mode as i32) as usize;
            self.allocator.configure(capacity, allocator_mode(mode), 1);
            let mut levels = [0.0; MAX_VOICES];
            for (voice, level) in levels[..capacity].iter_mut().enumerate() {
                *level = stereo_mean(io, Self::LEVEL_IN, voice, i);
            }
            self.allocator.begin_frame(level_patched.then_some(&levels[..capacity]));

            // The step entry.
            steps_now = at(steps, Self::STEPS, self.steps as i32) as u32;
            let select = io.input(Self::SELECT_IN)[i];
            let frame = self.reader.frame(Input {
                source: read.map_or(i, self.read, Source::from_value),
                cabled,
                phase: io.input(Self::PHASE_IN)[i],
                bars: transport.position_at(i) / transport.quarters_per_bar(),
                jumped: i == 0 && transport.jumped(),
                clock: io.input(Self::CLOCK_IN)[i],
                reset: io.input(Self::RESET_IN)[i],
                select: if select.is_finite() {
                    select
                } else {
                    Self::SELECT_DEFAULT
                },
            });
            let division = at(division, Self::DIVISION, self.division as i32) as u32;
            let mut changed = false;
            if let Some(step) = self.lane.frame(&frame, steps_now, division) {
                let scale = match own_bits {
                    Some(bits) => Scale::new(at(root, Self::ROOT, i32::from(self.root)) as u8, bits).fit(count),
                    None => ctx.scale_at(i).scale.fit(count),
                };
                let voicing = Voicing {
                    octave: at(octave, Self::OCTAVE, i32::from(self.octave)) as i8,
                    inversion: at(inversion, Self::INVERSION, i32::from(self.inversion)) as u8,
                    spread: at(spread, Self::SPREAD, i32::from(self.spread)) as u8,
                    ..Voicing::default()
                };
                let leading = at(voice_leading, Self::VOICE_LEADING, i32::from(self.voice_leading)) == 1;
                self.entry = if leading {
                    Self::resolve_led(
                        &mut self.rows,
                        pattern,
                        step as usize,
                        steps_now as usize,
                        voicing,
                        &tuning,
                        scale,
                    )
                } else {
                    Self::resolve(
                        pattern.chord_entry_at(0, step as usize, steps_now as usize),
                        voicing,
                        &tuning,
                        scale,
                    )
                };
                changed = true;
            } else if self.lane.step().is_none() && !self.entry.as_slice().is_empty() {
                // A reset in Clock mode: the lane waits for its next clock,
                // with no chord.
                self.entry = Pitches::default();
                changed = true;
            }

            // The events.
            let was_high = self.gate.is_high();
            let high = self.gate.read(io.input(Self::GATE_IN)[i]);
            let velocity = io.input(Self::VELOCITY_IN)[i];
            let velocity = if velocity.is_finite() {
                velocity.clamp(0.0, 1.0)
            } else {
                Self::VELOCITY_DEFAULT
            };
            if high && !was_high {
                // A rise strikes the whole entry, stolen pitches included.
                self.release(&Pitches::default());
                self.strike(velocity);
            } else if !high && was_high {
                self.release(&Pitches::default());
            } else if high && changed {
                let entry = self.entry;
                self.release(&entry);
                self.strike(velocity);
            }

            // The outputs.
            for (voice, state) in self.allocator.voices().iter().enumerate() {
                let note = state.note;
                io.voice_output(Self::PITCH_OUT, voice, 0)[i] = note.map_or(UNUSED_PITCH, |note| note.pitch);
                io.voice_output(Self::GATE_OUT, voice, 0)[i] = if state.gate { 1.0 } else { 0.0 };
                io.voice_output(Self::VELOCITY_OUT, voice, 0)[i] = note.map_or(0.0, |note| note.velocity);
                io.voice_output(Self::PRESSURE_OUT, voice, 0)[i] = 0.0;
                io.voice_output(Self::TIMBRE_OUT, voice, 0)[i] = 0.0;
            }
        }
        // The light: the lane being empty wins, then waiting for play.
        self.light = if pattern.chord_entry_at(0, 0, steps_now as usize).is_none() {
            GATE_EMPTY
        } else if io.uses_default(Self::GATE_IN) && !transport.playing() {
            GATE_WAITING
        } else if self.allocator.voices().iter().any(|voice| voice.gate) {
            1.0
        } else {
            0.0
        };
    }

    fn set_param(&mut self, index: usize, value: f32) {
        let whole = Self::whole(index.min(CHORD_SEQUENCER.params.len() - 1), value);
        match index {
            Self::READ => self.read = Source::from_value(value),
            Self::DIVISION => self.division = whole as u32,
            Self::STEPS => self.steps = whole as u32,
            Self::OCTAVE => self.octave = whole as i8,
            Self::INVERSION => self.inversion = whole as u8,
            Self::SPREAD => self.spread = whole as u8,
            Self::VOICE_LEADING => self.voice_leading = whole == 1,
            Self::MODE => self.mode = whole as usize,
            Self::SCALE => self.own = whole == 1,
            Self::ROOT => self.root = whole as u8,
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.allocator.reset();
        self.reader.reset();
        self.lane.reset();
        self.gate.reset();
        self.entry = Pitches::default();
        self.held = [None; MAX_NOTES];
        self.light = 0.0;
        self.rows = Rows::new();
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.lane.step().map_or(0.0, |step| (step + 1) as f32);
        values[1] = self.light;
    }
}

mod rows;

#[cfg(test)]
mod tests;
