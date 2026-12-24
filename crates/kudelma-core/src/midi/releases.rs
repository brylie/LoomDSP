//! A release refused by the ordinary MIDI queue still has to reach its key.
//! The sender records how many ordinary events precede it. The engine checks
//! releases before reading more ingress, once those earlier events have played.

use super::{MAX_MIDI_INPUTS, MidiEvent, MidiInputId};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Pending releases by input. Storage for keys is prepared by the controller
/// when it opens an input. Input zero belongs to the host itself.
pub(crate) struct Releases {
    ready: AtomicU64,
    sources: [OnceLock<Keys>; MAX_MIDI_INPUTS as usize],
}

/// Each marked group contains up to 64 pending keys. One position per key
/// preserves the order of releases from different bursts on the same input.
struct Keys {
    groups: AtomicU32,
    after: Box<[AtomicU64]>,
}

/// The audio thread resumes with the next source and key group, so a
/// continuous burst from one keyboard cannot starve a later keyboard.
pub(crate) struct Cursor {
    source: u32,
    group: [u32; MAX_MIDI_INPUTS as usize],
}

impl Cursor {
    /// Starts with the first source and the lowest notes.
    pub(crate) fn new() -> Self {
        Self {
            source: 0,
            group: [0; MAX_MIDI_INPUTS as usize],
        }
    }
}

impl Releases {
    /// Creates an empty table with the host's own input ready to use.
    pub(crate) fn new() -> Self {
        let releases = Self {
            ready: AtomicU64::new(0),
            sources: std::array::from_fn(|_| OnceLock::new()),
        };
        releases.open(MidiInputId(0));
        releases
    }

    /// Prepares an input's keys on the control thread.
    pub(crate) fn open(&self, input: MidiInputId) {
        self.sources[usize::from(input.0)].get_or_init(|| Keys {
            groups: AtomicU32::new(0),
            after: (0..16 * 128).map(|_| AtomicU64::new(0)).collect(),
        });
    }

    /// A later note on must not pass this key's pending release.
    pub(crate) fn pending(&self, input: u16, channel: u8, note: u8) -> bool {
        self.sources
            .get(usize::from(input))
            .and_then(OnceLock::get)
            .is_some_and(|keys| keys.after[usize::from(channel) * 128 + usize::from(note)].load(Ordering::Acquire) != 0)
    }

    /// Remembers a note off at the sender's one-based queue position. A
    /// duplicate keeps the first position, so it cannot postpone the release.
    pub(crate) fn defer(&self, input: u16, channel: u8, note: u8, position: u64) -> bool {
        let Some(keys) = self.sources.get(usize::from(input)).and_then(OnceLock::get) else {
            return false;
        };
        let key = usize::from(channel) * 128 + usize::from(note);
        let _ = keys.after[key].compare_exchange(0, position, Ordering::Relaxed, Ordering::Relaxed);
        keys.groups.fetch_or(1 << (key / 64), Ordering::Release);
        self.ready.fetch_or(1 << input, Ordering::Release);
        true
    }

    /// Emits at most `room` releases, after all ordinary events earlier than
    /// their queue positions. Repeated or concurrent notifications coalesce.
    pub(crate) fn drain(
        &self,
        cursor: &mut Cursor,
        position: u64,
        mut room: usize,
        mut deliver: impl FnMut(MidiEvent),
    ) {
        if room == 0 || self.ready.load(Ordering::Acquire) == 0 {
            return;
        }
        let mut sources = self.ready.swap(0, Ordering::AcqRel);
        // Examine at most one group per 64 event slots (at least one).
        // Even when no release is due this bounds the number of keys read.
        let mut budget = room.div_ceil(64);
        while sources != 0 && room != 0 && budget != 0 {
            let input = (sources.rotate_right(cursor.source).trailing_zeros() + cursor.source) % 64;
            sources &= !(1 << input);
            cursor.source = (input + 1) % 64;
            // A source is prepared before its bit is published, so it is set.
            // A test fails if it is not; a release build skips it instead of
            // panicking on the audio thread.
            let keys = self.sources[input as usize].get();
            debug_assert!(keys.is_some(), "prepared before publication");
            let Some(keys) = keys else { continue };
            let mut groups = keys.groups.swap(0, Ordering::AcqRel);
            let mut remaining = 0;
            while groups != 0 && room != 0 && budget != 0 {
                let next = &mut cursor.group[input as usize];
                let group = (groups.rotate_right(*next).trailing_zeros() + *next) % 32;
                groups &= !(1 << group);
                *next = (group + 1) % 32;
                budget -= 1;
                let first = group as usize * 64;
                for (index, after) in keys.after[first..first + 64].iter().enumerate() {
                    let at = after.load(Ordering::Acquire);
                    if at == 0 {
                        continue;
                    }
                    if room == 0 || position.wrapping_sub(at) >= 1 << 63 {
                        remaining |= 1 << group;
                        continue;
                    }
                    let key = first + index;
                    deliver(
                        MidiEvent::note_off(0, (key / 128) as u8, (key % 128) as u8)
                            .from_input(MidiInputId(input as u16)),
                    );
                    after.store(0, Ordering::Release);
                    room -= 1;
                }
            }
            if groups | remaining != 0 {
                keys.groups.fetch_or(groups | remaining, Ordering::Release);
                self.ready.fetch_or(1 << input, Ordering::Release);
            }
        }
        if sources != 0 {
            self.ready.fetch_or(sources, Ordering::Release);
        }
    }
}

/// Advances the one-based position, reserving zero for a key without a release.
pub(crate) fn next_position(position: u64) -> u64 {
    position.wrapping_add(1).max(1)
}
