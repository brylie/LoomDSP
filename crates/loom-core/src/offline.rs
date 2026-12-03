//! Rendering offline: playing an engine from a loop instead of an audio device,
//! with MIDI events at set frames (FR-GRAPH-06).
//!
//! The caller keeps its loop, so it can edit the graph or read telemetry between
//! two buffers, as a control thread would, and keeps only the audio it needs.

use crate::{EngineParts, MidiEvent};

/// The buffers that cover `frames` frames, as `(first frame, length)`. Each holds
/// `size` frames, and the last holds what is left. A size of 0 counts as 1.
pub fn blocks(frames: usize, size: usize) -> impl Iterator<Item = (usize, usize)> {
    let size = size.max(1);
    (0..frames)
        .step_by(size)
        .map(move |start| (start, size.min(frames - start)))
}

/// Plays the buffer that starts at frame `start` of the render into `left` and
/// `right`, with the `events` that fall in it. An event's frame counts from the
/// start of the render. The event's own `frame` field is not read: the place in
/// this buffer replaces it. Events are sent in the order given, so two events on
/// one frame play in that order.
///
/// Returns how many events the MIDI queue did not accept.
#[must_use = "a refused event does not play"]
pub fn play_block(
    parts: &mut EngineParts,
    events: &[(usize, MidiEvent)],
    start: usize,
    left: &mut [f32],
    right: &mut [f32],
) -> usize {
    let frames = start..start + left.len();
    let mut refused = 0;
    for &(at, event) in events.iter().filter(|(at, _)| frames.contains(at)) {
        let frame = (at - start) as u32;
        if !parts.midi.send(MidiEvent { frame, ..event }) {
            refused += 1;
        }
    }
    parts.engine.process(left, right);
    refused
}

#[cfg(test)]
mod tests;
