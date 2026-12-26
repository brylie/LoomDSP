//! Watches the display values behind the lights on screen, off the UI
//! thread, and wakes the UI only when a light visibly changes
//! (`docs/design/panels.md`, Redraw).
//!
//! Every message to the app redraws the window, so a plain timer would draw
//! 30 frames a second even when nothing moves. This watcher reads the
//! engine's display table on its own thread and sends a message only when a
//! light's brightness, or a meter's place in its range, changes by at least
//! one of 256 levels.
//!
//! A trigger light holds its flash: a read of 1.0 lights it at full, and it
//! fades to dark over [`FADE`]. The watcher is the only reader of trigger
//! values, because a read takes them (`docs/design/panels.md`, Lights for
//! one-sample triggers). It sends while a light fades, then nothing.
//!
//! With reduced motion on (module-faces.md, Reduced motion), a trigger
//! light holds at full for [`crate::motion::STEP`] with no fade, a
//! light drawn at its brightness steps every 250 ms, and a face's read
//! keeps the range of the last second's readings in a [`BandRing`], sent
//! when a quarter second ends. A step grid's playing step moves at most once
//! a quarter second too. Meters and readouts are the same either way.
//!
//! Which lights are on screen is a list the app sets after each update
//! ([`Watch`]). The thread follows the list and keeps each light's state by
//! light ([`Tracker`]), so a pan or zoom neither restarts it nor disturbs a
//! light that stays (`docs/design/panels.md`, Redraw, A pan or zoom does not
//! disturb a light).

pub mod readouts;

use crate::faces::BandRing;
use crate::motion::{STEP, Stepped};
use crate::watcher::{Outlet, Watched};
use kudelma_core::{
    DisplayFormat, DisplayKind, DisplayRange, DisplayReader, DisplaySource, ModuleDescriptor, Widget, WidgetKind,
};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// How often the watcher reads the display table: about 30 times a second.
pub const INTERVAL: Duration = Duration::from_millis(33);

/// The least time between two changes of a readout's text. Text that changes
/// faster cannot be read, and each change lays out text again.
pub const READOUT_INTERVAL: Duration = Duration::from_millis(100);

/// How long a trigger light takes to fade from full to dark.
pub const FADE: Duration = Duration::from_millis(120);

/// The most a Gate light shows once its gate is low: one level under full,
/// so it still draws as full, but a step lower. So the change is sent at
/// once, and a value of exactly 1.0 means "high now" for the screen reader,
/// while the light fades as a trigger's does (module-faces.md, A lamp beside
/// one jack).
///
/// A light carries one number, its brightness, so "is the gate high" rides
/// on it: [`Tracker::read`] makes a Gate light's value exactly 1.0 only
/// while the gate is high, and [`gate_is_on`] reads it back. Change both or
/// neither; `a_gate_lights_value_says_whether_the_gate_is_high` checks them.
pub const GATE_LOW_TOP: f32 = 254.0 / 255.0;

/// Whether a Gate light's value says the gate is high now, not fading after
/// it ([`GATE_LOW_TOP`]). The screen reader's "on" or "off".
pub fn gate_is_on(value: f32) -> bool {
    value > GATE_LOW_TOP
}

/// A light, by module ID, widget index, and read: the read is 0 for a
/// light, and the index in a face's `reads` for a face, which may read more
/// than one display value (module-faces.md, A face as a panel widget).
pub type Light = (u32, usize, usize);

/// The widget index under which a module's own texts read its display
/// values: a readout's own text and the tile's spoken line (panels.md,
/// Readout; canvas-accessibility.md, rule 19). The read is the display's
/// index. No widget has this index, so these readings draw nothing; both
/// texts read every display value from them, one reading of the table.
pub const TEXTS: usize = usize::MAX;

/// Whether a module forms text of its own from its display values: a
/// readout with its own text, or a spoken line.
pub fn forms_text(descriptor: &ModuleDescriptor) -> bool {
    descriptor.panel.spoken.is_some()
        || descriptor
            .panel
            .widgets
            .iter()
            .any(|widget| matches!(widget.kind, WidgetKind::Readout { text: Some(_), .. }))
        || descriptor.displays.iter().any(|display| display.text.is_some())
}

/// One light on screen, and where its value lives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Entry {
    pub light: Light,
    pub source: DisplaySource,
    /// The range a change is measured in, if it has one (see [`range`]). A
    /// meter on a display value may read outside 0 to 1.
    pub range: Option<DisplayRange>,
    /// The range that says how the light writes its value, if it is a
    /// readout (see [`readout`]), or a face's read.
    pub readout: Option<DisplayRange>,
    /// True for a response curve's band read, which keeps the range of its
    /// last second while motion is reduced (module-faces.md, The band). It
    /// is compared as a readout is, so `readout` alone cannot tell it. A
    /// face's other reads, such as Divide's counts, are plain readouts.
    pub face: bool,
    /// True for a step grid lane's playing step, read as the lane's index,
    /// and for a contour face's place and voices: compared by steps in its
    /// display's range, and while motion is reduced it moves at most once a
    /// quarter second, as a light drawn at its brightness does
    /// (panel-widgets.md, Step grid, Playing step; module-faces.md, One
    /// voice).
    pub playing: bool,
    /// True while motion is reduced: the app sets it with the list, so a
    /// change reaches the running thread at once.
    pub reduced: bool,
}

/// What the light thread sends: every light on the list as drawn and, while
/// motion is reduced, each face's range over the last second, by its read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sent {
    /// Every light on the list, as drawn.
    pub values: Vec<(Light, f32)>,
    /// Each face's lowest and highest reading over the last second, while
    /// motion is reduced.
    pub ranges: Vec<(Light, [f32; 2])>,
    /// The modules whose read-out the app should look at, and why
    /// (telemetry.md, Module read-outs).
    pub readouts: Vec<(u32, readouts::Wake)>,
}

impl From<Vec<(Light, f32)>> for Sent {
    fn from(values: Vec<(Light, f32)>) -> Self {
        Self {
            values,
            ..Self::default()
        }
    }
}

impl std::ops::Deref for Sent {
    type Target = [(Light, f32)];

    fn deref(&self) -> &Self::Target {
        &self.values
    }
}

/// The lights on screen, with the reader of the engine whose table they
/// read: what `App::watched_lights` builds.
#[derive(Clone)]
pub struct OnScreen {
    pub reader: DisplayReader,
    pub lights: Vec<Entry>,
    /// The modules on screen whose face draws a read-out.
    pub readouts: Vec<readouts::Entry>,
}

impl OnScreen {
    /// Reads every light once, as stored, with no thread: for `--frames`. A
    /// trigger light reads 1.0 if it fired since the last read, with no fade,
    /// so a trigger that fired during the run shows lit. Each read-out has
    /// moved, so a note that started since the last read shows as new.
    pub fn read(&self) -> Sent {
        let readings = read_all(&self.reader, &self.lights);
        let lights: Vec<_> = self
            .lights
            .iter()
            .zip(readings)
            .map(|(entry, value)| (entry.light, value))
            .collect();
        Sent {
            readouts: self
                .readouts
                .iter()
                .map(|entry| (entry.module, readouts::Wake::Moved))
                .collect(),
            ..lights.into()
        }
    }
}

/// What every light in `lights` reads now, in their order. Each value is
/// read once, however many lights show it: a trigger's read takes it, so a
/// second read would find nothing (`docs/design/panels.md`, One reading,
/// several widgets).
fn read_all(reader: &DisplayReader, lights: &[Entry]) -> Vec<f32> {
    let mut read: HashMap<DisplaySource, f32> = HashMap::new();
    lights
        .iter()
        .map(|entry| *read.entry(entry.source).or_insert_with(|| reader.read(entry.source)))
        .collect()
}

/// What the light thread needs for its whole life: the engine's reader, the
/// engine's generation, and the shared list of lights on screen, which the
/// app sets after each update. A pan or zoom changes the list, not the
/// watch, so it starts no thread (`docs/design/panels.md`, Redraw, At most
/// one thread per engine). The list travels with the reader, so it is never
/// read with another engine's reader.
#[derive(Clone)]
pub struct Watch {
    pub reader: DisplayReader,
    /// The lights on screen, as the app last set them.
    pub list: Watched<Vec<Entry>>,
    /// The read-outs on screen, set with the lights.
    pub readouts: Watched<Vec<readouts::Entry>>,
    /// Counts the engines the app has built. A new engine numbers its modules
    /// from 1 again, so the same lights can read a different table.
    pub generation: u64,
}

impl Hash for Watch {
    // The watcher restarts only with a new engine. Which lights are on
    // screen is in the list, which the running thread follows.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.generation.hash(state);
    }
}

/// What the light thread keeps for one light.
#[derive(Debug, Clone)]
struct Kept {
    /// Where the value was read: a new source starts the light again.
    source: DisplaySource,
    /// The step last sent, if any.
    last: Option<i32>,
    /// The face range last sent, if any.
    last_range: Option<[f32; 2]>,
    fade: Fade,
    /// A trigger light's hold, while motion is reduced.
    lit: Held,
    /// A brightness light's step, while motion is reduced.
    stepped: Stepped,
    /// A face read's last second, while motion is reduced.
    ring: BandRing,
    hold: ReadoutHold,
}

/// Each light's state on the light thread, kept by light, not by its place
/// in the list: its last step sent, its fade, and its readout hold. Pure,
/// with the time passed in, so a test can step it.
#[derive(Debug, Default)]
pub struct Tracker {
    kept: HashMap<Light, Kept>,
    /// The values each module's own texts read, held together by module.
    texts: HashMap<u32, TextsHold>,
}

/// What one read shows, when it differs from what was sent.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// Every light on the list, as drawn, and the faces' ranges.
    pub snapshot: Sent,
    /// The step each one shows, in the same order.
    steps: Vec<Option<i32>>,
}

impl Tracker {
    /// Takes one read of `lights` at `now`, `readings` in the list's order,
    /// and gives what to send if any light shows a different step. A light
    /// that left the list is forgotten, and so is one whose source changed.
    /// A light new to the list has no last step, so its first reading is
    /// sent. A trigger or gate light new to the list throws its first read
    /// away and starts dark: the latch holds any trigger or gate since it
    /// was last read, however long ago.
    pub fn read(&mut self, lights: &[Entry], readings: &[f32], now: Instant) -> Option<Change> {
        let listed: HashMap<Light, DisplaySource> = lights.iter().map(|entry| (entry.light, entry.source)).collect();
        self.kept.retain(|light, kept| listed.get(light) == Some(&kept.source));
        let texts = self.hold_texts(lights, readings, now);
        let mut values = Vec::with_capacity(lights.len());
        let mut last = Vec::with_capacity(lights.len());
        let mut ranges = Vec::new();
        let mut range_moved = false;
        for (entry, &reading) in lights.iter().zip(readings) {
            let new = !self.kept.contains_key(&entry.light);
            let kept = self.kept.entry(entry.light).or_insert_with(|| Kept {
                source: entry.source,
                last: None,
                last_range: None,
                fade: Fade::default(),
                lit: Held::default(),
                stepped: Stepped::default(),
                ring: BandRing::default(),
                hold: ReadoutHold::default(),
            });
            let reading = if new && matches!(entry.source.kind(), DisplayKind::Trigger | DisplayKind::Gate) {
                0.0
            } else {
                reading
            };
            // A light that names its values is still drawn at its brightness,
            // so reduced motion steps it as any other light.
            let brightness = entry.readout.is_none()
                && entry
                    .range
                    .is_none_or(|range| matches!(range.format, DisplayFormat::Choices(_)));
            let mut value = match entry.source.kind() {
                DisplayKind::Trigger if entry.reduced => kept.lit.brightness(reading, now),
                DisplayKind::Trigger => kept.fade.brightness(reading, now),
                // A gate is full while high, then ends as a trigger does:
                // the same fade, or hold, from its last lit read.
                DisplayKind::Gate => {
                    let shown = if entry.reduced {
                        kept.lit.brightness(reading, now)
                    } else {
                        kept.fade.brightness(reading, now)
                    };
                    // Exactly 1.0 only while high, so `gate_is_on` can tell.
                    if reading > 0.0 { 1.0 } else { shown.min(GATE_LOW_TOP) }
                }
                // A voice value reads as a level from voice 1 here.
                DisplayKind::Level | DisplayKind::Voices if entry.reduced && (brightness || entry.playing) => {
                    kept.stepped.held(reading, now)
                }
                DisplayKind::Level | DisplayKind::Voices => reading,
            };
            // Full motion forgets the last second, so reduced motion turned
            // on again starts a fresh one.
            if !entry.reduced {
                kept.ring = BandRing::default();
                kept.last_range = None;
            }
            if entry.face && entry.reduced {
                // The ring takes every read, before the readout hold thins
                // them, and its range shows the last second's.
                kept.ring.push(reading, now);
                value = kept.stepped.held(reading, now);
                if let Some(range) = kept.ring.range() {
                    ranges.push((entry.light, range));
                    range_moved |= kept.last_range != Some(range);
                }
            } else if let Some(range) = &entry.readout {
                // A module's own text may change where the range's number
                // does not, such as a note's cents or a peak falling to
                // silence, so any change of a value it reads counts.
                value = if entry.light.1 == TEXTS {
                    texts.get(&(entry.light.0, entry.light.2)).copied().unwrap_or(value)
                } else {
                    kept.hold.held(value, range, now)
                };
            }
            values.push(value);
            last.push(kept.last);
        }
        let meters: Vec<_> = lights.iter().map(|entry| entry.range).collect();
        let readouts: Vec<_> = lights.iter().map(|entry| entry.readout).collect();
        let steps = match changed(&last, &values, &meters, &readouts) {
            Some(steps) => steps,
            None if range_moved => last,
            None => return None,
        };
        Some(Change {
            snapshot: Sent {
                values: lights.iter().map(|entry| entry.light).zip(values).collect(),
                ranges,
                readouts: Vec::new(),
            },
            steps,
        })
    }

    /// The values each module's own texts show after this read, by module
    /// and display index. A module's values are held together, so its text
    /// never joins a value from one interval with a value from another,
    /// such as a new held state beside an old time. A module whose text
    /// lights are new, or read a new source, starts a fresh hold, as each
    /// light does, so a module restored by undo shows its reading at once.
    /// Called after `kept` forgets the lights whose source changed.
    fn hold_texts(&mut self, lights: &[Entry], readings: &[f32], now: Instant) -> HashMap<(u32, usize), f32> {
        let mut fresh: HashMap<u32, Vec<(usize, f32)>> = HashMap::new();
        for (entry, &reading) in lights.iter().zip(readings) {
            if entry.light.1 == TEXTS && entry.readout.is_some() {
                fresh.entry(entry.light.0).or_default().push((entry.light.2, reading));
                if !self.kept.contains_key(&entry.light) {
                    self.texts.remove(&entry.light.0);
                }
            }
        }
        // Only frees the holds of modules no longer listed: one that comes
        // back has new lights, and starts fresh above.
        self.texts.retain(|id, _| fresh.contains_key(id));
        let mut held = HashMap::new();
        for (id, reads) in fresh {
            let shown = self.texts.entry(id).or_default().held(reads, now);
            held.extend(shown.iter().map(|&(index, value)| ((id, index), value)));
        }
        held
    }

    /// `change` reached the app: its steps are what the lights show now.
    pub fn sent(&mut self, change: &Change) {
        for ((light, _), &step) in change.snapshot.values.iter().zip(&change.steps) {
            if let Some(kept) = self.kept.get_mut(light) {
                kept.last = step;
            }
        }
        for (light, range) in &change.snapshot.ranges {
            if let Some(kept) = self.kept.get_mut(light) {
                kept.last_range = Some(*range);
            }
        }
    }
}

/// What a readout last showed, so its text changes at most 10 times a second
/// and only when it would look different (panel-widgets.md, Readout). The
/// snapshot carries every entry, so a light fading at 30 Hz would otherwise
/// carry fresh readout values with it.
#[derive(Debug, Clone, Default)]
pub struct ReadoutHold {
    value: f32,
    text: String,
    at: Option<Instant>,
}

impl ReadoutHold {
    /// The value to show at `now`, after a read of `reading`: the held one
    /// until the text changes and [`READOUT_INTERVAL`] has passed.
    pub fn held(&mut self, reading: f32, range: &DisplayRange, now: Instant) -> f32 {
        let too_soon = self
            .at
            .is_some_and(|at| now.saturating_duration_since(at) < READOUT_INTERVAL);
        if too_soon {
            return self.value;
        }
        let text = range.text(reading);
        if self.at.is_none() || text != self.text {
            self.value = reading;
            self.text = text;
            self.at = Some(now);
        }
        self.value
    }
}

/// What one module's own texts last read: every display value they read,
/// taken together. Any change of any value counts, once
/// [`READOUT_INTERVAL`] has passed, because only the module's text function
/// knows how a value is written, and the range's number can stay the same
/// while the text changes.
#[derive(Debug, Clone, Default)]
pub struct TextsHold {
    values: Vec<(usize, f32)>,
    at: Option<Instant>,
}

impl TextsHold {
    /// The values to show at `now`, after a read of `reads`, by display
    /// index: the held ones until any value changes and the interval has
    /// passed, then all of `reads` at once.
    pub fn held(&mut self, reads: Vec<(usize, f32)>, now: Instant) -> &[(usize, f32)] {
        let too_soon = self
            .at
            .is_some_and(|at| now.saturating_duration_since(at) < READOUT_INTERVAL);
        let same = reads.len() == self.values.len()
            && reads
                .iter()
                .zip(&self.values)
                .all(|(a, b)| a.0 == b.0 && a.1.to_bits() == b.1.to_bits());
        if self.at.is_none() || (!too_soon && !same) {
            self.values = reads;
            self.at = Some(now);
        }
        &self.values
    }
}

/// When a trigger light last flashed, so it can fade over [`FADE`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Fade {
    lit_at: Option<Instant>,
}

impl Fade {
    /// Brightness at `now`, after a read of `reading`. A reading above 0
    /// starts a new flash at full. Otherwise the last flash fades
    /// linearly, and is dark from [`FADE`] after it.
    pub fn brightness(&mut self, reading: f32, now: Instant) -> f32 {
        if reading > 0.0 {
            self.lit_at = Some(now);
        }
        let Some(lit_at) = self.lit_at else {
            return 0.0;
        };
        let left = 1.0 - now.saturating_duration_since(lit_at).as_secs_f32() / FADE.as_secs_f32();
        if left <= 0.0 {
            self.lit_at = None;
            0.0
        } else {
            left
        }
    }
}

/// A trigger light's hold while motion is reduced: lit at full when it
/// fires, then dark [`STEP`] later with no fade, at any tempo. A fire within
/// the hold keeps it lit (module-faces.md, Reduced motion).
#[derive(Debug, Clone, Copy, Default)]
pub struct Held {
    lit_at: Option<Instant>,
}

impl Held {
    /// Brightness at `now`, after a read of `reading`: 1 within [`STEP`]
    /// of the last fire, else 0.
    pub fn brightness(&mut self, reading: f32, now: Instant) -> f32 {
        if reading > 0.0 {
            self.lit_at = Some(now);
        }
        match self.lit_at {
            Some(at) if now.saturating_duration_since(at) < STEP => 1.0,
            _ => {
                self.lit_at = None;
                0.0
            }
        }
    }
}

/// Brightness as drawn: 256 levels. A value at level 0 is dark: the last one sent as a
/// light goes out is anywhere under half a level, and not always 0.
pub fn level(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The range a change in `widget`'s value is measured in, if it has one: what
/// it shows. A meter on a display value shows its place in the value's range.
/// A light draws its value as brightness, whatever the range, so it has none,
/// unless its display names its values: then its text says the name, so it is
/// measured by the name's index, and a change between two dark values still
/// reaches the hover text and a screen reader.
pub fn range(descriptor: &ModuleDescriptor, widget: &Widget) -> Option<DisplayRange> {
    let named = || {
        let display = descriptor
            .displays
            .iter()
            .find(|display| display.name == widget.bind())?;
        matches!(display.range.format, DisplayFormat::Choices(_)).then_some(display.range)
    };
    match widget.kind {
        WidgetKind::Light => named(),
        // A ring is a step: compared by whole steps in its display's range.
        WidgetKind::Ring { .. } => descriptor
            .displays
            .iter()
            .find(|display| display.name == widget.bind())
            .map(|display| display.range),
        _ => descriptor.meter_display(widget).map(|display| display.range),
    }
}

/// The range that says how `widget` writes its value, if it is a readout.
pub fn readout(descriptor: &ModuleDescriptor, widget: &Widget) -> Option<DisplayRange> {
    matches!(widget.kind, WidgetKind::Readout { .. })
        .then(|| descriptor.displays.iter().find(|display| display.name == widget.bind()))
        .flatten()
        .map(|display| display.range)
}

/// A reading as a step that shows. A light has 256 levels, or one step for
/// each name when its display names its values. A meter has as many steps
/// across its range, and more past its ends: the bar stops there, but its text
/// still says the value.
fn step(reading: f32, range: Option<DisplayRange>) -> i32 {
    match range {
        // A value with names is one step per name.
        Some(range) if matches!(range.format, DisplayFormat::Choices(_)) => (reading - range.min).round() as i32,
        Some(range) => ((reading - range.min) / (range.max - range.min) * 255.0).round() as i32,
        None => i32::from(level(reading)),
    }
}

/// The steps of `readings`, if any differs from `last`. A held readout value
/// only changes when its text does, so any change at all counts for it.
pub fn changed(
    last: &[Option<i32>],
    readings: &[f32],
    ranges: &[Option<DisplayRange>],
    readouts: &[Option<DisplayRange>],
) -> Option<Vec<Option<i32>>> {
    let steps: Vec<Option<i32>> = readings
        .iter()
        .zip(ranges)
        .zip(readouts)
        .map(|((&reading, &range), readout)| {
            Some(if readout.is_some() {
                reading.to_bits() as i32
            } else {
                step(reading, range)
            })
        })
        .collect();
    (steps != last).then_some(steps)
}

/// Reads the lights on the watch's list and sends their values when one
/// visibly changes. The first reading of each light is always sent. Each
/// turn goes: wait, check closed, read the table, compare, and send. It
/// waits on the list for up to [`INTERVAL`], so a new list is read at once,
/// and a dropped handle ends the thread at once.
pub fn run(watch: &Watch, tx: Outlet<Sent>) {
    let mut tracker = Tracker::default();
    let mut read_outs = readouts::Readouts::default();
    // Nothing seen yet, so the first wait returns at once.
    let mut seen = None;
    loop {
        tx.wait(&watch.list, seen, INTERVAL);
        if tx.is_closed() {
            break;
        }
        let (lights, version) = watch.list.get();
        seen = Some(version);
        let readings = read_all(&watch.reader, &lights);
        let now = Instant::now();
        let change = tracker.read(&lights, &readings, now);
        let (on_screen, _) = watch.readouts.get();
        let due = read_outs.due(&on_screen, now);
        if change.is_some() || !due.is_empty() {
            let mut sent = change.as_ref().map(|c| c.snapshot.clone()).unwrap_or_default();
            sent.readouts = due.iter().map(|due| (due.module, due.wake)).collect();
            match tx.try_send(sent) {
                Ok(()) => {
                    if let Some(change) = &change {
                        tracker.sent(change);
                    }
                    read_outs.sent(&on_screen, &due, now);
                }
                // The UI has not taken the last one yet: try again next
                // time, with fresh values.
                Err(e) if e.is_full() => {}
                Err(_) => break,
            }
        }
    }
}

#[cfg(test)]
mod tests;
