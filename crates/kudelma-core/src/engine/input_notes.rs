//! The notes, and the sustain pedals, each tracked MIDI input holds, so
//! the engine can let go of them when the input goes away
//! (`docs/design/device-changes.md`, Held notes belong to an input).

use crate::midi::{HeldSet, MAX_MIDI_INPUTS, MidiEvent, MidiMessage};

/// Notes held per tracked MIDI input
/// (`docs/design/device-changes.md`, Held notes belong to an input). All
/// memory is allocated when the engine is built or arrives by command.
pub(super) struct InputNotes {
    /// One set per open input, by id. `None` for an input that is not open.
    pub(super) inputs: Box<[Option<Box<HeldSet>>]>,
    /// Each input's channels whose sustain pedal (controller 64) is down,
    /// one bit a channel, so a released input lifts them.
    pedals: Box<[u16]>,
    /// Note offs, then pedal ups, from released inputs, sent at the start
    /// of the next buffer.
    pub(super) releases: Vec<MidiEvent>,
}

impl InputNotes {
    pub(super) fn new() -> Self {
        Self {
            inputs: (0..MAX_MIDI_INPUTS).map(|_| None).collect(),
            pedals: (0..MAX_MIDI_INPUTS).map(|_| 0).collect(),
            // Every note of every channel, and one pedal up a channel, on
            // every tracked input.
            releases: Vec::with_capacity(usize::from(MAX_MIDI_INPUTS - 1) * 16 * (128 + 1)),
        }
    }

    /// Follows each source independently. Every genuine note off remains visible.
    pub(super) fn follow(&mut self, event: &MidiEvent) -> bool {
        if event.input == 0 {
            return true;
        }
        let Some(Some(held)) = self.inputs.get_mut(usize::from(event.input)) else {
            return false;
        };
        match event.message() {
            MidiMessage::NoteOn { channel, note, .. } => held.set(channel, note, true),
            MidiMessage::NoteOff { channel, note } => held.set(channel, note, false),
            MidiMessage::ControlChange {
                channel,
                controller: 64,
                value,
            } => {
                let pedals = &mut self.pedals[usize::from(event.input)];
                if value >= 64 {
                    *pedals |= 1 << channel;
                } else {
                    *pedals &= !(1 << channel);
                }
            }
            // Reset All Controllers lifts the pedal (polyphony.md, The
            // sustain pedal).
            MidiMessage::ControlChange {
                channel,
                controller: 121,
                ..
            } => self.pedals[usize::from(event.input)] &= !(1 << channel),
            _ => {}
        }
        true
    }

    /// Queues tagged releases for every held identity on this input.
    pub(super) fn release(&mut self, input: crate::MidiInputId) -> Option<Box<HeldSet>> {
        let index = usize::from(input.0);
        let mut held = self.inputs.get_mut(index)?.take()?;
        held.drain(|channel, note| {
            if self.releases.len() < self.releases.capacity() {
                self.releases
                    .push(MidiEvent::note_off(0, channel, note).from_input(input));
            }
        });
        // Then a pedal up on each channel whose pedal is down, so no note
        // waits on a pedal nobody holds now.
        let pedals = std::mem::take(&mut self.pedals[index]);
        for channel in (0..16u8).filter(|channel| pedals & (1 << channel) != 0) {
            if self.releases.len() < self.releases.capacity() {
                self.releases
                    .push(MidiEvent::control_change(0, channel, 64, 0).from_input(input));
            }
        }
        Some(held)
    }

    /// Forgets every held note, as panic does: the modules have just let
    /// go of them all. Inputs stay open.
    pub(super) fn clear(&mut self) {
        for held in self.inputs.iter_mut().flatten() {
            held.drain(|_, _| {});
        }
        // Panic lifts every pedal inside MIDI Note too (panic.md).
        self.pedals.fill(0);
        self.releases.clear();
    }
}
