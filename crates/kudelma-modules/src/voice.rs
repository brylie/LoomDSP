//! Bundle routing. Spec: `docs/design/polyphony.md`.

mod parts;
pub mod rows;
#[cfg(test)]
mod tests;

pub use parts::PARTS;

use self::rows::VoiceRows;
use crate::note::stream::{NotePorts, NoteReader, NoteValues, NoteWriter};
use crate::rand::{Streams, seed_from, seed_param};
use kudelma_core::signal::{GateReader, hold_finite};
use kudelma_core::{
    Channels, DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor,
    ModuleRole, Panel, ParamOptions, ParamRange, ParamSpec, PortDefault, PortIo, PortRange, PortSpec, ProcessContext,
    SignalType, Widget, display_index, input_index, output_index, param_index,
};
use kudelma_dsp::random::Drift;
use kudelma_rt::Smoothed;

/// The `voices` parameter that the note sources share: how many output voices
/// the module has, starting at `default`. It shapes the graph, so it is not
/// modulated. Every source starts at 1 voice except Chord and the note effects
/// that play several notes at once, at 8 (polyphony, rule 12).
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
pub(crate) fn allocator_mode(value: usize) -> kudelma_dsp::voice::Mode {
    use kudelma_dsp::voice::Mode;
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

/// Voice Merge's face: which voices are held, and which of them Out
/// carries (module-faces.md, The voice cells).
static MERGE_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    kind: kudelma_core::FaceKind::Voices,
    handles: &[],
    reads: &[],
    mode: Some("mode"),
    draws: kudelma_core::FaceDraw::Voices(rows::VOICES),
};

/// `core.voice.merge`: sums, averages, or selects a voice from a bundle.
pub static MERGE: ModuleDescriptor = ModuleDescriptor {
    id: "core.voice.merge",
    version: 1,
    name: "Voice Merge",
    category: "Voice",
    family: kudelma_core::Family::LevelAndRouting,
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
            name: "hand_off",
            label: "Hand-off",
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
    panel: Panel::new(12, 8, &[
            Widget::face(0, 0, 12, 5, &MERGE_FACE),
            Widget::select(0, 5, "mode"),
            Widget::select(6, 5, "hand_off"),
        ]),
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
    /// The `hand_off` choice as last set: 0 Legato, 1 Retrigger.
    handoff: usize,
    /// In Retrigger and a selection mode, the voice chosen on the frame
    /// before and whether its gate was high then. `None` until a frame in
    /// those settings establishes it: after a reset, from Sum or Average,
    /// and in Legato (polyphony.md, Retrigger on a voice hand-off).
    previous_choice: Option<(usize, bool)>,
    /// What the tile's picture reads: each voice, and which go to `out`.
    rows: VoiceRows,
}

impl Merge {
    const IN: usize = input_index!(MERGE, "in");
    const GATE_IN: usize = input_index!(MERGE, "gate");
    const OUT: usize = output_index!(MERGE, "out");
    const GATE_OUT: usize = output_index!(MERGE, "gate");
    const MODE: usize = param_index!(MERGE, "mode");
    const HANDOFF: usize = param_index!(MERGE, "hand_off");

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
        self.rows.set_count(voices);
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
                        self.rows.start(voice, f32::NAN);
                    } else {
                        self.rows.end(voice);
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
            self.rows.set_followed(match mode {
                0 => kudelma_core::Followed::Sum,
                1 => kudelma_core::Followed::Average,
                _ => kudelma_core::Followed::One(self.selected),
            });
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
        self.rows.clear();
        *self = Self {
            mode: self.mode,
            handoff: self.handoff,
            rows: self.rows,
            ..Self::default()
        };
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn readout_version(&self) -> u32 {
        self.rows.version()
    }

    fn readout(&self, words: &mut [u32]) {
        self.rows.write(words);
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

/// `core.voice.split` (MT-VOICE-02): the voices of a bundle as separate
/// outputs.
pub static SPLIT: ModuleDescriptor = ModuleDescriptor {
    id: "core.voice.split",
    version: 1,
    name: "Voice Split",
    category: "Voice",
    family: kudelma_core::Family::LevelAndRouting,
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
    role: ModuleRole::Dsp(|_| Box::new(Split::new())),
    panel: Panel::new(
        12,
        7,
        &[
            // It takes its place from the outputs, so it stands with First
            // here, where it does not push that row off its centre.
            Widget::face(4, 0, 0, 0, &SPLIT_FACE),
            Widget::number(4, 0, "first"),
            Widget::readout_text(0, 4, 12, "voices", split_text).high(3).in_well(2),
        ],
    )
    .beside_ports(),
    displays: &[
        DisplaySpec {
            name: "first",
            label: "First voice",
            description: "The voice on Out 1 now, counted from 1.",
            kind: DisplayKind::Level,
            range: VOICE_RANGE,
            text: None,
        },
        DisplaySpec {
            name: "voices",
            label: "Voices in",
            description: "How many voices the cable into In carries. It is 1 with no cable.",
            kind: DisplayKind::Level,
            range: VOICE_RANGE,
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// How many outputs Voice split has.
pub const SPLIT_OUTPUTS: usize = 8;

/// The voice that output `output`, from 0, carries, counted from 1, when
/// `out1` carries voice `first` and the cable has `voices`: what
/// [`SPLIT`] sends and what its lamps say. `None` past the last voice.
pub fn split_voice(first: usize, voices: usize, output: usize) -> Option<usize> {
    let voice = first.max(1).saturating_add(output);
    (voice <= voices).then_some(voice)
}

/// The range of a display that is a voice's number or a number of voices.
const VOICE_RANGE: DisplayRange = DisplayRange {
    min: 1.0,
    max: kudelma_dsp::voice::MAX_VOICES as f32,
    unit: "",
    format: DisplayFormat::Number { decimals: 0 },
};

/// Voice Split's face: beside each output, the number of the voice it
/// carries (module-faces.md, Voice numbers in the lamps).
static SPLIT_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    kind: kudelma_core::FaceKind::Lamps,
    handles: &[],
    reads: &["first", "voices"],
    mode: None,
    draws: kudelma_core::FaceDraw::Lamps(kudelma_core::LampsDraw {
        outputs: true,
        first: 0,
        cells: kudelma_core::LampCells::Voices(SPLIT_OUTPUTS),
        lit: kudelma_core::LampLit::Voices {
            first: "first",
            count: "voices",
        },
        fade: None,
        noun: "voices",
        words: kudelma_core::LampWords::Voices,
        off: None,
        names: true,
    }),
};

/// `count` whole numbers from `first` in words: "3", "3 and 4", "3 to 6".
pub fn run_words(first: usize, count: usize) -> String {
    let last = first + count.max(1) - 1;
    match count {
        0 | 1 => first.to_string(),
        2 => format!("{first} and {last}"),
        _ => format!("{first} to {last}"),
    }
}

/// The first voice and the number of voices that Voice Split shows, or `None`
/// before its first reading.
fn shown_split(read: &kudelma_core::PanelRead<'_>) -> Option<(usize, usize)> {
    let whole = |index: usize| read.displays.get(index).map(|value| value.round().max(0.0) as usize);
    whole(Split::SHOWN_FIRST)
        .zip(whole(Split::SHOWN_VOICES))
        .filter(|(first, voices)| *first > 0 && *voices > 0)
}

/// The two lines in Voice Split's well: how many voices come in, "In: 4
/// voices", and which outputs carry which, "Out 1 and 2 carry 3 and 4".
fn split_text(read: &kudelma_core::PanelRead<'_>) -> String {
    let Some((first, voices)) = shown_split(read) else {
        return String::new();
    };
    let carried = (0..SPLIT_OUTPUTS)
        .filter(|&output| split_voice(first, voices, output).is_some())
        .count();
    let s = if voices == 1 { "" } else { "s" };
    let carried = match carried {
        0 => "No voice on any output".to_string(),
        1 => format!("Out 1 carries {first}"),
        _ => format!("Out {} carry {}", run_words(1, carried), run_words(first, carried)),
    };
    format!("In: {voices} voice{s}\n{carried}")
}

/// State for `core.voice.split`: the knob's `first`, and what it shows.
#[derive(Clone)]
struct Split {
    /// The voice on `out1`, from 1.
    first: usize,
    /// The one used on the last frame, which an assignment can move.
    used: usize,
    /// How many voices the cable into `in` carries.
    voices: usize,
}

impl Split {
    const IN: usize = input_index!(SPLIT, "in");
    const FIRST: usize = param_index!(SPLIT, "first");
    const SHOWN_FIRST: usize = display_index!(SPLIT, "first");
    const SHOWN_VOICES: usize = display_index!(SPLIT, "voices");
    const OUTS: [usize; SPLIT_OUTPUTS] = [
        output_index!(SPLIT, "out1"),
        output_index!(SPLIT, "out2"),
        output_index!(SPLIT, "out3"),
        output_index!(SPLIT, "out4"),
        output_index!(SPLIT, "out5"),
        output_index!(SPLIT, "out6"),
        output_index!(SPLIT, "out7"),
        output_index!(SPLIT, "out8"),
    ];
    /// What an output past the input's last voice holds: `in`'s declared
    /// default (ADR-0043).
    const DEFAULT: f32 = match SPLIT.inputs[Self::IN].default {
        PortDefault::Value(value) => value,
        _ => panic!("Voice split's `in` has a fixed-value default"),
    };

    /// At the parameter's default, with no cable.
    fn new() -> Self {
        Self {
            first: 1,
            used: 1,
            voices: 1,
        }
    }

    /// A value of `first` as a whole voice number from 1 to 16.
    fn first_from(value: f32) -> usize {
        value.round().clamp(1.0, kudelma_dsp::voice::MAX_VOICES as f32) as usize
    }
}

impl Module for Split {
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // Checked before any `voice_input` call, which fans a one-voice cable
        // out to every voice: a mono cable is voice 1 only.
        let voices = io.input_width(Self::IN).voices;
        self.voices = voices;
        let first = io.param(Self::FIRST);
        for frame in 0..io.frames() {
            self.used = first.map_or(frame, self.first, Self::first_from);
            for (k, &port) in Self::OUTS.iter().enumerate() {
                let voice = split_voice(self.used, voices, k);
                for side in 0..io.output_width(port).sides {
                    let value = voice.map_or(Self::DEFAULT, |voice| io.voice_input(Self::IN, voice - 1, side)[frame]);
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

    fn displays(&self, values: &mut [f32]) {
        values[Self::SHOWN_FIRST] = self.used as f32;
        values[Self::SHOWN_VOICES] = self.voices as f32;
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

/// The range a new Voice spread starts with: the finest, ±120 cents on a pitch
/// cable. A Spread just added to a pitch path stays safe, and its starting
/// amount sits a little off the middle of the knob, where it can be seen.
pub const SPREAD_DEFAULT_RANGE: ParamRange = ParamRange::new(-0.01, 0.01);

/// The amount a new Voice spread starts with: about 3.6 cents on a pitch
/// cable, a gentle detune that is heard at once. On other cables it is too
/// small to hear.
pub const SPREAD_DEFAULT_AMOUNT: f32 = 0.0003;

/// `core.voice.spread` (MT-VOICE-03): a different offset for each voice from
/// one control.
pub static SPREAD: ModuleDescriptor = ModuleDescriptor {
    id: "core.voice.spread",
    version: 1,
    name: "Voice Spread",
    category: "Voice",
    family: kudelma_core::Family::LevelAndRouting,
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
            default: SPREAD_DEFAULT_AMOUNT,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .smooth(0.005)
        .ranges(SPREAD_RANGES, SPREAD_DEFAULT_RANGE),
        ParamSpec {
            name: "mode",
            label: "Mode",
            description: "Even spreads the voices from minus to plus the amount, Series steps them from 0 up to the \
                          amount, and Random gives each voice its own random offset, from minus to plus the amount.",
            min: 0.0,
            max: 2.0,
            // Random: each voice gets its own seeded offset, as a detune.
            default: 2.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .integer()
        .choices(&["Even", "Series", "Random"]),
        ParamSpec {
            name: "drift",
            label: "Drift",
            description: "In Random mode, lets each voice's offset wander slowly around its place, by up to this \
                          share of Amount. The Seed picks the wandering.",
            min: 0.0,
            max: 1.0,
            // A little life: with the default Amount, about 1 cent of slow
            // wander, heard as players never quite in tune, not as a detune.
            default: 0.3,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent()
        .smooth(0.01)
        // Random only: Even and Series are for exact places, such as
        // octaves or phases, where a share of a wide Amount would wander far.
        .shown_when("mode", &[2]),
        seed_param("Picks the offsets and each voice's wander in Random mode. The same seed gives the same ones.")
            .shown_when("mode", &[2]),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Spread::new(config))),
    panel: Panel::new(
        12,
        8,
        &[
            Widget::face(0, 0, 12, 5, &SPREAD_FACE),
            Widget::select(0, 5, "mode"),
            Widget::knob(6, 5, "amount"),
            Widget::knob(9, 5, "drift"),
        ],
    ),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Voice Spread's face: a dot for each voice, at the offset it gets, and a
/// handle on Amount (module-faces.md, The voice fan).
static SPREAD_FACE: kudelma_core::FaceSpec = kudelma_core::FaceSpec {
    kind: kudelma_core::FaceKind::Fan,
    handles: &[kudelma_core::Handle::along("amount")],
    reads: &[],
    mode: Some("mode"),
    draws: kudelma_core::FaceDraw::Fan(kudelma_core::FanDraw {
        amount: "amount",
        fan: spread_fan,
    }),
};

/// What Voice Spread's face draws for a cable of `count` voices at the
/// settings `params`.
fn spread_fan(params: &[f32], count: usize) -> kudelma_core::VoiceFan {
    let value = |index: usize| SPREAD.params[index].clamp(params[index]);
    let mode = SpreadMode::from_value(value(Spread::MODE));
    kudelma_core::VoiceFan {
        offsets: spread_offsets(params, count),
        wander: spread_wander(params, count),
        reach: match mode {
            SpreadMode::Series => [0.0, 1.0],
            SpreadMode::Even | SpreadMode::Random => [-1.0, 1.0],
        },
        seed: (mode == SpreadMode::Random).then(|| seed_from(value(Spread::SEED))),
    }
}

/// Voice spread's streams: lane 0 for its Random offsets, lane 1 for each
/// voice's wander.
pub(crate) const SPREAD_STREAMS: Streams = Streams::of(&SPREAD, 2);

/// How long the wander takes from one random place to the next, in seconds
/// (polyphony.md, Voice spread). Fixed: a player who wants it faster
/// assigns an LFO to Amount.
const WANDER_SECONDS: f64 = 2.0;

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
                kudelma_dsp::blend::spread_offset(index as u32, count as u32),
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
        2.0 * SPREAD_STREAMS.rng(seed, index.min(15) * 2, 0).draw() - 1.0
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

/// The offset of each of `count` voices at the settings `params`, before
/// Amount: what [`SPREAD`] uses and what its face draws.
pub fn spread_offsets(params: &[f32], count: usize) -> Vec<f32> {
    let value = |index: usize| SPREAD.params[index].clamp(params[index]);
    let mode = SpreadMode::from_value(value(Spread::MODE));
    let seed = seed_from(value(Spread::SEED));
    (1..=count)
        .map(|voice| Offsets::new(voice, count, seed).get(mode))
        .collect()
}

/// Whether the voices of a cable of `count` wander in `mode`. Only Random
/// wanders: Even and Series keep their exact places. One voice has nothing to
/// spread against, so it never wanders.
fn wanders(mode: SpreadMode, count: usize) -> bool {
    count > 1 && mode == SpreadMode::Random
}

/// How far each of `count` voices may wander from its offset at the settings
/// `params`, before Amount: Drift where the module wanders, and else 0.
pub fn spread_wander(params: &[f32], count: usize) -> f32 {
    let value = |index: usize| SPREAD.params[index].clamp(params[index]);
    if wanders(SpreadMode::from_value(value(Spread::MODE)), count) {
        value(Spread::DRIFT)
    } else {
        0.0
    }
}

/// State for `core.voice.spread`.
#[derive(Clone)]
struct Spread {
    amount: Smoothed,
    mode: SpreadMode,
    /// The knob's base seed. Only `set_param` writes it.
    seed: u32,
    /// This voice's offsets, filled again when the voice, the count, or the
    /// rounded seed changes.
    offsets: Offsets,
    /// How far the offset wanders, as a share of Amount.
    drift: Smoothed,
    /// This voice's slow wander from -1 to 1, seeded from the seed and the
    /// voice, the same on both sides of a stereo voice (ADR-0045).
    wander: Drift,
    /// The sample rate, for a wander made again for a new voice.
    rate: f32,
}

impl Spread {
    const AMOUNT: usize = param_index!(SPREAD, "amount");
    const MODE: usize = param_index!(SPREAD, "mode");
    const SEED: usize = param_index!(SPREAD, "seed");
    const DRIFT: usize = param_index!(SPREAD, "drift");

    /// The wander of the zero-based voice `index` at `seed`: lane 1 of the
    /// module's streams, with the side bit at 0, so both sides agree.
    fn wander(index: usize, seed: u32, rate: f32) -> Drift {
        Drift::new(SPREAD_STREAMS.word(seed, index.min(15) * 2, 1), WANDER_SECONDS, rate)
    }

    /// A module with every parameter at its default. The cache starts at voice
    /// 0, which no copy has, so the first call fills it.
    fn new(config: &ModuleConfig) -> Self {
        let amount = &SPREAD.params[Self::AMOUNT];
        let drift = &SPREAD.params[Self::DRIFT];
        Self {
            amount: Smoothed::new(amount.default, config.sample_rate, amount.options.smooth_seconds),
            mode: SpreadMode::Even,
            seed: 1,
            offsets: Offsets {
                voice: 0,
                ..Offsets::new(1, 1, 1)
            },
            drift: Smoothed::new(drift.default, config.sample_rate, drift.options.smooth_seconds),
            wander: Self::wander(0, 1, config.sample_rate),
            rate: config.sample_rate,
        }
    }
}

impl Module for Spread {
    /// Takes the running state of another instance as it is. Its offsets come
    /// from the seed and the voice, not the side, so a new right side already
    /// agrees with its left side (ADR-0045).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let (voice, count) = (ctx.voice(), ctx.voice_count());
        let seed_param = io.param(Self::SEED);
        // The seed of this call's first frame, so a voice's first offsets and
        // its wander start from the seed in force, as after a reset.
        let first = if io.frames() == 0 {
            self.seed
        } else {
            seed_param.map_or(0, self.seed, seed_from)
        };
        if voice != self.offsets.voice {
            // A new voice wanders on its own path, from its start.
            self.wander = Self::wander(voice.saturating_sub(1), first, self.rate);
        }
        if voice != self.offsets.voice || count != self.offsets.count {
            self.offsets = Offsets::new(voice, count, first);
        }
        let amount_param = io.param(Self::AMOUNT);
        let mode_param = io.param(Self::MODE);
        let drift_param = io.param(Self::DRIFT);
        let ([input], [out]) = io.split::<1, 1>();
        for (i, (out, &x)) in out.iter_mut().zip(input.iter()).enumerate() {
            let seed = seed_param.map_or(i, self.seed, seed_from);
            if seed != self.offsets.seed {
                self.offsets = Offsets::new(voice, count, seed);
                // The wander goes on to where it was moving, then follows
                // the new seed, so a seed change makes no step.
                self.wander
                    .reseed(SPREAD_STREAMS.word(seed, voice.saturating_sub(1).min(15) * 2, 1));
            }
            // The smoothers and the wander tick on every frame in every mode,
            // so a glide takes the same time at any block size.
            let amount = amount_param.at_or(i, self.amount.tick());
            let drift = drift_param.at_or(i, self.drift.tick());
            let wander = self.wander.tick() as f32;
            let mode = mode_param.map_or(i, self.mode, SpreadMode::from_value);
            let place = self.offsets.get(mode);
            // At Drift 0 the offset is the place itself, bit for bit.
            let offset = if wanders(mode, count) {
                place + drift * wander
            } else {
                place
            };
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
            Self::DRIFT => self.drift.set_target(value),
            _ => {}
        }
    }

    fn param_glide(&self, index: usize) -> Option<f32> {
        match index {
            Self::AMOUNT => self.amount.gliding(),
            Self::DRIFT => self.drift.gliding(),
            _ => None,
        }
    }

    /// Snaps the amount and the drift to their targets, and starts the
    /// wander again from the seed (live patching spec, rule 7).
    fn reset(&mut self) {
        let target = self.amount.target();
        self.amount.reset(target);
        let target = self.drift.target();
        self.drift.reset(target);
        self.wander.reset();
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

/// The six note inputs of Voice assigner, which the note effects that are
/// sources share (`docs/design/note-effects.md`, Rules for sources).
pub(crate) const NOTE_INPUTS: [PortSpec; 6] = [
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
];

/// `core.voice.assign` (MT-VOICE-04): gives notes from any source to this
/// module's own voices, with unison. Spec: `docs/design/polyphony.md`, Voice
/// assigner.
pub static ASSIGN: ModuleDescriptor = ModuleDescriptor {
    id: "core.voice.assign",
    version: 1,
    name: "Voice Assigner",
    category: "Voice",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Gives notes from any source to this module's own voices, with unison.",
    inputs: &NOTE_INPUTS,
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
        12,
        3,
        &[
            Widget::select(0, 0, "mode"),
            Widget::number(6, 0, "voices").wide(3),
            Widget::number(9, 0, "unison").wide(3),
            Widget::light(0, 0, "gate").beside("gate"),
        ],
    ),
    displays: &[DisplaySpec {
        name: "gate",
        label: "Gate",
        description: "Lit while a note is held.",
        // A short note can start and end inside one block, so the gate
        // kind latches it.
        kind: DisplayKind::Gate,
        range: DisplayRange::UNIT,
        text: None,
    }],
    data: &[],
    roles: &[],
};

/// Voice assigner's state, all fixed-size (hard rule 1): the shared input
/// and output halves of a note source (`crate::note::stream`).
#[derive(Clone)]
struct Assign {
    reader: NoteReader,
    writer: NoteWriter,
    mode: usize,
    unison: usize,
}

impl Default for Assign {
    fn default() -> Self {
        Self {
            reader: NoteReader::new(Self::DEFAULTS),
            writer: NoteWriter::default(),
            mode: ASSIGN.params[Self::MODE].default as usize,
            unison: ASSIGN.params[Self::UNISON].default as usize,
        }
    }
}

impl Assign {
    const PITCH_IN: usize = input_index!(ASSIGN, "pitch");
    const GATE_IN: usize = input_index!(ASSIGN, "gate");
    const VELOCITY_IN: usize = input_index!(ASSIGN, "velocity");
    const PRESSURE_IN: usize = input_index!(ASSIGN, "pressure");
    const TIMBRE_IN: usize = input_index!(ASSIGN, "timbre");
    const LEVEL_IN: usize = input_index!(ASSIGN, "level");
    const PITCH_OUT: usize = output_index!(ASSIGN, "pitch");
    const GATE_OUT: usize = output_index!(ASSIGN, "gate");
    const VELOCITY_OUT: usize = output_index!(ASSIGN, "velocity");
    const PRESSURE_OUT: usize = output_index!(ASSIGN, "pressure");
    const TIMBRE_OUT: usize = output_index!(ASSIGN, "timbre");
    const MODE: usize = param_index!(ASSIGN, "mode");
    const UNISON: usize = param_index!(ASSIGN, "unison");
    /// The note inputs. `level` is indexed by output voice, so it is not
    /// one of them and does not count toward the input voices (rule 4).
    const NOTE_INPUTS: NotePorts = NotePorts {
        pitch: Self::PITCH_IN,
        gate: Self::GATE_IN,
        velocity: Self::VELOCITY_IN,
        pressure: Self::PRESSURE_IN,
        timbre: Self::TIMBRE_IN,
    };
    /// The note outputs.
    const NOTE_OUTPUTS: NotePorts = NotePorts {
        pitch: Self::PITCH_OUT,
        gate: Self::GATE_OUT,
        velocity: Self::VELOCITY_OUT,
        pressure: Self::PRESSURE_OUT,
        timbre: Self::TIMBRE_OUT,
    };
    /// The note inputs' declared defaults (ADR-0043), never literals.
    const DEFAULTS: NoteValues = NoteValues {
        pitch: Self::port_default(Self::PITCH_IN),
        velocity: Self::port_default(Self::VELOCITY_IN),
        pressure: Self::port_default(Self::PRESSURE_IN),
        timbre: Self::port_default(Self::TIMBRE_IN),
    };

    /// An input's fixed-value default.
    #[expect(
        clippy::panic,
        reason = "every caller is a constant, so a default that is not a fixed value stops the build"
    )]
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
}

impl Module for Assign {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        use kudelma_dsp::voice::{MAX_VOICES, NoteId};
        // Capped so a broken width rule loses a voice instead of panicking.
        let capacity = io.output_width(Self::PITCH_OUT).voices.clamp(1, MAX_VOICES);
        self.reader.begin(io, Self::NOTE_INPUTS);
        let inputs = self.reader.inputs();
        let mode = io.param(Self::MODE);
        let unison = io.param(Self::UNISON);
        for frame in 0..io.frames() {
            let mode = mode.map_or(frame, self.mode, Self::mode_from);
            let unison = unison.map_or(frame, self.unison, Self::unison_from);
            self.writer
                .begin_frame(io, Self::LEVEL_IN, capacity, allocator_mode(mode), unison, frame);
            let edges = self.reader.read(io, Self::NOTE_INPUTS, frame);
            let allocator = self.writer.allocator();
            // Note-offs first, so an ending note frees its voice for a new one.
            for voice in (0..MAX_VOICES).filter(|&v| edges.falls[v]) {
                allocator.note_off(NoteId(voice as u64));
            }
            for voice in (0..inputs).filter(|&v| edges.rises[v]) {
                allocator.note_on(self.reader.note(voice));
            }
            // A stolen note's voice is no longer held, so this changes nothing there.
            for voice in (0..inputs).filter(|&v| self.reader.is_high(v)) {
                allocator.update_note(self.reader.note(voice));
            }
            self.writer.write(io, Self::NOTE_OUTPUTS, frame);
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
        self.writer.reset();
        self.reader.reset();
    }

    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn displays(&self, values: &mut [f32]) {
        values[0] = self.writer.take_lit();
    }
}

/// The modules of this set, in the order the registry lists them
/// ([`crate::MODULE_SETS`]). A new module of the set goes here, and
/// nowhere else in the crate's lists. One per line, so two new modules
/// merge (CONTRIBUTING.md, Lists Git can merge).
#[rustfmt::skip]
pub(crate) static MODULES: &[&kudelma_core::ModuleDescriptor] = &[
    &MERGE,
    &SPLIT,
    &SPREAD,
    &ASSIGN,
    &PARTS,
];
