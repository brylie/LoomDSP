//! Module display values: the latest few numbers each module publishes for
//! lights on its panel (ADR-0013). Spec: `docs/design/panels.md`, Display
//! values.
//!
//! One table of atomics, allocated once with the engine. The engine stores
//! after each block; the controller loads whenever the UI draws. Nothing
//! waits and nothing allocates, and only the latest value is kept.
//!
//! A `Trigger` value is latched instead: the engine stores with `max`, so a
//! 1.0 stays until the UI reads it, and the UI reads it with `swap(0)`.
//! Many blocks pass between two frames, so the light then shows "fired since
//! the last read". The table has one reader for trigger values, the UI
//! (`docs/design/panels.md`, Lights for one-sample triggers).
//!
//! A `Gate` value holds two bits, not a float: "high" for the latest
//! published value and "latch" for "high since the last read". Reading
//! clears only the latch, so a held gate stays lit and a gate shorter than a
//! frame still shows once (`docs/design/telemetry.md`, Gate values). Which
//! path a value takes is decided in one place, [`Cell::of`].
//!
//! Each slot also stores the ID of the module that owns it. A reader that
//! asks for module 7 gets 0 unless slot owner and module agree, before and
//! after reading the value. So a new module in a reused slot never shows the
//! values of the module that was there before.
//!
//! Each slot also has [`MAX_VOICE_VALUES`] cells and a voice count, for one
//! display value from each voice of a module a face watches
//! (`docs/design/telemetry.md`, Voice values). They share the slot's owner
//! check.

use crate::descriptor::{DisplayKind, MAX_DISPLAYS, MAX_VOICE_VALUES};
use std::sync::atomic::{AtomicU16, AtomicU32, Ordering};

/// A Gate cell's low 16 bits: bit k is set while gate k was high in the
/// latest published block.
const HIGH: u32 = 0xFFFF;
/// How far a Gate cell's latch bits sit above its high bits: bit k + 16 is
/// set while gate k was high since the last read.
const LATCH_SHIFT: u32 = 16;

/// How the table stores one display value. The one place that turns a
/// [`DisplayKind`] into a storage path, for the engine's writes and the
/// reader's reads alike, so a Gate cell never goes through the float path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cell {
    /// The latest value, as float bits.
    Value,
    /// A latched trigger, as float bits from 0 to 1.
    Trigger,
    /// A gate mask, as the [`HIGH`] bits and the latch bits above them
    /// ([`LATCH_SHIFT`]).
    Gate,
}

impl Cell {
    /// The storage path for a display value of `kind`.
    pub(crate) const fn of(kind: DisplayKind) -> Self {
        match kind {
            DisplayKind::Level | DisplayKind::Voices => Self::Value,
            DisplayKind::Trigger => Self::Trigger,
            DisplayKind::Gate => Self::Gate,
        }
    }
}

/// Which values of one module latch: one bit per value for each latched
/// path. Made once when the module is added, from its display kinds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Latches {
    triggers: u8,
    gates: u8,
}

impl Latches {
    /// The latches for a module whose display values have these kinds, in
    /// order. A value past [`MAX_DISPLAYS`] is ignored.
    pub(crate) fn of(kinds: impl IntoIterator<Item = DisplayKind>) -> Self {
        let mut latches = Self::default();
        for (i, kind) in kinds.into_iter().enumerate().take(MAX_DISPLAYS) {
            match Cell::of(kind) {
                Cell::Value => {}
                Cell::Trigger => latches.triggers |= 1 << i,
                Cell::Gate => latches.gates |= 1 << i,
            }
        }
        latches
    }

    fn pack(self) -> u16 {
        u16::from(self.triggers) | (u16::from(self.gates) << 8)
    }

    fn cell(packed: u16, index: usize) -> Cell {
        if packed & (1 << index) != 0 {
            Cell::Trigger
        } else if packed & (1 << (index + 8)) != 0 {
            Cell::Gate
        } else {
            Cell::Value
        }
    }
}

/// Owner value of a slot with no module. Module IDs count up from 1, so
/// no module has this one.
const NO_OWNER: u32 = u32::MAX;

pub(crate) struct DisplayTable {
    owners: Box<[AtomicU32]>,
    values: Box<[AtomicU32]>,
    /// Each slot's [`Latches`], packed: which values are `Trigger` and
    /// which are `Gate`. Written and read by the engine only.
    latches: Box<[AtomicU16]>,
    /// One value from each of the first [`MAX_VOICE_VALUES`] voices of each
    /// slot's module, while a face watches it.
    voices: Box<[AtomicU32]>,
    /// How many voices each slot's module plays, counting past
    /// [`MAX_VOICE_VALUES`]; 0 while it is not watched.
    voice_counts: Box<[AtomicU32]>,
}

impl DisplayTable {
    pub fn new(slots: usize) -> Self {
        Self {
            owners: (0..slots).map(|_| AtomicU32::new(NO_OWNER)).collect(),
            values: (0..slots * MAX_DISPLAYS).map(|_| AtomicU32::new(0)).collect(),
            latches: (0..slots).map(|_| AtomicU16::new(0)).collect(),
            voices: (0..slots * MAX_VOICE_VALUES).map(|_| AtomicU32::new(0)).collect(),
            voice_counts: (0..slots).map(|_| AtomicU32::new(0)).collect(),
        }
    }

    fn voice_cells(&self, slot: usize) -> &[AtomicU32] {
        &self.voices[slot * MAX_VOICE_VALUES..(slot + 1) * MAX_VOICE_VALUES]
    }

    fn values(&self, slot: usize) -> &[AtomicU32] {
        &self.values[slot * MAX_DISPLAYS..(slot + 1) * MAX_DISPLAYS]
    }

    /// Engine: gives `slot` to module `owner`, with every value at 0, so
    /// no latch of the module before shows.
    pub fn claim(&self, slot: usize, owner: u32, latches: Latches) {
        self.owners[slot].store(NO_OWNER, Ordering::Release);
        self.latches[slot].store(latches.pack(), Ordering::Relaxed);
        for value in self.values(slot) {
            value.store(0, Ordering::Release);
        }
        self.voice_counts[slot].store(0, Ordering::Release);
        for cell in self.voice_cells(slot) {
            cell.store(0, Ordering::Release);
        }
        self.owners[slot].store(owner, Ordering::Release);
    }

    /// Engine: marks `slot` as empty.
    pub fn release(&self, slot: usize) {
        self.owners[slot].store(NO_OWNER, Ordering::Release);
        self.voice_counts[slot].store(0, Ordering::Release);
    }

    /// Engine: display value `index` as `slot`'s module last published it,
    /// for its first voice's voice value. Reading does not take a latch.
    pub fn latest(&self, slot: usize, index: usize) -> f32 {
        let bits = self.values(slot)[index].load(Ordering::Relaxed);
        match Latches::cell(self.latches[slot].load(Ordering::Relaxed), index) {
            Cell::Gate => mask_value(bits & HIGH),
            Cell::Value | Cell::Trigger => f32::from_bits(bits),
        }
    }

    /// Engine: stores voice `voice`'s value of `slot`'s module. A voice past
    /// [`MAX_VOICE_VALUES`] is not stored.
    pub fn write_voice(&self, slot: usize, voice: usize, value: f32) {
        if let Some(cell) = self.voice_cells(slot).get(voice) {
            cell.store(value.to_bits(), Ordering::Release);
        }
    }

    /// Engine: stores how many voices `slot`'s module plays, after their
    /// values, so a reader that sees the count sees the values.
    pub fn set_voice_count(&self, slot: usize, count: usize) {
        self.voice_counts[slot].store(u32::try_from(count).unwrap_or(u32::MAX), Ordering::Release);
    }

    /// Controller: the voice values of module `owner` in `slot` into `out`,
    /// and how many voices it plays. 0 while the slot belongs to another
    /// module or no face watches it, with `out` all 0. Only
    /// `out[..count.min(MAX_VOICE_VALUES)]` holds values.
    pub fn read_voices(&self, slot: usize, owner: u32, out: &mut [f32; MAX_VOICE_VALUES]) -> usize {
        out.fill(0.0);
        if self.owners[slot].load(Ordering::Acquire) != owner {
            return 0;
        }
        let count = self.voice_counts[slot].load(Ordering::Acquire) as usize;
        for (out, cell) in out.iter_mut().zip(self.voice_cells(slot)) {
            *out = f32::from_bits(cell.load(Ordering::Acquire));
        }
        if self.owners[slot].load(Ordering::Acquire) != owner {
            out.fill(0.0);
            return 0;
        }
        count
    }

    /// Engine: stores the values `slot`'s module wrote this block. A
    /// trigger value is latched: it only rises until the reader takes it. A
    /// gate value is a mask: each gate in it sets its "high" and its latch,
    /// and each gate not in it clears its "high" only.
    pub fn write(&self, slot: usize, values: &[f32]) {
        let latches = self.latches[slot].load(Ordering::Relaxed);
        for (i, (cell, value)) in self.values(slot).iter().zip(values).enumerate() {
            // Release, so a reader that sees this value also sees an owner
            // change that came before it (see `read`).
            match Latches::cell(latches, i) {
                Cell::Trigger => {
                    // Clamped to 0 to 1, NaN to 0. For floats that are not
                    // negative, a larger value has larger bits, so
                    // `fetch_max` on the bits is `max` on the values.
                    let fired = if *value > 0.0 { value.min(1.0) } else { 0.0 };
                    cell.fetch_max(fired.to_bits(), Ordering::Release);
                }
                Cell::Gate => {
                    // A module publishes a whole number from 0 to 65535, bit
                    // k for gate k, having decided "high" by the engine's
                    // gate threshold when it recorded. Anything else is a
                    // module bug: a debug build stops, a release build
                    // publishes 0.
                    debug_assert!(gate_mask(*value).is_some(), "a gate value is a mask, not {value}");
                    let mask = gate_mask(*value).unwrap_or(0);
                    // Why no short gate is lost: every write and read of a
                    // gate cell is a read-modify-write on this one atomic,
                    // so they all fall in one total order. The OR comes
                    // first: it sets "high" and the latch of each gate in
                    // the mask, and only a read clears a latch, and that
                    // read returns the latch it cleared, so it reads lit.
                    // The AND then clears "high" of each gate not in the
                    // mask, and never touches a latch. A read between the
                    // two sees a gate that just went low as still high: one
                    // extra lit read, which is allowed. This holds while
                    // the slot keeps its owner: a reader of the old owner
                    // caught across a `claim` can take the new module's
                    // first latch, as a trigger's `swap` can.
                    if mask != 0 {
                        cell.fetch_or(mask | mask << LATCH_SHIFT, Ordering::Release);
                    }
                    if mask != HIGH {
                        cell.fetch_and(!(!mask & HIGH), Ordering::Release);
                    }
                }
                Cell::Value => cell.store(value.to_bits(), Ordering::Release),
            }
        }
    }

    /// Controller: value `index` of module `owner` in `slot`, or 0 while the
    /// slot belongs to another module. A trigger value is taken: the cell
    /// goes back to 0, so the next read shows only triggers after this one.
    /// A gate value is a mask of the gates high now or since the last read,
    /// and the read clears only the latches, so a gate still high reads lit
    /// next time.
    pub fn read(&self, slot: usize, owner: u32, index: usize, cell: Cell) -> f32 {
        if self.owners[slot].load(Ordering::Acquire) != owner {
            return 0.0;
        }
        let atomic = &self.values(slot)[index];
        let value = match cell {
            Cell::Trigger => f32::from_bits(atomic.swap(0, Ordering::AcqRel)),
            Cell::Gate => mask_value(atomic.fetch_and(HIGH, Ordering::AcqRel)),
            Cell::Value => f32::from_bits(atomic.load(Ordering::Acquire)),
        };
        // If the slot changed hands while we read, the value may belong to
        // the next module. Its owner change is visible by now.
        if self.owners[slot].load(Ordering::Acquire) != owner {
            return 0.0;
        }
        value
    }
}

impl DisplayTable {
    /// Controller: gate `gate` of gate value `index` of module `owner` in
    /// `slot`, 1.0 if high now or since its last read, else 0.0, or 0 while
    /// the slot belongs to another module. The read clears that gate's latch
    /// only, so the other gates' readers still see theirs.
    pub(crate) fn read_gate(&self, slot: usize, owner: u32, index: usize, gate: u8) -> f32 {
        if self.owners[slot].load(Ordering::Acquire) != owner {
            return 0.0;
        }
        let high = 1 << gate;
        let bits = self.values(slot)[index].fetch_and(!(high << LATCH_SHIFT), Ordering::AcqRel);
        if self.owners[slot].load(Ordering::Acquire) != owner {
            return 0.0;
        }
        f32::from(mask_value(bits) as u32 & high != 0)
    }

    /// UI thread: the mask of the gates of display `index` of `slot` that
    /// were high in the last block published, or 0 while the slot belongs
    /// to another module. It only loads the cell, so the latches stay for
    /// the one reader that takes them.
    pub(crate) fn read_now(&self, slot: usize, owner: u32, index: usize) -> f32 {
        if self.owners[slot].load(Ordering::Acquire) != owner {
            return 0.0;
        }
        let bits = self.values(slot)[index].load(Ordering::Acquire);
        if self.owners[slot].load(Ordering::Acquire) != owner {
            return 0.0;
        }
        mask_value(bits & HIGH)
    }
}

/// The mask a published gate value stands for: a whole number from 0 to
/// 65535, bit k for gate k. `None` for any other value: NaN, a negative or
/// infinite one, one past 65535, or one that is not whole.
pub(crate) fn gate_mask(value: f32) -> Option<u32> {
    (value >= 0.0 && value <= HIGH as f32 && value.fract() == 0.0).then_some(value as u32)
}

/// The mask a gate cell's bits show: each gate that is high, or was since
/// the last read, as a whole number.
fn mask_value(bits: u32) -> f32 {
    ((bits & HIGH) | (bits >> LATCH_SHIFT)) as f32
}

/// Where one display value lives: a slot, the module that should own it,
/// and an index. Get one from
/// [`Controller::display_source`](crate::Controller::display_source).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DisplaySource {
    slot: usize,
    owner: u32,
    index: usize,
    kind: DisplayKind,
    /// For a [`DisplayKind::Voices`] value read one voice at a time: the
    /// voice's cell, from 0, or [`MAX_VOICE_VALUES`] for the count.
    voice: Option<usize>,
    /// For a [`DisplayKind::Gate`] value read by [`DisplaySource::now`]:
    /// its last published value, without taking the latch.
    now: bool,
    /// For a [`DisplayKind::Gate`] mask read one gate at a time, by
    /// [`DisplaySource::gate`]: the gate's bit, from 0.
    gate: Option<u8>,
}

impl DisplaySource {
    pub(crate) fn new(slot: usize, owner: u32, index: usize, kind: DisplayKind) -> Self {
        Self {
            slot,
            owner,
            index,
            kind,
            voice: None,
            now: false,
            gate: None,
        }
    }

    /// Gate `gate` (from 0) of this [`DisplayKind::Gate`] mask, read on its
    /// own as 1.0 or 0.0, in either order with [`DisplaySource::now`]. Its
    /// read takes only that gate's latch, so each
    /// gate of one display can have its own light, and each light sees every
    /// short gate of its own (`docs/design/telemetry.md`, Gate values, rule
    /// 5). Another kind is returned as it is.
    pub fn gate(self, gate: u8) -> Self {
        // A gate read `now` is a Level by kind, and still a mask.
        if self.kind != DisplayKind::Gate && !self.now {
            return self;
        }
        debug_assert!(gate < 16, "a gate mask holds 16 gates, not {gate}");
        Self {
            gate: Some(gate),
            ..self
        }
    }

    /// This [`DisplayKind::Gate`] value as its last published value, the
    /// mask of the gates high at any frame of the last block, read as a
    /// [`DisplayKind::Level`]: it only loads the cell and never takes the
    /// latches, so the gates' lights still see a short gate. A gate that
    /// ends inside a block reads high until the next block publishes.
    /// A module's own texts read a gate so, as its spoken line says "open"
    /// or "held" (`docs/design/telemetry.md`, Gate values, rule 5). Another
    /// kind is returned as it is.
    pub fn now(self) -> Self {
        if self.kind != DisplayKind::Gate {
            return self;
        }
        Self {
            kind: DisplayKind::Level,
            now: true,
            ..self
        }
    }

    /// This [`DisplayKind::Voices`] value as voice `voice` (from 0) of the
    /// module's voice values, or, at `voice` [`MAX_VOICE_VALUES`], how many
    /// voices it plays, so the light thread reads each voice as one light
    /// (`docs/design/telemetry.md`, Voice values). `None` for another kind
    /// or a voice past the count's place.
    pub fn voice(self, voice: usize) -> Option<Self> {
        (self.kind == DisplayKind::Voices && voice <= MAX_VOICE_VALUES).then_some(Self {
            voice: Some(voice),
            ..self
        })
    }

    /// Whether the value is a level or a latched trigger.
    pub fn kind(&self) -> DisplayKind {
        self.kind
    }
}

/// Where one module's voice values live: its slot and the module that
/// should own it. Get one from
/// [`Controller::voice_source`](crate::Controller::voice_source).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VoiceSource {
    slot: usize,
    owner: u32,
}

impl VoiceSource {
    pub(crate) fn new(slot: usize, owner: u32) -> Self {
        Self { slot, owner }
    }
}

/// Reads display values from any thread, for example a UI timer that only
/// wakes the UI when a light changes. Cheap to clone.
#[derive(Clone)]
pub struct DisplayReader {
    table: std::sync::Arc<DisplayTable>,
}

impl std::fmt::Debug for DisplayReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DisplayReader")
    }
}

impl DisplayReader {
    pub(crate) fn new(table: std::sync::Arc<DisplayTable>) -> Self {
        Self { table }
    }

    /// The latest value, or 0 while the slot belongs to another module.
    ///
    /// A [`DisplayKind::Trigger`] value is 1.0 if a trigger arrived since
    /// the last read, and reading it clears it. A [`DisplayKind::Gate`]
    /// value is 1.0 if the gate is high or was since the last read, and
    /// reading clears the "since". So only one reader, the UI, may read
    /// trigger and gate values.
    pub fn read(&self, source: DisplaySource) -> f32 {
        if let Some(voice) = source.voice {
            let mut values = [0.0; MAX_VOICE_VALUES];
            let count = self.table.read_voices(source.slot, source.owner, &mut values);
            return match values.get(voice) {
                Some(&value) if voice < count => value,
                Some(_) => 0.0,
                None => count as f32,
            };
        }
        if source.now {
            let mask = self.table.read_now(source.slot, source.owner, source.index);
            return source
                .gate
                .map_or(mask, |gate| f32::from((mask as u32 >> gate) & 1 == 1));
        }
        if let Some(gate) = source.gate {
            return self.table.read_gate(source.slot, source.owner, source.index, gate);
        }
        self.table
            .read(source.slot, source.owner, source.index, Cell::of(source.kind))
    }

    /// The latest voice values of a watched module into `out`, voice 1
    /// first, and how many voices it plays. The count can pass
    /// [`MAX_VOICE_VALUES`]: the cells hold the first 16, so only
    /// `out[..count.min(MAX_VOICE_VALUES)]` holds values. 0, with `out` all
    /// 0, while the slot belongs to another module or no face watches it
    /// (`docs/design/telemetry.md`, Voice values).
    pub fn voices(&self, source: VoiceSource, out: &mut [f32; MAX_VOICE_VALUES]) -> usize {
        self.table.read_voices(source.slot, source.owner, out)
    }
}

/// Remembers whether something happened at any frame since the module last
/// published its display values: a trigger fired, or a gate was high.
///
/// Set it in [`Module::process`](crate::Module::process) and take it in
/// [`Module::displays`](crate::Module::displays). In a feedback loop the
/// engine calls `process` once per frame but `displays` once per block, so
/// clearing the flag in `process` would lose a one-frame event. `displays`
/// takes `&self`, so the flag is a `Cell`. It never changes the audio.
#[derive(Debug, Default, Clone)]
pub struct BlockFlag(std::cell::Cell<bool>);

impl BlockFlag {
    /// Remembers the event if `fired` is true. False leaves the flag alone.
    pub fn record(&self, fired: bool) {
        if fired {
            self.0.set(true);
        }
    }

    /// 1.0 if the event happened since the last take, else 0.0. Clears it.
    pub fn take(&self) -> f32 {
        if self.0.replace(false) { 1.0 } else { 0.0 }
    }

    /// Forgets an event not yet taken, as when a module resets.
    pub fn clear(&self) {
        self.0.set(false);
    }
}

#[cfg(test)]
mod tests;
