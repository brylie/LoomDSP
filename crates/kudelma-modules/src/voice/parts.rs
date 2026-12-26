//! `core.voice.parts` (MT-VOICE-05): the notes of a bundle sorted by pitch,
//! each on its own pair of outputs, Bass to Part 4. Spec:
//! `docs/design/polyphony.md`, Chord Parts.

mod readout;
#[cfg(test)]
mod readout_tests;
#[cfg(test)]
mod tests;

use self::readout::PartRows;
use super::stereo_mean;
use kudelma_core::{
    Channels, FaceDraw, FaceKind, FaceSpec, Module, ModuleDescriptor, ModuleRole, Panel, PortDefault, PortIo,
    PortRange, PortSpec, ProcessContext, SignalType, Widget, input_index, output_index,
};

/// How many parts the module gives out: four, as Chord's four voices and
/// four-part writing.
pub(crate) const PARTS_COUNT: usize = 4;

/// The most voices a bundle has, as the engine counts them.
const MAX_VOICES: usize = kudelma_dsp::voice::MAX_VOICES;

/// One output of Chord Parts: one voice, with the stereo sides of `pitch`.
const fn part_out(name: &'static str, label: &'static str, signal: SignalType, description: &'static str) -> PortSpec {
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

/// `core.voice.parts` (MT-VOICE-05). Its outputs are declared from the top
/// part down, as the tile draws them, so Tab and a screen reader follow the
/// picture (polyphony.md, Chord Parts).
pub static PARTS: ModuleDescriptor = ModuleDescriptor {
    id: "core.voice.parts",
    version: 1,
    name: "Chord Parts",
    category: "Voice",
    family: kudelma_core::Family::LevelAndRouting,
    description: "Gives each note of a chord its own cable, from the bass up, so the bass, the inner notes and the top \
                  can each go their own way.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            description: "The chord's notes, one a voice, in any order.",
            signal: SignalType::Pitch,
            default: PortDefault::Value(0.0),
            range: PortRange::Signal,
            channels: Channels::Voices,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            description: "Which voices hold a note: a voice counts while its gate is above 0.",
            signal: SignalType::Gate,
            default: PortDefault::Value(1.0),
            range: PortRange::Signal,
            channels: Channels::Voices,
        },
    ],
    outputs: &[
        part_out(
            "part4",
            "Part 4",
            SignalType::Pitch,
            "The fourth note from the bottom. With no fourth note, the last one it had.",
        ),
        part_out(
            "part4_gate",
            "Part 4 gate",
            SignalType::Gate,
            "Part 4's gate: the gate of its note's voice, or 0 with no note.",
        ),
        part_out(
            "part3",
            "Part 3",
            SignalType::Pitch,
            "The third note from the bottom. With no third note, the last one it had.",
        ),
        part_out(
            "part3_gate",
            "Part 3 gate",
            SignalType::Gate,
            "Part 3's gate: the gate of its note's voice, or 0 with no note.",
        ),
        part_out(
            "part2",
            "Part 2",
            SignalType::Pitch,
            "The second note from the bottom. With no second note, the last one it had.",
        ),
        part_out(
            "part2_gate",
            "Part 2 gate",
            SignalType::Gate,
            "Part 2's gate: the gate of its note's voice, or 0 with no note.",
        ),
        part_out(
            "bass",
            "Bass",
            SignalType::Pitch,
            "The lowest note. With no note, the last one it had.",
        ),
        part_out(
            "bass_gate",
            "Bass gate",
            SignalType::Gate,
            "The bass's gate: the gate of its note's voice, or 0 with no note.",
        ),
    ],
    params: &[],
    role: ModuleRole::Dsp(|_| Box::new(Parts::new())),
    panel: Panel::new(15, 0, &[Widget::face(0, 0, 0, 0, &PARTS_FACE)]),
    displays: &[],
    data: &[],
    roles: &[],
};

/// Chord Parts' face: beside each part's two outputs, a cell with the note
/// it holds (module-faces.md, The part cells).
static PARTS_FACE: FaceSpec = FaceSpec {
    kind: FaceKind::Parts,
    handles: &[],
    reads: &[],
    mode: None,
    draws: FaceDraw::Parts(readout::DRAW),
};

/// State for `core.voice.parts`: the pitch each part last had.
#[derive(Clone)]
struct Parts {
    /// Each part's last pitch, Bass first, held while it has no note.
    last: [f32; PARTS_COUNT],
    /// What each part holds, for the face.
    rows: PartRows,
}

impl Parts {
    const PITCH_IN: usize = input_index!(PARTS, "pitch");
    const GATE_IN: usize = input_index!(PARTS, "gate");
    /// Each part's pitch output, Bass first.
    const PITCH_OUTS: [usize; PARTS_COUNT] = [
        output_index!(PARTS, "bass"),
        output_index!(PARTS, "part2"),
        output_index!(PARTS, "part3"),
        output_index!(PARTS, "part4"),
    ];
    /// Each part's gate output, Bass first.
    const GATE_OUTS: [usize; PARTS_COUNT] = [
        output_index!(PARTS, "bass_gate"),
        output_index!(PARTS, "part2_gate"),
        output_index!(PARTS, "part3_gate"),
        output_index!(PARTS, "part4_gate"),
    ];
    /// What a part holds before it has had a note: `pitch`'s declared
    /// default (ADR-0043).
    const START: f32 = match PARTS.inputs[Self::PITCH_IN].default {
        PortDefault::Value(value) => value,
        _ => panic!("Chord Parts' `pitch` has a fixed-value default"),
    };

    /// A new module, every part at the start pitch.
    const fn new() -> Self {
        Self {
            last: [Self::START; PARTS_COUNT],
            rows: PartRows::new(Self::START),
        }
    }

    /// One voice's gate, its two stereo sides combined by maximum, as Voice
    /// Merge reads it. `f32::max` keeps the other side when one is NaN.
    fn gate(io: &PortIo<'_>, voice: usize, frame: usize) -> f32 {
        io.voice_input(Self::GATE_IN, voice, 0)[frame].max(io.voice_input(Self::GATE_IN, voice, 1)[frame])
    }
}

/// The voices that hold a note on one frame, sorted by pitch, lowest first.
/// Equal pitches keep the order of their voices. A fixed store: it never
/// allocates.
pub(crate) struct Sorted {
    /// The counted voices, as (pitch, voice), in order from `0..len`.
    notes: [(f32, usize); MAX_VOICES],
    /// How many voices count.
    len: usize,
}

impl Sorted {
    /// An empty set.
    pub(crate) const fn new() -> Self {
        Self {
            notes: [(0.0, 0); MAX_VOICES],
            len: 0,
        }
    }

    /// Adds a voice with `pitch`, after every voice with a pitch at or under
    /// it, so equal pitches keep the order they came in. A non-finite pitch
    /// is left out, and so is a voice past the store.
    pub(crate) fn add(&mut self, pitch: f32, voice: usize) {
        if !pitch.is_finite() || self.len == MAX_VOICES {
            return;
        }
        let mut at = self.len;
        while at > 0 && self.notes[at - 1].0 > pitch {
            self.notes[at] = self.notes[at - 1];
            at -= 1;
        }
        self.notes[at] = (pitch, voice);
        self.len += 1;
    }

    /// How many voices count.
    pub(crate) const fn len(&self) -> usize {
        self.len
    }

    /// The `rank`th note from the bottom, from 0, as (pitch, voice).
    pub(crate) fn get(&self, rank: usize) -> Option<(f32, usize)> {
        (rank < self.len).then(|| self.notes[rank])
    }
}

impl Module for Parts {
    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // Checked before any `voice_input` call, which fans a one-voice cable
        // out to every voice: a mono cable is one note.
        let voices = io.input_width(Self::PITCH_IN).voices.min(MAX_VOICES);
        let sides = io.input_width(Self::PITCH_IN).sides;
        for frame in 0..io.frames() {
            // Each frame is sorted on its own, so a note that changes rank
            // moves its part on that frame.
            let mut sorted = Sorted::new();
            for voice in 0..voices {
                if Self::gate(io, voice, frame) > 0.0 {
                    sorted.add(stereo_mean(io, Self::PITCH_IN, voice, frame), voice);
                }
            }
            let mut held = [None; PARTS_COUNT];
            for (part, last) in self.last.iter_mut().enumerate() {
                let note = sorted.get(part);
                held[part] = note.map(|(pitch, _)| pitch);
                let gate = note.map_or(0.0, |(_, voice)| Self::gate(io, voice, frame));
                for side in 0..io.output_width(Self::PITCH_OUTS[part]).sides {
                    let pitch = match note {
                        // A stereo pitch keeps each side; a mono one feeds both.
                        Some((_, voice)) => io.voice_input(Self::PITCH_IN, voice, side.min(sides - 1))[frame],
                        None => *last,
                    };
                    io.voice_output(Self::PITCH_OUTS[part], 0, side)[frame] = pitch;
                }
                if let Some((pitch, _)) = note {
                    *last = pitch;
                }
                for side in 0..io.output_width(Self::GATE_OUTS[part]).sides {
                    io.voice_output(Self::GATE_OUTS[part], 0, side)[frame] = gate;
                }
            }
            self.rows.frame(sorted.len(), held);
        }
    }

    fn reset(&mut self) {
        let rows = self.rows;
        *self = Self::new();
        // The face's count moves on, so the screen reads the empty parts.
        self.rows = rows.cleared(Self::START);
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
