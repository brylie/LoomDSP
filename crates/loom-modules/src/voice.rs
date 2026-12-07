//! Bundle routing. Spec: `docs/design/polyphony.md`.

#[cfg(test)]
mod tests;

use crate::rand::{VOICE_SPREAD_STREAM, seed_from, seed_param, stream};
use loom_core::signal::{GateReader, hold_finite};
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    ParamOptions, ParamRange, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_rt::Smoothed;

/// The `voices` parameter that the note sources share: how many output voices
/// the module has, starting at `default`. It shapes the graph, so it is not
/// modulated. Every source starts at 1 voice except Chord, at 8 (polyphony,
/// rule 12).
pub(crate) const fn voices_param(default: f32) -> ParamSpec {
    ParamSpec {
        name: "voices",
        label: "Voices",
        description: "Number of simultaneous voices.",
        min: 1.0,
        max: 16.0,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .shapes_graph()
}

/// The `mode` parameter that the note sources share (polyphony spec, rule
/// 20), starting at `default`, one of [`OLDEST`] and [`LEGATO`]. Its choices
/// are filtered by the voice count (ADR-0030).
pub(crate) const fn mode_param(default: f32) -> ParamSpec {
    ParamSpec {
        name: "mode",
        label: "Mode",
        description: "How notes steal voices, or how a single voice articulates notes.",
        min: 0.0,
        max: 3.0,
        default,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .choices(&["Oldest", "Quietest", "Legato", "Retrigger"])
    .choices_by_count("voices", 2)
}

/// The `mode` value of Oldest: Chord's default.
pub(crate) const OLDEST: f32 = 0.0;

/// The `mode` value of Legato: the default of the sources that start at one
/// voice.
pub(crate) const LEGATO: f32 = 2.0;

/// Maps a stored `mode` choice to the allocator's mode. Stored values stay
/// stable; the allocator falls back when a mode does not fit the voice count.
pub(crate) fn allocator_mode(value: usize) -> loom_dsp::voice::Mode {
    use loom_dsp::voice::Mode;
    match value {
        0 => Mode::Oldest,
        1 => Mode::Quietest,
        3 => Mode::Retrigger,
        _ => Mode::Legato,
    }
}

/// One voice of an input read as one value: the mean of a stereo voice's two
/// sides, or its only side. Kept as exactly `left * 0.5 + right * 0.5`: it
/// cannot overflow, so it is finite exactly when both sides are.
pub(crate) fn stereo_mean(io: &PortIo<'_>, port: usize, voice: usize, frame: usize) -> f32 {
    let left = io.voice_input(port, voice, 0)[frame];
    if io.input_width(port).sides == 2 {
        left * 0.5 + io.voice_input(port, voice, 1)[frame] * 0.5
    } else {
        left
    }
}

/// `loom.voice.merge`: sums, averages, or selects a voice from a bundle.
pub static MERGE: ModuleDescriptor = ModuleDescriptor {
    id: "loom.voice.merge",
    version: 1,
    name: "Voice Merge",
    category: "Voice",
    family: loom_core::Family::LevelAndRouting,
    description: "Sums or averages voices, or follows one voice selected by its gate.",
    inputs: &[
        PortSpec {
            name: "in",
            label: "In",
            description: "The voices to merge.",
            signal: SignalType::Audio,
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Voices,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            description: "Which voices are playing. A gate edge updates the selected voice.",
            signal: SignalType::Gate,
            default: PortDefault::Value(1.0),
            range: PortRange::Signal,
            channels: Channels::Voices,
        },
    ],
    outputs: &[
        PortSpec {
            name: "out",
            label: "Out",
            description: "The merged signal, with the input's stereo sides.",
            signal: SignalType::Audio,
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            description: "High while the voice Out follows is playing. In Sum and Average, while any voice plays.",
            signal: SignalType::Gate,
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::PerChannel,
        },
    ],
    params: &[
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Sum or average all voices, or select the last, lowest, or highest playing voice.",
            min: 0.0,
            max: 4.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Sum", "Average", "Last", "Lowest", "Highest"]),
        ParamSpec {
            name: "handoff",
            label: "Gate hand-off",
            description: "When the selected voice changes between held voices: keep the gate high, or drop it for one sample so an envelope starts again.",
            min: 0.0,
            max: 1.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Legato", "Retrigger"])
        .shown_when("mode", &[2, 3, 4]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Merge::default())),
    panel: Panel::new(6, 4, &[Widget::select(0, 0, "mode"), Widget::select(0, 2, "handoff")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Gate history and the selection held between edges.
#[derive(Clone, Default)]
struct Merge {
    /// Each input voice's gate, read with the gate thresholds (ADR-0068).
    gates: [GateReader; 16],
    order: [u64; 16],
    clock: u64,
    selected: usize,
    mode: usize,
    previous_mode: Option<usize>,
    /// The `handoff` choice as last set: 0 Legato, 1 Retrigger.
    handoff: usize,
    /// In Retrigger and a selection mode, the voice chosen on the frame
    /// before and whether its gate was high then. `None` until a frame in
    /// those settings establishes it: after a reset, from Sum or Average,
    /// and in Legato (polyphony.md, Retrigger on a voice hand-off).
    previous_choice: Option<(usize, bool)>,
}

impl Merge {
    const IN: usize = MERGE.input_index("in").unwrap();
    const GATE_IN: usize = MERGE.input_index("gate").unwrap();
    const OUT: usize = MERGE.output_index("out").unwrap();
    const GATE_OUT: usize = MERGE.output_index("gate").unwrap();
    const MODE: usize = MERGE.param_index("mode").unwrap();
    const HANDOFF: usize = MERGE.param_index("handoff").unwrap();

    /// True when `candidate` should replace `previous` in Lowest (mode 3) or
    /// Highest (mode 4). A non-finite value never wins over a finite one
    /// (#794); between finite values the strict comparison keeps the lower
    /// voice index on a tie.
    fn better(mode: usize, candidate: f32, previous: f32) -> bool {
        match (candidate.is_finite(), previous.is_finite()) {
            (false, _) => false,
            (true, false) => true,
            (true, true) if mode == 3 => candidate < previous,
            (true, true) => candidate > previous,
        }
    }

    /// One voice's gate, its two stereo sides combined by maximum. `f32::max`
    /// keeps the other side when one is NaN.
    fn gate(io: &PortIo<'_>, voice: usize, frame: usize) -> f32 {
        io.voice_input(Self::GATE_IN, voice, 0)[frame].max(io.voice_input(Self::GATE_IN, voice, 1)[frame])
    }

    /// Compares stereo voices by their mean while retaining their two sides.
    fn value(io: &PortIo<'_>, voice: usize, frame: usize) -> f32 {
        stereo_mean(io, Self::IN, voice, frame)
    }
}

impl Module for Merge {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let voices = io.input_width(Self::IN).voices;
        let sides = io.output_width(Self::OUT).sides;
        let mode = io.param(Self::MODE);
        let handoff = io.param(Self::HANDOFF);
        let selected_removed = self.selected >= voices;
        self.selected = self.selected.min(voices - 1);
        // Removed voices have no gate history if the bundle later grows again.
        self.gates[voices..].fill(GateReader::new());
        self.order[voices..].fill(0);
        for frame in 0..io.frames() {
            let mode = mode.map_or(frame, self.mode, |value| value.round().clamp(0.0, 4.0) as usize);
            let retrigger = handoff.map_or(frame, self.handoff, |value| value.round().clamp(0.0, 1.0) as usize) == 1;
            let mut edge = (frame == 0 && selected_removed) || self.previous_mode != Some(mode);
            self.previous_mode = Some(mode);
            // Simultaneous rises share an age, so ties retain the lowest index.
            self.clock = self.clock.wrapping_add(1);
            for voice in 0..voices {
                let was_high = self.gates[voice].is_high();
                let high = self.gates[voice].read(Self::gate(io, voice, frame));
                if high != was_high {
                    edge = true;
                    if high {
                        self.order[voice] = self.clock;
                    }
                }
            }
            if edge && mode >= 2 {
                let mut picked = None;
                for voice in 0..voices {
                    if !self.gates[voice].is_high() {
                        continue;
                    }
                    let wins = picked.is_none_or(|previous| match mode {
                        2 => self.order[voice] > self.order[previous],
                        _ => Self::better(mode, Self::value(io, voice, frame), Self::value(io, previous, frame)),
                    });
                    if wins {
                        picked = Some(voice);
                    }
                }
                if let Some(picked) = picked {
                    self.selected = picked;
                }
            }
            for side in 0..sides {
                let value = if mode <= 1 {
                    let mut sum = 0.0;
                    for voice in 0..voices {
                        sum += io.voice_input(Self::IN, voice, side)[frame];
                    }
                    if mode == 1 { sum / voices as f32 } else { sum }
                } else {
                    io.voice_input(Self::IN, self.selected, side)[frame]
                };
                io.voice_output(Self::OUT, 0, side)[frame] = value;
            }
            // The selection above is already made for this frame, so in
            // Legato a hand-off between held voices has no low sample. In
            // Retrigger, a move from a voice that was high on the frame before
            // to another high voice writes exactly 0 for this one frame, while
            // `out` already carries the new voice.
            let choice = (mode >= 2 && retrigger).then(|| (self.selected, self.gates[self.selected].is_high()));
            let handed_off = matches!(
                (self.previous_choice, choice),
                (Some((before, true)), Some((now, true))) if before != now
            );
            self.previous_choice = choice;
            let gate = if handed_off {
                0.0
            } else if mode <= 1 {
                (1..voices).fold(Self::gate(io, 0, frame), |high, voice| {
                    high.max(Self::gate(io, voice, frame))
                })
            } else {
                Self::gate(io, self.selected, frame)
            };
            for side in 0..io.output_width(Self::GATE_OUT).sides {
                io.voice_output(Self::GATE_OUT, 0, side)[frame] = gate;
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::MODE {
            self.mode = value.round().clamp(0.0, 4.0) as usize;
        } else if index == Self::HANDOFF {
            self.handoff = value.round().clamp(0.0, 1.0) as usize;
        }
    }

    fn reset(&mut self) {
        *self = Self {
            mode: self.mode,
            handoff: self.handoff,
            ..Self::default()
        };
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }
}

/// One of Voice split's outputs: one voice, with the input's stereo sides.
const fn split_out(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        description,
        signal: SignalType::Audio,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// `loom.voice.split` (MT-VOICE-02): the voices of a bundle as separate
/// outputs.
pub static SPLIT: ModuleDescriptor = ModuleDescriptor {
    id: "loom.voice.split",
    version: 1,
    name: "Voice Split",
    category: "Voice",
    family: loom_core::Family::LevelAndRouting,
    description: "Takes the voices of a bundle out on separate outputs, from voice First on. For the two sides of a \
                  stereo cable, use Split.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        description: "The voices to take apart.",
        signal: SignalType::Audio,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::Voices,
    }],
    outputs: &[
        split_out(
            "out1",
            "Out 1",
            "The voice First names. Past the input's last voice it is 0, the input's unpatched value.",
        ),
        split_out(
            "out2",
            "Out 2",
            "The voice after Out 1's. Past the input's last voice it is 0, the input's unpatched value.",
        ),
        split_out(
            "out3",
            "Out 3",
            "The voice after Out 2's. Past the input's last voice it is 0, the input's unpatched value.",
        ),
        split_out(
            "out4",
            "Out 4",
            "The voice after Out 3's. Past the input's last voice it is 0, the input's unpatched value.",
        ),
        split_out(
            "out5",
            "Out 5",
            "The voice after Out 4's. Past the input's last voice it is 0, the input's unpatched value.",
        ),
        split_out(
            "out6",
            "Out 6",
            "The voice after Out 5's. Past the input's last voice it is 0, the input's unpatched value.",
        ),
        split_out(
            "out7",
            "Out 7",
            "The voice after Out 6's. Past the input's last voice it is 0, the input's unpatched value.",
        ),
        split_out(
            "out8",
            "Out 8",
            "The voice after Out 7's. Past the input's last voice it is 0, the input's unpatched value.",
        ),
    ],
    params: &[ParamSpec {
        name: "first",
        label: "First",
        description: "The voice on Out 1. Each output after it carries the next voice.",
        min: 1.0,
        max: 16.0,
        default: 1.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()],
    role: ModuleRole::Dsp(|_| Box::new(Split { first: 1 })),
    panel: Panel::new(5, 2, &[Widget::number(0, 0, "first")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// State for `loom.voice.split`: only the knob's `first`.
#[derive(Clone)]
struct Split {
    /// The voice on `out1`, from 1.
    first: usize,
}

impl Split {
    const IN: usize = SPLIT.input_index("in").unwrap();
    const FIRST: usize = SPLIT.param_index("first").unwrap();
    const OUTS: [usize; 8] = [
        SPLIT.output_index("out1").unwrap(),
        SPLIT.output_index("out2").unwrap(),
        SPLIT.output_index("out3").unwrap(),
        SPLIT.output_index("out4").unwrap(),
        SPLIT.output_index("out5").unwrap(),
        SPLIT.output_index("out6").unwrap(),
        SPLIT.output_index("out7").unwrap(),
        SPLIT.output_index("out8").unwrap(),
    ];
    /// What an output past the input's last voice holds: `in`'s declared
    /// default (ADR-0043).
    const DEFAULT: f32 = match SPLIT.inputs[Self::IN].default {
        PortDefault::Value(value) => value,
        _ => panic!("Voice split's `in` has a fixed-value default"),
    };

    /// A value of `first` as a whole voice number from 1 to 16.
    fn first_from(value: f32) -> usize {
        value.round().clamp(1.0, loom_dsp::voice::MAX_VOICES as f32) as usize
    }
}

impl Module for Split {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // Checked before any `voice_input` call, which fans a one-voice cable
        // out to every voice: a mono cable is voice 1 only.
        let voices = io.input_width(Self::IN).voices;
        let first = io.param(Self::FIRST);
        for frame in 0..io.frames() {
            let start = first.map_or(frame, self.first, Self::first_from).saturating_sub(1);
            for (k, &port) in Self::OUTS.iter().enumerate() {
                let voice = start.saturating_add(k);
                for side in 0..io.output_width(port).sides {
                    let value = if voice < voices {
                        io.voice_input(Self::IN, voice, side)[frame]
                    } else {
                        Self::DEFAULT
                    };
                    io.voice_output(port, 0, side)[frame] = value;
                }
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::FIRST {
            self.first = Self::first_from(value);
        }
    }
}

/// The control ranges of Voice spread's `amount`, from the smallest up
/// (`docs/design/control-ranges.md`). The finest one sets a detune of a few
/// cents: 10 cents on a pitch cable is about 0.00083.
pub const SPREAD_RANGES: &[ParamRange] = &[
    ParamRange::new(-0.01, 0.01),
    ParamRange::new(-0.1, 0.1),
    ParamRange::new(-1.0, 1.0),
    ParamRange::new(-10.0, 10.0),
];

/// The range a new Voice spread starts with: ±1 octave on a pitch cable, so a
/// Spread just added to a pitch path stays safe.
pub const SPREAD_DEFAULT_RANGE: ParamRange = ParamRange::new(-0.1, 0.1);

/// `loom.voice.spread` (MT-VOICE-03): a different offset for each voice from
/// one control.
pub static SPREAD: ModuleDescriptor = ModuleDescriptor {
    id: "loom.voice.spread",
    version: 1,
    name: "Voice Spread",
    category: "Voice",
    family: loom_core::Family::LevelAndRouting,
    description: "Gives each voice its own offset from one control. On a one-voice cable it does nothing.",
    inputs: &[PortSpec {
        name: "in",
        label: "In",
        description: "The signal to offset. Each voice gets its own offset.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    outputs: &[PortSpec {
        name: "out",
        label: "Out",
        description: "The input plus this voice's offset times the amount.",
        signal: SignalType::Modulation,
        default: PortDefault::Value(0.0),
        range: PortRange::Signal,
        channels: Channels::PerChannel,
    }],
    params: &[
        ParamSpec {
            name: "amount",
            label: "Amount",
            description: "How far apart the voices are. Each voice adds its offset times this amount.",
            min: -10.0,
            max: 10.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .smooth(0.005)
        .ranges(SPREAD_RANGES, SPREAD_DEFAULT_RANGE),
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Even spreads the voices from minus to plus the amount, Series steps them from 0 up to the \
                          amount, and Random gives each voice a fixed random offset, from minus to plus the amount.",
            min: 0.0,
            max: 2.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Even", "Series", "Random"]),
        seed_param("Picks the offsets in Random mode. The same seed gives the same offsets.").shown_when("mode", &[2]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Spread::new(config))),
    panel: Panel::new(9, 3, &[Widget::select(0, 0, "mode"), Widget::knob(6, 0, "amount")]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// How Voice spread places the voices.
#[derive(Clone, Copy, PartialEq, Debug)]
enum SpreadMode {
    /// Evenly from -1 to 1, as the stack's spread.
    Even,
    /// From 0 up to 1.
    Series,
    /// A seeded draw from -1 to 1 for each voice.
    Random,
}

impl SpreadMode {
    /// The mode a value of the `mode` parameter names. A value out of range is
    /// Even, so it cannot panic.
    fn from_value(value: f32) -> Self {
        match value.round() as i32 {
            1 => Self::Series,
            2 => Self::Random,
            _ => Self::Even,
        }
    }
}

/// The offsets of one voice in each mode, and what they were computed from.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Offsets {
    /// The voice, from 1. 0 until the first call fills the cache.
    voice: usize,
    /// The voice count.
    count: usize,
    /// The rounded seed the Random offset came from.
    seed: u32,
    even: f32,
    series: f32,
    random: f32,
}

impl Offsets {
    /// The offsets of voice `voice` of `count` at `seed` (polyphony spec,
    /// Voice spread). Every mode gives 0 at one voice.
    fn new(voice: usize, count: usize, seed: u32) -> Self {
        let index = voice.saturating_sub(1);
        let (even, series, random) = if count <= 1 {
            (0.0, 0.0, 0.0)
        } else {
            (
                loom_dsp::blend::spread_offset(index as u32, count as u32),
                index as f32 / (count - 1) as f32,
                Self::random(index, seed),
            )
        };
        Self {
            voice,
            count,
            seed,
            even,
            series,
            random,
        }
    }

    /// The Random offset of the zero-based voice `index`: the first draw of its
    /// own stream, from -1 up to 1. The side bit stays 0, so both sides of a
    /// voice draw the same offset (ADR-0045).
    fn random(index: usize, seed: u32) -> f32 {
        2.0 * stream(seed, index.min(15) * 2, VOICE_SPREAD_STREAM).draw() - 1.0
    }

    /// The offset `mode` uses.
    fn get(&self, mode: SpreadMode) -> f32 {
        match mode {
            SpreadMode::Even => self.even,
            SpreadMode::Series => self.series,
            SpreadMode::Random => self.random,
        }
    }
}

/// State for `loom.voice.spread`.
#[derive(Clone)]
struct Spread {
    amount: Smoothed,
    mode: SpreadMode,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// This voice's offsets, filled again when the voice, the count, or the
    /// rounded seed changes.
    offsets: Offsets,
}

impl Spread {
    const AMOUNT: usize = SPREAD.param_index("amount").unwrap();
    const MODE: usize = SPREAD.param_index("mode").unwrap();
    const SEED: usize = SPREAD.param_index("seed").unwrap();

    /// A module with every parameter at its default. The cache starts at voice
    /// 0, which no copy has, so the first call fills it.
    fn new(config: &ModuleConfig) -> Self {
        let amount = &SPREAD.params[Self::AMOUNT];
        Self {
            amount: Smoothed::new(amount.default, config.sample_rate, amount.options.smooth_seconds),
            mode: SpreadMode::Even,
            seed: 1,
            offsets: Offsets {
                voice: 0,
                ..Offsets::new(1, 1, 1)
            },
        }
    }
}

impl Module for Spread {
    /// Takes the running state of another instance as it is. Its offsets come
    /// from the seed and the voice, not the side, so a new right side already
    /// agrees with its left side (ADR-0045).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (voice, count) = (ctx.voice(), ctx.voice_count());
        if voice != self.offsets.voice || count != self.offsets.count {
            self.offsets = Offsets::new(voice, count, self.offsets.seed);
        }
        let amount_param = io.param(Self::AMOUNT);
        let mode_param = io.param(Self::MODE);
        let seed_param = io.param(Self::SEED);
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input.iter()).enumerate() {
            let seed = seed_param.map_or(i, self.seed, seed_from);
            if seed != self.offsets.seed {
                self.offsets = Offsets::new(voice, count, seed);
            }
            // The smoother ticks on every frame in every mode, so a glide takes
            // the same time at any block size.
            let amount = amount_param.at_or(i, self.amount.tick());
            let offset = self
                .offsets
                .get(mode_param.map_or(i, self.mode, SpreadMode::from_value));
            *out = if offset == 0.0 {
                x
            } else if x.is_finite() {
                hold_finite(x + amount * offset)
            } else {
                x + amount * offset
            };
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::AMOUNT => self.amount.set_target(value),
            Self::MODE => self.mode = SpreadMode::from_value(value),
            Self::SEED => self.seed = seed_from(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        if index == Self::AMOUNT {
            self.amount.gliding()
        } else {
            None
        }
    }

    /// Snaps the amount to its target (live patching spec, rule 7).
    fn reset(&mut self) {
        let target = self.amount.target();
        self.amount.reset(target);
    }
}

/// What an output voice that never had a note writes for its pitch, on Note
/// input and Voice assigner alike, so the two sources agree on an unused voice.
pub(crate) const UNUSED_PITCH: f32 = -0.5;

/// A `Voices` port of Voice assigner or Chord.
pub(crate) const fn assign_port(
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
        channels: Channels::Voices,
    }
}

/// The five outputs every note source writes per voice (polyphony, rule 28),
/// in Voice assigner's words, which Chord shares.
pub(crate) const VOICE_OUTPUTS: [PortSpec; 5] = [
    assign_port(
        "pitch",
        "Pitch",
        "The pitch of this voice's note. 0 is middle C.",
        SignalType::Pitch,
        0.0,
        PortRange::Signal,
    ),
    assign_port(
        "gate",
        "Gate",
        "High while this voice holds a note.",
        SignalType::Gate,
        0.0,
        PortRange::Signal,
    ),
    assign_port(
        "velocity",
        "Velocity",
        "The velocity of this voice's note, from 0 to 1.",
        SignalType::Modulation,
        0.0,
        PortRange::Span(0.0, 1.0),
    ),
    assign_port(
        "pressure",
        "Pressure",
        "The pressure of this voice's note, from 0 to 1.",
        SignalType::Modulation,
        0.0,
        PortRange::Span(0.0, 1.0),
    ),
    assign_port(
        "timbre",
        "Timbre",
        "The timbre of this voice's note, from 0 to 1.",
        SignalType::Modulation,
        0.0,
        PortRange::Span(0.0, 1.0),
    ),
];

/// `loom.voice.assign` (MT-VOICE-04): gives notes from any source to this
/// module's own voices, with unison. Spec: `docs/design/polyphony.md`, Voice
/// assigner.
pub static ASSIGN: ModuleDescriptor = ModuleDescriptor {
    id: "loom.voice.assign",
    version: 1,
    name: "Voice Assigner",
    category: "Voice",
    family: loom_core::Family::LevelAndRouting,
    description: "Gives notes from any source to this module's own voices, with unison.",
    inputs: &[
        assign_port(
            "pitch",
            "Pitch",
            "The pitch of each input voice's note. 0 is middle C.",
            SignalType::Pitch,
            0.0,
            PortRange::Signal,
        ),
        assign_port(
            "gate",
            "Gate",
            "Each rising edge starts a note on this input voice. Nothing plays without a cable here.",
            SignalType::Gate,
            0.0,
            PortRange::Signal,
        ),
        assign_port(
            "velocity",
            "Velocity",
            "The velocity of each input voice's note, from 0 to 1.",
            SignalType::Modulation,
            1.0,
            PortRange::Span(0.0, 1.0),
        ),
        assign_port(
            "pressure",
            "Pressure",
            "The pressure of each input voice's note, from 0 to 1. It follows the note while it sounds.",
            SignalType::Modulation,
            0.0,
            PortRange::Span(0.0, 1.0),
        ),
        assign_port(
            "timbre",
            "Timbre",
            "The timbre of each input voice's note, from 0 to 1. It follows the note while it sounds.",
            SignalType::Modulation,
            0.0,
            PortRange::Span(0.0, 1.0),
        ),
        assign_port(
            "level",
            "Level",
            "The loudness of each output voice, patched back from its envelope, for Quietest stealing.",
            SignalType::Modulation,
            0.0,
            PortRange::Signal,
        ),
    ],
    outputs: &VOICE_OUTPUTS,
    params: &[
        voices_param(1.0),
        mode_param(LEGATO),
        ParamSpec {
            name: "unison",
            label: "Unison",
            description: "How many voices each note plays.",
            min: 1.0,
            max: 4.0,
            default: 1.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .shown_when("mode", &[0, 1]),
    ],
    role: ModuleRole::Dsp(|_| Box::new(Assign::default())),
    panel: Panel::new(
        9,
        6,
        &[
            Widget::select(0, 0, "mode"),
            Widget::number(0, 2, "voices").wide(6),
            Widget::light(6, 0, "gate"),
            Widget::number(0, 4, "unison").wide(6),
        ],
    ),
    displays: &[DisplaySpec {
        name: "gate",
        label: "Gate",
        description: "Lit while a note is held.",
        kind: DisplayKind::Level,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// An input voice's latest finite note values.
#[derive(Clone, Copy)]
struct Values {
    pitch: f32,
    velocity: f32,
    pressure: f32,
    timbre: f32,
}

/// Voice assigner's state, all fixed-size (hard rule 1).
#[derive(Clone)]
struct Assign {
    allocator: loom_dsp::voice::Allocator,
    /// Each input voice's gate, read with the gate thresholds (ADR-0068):
    /// whether it was high on the last frame.
    gates: [GateReader; loom_dsp::voice::MAX_VOICES],
    /// Each input voice's latest finite values, held after its note-off.
    last: [Values; loom_dsp::voice::MAX_VOICES],
    mode: usize,
    unison: usize,
}

impl Default for Assign {
    fn default() -> Self {
        Self {
            allocator: loom_dsp::voice::Allocator::default(),
            gates: [GateReader::new(); loom_dsp::voice::MAX_VOICES],
            last: [Self::DEFAULTS; loom_dsp::voice::MAX_VOICES],
            mode: ASSIGN.params[Self::MODE].default as usize,
            unison: ASSIGN.params[Self::UNISON].default as usize,
        }
    }
}

impl Assign {
    const PITCH_IN: usize = ASSIGN.input_index("pitch").unwrap();
    const GATE_IN: usize = ASSIGN.input_index("gate").unwrap();
    const VELOCITY_IN: usize = ASSIGN.input_index("velocity").unwrap();
    const PRESSURE_IN: usize = ASSIGN.input_index("pressure").unwrap();
    const TIMBRE_IN: usize = ASSIGN.input_index("timbre").unwrap();
    const LEVEL_IN: usize = ASSIGN.input_index("level").unwrap();
    const PITCH_OUT: usize = ASSIGN.output_index("pitch").unwrap();
    const GATE_OUT: usize = ASSIGN.output_index("gate").unwrap();
    const VELOCITY_OUT: usize = ASSIGN.output_index("velocity").unwrap();
    const PRESSURE_OUT: usize = ASSIGN.output_index("pressure").unwrap();
    const TIMBRE_OUT: usize = ASSIGN.output_index("timbre").unwrap();
    const MODE: usize = ASSIGN.param_index("mode").unwrap();
    const UNISON: usize = ASSIGN.param_index("unison").unwrap();
    /// The inputs that set how many input voices can play (rule 4). `level`
    /// is indexed by output voice, so it does not count.
    const NOTE_INPUTS: [usize; 5] = [
        Self::PITCH_IN,
        Self::GATE_IN,
        Self::VELOCITY_IN,
        Self::PRESSURE_IN,
        Self::TIMBRE_IN,
    ];
    /// The note inputs' declared defaults (ADR-0043), never literals.
    const DEFAULTS: Values = Values {
        pitch: Self::port_default(Self::PITCH_IN),
        velocity: Self::port_default(Self::VELOCITY_IN),
        pressure: Self::port_default(Self::PRESSURE_IN),
        timbre: Self::port_default(Self::TIMBRE_IN),
    };

    /// An input's fixed-value default.
    const fn port_default(port: usize) -> f32 {
        match ASSIGN.inputs[port].default {
            PortDefault::Value(value) => value,
            _ => panic!("Voice assigner's inputs have fixed-value defaults"),
        }
    }

    /// A `unison` value as a voice count from 1 to 4. NaN gives the default
    /// of 1, since `NaN as usize` would quietly give 0.
    fn unison_from(value: f32) -> usize {
        if value.is_nan() {
            1
        } else {
            value.round().clamp(1.0, 4.0) as usize
        }
    }

    /// A `mode` value as a stored choice from 0 to 3.
    fn mode_from(value: f32) -> usize {
        if value.is_nan() {
            ASSIGN.params[Self::MODE].default as usize
        } else {
            value.round().clamp(0.0, 3.0) as usize
        }
    }

    /// Input voice `voice`'s note, from its latest finite values.
    fn note(&self, voice: usize) -> loom_dsp::voice::Note {
        let values = self.last[voice];
        loom_dsp::voice::Note {
            id: loom_dsp::voice::NoteId(voice as u64),
            pitch: values.pitch,
            velocity: values.velocity,
            pressure: values.pressure,
            timbre: values.timbre,
        }
    }
}

impl Module for Assign {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        use loom_dsp::voice::MAX_VOICES;
        // Capped so a broken width rule loses a voice instead of panicking.
        let capacity = io.output_width(Self::PITCH_OUT).voices.clamp(1, MAX_VOICES);
        let inputs = Self::NOTE_INPUTS
            .iter()
            .map(|&port| io.input_width(port).voices)
            .max()
            .unwrap_or(1)
            .clamp(1, MAX_VOICES);
        let mode = io.param(Self::MODE);
        let unison = io.param(Self::UNISON);
        let level_patched = !io.uses_default(Self::LEVEL_IN);
        for frame in 0..io.frames() {
            let mode = mode.map_or(frame, self.mode, Self::mode_from);
            let unison = unison.map_or(frame, self.unison, Self::unison_from);
            self.allocator.configure(capacity, allocator_mode(mode), unison);
            let mut levels = [0.0; MAX_VOICES];
            for (voice, level) in levels[..capacity].iter_mut().enumerate() {
                *level = stereo_mean(io, Self::LEVEL_IN, voice, frame);
            }
            self.allocator.begin_frame(level_patched.then_some(&levels[..capacity]));
            let mut rises = [false; MAX_VOICES];
            let mut falls = [false; MAX_VOICES];
            if frame == 0 {
                // Input voices a narrower cable dropped release their notes.
                for voice in inputs..MAX_VOICES {
                    falls[voice] = self.gates[voice].is_high();
                    self.gates[voice].reset();
                }
            }
            for voice in 0..inputs {
                let gate =
                    io.voice_input(Self::GATE_IN, voice, 0)[frame].max(io.voice_input(Self::GATE_IN, voice, 1)[frame]);
                let was_high = self.gates[voice].is_high();
                let high = self.gates[voice].read(gate);
                rises[voice] = high && !was_high;
                falls[voice] = !high && was_high;
                let values = &mut self.last[voice];
                for (port, value) in [
                    (Self::PITCH_IN, &mut values.pitch),
                    (Self::VELOCITY_IN, &mut values.velocity),
                    (Self::PRESSURE_IN, &mut values.pressure),
                    (Self::TIMBRE_IN, &mut values.timbre),
                ] {
                    let read = stereo_mean(io, port, voice, frame);
                    if read.is_finite() {
                        *value = read;
                    }
                }
            }
            // Note-offs first, so an ending note frees its voice for a new one.
            for voice in (0..MAX_VOICES).filter(|&v| falls[v]) {
                self.allocator.note_off(loom_dsp::voice::NoteId(voice as u64));
            }
            for voice in (0..inputs).filter(|&v| rises[v]) {
                self.allocator.note_on(self.note(voice));
            }
            // A stolen note's voice is no longer held, so this changes nothing there.
            for voice in (0..inputs).filter(|&v| self.gates[v].is_high()) {
                self.allocator.update_note(self.note(voice));
            }
            for (voice, state) in self.allocator.voices().iter().enumerate() {
                let note = state.note;
                io.voice_output(Self::PITCH_OUT, voice, 0)[frame] = note.map_or(UNUSED_PITCH, |note| note.pitch);
                io.voice_output(Self::GATE_OUT, voice, 0)[frame] = if state.gate { 1.0 } else { 0.0 };
                io.voice_output(Self::VELOCITY_OUT, voice, 0)[frame] = note.map_or(0.0, |note| note.velocity);
                io.voice_output(Self::PRESSURE_OUT, voice, 0)[frame] = note.map_or(0.0, |note| note.pressure);
                io.voice_output(Self::TIMBRE_OUT, voice, 0)[frame] = note.map_or(0.0, |note| note.timbre);
            }
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode = Self::mode_from(value),
            Self::UNISON => self.unison = Self::unison_from(value),
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.allocator.reset();
        self.gates = [GateReader::new(); loom_dsp::voice::MAX_VOICES];
        self.last = [Self::DEFAULTS; loom_dsp::voice::MAX_VOICES];
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = if self.allocator.voices().iter().any(|voice| voice.gate) {
            1.0
        } else {
            0.0
        };
    }
}
