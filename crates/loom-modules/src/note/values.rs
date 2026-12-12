//! Note values (MT-MOD-03): how many keys are held, and a gate for each
//! note name they are on. Spec: `docs/design/modulation-sources.md`, Note
//! values.

use loom_core::signal::GateReader;
use loom_core::{
    Channels, DisplayKind, DisplayRange, DisplaySpec, Module, ModuleConfig, ModuleDescriptor, ModuleRole, Panel,
    PanelRead, PortDefault, PortIo, PortSpec, ProcessContext, SignalType, Widget,
};
use loom_dsp::voice::MAX_VOICES;

/// The note names, in class order from C, as the gate outputs label them.
pub(crate) const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// A gate output for one note name.
const fn name_gate(name: &'static str, label: &'static str, description: &'static str) -> PortSpec {
    PortSpec {
        name,
        label,
        signal: SignalType::Gate,
        description,
        default: PortDefault::Value(0.0),
        range: loom_core::PortRange::Signal,
        channels: Channels::PerChannel,
    }
}

/// `loom.mod.note-values`: the chord being held, as a count and one gate
/// per note name.
pub static NOTE_VALUES: ModuleDescriptor = ModuleDescriptor {
    id: "loom.mod.note-values",
    version: 1,
    name: "Note Values",
    category: "Modulation source",
    family: loom_core::Family::Modulation,
    description: "Reads every voice of a chord: how many keys are held, and a gate for each note name they are on.",
    inputs: &[
        PortSpec {
            name: "pitch",
            label: "Pitch",
            signal: SignalType::Pitch,
            description: "The pitch of each voice. Each note lights the name nearest it.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Voices,
        },
        PortSpec {
            name: "gate",
            label: "Gate",
            signal: SignalType::Gate,
            description: "The gate of each voice: a voice counts while its gate is high.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Signal,
            channels: Channels::Voices,
        },
    ],
    outputs: &[
        PortSpec {
            name: "count",
            label: "Count",
            signal: SignalType::Modulation,
            description: "How many voices are held, from 0 to 16.",
            default: PortDefault::Value(0.0),
            range: loom_core::PortRange::Span(0.0, 16.0),
            channels: Channels::PerChannel,
        },
        name_gate("c", "C", "High while a held note is on C."),
        name_gate("c_sharp", "C#", "High while a held note is on C#."),
        name_gate("d", "D", "High while a held note is on D."),
        name_gate("d_sharp", "D#", "High while a held note is on D#."),
        name_gate("e", "E", "High while a held note is on E."),
        name_gate("f", "F", "High while a held note is on F."),
        name_gate("f_sharp", "F#", "High while a held note is on F#."),
        name_gate("g", "G", "High while a held note is on G."),
        name_gate("g_sharp", "G#", "High while a held note is on G#."),
        name_gate("a", "A", "High while a held note is on A."),
        name_gate("a_sharp", "A#", "High while a held note is on A#."),
        name_gate("b", "B", "High while a held note is on B."),
    ],
    params: &[],
    role: ModuleRole::Dsp(|config| Box::new(NoteValues::new(config))),
    // Both readouts are 12 wide, the size for a readout with its own text:
    // all 12 names, "C C# D D# E F F# G G# A A# B", do not fit 6 units, and
    // the count lines up under them.
    panel: Panel::new(
        12,
        4,
        &[
            Widget::readout_text(0, 0, 12, "notes", names_text),
            Widget::readout_text(0, 2, 12, "count", count_text),
        ],
    )
    .spoken(spoken_line),
    displays: &[
        DisplaySpec {
            name: "notes",
            label: "Notes",
            description: "The note names held now.",
            kind: DisplayKind::Level,
            // The names as bits, C in bit 0, read as text by `names_text`.
            range: DisplayRange {
                min: 0.0,
                max: 4095.0,
                unit: "",
                format: loom_core::DisplayFormat::Number { decimals: 0 },
            },
            text: Some(names_text),
        },
        DisplaySpec {
            name: "count",
            label: "Count",
            description: "How many voices are held.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 16.0,
                unit: "",
                format: loom_core::DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
    ],
    data: &[],
    roles: &[],
};

/// The note names set in `mask`, C in bit 0, joined by `separator`, as
/// "C E G", or "None".
pub(crate) fn names_of(mask: f32, separator: &str) -> String {
    let mask = if mask.is_finite() {
        mask.clamp(0.0, 4095.0) as u16
    } else {
        0
    };
    let names: Vec<&str> = NAMES
        .iter()
        .enumerate()
        .filter(|(class, _)| mask & (1 << class) != 0)
        .map(|(_, name)| *name)
        .collect();
    if names.is_empty() {
        "None".to_string()
    } else {
        names.join(separator)
    }
}

/// The `notes` readout's words, "C E G": spaces, so all 12 fit one line.
fn names_text(read: &PanelRead<'_>) -> String {
    names_of(read.displays[NoteValues::NAMES_DISPLAY], " ")
}

/// How many voices are held, a whole number.
fn held_count(read: &PanelRead<'_>) -> u32 {
    let count = read.displays[NoteValues::COUNT_DISPLAY];
    if count.is_finite() {
        count.round().clamp(0.0, 16.0) as u32
    } else {
        0
    }
}

/// The `count` readout's words: the number held.
fn count_text(read: &PanelRead<'_>) -> String {
    held_count(read).to_string()
}

/// "Note values. 3 notes: C, E, G." or "Note values. No notes."
fn spoken_line(read: &PanelRead<'_>) -> String {
    // Commas in speech, so a screen reader pauses between the names.
    let names = names_of(read.displays[NoteValues::NAMES_DISPLAY], ", ");
    match held_count(read) {
        0 => "Note values. No notes.".to_string(),
        1 => format!("Note values. 1 note: {names}."),
        n => format!("Note values. {n} notes: {names}."),
    }
}

/// State for `loom.mod.note-values`: one gate reader per voice.
#[derive(Clone)]
struct NoteValues {
    gates: [GateReader; MAX_VOICES],
    /// The last frame's names and count, for the displays.
    mask: u16,
    count: u32,
}

impl NoteValues {
    const PITCH: usize = NOTE_VALUES.input_index("pitch").unwrap();
    const GATE: usize = NOTE_VALUES.input_index("gate").unwrap();
    const COUNT: usize = NOTE_VALUES.output_index("count").unwrap();
    /// The first note name's output; the other eleven follow it in class
    /// order.
    const FIRST_NAME: usize = NOTE_VALUES.output_index("c").unwrap();
    const NAMES_DISPLAY: usize = 0;
    const COUNT_DISPLAY: usize = 1;

    /// Nothing held.
    fn new(_config: &ModuleConfig) -> Self {
        Self {
            gates: [GateReader::new(); MAX_VOICES],
            mask: 0,
            count: 0,
        }
    }
}

impl Module for NoteValues {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        loom_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        // Rule 1: the wider cable says how many voices there are. A mono
        // cable feeds every voice, and a voice past a narrower cable reads
        // its input's normal, both through `voice_input` (ADR-0043;
        // polyphony.md, rule 6).
        let voices = io
            .input_width(Self::GATE)
            .voices
            .max(io.input_width(Self::PITCH).voices)
            .min(MAX_VOICES);
        let gate_sides = io.input_width(Self::GATE).sides;
        // A voice the cable no longer carries lets go of its gate.
        for gate in &mut self.gates[voices..] {
            *gate = GateReader::new();
        }
        for frame in 0..io.frames() {
            let (mut mask, mut count) = (0_u16, 0_u32);
            for (voice, reader) in self.gates[..voices].iter_mut().enumerate() {
                let mut gate = io.voice_input(Self::GATE, voice, 0)[frame];
                if gate_sides == 2 {
                    gate = gate.max(io.voice_input(Self::GATE, voice, 1)[frame]);
                }
                if !reader.read(gate) {
                    continue;
                }
                count += 1;
                let pitch = io.voice_input(Self::PITCH, voice, 0)[frame];
                mask |= 1 << loom_theory::pitch::class_12(pitch);
            }
            let sides = io.output_width(Self::COUNT).sides;
            for side in 0..sides {
                io.voice_output(Self::COUNT, 0, side)[frame] = count as f32;
            }
            for class in 0..12 {
                let port = Self::FIRST_NAME + class;
                let high = if mask & (1 << class) != 0 { 1.0 } else { 0.0 };
                for side in 0..io.output_width(port).sides {
                    io.voice_output(port, 0, side)[frame] = high;
                }
            }
            self.mask = mask;
            self.count = count;
        }
    }

    fn reset(&mut self) {
        *self = Self {
            gates: [GateReader::new(); MAX_VOICES],
            mask: 0,
            count: 0,
        };
    }

    fn displays(&self, values: &mut [f32]) {
        values[Self::NAMES_DISPLAY] = f32::from(self.mask);
        values[Self::COUNT_DISPLAY] = self.count as f32;
    }
}

#[cfg(test)]
mod tests;
