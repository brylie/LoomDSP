//! Pitch Quantiser (MT-PITCH-02): snaps a pitch to the nearest note of a
//! scale, the patch's active one or the module's own
//! (`docs/design/p2-modules.md`, Pitch quantiser).
//!
//! The snapping itself is `loom_theory::snap`, in cents, in `f64`. This
//! module keeps the note it holds and the band around it: the input must
//! pass the midpoint to a neighbour by 10% of their gap before the note
//! moves, so a slow or noisy input never flickers. It also says what a
//! reset, a key change, a tuning change, an empty scale, and an input that
//! is not a number do.

use super::{CLASSES, EVERY_CLASS};
use loom_core::scale::{Scale, Tuning};
use loom_core::signal::{EdgeDetector, trigger};
use loom_core::{
    Channels, DataDefault, DataKind, DataSlotSpec, LaneKind, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions,
    ParamSpec, PatternSpec, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_theory::snap::{self, Note, cents_of_pitch};

/// The own scale's one lane starts with every class in.
static OWN_DEFAULT: [&[usize]; 1] = [&EVERY_CLASS];

/// `loom.pitch.quantise`: snaps a pitch to the nearest note of a scale.
pub static QUANTISE: ModuleDescriptor = ModuleDescriptor {
    id: "loom.pitch.quantise",
    version: 1,
    name: "Pitch Quantiser",
    category: "Pitch",
    family: loom_core::Family::NotesAndPitch,
    description: "Snaps a pitch to the nearest note of a scale: the patch scale, or its own. It holds a note until the input is clearly nearer another, and gives a pulse when the note changes.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            signal: SignalType::Pitch,
            description: "The pitch to snap.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "trigger",
            label: "Trigger",
            signal: SignalType::Gate,
            description: "In On trigger mode, each rising edge snaps the input and holds it.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Downmix,
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            signal: SignalType::Pitch,
            description: "The snapped pitch, a note of the scale. With no note in the scale, the input as it is.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "changed",
            label: "Changed",
            signal: SignalType::Gate,
            description: "Gives a one-sample pulse when the output moves to another note.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Continuous: the output follows the input. On trigger: the input is snapped and held on each trigger.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Continuous", "On trigger"]),
        ParamSpec {
            name: "scale",
            label: "Scale",
            description: "Patch follows the patch's active scale. Own uses this module's own scale, over the patch tuning.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shapes_graph()
        .patch_scale()
        .choices(&["Patch", "Own"]),
        ParamSpec {
            name: "root",
            label: "Root",
            description: "Where the module's own scale starts counting, as a step of the tuning. It does not move the notes.",
            min: 0.0,
            max: (CLASSES - 1) as f32,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Quantiser::new())),
    panel: Panel::new(6, 4, &[Widget::select(0, 0, "mode"), Widget::select(0, 2, "scale")]),
    displays: &[],
    data: &[DataSlotSpec {
        name: "scale",
        label: "Scale notes",
        description: "The module's own scale, used when Scale is Own: one cell per step of the tuning. A cell that is on puts that step in the scale. It starts with every note on.",
        kind: DataKind::Pattern(PatternSpec {
            lanes: &[LaneKind::Gates],
            steps: CLASSES,
            attributes: false,
        }),
        saved: true,
        default: DataDefault::Gates(&OWN_DEFAULT),
    }],
    roles: &[],
};

/// Parameter indices.
const MODE: usize = QUANTISE.param_index("mode").unwrap();
const SCALE: usize = QUANTISE.param_index("scale").unwrap();
const ROOT: usize = QUANTISE.param_index("root").unwrap();

/// The `scale` data slot.
const SCALE_DATA: usize = QUANTISE.data_index("scale").unwrap();

/// How far past the midpoint the input must go, as a share of the gap.
const HYSTERESIS: f64 = 0.1;

/// Whether the next snap with no note held fires `changed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    /// After a reset: a reset never makes a sound by itself.
    Quiet,
    /// After an empty scale: the first note fires.
    Fire,
    /// After a tuning change: it fires if the pitch moved.
    FireIfMoved,
}

/// The band around `note` in cents: the input moves the note only below its
/// first value or above its second. Each side uses its own gap.
fn band(tuning: &Tuning, scale: Scale, note: Note) -> (f64, f64) {
    let at = note.cents(tuning);
    let down = snap::below(tuning, scale, note).map_or(f64::NEG_INFINITY, |below| {
        let below = below.cents(tuning);
        (below + at) / 2.0 - HYSTERESIS * (at - below)
    });
    let up = snap::above(tuning, scale, note).map_or(f64::INFINITY, |above| {
        let above = above.cents(tuning);
        (above + at) / 2.0 + HYSTERESIS * (above - at)
    });
    (down, up)
}

/// State for `loom.pitch.quantise`.
#[derive(Clone)]
struct Quantiser {
    /// On trigger mode, from the parameter; modulation can override it.
    on_trigger: bool,
    /// Own scale, rather than the patch's.
    own: bool,
    /// The own scale's root.
    root: u8,
    trigger_in: EdgeDetector,
    /// The note held, if any.
    note: Option<Note>,
    /// The band around the note, in cents.
    band: (f64, f64),
    /// The scale the band was built for, fitted to the tuning.
    scale: Scale,
    /// The tuning of the last call; `None` before the first.
    tuning: Option<Tuning>,
    /// The output now.
    out: f32,
    /// Whether a frame ran since the last reset.
    started: bool,
    /// What the next snap with no note fires.
    pending: Pending,
}

impl Quantiser {
    fn new() -> Self {
        Self {
            on_trigger: false,
            own: false,
            root: 0,
            trigger_in: EdgeDetector::new(),
            note: None,
            band: (f64::NEG_INFINITY, f64::INFINITY),
            scale: Scale::CHROMATIC,
            tuning: None,
            out: 0.0,
            started: false,
            pending: Pending::Quiet,
        }
    }

    /// The module's own scale for this call, from its data and root. A slot
    /// at its default has every class in; a missing lane has none.
    fn own_scale(&self, io: &PortIo<'_>, count: usize) -> Scale {
        let root = self.root.min((count - 1) as u8);
        if io.data_is_default(SCALE_DATA) {
            return Scale::new(root, u64::MAX).fit(count);
        }
        let pattern = io.pattern(SCALE_DATA);
        let bits = (0..CLASSES).fold(0u64, |bits, class| {
            bits | (u64::from(pattern.step(0, class).on) << class)
        });
        Scale::new(root, bits).fit(count)
    }

    /// Holds `note` and its band in `scale`, and says whether `changed`
    /// fires: when it differs from the note held, or, with none held, as the
    /// pending rule says.
    fn hold(&mut self, note: Note, tuning: &Tuning, scale: Scale) -> bool {
        let pitch = note.pitch(tuning);
        let fired = match self.note {
            Some(held) => held != note,
            None => match self.pending {
                Pending::Quiet => false,
                Pending::Fire => true,
                Pending::FireIfMoved => pitch != self.out,
            },
        };
        self.note = Some(note);
        self.band = band(tuning, scale, note);
        self.scale = scale;
        self.out = pitch;
        fired
    }

    /// Snaps `x` to the plain nearest note, the lower one on a tie, with no
    /// hysteresis: the first frame, a trigger, a re-snap. With no note in the
    /// scale, the output is the input and the note is forgotten. An input
    /// that is not a number holds the output, or passes through before the
    /// first note.
    fn snap(&mut self, x: f32, tuning: &Tuning, scale: Scale) -> bool {
        if scale.fit(tuning.count()).bits() == 0 {
            self.forget(Pending::Fire);
            self.out = x;
            self.scale = scale;
            return false;
        }
        let Some(note) = snap::nearest(tuning, scale, cents_of_pitch(x)) else {
            // Not a number: hold the output, or pass the input through
            // before the first note since the reset.
            if self.note.is_none() && self.pending == Pending::Quiet {
                self.out = x;
            }
            return false;
        };
        self.hold(note, tuning, scale)
    }

    /// Continuous mode: hysteresis against the held note's neighbours.
    fn follow(&mut self, x: f32, tuning: &Tuning, scale: Scale) -> bool {
        let Some(held) = self.note else {
            return self.snap(x, tuning, scale);
        };
        if !x.is_finite() {
            return false;
        }
        if scale != self.scale {
            if snap::contains(tuning, scale, held) {
                // The note stays, against its new neighbours.
                self.band = band(tuning, scale, held);
                self.scale = scale;
            } else {
                return self.snap(x, tuning, scale);
            }
        }
        let cents = cents_of_pitch(x);
        if cents < self.band.0 || cents > self.band.1 {
            self.snap(x, tuning, scale)
        } else {
            false
        }
    }

    /// Lets go of the note; the next snap is a first-frame snap that fires
    /// as `pending` says. While the scale is empty, its first note fires,
    /// whatever else changes meanwhile.
    fn forget(&mut self, pending: Pending) {
        let empty = self.note.is_none() && self.pending == Pending::Fire;
        if !empty {
            self.pending = pending;
        }
        self.note = None;
    }
}

impl Module for Quantiser {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let tuning = *ctx.tuning();
        if self.tuning.is_some_and(|last| last != tuning) {
            self.forget(Pending::FireIfMoved);
        }
        self.tuning = Some(tuning);
        let count = tuning.count();
        let own = self.own.then(|| self.own_scale(io, count));
        let mode = io.param(MODE);
        let ([input, trigger_in], [out, changed]) = io.split::<2, 2>();
        for i in 0..out.len() {
            let on_trigger = mode.map_or(i, self.on_trigger, |value| value >= 0.5);
            let scale = own.unwrap_or_else(|| ctx.scale_at(i).scale.fit(count));
            // The edge is read on every frame, so a mode change finds it in
            // step.
            let edge = self.trigger_in.rising(trigger_in[i]);
            let fired = if !self.started || (on_trigger && edge) {
                self.snap(input[i], &tuning, scale)
            } else if on_trigger {
                false
            } else if scale.bits() == 0 {
                // An empty scale passes the input through.
                self.snap(input[i], &tuning, scale)
            } else {
                self.follow(input[i], &tuning, scale)
            };
            self.started = true;
            out[i] = self.out;
            changed[i] = trigger(fired);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            MODE => self.on_trigger = value >= 0.5,
            SCALE => self.own = value >= 0.5,
            ROOT => self.root = value.round().clamp(0.0, (CLASSES - 1) as f32) as u8,
            _ => {}
        }
    }

    fn reset(&mut self) {
        let (on_trigger, own, root) = (self.on_trigger, self.own, self.root);
        *self = Self::new();
        (self.on_trigger, self.own, self.root) = (on_trigger, own, root);
    }
}

#[cfg(test)]
mod tests;
