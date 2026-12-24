//! Measures instruments and sounds, and says what changed between two reports
//! (`docs/design/instrument-lab.md`, The command).

use crate::instrument::{Entry, Tuned, catalogue};
use crate::player::{LIMIT, Player};
use crate::scene::Scene;
use crate::sound::{or_dash, peak};
use kudelma_analysis::tone::{self, cents};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// The sample rate that everything is measured at first.
pub const RATE: f32 = 48_000.0;

/// The other rates an instrument must play the same at.
pub const OTHER_RATES: [f32; 2] = [44_100.0, 96_000.0];

/// The velocity of a soft note.
pub const SOFT: f32 = 0.25;

/// A band this far below the loudest one does not count when two rates are
/// compared, in decibels.
const BAND_SPAN_DB: f64 = 30.0;

/// The numbers of copies whose cost is measured.
pub const COPIES: [usize; 4] = [1, 4, 16, 64];

/// How long the controls move at random, in seconds.
pub const RANDOM_SECONDS: f64 = 20.0;

/// How long each tuning note is held, in seconds.
const NOTE_SECONDS: f64 = 1.5;

/// How much of a note is read to place one of its partials, in seconds. Longer
/// than for a pitch, so a low partial is told from its neighbours.
const PARTIAL_SECONDS: f64 = 0.4;

/// The pitch of one note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    /// The note asked for, in hertz.
    pub hz: f32,
    /// How far the sound is from it, in cents. `None` when no pitch was found.
    pub cents: Option<f64>,
    /// When the note speaks, in seconds.
    pub onset: Option<f64>,
    /// The largest sample.
    pub peak: f32,
    /// Samples held at the limit.
    pub limited: u32,
    /// How loud its loudest fifth of a second is, in decibels.
    #[serde(default)]
    pub loudness: Option<f64>,
    /// The same of a soft note.
    #[serde(default)]
    pub soft_loudness: Option<f64>,
    /// How far off a soft note is, in cents.
    #[serde(default)]
    pub soft_cents: Option<f64>,
}

/// What an instrument does at another sample rate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtRate {
    /// Samples a second.
    pub rate: f32,
    /// The note furthest from its pitch, in cents.
    pub cents: Option<f64>,
    /// The most any octave of the spectrum differs from the first rate, in
    /// decibels, over all the notes. Octaves far below the loudest do not count.
    pub band: f64,
    /// The middle of that octave, in hertz.
    pub band_hz: f64,
    /// The note it was found at, in hertz.
    pub note: f32,
}

/// What an instrument did while its controls moved at random.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Random {
    /// How long it played, in seconds.
    pub seconds: f64,
    /// The largest sample, at most the limit.
    pub peak: f32,
    /// Samples that were not finite.
    pub not_finite: u32,
    /// Samples held at the limit.
    pub limited: u32,
}

/// What some copies cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// How many copies play.
    pub copies: usize,
    /// The share of real time they take on this machine, in percent. `None`
    /// when no clock was given.
    pub percent: Option<f64>,
    /// The memory they take, in bytes.
    pub bytes: usize,
}

/// One instrument's report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// The instrument's name in the catalogue.
    pub instrument: String,
    /// Whether it is a sketch.
    pub sketch: bool,
    /// Each tuning note.
    pub tuning: Vec<Tuning>,
    /// The same notes at other sample rates.
    #[serde(default)]
    pub rates: Vec<AtRate>,
    /// The controls moving at random.
    pub random: Random,
    /// One, and then more, copies.
    pub cost: Vec<Cost>,
}

/// Times a job, in seconds. The command gives one; a test need not.
pub type Clock<'a> = &'a dyn Fn(&mut dyn FnMut()) -> f64;

/// Measures one tuning note of instrument `index`.
#[must_use]
pub fn tuning(index: usize, hz: f32) -> Tuning {
    let entry = &catalogue()[index];
    let (sound, limited) = one_note(index, hz, 1.0, RATE);
    let (soft, _) = one_note(index, hz, SOFT, RATE);
    let rate = f64::from(RATE);
    // The pitch is read with a blurring part taken off, if the entry names one.
    let pitched = |velocity: f32, sound: &[f32]| match entry.tuned {
        Tuned::Muted(_, part) => off(entry, &muted_note(index, hz, velocity, part, RATE), rate, hz),
        _ => off(entry, sound, rate, hz),
    };
    Tuning {
        hz,
        cents: pitched(1.0, &sound),
        onset: tone::onset_seconds(&sound, rate),
        peak: peak(&sound),
        limited,
        loudness: Some(tone::loudest(&sound, rate)),
        soft_loudness: Some(tone::loudest(&soft, rate)),
        soft_cents: pitched(SOFT, &soft),
    }
}

/// How long a measured note is, in seconds: longer for a drum that takes longer
/// to come down to its pitch.
fn seconds_of(entry: &Entry) -> f64 {
    match entry.tuned {
        Tuned::Falls(after) | Tuned::Muted(after, _) => NOTE_SECONDS.max(f64::from(after) + PARTIAL_SECONDS),
        _ => NOTE_SECONDS,
    }
}

/// One note of instrument `index` at its default settings, with the control
/// named `part` at 0.
fn muted_note(index: usize, hz: f32, velocity: f32, part: &str, rate: f32) -> Vec<f32> {
    let seconds = seconds_of(&catalogue()[index]);
    let mut scene = Scene::of_one_note(index, hz, seconds, seconds);
    scene.notes[0].velocity = velocity;
    if let Some(k) = catalogue()[index]
        .controls
        .iter()
        .position(|control| control.id == part)
    {
        scene.controls[k] = 0.0;
    }
    Player::of_scene(scene, rate).play(seconds)
}

/// One note of instrument `index` at its default settings, and how many of its
/// samples were held at the limit.
fn one_note(index: usize, hz: f32, velocity: f32, rate: f32) -> (Vec<f32>, u32) {
    let seconds = seconds_of(&catalogue()[index]);
    let mut scene = Scene::of_one_note(index, hz, seconds, seconds);
    scene.notes[0].velocity = velocity;
    let mut player = Player::of_scene(scene, rate);
    let sound = player.play(seconds);
    (sound, player.faults().limited)
}

/// The pitch of a note of `entry` that asked for `hz`, in hertz.
fn pitch_of(entry: &Entry, sound: &[f32], rate: f64, hz: f32, span: f64) -> Option<f64> {
    // A struck note is read soon after the strike, while it is loud, and a
    // held one after it has settled.
    let from = if entry.struck { 0.05 } else { 1.2 };
    let part = |seconds: f64| ((seconds * rate) as usize).min(sound.len());
    let wanted = f64::from(hz);
    match entry.tuned {
        Tuned::Repeats => {
            tone::pitch(&sound[part(from)..part(from + 0.2)], rate, wanted / span, wanted * span).map(|found| found.hz)
        }
        Tuned::Partial(ratio) => {
            let ratio = f64::from(ratio);
            let window = &sound[part(from)..part(from + PARTIAL_SECONDS)];
            tone::partial_near(window, rate, wanted * ratio, 100.0).map(|found| found / ratio)
        }
        Tuned::Falls(after) | Tuned::Muted(after, _) => {
            let from = f64::from(after);
            let window = &sound[part(from)..part(from + PARTIAL_SECONDS)];
            tone::partial_near(window, rate, wanted, 100.0)
        }
    }
}

/// How far a note of `entry` is from `hz`, in cents.
fn off(entry: &Entry, sound: &[f32], rate: f64, hz: f32) -> Option<f64> {
    pitch_of(entry, sound, rate, hz, 2.5).map(|found| cents(found, f64::from(hz)))
}

/// Plays the notes of instrument `index` at `rate` and compares them with the
/// same at [`RATE`].
#[must_use]
pub fn at_rate(index: usize, rate: f32) -> AtRate {
    let entry = &catalogue()[index];
    let mut out = AtRate {
        rate,
        cents: None,
        band: 0.0,
        band_hz: 0.0,
        note: 0.0,
    };
    for &hz in notes(entry) {
        let (first, _) = one_note(index, hz, 1.0, RATE);
        let (other, _) = one_note(index, hz, 1.0, rate);
        if !entry.pitches.is_empty() {
            let found = match entry.tuned {
                Tuned::Muted(_, part) => off(entry, &muted_note(index, hz, 1.0, part, rate), f64::from(rate), hz),
                _ => off(entry, &other, f64::from(rate), hz),
            };
            out.cents = match (out.cents, found) {
                (Some(most), Some(found)) if f64::abs(most) >= found.abs() => Some(most),
                (most, found) => found.or(most),
            };
        }
        let first = tone::bands(&first, f64::from(RATE));
        let other = tone::bands(&other, f64::from(rate));
        let top = first.iter().copied().fold(f64::MIN, f64::max);
        for ((was, now), middle) in first.iter().zip(&other).zip(tone::BANDS) {
            if *was > top - BAND_SPAN_DB && (now - was).abs() > out.band.abs() {
                (out.band, out.band_hz, out.note) = (now - was, middle, hz);
            }
        }
    }
    out
}

/// The notes `entry` is measured at. One with no clear pitch still has a level
/// and an onset.
fn notes(entry: &Entry) -> &'static [f32] {
    if entry.pitches.is_empty() {
        &[220.0]
    } else {
        entry.pitches
    }
}

/// Plays instrument `index` with new control values and notes 20 times a
/// second, from a fixed seed.
#[must_use]
pub fn random(index: usize, seconds: f64) -> Random {
    let mut player = Player::new(index, RATE);
    let mut seed = 2_463_534_242;
    let mut next = || kudelma_dsp::noise::next_white(&mut seed) * 0.5 + 0.5;
    let mut most = 0.0f32;
    for _ in 0..(seconds * 20.0).round() as usize {
        for i in 0..player.entry().controls.len() {
            let place = next();
            player.set(i, player.entry().controls[i].at(place));
        }
        if next() < 0.3 {
            player.note(0, 40.0 * 50f32.powf(next()));
        } else if next() < 0.2 {
            player.release(0);
        }
        most = most.max(peak(&player.play(0.05)));
    }
    let faults = player.faults();
    Random {
        seconds,
        peak: most,
        not_finite: faults.not_finite,
        limited: faults.limited,
    }
}

/// What `copies` of instrument `index` take, each on its own note.
#[must_use]
pub fn cost(index: usize, copies: usize, clock: Option<Clock<'_>>) -> Cost {
    let mut player = Player::new(index, RATE);
    player.set_voices(copies);
    for voice in 0..copies {
        player.note(voice, 100.0 + 9.0 * voice as f32);
    }
    let bytes = player.bytes();
    let percent = clock.map(|clock| {
        let mut block = vec![0.0; 4800];
        // The least of some runs, as anything else on the machine only adds.
        let least = (0..20)
            .map(|_| clock(&mut || player.fill(std::hint::black_box(&mut block))))
            .fold(f64::MAX, f64::min);
        least / (4800.0 / f64::from(RATE)) * 100.0
    });
    Cost { copies, percent, bytes }
}

/// What one control does to one held note.
///
/// The text is a table with a line for each of `steps` values across the
/// control's range: the pitch and how far off it is, the level, the brightness,
/// and when the note speaks.
#[must_use]
pub fn sweep(index: usize, control: usize, hz: f32, steps: usize, rate: f32) -> String {
    let entry = &catalogue()[index];
    let control_ = &entry.controls[control];
    let mut out = String::new();
    let _ = writeln!(out, "{}, {} at {hz} Hz", entry.id, control_.id);
    let _ = writeln!(
        out,
        "     value    pitch Hz   off cents   level dB   bright Hz   speaks ms"
    );
    for step in 0..steps {
        let value = control_.at(step as f32 / (steps.max(2) - 1) as f32);
        let seconds = seconds_of(entry);
        let mut scene = Scene::of_one_note(index, hz, seconds, seconds);
        scene.controls[control] = value;
        let samples = Player::of_scene(scene, rate).play(seconds);
        let (rate, wanted) = (f64::from(rate), f64::from(hz));
        let from = if entry.struck { 0.05 } else { 1.2 };
        let from = (from * rate) as usize;
        let window = &samples[from..from + (0.2 * rate) as usize];
        let pitch = pitch_of(entry, &samples, rate, hz, 5.0);
        let mut spectrum = tone::Spectrum::new(8192);
        let mut levels = vec![0.0; spectrum.bins()];
        spectrum.read(window, &mut levels);
        let _ = writeln!(
            out,
            "{value:10.3}   {:>9}   {:>9}   {:8.1}   {:>9}   {:>9}",
            or_dash(pitch, 2),
            or_dash(pitch.map(|found| cents(found, wanted)), 1),
            tone::level(f64::from(peak(window))),
            or_dash(tone::brightness(&levels, rate), 0),
            or_dash(tone::onset_seconds(&samples, rate).map(|s| s * 1000.0), 0),
        );
    }
    out
}

/// The whole report of instrument `index`.
#[must_use]
pub fn instrument(index: usize, clock: Option<Clock<'_>>) -> Report {
    let entry: &Entry = &catalogue()[index];
    let mut tuning: Vec<Tuning> = notes(entry).iter().map(|&hz| self::tuning(index, hz)).collect();
    if entry.pitches.is_empty() {
        tuning
            .iter_mut()
            .for_each(|note| (note.cents, note.soft_cents) = (None, None));
    }
    Report {
        instrument: entry.id.into(),
        sketch: entry.sketch,
        tuning,
        rates: OTHER_RATES.map(|rate| at_rate(index, rate)).into(),
        random: random(index, RANDOM_SECONDS),
        cost: COPIES.map(|copies| cost(index, copies, clock)).into(),
    }
}

impl Report {
    /// The report as text.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        let sketch = if self.sketch { " (sketch)" } else { "" };
        // Writing to a String cannot fail.
        let _ = writeln!(out, "{}{sketch}", self.instrument);
        let _ = writeln!(
            out,
            "  note Hz   off cents   speaks ms   peak   at limit   loud dB   soft dB   soft cents"
        );
        for note in &self.tuning {
            let _ = writeln!(
                out,
                "  {:7.1}   {:>9}   {:>9}   {:4.2}   {:8}   {:>7}   {:>7}   {:>10}",
                note.hz,
                or_dash(note.cents, 1),
                or_dash(note.onset.map(|s| s * 1000.0), 0),
                note.peak,
                note.limited,
                or_dash(note.loudness, 1),
                or_dash(note.soft_loudness, 1),
                or_dash(note.soft_cents, 1)
            );
        }
        if let Some(spread) = self.spread() {
            let _ = writeln!(
                out,
                "  loudness over the range: {spread:.1} dB from softest to loudest note"
            );
        }
        for at in &self.rates {
            let _ = writeln!(
                out,
                "  at {} Hz: {} cents off at most, the octave at {} Hz differs by {:.1} dB ({} Hz note)",
                at.rate,
                or_dash(at.cents, 1),
                at.band_hz,
                at.band,
                at.note
            );
        }
        let random = &self.random;
        let _ = writeln!(
            out,
            "  random controls for {} s: peak {:.2}, {} at the limit of {LIMIT}, {} not finite",
            random.seconds, random.peak, random.limited, random.not_finite
        );
        for cost in &self.cost {
            let _ = writeln!(
                out,
                "  {:2} copies: {} % of real time, {} KB",
                cost.copies,
                or_dash(cost.percent, 2),
                cost.bytes.div_ceil(1024)
            );
        }
        out
    }

    /// How much louder the loudest note is than the softest, in decibels.
    #[must_use]
    pub fn spread(&self) -> Option<f64> {
        let levels: Vec<f64> = self.tuning.iter().filter_map(|note| note.loudness).collect();
        let high = levels.iter().copied().fold(f64::MIN, f64::max);
        let low = levels.iter().copied().fold(f64::MAX, f64::min);
        (levels.len() > 1).then_some(high - low)
    }

    /// What changed since `before`, one line each. Small changes are left out:
    /// under half a cent, 5 ms, or 0.01 of level, and a cost within a quarter,
    /// as timing is never the same twice.
    #[must_use]
    pub fn changes(&self, before: &Self) -> Vec<String> {
        let mut out = Vec::new();
        let mut say = |what: String, was: Option<f64>, now: Option<f64>, small: f64, digits: usize| {
            let same = match (was, now) {
                (Some(was), Some(now)) => (was - now).abs() <= small,
                (None, None) => true,
                _ => false,
            };
            if !same {
                out.push(format!(
                    "{}: {what} was {}, is {}",
                    self.instrument,
                    or_dash(was, digits),
                    or_dash(now, digits)
                ));
            }
        };
        for now in &self.tuning {
            let Some(was) = before.tuning.iter().find(|was| was.hz == now.hz) else {
                continue;
            };
            let hz = now.hz;
            say(format!("cents off at {hz} Hz"), was.cents, now.cents, 0.5, 1);
            let ms = |s: Option<f64>| s.map(|s| s * 1000.0);
            say(format!("ms to speak at {hz} Hz"), ms(was.onset), ms(now.onset), 5.0, 0);
            let level = |x: f32| Some(f64::from(x));
            say(format!("peak at {hz} Hz"), level(was.peak), level(now.peak), 0.01, 2);
            // A report from before loudness was measured has nothing to compare.
            if was.loudness.is_some() {
                say(format!("loudness at {hz} Hz"), was.loudness, now.loudness, 0.5, 1);
            }
            if was.soft_loudness.is_some() {
                let what = format!("loudness of a soft note at {hz} Hz");
                say(what, was.soft_loudness, now.soft_loudness, 0.5, 1);
                let what = format!("cents off of a soft note at {hz} Hz");
                say(what, was.soft_cents, now.soft_cents, 0.5, 1);
            }
        }
        for now in &self.rates {
            let Some(was) = before.rates.iter().find(|was| was.rate == now.rate) else {
                continue;
            };
            let rate = now.rate;
            say(
                format!("most cents off at a rate of {rate}"),
                was.cents,
                now.cents,
                0.5,
                1,
            );
            let what = format!("most dB an octave differs at a rate of {rate}");
            say(what, Some(was.band), Some(now.band), 0.5, 1);
            // Which octave it is says little while both differences are small.
            if was.band.abs().max(now.band.abs()) > 0.5 {
                let what = format!("Hz of that octave at a rate of {rate}");
                say(what, Some(was.band_hz), Some(now.band_hz), 0.5, 0);
            }
        }
        let count = |x: u32| Some(f64::from(x));
        let (was, now) = (&before.random, &self.random);
        say(
            "samples at the limit with random controls".into(),
            count(was.limited),
            count(now.limited),
            0.0,
            0,
        );
        say(
            "samples not finite with random controls".into(),
            count(was.not_finite),
            count(now.not_finite),
            0.0,
            0,
        );
        for now in &self.cost {
            let Some(was) = before.cost.iter().find(|was| was.copies == now.copies) else {
                continue;
            };
            let copies = now.copies;
            say(
                format!("% of real time for {copies} copies"),
                was.percent,
                now.percent,
                was.percent.unwrap_or(0.0) * 0.25,
                2,
            );
            say(
                format!("KB for {copies} copies"),
                Some(was.bytes as f64 / 1024.0),
                Some(now.bytes as f64 / 1024.0),
                0.5,
                0,
            );
        }
        out
    }
}

#[cfg(test)]
mod tests;
