//! Note Variation (MT-NOTE-05): small random changes to each note: whether
//! it plays, how late it starts, its velocity, and its pitch in scale steps
//! (`docs/design/note-effects.md`, Note variation).
//!
//! It runs once per voice: its inputs are `Downmix`, so a note bundle makes
//! the engine copy it (note effects, rule 4). Each copy draws from its own
//! four seeded streams, so two voices of one bundle vary apart (rule 7).
//!
//! A late note waits in a small queue of output times. The queue is a fixed
//! array, so nothing is allocated while the module runs.

use crate::pitch::{own_scale, own_scale_slot, scale_param, step_pitch};
use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::scale::Scale;
use kudelma_core::signal::{EdgeDetector, GateReader, hold_finite};
use kudelma_core::{
    Channels, Module, ModuleDescriptor, ModuleRole, Panel, ParamOptions, ParamSpec, PortDefault, PortIo, PortRange,
    PortSpec, ProcessContext, SignalType, Widget, data_index, input_index, output_index, param_index,
};
use kudelma_dsp::random::Rng;

/// The most notes that wait at once. A note that would be one more does not
/// play (note effects, Note variation).
pub(crate) const WAITING: usize = 32;

/// A `Downmix` input of Note Variation.
const fn input(
    name: &'static str,
    label: &'static str,
    description: &'static str,
    signal: SignalType,
    default: f32,
    range: PortRange,
) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default: PortDefault::Value(default),
        range,
        channels: Channels::Downmix,
    }
}

/// An output of Note Variation.
const fn output(name: &'static str, label: &'static str, description: &'static str, signal: SignalType) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// A share of 0 to 1, shown as a percent.
const fn share(name: &'static str, label: &'static str, description: &'static str, default: f32) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 1.0,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .percent()
}

/// `core.note.variation` (MT-NOTE-05): small random changes to each note.
pub static VARIATION: ModuleDescriptor = ModuleDescriptor {
    id: "core.note.variation",
    version: 1,
    name: "Note Variation",
    category: "Note",
    family: kudelma_core::Family::NotesAndPitch,
    description: "Small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch.",
    inputs: &[
        input(
            "pitch",
            "Pitch",
            "The pitch of each note. 0 is middle C.",
            SignalType::Pitch,
            0.0,
            PortRange::Signal,
        ),
        input(
            "gate",
            "Gate",
            "Each rise is a note, varied when it rises.",
            SignalType::Gate,
            0.0,
            PortRange::Signal,
        ),
        input(
            "velocity",
            "Velocity",
            "The velocity of each note.",
            SignalType::Modulation,
            1.0,
            PortRange::Span(0.0, 1.0),
        ),
        input(
            "reset",
            "Reset",
            "A rising edge starts the random choices again from the seed. With no cable, the transport's return to bar 1 resets it.",
            SignalType::Gate,
            0.0,
            PortRange::Signal,
        )
        .with_default(PortDefault::TransportReset),
    ],
    outputs: &[
        output(
            "pitch",
            "Pitch",
            "The input pitch, moved by the note's scale steps.",
            SignalType::Pitch,
        ),
        output(
            "gate",
            "Gate",
            "High while a note that plays sounds, late by its delay.",
            SignalType::Gate,
        ),
        output(
            "velocity",
            "Velocity",
            "The input velocity, lowered by the note's share.",
            SignalType::Modulation,
        ),
    ],
    params: &[
        share("chance", "Chance", "How likely each note is to play.", 1.0),
        ParamSpec {
            name: "delay",
            label: "Delay",
            description: "Each note starts up to this much later.",
            min: 0.0,
            max: 0.25,
            default: 0.0,
            unit: "s",
            options: ParamOptions::DEFAULT,
        }
        .time(),
        share(
            "velocity",
            "Velocity",
            "Lowers each note's velocity by up to this share.",
            0.25,
        ),
        ParamSpec {
            name: "scale_steps",
            label: "Scale steps",
            description: "Moves each note by up to this many notes of the scale, up or down.",
            min: 0.0,
            max: 7.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer(),
        seed_param("Picks the sequence of changes. The same seed plays the same way each time."),
        scale_param(
            "Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning.",
        ),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Variation::new(config.sample_rate))),
    panel: Panel::new(
        19,
        9,
        &[
            Widget::face(0, 0, 19, 6, &picture::VARIATION_FACE),
            Widget::knob(0, 6, "chance"),
            Widget::knob(3, 6, "delay"),
            Widget::knob(6, 6, "velocity"),
            Widget::number(9, 6, "scale_steps").wide(5),
            Widget::number(14, 6, "seed"),
        ],
    ),
    displays: &[],
    data: &[own_scale_slot(
        "The module's own scale, used when Scale is Own, with one cell per step of the tuning and every note on to start.",
    )],
    roles: &[],
};

/// Note variation's streams: lanes 0 to 3 are chance, delay, velocity, and
/// pitch (`docs/design/note-effects.md`, Note variation).
pub(crate) const VARIATION_STREAMS: Streams = Streams::of(&VARIATION, 4);

/// One note that plays, in output time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Waiting {
    /// The frame its gate rises at.
    start: u64,
    /// The frame its gate falls at, once its input has fallen.
    end: Option<u64>,
    /// How late it is, in frames.
    delay: u64,
}

/// The most a note is late, in seconds.
const MAX_DELAY: f32 = 0.25;

/// What one note's four draws change about it.
#[derive(Clone, Copy, Debug)]
struct Change {
    /// Whether it plays.
    plays: bool,
    /// How late it is, in frames.
    delay: u64,
    /// What its velocity is multiplied by.
    factor: f32,
    /// How many scale steps it moves.
    step: i32,
}

impl Change {
    /// The change from the draws for chance, delay, velocity, and pitch, and
    /// the four amounts in the same order.
    fn new(draws: [f32; 4], [chance, delay, velocity, steps]: [f32; 4], sample_rate: f32) -> Self {
        let steps = steps.round().clamp(0.0, 7.0) as i32;
        // Each whole move from −steps to +steps is equally likely.
        let span = 2 * steps + 1;
        Self {
            plays: draws[0] < chance,
            delay: (f64::from(draws[1]) * f64::from(delay.clamp(0.0, MAX_DELAY)) * f64::from(sample_rate)).round()
                as u64,
            factor: 1.0 - velocity.clamp(0.0, 1.0) * draws[2],
            step: ((draws[3] * span as f32) as i32).min(span - 1) - steps,
        }
    }
}

/// One voice of Note Variation.
#[derive(Clone)]
struct Variation {
    sample_rate: f32,
    gate: GateReader,
    reset_in: EdgeDetector,
    /// The streams for chance, delay, velocity, and pitch, in that order.
    streams: [Rng; 4],
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// The seed the streams last started from.
    active: u32,
    /// The voice and side the streams last started for.
    channel: usize,
    /// The stored chance, delay, velocity, and scale steps.
    amounts: [f32; 4],
    /// The module's own scale, rather than the patch's.
    own: bool,
    /// The frames since the last reset.
    now: u64,
    /// The notes that play, oldest first, in a ring of `WAITING`. The first
    /// is sounding when `sounding` is set.
    queue: [Waiting; WAITING],
    head: usize,
    len: usize,
    sounding: bool,
    /// Whether the input's note now plays, so its fall ends a waiting note.
    input_plays: bool,
    /// The gate output on the frame before, for the one-sample low.
    was_high: bool,
    /// The latest note's pitch move, as a pitch, and velocity factor.
    offset: f64,
    factor: f32,
    /// The latest finite pitch and velocity (note effects, rule 6).
    pitch: f32,
    velocity: f32,
}

impl Variation {
    const PITCH_IN: usize = input_index!(VARIATION, "pitch");
    const GATE_IN: usize = input_index!(VARIATION, "gate");
    const VELOCITY_IN: usize = input_index!(VARIATION, "velocity");
    const RESET_IN: usize = input_index!(VARIATION, "reset");
    const PITCH_OUT: usize = output_index!(VARIATION, "pitch");
    const GATE_OUT: usize = output_index!(VARIATION, "gate");
    const VELOCITY_OUT: usize = output_index!(VARIATION, "velocity");
    const CHANCE: usize = param_index!(VARIATION, "chance");
    const DELAY: usize = param_index!(VARIATION, "delay");
    const VELOCITY: usize = param_index!(VARIATION, "velocity");
    const SCALE_STEPS: usize = param_index!(VARIATION, "scale_steps");
    const SEED: usize = param_index!(VARIATION, "seed");
    const SCALE: usize = param_index!(VARIATION, "scale");
    const SCALE_DATA: usize = data_index!(VARIATION, "scale");
    /// The four amounts, in the order of `amounts`.
    const AMOUNTS: [usize; 4] = [Self::CHANCE, Self::DELAY, Self::VELOCITY, Self::SCALE_STEPS];

    /// The fixed value an unpatched input reads (ADR-0043), so the held
    /// pitch and velocity start from the descriptor and not a literal.
    #[expect(
        clippy::panic,
        reason = "the descriptor is fixed, so this panics on every call or on none, and every test that makes the module calls it, so a wrong one never reaches a patch"
    )]
    const fn port_default(port: usize) -> f32 {
        match VARIATION.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("Note Variation's inputs have fixed-value defaults"),
        }
    }

    /// A voice with every parameter at its default and no note.
    fn new(sample_rate: f32) -> Self {
        let mut variation = Self {
            sample_rate,
            gate: GateReader::new(),
            reset_in: EdgeDetector::new(),
            streams: std::array::from_fn(|_| VARIATION_STREAMS.rng(1, 0, 0)),
            seed: 1,
            active: 1,
            channel: 0,
            amounts: Self::AMOUNTS.map(|index| VARIATION.params[index].default),
            own: false,
            now: 0,
            queue: [Waiting::default(); WAITING],
            head: 0,
            len: 0,
            sounding: false,
            input_plays: false,
            was_high: false,
            offset: 0.0,
            factor: 1.0,
            pitch: Self::port_default(Self::PITCH_IN),
            velocity: Self::port_default(Self::VELOCITY_IN),
        };
        variation.restart(1);
        variation
    }

    /// Amount `n` of `AMOUNTS`, with a non-finite value read as its default
    /// (note effects, rule 6).
    fn amount(n: usize, value: f32) -> f32 {
        if value.is_finite() {
            value
        } else {
            VARIATION.params[Self::AMOUNTS[n]].default
        }
    }

    /// Starts the four streams again from `seed`.
    fn restart(&mut self, seed: u32) {
        for (number, rng) in self.streams.iter_mut().enumerate() {
            *rng = VARIATION_STREAMS.rng(seed, self.channel, number as u32);
        }
    }

    /// The note at `n` places after the oldest.
    fn at(&mut self, n: usize) -> &mut Waiting {
        &mut self.queue[(self.head + n) % WAITING]
    }

    /// The pitch move for a note of `pitch` (a pitch) by `steps` scale steps.
    fn moved(ctx: &ProcessContext<'_>, own: Option<Scale>, frame: usize, pitch: f32, steps: i32) -> f64 {
        if steps == 0 || !pitch.is_finite() {
            return 0.0;
        }
        let tuning = ctx.tuning();
        let scale = own.unwrap_or_else(|| ctx.scale_at(frame).scale.fit(tuning.count()));
        let pitch = f64::from(pitch);
        step_pitch(tuning, scale, pitch, steps) - pitch
    }

    /// A new note rises on the input at `frame`: draws its four numbers, and
    /// queues it when it plays.
    fn rise(&mut self, ctx: &ProcessContext<'_>, own: Option<Scale>, frame: usize, pitch: f32, amounts: [f32; 4]) {
        let draws: [f32; 4] = std::array::from_fn(|n| self.streams[n].draw());
        let change = Change::new(draws, amounts, self.sample_rate);
        self.input_plays = change.plays && self.len < WAITING;
        if !self.input_plays {
            return;
        }
        self.offset = Self::moved(ctx, own, frame, pitch, change.step);
        self.factor = change.factor;
        let delay = change.delay;
        let len = self.len;
        *self.at(len) = Waiting {
            start: self.now + delay,
            end: None,
            delay,
        };
        self.len += 1;
    }

    /// The input's note falls: the note it queued ends as late as it started.
    fn fall(&mut self) {
        if self.input_plays && self.len > 0 {
            let now = self.now;
            let last = self.len - 1;
            let note = self.at(last);
            note.end = Some(now + note.delay);
        }
        self.input_plays = false;
    }

    /// The gate output on this frame, after ending and starting notes.
    fn gate_now(&mut self) -> bool {
        let now = self.now;
        if self.sounding {
            let end = self.at(0).end;
            if end.is_some_and(|end| end <= now) {
                self.pop();
            }
        }
        if !self.sounding && self.len > 0 && self.at(0).start <= now {
            if self.was_high {
                // The note before sounded on the last frame: this frame is
                // its low sample, and the new note starts on the next.
                return false;
            }
            self.sounding = true;
            // A note always lasts at least one sample.
            let note = self.at(0);
            note.end = note.end.map(|end| end.max(now + 1));
        } else if self.sounding && self.len > 1 && self.at(1).start <= now {
            // A later note is due while this one sounds: it ends here.
            self.pop();
            return false;
        }
        self.sounding
    }

    /// Takes the oldest note off the queue.
    fn pop(&mut self) {
        self.head = (self.head + 1) % WAITING;
        self.len -= 1;
        self.sounding = false;
    }
}

impl Module for Variation {
    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = (ctx.voice() - 1) * 2 + ctx.channel();
        if self.channel != channel {
            self.channel = channel;
            self.restart(self.active);
        }
        let count = ctx.tuning().count();
        let own = self.own.then(|| own_scale(io, Self::SCALE_DATA, count));
        let seed = io.param(Self::SEED);
        let params = Self::AMOUNTS.map(|index| io.param(index));
        for frame in 0..io.frames() {
            let next = seed.map_or(frame, self.seed, seed_from);
            if self.reset_in.rising(io.input(Self::RESET_IN)[frame]) || next != self.active {
                self.active = next;
                self.restart(next);
            }
            let pitch = io.input(Self::PITCH_IN)[frame];
            if pitch.is_finite() {
                self.pitch = pitch;
            }
            let velocity = io.input(Self::VELOCITY_IN)[frame];
            if velocity.is_finite() {
                self.velocity = velocity;
            }
            let (pitch, velocity) = (self.pitch, self.velocity);
            let was_high = self.gate.is_high();
            let high = self.gate.read(io.input(Self::GATE_IN)[frame]);
            if high && !was_high {
                let amounts = std::array::from_fn(|n| Self::amount(n, params[n].at_or(frame, self.amounts[n])));
                self.rise(ctx, own, frame, pitch, amounts);
            } else if !high && was_high {
                self.fall();
            }
            let gate = self.gate_now();
            self.was_high = gate;
            self.now += 1;
            io.output(Self::PITCH_OUT)[frame] = if self.offset == 0.0 {
                pitch
            } else {
                hold_finite((f64::from(pitch) + self.offset) as f32)
            };
            io.output(Self::GATE_OUT)[frame] = if gate { 1.0 } else { 0.0 };
            io.output(Self::VELOCITY_OUT)[frame] = if self.factor == 1.0 {
                velocity
            } else {
                (velocity * self.factor).clamp(0.0, 1.0)
            };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::SEED {
            self.seed = seed_from(value);
            self.active = self.seed;
            self.restart(self.seed);
        } else if index == Self::SCALE {
            self.own = value >= 0.5;
        } else if let Some(slot) = Self::AMOUNTS.iter().position(|&amount| amount == index) {
            self.amounts[slot] = value;
        }
    }

    fn reset(&mut self) {
        let fresh = Self::new(self.sample_rate);
        *self = Self {
            seed: self.seed,
            active: self.active,
            channel: self.channel,
            amounts: self.amounts,
            own: self.own,
            ..fresh
        };
        self.restart(self.active);
    }

    /// Takes the running state of another instance, then starts the streams
    /// again from the seed for this copy's voice and side (stereo spec,
    /// rule 27).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        *self = other.clone();
        self.restart(self.active);
        true
    }
}

pub(crate) mod picture;
#[cfg(test)]
mod tests;
