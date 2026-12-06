//! A module face: a picture of what the module does with its settings and
//! signals, placed on its panel as one widget (ADR-0053, ADR-0013). Plain
//! static data, like [`PortSpec`](super::PortSpec) and
//! [`ParamSpec`](super::ParamSpec). Spec: `docs/design/module-faces.md`, A
//! face as a panel widget.

/// Which of the face archetypes a face is. The others join as they are
/// built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FaceKind {
    /// Magnitude on a log-frequency axis, with handles for the frequencies a
    /// module sets (module-faces.md, The response curve's handle).
    ResponseCurve,
    /// An axis in the port's units, with dots for the inputs and the output,
    /// arrows for adding, and brackets for limits (module-faces.md, the
    /// archetypes table).
    NumberLine,
    /// A track ring, an arc from 0, and a hand: where a cycle is
    /// (module-faces.md, Which phase ring is which).
    PhaseRing,
    /// Stems on a log time axis: when a sound comes back, and how loud
    /// (module-faces.md, The taps face).
    Taps,
}

impl FaceKind {
    /// The words a screen reader hears for the kind, after the module's
    /// name: "SVF response curve" (module-faces.md, rule 2).
    pub const fn words(self) -> &'static str {
        match self {
            Self::ResponseCurve => "response curve",
            Self::NumberLine => "number line",
            Self::PhaseRing => "phase ring",
            Self::Taps => "taps",
        }
    }
}

/// One face: its archetype, its handles, the display values it reads, and
/// what its archetype needs from the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceSpec {
    /// The archetype.
    pub kind: FaceKind,
    /// Handles that edit the module's parameters, each with a knob twin on
    /// the same panel (module-faces.md, rule 1).
    pub handles: &'static [Handle],
    /// The display values it shows: only what no port carries.
    pub reads: &'static [&'static str],
    /// The choice parameter that is the module's mode, if it has one: the
    /// face's name ends with its choice, and its picture follows it
    /// (module-faces.md, Modes).
    pub mode: Option<&'static str>,
    /// What it draws, and what it needs from the module to draw it.
    pub draws: FaceDraw,
}

/// A handle on a face: the parameter along its main axis, and the one across
/// it, if any. Both are parameter names of the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    /// The parameter along the main axis: frequency on the response curve.
    pub along: &'static str,
    /// The parameter on the second axis: resonance or gain on the response
    /// curve. `None` for a handle that moves along one axis only.
    pub across: Option<&'static str>,
    /// True when its one axis is up and down, as the Delay's Feedback mark
    /// is: a drag moves `along` by the pointer's upward movement, and a
    /// sideways drag changes nothing (module-faces.md, The taps face). The
    /// registry refuses it with `across`.
    pub level: bool,
}

impl Handle {
    /// A handle on one axis.
    pub const fn along(along: &'static str) -> Self {
        Self {
            along,
            across: None,
            level: false,
        }
    }

    /// A handle on two axes.
    pub const fn both(along: &'static str, across: &'static str) -> Self {
        Self {
            along,
            across: Some(across),
            level: false,
        }
    }

    /// A handle that moves up and down only, on the parameter `along`.
    pub const fn level(along: &'static str) -> Self {
        Self {
            along,
            across: None,
            level: true,
        }
    }

    /// Its parameter names: `along`, then `across` if it has one.
    pub fn params(&self) -> impl Iterator<Item = &'static str> + use<> {
        std::iter::once(self.along).chain(self.across)
    }
}

/// The magnitude of one response of a module, in dB: the module's parameter
/// values, the response's index in [`FaceDraw::ResponseCurve::responses`], a
/// frequency in Hz, and the sample rate. It runs on the control thread when
/// a parameter changes, never on the audio thread. NaN means the response is
/// not there in the module's mode, as Crossover's mid band with two bands,
/// so the face does not draw it.
pub type Magnitude = fn(&[f32], usize, f32, f32) -> f32;

/// What a ruler of a number line reads in, for its tick labels and its
/// spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RulerUnit {
    /// A plain number.
    Value,
    /// Decibels.
    Decibels,
    /// Pitch, 0.1 per octave, 0 at middle C (ADR-0007).
    Pitch,
    /// Hertz, ticked by the logarithm of the frequency.
    Hertz,
}

/// One ruler of a number line: the values at its two ends, and its unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ruler {
    /// The values at the left and right ends.
    pub range: [f32; 2],
    /// What it reads in.
    pub unit: RulerUnit,
}

/// A value a number line face draws from a module's parameters: a
/// constant's output, or a conversion. Runs on the control thread when a
/// parameter changes, never on the audio thread.
pub type LineValue = fn(&[f32], f32) -> f32;

/// The picture a number line draws, by what the module does to its values
/// (module-faces.md, the number line rows). Every name is a port or a
/// parameter of the module, which the registry checks.
#[derive(Debug, Clone, Copy)]
pub enum LineForm {
    /// Walking: an arrow from 0 to A, then B from A's head, then the offset
    /// parameter from B's head, to the output (Add, Subtract).
    Walk {
        /// The first input.
        a: &'static str,
        /// The second input.
        b: &'static str,
        /// True when B is taken away, so its arrow points back.
        negate_b: bool,
        /// The offset parameter, if the module adds one: an orange handle.
        offset: Option<&'static str>,
        /// The output.
        output: &'static str,
    },
    /// A over B, with a line at zero and the module's guard and clip counts
    /// (module-faces.md, Divide near zero).
    Quotient {
        /// The dividend.
        a: &'static str,
        /// The divisor.
        b: &'static str,
        /// The output.
        output: &'static str,
    },
    /// An input held between two limits, drawn as brackets (Clamp).
    Limits {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
    },
    /// One value set by a parameter: the output's dot is the handle
    /// (Constant, Level Constant, Pitch Constant, Macro). `value` gives the
    /// output from the parameters, so the handle sits where the value is
    /// set, not where the last reading was.
    Constant {
        /// The output.
        output: &'static str,
        /// The output for the parameters (the sample rate is unused).
        value: LineValue,
    },
    /// Two rulers on one scale, input above and output below, with a line
    /// from the input's dot to the output's, and the offset as an arrow on
    /// the output ruler (Scale; module-faces.md, G26).
    Scale {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
        /// The output for an input value, with no offset: where the offset's
        /// arrow starts.
        scaled: LineValue,
    },
    /// Two rulers, input above and output below, each on its own range:
    /// the input's from the `in_low` parameter to `in_high`, the output's from
    /// `out_low` to `out_high`, so a value and its image sit at the same place
    /// along them (Remap; module-faces.md, G26). It has no handles.
    Remap {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
    },
    /// Two rulers in two units, input above and output below; the output
    /// ruler is the input ruler's image under `map`, so its spacing shows
    /// the conversion (Convert; module-faces.md, G26).
    Convert {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
        /// The input ruler and the output ruler's unit, by the parameters.
        rulers: fn(&[f32]) -> (Ruler, RulerUnit),
        /// The output for an input value.
        map: LineValue,
    },
    /// A value wrapped or folded into 0 to 1, on a fixed axis with the 0
    /// to 1 zone shaded (Phase Wrap and Fold; module-faces.md, G22).
    Wrap {
        /// The input.
        input: &'static str,
        /// The output.
        output: &'static str,
        /// The axis's two ends: part of the picture, so a behaviour
        /// constant.
        axis: [f32; 2],
    },
}

impl LineForm {
    /// The inputs whose values it draws, in order.
    pub fn inputs(&self) -> Vec<&'static str> {
        match *self {
            Self::Walk { a, b, .. } | Self::Quotient { a, b, .. } => vec![a, b],
            Self::Limits { input, .. }
            | Self::Scale { input, .. }
            | Self::Remap { input, .. }
            | Self::Convert { input, .. }
            | Self::Wrap { input, .. } => vec![input],
            Self::Constant { .. } => Vec::new(),
        }
    }

    /// The output whose value it draws.
    pub fn output(&self) -> &'static str {
        match *self {
            Self::Walk { output, .. }
            | Self::Quotient { output, .. }
            | Self::Limits { output, .. }
            | Self::Constant { output, .. }
            | Self::Scale { output, .. }
            | Self::Remap { output, .. }
            | Self::Convert { output, .. }
            | Self::Wrap { output, .. } => output,
        }
    }
}

/// A Euclidean pattern from a module's parameters: its number of steps
/// and its hits, one bit per step from bit 0, as the module plays them.
pub type StepPattern = fn(&[f32]) -> (u32, u32);

/// What a taps picture reads of the transport, in `f64` as the transport
/// keeps it, so a time from it equals the module's own (module-faces.md,
/// The taps face).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tempo {
    /// Beats per minute.
    pub bpm: f64,
    /// Quarter notes in a bar: 4 in 4/4, 3 in 6/8.
    pub quarters_per_bar: f64,
}

/// A module's own time from its parameters, the tempo, and the sample
/// rate: the time T in seconds that its echoes move to, and whether a limit
/// or a floor holds it. It allocates nothing, so the module's `process`
/// takes its time from the same code on every frame (module-faces.md, The
/// taps face).
pub type TapsTime = fn(&[f32], Tempo, f64) -> (f64, bool);

/// A module's own picture of its echoes, from its parameters, the tempo,
/// and the sample rate: the time from its [`TapsTime`], the stems, and
/// each handle's place. It runs on the control thread when a parameter
/// changes, never on the audio thread (module-faces.md, The taps face).
pub type TapsStems = fn(&[f32], Tempo, f64) -> TapsPicture;

/// Where each choice of a choice handle sits: from the parameters, the
/// tempo, and the choice's index, its time in seconds, before any hold, as
/// the Delay's Note gives a note's own length (module-faces.md, A choice as
/// a handle's twin).
pub type ChoicePlace = fn(&[f32], Tempo, usize) -> f64;

/// A taps face's picture, from the module's own function.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TapsPicture {
    /// T, the time the module moves to, in seconds, from its [`TapsTime`].
    pub time: f64,
    /// True when a limit or a floor holds T.
    pub held: bool,
    /// The echoes, in time order, before any merge.
    pub stems: Vec<Stem>,
    /// A falling envelope after the stems, as the Reverb's tail; `None`
    /// for a module of echoes alone.
    pub tail: Option<Tail>,
    /// Each handle's place, (seconds, level), in the order of
    /// [`FaceSpec::handles`].
    pub handles: Vec<[f32; 2]>,
    /// The stem each handle sits on, by its index in `stems`, in the
    /// order of [`FaceSpec::handles`]: `None` for a handle on no stem, as
    /// a held time's handle at its knob or the hollow mark. A stem that
    /// holds a handle never merges (module-faces.md, Close stems merge).
    pub handle_stems: Vec<Option<usize>>,
    /// The handle drawn as the hollow mark, by its place in
    /// [`FaceSpec::handles`]: the Delay's Feedback in Reverse and Shimmer,
    /// the level the next pass comes back at. `None` on most faces.
    pub hollow: Option<usize>,
}

/// One echo on a taps face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stem {
    /// When it comes back, in seconds.
    pub time: f32,
    /// Its level, linear and signed: below 0 it hangs below the axis,
    /// hollow.
    pub level: f32,
    /// True for a later repeat, drawn in the face's dim token; false for
    /// the first repeat, in the audio role's colour.
    pub faded: bool,
}

/// A falling envelope on a taps face, in seconds: from its level 1 point
/// to -60 dB.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tail {
    /// Where it starts at full level.
    pub from: f32,
    /// Where it reaches -60 dB.
    pub to: f32,
}

/// The picture a phase ring draws, by what the module reads and makes
/// (module-faces.md, Which phase ring is which). Every name is a port, a
/// parameter, or a display value of the module, which the registry checks.
#[derive(Debug, Clone, Copy)]
pub enum RingForm {
    /// One ring: a phase the module makes, read from its output (Phase,
    /// Clock, Transport's bar phase). `words` names it in the spoken line,
    /// as "Cycle phase" or "Bar phase".
    One {
        /// The output whose phase it shows.
        output: &'static str,
        /// What the spoken line calls the phase.
        words: &'static str,
        /// True when the phase is the transport's, so the line says where
        /// it comes from: "from the transport" (Clock).
        from_transport: bool,
        /// The gate output that is low while the phase stands still, so the
        /// line says "Stopped." (Clock to Phase).
        running: Option<&'static str>,
    },
    /// Two rings: the phase input outside, the output phase inside (Phase
    /// Mirror, Phase Reset, Phase Reverse, Phase Scale, Phase Shift).
    Two {
        /// The phase input.
        input: &'static str,
        /// The output phase.
        output: &'static str,
    },
    /// One ring of the phase it reads, with a fire mark at the wrap and a
    /// lamp in the middle that lights when it fires (Phase Trigger; G20).
    Trigger {
        /// The phase input.
        input: &'static str,
        /// The display value its lamp reads.
        fired: &'static str,
    },
    /// One ring of steps: hits, rests, and the step it is on (Euclidean
    /// Rhythm; G21). In Phase mode the hand is the input's phase; in Clock
    /// mode the step the module counts, which it publishes as `step`.
    Euclid {
        /// The phase input.
        input: &'static str,
        /// The choice parameter that is Phase (0) or Clock (1).
        source: &'static str,
        /// The display value of the step it is on, counted from 1.
        step: &'static str,
        /// The pattern, from the module's own Euclidean function.
        pattern: StepPattern,
    },
}

impl RingForm {
    /// The phase input it draws, if it has one.
    pub fn input(&self) -> Option<&'static str> {
        match *self {
            Self::One { .. } => None,
            Self::Two { input, .. } | Self::Trigger { input, .. } | Self::Euclid { input, .. } => Some(input),
        }
    }

    /// The output phase it draws, if it draws one.
    pub fn output(&self) -> Option<&'static str> {
        match *self {
            Self::One { output, .. } | Self::Two { output, .. } => Some(output),
            Self::Trigger { .. } | Self::Euclid { .. } => None,
        }
    }

    /// The gate output that says whether its phase runs, if it has one.
    pub fn running(&self) -> Option<&'static str> {
        match *self {
            Self::One { running, .. } => running,
            _ => None,
        }
    }
}

/// What a face's archetype needs from its module.
#[derive(Debug, Clone, Copy)]
pub enum FaceDraw {
    /// A response curve computed from the parameters.
    ResponseCurve {
        /// The outputs that have a response, in output order.
        responses: &'static [&'static str],
        /// The magnitude of each response.
        magnitude: Magnitude,
        /// The axis's dB range, bottom and top: what the picture means, so
        /// part of the face, not a token. A line outside it is cut at the
        /// edge (module-faces.md, Past the axis).
        range_db: [f32; 2],
        /// True to draw every response the mode has, as Crossover draws each
        /// band; false to draw each patched output's, and the first when
        /// none is patched, as SVF does (module-faces.md, SVF's responses).
        every_response: bool,
    },
    /// A response measured from an output's spectrum probe, as Spectrum's
    /// face draws it (module-faces.md, Spectrum's face).
    Measured {
        /// The output whose spectrum it draws.
        output: &'static str,
    },
    /// A number line: values on an axis in the ports' units
    /// (module-faces.md, the number line).
    NumberLine {
        /// What it draws.
        form: LineForm,
    },
    /// A phase ring: where a cycle is (module-faces.md, Which phase ring is
    /// which).
    PhaseRing {
        /// What it draws.
        form: RingForm,
    },
    /// Stems on a log time axis: when a sound comes back, and how loud
    /// (module-faces.md, The taps face). Its face reads `time_now`.
    Taps {
        /// The module's own time, from the code its `process` runs.
        time: TapsTime,
        /// The module's own picture of its echoes.
        stems: TapsStems,
        /// Its words, through the panel's spoken path, from the same
        /// reading as a readout.
        line: super::PanelText,
        /// The time axis's ends in seconds, logarithmic: what the picture
        /// means, so part of the face, not a token.
        axis: [f32; 2],
        /// True for a face whose picture follows the tempo, the Delay's. It
        /// does two jobs: it draws beat ticks at the tempo, and it puts the
        /// tempo and the quarter notes in a bar in the picture's cache key,
        /// which also picks the faces a tempo ramp fills again on the live
        /// frames. A module whose time follows the tempo but draws no ticks
        /// needs a flag of its own, or its picture would not follow a ramp
        /// (module-faces.md, The taps face, Drawing).
        beats: bool,
        /// True when its stems can hang below the axis, as the All-Pass's
        /// do: its axis sits at the plot's middle at every setting, so the
        /// picture does not jump when a level changes sign.
        signed: bool,
        /// Where each choice of a choice handle sits, for a face whose
        /// handle twins a choice, as the Delay's Note does.
        choice_place: Option<ChoicePlace>,
    },
}

impl PartialEq for FaceDraw {
    /// Compares the visible form. Function addresses are not stable
    /// identities across codegen units, as for a shape's sampler.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::ResponseCurve {
                    responses: a,
                    range_db: ar,
                    every_response: ae,
                    ..
                },
                Self::ResponseCurve {
                    responses: b,
                    range_db: br,
                    every_response: be,
                    ..
                },
            ) => a == b && ar == br && ae == be,
            (Self::Measured { output: a }, Self::Measured { output: b }) => a == b,
            (Self::PhaseRing { form: a }, Self::PhaseRing { form: b }) => {
                std::mem::discriminant(a) == std::mem::discriminant(b)
                    && a.input() == b.input()
                    && a.output() == b.output()
                    && a.running() == b.running()
            }
            (Self::NumberLine { form: a }, Self::NumberLine { form: b }) => {
                std::mem::discriminant(a) == std::mem::discriminant(b)
                    && a.inputs() == b.inputs()
                    && a.output() == b.output()
            }
            (
                Self::Taps {
                    axis: a,
                    beats: ab,
                    signed: sa,
                    choice_place: ac,
                    ..
                },
                Self::Taps {
                    axis: b,
                    beats: bb,
                    signed: sb,
                    choice_place: bc,
                    ..
                },
            ) => a == b && ab == bb && sa == sb && ac.is_some() == bc.is_some(),
            // Every variant named, so a new one fails to build here until
            // it says how it compares.
            (
                Self::ResponseCurve { .. }
                | Self::Measured { .. }
                | Self::NumberLine { .. }
                | Self::PhaseRing { .. }
                | Self::Taps { .. },
                _,
            ) => false,
        }
    }
}

impl Eq for FaceDraw {}

impl FaceSpec {
    /// The output a measured face draws, read from its probe.
    pub const fn measured_output(&self) -> Option<&'static str> {
        match self.draws {
            FaceDraw::Measured { output } => Some(output),
            FaceDraw::ResponseCurve { .. }
            | FaceDraw::NumberLine { .. }
            | FaceDraw::PhaseRing { .. }
            | FaceDraw::Taps { .. } => None,
        }
    }

    /// The outputs whose response a computed curve draws; none for a
    /// measured face.
    pub const fn responses(&self) -> &'static [&'static str] {
        match self.draws {
            FaceDraw::ResponseCurve { responses, .. } => responses,
            FaceDraw::Measured { .. }
            | FaceDraw::NumberLine { .. }
            | FaceDraw::PhaseRing { .. }
            | FaceDraw::Taps { .. } => &[],
        }
    }

    /// Every parameter a handle edits, in handle order.
    pub fn handle_params(&self) -> impl Iterator<Item = &'static str> + use<> {
        let handles: &'static [Handle] = self.handles;
        handles.iter().flat_map(Handle::params)
    }
}
