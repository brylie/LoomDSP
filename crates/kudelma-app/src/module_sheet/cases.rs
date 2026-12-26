//! A module's own cells on its sheet: named sets of values that the
//! generic cells cannot reach, because they set every control at once or
//! one mode at a time (visual-system.md, One module at a time, rule 15).
//! Each case can also set the tempo, put an LFO on one parameter, and put
//! the keys or the pointer on one face handle. A case of an audio output can
//! play a sine into it, since its driven cell plays silence.
//!
//! They live here, with the sheet, and not in the module's descriptor:
//! they are pictures for people to check, not part of the module.

/// One value a case sets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Set {
    /// A number, in the parameter's own unit.
    Number(f32),
    /// A choice, by its name, so a renumbered choice cannot move a case.
    Choice(&'static str),
}

/// Another module in a case's patch, out of the picture, for a module whose
/// look depends on others, such as a Send and its Receives (routing.md,
/// Send and receive).
#[derive(Debug, Clone, Copy)]
pub(super) struct Companion {
    /// What it is, at its defaults.
    pub(super) module: &'static ModuleDescriptor,
    /// True to give it the lowest id, 0, before the pictured module's: the
    /// Send that keeps a name two Sends share.
    pub(super) first: bool,
}

/// One named cell.
#[derive(Debug, Clone, Copy)]
pub(super) struct Case {
    /// Its label on the sheet.
    pub(super) label: &'static str,
    /// The values it sets, by parameter name. The rest stay at default.
    pub(super) values: &'static [(&'static str, Set)],
    /// The tempo in BPM, set on the patch's Transport; `None` keeps it.
    pub(super) tempo: Option<f32>,
    /// A parameter an LFO moves, as on the Modulated cell. The cell is
    /// played as that cell is, so the moving parts show.
    pub(super) assigned: Option<&'static str>,
    /// The face handle with the keys, named by a parameter it moves.
    pub(super) focus: Option<&'static str>,
    /// The panel control with the keys, named by its parameter.
    pub(super) control: Option<&'static str>,
    /// True to open the list of the control with the keys, as after Enter.
    pub(super) open: bool,
    /// The parameter armed for MIDI learn, with learn mode on.
    pub(super) armed: Option<&'static str>,
    /// The face handle under the pointer, named the same way, with its
    /// hover text.
    pub(super) hover: Option<&'static str>,
    /// An input held at a value by a Constant, so a readout shows it.
    pub(super) held: Option<(&'static str, f32)>,
    /// An input that a sine plays into, with its peak on the left and the
    /// right side. The case is played for the whole run.
    pub(super) playing: Option<(&'static str, [f32; 2])>,
    /// An input an LFO is cabled into. The cell is played, so the input
    /// moves away from where it began.
    pub(super) swept: Option<&'static str>,
    /// The cell's zoom; `None` keeps the sheet's default for a case.
    pub(super) zoom: Option<f32>,
    /// Other modules in the patch, drawn in no cell.
    pub(super) companions: &'static [Companion],
    /// True to play the case as the Driven cell is played, with its
    /// sources cabled in, so a moving picture shows.
    pub(super) driven: bool,
    /// This many voices for a module that shows each one: the case has a
    /// source of so many gates, some held, some let go, and some not
    /// started yet, and is played.
    pub(super) voices: Option<f32>,
    /// How many seconds it plays, for a picture that takes longer to build
    /// than the sheet's own run; `None` keeps that run.
    pub(super) seconds: Option<f32>,
    /// True to play the case with only what it holds cabled in, so a live
    /// picture of one held value shows.
    pub(super) played: bool,
    /// True to put a Scale and Tuning module playing C major in the
    /// patch, and play the cell close up, for a module that follows the
    /// patch scale.
    pub(super) in_major: bool,
    /// For a driven case, the level its sound comes in at, in dB of full
    /// scale, through an Amplifier between the source and the module.
    /// `None` for full scale.
    pub(super) level_db: Option<f32>,
    /// A Chord of this shape, its gate held high, cabled into the module's
    /// pitch and gate.
    pub(super) chord: Option<&'static str>,
}

impl Case {
    /// A case with these values and nothing else.
    const fn of(label: &'static str, values: &'static [(&'static str, Set)]) -> Self {
        Self {
            label,
            values,
            tempo: None,
            assigned: None,
            focus: None,
            control: None,
            open: false,
            armed: None,
            hover: None,
            held: None,
            playing: None,
            swept: None,
            zoom: None,
            companions: &[],
            driven: false,
            voices: None,
            seconds: None,
            played: false,
            in_major: false,
            level_db: None,
            chord: None,
        }
    }

    /// The case with a held Chord of `shape` cabled into it.
    const fn chorded(mut self, shape: &'static str) -> Self {
        self.chord = Some(shape);
        self
    }

    /// The case with these other modules in its patch.
    const fn with(mut self, companions: &'static [Companion]) -> Self {
        self.companions = companions;
        self
    }

    /// The case played as the Driven cell is, its sources cabled in.
    const fn driven(mut self) -> Self {
        self.driven = true;
        self
    }

    /// The case played as the Driven cell is, for `seconds`.
    const fn driven_for(mut self, seconds: f32) -> Self {
        self.seconds = Some(seconds);
        self.driven()
    }

    /// The case played with only what it holds cabled in.
    const fn played(mut self) -> Self {
        self.played = true;
        self
    }

    /// The case driven by its sound at `db` of full scale, so a face shows
    /// a part of its range in use.
    const fn driven_at(mut self, db: f32) -> Self {
        self.driven = true;
        self.level_db = Some(db);
        self
    }

    /// The case played in C major, from a Scale and Tuning module.
    const fn in_major(mut self) -> Self {
        self.in_major = true;
        self
    }

    /// The case with this many voices, played.
    const fn of_voices(mut self, voices: f32) -> Self {
        self.voices = Some(voices);
        self
    }

    /// The case with `input` held at `value`.
    const fn holding(mut self, input: &'static str, value: f32) -> Self {
        self.held = Some((input, value));
        self
    }

    /// The case with a sine of these peaks, left and right, playing into
    /// `input`.
    const fn playing(mut self, input: &'static str, peaks: [f32; 2]) -> Self {
        self.playing = Some((input, peaks));
        self
    }

    /// The case with an LFO cabled into `input`, played.
    const fn swept(mut self, input: &'static str) -> Self {
        self.swept = Some(input);
        self
    }

    /// The case drawn at this zoom.
    const fn zoomed(mut self, zoom: f32) -> Self {
        self.zoom = Some(zoom);
        self
    }

    /// The case at this tempo.
    const fn at(mut self, tempo: f32) -> Self {
        self.tempo = Some(tempo);
        self
    }

    /// The case with an LFO on `param`, played so its band shows.
    const fn assigned(mut self, param: &'static str) -> Self {
        self.assigned = Some(param);
        self
    }

    /// The case with the pointer on the handle that moves `param`.
    const fn hovered(mut self, param: &'static str) -> Self {
        self.hover = Some(param);
        self
    }

    /// The case with the keys on the handle that moves `param`.
    const fn focused(mut self, param: &'static str) -> Self {
        self.focus = Some(param);
        self
    }

    /// The case with the keys on the panel control of `param`.
    const fn control(mut self, param: &'static str) -> Self {
        self.control = Some(param);
        self
    }

    /// The case with the keys on the select list of `param`, and its list
    /// open.
    const fn opened(mut self, param: &'static str) -> Self {
        self.control = Some(param);
        self.open = true;
        self
    }

    /// The case with learn mode on and `param` armed.
    const fn armed(mut self, param: &'static str) -> Self {
        self.armed = Some(param);
        self
    }
}

mod read_outs;

use Set::{Choice, Number};
use kudelma_canvas::READABLE_ZOOM;
use kudelma_core::ModuleDescriptor;
use kudelma_modules::{
    acoustic, chaos, clock, display, distort, dynamics, env, eq, filter, fx, gate, io, level, lfo, logic, math, mix,
    note, osc, phase, pitch, rand, route, seq, time, transport, voice,
};
use read_outs::{RESONANT_BODY, STUTTER};

/// The Delay's cases: the taps face's combinations (module-faces.md, The
/// taps face, Acceptance criteria).
const DELAY: &[Case] = &[
    Case::of(
        "Tape, feedback 50%",
        &[("mode", Choice("Tape")), ("feedback", Number(0.5))],
    ),
    Case::of(
        "4 taps, feedback 25%",
        &[("taps", Number(4.0)), ("feedback", Number(0.25))],
    ),
    Case::of(
        "Notes, 2 bars dotted at 30 BPM: held at 16.0 s, the band from an LFO on Note",
        &[("time_mode", Choice("Notes")), ("note", Choice("2 bars dotted"))],
    )
    .at(30.0)
    .assigned("note"),
    Case::of(
        "Notes, 4 bars at 60 BPM: 16.0 s, past the end of the axis",
        &[("time_mode", Choice("Notes")), ("note", Choice("4 bars"))],
    )
    .at(60.0),
    Case::of(
        "1 ms, feedback 99%",
        &[("time", Number(0.001)), ("feedback", Number(0.99))],
    ),
    Case::of(
        "Reverse, feedback 50%",
        &[("mode", Choice("Reverse")), ("feedback", Number(0.5))],
    ),
    Case::of(
        "Reverse, the hollow mark hovered",
        &[("mode", Choice("Reverse")), ("feedback", Number(0.5))],
    )
    .hovered("feedback"),
    Case::of(
        "Shimmer, the hollow mark focused",
        &[("mode", Choice("Shimmer")), ("feedback", Number(0.5))],
    )
    .focused("feedback"),
    Case::of("Ping-pong Off", &[("spread", Number(0.0))]),
    Case::of("60 BPM", &[]).at(60.0),
    Case::of("180 BPM", &[]).at(180.0),
    Case::of(
        "Diffuse, 4 taps, 10 ms: held at the floor",
        &[
            ("mode", Choice("Diffuse")),
            ("taps", Number(4.0)),
            ("time", Number(0.010)),
        ],
    ),
];

/// Note Repeat's cases: copies that climb and fade in C major, a bounce, a
/// roll, and a note length.
const NOTE_REPEAT: &[Case] = &[
    Case::of(
        "8 repeats, 2 steps up in C major",
        &[("repeats", Number(8.0)), ("scale_steps", Number(2.0))],
    )
    .in_major(),
    Case::of(
        "Bounce, 10 repeats, an LFO on Time",
        &[("pattern", Choice("Bounce")), ("repeats", Number(10.0))],
    )
    .assigned("time"),
    Case::of(
        "Roll, 1/16, 1 step down",
        &[
            ("pattern", Choice("Roll")),
            ("time_mode", Choice("Notes")),
            ("note", Choice("1/16")),
            ("scale_steps", Number(-1.0)),
        ],
    ),
];

/// Note Variation's cases: every control in use, and an LFO on Delay.
const NOTE_VARIATION: &[Case] = &[
    Case::of(
        "60%, 100 ms, 80% softer, 3 steps, Seed 3",
        &[
            ("chance", Number(0.6)),
            ("delay", Number(0.1)),
            ("velocity", Number(0.8)),
            ("scale_steps", Number(3.0)),
            ("seed", Number(3.0)),
        ],
    )
    .in_major(),
    Case::of(
        "100 ms, 4 steps, an LFO on Delay",
        &[("delay", Number(0.1)), ("scale_steps", Number(4.0))],
    )
    .assigned("delay"),
];

/// The Arpeggiator's cases: each way its page can be crowded, a page that
/// plays, and an LFO on Gate length.
const ARPEGGIATOR: &[Case] = &[
    Case::of(
        "Up and down, 4 octaves",
        &[("pattern", Choice("Up and down")), ("octaves", Number(4.0))],
    ),
    Case::of(
        "Random, 2 octaves, playing",
        &[("pattern", Choice("Random")), ("octaves", Number(2.0))],
    )
    .driven(),
    Case::of("Gate length 100%", &[("gate_length", Number(1.0))]),
    Case::of("Down, an LFO on Gate length", &[("pattern", Choice("Down"))]).assigned("gate_length"),
];

/// The Simple Delay's cases: the ends of its time and the middle, a note at
/// the tempo, a note held at 2 s, and the longest words.
const DELAY_LINE: &[Case] = &[
    Case::of("Time 1.0 ms", &[("time", Number(0.001))]),
    Case::of("Time 200 ms", &[("time", Number(0.2))]),
    Case::of("Time 2.0 s", &[("time", Number(2.0))]),
    Case::of("Notes, 1/8 dotted", &[("time_mode", Choice("Notes"))]),
    Case::of(
        "Notes, 1/16 triplet at High quality",
        &[
            ("time_mode", Choice("Notes")),
            ("note", Choice("1/16 triplet")),
            ("quality", Choice("High")),
        ],
    ),
    Case::of(
        "Notes, 4 bars triplet at 40 BPM: held at 2.0 s",
        &[("time_mode", Choice("Notes")), ("note", Choice("4 bars triplet"))],
    )
    .at(40.0),
];

/// The Diffuser's cases: its feedback near both ends, at half each way, and
/// at 0, so a look review sees each stem read at a half-height axis, its
/// small tail stems, and its first stem, `-feedback`, against the axis; and
/// both ends of the feedback.
const ALL_PASS: &[Case] = &[
    Case::of("Feedback 0.9", &[("feedback", Number(0.9))]),
    Case::of("Feedback 0.5", &[("feedback", Number(0.5))]),
    Case::of("Feedback 0", &[("feedback", Number(0.0))]),
    Case::of("Feedback -0.5", &[("feedback", Number(-0.5))]),
    Case::of("Feedback -0.9", &[("feedback", Number(-0.9))]),
    Case::of("Feedback -0.95", &[("feedback", Number(-0.95))]),
    Case::of("Feedback 0.95", &[("feedback", Number(0.95))]),
];

/// Formant's case: the peaks with no gain, whose ticks still show where they
/// will rise (module-faces.md, The curve's points).
const FORMANT: &[Case] = &[Case::of(
    "Peaks 3, Depth 0 dB",
    &[("peaks", Number(3.0)), ("depth", Number(0.0))],
)];

/// The Constant's cases: a level at the widest text its box holds.
const CONSTANT: &[Case] = &[Case::of(
    "-60 dB",
    &[("unit", Choice("Decibels")), ("level", Number(-60.0))],
)];
/// The Filter Bank's cases: narrow bands with room between them, narrow
/// bands so close that they fill the face, and a harmonic bank whose top
/// bands are silent (filters.md, rules 37 and 40).
const BANK: &[Case] = &[
    Case::of("Resonance 80%", &[("resonance", Number(0.8))]),
    Case::of(
        "Close and narrow: 16 bands, 0.05 oct",
        &[
            ("bands", Number(16.0)),
            ("spacing", Number(0.05)),
            ("resonance", Number(1.0)),
        ],
    ),
    Case::of(
        "So close that Spacing is lifted: 4 bands, 0.05 oct",
        &[
            ("bands", Number(4.0)),
            ("spacing", Number(0.05)),
            ("resonance", Number(1.0)),
        ],
    ),
    Case::of(
        "Harmonic, 3 kHz, 16 bands, 7 sound",
        &[
            ("tuning", Choice("Harmonic")),
            ("frequency", Number(3_000.0)),
            ("bands", Number(16.0)),
            ("resonance", Number(0.8)),
        ],
    ),
];

/// The Comb Filter's cases: teeth so close that the face fills them, the
/// same with damping, and the peaks an octave down that a negative Feedback
/// gives (module-faces.md, A curve with many teeth; filters.md, rule 20).
const COMB: &[Case] = &[
    Case::of("Crowded: 20 Hz", &[("frequency", Number(20.0))]),
    Case::of(
        "Crowded and damped: 60 Hz, Damping 50%",
        &[("frequency", Number(60.0)), ("damping", Number(0.5))],
    ),
    Case::of("Feedback -90%", &[("feedback", Number(-0.9))]),
    Case::of(
        "Notches, 1 kHz, Depth 50%",
        &[
            ("form", Choice("Notches")),
            ("frequency", Number(1_000.0)),
            ("depth", Number(0.5)),
        ],
    ),
];

/// Phase Ratio's cases: a ratio with one turn, with two, and one whose
/// factors are shared.
const PHASE_SCALE: &[Case] = &[
    Case::of("Times 1", &[("multiply", Number(1.0)), ("divide", Number(1.0))]).driven(),
    Case::of("3 over 2", &[("multiply", Number(3.0)), ("divide", Number(2.0))]).driven(),
    Case::of("3 over 1", &[("multiply", Number(3.0)), ("divide", Number(1.0))]).driven(),
    Case::of("4 over 2", &[("multiply", Number(4.0)), ("divide", Number(2.0))]).driven(),
    Case::of("16 over 15", &[("multiply", Number(16.0)), ("divide", Number(15.0))]).driven(),
    Case::of("15 over 16", &[("multiply", Number(15.0)), ("divide", Number(16.0))]).driven(),
];

/// Phase Generator's cases: its own ring alone, and inside the ring of the
/// phase a cable brings.
const PHASE: &[Case] = &[Case::of("No cable", &[]), Case::of("A cable in Phase", &[]).driven()];

/// Phase Split's cases: few parts and the most.
const PHASE_SPLIT: &[Case] = &[
    Case::of("4 parts", &[("parts", Number(4.0))]).driven(),
    Case::of("8 parts", &[("parts", Number(8.0))]).driven(),
];

/// Phase Mirror's cases: a Turn at each end and between.
const PHASE_MIRROR: &[Case] = &[
    Case::of("Turn 0%: a falling line", &[("turn", Number(0.0))]).driven(),
    Case::of("Turn 70%", &[("turn", Number(0.7))]).driven(),
    Case::of("Turn 100%: a rising line", &[("turn", Number(1.0))]).driven(),
];

/// Coupled Phases' cases: phases with no pull, and four pulled into step.
/// Reset is held low, so nothing puts them back at their starts.
const COUPLED: &[Case] = &[
    Case::of(
        "Four dots on one spot",
        &[("rate", Number(20.0)), ("pull", Number(0.5)), ("spread", Number(0.0))],
    )
    .holding("reset", 0.0),
    Case::of("No pull: apart", &[("pull", Number(0.0)), ("spread", Number(1.0))]).holding("reset", 0.0),
    Case::of(
        "Pull 50%, 20 Hz: fire together",
        &[("rate", Number(20.0)), ("pull", Number(0.5)), ("spread", Number(0.02))],
    )
    .holding("reset", 0.0),
];

/// The LFO's cases: Notes, where Cycles takes Rate's place and the note
/// length shows, Time at its longest texts, and Amount and Offset at their main use, upside down, flat, and
/// pushed past 1, where the preview draws the part past 1 at its edge.
const LFO: &[Case] = &[
    Case::of("Hertz, Sine", &[]),
    Case::of(
        "Time, Wavetable: a row of words",
        &[
            ("rate_mode", Choice("Time")),
            ("time", Number(86_340.0)),
            ("shape", Choice("Wavetable")),
            ("position", Number(0.5)),
        ],
    ),
    Case::of("Notes", &[("rate_mode", Choice("Notes"))]),
    Case::of(
        "Notes, 4 bars triplet",
        &[("rate_mode", Choice("Notes")), ("note", Choice("4 bars triplet"))],
    ),
    Case::of("Time", &[("rate_mode", Choice("Time"))]),
    Case::of(
        "Time, 23 h 59 min",
        &[("rate_mode", Choice("Time")), ("time", Number(86_340.0))],
    ),
    Case::of("0 to 1", &[("amount", Number(0.5)), ("offset", Number(0.5))]),
    Case::of(
        "Upside down, 0 to 1",
        &[("amount", Number(-0.5)), ("offset", Number(0.5))],
    ),
    Case::of("Flat at 0.25", &[("amount", Number(0.0)), ("offset", Number(0.25))]),
    Case::of("Past 1", &[("amount", Number(1.0)), ("offset", Number(0.5))]),
    // The 4-unit boxes keep their units (designer, 2026-12-21).
    Case::of("Rate 0.95 Hz focused", &[("rate", Number(0.95))]).control("rate"),
    Case::of("Skew +100% focused", &[("skew", Number(1.0))]).control("skew"),
];

/// The Chaotic Source's cases: Logistic where its tone has split into four,
/// and in noise with the keys on the handle; Chaos modulated on Hénon; and
/// Lorenz, whose scope stands alone. The sheet draws each system by itself.
const CHAOTIC_SOURCE: &[Case] = &[
    Case::of("Logistic, four values", &[("chaos", Number(0.45))]).driven(),
    Case::of("Logistic, noise, the handle focused", &[("chaos", Number(0.62))]).focused("chaos"),
    Case::of(
        "Hénon, Chaos modulated",
        &[("system", Choice("Hénon")), ("chaos", Number(0.5))],
    )
    .assigned("chaos"),
    Case::of("Lorenz, no picture beside it", &[("system", Choice("Lorenz"))]).driven(),
];

/// The Oscillator's cases: Pulse with Width moved, and at its end; and the
/// icons of its shapes (ADR-0110), in the open list, beside its longest word
/// at the default zoom, and with an LFO on Shape, where they stay at the set
/// one. The sheet draws each shape by itself. Width hides on all but Pulse.
const OSCILLATOR: &[Case] = &[
    Case::of(
        "Pulse, Width 25%",
        &[("shape", Choice("Pulse")), ("width", Number(0.25))],
    ),
    Case::of(
        "Pulse, Width focused",
        &[("shape", Choice("Pulse")), ("width", Number(0.99))],
    )
    .control("width"),
    Case::of("Shape list open, on Saw", &[("shape", Choice("Saw"))]).opened("shape"),
    Case::of("Triangle at the default zoom, 82%", &[("shape", Choice("Triangle"))])
        .zoomed(kudelma_canvas::DEFAULT_ZOOM),
    Case::of("Saw, with an LFO on Shape", &[("shape", Choice("Saw"))]).assigned("shape"),
];

/// Wavetable's cases: Position between two waves, at the last one with the
/// keys on its handle, and moved by an LFO, whose wave now is dashed.
const WAVETABLE: &[Case] = &[
    Case::of("Position 0.5, between two waves", &[("position", Number(0.5))]),
    Case::of("Position 1, focused", &[("position", Number(1.0))]).focused("position"),
    Case::of("Position moved by an LFO", &[("position", Number(0.5))]).assigned("position"),
];

/// The Number's cases: its longest texts, at 100% and at the lowest zoom
/// of the Reduced step (68%), where the panel's text is smallest, so a look review sees whether a
/// long number fits its readout.
const NUMBER: &[Case] = &[
    Case::of("Value −1234.567", &[("show", Choice("Value"))]).holding("in", -1234.567),
    Case::of("Value −1234.567, Reduced step", &[("show", Choice("Value"))])
        .holding("in", -1234.567)
        .zoomed(READABLE_ZOOM),
    // E6, 1318.5 Hz: 0.1 per octave from middle C at 261.63 Hz.
    Case::of("Pitch in Hz 1318.5 Hz", &[("show", Choice("Pitch in Hz"))]).holding("in", 0.233_33),
    Case::of(
        "Pitch in Hz 1318.5 Hz, Reduced step",
        &[("show", Choice("Pitch in Hz"))],
    )
    .holding("in", 0.233_33)
    .zoomed(READABLE_ZOOM),
    // A peak of 1e-6 is -120 dB, the lowest level before silence.
    Case::of("Peak dB −120.0 dB", &[("show", Choice("Peak dB"))]).holding("in", 1e-6),
    Case::of("Peak dB −120.0 dB, Reduced step", &[("show", Choice("Peak dB"))])
        .holding("in", 1e-6)
        .zoomed(READABLE_ZOOM),
];

/// Dynamics' cases: Auto make-up in the curve, under its cap, at it, and in
/// Limit, where it does nothing (dynamics-eq-crossover.md, rules 17 to 20).
const DYNAMICS: &[Case] = &[
    Case::of(
        "Auto make-up, -30 dB, 4:1: the curve meets the top right corner",
        &[
            ("make_up", Choice("Auto")),
            ("threshold", Number(-30.0)),
            ("ratio", Number(4.0)),
        ],
    ),
    Case::of(
        "Auto make-up, -60 dB, 20:1: held at +24 dB, short of the corner",
        &[
            ("make_up", Choice("Auto")),
            ("threshold", Number(-60.0)),
            ("ratio", Number(20.0)),
            ("knee", Number(0.0)),
        ],
    ),
    Case::of(
        "Auto make-up in Limit: no make-up",
        &[
            ("make_up", Choice("Auto")),
            ("mode", Choice("Limit")),
            ("threshold", Number(-30.0)),
        ],
    ),
];

/// EQ's cases: the bell near the top of the range, where it keeps its shape
/// (dynamics-eq-crossover.md, EQ rule 8).
const EQ: &[Case] = &[
    Case::of(
        "Bell at 16 kHz, +12 dB, Q 1",
        &[("mid_freq", Number(16_000.0)), ("mid_gain", Number(12.0))],
    ),
    Case::of(
        "Bell at 16 kHz, -24 dB, Q 0.3",
        &[
            ("mid_freq", Number(16_000.0)),
            ("mid_gain", Number(-24.0)),
            ("mid_q", Number(0.3)),
        ],
    ),
];

/// A companion at its defaults, after the pictured module.
const fn after(module: &'static ModuleDescriptor) -> Companion {
    Companion { module, first: false }
}

/// Two Receives of the default name, which join a Send of it.
const TWO_RECEIVES: &[Companion] = &[after(&route::RECEIVE), after(&route::RECEIVE)];

/// A Send of the default name with the lowest id, which keeps the name.
const SEND_FIRST: &[Companion] = &[Companion {
    module: &route::SEND,
    first: true,
}];

/// A Send of the default name, which a Receive of it joins.
const ONE_SEND: &[Companion] = &[after(&route::SEND)];

/// The Send's cases: joined, and its name kept by another Send. Its plain
/// cells show it with no Receive (routing.md, Send and receive, rule 10).
const SEND: &[Case] = &[
    Case::of("Joined: two Receives of its name", &[]).with(TWO_RECEIVES),
    Case::of("Another Send, placed first, uses its name", &[]).with(SEND_FIRST),
];

/// The Receive's case: joined. Its plain cells show it with no Send.
const RECEIVE: &[Case] = &[Case::of("Joined: a Send of its name", &[]).with(ONE_SEND)];

/// The Multi-Lane Sequencer's cases: rows of different lengths at half
/// rate, played, so the rings and the grid show the rows drifting apart
/// (p2-modules.md, Multi-lane sequencer).
const LANES: &[Case] = &[Case::of(
    "Driven, rows of 16, 5, 7 and 12 steps at ×½",
    &[
        ("steps2", Number(5.0)),
        ("steps3", Number(7.0)),
        ("steps4", Number(12.0)),
        ("rate1", Choice("×½")),
        ("rate2", Choice("×½")),
        ("rate3", Choice("×½")),
        ("rate4", Choice("×½")),
    ],
)
.driven()];

/// Chance's cases: a held gate sent each way, in each mode, and the odds
/// on the focused knob, so the lit branch, its lamp, and "70% A" show
/// (module-faces.md, The fork form).
/// Chord Parts with a triad, a four-note chord, and one note at each end
/// of the names, the lowest octave's minus sign included (module-faces.md,
/// The part cells).
const PARTS: &[Case] = &[
    Case::of("C major: Part 4 has no note", &[]).chorded("Major"),
    Case::of("C dominant 7: four parts", &[]).chorded("Dominant 7"),
    Case::of("One note, C#4", &[]).holding("pitch", 1.0 / 120.0),
    Case::of("One note, Bb−1", &[]).holding("pitch", -50.0 / 120.0),
];

const CHANCE: &[Case] = &[
    Case::of("Held high, sent to A", &[("chance", Number(1.0))]).holding("trigger", 1.0),
    Case::of("Held high, sent to B", &[("chance", Number(0.0))]).holding("trigger", 1.0),
    Case::of(
        "Latch on, held high, sent to B",
        &[("chance", Number(0.0)), ("latch", Choice("On"))],
    )
    .holding("trigger", 1.0),
    Case::of("70%, the knob focused", &[("chance", Number(0.7))]).control("chance"),
];

/// The Subharmonic at the divisions that draw its longest wave and an odd
/// one (module-faces.md, The Waveform face, The Subharmonic).
const SUBHARMONIC: &[Case] = &[
    Case::of("Division 3", &[("division", Number(3.0))]),
    Case::of("Division 8, driven", &[("division", Number(8.0))]).driven(),
];

/// The Bit Reducer at the ends of what its picture draws, and with each
/// switch that changes it (module-faces.md, The Waveform face, The Bit
/// Reducer).
const REDUCER: &[Case] = &[
    Case::of("1 bit", &[("bits", Number(1.0))]),
    Case::of("2 bits, 20 Hz", &[("bits", Number(2.0)), ("rate", Number(20.0))]),
    Case::of("24 bits, 96 kHz", &[("bits", Number(24.0)), ("rate", Number(96_000.0))]),
    Case::of("Jitter 100%", &[("jitter", Number(1.0))]),
    Case::of("Smooth on", &[("smooth", Choice("On"))]),
];

/// The Chaos Steps' cases: a cycle of four as played, and an
/// LFO on Chaos, whose hump as played is dashed over the set one
/// (module-faces.md, The shape form).
const CHAOS_STEPS: &[Case] = &[
    Case::of("Driven, a cycle of 4: Chaos 58%", &[("chaos", Number(0.58))]).driven(),
    Case::of("Chaos 50%, moved by an LFO", &[("chaos", Number(0.5))]).assigned("chaos"),
];

/// The All-Pass Stage's cases: both orders, a steep turn, and the places
/// where its axis's labels must move out of the curve's way.
const ALL_PASS_STAGE: &[Case] = &[
    Case::of("Second, Resonance 0.2", &[("order", Choice("Second"))]),
    Case::of(
        "Second, Resonance 90%, 300 Hz",
        &[
            ("order", Choice("Second")),
            ("resonance", Number(0.9)),
            ("frequency", Number(300.0)),
        ],
    ),
    Case::of("First at 20 Hz", &[("frequency", Number(20.0))]),
    Case::of("First at 20 kHz", &[("frequency", Number(20_000.0))]),
    Case::of(
        "Second at 40 Hz",
        &[("order", Choice("Second")), ("frequency", Number(40.0))],
    ),
];

/// Pitch Quantiser's cases: a pitch past each end of the line. In On
/// trigger mode the held output is left behind by its input, and an input
/// past the furthest axis is held at its end (module-faces.md, The pitch
/// line).
const PITCH_QUANTISER: &[Case] = &[
    Case::of(
        "On trigger, an LFO into In: the held note is past the end",
        &[("mode", Choice("On trigger"))],
    )
    .swept("in"),
    Case::of("In 12 octaves up: both past the end", &[]).holding("in", 1.2),
];

/// Logic with A alone cabled, high and low, so its cell lights or shows
/// its dark slot, and B's place stays empty with its name (module-faces.md,
/// The lamp column, Names).
const LOGIC: &[Case] = &[
    Case::of("A alone, high", &[]).holding("a", 1.0),
    Case::of("A alone, low", &[]).holding("a", 0.0),
    Case::of("A alone, Not", &[("invert", Choice("On"))]).holding("a", 1.0),
];

/// Remap's bands: a flip, whose dashed lines cross, a narrow input band made
/// wide, and an input past its band.
const REMAP: &[Case] = &[
    Case::of(
        "Flipped",
        &[("out_low", Set::Number(1.0)), ("out_high", Set::Number(-1.0))],
    )
    .holding("in", 0.5),
    Case::of(
        "A narrow band made wide",
        &[
            ("in_low", Set::Number(-0.2)),
            ("in_high", Set::Number(0.3)),
            ("out_low", Set::Number(-1.0)),
        ],
    )
    .holding("in", 0.1),
    Case::of(
        "An input past its band",
        &[
            ("in_low", Set::Number(-0.5)),
            ("in_high", Set::Number(0.5)),
            ("out_high", Set::Number(0.5)),
        ],
    )
    .holding("in", 0.8),
];

/// The modules with cases of their own, and their cases.
const OWN: [(&ModuleDescriptor, &[Case]); 71] = [
    (&chaos::ITERATED_MAP, CHAOS_STEPS),
    (&io::AUDIO_OUT, AUDIO_OUT),
    (&pitch::CHORD, CHORD),
    (&level::SCALE, SCALE),
    (&level::REMAP, REMAP),
    (&filter::all_pass_stage::ALL_PASS_STAGE, ALL_PASS_STAGE),
    (&route::MUTE, MUTE),
    (&logic::COMPARE, COMPARE),
    (&env::ENVELOPE, ENVELOPE),
    (&chaos::CHAOTIC_SOURCE, CHAOTIC_SOURCE),
    (&clock::CLOCK, NOTE_LENGTH),
    (&note::HOLD, HOLD),
    (&note::REPEAT, NOTE_REPEAT),
    (&note::VARIATION, NOTE_VARIATION),
    (&note::ARPEGGIATOR, ARPEGGIATOR),
    (&distort::drive::DRIVE, DRIVE),
    (&distort::reducer::REDUCER, REDUCER),
    (&fx::subharmonic::SUBHARMONIC, SUBHARMONIC),
    (&distort::shaper::SHAPER, SHAPER),
    (&dynamics::DYNAMICS, DYNAMICS),
    (&acoustic::BARS, BARS),
    (&acoustic::BELLS, BELLS),
    (&acoustic::BOWED_STRING, BOWED_STRING),
    (&acoustic::STRING_SECTION, STRING_SECTION),
    (&acoustic::DRUM, DRUM),
    (&acoustic::CYMBAL, CYMBAL),
    (&acoustic::SHAKER, SHAKER),
    (&acoustic::PLUCKED_STRING, PLUCKED_STRING),
    (&gate::MARKOV, MARKOV),
    (&gate::AUTOMATON, GROWING_PATTERN),
    (&logic::COUNTER, COUNTER),
    (&logic::DIVIDE, DIVIDE),
    (&eq::EQ, EQ),
    (&fx::delay::DELAY, DELAY),
    (&fx::ring::RING, RING_MODULATOR),
    (&osc::NOISE, NOISE),
    (&osc::SWEEP, SWEPT_SINE),
    (&time::DELAY, DELAY_LINE),
    (&time::ALLPASS, ALL_PASS),
    (&display::NUMBER, NUMBER),
    (&filter::formant::FORMANT, FORMANT),
    (&filter::bank::BANK, BANK),
    (&lfo::LFO, LFO),
    (&math::CONSTANT, CONSTANT),
    (&osc::OSCILLATOR, OSCILLATOR),
    (&osc::WAVETABLE, WAVETABLE),
    (&phase::PHASE, PHASE),
    (&phase::SCALE, PHASE_SCALE),
    (&phase::SPLIT, PHASE_SPLIT),
    (&phase::MIRROR, PHASE_MIRROR),
    (&phase::COUPLED, COUPLED),
    (&pitch::QUANTISE, PITCH_QUANTISER),
    (&route::SEND, SEND),
    (&route::RECEIVE, RECEIVE),
    (&seq::LANES, LANES),
    (&osc::MODAL, RESONANT_BODY),
    (&fx::buffer_repeat::BUFFER_REPEAT, STUTTER),
    (&mix::MIXER, MIXER),
    (&mix::STEREO_MIXER, MIXER),
    (&transport::TRANSPORT, TRANSPORT),
    (&rand::CHANCE, CHANCE),
    (&voice::PARTS, PARTS),
    (&filter::SVF, KEY_TRACK),
    (&filter::LADDER, KEY_TRACK),
    (&filter::ONEPOLE, KEY_TRACK),
    (&filter::slope::SLOPE, KEY_TRACK),
    (&filter::comb::COMB, COMB),
    (&logic::LOGIC, LOGIC),
    (&voice::MERGE, VOICE_MERGE),
    (&voice::SPLIT, VOICE_SPLIT),
    (&voice::SPREAD, VOICE_SPREAD),
];

/// Voice Merge's cells at the counts a player meets: one voice, one row of
/// cells, two rows, the most that fit four across, and all 16
/// (module-faces.md, The voice cells).
const VOICE_MERGE: &[Case] = &[
    Case::of("One voice", &[]).of_voices(1.0),
    Case::of("4 voices, Average", &[("mode", Choice("Average"))]).of_voices(4.0),
    Case::of("6 voices, Highest", &[("mode", Choice("Highest"))]).of_voices(6.0),
    Case::of("8 voices, Sum", &[]).of_voices(8.0),
    Case::of("9 voices, Lowest", &[("mode", Choice("Lowest"))]).of_voices(9.0),
    Case::of("16 voices, Last", &[("mode", Choice("Last"))]).of_voices(16.0),
    Case::of("16 voices, Sum", &[]).of_voices(16.0),
];

/// Voice Split's lamps: every output with a voice, two, one with the highest
/// number, none, and a cable of one voice (module-faces.md, Voice numbers in
/// the lamps).
const VOICE_SPLIT: &[Case] = &[
    Case::of("One voice", &[]).of_voices(1.0),
    Case::of("4 voices, First 3", &[("first", Number(3.0))]).of_voices(4.0),
    Case::of("4 voices, First 5", &[("first", Number(5.0))]).of_voices(4.0),
    Case::of("16 voices, First 9", &[("first", Number(9.0))]).of_voices(16.0),
    Case::of("16 voices, First 16", &[("first", Number(16.0))]).of_voices(16.0),
];

/// Voice Spread's fan in each mode, at the counts a player meets, below 0, and
/// with the numbers too close to all show (module-faces.md, The voice fan).
const VOICE_SPREAD: &[Case] = &[
    Case::of("One voice", &[]).of_voices(1.0),
    Case::of("4 voices, as added", &[]).of_voices(4.0),
    Case::of("4 voices, Even", &[("mode", Choice("Even")), ("amount", Number(0.007))]).of_voices(4.0),
    Case::of(
        "4 voices, Series, below 0",
        &[("mode", Choice("Series")), ("amount", Number(-0.007))],
    )
    .of_voices(4.0),
    Case::of("4 voices, Random", &[("amount", Number(0.007))]).of_voices(4.0),
    Case::of("Handle focused", &[("amount", Number(0.007))])
        .of_voices(4.0)
        .focused("amount"),
    Case::of("16 voices, Even", &[("mode", Choice("Even")), ("amount", Number(0.01))]).of_voices(16.0),
    Case::of("16 voices, Random", &[("amount", Number(0.01))]).of_voices(16.0),
];

/// The Transport's bar in the meters a player meets most, each part way
/// through the bar at 300 BPM, so the past beats, the beat now, and the
/// groups all show: 3/4 in single beats, 6/8 and 12/8 in threes, 7/8 in
/// twos and a three (module-faces.md, The bar form; clock.md, The beats of
/// a bar fall in groups).
const TRANSPORT: &[Case] = &[
    Case::of("3/4", &[("tempo", Number(300.0)), ("beats", Number(3.0))]),
    Case::of(
        "6/8, in two groups of three",
        &[
            ("tempo", Number(300.0)),
            ("beats", Number(6.0)),
            ("beat_unit", Choice("8")),
        ],
    ),
    Case::of(
        "7/8, in 2 + 2 + 3",
        &[
            ("tempo", Number(300.0)),
            ("beats", Number(7.0)),
            ("beat_unit", Choice("8")),
        ],
    ),
    Case::of(
        "12/8, in four groups of three",
        &[
            ("tempo", Number(300.0)),
            ("beats", Number(12.0)),
            ("beat_unit", Choice("8")),
        ],
    ),
];

/// The bodies that Bars rings with besides its bar, each while it swings
/// (module-faces.md, The body form). Velocity is held: the test sources'
/// velocity is often 0 where a strike at a new pitch replaces the ring, which
/// would show a silenced bar under the name.
const BARS: &[Case] = &[
    Case::of("Struck: marimba", &[("instrument", Choice("Marimba"))])
        .driven()
        .holding("velocity", 0.8),
    Case::of("Plucked: kalimba", &[("instrument", Choice("Kalimba"))])
        .driven()
        .holding("velocity", 0.8),
];

/// The bodies that Bells rings with, each just struck, so its stems stand
/// taller than at rest (module-faces.md, The bells form, While it sounds).
/// Velocity is held, as on Bars.
const BELLS: &[Case] = &[
    Case::of("Struck: tubular bells", &[("instrument", Choice("Tubular bells"))])
        .driven()
        .holding("velocity", 0.8),
    Case::of("Struck: singing bowl", &[("instrument", Choice("Singing bowl"))])
        .driven()
        .holding("velocity", 0.8),
];

/// The bow at both ends of its place and its weight, one without end, and the string
/// that a hand plucks.
const BOWED_STRING: &[Case] = &[
    Case::of(
        "Bowed: light, at the bridge",
        &[("weight", Number(0.08)), ("position", Number(0.04))],
    )
    .driven(),
    Case::of(
        "Bowed: too hard, far from the bridge",
        &[("weight", Number(1.5)), ("position", Number(0.25))],
    )
    .driven(),
    Case::of("Bowed: an endless bow", &[("bow_length", Choice("Endless"))]).driven(),
    Case::of("Pizzicato", &[("technique", Choice("Pizzicato"))]).driven(),
];

/// The fewest players, the instruments of the top and bottom rows, and the
/// most players at both ends of the bow's place.
const STRING_SECTION: &[Case] = &[
    Case::of("Two players", &[("players", Choice("2"))]).driven(),
    Case::of("Erhu, the top row", &[("instrument", Choice("Erhu"))]).driven(),
    Case::of("Double bass, the bottom row", &[("instrument", Choice("Double bass"))]).driven(),
    Case::of(
        "Twelve players, at the bridge",
        &[("players", Choice("12")), ("position", Number(0.04))],
    )
    .driven(),
    Case::of(
        "Twelve players, far from the bridge",
        &[("players", Choice("12")), ("position", Number(0.25))],
    )
    .driven(),
];

/// The skin struck at its rim and in its middle, the wires, a muffled bass
/// drum, and the kick drum.
const DRUM: &[Case] = &[
    Case::of("Kick drum", &[("instrument", Choice("Kick drum"))]).driven(),
    Case::of(
        "Muffled bass drum",
        &[("instrument", Choice("Bass drum")), ("damp", Number(0.5))],
    )
    .driven(),
    Case::of(
        "Struck: snare drum, ringing long",
        &[("instrument", Choice("Snare drum")), ("ring", Number(3.0))],
    )
    .driven(),
    Case::of("Struck: at the rim", &[("position", Number(0.05))]).driven(),
    Case::of("Struck: in the middle", &[("position", Number(1.0))]).driven(),
];

/// The hi-hat closed, half open, and open: at rest, where the knob is the foot
/// and its handle shows, and struck while it rings, the knob still the foot.
/// Last, a cable in Pedal at half, which hides the handle.
const CYMBAL: &[Case] = &[
    Case::of("At rest: closed", &[("pedal", Number(1.0))]),
    Case::of("At rest: halfway", &[("pedal", Number(0.5))]),
    Case::of("At rest: open", &[("pedal", Number(0.0))]),
    Case::of("Struck: closed", &[("pedal", Number(1.0))]).driven(),
    Case::of("Struck: half open", &[("pedal", Number(0.6))]).driven(),
    Case::of("Struck: open", &[("pedal", Number(0.0))]).driven(),
    Case::of("Struck: a cable in Pedal at half", &[])
        .driven()
        .holding("pedal", 0.5),
];

/// The fewest and the most beads.
const SHAKER: &[Case] = &[
    Case::of("Shaken: the fewest beads", &[("beads", Number(0.0))]).driven(),
    Case::of("Shaken: the most beads", &[("beads", Number(1.0))]).driven(),
];

/// The string plucked in three ways, and the body behind it at both ends of its
/// share.
const PLUCKED_STRING: &[Case] = &[
    Case::of("Plucked: koto", &[("instrument", Choice("Koto"))]).driven(),
    Case::of("Plucked: no body", &[("body", Number(0.0))]).driven(),
    Case::of("Plucked: the body alone", &[("body", Number(1.0))]).driven(),
];

/// Counter with one cell in its second row, so the handle at the row's end
/// is lifted off the cells above it (module-faces.md, Counting steps).
const COUNTER: &[Case] = &[Case::of("17 steps: a second row", &[("steps", Number(17.0))]).driven()];

/// Clock Divide at its most cells, with the lifted handle at the last one.
const DIVIDE: &[Case] = &[Case::of("Divide 64", &[("division", Number(64.0))]).driven()];

/// Melody Chain as a player meets it: in a seven-note scale, not the module
/// view's twelve notes, so its face shows the register a melody uses.
const MARKOV: &[Case] = &[Case::of("Played in C major", &[]).in_major()];

/// Growing Pattern on rules that grow in different ways, each after
/// enough bars to fill its rows, and at its longest row, where the steps are narrowest
/// (module-faces.md, The rows form; panel-widgets.md, Rule squares).
const GROWING_PATTERN: &[Case] = &[
    Case::of("Rule 90, 16 steps", &[("rule", Number(90.0)), ("steps", Number(16.0))]).driven_for(12.0),
    Case::of("Rule 30, 32 steps", &[("rule", Number(30.0)), ("steps", Number(32.0))]).driven_for(12.0),
    Case::of("Rule 110, 8 steps", &[("rule", Number(110.0)), ("steps", Number(8.0))]).driven_for(12.0),
    Case::of("Rule 255: every square lit", &[("rule", Number(255.0))]).driven_for(12.0),
    Case::of("Rule 0: no square lit", &[("rule", Number(0.0))]).driven_for(12.0),
];

/// A mixer's strips muted, soloed, both, and turned down, each while it
/// plays, so the slots' levels and dark slots show (module-faces.md, The
/// Levels face).
const MIXER: &[Case] = &[
    Case::of("Driven: 4 muted", &[("mute4", Number(1.0))]).driven(),
    Case::of("Driven: 2 soloed, the others dark", &[("solo2", Number(1.0))]).driven(),
    Case::of(
        "Driven: 2 soloed and muted, all dark",
        &[("solo2", Number(1.0)), ("mute2", Number(1.0))],
    )
    .driven(),
    Case::of(
        "Driven: levels 1.0, 0.5, 0.1, 0",
        &[
            ("level2", Number(0.5)),
            ("level3", Number(0.1)),
            ("level4", Number(0.0)),
        ],
    )
    .driven(),
];

/// The Envelope's modes, a loop, and its handles stacked at the extreme:
/// every stage before the release as short as it goes and a 10 s
/// release, so five handles meet at the left edge. A later stage's dot hangs
/// under the corner it shares (module-faces.md, The contour form, Handles
/// that meet).
const ENVELOPE: &[Case] = &[
    Case::of("Mode AD", &[("mode", Choice("AD"))]),
    Case::of("Mode AR", &[("mode", Choice("AR"))]),
    Case::of("Looping ADSR", &[("loop", Choice("On"))]),
    Case::of("Delay and hold", &[("delay", Number(0.1)), ("hold", Number(0.1))]),
    Case::of(
        "Stacked: every stage short, release 10 s",
        &[
            ("delay", Number(0.0)),
            ("attack", Number(0.0005)),
            ("hold", Number(0.0)),
            ("decay", Number(0.0005)),
            ("release", Number(10.0)),
        ],
    ),
    Case::of(
        "Stacked, the decay hovered",
        &[
            ("delay", Number(0.0)),
            ("attack", Number(0.0005)),
            ("hold", Number(0.0)),
            ("decay", Number(0.0005)),
            ("release", Number(10.0)),
        ],
    )
    .hovered("decay"),
    Case::of("Hold 0 ms, hovered under the attack", &[("hold", Number(0.0))]).hovered("hold"),
    Case::of("Hold 200 ms, back on its corner", &[("hold", Number(0.2))]),
    Case::of(
        "Attack and decay as short as they go",
        &[("attack", Number(0.0005)), ("decay", Number(0.0005))],
    ),
    Case::of(
        "Decay under hold: sustain 1",
        &[
            ("hold", Number(0.1)),
            ("decay", Number(0.0005)),
            ("sustain", Number(1.0)),
        ],
    ),
    Case::of(
        "Attack, hold, and decay on one point: sustain 1",
        &[("decay", Number(0.0005)), ("sustain", Number(1.0))],
    ),
    Case::of("Playing", &[]).driven(),
    Case::of(
        "Attack 100 ms, armed for MIDI learn and focused",
        &[("attack", Number(0.1))],
    )
    .armed("attack")
    .control("attack"),
];

/// A note length's cases: a dotted length focused, which shows its short
/// form "4 bars D" where the full name does not fit (panel-widgets.md,
/// Number, Size).
const NOTE_LENGTH: &[Case] = &[
    Case::of("Note focused on 4 bars dotted", &[("note", Choice("4 bars dotted"))]).control("note"),
    Case::of("Note focused on 4 bars triplet", &[("note", Choice("4 bars triplet"))]).control("note"),
];

/// Note Hold's cases: [`NOTE_LENGTH`]'s, with lengths set in notes, as its
/// note list shows only then, then a note longer than its key, one with an
/// LFO, and a latched one (module-faces.md, The note picture).
const HOLD: &[Case] = &[
    Case::of(
        "Note focused on 4 bars dotted",
        &[("length_mode", Choice("Notes")), ("note", Choice("4 bars dotted"))],
    )
    .control("note"),
    Case::of(
        "Note focused on 4 bars triplet",
        &[("length_mode", Choice("Notes")), ("note", Choice("4 bars triplet"))],
    )
    .control("note"),
    Case::of(
        "Scaled, 3 times, the handle hovered",
        &[("length_mode", Choice("Scaled")), ("factor", Number(3.0))],
    )
    .hovered("factor"),
    Case::of(
        "Notes, 1/8 at 90 BPM, an LFO on Note",
        &[("length_mode", Choice("Notes")), ("note", Choice("1/8"))],
    )
    .at(90.0)
    .assigned("note"),
    Case::of(
        "Seconds, 1 ms, the shortest note",
        &[("length_mode", Choice("Seconds")), ("length", Number(0.001))],
    ),
    Case::of("Latched", &[("latch", Number(1.0))]),
];

/// Drive's cases: a knob armed for MIDI learn, to set beside a symbol cell
/// armed on Envelope's sheet; and played below full scale, so the white
/// part of the curve stops part way (module-faces.md, The signal form).
const DRIVE: &[Case] = &[
    Case::of("Tone armed for MIDI learn and focused", &[])
        .armed("tone")
        .control("tone"),
    Case::of("Driven at \u{2212}12 dBFS", &[]).driven_at(-12.0),
];

/// Audio Out's cases: its meter at work, since its driven cell plays silence
/// (module-faces.md, The meter in a port row).
const AUDIO_OUT: &[Case] = &[
    Case::of("Playing at \u{2212}12 dB", &[]).playing("in", [0.25, 0.25]),
    Case::of("Louder on the left", &[]).playing("in", [0.7, 0.05]),
    Case::of("Past 0 dB: the light is on", &[]).playing("in", [1.4, 1.0]),
    Case::of("Louder on the left, close", &[])
        .playing("in", [0.7, 0.05])
        .zoomed(2.0),
];

/// Scale's cases: its handle near 0 and at both ends, then with an
/// output past the end, whose arrow keeps clear of the handle, and off it
/// (module-faces.md, The number line's handles).
const SCALE: &[Case] = &[
    Case::of("Offset 0.1", &[("offset", Number(0.1))]),
    Case::of("Offset \u{2212}1", &[("offset", Number(-1.0))]),
    Case::of("Offset 1", &[("offset", Number(1.0))]),
    Case::of(
        "Offset 1, input 0.5: the output is past the end",
        &[("offset", Number(1.0))],
    )
    .holding("in", 0.5),
    Case::of("Offset 0.3, input 0.5", &[("offset", Number(0.3))]).holding("in", 0.5),
    Case::of("Depth 0.1, input \u{2212}0.9", &[("depth", Number(0.1))]).holding("in", -0.9),
    Case::of("Depth 0.1, input 0.9", &[("depth", Number(0.1))]).holding("in", 0.9),
];

/// Noise's cases: each colour, and a modulated one (module-faces.md, The
/// slopes face).
const NOISE: &[Case] = &[
    Case::of("White", &[("colour", Choice("White"))]),
    Case::of("Pink", &[("colour", Choice("Pink"))]),
    Case::of("Brown", &[("colour", Choice("Brown"))]),
    Case::of("Pink at the default zoom", &[("colour", Choice("Pink"))]).zoomed(kudelma_canvas::DEFAULT_ZOOM),
    Case::of("Colour modulated, Brown in use", &[("colour", Choice("Pink"))]).assigned("colour"),
];

/// The Swept Sine's cases: each curve while it plays, a sweep down, the axis's
/// two ends, two ends that are the same, a modulated end, a cable in Phase,
/// and a handle with the keys (module-faces.md, The sweep face).
const SWEPT_SINE: &[Case] = &[
    Case::of(
        "Exponential, 80 Hz to 6 kHz, playing",
        &[("start", Number(80.0)), ("end", Number(6_000.0))],
    )
    .driven(),
    Case::of(
        "Linear, 80 Hz to 6 kHz, playing",
        &[
            ("start", Number(80.0)),
            ("end", Number(6_000.0)),
            ("curve", Choice("Linear")),
        ],
    )
    .driven(),
    Case::of("Down", &[("start", Number(5_000.0)), ("end", Number(50.0))]),
    Case::of("The whole axis", &[("start", Number(1.0))]),
    Case::of(
        "Both ends the same, no dot",
        &[("start", Number(440.0)), ("end", Number(440.0))],
    )
    .driven(),
    Case::of("End modulated", &[("end", Number(2_000.0))]).assigned("end"),
    Case::of("A cable in Phase", &[]).holding("phase", 0.25),
    Case::of("Start focused", &[]).focused("start"),
];

/// The Ring Modulator's cases: each end of Mix and its middle, a spacing
/// too slow to draw, a folded difference, the two ends of Frequency, a cable
/// in Modulator, and the handle with the keys (module-faces.md, The split
/// face).
const RING_MODULATOR: &[Case] = &[
    Case::of("Dry", &[("mix", Number(0.0))]),
    Case::of("AM", &[("mix", Number(0.5))]),
    Case::of(
        "70% ring at 250 Hz",
        &[("mix", Number(0.7)), ("frequency", Number(250.0))],
    ),
    Case::of("Tremolo, 5 Hz", &[("mix", Number(0.5)), ("frequency", Number(5.0))]),
    Case::of("At the tone, 440 Hz", &[("frequency", Number(440.0))]),
    Case::of("Folded, 700 Hz", &[("frequency", Number(700.0))]),
    Case::of("Folded, 2 kHz", &[("frequency", Number(2_000.0))]),
    Case::of("Highest, 20 kHz", &[("frequency", Number(20_000.0))]),
    Case::of("A cable in Modulator", &[("mix", Number(0.7))]).holding("modulator", 0.5),
    Case::of("Handle focused", &[("mix", Number(0.7))]).focused("frequency"),
];

/// The pitch of E5, 16 semitones over middle C.
const E5: f32 = 16.0 / 120.0;

/// The filters' cases: a note held in Pitch, with Key track off, where
/// nothing moves, and on, where the live curve shows the cutoff that sounds.
/// The two zooms are a tile at 100% and the app's usual size, 82%.
const KEY_TRACK: &[Case] = &[
    Case::of("Key track off, E5 in Pitch, 100%", &[])
        .holding("pitch", E5)
        .played()
        .zoomed(1.0),
    Case::of("Key track on, E5 in Pitch, 100%", &[("key_track", Number(1.0))])
        .holding("pitch", E5)
        .played()
        .zoomed(1.0),
    Case::of("Key track off, 82%", &[]).zoomed(0.82),
    Case::of("Key track on, E5 in Pitch, 82%", &[("key_track", Number(1.0))])
        .holding("pitch", E5)
        .played()
        .zoomed(0.82),
];

/// Mute's cases: a cable in the gate decides, against the button's own value
/// both times, so the picture shows that the button shows what sounds.
const MUTE: &[Case] = &[
    Case::of("Gate high over a button that is off", &[("mute", Number(0.0))]).holding("gate", 1.0),
    Case::of("Gate low over a button that is on", &[("mute", Number(1.0))]).holding("gate", 0.0),
];

/// The Wave Shaper's cases: its two handles and its cross apart, and played, so
/// the white part of the curve shows with them (module-faces.md, The signal
/// form); the cross at Drive's point, with Bias's lifted handle over
/// Drive's; Fold's many turns; and Drive and then Bias moved by an LFO,
/// played, so the white part and the cross lie on the dashed live curve.
const SHAPER: &[Case] = &[
    Case::of(
        "Driven, bias 0.5 at 0 dB",
        &[("drive", Number(0.0)), ("bias", Number(0.5))],
    )
    .driven(),
    Case::of(
        "The cross at Drive's point: bias \u{2212}0.3 at 0 dB",
        &[("drive", Number(0.0)), ("bias", Number(-0.3))],
    ),
    Case::of("Driven at \u{2212}12 dBFS", &[]).driven_at(-12.0),
    Case::of(
        "Fold at +36 dB, bias \u{2212}0.5",
        &[
            ("curve", Choice("Fold")),
            ("drive", Number(1.0)),
            ("bias", Number(-0.5)),
        ],
    ),
    Case::of(
        "Drive moved by an LFO, bias 0.3, driven",
        &[("drive", Number(0.0)), ("bias", Number(0.3))],
    )
    .assigned("drive")
    .driven(),
    Case::of("Bias moved by an LFO at +9 dB, driven", &[("bias", Number(0.0))])
        .assigned("bias")
        .driven(),
];

/// Compare's cases (p1-modules.md, Compare): the level set by Threshold
/// alone, drawn solid and dim; the level live, B plus Threshold, dashed,
/// with a cable in B; Window with Width shown; and a negative Threshold
/// with its hold zone.
const COMPARE: &[Case] = &[
    Case::of("Threshold 0.5, no cable in B, A at 0.3", &[("threshold", Number(0.5))]).holding("a", 0.3),
    Case::of("Threshold 0.5 over a cable in B, driven", &[("threshold", Number(0.5))]).driven(),
    Case::of(
        "Window round Threshold 0.5, Width 0.2, A at 0.4",
        &[
            ("mode", Choice("Window")),
            ("threshold", Number(0.5)),
            ("width", Number(0.2)),
        ],
    )
    .holding("a", 0.4),
    Case::of(
        "Above, Threshold −0.25, Hysteresis 0.1, A at 0",
        &[("threshold", Number(-0.25)), ("hysteresis", Number(0.1))],
    )
    .holding("a", 0.0),
];

/// The cases of this module, in sheet order.
pub(super) fn of(module: &ModuleDescriptor) -> &'static [Case] {
    OWN.iter()
        .find(|(own, _)| own.id == module.id)
        .map_or(&[], |(_, cases)| cases)
}

/// Chord's cases: the keyboard at its narrowest and widest, a lit black
/// key, a top note on the closing C, R kept on the keys, the widest set
/// voicing at reduced zoom, and a modulated spread (module-faces.md, The
/// chord keyboard).
const CHORD: &[Case] = &[
    Case::of(
        "C major, spread 0",
        &[("note", Choice("C")), ("shape", Choice("Major"))],
    ),
    Case::of(
        "A major, spread 1: a lit black key",
        &[
            ("note", Choice("A")),
            ("shape", Choice("Major")),
            ("spread", Number(1.0)),
        ],
    ),
    Case::of(
        "C major, first inversion: C5 on the closing C",
        &[
            ("note", Choice("C")),
            ("shape", Choice("Major")),
            ("inversion", Number(1.0)),
        ],
    ),
    Case::of(
        "B major, first inversion, root B4: R kept on the keys",
        &[
            ("note", Choice("B")),
            ("shape", Choice("Major")),
            ("inversion", Number(1.0)),
        ],
    ),
    Case::of(
        "Root held at C12, past the pitch range: the notes fold down, R's arrow points out",
        &[("shape", Choice("Major 7"))],
    )
    .holding("root", 0.8)
    .driven(),
    Case::of(
        "C major 7, drop 2 and 4, spread 3: six octaves",
        &[
            ("note", Choice("C")),
            ("shape", Choice("Major 7")),
            ("drop", Choice("Drop 2 and 4")),
            ("spread", Number(3.0)),
        ],
    ),
    Case::of(
        "C major 7, drop 2 and 4, spread 3, reduced zoom",
        &[
            ("note", Choice("C")),
            ("shape", Choice("Major 7")),
            ("drop", Choice("Drop 2 and 4")),
            ("spread", Number(3.0)),
        ],
    )
    .zoomed(READABLE_ZOOM),
    Case::of("Spread modulated", &[("shape", Choice("Minor 7"))]).assigned("spread"),
];
