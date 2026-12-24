//! Physical MIDI port identities and their note ownership on the current engine.

use crate::SharedMidi;
use kudelma_core::{Controller, KudelmaError, MAX_MIDI_INPUTS, MidiInputId};
use std::collections::{BTreeMap, BTreeSet};

/// A port registration waiting for command queue capacity.
enum Tracking {
    Open,
    Release,
}

/// Registers physical ports before their callbacks can reach the engine.
/// A closed port retains its ID until its note release has been queued.
#[derive(Default)]
pub struct InputRegistry {
    active: BTreeSet<MidiInputId>,
    pending: BTreeMap<MidiInputId, Tracking>,
    last: u16,
}

impl InputRegistry {
    /// Tracks a free physical ID and connects the port. ID zero belongs to synthetic notes.
    pub fn open<C>(
        &mut self,
        controller: &mut Controller,
        midi: &SharedMidi,
        connect: impl FnOnce(MidiInputId) -> Result<C, String>,
    ) -> Result<C, String> {
        let input = (1..MAX_MIDI_INPUTS)
            .map(|step| MidiInputId((self.last + step - 1) % (MAX_MIDI_INPUTS - 1) + 1))
            .find(|id| !self.active.contains(id) && !self.pending.contains_key(id))
            .ok_or("too many MIDI inputs are open")?;
        self.last = input.0;
        controller.open_midi_input(input).map_err(|e| e.to_string())?;
        midi.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear_input(input);
        match connect(input) {
            Ok(port) => {
                self.active.insert(input);
                Ok(port)
            }
            Err(reason) => {
                self.close(controller, input)?;
                Err(reason)
            }
        }
    }

    /// Releases the notes of a disconnected port as soon as the queue allows.
    pub fn close(&mut self, controller: &mut Controller, input: MidiInputId) -> Result<(), String> {
        self.active.remove(&input);
        self.pending.insert(input, Tracking::Release);
        self.retry(controller)
    }

    /// Carries active port ownership to the replacement engine.
    pub fn reattach(&mut self) {
        self.pending = self.active.iter().map(|&id| (id, Tracking::Open)).collect();
    }

    /// Whether a tracking command still needs queue space.
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Retries queued registrations and releases after the engine drains.
    pub fn retry(&mut self, controller: &mut Controller) -> Result<(), String> {
        let mut result = Ok(());
        self.pending.retain(|&input, tracking| {
            let change = match tracking {
                Tracking::Open => controller.open_midi_input(input),
                Tracking::Release => controller.release_midi_input(input),
            };
            match change {
                Ok(()) => false,
                Err(KudelmaError::QueueFull) => true,
                Err(error) => {
                    result = Err(error.to_string());
                    false
                }
            }
        });
        result
    }
}

#[cfg(test)]
mod tests;
