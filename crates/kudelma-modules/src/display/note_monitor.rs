//! Note Monitor (MT-VIEW-04): the last note and the last controller the
//! MIDI input sent, to check a setup. Spec: `docs/design/note-effects.md`,
//! Note monitor.

use kudelma_core::{
    DisplayFormat, DisplayKind, DisplayRange, DisplaySpec, MidiMessage, Module, ModuleDescriptor, ModuleRole, Panel,
    PanelRead, PortIo, ProcessContext, Widget, param_index,
};

/// The `controller` display's value for pitch bend: one past the last
/// controller number.
pub const PITCH_BEND: f32 = 128.0;
/// The `controller` display's value for channel pressure.
pub const PRESSURE: f32 = 129.0;

/// `core.display.note-monitor`: four readouts of what the MIDI input sent.
pub static NOTE_MONITOR: ModuleDescriptor = ModuleDescriptor {
    id: "core.display.note-monitor",
    version: 1,
    name: "Note Monitor",
    category: "Display",
    family: kudelma_core::Family::Interface,
    description: "Shows the last note and the last controller the MIDI input sent, to check a setup.",
    inputs: &[],
    outputs: &[],
    params: &[crate::midi::listen_param(
        "The MIDI channel to listen to, from 1 to 16. 0 listens to all.",
    )],
    role: ModuleRole::Dsp(|_| Box::new(NoteMonitor::default())),
    // The second row stands one grid row lower, so its captions clear the
    // first row's boxes. Before anything arrives each row says so in its
    // first box, and leaves its second blank (note-effects.md, Note
    // monitor).
    panel: Panel::new(
        12,
        6,
        &[
            Widget::readout(0, 0, 6, "note").empty(NONE_YET),
            Widget::readout(6, 0, 6, "velocity").empty(""),
            Widget::readout_text(0, 3, 6, "controller", controller_text).empty(NONE_YET),
            Widget::readout_text(6, 3, 6, "value", value_text).empty(""),
        ],
    )
    .spoken(spoken_line),
    displays: &[
        DisplaySpec {
            name: "note",
            label: "Note",
            description: "The last note played.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: -0.5,
                max: 0.6,
                unit: "",
                format: DisplayFormat::Note,
            },
            text: None,
        },
        DisplaySpec {
            name: "velocity",
            label: "Velocity",
            description: "How hard the last note was played, from 1 to 127.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: 127.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: None,
        },
        DisplaySpec {
            name: "controller",
            label: "Controller",
            description: "The last controller moved: a controller number, the pitch bend, or the pressure.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: 0.0,
                max: PRESSURE,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: Some(controller_text),
        },
        DisplaySpec {
            name: "value",
            label: "Value",
            description: "The last controller's value: 0 to 127, or -8192 to 8191 for pitch bend.",
            kind: DisplayKind::Level,
            range: DisplayRange {
                min: -8192.0,
                max: 8191.0,
                unit: "",
                format: DisplayFormat::Number { decimals: 0 },
            },
            text: Some(value_text),
        },
    ],
    data: &[],
    roles: &[],
};

/// What the first box of each row says before anything arrives, under its
/// caption: "Note, None yet". Short, so it fits a 6-unit box at every zoom.
pub const NONE_YET: &str = "None yet";

/// What the spoken line says of the note row before any note arrives.
pub const NO_NOTES: &str = "No notes yet";

/// What the spoken line says of the controller row before any controller
/// arrives.
pub const NO_CONTROLLERS: &str = "No controllers yet";

/// "--" for a value that has not arrived (NaN), else the whole number.
fn whole_or_dashes(value: f32) -> String {
    if value.is_finite() {
        format!("{}", value.round() as i32)
    } else {
        "--".to_string()
    }
}

/// The controller line's words: "CC 74", "Pitch bend", "Pressure", or "--".
pub fn controller_words(value: f32) -> String {
    if !value.is_finite() {
        "--".to_string()
    } else if value >= PRESSURE {
        "Pressure".to_string()
    } else if value >= PITCH_BEND {
        "Pitch bend".to_string()
    } else {
        format!("CC {}", value.round() as i32)
    }
}

/// The `controller` readout's text.
fn controller_text(read: &PanelRead<'_>) -> String {
    controller_words(read.displays.get(NoteMonitor::CONTROLLER).copied().unwrap_or(f32::NAN))
}

/// The `value` readout's text.
fn value_text(read: &PanelRead<'_>) -> String {
    whole_or_dashes(read.displays.get(NoteMonitor::VALUE).copied().unwrap_or(f32::NAN))
}

/// "Note Monitor, Note C4, Velocity 100, CC 74, Value 64", with "No notes
/// yet" or "No controllers yet" for a row that has had nothing yet.
fn spoken_line(read: &PanelRead<'_>) -> String {
    let get = |i: usize| read.displays.get(i).copied().unwrap_or(f32::NAN);
    let note = get(NoteMonitor::NOTE);
    let notes = if note.is_finite() {
        format!(
            "Note {}, Velocity {}",
            kudelma_core::note_text(note),
            whole_or_dashes(get(NoteMonitor::VELOCITY))
        )
    } else {
        NO_NOTES.to_string()
    };
    let controllers = if get(NoteMonitor::CONTROLLER).is_finite() {
        format!(
            "{}, Value {}",
            controller_words(get(NoteMonitor::CONTROLLER)),
            whole_or_dashes(get(NoteMonitor::VALUE))
        )
    } else {
        NO_CONTROLLERS.to_string()
    };
    format!("Note Monitor, {notes}, {controllers}")
}

/// State for `core.display.note-monitor`: the four values shown, NaN until
/// a message arrives.
#[derive(Clone)]
struct NoteMonitor {
    shown: [f32; 4],
    channel: f32,
}

impl Default for NoteMonitor {
    fn default() -> Self {
        Self {
            shown: [f32::NAN; 4],
            channel: 0.0,
        }
    }
}

impl NoteMonitor {
    const CHANNEL: usize = param_index!(NOTE_MONITOR, "channel");
    const NOTE: usize = 0;
    const VELOCITY: usize = 1;
    const CONTROLLER: usize = 2;
    const VALUE: usize = 3;

    /// Records one message, if it is on a channel `listen` accepts.
    fn handle(&mut self, message: MidiMessage, listen: u8) {
        let accepts = |channel: u8| listen == 0 || listen == channel + 1;
        match message {
            MidiMessage::NoteOn {
                channel,
                note,
                velocity,
            } if accepts(channel) => {
                self.shown[Self::NOTE] = (f32::from(note & 127) - 60.0) / 120.0;
                self.shown[Self::VELOCITY] = f32::from(velocity);
            }
            MidiMessage::ControlChange {
                channel,
                controller,
                value,
            } if accepts(channel) => {
                self.shown[Self::CONTROLLER] = f32::from(controller & 127);
                self.shown[Self::VALUE] = f32::from(value);
            }
            MidiMessage::PitchBend { channel, value } if accepts(channel) => {
                self.shown[Self::CONTROLLER] = PITCH_BEND;
                self.shown[Self::VALUE] = f32::from(value);
            }
            MidiMessage::ChannelPressure { channel, value } if accepts(channel) => {
                self.shown[Self::CONTROLLER] = PRESSURE;
                self.shown[Self::VALUE] = f32::from(value);
            }
            _ => {}
        }
    }
}

impl Module for NoteMonitor {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let channel = io.param(Self::CHANNEL);
        for (frame, event) in ctx.midi() {
            let listen = channel.map_or(frame, self.channel, |v| v).round().clamp(0.0, 16.0) as u8;
            self.handle(event.message(), listen);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        if index == Self::CHANNEL {
            self.channel = value;
        }
    }

    fn reset(&mut self) {
        self.shown = [f32::NAN; 4];
    }

    fn displays(&self, values: &mut [f32]) {
        values[..4].copy_from_slice(&self.shown);
    }
}
