//! Keyboard (MT-UI-04): a piano keyboard on the tile that plays notes on
//! its own voices. Spec: `docs/design/note-effects.md`, Keyboard, and
//! `docs/design/panel-widgets.md`, Keys.
//!
//! Each key is a transient hold (`docs/design/transient-params.md`). The
//! module turns a hold's rise into a note-on and its fall into a note-off,
//! through the shared output half of a note source.

use crate::note::stream::{NotePorts, NoteWriter};
use crate::voice::{LEGATO, NOTE_INPUTS, VOICE_OUTPUTS, allocator_mode, mode_param, voices_param};
use kudelma_core::signal::pitch;
use kudelma_core::{
    Module, ModuleDescriptor, ModuleRole, Panel, PanelRead, ParamOptions, ParamSpec, PortIo, ProcessContext, Widget,
    input_index, output_index, param_index,
};
use kudelma_dsp::voice::{MAX_VOICES, Note, NoteId};

/// How many keys the keyboard has: one octave, C to B. One octave keeps
/// every key a 24 px target (panel-widgets.md, Keys).
pub const KEYS: usize = 12;

/// The hold of one key: 0 or 1, never saved.
const fn key_hold(name: &'static str, label: &'static str, description: &'static str) -> ParamSpec {
    ParamSpec {
        name,
        label,
        description,
        min: 0.0,
        max: 1.0,
        default: 0.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer()
    .transient()
}

/// `core.control.keyboard` (MT-UI-04).
pub static KEYBOARD: ModuleDescriptor = ModuleDescriptor {
    id: "core.control.keyboard",
    version: 1,
    name: "Keyboard",
    category: "Control",
    family: kudelma_core::Family::Interface,
    description: "A piano keyboard on the tile. Pressing keys plays notes on its own voices.",
    inputs: &[NOTE_INPUTS[5]],
    outputs: &VOICE_OUTPUTS,
    params: &[
        voices_param(1.0),
        mode_param(LEGATO),
        ParamSpec {
            name: "octave",
            label: "Octave",
            description: "Moves the keys up or down by octaves: 0 plays C4 to B4.",
            min: -4.0,
            max: 4.0,
            default: 0.0,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .signed()
        .integer(),
        ParamSpec {
            name: "velocity",
            label: "Velocity",
            description: "How hard every key plays, from 1% to 100%.",
            min: 0.01,
            max: 1.0,
            default: 0.8,
            unit: "",
            options: ParamOptions::DEFAULT,
        }
        .percent(),
        key_hold("key1", "Key 1", "Held while the C key is pressed. Never saved."),
        key_hold("key2", "Key 2", "Held while the C sharp key is pressed. Never saved."),
        key_hold("key3", "Key 3", "Held while the D key is pressed. Never saved."),
        key_hold("key4", "Key 4", "Held while the D sharp key is pressed. Never saved."),
        key_hold("key5", "Key 5", "Held while the E key is pressed. Never saved."),
        key_hold("key6", "Key 6", "Held while the F key is pressed. Never saved."),
        key_hold("key7", "Key 7", "Held while the F sharp key is pressed. Never saved."),
        key_hold("key8", "Key 8", "Held while the G key is pressed. Never saved."),
        key_hold("key9", "Key 9", "Held while the G sharp key is pressed. Never saved."),
        key_hold("key10", "Key 10", "Held while the A key is pressed. Never saved."),
        key_hold("key11", "Key 11", "Held while the A sharp key is pressed. Never saved."),
        key_hold("key12", "Key 12", "Held while the B key is pressed. Never saved."),
    ],
    role: ModuleRole::Dsp(|config| Box::new(Keyboard::new(config.sample_rate))),
    // The keys first, one unit in from each side, then the row that changes
    // how they play. Voices and Mode are in the inspector: they are set once
    // per patch (note-effects.md, Keyboard).
    panel: Panel::new(
        14,
        8,
        &[
            Widget::keys(0, 0, "key1", "octave"),
            Widget::number(3, 5, "octave").wide(3),
            Widget::knob(8, 5, "velocity"),
        ],
    )
    .spoken(spoken_line),
    displays: &[],
    data: &[],
    roles: &[],
};

/// The range of notes the keys play, "C4 to B4", from `octave`.
pub fn range_words(octave: f32) -> String {
    let octave = if octave.is_finite() {
        octave.round().clamp(-4.0, 4.0)
    } else {
        0.0
    };
    let low = octave / 10.0;
    let high = low + 11.0 / 120.0;
    format!("{} to {}", kudelma_core::note_text(low), kudelma_core::note_text(high))
}

/// "Keyboard, C4 to B4, 2 keys held".
fn spoken_line(read: &PanelRead<'_>) -> String {
    let octave = read.params.get(Keyboard::OCTAVE).copied().unwrap_or(0.0);
    let held = read
        .params
        .get(Keyboard::KEY1..Keyboard::KEY1 + KEYS)
        .map_or(0, |keys| keys.iter().filter(|&&v| v > 0.5).count());
    let keys = match held {
        0 => "no keys held".to_string(),
        1 => "1 key held".to_string(),
        n => format!("{n} keys held"),
    };
    format!("Keyboard, {}, {keys}", range_words(octave))
}

/// State for `core.control.keyboard`.
#[derive(Clone, Debug)]
struct Keyboard {
    writer: NoteWriter,
    /// Each key's hold, as the app set it last.
    held: [bool; KEYS],
    /// A hold rose since the last buffer, even if it fell again.
    rose: [bool; KEYS],
    /// A hold fell since the last buffer, even if it rose again.
    fell: [bool; KEYS],
    /// Each key's note is on the allocator.
    sounding: [bool; KEYS],
    /// Taps, a bit per key: notes from a press and a release before one
    /// buffer, which end after `tap_left` frames.
    taps: u32,
    /// Frames each tap still sounds for.
    tap_left: [u32; KEYS],
    /// How many frames a tap lasts: [`TAP_SECONDS`] at the sample rate.
    tap_frames: u32,
    octave: f32,
    velocity: f32,
    mode: usize,
}

/// The shortest note a tap plays, in seconds: long enough for an envelope
/// to rise (note-effects.md, Keyboard).
pub const TAP_SECONDS: f32 = 0.01;

impl Keyboard {
    /// A Keyboard at `sample_rate`, with every key up.
    fn new(sample_rate: f32) -> Self {
        Self {
            tap_frames: ((TAP_SECONDS * sample_rate).round() as u32).max(1),
            ..Self::default()
        }
    }
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            writer: NoteWriter::default(),
            held: [false; KEYS],
            rose: [false; KEYS],
            fell: [false; KEYS],
            sounding: [false; KEYS],
            taps: 0,
            tap_left: [0; KEYS],
            tap_frames: 1,
            octave: 0.0,
            velocity: 0.8,
            mode: LEGATO as usize,
        }
    }
}

impl Keyboard {
    const LEVEL_IN: usize = input_index!(KEYBOARD, "level");
    const MODE: usize = param_index!(KEYBOARD, "mode");
    const OCTAVE: usize = param_index!(KEYBOARD, "octave");
    const VELOCITY: usize = param_index!(KEYBOARD, "velocity");
    /// The first key's hold; the other 23 follow it in pitch order.
    const KEY1: usize = param_index!(KEYBOARD, "key1");
    const NOTE_OUTPUTS: NotePorts = NotePorts {
        pitch: output_index!(KEYBOARD, "pitch"),
        gate: output_index!(KEYBOARD, "gate"),
        velocity: output_index!(KEYBOARD, "velocity"),
        pressure: output_index!(KEYBOARD, "pressure"),
        timbre: output_index!(KEYBOARD, "timbre"),
    };

    /// The note key `key` starts, at `octave` and `velocity`.
    fn note(key: usize, octave: f32, velocity: f32) -> Note {
        Note {
            id: NoteId(key as u64),
            pitch: octave / 10.0 + key as f32 * pitch::PER_SEMITONE,
            velocity,
            pressure: 0.0,
            timbre: 0.0,
        }
    }

    /// Applies the holds that changed since the last buffer: every note-off
    /// first, then the note-ons, each in pitch order, so the same presses
    /// give the same voices and an ending note frees its voice first, as on
    /// Voice assigner (polyphony.md). A key held now starts a note, after
    /// ending the one it had. A key let go ends its note. A key pressed and
    /// let go before this buffer starts a tap.
    fn apply_keys(&mut self, octave: f32, velocity: f32) {
        let mut starts = 0u32;
        for key in 0..KEYS {
            let (rose, fell) = (self.rose[key], self.fell[key]);
            self.rose[key] = false;
            self.fell[key] = false;
            if !rose && !fell {
                continue;
            }
            if self.sounding[key] {
                self.writer.allocator().note_off(NoteId(key as u64));
                self.sounding[key] = false;
                self.taps &= !(1 << key);
            }
            if self.held[key] || rose {
                starts |= 1 << key;
            }
        }
        for key in (0..KEYS).filter(|&key| starts & (1 << key) != 0) {
            self.writer.allocator().note_on(Self::note(key, octave, velocity));
            self.sounding[key] = true;
            if !self.held[key] {
                self.taps |= 1 << key;
                self.tap_left[key] = self.tap_frames;
            }
        }
    }

    /// Counts one frame off every tap, and ends the taps whose time is up.
    fn count_taps(&mut self) {
        let mut taps = self.taps;
        while taps != 0 {
            let key = taps.trailing_zeros() as usize;
            taps &= taps - 1;
            self.tap_left[key] = self.tap_left[key].saturating_sub(1);
            if self.tap_left[key] == 0 {
                self.taps &= !(1 << key);
                self.writer.allocator().note_off(NoteId(key as u64));
                self.sounding[key] = false;
            }
        }
    }

    /// `mode` as a whole number, NaN as the default.
    fn mode_from(value: f32) -> usize {
        if value.is_nan() {
            LEGATO as usize
        } else {
            value.round().clamp(0.0, 3.0) as usize
        }
    }
}

const _: () = {
    // The keys are 12 parameters in a run, in pitch order.
    assert!(param_index!(KEYBOARD, "key12") == Keyboard::KEY1 + KEYS - 1);
};

impl Module for Keyboard {
    /// Takes the running state of another instance (ADR-0022).
    fn copy_state_from(&mut self, other: &dyn Module) -> bool {
        kudelma_core::copy_state(self, other)
    }

    fn process(&mut self, _ctx: &ProcessContext<'_>, io: &mut PortIo<'_>) {
        let capacity = io.output_width(Self::NOTE_OUTPUTS.pitch).voices.clamp(1, MAX_VOICES);
        let mode = io.param(Self::MODE);
        let octave = io.param(Self::OCTAVE);
        let velocity = io.param(Self::VELOCITY);
        for frame in 0..io.frames() {
            let mode = mode.map_or(frame, self.mode, Self::mode_from);
            self.writer
                .begin_frame(io, Self::LEVEL_IN, capacity, allocator_mode(mode), 1, frame);
            // A tap ends `tap_frames` after it started, which may be in a
            // later buffer.
            self.count_taps();
            if frame == 0 {
                let octave = octave.at_or(0, self.octave).round().clamp(-4.0, 4.0);
                let velocity = KEYBOARD.params[Self::VELOCITY].clamp(velocity.at_or(0, self.velocity));
                self.apply_keys(octave, velocity);
            }
            self.writer.write(io, Self::NOTE_OUTPUTS, frame);
        }
    }

    fn set_param(&mut self, index: usize, value: f32) {
        match index {
            Self::MODE => self.mode = Self::mode_from(value),
            Self::OCTAVE => self.octave = value,
            Self::VELOCITY => self.velocity = value,
            _ if (Self::KEY1..Self::KEY1 + KEYS).contains(&index) => {
                let key = index - Self::KEY1;
                let down = value > 0.5;
                if down && !self.held[key] {
                    self.rose[key] = true;
                } else if !down && self.held[key] {
                    self.fell[key] = true;
                }
                self.held[key] = down;
            }
            _ => {}
        }
    }

    fn reset(&mut self) {
        self.writer.reset();
        self.sounding = [false; KEYS];
        self.taps = 0;
        self.tap_left = [0; KEYS];
        self.fell = [false; KEYS];
        // A key still held starts again at the next buffer.
        self.rose = self.held;
    }
}
