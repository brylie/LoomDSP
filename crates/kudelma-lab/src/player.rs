//! Plays one instrument: live from the page, or from a scene.

use crate::instrument::{Entry, Instrument, Play, Scale, catalogue};
use crate::scene::{Lfo, Scene};
use std::f64::consts::TAU;

/// The largest sample the lab lets out.
pub const LIMIT: f32 = 1.0;

/// The lowest pitch the lab plays, in hertz.
pub const LOWEST: f32 = 30.0;

/// The highest pitch the lab plays, in hertz: above a glockenspiel's and a
/// celesta's top C, at 4186 Hz.
pub const HIGHEST: f32 = 5000.0;

/// The most notes one instrument of a scene can hold at once. Each part of a
/// scene has its own, so a whole ensemble can play.
pub const MOST_VOICES: usize = 16;

/// How many notes the page can hold at once.
pub const LIVE_VOICES: usize = 8;

/// The level of the softest note of a blown or bowed instrument, as a share of
/// the hardest. A round number of our own.
const SOFTEST: f32 = 0.25;

/// How fast a control glides to a new value: its time constant, in seconds.
const GLIDE_SECONDS: f32 = 0.01;

/// One copy of the instrument and the note it plays.
struct Voice {
    instrument: Box<dyn Instrument>,
    hz: f32,
    gate: bool,
    strike: bool,
    velocity: f32,
    /// How loud the voice is now, gliding to what its velocity asks for.
    gain: f32,
    /// The key that plays it, when a person does.
    key: Option<u32>,
    /// Counts the notes, so the oldest is known.
    order: u64,
}

/// A key that is down.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Key {
    key: u32,
    hz: f32,
    velocity: f32,
}

/// What went wrong while playing, counted in samples.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Faults {
    /// Samples that were not finite. The copy that gave one starts again.
    pub not_finite: u32,
    /// Samples held at [`LIMIT`].
    pub limited: u32,
}

/// A scene being played.
struct Run {
    scene: Scene,
    /// The voice of each note, in the scene's order.
    voices: Vec<usize>,
    frame: u64,
}

/// Value number `step` of the random source, from -1 to 1: the same every time.
fn scattered(step: u32) -> f32 {
    // A step of its own for each seed, as neighbours give near values.
    let mut seed = step.wrapping_mul(2_654_435_761) | 1;
    for _ in 0..4 {
        kudelma_dsp::noise::next_white(&mut seed);
    }
    kudelma_dsp::noise::next_white(&mut seed)
}

/// Plays one instrument of the [`catalogue`] on one or more voices.
pub struct Player {
    entry: &'static Entry,
    rate: f32,
    voices: Vec<Voice>,
    targets: Vec<f32>,
    controls: Vec<f32>,
    glide: f32,
    lfo: Option<Lfo>,
    random: Option<Lfo>,
    /// Samples since the LFO and the random source started.
    lfo_frame: u64,
    run: Option<Run>,
    faults: Faults,
    /// The keys that are down, the last pressed at the end.
    keys: Vec<Key>,
    one_note: bool,
    /// What every pitch is multiplied by.
    bend: f32,
    notes: u64,
    /// What this instrument is multiplied by.
    level: f32,
    /// The other instruments of a scene.
    others: Vec<Self>,
}

impl Player {
    /// A silent player of instrument number `index` of the catalogue, at its
    /// default settings, with one voice. A number past the end plays the last.
    #[must_use]
    pub fn new(index: usize, rate: f32) -> Self {
        let entry = &catalogue()[index.min(catalogue().len() - 1)];
        let defaults: Vec<f32> = entry.controls.iter().map(|control| control.default).collect();
        let mut player = Self {
            entry,
            rate,
            voices: Vec::new(),
            targets: defaults.clone(),
            controls: defaults,
            glide: 1.0 - (-1.0 / (GLIDE_SECONDS * rate)).exp(),
            lfo: None,
            random: None,
            lfo_frame: 0,
            run: None,
            faults: Faults::default(),
            keys: Vec::with_capacity(128),
            one_note: false,
            bend: 1.0,
            notes: 0,
            level: 1.0,
            others: Vec::new(),
        };
        player.set_voices(1);
        player
    }

    /// A player of `scene` from its start.
    #[must_use]
    pub fn of_scene(mut scene: Scene, rate: f32) -> Self {
        let mut player = Self::new(scene.instrument, rate);
        player.targets.clone_from(&scene.controls);
        player.controls.clone_from(&scene.controls);
        player.lfo = scene.lfo;
        player.random = scene.random;
        player.level = 10f32.powf(scene.level / 20.0);
        let others = std::mem::take(&mut scene.others);
        player.others = others.into_iter().map(|other| Self::of_scene(other, rate)).collect();
        let voices = scene.voices();
        player.set_voices(voices.iter().max().map_or(1, |most| most + 1));
        player.run = Some(Run {
            scene,
            voices,
            frame: 0,
        });
        player
    }

    /// The instrument that plays.
    #[must_use]
    pub fn entry(&self) -> &'static Entry {
        self.entry
    }

    /// What went wrong so far.
    #[must_use]
    pub fn faults(&self) -> Faults {
        self.others.iter().fold(self.faults, |sum, other| {
            let more = other.faults();
            Faults {
                not_finite: sum.not_finite + more.not_finite,
                limited: sum.limited + more.limited,
            }
        })
    }

    /// The bytes of every copy.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.voices.iter().map(|voice| voice.instrument.bytes()).sum()
    }

    /// Plays on `count` new, silent copies.
    pub fn set_voices(&mut self, count: usize) {
        self.voices = (0..count.max(1))
            .map(|_| Voice {
                instrument: (self.entry.make)(self.rate),
                hz: 220.0,
                gate: false,
                strike: false,
                velocity: 1.0,
                gain: 1.0,
                key: None,
                order: 0,
            })
            .collect();
    }

    /// Sets control `index` to `value`, in the control's own unit.
    pub fn set(&mut self, index: usize, value: f32) {
        if let Some(control) = self.entry.controls.get(index) {
            self.targets[index] = control.hold(value);
        }
    }

    /// Sets the LFO, or turns it off. Its phase goes on.
    pub fn set_lfo(&mut self, lfo: Option<Lfo>) {
        self.lfo = lfo;
    }

    /// Starts a note at `hz` on voice `voice`, as hard as it goes.
    pub fn note(&mut self, voice: usize, hz: f32) {
        self.start(voice, None, hz, 1.0);
    }

    /// Starts a note on voice `voice`.
    fn start(&mut self, voice: usize, key: Option<u32>, hz: f32, velocity: f32) {
        self.notes += 1;
        if let Some(voice) = self.voices.get_mut(voice) {
            voice.key = key;
            voice.order = self.notes;
            voice.velocity = velocity;
            voice.hz = if hz.is_finite() {
                hz.clamp(LOWEST, HIGHEST)
            } else {
                220.0
            };
            voice.gate = true;
            voice.strike = true;
        }
    }

    /// Moves the pitch of voice `voice` without a new note.
    fn bend(&mut self, voice: usize, hz: f32) {
        if let Some(voice) = self.voices.get_mut(voice).filter(|_| hz.is_finite()) {
            voice.hz = hz.clamp(LOWEST, HIGHEST);
        }
    }

    /// Lets go of the note on voice `voice`.
    pub fn release(&mut self, voice: usize) {
        if let Some(voice) = self.voices.get_mut(voice) {
            voice.gate = false;
        }
    }

    /// Presses key number `key`, which plays `hz`, at `velocity` from 0 to 1.
    ///
    /// The note takes the voice that played this key last, or else the free
    /// voice that has rung longest, or else the oldest note. In
    /// [one-note](Self::set_one_note) playing, a key pressed while another is
    /// down moves the note to the new pitch with no new attack.
    pub fn press(&mut self, key: u32, hz: f32, velocity: f32) {
        if !hz.is_finite() || !velocity.is_finite() {
            return;
        }
        let velocity = velocity.clamp(0.0, 1.0);
        self.keys.retain(|down| down.key != key);
        // A keyboard has at most 128 keys, so the list never grows.
        if self.keys.len() == self.keys.capacity() {
            self.keys.remove(0);
        }
        let held = !self.keys.is_empty();
        self.keys.push(Key { key, hz, velocity });
        if self.one_note {
            if held && !self.entry.struck {
                self.bend(0, hz);
            } else {
                self.start(0, Some(key), hz, velocity);
            }
            return;
        }
        let same = self.voices.iter().position(|voice| voice.key == Some(key));
        let oldest = |gate: bool| {
            let voices = self.voices.iter().enumerate();
            voices
                .filter(|(_, voice)| voice.gate == gate)
                .min_by_key(|(_, voice)| voice.order)
                .map(|(i, _)| i)
        };
        if let Some(voice) = same.or_else(|| oldest(false)).or_else(|| oldest(true)) {
            self.start(voice, Some(key), hz, velocity);
        }
    }

    /// Lets go of key number `key`. In one-note playing the note goes back to
    /// the key pressed before it, if that one is still down.
    pub fn lift(&mut self, key: u32) {
        self.keys.retain(|down| down.key != key);
        if self.one_note {
            match self.keys.last().copied() {
                Some(before) => self.bend(0, before.hz),
                None => self.release(0),
            }
            return;
        }
        for voice in &mut self.voices {
            if voice.key == Some(key) {
                voice.gate = false;
            }
        }
    }

    /// Lets go of every key.
    pub fn let_go(&mut self) {
        self.keys.clear();
        self.voices.iter_mut().for_each(|voice| voice.gate = false);
    }

    /// Plays one note at a time, as one string or one breath does, or chords.
    pub fn set_one_note(&mut self, one_note: bool) {
        self.let_go();
        self.one_note = one_note;
    }

    /// Bends every note by `semitones`, up to two octaves. A struck bar or
    /// bell keeps the pitch it was struck at.
    pub fn bend_all(&mut self, semitones: f32) {
        if semitones.is_finite() {
            self.bend = (semitones.clamp(-24.0, 24.0) / 12.0).exp2();
        }
    }

    /// Starts and ends the scene's notes of this sample.
    fn follow_scene(&mut self) {
        let Some(run) = self.run.take() else { return };
        let rate = f64::from(self.rate);
        let at = |seconds: f64| (seconds * rate).round() as u64;
        // Ends come first, so a note that starts where the last one ends is
        // held.
        for (note, &voice) in run.scene.notes.iter().zip(&run.voices) {
            if at(note.start + note.length) == run.frame {
                self.voices[voice].gate = false;
            }
        }
        for (note, &voice) in run.scene.notes.iter().zip(&run.voices) {
            if at(note.start) == run.frame {
                self.start(voice, None, note.hz, note.velocity);
            }
        }
        self.run = Some(Run {
            frame: run.frame + 1,
            ..run
        });
    }

    /// The next sample.
    pub fn tick(&mut self) -> f32 {
        // The others of a scene have no others of their own.
        let own = self.own() * self.level;
        let sum = self
            .others
            .iter_mut()
            .fold(own, |sum, other| sum + other.own() * other.level);
        if sum.abs() > LIMIT {
            self.faults.limited += 1;
        }
        sum.clamp(-LIMIT, LIMIT)
    }

    /// Moves each control towards its setting, and by what moves it.
    fn move_controls(&mut self, struck: bool) {
        for i in 0..self.targets.len() {
            let mut target = self.targets[i];
            if let Some(lfo) = self.lfo.filter(|lfo| lfo.control == i) {
                let turns = self.lfo_frame as f64 * f64::from(lfo.hz) / f64::from(self.rate);
                let swing = (TAU * turns.fract()).sin() as f32;
                target = self.entry.controls[i].moved(target, lfo.depth * swing);
            }
            if let Some(random) = self.random.filter(|random| random.control == i) {
                let step = (self.lfo_frame as f64 * f64::from(random.hz) / f64::from(self.rate)) as u32;
                target = self.entry.controls[i].moved(target, random.depth * scattered(step));
            }
            let choice = matches!(self.entry.controls[i].scale, Scale::Choice(_));
            self.controls[i] = if struck || choice {
                target
            } else {
                self.controls[i] + self.glide * (target - self.controls[i])
            };
        }
    }

    /// The next sample of this instrument alone, not yet held at the limit.
    fn own(&mut self) -> f32 {
        self.follow_scene();
        let struck = self.entry.struck && self.voices.iter().any(|voice| voice.strike);
        // Controls at rest stay where they are.
        if self.lfo.is_some() || self.random.is_some() || self.controls != self.targets {
            self.move_controls(struck);
        }
        self.lfo_frame += 1;
        let mut sum = 0.0;
        for voice in &mut self.voices {
            let loud = if self.entry.struck {
                1.0
            } else {
                SOFTEST + (1.0 - SOFTEST) * voice.velocity
            };
            voice.gain += self.glide * (loud - voice.gain);
            let sample = voice.instrument.tick(&Play {
                hz: voice.hz * self.bend,
                gate: voice.gate,
                strike: std::mem::take(&mut voice.strike),
                velocity: voice.velocity,
                controls: &self.controls,
            });
            if sample.is_finite() {
                sum += sample * voice.gain;
            } else {
                self.faults.not_finite += 1;
                voice.instrument = (self.entry.make)(self.rate);
            }
        }
        sum
    }

    /// Fills `out` with the next samples.
    pub fn fill(&mut self, out: &mut [f32]) {
        for sample in out {
            *sample = self.tick();
        }
    }

    /// The next `seconds` of sound.
    #[must_use]
    pub fn play(&mut self, seconds: f64) -> Vec<f32> {
        let mut out = vec![0.0; (seconds * f64::from(self.rate)).round() as usize];
        self.fill(&mut out);
        out
    }
}

#[cfg(test)]
mod tests;
