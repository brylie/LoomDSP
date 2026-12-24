//! A small stand-in for the person playing a help example. No device input.

use super::BLOCK;
use kudelma_core::audio_input::{InputWriter, MAX_INPUT_CHANNELS, input_ring};
use kudelma_core::{EngineParts, MidiEvent, ModuleId, ParamKey, param};
use kudelma_modules::{io, midi, ui};
use kudelma_patch::{ModulePath, PreparedPatch};

/// A two-bar phrase in C minor pentatonic. Each note has a velocity and a
/// length in sixteenths. The last note overlaps a fifth for voice examples.
const NOTES: [(u8, u8, usize); 12] = [
    (48, 96, 3),
    (55, 74, 3),
    (60, 82, 2),
    (63, 91, 4),
    (58, 65, 2),
    (55, 72, 2),
    (53, 89, 3),
    (60, 71, 2),
    (67, 83, 3),
    (63, 87, 2),
    (58, 65, 2),
    (60, 90, 4),
];

/// External inputs required by this example. All timing follows rendered blocks.
pub(super) struct Example {
    step: usize,
    block: usize,
    sixteenth: usize,
    midi: bool,
    key_state: bool,
    input: Option<InputWriter>,
    keys: Vec<(ModuleId, ParamKey)>,
}

impl Example {
    /// Resolve the host connections once, before the first block.
    pub(super) fn new(prepared: &mut PreparedPatch) -> Result<Self, String> {
        let controller = &mut prepared.parts.controller;
        let rate = controller.config().sample_rate;
        let mut example = Self {
            step: 0,
            block: 0,
            sixteenth: ((rate / (6.0 * BLOCK as f32)).round() as usize).max(2),
            midi: false,
            key_state: false,
            input: None,
            keys: Vec::new(),
        };
        for module in &prepared.patch.modules {
            let kind = module.kind.split('@').next().unwrap_or_default();
            if kind == midi::NOTE_IN.id || kind == midi::CONTROLLER_IN.id {
                example.midi = true;
            } else if kind == midi::KEY_STATE.id {
                example.key_state = true;
            } else if kind == io::AUDIO_IN.id && example.input.is_none() {
                let (writer, reader) = input_ring(BLOCK, 2);
                controller.set_audio_input(Some(reader)).map_err(|e| e.to_string())?;
                example.input = Some(writer);
            } else if kind == ui::KEYBOARD.id || kind == ui::BUTTON.id {
                let id = prepared
                    .hierarchy
                    .id_at(&ModulePath::root(), module.id)
                    .ok_or("missing key module")?;
                let keys: &[ParamKey] = if kind == ui::KEYBOARD.id {
                    &[
                        param!(ui::KEYBOARD, "key1"),
                        param!(ui::KEYBOARD, "key8"),
                        param!(ui::KEYBOARD, "key4"),
                        param!(ui::KEYBOARD, "key11"),
                    ]
                } else {
                    &[param!(ui::BUTTON, "hold")]
                };
                for &key in keys {
                    example.keys.push((id, key));
                }
            }
        }
        Ok(example)
    }

    /// Supply one block before the engine runs. Only the two input examples
    /// need the falling tone that stands in for a microphone.
    pub(super) fn play(&mut self, parts: &mut EngineParts) {
        let (pitch, velocity, length) = NOTES[self.step];
        let duration = self.sixteenth * length;
        if let Some(input) = &mut self.input {
            for frame in 0..BLOCK {
                let t = (self.block * BLOCK + frame) as f32 / (duration * BLOCK) as f32;
                let sample = 0.32 * (1.0 - t).powi(3) * (std::f32::consts::TAU * 37.0 * length as f32 * t).sin();
                let mut pair = [0.0; MAX_INPUT_CHANNELS];
                pair[..2].fill(sample);
                input.push(pair);
            }
        }
        let on = self.block == 0;
        if on || self.block == duration * 3 / 4 {
            if self.midi || self.key_state {
                // The Key State guide watches C1. Other examples follow the phrase.
                let note = if self.key_state { 24 } else { pitch };
                let send = |pitch, velocity| {
                    if on {
                        MidiEvent::note_on(0, 0, pitch, velocity)
                    } else {
                        MidiEvent::note_off(0, 0, pitch)
                    }
                };
                if on {
                    parts
                        .midi
                        .send(MidiEvent::control_change(0, 0, 1, 11 * self.step as u8));
                    parts.midi.send(MidiEvent::control_change(
                        0,
                        0,
                        64,
                        if self.step == 2 { 127 } else { 0 },
                    ));
                }
                parts.midi.send(send(note, velocity));
                if self.step == NOTES.len() - 1 {
                    parts.midi.send(send(note + 7, 64));
                }
            }
            if !self.keys.is_empty() {
                let (id, param) = self.keys[self.step % self.keys.len()];
                parts.controller.collect_garbage();
                let _ = parts.controller.set(id, param, f32::from(on));
            }
        }
        self.block += 1;
        if self.block == duration {
            self.block = 0;
            self.step = (self.step + 1) % NOTES.len();
        }
    }
}
